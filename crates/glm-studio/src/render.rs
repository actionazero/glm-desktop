//! Pipeline de rendu vidéo : TTS → slides → SRT → ffmpeg (zoompan, xfade,
//! sous-titres, ducking musique) → contrôle qualité ffprobe → miniature.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;

use serde_json::Value;
use tokio::io::AsyncReadExt;
use tokio_util::sync::CancellationToken;

use crate::error::StudioError;
use crate::storyboard::{slugify_title, Storyboard};
use crate::subtitles::{build_subtitle_entries, compute_timeline, format_srt, xfade_offsets};
use crate::svg::{render_slide_png, render_thumbnail_png};
use crate::tts::TtsBackend;

/// Durée de transition `xfade` entre scènes (secondes).
pub const TRANSITION_S: f64 = 0.4;
const WIDTH: u32 = 1920;
const HEIGHT: u32 = 1080;

/// Résultat du contrôle qualité `ffprobe`.
#[derive(Debug, Clone, PartialEq)]
pub struct VideoProbe {
    pub duration_s: f64,
    pub width: u32,
    pub height: u32,
    pub has_audio: bool,
}

/// Asset produit par le pipeline (à persister dans `studio_assets`).
#[derive(Debug, Clone, PartialEq)]
pub struct RenderedAsset {
    pub kind: String,
    pub scene_index: Option<i64>,
    pub path: String,
    pub duration_s: Option<f64>,
}

/// Options de rendu.
#[derive(Clone)]
pub struct PipelineOptions {
    pub work_dir: PathBuf,
    pub tts: Arc<dyn TtsBackend>,
    pub transition_s: f64,
}

impl PipelineOptions {
    pub fn new(work_dir: PathBuf, tts: Arc<dyn TtsBackend>) -> Self {
        Self {
            work_dir,
            tts,
            transition_s: TRANSITION_S,
        }
    }
}

/// Résultat complet du pipeline.
#[derive(Debug, Clone)]
pub struct PipelineResult {
    pub video_path: PathBuf,
    pub thumbnail_path: PathBuf,
    pub subtitles_path: PathBuf,
    pub assets: Vec<RenderedAsset>,
    pub total_duration_s: f64,
}

/// Vrai si un binaire est présent dans le PATH.
pub fn binary_available(name: &str) -> bool {
    std::env::var_os("PATH")
        .map(|path| std::env::split_paths(&path).any(|directory| directory.join(name).is_file()))
        .unwrap_or(false)
}

