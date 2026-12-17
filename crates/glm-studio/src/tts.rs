//! Moteur TTS du Studio : stack voix locale Piper (export WAV), repli
//! `edge-tts`, détection à l'exécution et backend factice pour les tests.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::error::StudioError;

/// Moteur TTS synthétisant un texte vers un fichier WAV.
pub trait TtsBackend: Send + Sync {
    fn name(&self) -> String;
    fn synthesize(&self, text: &str, output_wav: &Path) -> Result<(), StudioError>;
}

/// Famille de moteur détecté.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TtsKind {
    Piper,
    EdgeTts,
}

/// Moteur TTS détecté avec ses paramètres publics (aucun secret).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DetectedTts {
    pub kind: TtsKind,
    pub binary: String,
    pub voice: String,
    pub label: String,
}

impl TtsBackend for DetectedTts {
    fn name(&self) -> String {
        self.label.clone()
    }

    fn synthesize(&self, text: &str, output_wav: &Path) -> Result<(), StudioError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(StudioError::Tts("texte de narration vide".into()));
        }
        if let Some(parent) = output_wav.parent() {
            std::fs::create_dir_all(parent)?;
        }
        match self.kind {
            TtsKind::Piper => synthesize_piper(&self.binary, &self.voice, text, output_wav),
            TtsKind::EdgeTts => synthesize_edge(&self.binary, &self.voice, text, output_wav),
        }
    }
}

