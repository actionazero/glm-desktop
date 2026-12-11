//! Voix locale : dictée (enregistreur + whisper) et synthèse (Piper).
//!
//! Les binaires sont détectés à l'exécution ; aucun modèle n'est embarqué.
//! Configuration : `GLM_WHISPER_MODEL` (fichier ggml), `GLM_STT_COMMAND`
//! (template contenant `{input}`), `GLM_PIPER_VOICE` (fichier .onnx).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatus {
    pub stt: Option<String>,
    pub tts: Option<String>,
    pub recorder: Option<String>,
    pub stt_ready: bool,
    pub tts_ready: bool,
}

pub fn status() -> VoiceStatus {
    let stt = find(&["whisper-cli", "whisper-cpp", "whisper"]);
    let tts = find(&["piper"]);
    let recorder = find(&["pw-record"]);
    let stt_ready = stt.is_some()
        && recorder.is_some()
        && (std::env::var_os("GLM_STT_COMMAND").is_some()
            || std::env::var_os("GLM_WHISPER_MODEL").is_some());
    let tts_ready = tts.is_some() && std::env::var_os("GLM_PIPER_VOICE").is_some();
    VoiceStatus {
        stt,
        tts,
        recorder,
        stt_ready,
        tts_ready,
    }
}

fn find(candidates: &[&str]) -> Option<String> {
    let path = std::env::var_os("PATH")?;
    for candidate in candidates {
        for directory in std::env::split_paths(&path) {
            let full = directory.join(candidate);
            if full.is_file() {
                return Some(full.to_string_lossy().into_owned());
            }
        }
    }
    None
}

/// Enregistre `seconds` secondes puis transcrit avec l'outil configuré.
pub fn dictate(seconds: u32) -> Result<String, String> {
    let status = status();
    let recorder = status
        .recorder
        .as_deref()
        .ok_or("Enregistreur introuvable (installez pipewire-tools / pw-record).")?;
    let stt = status
        .stt
        .as_deref()
        .ok_or("Transcription indisponible (installez whisper-cli).")?;

    let directory = glm_core::data_dir().join("voice");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let wav = directory.join(format!("dictee-{}.wav", glm_memory_now()));
    let seconds = seconds.clamp(1, 60);

    let mut child = Command::new(recorder)
        .args([
            "--format",
            "s16",
            "--rate",
            "16000",
            "--channels",
            "1",
            wav.to_str().unwrap_or_default(),
        ])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Enregistrement : {error}"))?;
    std::thread::sleep(Duration::from_secs(seconds as u64));
    let _ = child.kill();
    let _ = child.wait();

    if std::fs::metadata(&wav).map(|meta| meta.len()).unwrap_or(0) < 1000 {
        return Err("Aucun son capté (microphone indisponible ?).".into());
    }

    if let Ok(template) = std::env::var("GLM_STT_COMMAND") {
        let command = template.replace("{input}", &shell_quote(&wav));
        let output = Command::new("sh")
            .arg("-lc")
            .arg(command)
            .output()
            .map_err(|error| error.to_string())?;
        if !output.status.success() {
            return Err(format!(
                "Transcription échouée : {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ));
        }
        return Ok(String::from_utf8_lossy(&output.stdout).trim().to_string());
    }

    let model = std::env::var("GLM_WHISPER_MODEL")
        .map_err(|_| "Définissez GLM_WHISPER_MODEL ou GLM_STT_COMMAND.".to_string())?;
    let prefix = directory.join(format!("dictee-{}-sortie", glm_memory_now()));
    let output = Command::new(stt)
        .arg("-m")
        .arg(&model)
        .arg("-f")
        .arg(&wav)
        .arg("-nt")
        .arg("-otxt")
        .arg("-of")
        .arg(&prefix)
        .output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "whisper a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let text_path = PathBuf::from(format!("{}.txt", prefix.to_string_lossy()));
    let text = std::fs::read_to_string(&text_path).map_err(|error| error.to_string())?;

    let _ = std::fs::remove_file(&wav);
    let _ = std::fs::remove_file(&text_path);
    Ok(text.trim().to_string())
}

/// Synthèse vocale Piper, jouée localement.
pub fn speak(text: &str) -> Result<(), String> {
    let status = status();
    let piper = status
        .tts
        .as_deref()
        .ok_or("Piper introuvable (installez piper).")?;
    let voice = std::env::var("GLM_PIPER_VOICE")
        .map_err(|_| "Définissez GLM_PIPER_VOICE (fichier .onnx).".to_string())?;

    let directory = glm_core::data_dir().join("voice");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let wav = directory.join(format!("lecture-{}.wav", glm_memory_now()));

    let mut child = Command::new(piper)
        .args(["--model", &voice, "--output_file"])
        .arg(&wav)
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Piper : {error}"))?;
    if let Some(stdin) = child.stdin.as_mut() {
        use std::io::Write;
        let _ = stdin.write_all(text.as_bytes());
    }
    let output = child
        .wait_with_output()
        .map_err(|error| error.to_string())?;
    if !output.status.success() {
        return Err(format!(
            "Piper a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    let played = Command::new("aplay")
        .arg(&wav)
        .status()
        .map_err(|error| format!("aplay : {error}"))?;
    let _ = std::fs::remove_file(&wav);
    if !played.success() {
        return Err("Lecture audio impossible (aplay).".into());
    }
    Ok(())
}

fn shell_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "'\\''"))
}

fn glm_memory_now() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_reports_missing_binaries_without_panicking() {
        let status = status();
        assert!(status.stt.is_none() || !status.stt.as_deref().unwrap().is_empty());
        assert_eq!(
            status.stt_ready,
            status.stt.is_some()
                && status.recorder.is_some()
                && (std::env::var_os("GLM_STT_COMMAND").is_some()
                    || std::env::var_os("GLM_WHISPER_MODEL").is_some())
        );
    }

    #[test]
    fn shell_quoting_is_safe() {
        assert_eq!(shell_quote(Path::new("/tmp/a b.wav")), "'/tmp/a b.wav'");
    }
}