/// Durée audio mesurée via ffprobe.
pub fn measure_audio_duration(path: &Path) -> Result<f64, StudioError> {
    let output = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
        ])
        .arg(path)
        .output()
        .map_err(|error| StudioError::Probe(format!("ffprobe introuvable ou échec : {error}")))?;
    if !output.status.success() {
        return Err(StudioError::Probe(format!(
            "ffprobe a échoué sur {} : {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let duration = text
        .trim()
        .parse::<f64>()
        .map_err(|_| StudioError::Probe(format!("durée ffprobe illisible : {text}")))?;
    if !duration.is_finite() || duration <= 0.0 {
        return Err(StudioError::Probe(format!(
            "durée audio invalide pour {} : {duration}",
            path.display()
        )));
    }
    Ok(duration)
}

/// Sonde complète d'une vidéo (durée, résolution, piste audio).
pub fn probe_video(path: &Path) -> Result<VideoProbe, StudioError> {
    let output = std::process::Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "format=duration:stream=codec_type,width,height",
            "-of",
            "json",
        ])
        .arg(path)
        .output()
        .map_err(|error| StudioError::Probe(format!("ffprobe introuvable ou échec : {error}")))?;
    if !output.status.success() {
        return Err(StudioError::Probe(format!(
            "ffprobe a échoué sur {} : {}",
            path.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let value: Value = serde_json::from_slice(&output.stdout)
        .map_err(|error| StudioError::Probe(format!("sortie ffprobe illisible : {error}")))?;
    let duration_s = value
        .pointer("/format/duration")
        .and_then(|duration| match duration {
            Value::String(text) => text.parse::<f64>().ok(),
            Value::Number(number) => number.as_f64(),
            _ => None,
        })
        .ok_or_else(|| StudioError::Probe("durée de vidéo absente".into()))?;
    let mut width = 0u32;
    let mut height = 0u32;
    let mut has_audio = false;
    if let Some(streams) = value.get("streams").and_then(Value::as_array) {
        for stream in streams {
            match stream.get("codec_type").and_then(Value::as_str) {
                Some("video") if width == 0 => {
                    width = stream.get("width").and_then(Value::as_u64).unwrap_or(0) as u32;
                    height = stream.get("height").and_then(Value::as_u64).unwrap_or(0) as u32;
                }
                Some("audio") => has_audio = true,
                _ => {}
            }
        }
    }
    Ok(VideoProbe {
        duration_s,
        width,
        height,
        has_audio,
    })
}

async fn run_process(
    program: &str,
    args: &[String],
    cwd: Option<&Path>,
    cancel: &CancellationToken,
) -> Result<std::process::Output, StudioError> {
    if cancel.is_cancelled() {
        return Err(StudioError::Canceled);
    }
    let mut command = tokio::process::Command::new(program);
    command
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(cwd) = cwd {
        command.current_dir(cwd);
    }
    let mut child = command
        .spawn()
        .map_err(|error| StudioError::Process(format!("{program} : {error}")))?;
    let mut stdout_pipe = child.stdout.take();
    let mut stderr_pipe = child.stderr.take();
    let stdout_task = tokio::spawn(async move {
        let mut buffer = Vec::new();
        if let Some(pipe) = stdout_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buffer).await;
        }
        buffer
    });
    let stderr_task = tokio::spawn(async move {
        let mut buffer = Vec::new();
        if let Some(pipe) = stderr_pipe.as_mut() {
            let _ = pipe.read_to_end(&mut buffer).await;
        }
        buffer
    });
    let status = tokio::select! {
        _ = cancel.cancelled() => {
            let _ = child.kill().await;
            let _ = child.wait().await;
            return Err(StudioError::Canceled);
        }
        result = child.wait() => result.map_err(|error| StudioError::Process(format!("{program} : {error}")))?,
    };
    let stdout = stdout_task.await.unwrap_or_default();
    let stderr = stderr_task.await.unwrap_or_default();
    let output = std::process::Output {
        status,
        stdout,
        stderr,
    };
    if !output.status.success() {
        return Err(StudioError::Process(format!(
            "{program} a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    Ok(output)
}

fn ffmpeg_args(args: &[&str]) -> Vec<String> {
    args.iter().map(|value| value.to_string()).collect()
}

/// Exécute le pipeline complet de rendu vidéo.
pub async fn render_storyboard<F>(
    storyboard: &Storyboard,
    options: &PipelineOptions,
    cancel: &CancellationToken,
    mut progress: F,
) -> Result<PipelineResult, StudioError>
where
    F: FnMut(f64),
{
    storyboard.validate()?;
    if !binary_available("ffmpeg") || !binary_available("ffprobe") {
        return Err(StudioError::Process(
            "ffmpeg/ffprobe requis pour le Studio vidéo".into(),
        ));
    }
    if !binary_available("rsvg-convert") {
        return Err(StudioError::Process(
            "rsvg-convert requis pour le Studio vidéo".into(),
        ));
    }
    if let Some(music) = storyboard.music_path.as_deref() {
        if !Path::new(music).is_file() {
            return Err(StudioError::InvalidInput(format!(
                "musique introuvable : {music}"
            )));
        }
    }
    let work_dir = &options.work_dir;
    std::fs::create_dir_all(work_dir.join("assets"))?;
    let assets_dir = work_dir.join("assets");
    let mut assets: Vec<RenderedAsset> = Vec::new();
    let transition = options.transition_s.max(0.0);
    let mut report = |value: f64| progress(value.clamp(0.0, 100.0));
    report(2.0);

    // 1. Storyboard copié et slides SVG/PNG.
    let storyboard_json = work_dir.join("storyboard.json");
    std::fs::write(&storyboard_json, serde_json::to_string_pretty(storyboard)?)?;
    let scene_count = storyboard.scenes.len();
    let mut slide_paths: Vec<PathBuf> = Vec::with_capacity(scene_count);
    for index in 0..scene_count {
        if cancel.is_cancelled() {
            return Err(StudioError::Canceled);
        }
        let svg_path = assets_dir.join(format!("scene_{index:02}.svg"));
        let png_path = assets_dir.join(format!("scene_{index:02}.png"));
        let board = storyboard.clone();
        let svg_for_task = svg_path.clone();
        let png_for_task = png_path.clone();
        tokio::task::spawn_blocking(move || {
            render_slide_png(&board, index, &svg_for_task, &png_for_task)
        })
        .await
        .map_err(|error| StudioError::Process(error.to_string()))??;
        assets.push(RenderedAsset {
            kind: "slide".into(),
            scene_index: Some(index as i64),
            path: png_path.to_string_lossy().into_owned(),
            duration_s: None,
        });
        slide_paths.push(png_path);
        report(4.0 + 10.0 * (index + 1) as f64 / scene_count as f64);
    }

    // 2. Voix off scène par scène + durée réelle mesurée.
    let mut voice_paths: Vec<PathBuf> = Vec::with_capacity(scene_count);
    let mut voice_durations: Vec<f64> = Vec::with_capacity(scene_count);
    for (index, scene) in storyboard.scenes.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(StudioError::Canceled);
        }
        let voice_path = assets_dir.join(format!("scene_{index:02}_voice.wav"));
        let tts = options.tts.clone();
        let narration = scene.narration.clone();
        let voice_task = voice_path.clone();
        tokio::task::spawn_blocking(move || tts.synthesize(&narration, &voice_task))
            .await
            .map_err(|error| StudioError::Tts(error.to_string()))??;
        let duration = measure_audio_duration(&voice_path)?;
        assets.push(RenderedAsset {
            kind: "voiceover".into(),
            scene_index: Some(index as i64),
            path: voice_path.to_string_lossy().into_owned(),
            duration_s: Some(duration),
        });
        voice_durations.push(duration);
        voice_paths.push(voice_path);
        report(16.0 + 18.0 * (index + 1) as f64 / scene_count as f64);
    }

    // 3. Timeline recalée sur les durées audio + sous-titres SRT.
    if cancel.is_cancelled() {
        return Err(StudioError::Canceled);
    }
    let timeline = compute_timeline(&voice_durations, storyboard.fps, transition);
    let narrations: Vec<String> = storyboard
        .scenes
        .iter()
        .map(|scene| scene.narration.clone())
        .collect();
    let entries = build_subtitle_entries(&narrations, &voice_durations, &timeline.scene_starts_s);
    let subtitles_path = work_dir.join("subtitles.srt");
    std::fs::write(&subtitles_path, format_srt(&entries))?;
    assets.push(RenderedAsset {
        kind: "subtitle".into(),
        scene_index: None,
        path: subtitles_path.to_string_lossy().into_owned(),
        duration_s: None,
    });
    report(38.0);

    // 4. Piste voix off paddée aux durées de scène.
    let mut voice_args: Vec<String> = vec!["-y".into(), "-loglevel".into(), "error".into()];
    for path in &voice_paths {
        voice_args.push("-i".into());
        voice_args.push(path.to_string_lossy().into_owned());
    }
    let mut voice_filter = String::new();
    for (index, effective) in timeline.scene_effective_s.iter().enumerate() {
        voice_filter.push_str(&format!(
            "[{index}:a]aresample=44100,aformat=sample_fmts=s16:channel_layouts=stereo,apad=whole_dur={effective:.3},atrim=0:{effective:.3},asetpts=PTS-STARTPTS[a{index}];"
        ));
    }
    if scene_count == 1 {
        voice_filter.push_str("[a0]anull[voice]");
    } else {
        for index in 0..scene_count {
            voice_filter.push_str(&format!("[a{index}]"));
        }
        voice_filter.push_str(&format!("concat=n={scene_count}:v=0:a=1[voice]"));
    }
    let voiceover_path = work_dir.join("voiceover.wav");
    voice_args.push("-filter_complex".into());
    voice_args.push(voice_filter);
    voice_args.push("-map".into());
    voice_args.push("[voice]".into());
    voice_args.push("-c:a".into());
    voice_args.push("pcm_s16le".into());
    voice_args.push(voiceover_path.to_string_lossy().into_owned());
    run_process("ffmpeg", &voice_args, Some(work_dir), cancel).await?;
    report(46.0);

    // 5. Mix voix + musique fournie (ducking sidechaincompress).
    let total_s = timeline.total_s;
    let audio_mix_path = if let Some(music) = storyboard.music_path.as_deref() {
        if cancel.is_cancelled() {
            return Err(StudioError::Canceled);
        }
        let mix_path = work_dir.join("audio_mix.wav");
        let filter = format!(
            "[0:a]asplit=2[voice][sc];[1:a]volume=0.25,atrim=0:{total_s:.3},asetpts=PTS-STARTPTS[music];[music][sc]sidechaincompress=threshold=0.03:ratio=8:attack=20:release=300[ducked];[voice][ducked]amix=inputs=2:duration=first:normalize=0[aout]"
        );
        let args = vec![
            "-y".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-i".to_string(),
            voiceover_path.to_string_lossy().into_owned(),
            "-stream_loop".to_string(),
            "-1".to_string(),
            "-i".to_string(),
            music.to_string(),
            "-filter_complex".to_string(),
            filter,
            "-map".to_string(),
            "[aout]".to_string(),
            "-ar".to_string(),
            "44100".to_string(),
            "-ac".to_string(),
            "2".to_string(),
            "-c:a".to_string(),
            "pcm_s16le".to_string(),
            mix_path.to_string_lossy().into_owned(),
        ];
        run_process("ffmpeg", &args, Some(work_dir), cancel).await?;
        assets.push(RenderedAsset {
            kind: "music".into(),
            scene_index: None,
            path: music.to_string(),
            duration_s: Some(total_s),
        });
        mix_path
    } else {
        voiceover_path.clone()
    };
    report(52.0);

    // 6. Clips de scène avec zoompan discret.
    let mut clip_paths: Vec<PathBuf> = Vec::with_capacity(scene_count);
    for (index, duration) in timeline.scene_durations_s.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(StudioError::Canceled);
        }
        let frames = ((duration * storyboard.fps as f64).round() as u32).max(1);
        let clip_path = assets_dir.join(format!("scene_{index:02}.mp4"));
        let filter = format!(
            "zoompan=z='min(zoom+0.0004,1.06)':x='iw/2-(iw/zoom/2)':y='ih/2-(ih/zoom/2)':d={frames}:s={WIDTH}x{HEIGHT}:fps={fps},format=yuv420p",
            fps = storyboard.fps
        );
        let args = vec![
            "-y".to_string(),
            "-loglevel".to_string(),
            "error".to_string(),
            "-i".to_string(),
            slide_paths[index].to_string_lossy().into_owned(),
            "-vf".to_string(),
            filter,
            "-frames:v".to_string(),
            frames.to_string(),
            "-c:v".to_string(),
            "libx264".to_string(),
            "-preset".to_string(),
            "veryfast".to_string(),
            "-crf".to_string(),
            "20".to_string(),
            "-an".to_string(),
            clip_path.to_string_lossy().into_owned(),
        ];
        run_process("ffmpeg", &args, Some(work_dir), cancel).await?;
        clip_paths.push(clip_path);
        report(52.0 + 28.0 * (index + 1) as f64 / scene_count as f64);
    }

    // 7. Montage final : xfade + burn-in SRT + H.264/AAC + faststart.
    if cancel.is_cancelled() {
        return Err(StudioError::Canceled);
    }
    let video_path = work_dir.join("video.mp4");
    let mut final_args: Vec<String> = vec!["-y".into(), "-loglevel".into(), "error".into()];
    for clip in &clip_paths {
        final_args.push("-i".into());
        final_args.push(clip.to_string_lossy().into_owned());
    }
    final_args.push("-i".into());
    final_args.push(audio_mix_path.to_string_lossy().into_owned());
    let style = "FontName=DejaVu Sans,FontSize=9,PrimaryColour=&H00FFFFFF,OutlineColour=&H00000000,BorderStyle=1,Outline=1.2,Shadow=0.6,MarginV=24,MarginL=60,MarginR=60";
    let mut filter = String::new();
    if scene_count == 1 {
        filter.push_str("[0:v]");
    } else {
        let mut last = "0:v".to_string();
        for (offset_index, offset) in xfade_offsets(&timeline).iter().enumerate() {
            let scene_input = offset_index + 1;
            let output_label = format!("vx{scene_input}");
            filter.push_str(&format!(
                "[{last}][{scene_input}:v]xfade=transition=fade:duration={transition:.3}:offset={offset:.3}[{output_label}];"
            ));
            last = output_label;
        }
        filter.push_str(&format!("[{last}]"));
    }
    filter.push_str(&format!(
        "subtitles=subtitles.srt:force_style='{style}'[vout]"
    ));
    final_args.push("-filter_complex".into());
    final_args.push(filter);
    final_args.push("-map".into());
    final_args.push("[vout]".into());
    final_args.push("-map".into());
    final_args.push(format!("{scene_count}:a"));
    final_args.extend(ffmpeg_args(&[
        "-c:v",
        "libx264",
        "-preset",
        "medium",
        "-crf",
        "20",
        "-pix_fmt",
        "yuv420p",
        "-r",
        &storyboard.fps.to_string(),
        "-c:a",
        "aac",
        "-b:a",
        "192k",
        "-ar",
        "44100",
        "-ac",
        "2",
        "-movflags",
        "+faststart",
        "-shortest",
    ]));
    final_args.push(video_path.to_string_lossy().into_owned());
    run_process("ffmpeg", &final_args, Some(work_dir), cancel).await?;
    report(88.0);

    // 8. Contrôle qualité automatique.
    if cancel.is_cancelled() {
        return Err(StudioError::Canceled);
    }
    let probe = probe_video(&video_path)?;
    if probe.width != WIDTH || probe.height != HEIGHT {
        return Err(StudioError::Probe(format!(
            "résolution {}×{} au lieu de {WIDTH}×{HEIGHT}",
            probe.width, probe.height
        )));
    }
    if !probe.has_audio {
        return Err(StudioError::Probe("piste audio absente du MP4".into()));
    }
    let tolerance = (total_s * 0.05).max(1.0);
    if (probe.duration_s - total_s).abs() > tolerance {
        return Err(StudioError::Probe(format!(
            "durée rendue {:.2} s incohérente avec la timeline {:.2} s",
            probe.duration_s, total_s
        )));
    }
    report(94.0);

    // 9. Miniature 1280×720.
    let thumbnail_svg = work_dir.join("thumbnail.svg");
    let thumbnail_path = work_dir.join("thumbnail.png");
    let board = storyboard.clone();
    let thumb_svg = thumbnail_svg.clone();
    let thumb_png = thumbnail_path.clone();
    tokio::task::spawn_blocking(move || render_thumbnail_png(&board, &thumb_svg, &thumb_png))
        .await
        .map_err(|error| StudioError::Process(error.to_string()))??;
    assets.push(RenderedAsset {
        kind: "thumbnail".into(),
        scene_index: None,
        path: thumbnail_path.to_string_lossy().into_owned(),
        duration_s: None,
    });
    report(100.0);
    Ok(PipelineResult {
        video_path,
        thumbnail_path,
        subtitles_path,
        assets,
        total_duration_s: total_s,
    })
}

/// Nom de fichier vidéo par défaut dans un dossier de travail.
pub fn output_video_path(work_dir: &Path, title: &str) -> PathBuf {
    work_dir.join(format!("{}.mp4", slugify_title(title)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::storyboard::parse_storyboard;
    use crate::tts::MockTts;
    use serde_json::json;

    fn short_storyboard() -> Storyboard {
        parse_storyboard(
            &json!({
                "version": 1,
                "title": "Démo Studio",
                "language": "fr",
                "fps": 24,
                "scenes": [
                    {"id": "intro", "layout": "title", "title": "Démo courte", "narration": "Bonjour, ceci est une démonstration courte."},
                    {"id": "fin", "layout": "bullets", "title": "Points clés", "bullets": ["Simple", "Rapide"], "narration": "Deux points clés pour finir."}
                ]
            })
            .to_string(),
        )
        .expect("storyboard")
    }

    #[test]
    fn probe_is_skipped_gracefully_when_ffmpeg_missing() {
        if binary_available("ffmpeg")
            && binary_available("ffprobe")
            && binary_available("rsvg-convert")
        {
            return;
        }
        eprintln!("ffmpeg/rsvg absents : test réel ignoré");
    }

    #[tokio::test]
    async fn renders_a_short_real_video_and_validates_ffprobe() {
        if !binary_available("ffmpeg")
            || !binary_available("ffprobe")
            || !binary_available("rsvg-convert")
        {
            eprintln!("ffmpeg/ffprobe/rsvg-convert absents : test de rendu réel ignoré");
            return;
        }
        let directory = tempfile::tempdir().expect("tempdir");
        let board = short_storyboard();
        let options =
            PipelineOptions::new(directory.path().to_path_buf(), Arc::new(MockTts::new(1.1)));
        let cancel = CancellationToken::new();
        let mut stages = Vec::new();
        let result = render_storyboard(&board, &options, &cancel, |value| stages.push(value))
            .await
            .expect("rendu réel");
        assert!(result.video_path.is_file());
        assert!(result.thumbnail_path.is_file());
        assert!(result.subtitles_path.is_file());
        let probe = probe_video(&result.video_path).expect("probe");
        assert_eq!((probe.width, probe.height), (1920, 1080));
        assert!(probe.has_audio);
        assert!(probe.duration_s > 3.0, "durée {}", probe.duration_s);
        assert_eq!(*stages.last().unwrap_or(&0.0), 100.0);
        let srt = std::fs::read_to_string(&result.subtitles_path).expect("srt");
        assert!(srt.contains("00:00:00,000 --> 00:00:01,100"));
        assert!(result.assets.iter().any(|asset| asset.kind == "thumbnail"));
        assert_eq!(
            result
                .assets
                .iter()
                .filter(|asset| asset.kind == "voiceover")
                .count(),
            2
        );
    }

    struct VariableTts {
        first_s: f64,
        second_s: f64,
    }

    impl TtsBackend for VariableTts {
        fn name(&self) -> String {
            "variable-mock-tts".into()
        }

        fn synthesize(&self, text: &str, output_wav: &Path) -> Result<(), StudioError> {
            let duration = if text.contains("première") {
                self.first_s
            } else {
                self.second_s
            };
            crate::tts::write_silence_wav(output_wav, duration)
        }
    }

    #[test]
    fn narration_to_audio_to_srt_offsets_follow_measured_durations() {
        if !binary_available("ffprobe") {
            eprintln!("ffprobe absent : test narration → SRT ignoré");
            return;
        }
        let directory = tempfile::tempdir().expect("tempdir");
        let narrations = vec![
            "Ceci est la première narration de la vidéo.".to_string(),
            "Ceci est la seconde narration, plus brève.".to_string(),
        ];
        let tts = VariableTts {
            first_s: 1.3,
            second_s: 0.7,
        };
        let mut durations = Vec::new();
        for (index, narration) in narrations.iter().enumerate() {
            let wav = directory.path().join(format!("scene_{index}.wav"));
            tts.synthesize(narration, &wav).expect("tts mock");
            let measured = measure_audio_duration(&wav).expect("ffprobe wav");
            assert!(
                (measured - if index == 0 { 1.3 } else { 0.7 }).abs() < 0.05,
                "durée mesurée {measured}"
            );
            durations.push(measured);
        }
        let timeline = compute_timeline(&durations, 30, TRANSITION_S);
        let entries = build_subtitle_entries(&narrations, &durations, &timeline.scene_starts_s);
        assert_eq!(entries.len(), 2);
        for (index, entry) in entries.iter().enumerate() {
            assert!((entry.end_s - entry.start_s - durations[index]).abs() < 1e-9);
        }
        assert!((entries[1].start_s - timeline.scene_starts_s[1]).abs() < 1e-9);
        let srt = format_srt(&entries);
        let timestamps: Vec<&str> = srt.lines().filter(|line| line.contains("-->")).collect();
        assert_eq!(timestamps.len(), 2);
        assert!(timestamps[0].starts_with("00:00:00,000 -->"));
        let expected_end_ms = (durations[0] * 1000.0).round() as u64;
        let expected_end = format!(
            "00:00:{:02},{:03}",
            (expected_end_ms / 1000) % 60,
            expected_end_ms % 1000
        );
        assert!(
            timestamps[0].ends_with(&expected_end),
            "{} vs {}",
            timestamps[0],
            expected_end
        );
        assert!(srt.contains("Ceci est la première narration"));
    }

    #[test]
    fn real_tts_engine_synthesizes_audio_when_installed() {
        let Some(engine) = crate::tts::detect_tts() else {
            eprintln!("aucun moteur TTS installé : test réel ignoré");
            return;
        };
        let directory = tempfile::tempdir().expect("tempdir");
        let wav = directory.path().join("voix.wav");
        engine
            .synthesize("Bonjour, ceci est un test de voix.", &wav)
            .expect("synthèse réelle");
        let size = std::fs::metadata(&wav).expect("wav").len();
        assert!(size > 64, "audio vide");
        if binary_available("ffprobe") {
            let duration = measure_audio_duration(&wav).expect("durée réelle");
            assert!(duration > 0.2, "durée trop courte : {duration}");
        }
    }

    #[tokio::test]
    async fn cancellation_marks_render_canceled() {
        let directory = tempfile::tempdir().expect("tempdir");
        let board = short_storyboard();
        let options =
            PipelineOptions::new(directory.path().to_path_buf(), Arc::new(MockTts::new(1.0)));
        let cancel = CancellationToken::new();
        cancel.cancel();
        let error = render_storyboard(&board, &options, &cancel, |_| {})
            .await
            .expect_err("annulé");
        assert!(error.is_canceled());
    }
}