fn synthesize_piper(
    piper: &str,
    voice: &str,
    text: &str,
    output_wav: &Path,
) -> Result<(), StudioError> {
    let mut child = Command::new(piper)
        .arg("-m")
        .arg(voice)
        .arg("-f")
        .arg(output_wav)
        .arg("--length-scale")
        .arg("1.00")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| StudioError::Tts(format!("Piper : {error}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(text.as_bytes())
            .map_err(|error| StudioError::Tts(format!("Piper (entrée) : {error}")))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|error| StudioError::Tts(format!("Piper : {error}")))?;
    if !output.status.success() {
        return Err(StudioError::Tts(format!(
            "Piper a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let size = std::fs::metadata(output_wav)
        .map(|meta| meta.len())
        .unwrap_or(0);
    if size < 64 {
        return Err(StudioError::Tts("Piper n'a produit aucun audio".into()));
    }
    Ok(())
}

fn synthesize_edge(
    edge_tts: &str,
    voice: &str,
    text: &str,
    output_wav: &Path,
) -> Result<(), StudioError> {
    let mp3 = output_wav.with_extension("mp3");
    let output = Command::new(edge_tts)
        .args(["--voice", voice, "--text", text, "--write-media"])
        .arg(&mp3)
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .output()
        .map_err(|error| StudioError::Tts(format!("edge-tts : {error}")))?;
    if !output.status.success() {
        let _ = std::fs::remove_file(&mp3);
        return Err(StudioError::Tts(format!(
            "edge-tts a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let convert = Command::new("ffmpeg")
        .args(["-y", "-loglevel", "error", "-i"])
        .arg(&mp3)
        .args(["-ar", "44100", "-ac", "2", "-c:a", "pcm_s16le"])
        .arg(output_wav)
        .output()
        .map_err(|error| StudioError::Tts(format!("ffmpeg (conversion TTS) : {error}")))?;
    let _ = std::fs::remove_file(&mp3);
    if !convert.status.success() {
        return Err(StudioError::Tts(format!(
            "conversion edge-tts impossible : {}",
            String::from_utf8_lossy(&convert.stderr).trim()
        )));
    }
    let size = std::fs::metadata(output_wav)
        .map(|meta| meta.len())
        .unwrap_or(0);
    if size < 64 {
        return Err(StudioError::Tts("edge-tts n'a produit aucun audio".into()));
    }
    Ok(())
}

fn find_binary(names: &[&str], fallbacks: &[PathBuf]) -> Option<String> {
    let path = std::env::var_os("PATH").unwrap_or_default();
    for name in names {
        for directory in std::env::split_paths(&path) {
            let candidate = directory.join(name);
            if candidate.is_file() {
                return Some(candidate.to_string_lossy().into_owned());
            }
        }
    }
    fallbacks
        .iter()
        .find(|path| path.is_file())
        .map(|path| path.to_string_lossy().into_owned())
}

fn home_dir() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

fn piper_voice_file() -> Option<PathBuf> {
    if let Some(value) = std::env::var_os("GLM_PIPER_VOICE") {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    let directory = glm_core::data_dir().join("tts").join("voices");
    let mut voices: Vec<PathBuf> = std::fs::read_dir(directory)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.extension()
                .and_then(|value| value.to_str())
                .map(|value| value.eq_ignore_ascii_case("onnx"))
                .unwrap_or(false)
        })
        .collect();
    voices.sort();
    voices.into_iter().next()
}

/// Détecte le moteur TTS actif : stack Piper locale de l'app (export WAV),
/// sinon `edge-tts`.
pub fn detect_tts() -> Option<DetectedTts> {
    let home = home_dir();
    let piper_fallbacks: Vec<PathBuf> = home
        .as_ref()
        .map(|home| {
            vec![
                home.join(".local/bin/piper"),
                home.join(".local/share/uv/tools/piper-tts/bin/piper"),
            ]
        })
        .unwrap_or_default();
    if let (Some(binary), Some(voice)) = (
        find_binary(&["piper"], &piper_fallbacks),
        piper_voice_file(),
    ) {
        let voice_name = voice
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_else(|| "voix".into());
        let label = format!("Piper ({voice_name})");
        return Some(DetectedTts {
            kind: TtsKind::Piper,
            binary,
            voice: voice.to_string_lossy().into_owned(),
            label,
        });
    }
    let edge_fallbacks: Vec<PathBuf> = home
        .as_ref()
        .map(|home| vec![home.join(".local/bin/edge-tts")])
        .unwrap_or_default();
    if let Some(binary) = find_binary(&["edge-tts"], &edge_fallbacks) {
        let voice = std::env::var("GLM_STUDIO_EDGE_VOICE")
            .ok()
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| "fr-FR-DeniseNeural".to_string());
        let label = format!("edge-tts ({voice})");
        return Some(DetectedTts {
            kind: TtsKind::EdgeTts,
            binary,
            voice,
            label,
        });
    }
    None
}

/// Écrit un WAV PCM 16 bits mono 44,1 kHz silencieux (tests et secours).
pub fn write_silence_wav(path: &Path, duration_s: f64) -> Result<(), StudioError> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let sample_rate: u32 = 44_100;
    let samples = (duration_s.max(0.05) * sample_rate as f64).round() as u32;
    let data_bytes = samples.saturating_mul(2);
    let mut bytes = Vec::with_capacity(44 + data_bytes as usize);
    bytes.extend_from_slice(b"RIFF");
    bytes.extend_from_slice(&(36u32 + data_bytes).to_le_bytes());
    bytes.extend_from_slice(b"WAVE");
    bytes.extend_from_slice(b"fmt ");
    bytes.extend_from_slice(&16u32.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&1u16.to_le_bytes());
    bytes.extend_from_slice(&sample_rate.to_le_bytes());
    bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
    bytes.extend_from_slice(&2u16.to_le_bytes());
    bytes.extend_from_slice(&16u16.to_le_bytes());
    bytes.extend_from_slice(b"data");
    bytes.extend_from_slice(&data_bytes.to_le_bytes());
    bytes.resize(44 + data_bytes as usize, 0);
    std::fs::write(path, bytes)?;
    Ok(())
}

/// Backend factice déterministe pour les tests (WAV silencieux).
#[derive(Debug, Clone)]
pub struct MockTts {
    pub name: String,
    pub duration_s: f64,
}

impl MockTts {
    pub fn new(duration_s: f64) -> Self {
        Self {
            name: format!("mock-tts ({duration_s:.2} s)"),
            duration_s,
        }
    }
}

impl TtsBackend for MockTts {
    fn name(&self) -> String {
        self.name.clone()
    }

    fn synthesize(&self, _text: &str, output_wav: &Path) -> Result<(), StudioError> {
        write_silence_wav(output_wav, self.duration_s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_a_valid_silence_wav() {
        let directory = tempfile::tempdir().expect("tempdir");
        let wav = directory.path().join("silence.wav");
        write_silence_wav(&wav, 0.5).expect("wav");
        let bytes = std::fs::read(&wav).expect("read");
        assert_eq!(&bytes[0..4], b"RIFF");
        assert_eq!(&bytes[8..12], b"WAVE");
        assert!(bytes.len() > 44 + 40_000);
    }

    #[test]
    fn mock_tts_writes_requested_duration() {
        let directory = tempfile::tempdir().expect("tempdir");
        let wav = directory.path().join("mock.wav");
        let mock = MockTts::new(1.25);
        mock.synthesize("bonjour", &wav).expect("mock");
        assert!(mock.name().contains("mock"));
        let bytes = std::fs::read(&wav).expect("read");
        let data = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
        let seconds = data as f64 / 2.0 / 44_100.0;
        assert!((seconds - 1.25).abs() < 0.02, "{seconds}");
    }
}
