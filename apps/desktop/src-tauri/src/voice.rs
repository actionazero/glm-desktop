//! Voix locale : dictée (Superwhisper / whisper-cli / commande) et synthèse Piper.
//!
//! Superwhisper est le moteur privilégié sur Omarchy : l'application enregistre
//! un WAV avec `pw-record`, le fait transcrire par le service `superwhisper`
//! puis lit le résultat via `superwhisper read`. Les moteurs whisper-cli et
//! commande personnalisée restent disponibles en repli.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::Serialize;
use serde_json::Value;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatus {
    pub stt: Option<String>,
    pub tts: Option<String>,
    pub recorder: Option<String>,
    pub stt_ready: bool,
    pub tts_ready: bool,
}

#[derive(Debug, Clone, Default)]
pub struct VoiceConfig {
    pub provider: String,
    pub whisper_model: Option<String>,
    pub stt_command: Option<String>,
    pub piper_voice: Option<String>,
    /// Réglages du mode conversation (VAD, silence, Piper), bornés.
    pub settings: glm_voice::VoiceSettings,
}

impl VoiceConfig {
    pub fn from_env() -> Self {
        Self {
            provider: std::env::var("GLM_STT_PROVIDER").unwrap_or_else(|_| "auto".into()),
            whisper_model: std::env::var("GLM_WHISPER_MODEL")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            stt_command: std::env::var("GLM_STT_COMMAND")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            piper_voice: std::env::var("GLM_PIPER_VOICE")
                .ok()
                .filter(|value| !value.trim().is_empty()),
            settings: glm_voice::VoiceSettings::default(),
        }
    }

    pub fn load(db: &glm_memory::Db) -> Self {
        let setting = |key: &str| {
            db.get_setting(key)
                .ok()
                .flatten()
                .map(|value| value.trim().to_string())
                .filter(|value| !value.is_empty())
        };
        let mut config = Self::from_env();
        if let Some(value) = setting("voice.sttProvider") {
            config.provider = value;
        }
        if let Some(value) = setting("voice.whisperModel") {
            config.whisper_model = Some(value);
        }
        if let Some(value) = setting("voice.sttCommand") {
            config.stt_command = Some(value);
        }
        if let Some(value) = setting("voice.piperVoice") {
            config.piper_voice = Some(value);
        }
        let values = [
            ("voice.vadSensitivity", setting("voice.vadSensitivity")),
            ("voice.silenceMs", setting("voice.silenceMs")),
            ("voice.lengthScale", setting("voice.lengthScale")),
            ("voice.volume", setting("voice.volume")),
            ("voice.bargeIn", setting("voice.bargeIn")),
        ];
        config.settings = glm_voice::VoiceSettings::from_pairs(
            values.iter().map(|(key, value)| (*key, value.as_deref())),
        );
        config
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Engine {
    Superwhisper(String),
    Whisper(String, String),
    Custom(String),
}

fn superwhisper_binary() -> Option<String> {
    find(&["superwhisper"])
}

fn whisper_binary() -> Option<String> {
    find(&["whisper-cli", "whisper-cpp", "whisper"])
}

/// Liste les voix Piper .onnx installées (chemins complets triés).
pub fn installed_piper_voices() -> Vec<String> {
    let mut voices: Vec<String> = Vec::new();
    let directory = glm_core::data_dir().join("tts").join("voices");
    if let Ok(entries) = std::fs::read_dir(directory) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .and_then(|value| value.to_str())
                .map(|value| value.eq_ignore_ascii_case("onnx"))
                .unwrap_or(false)
            {
                voices.push(path.to_string_lossy().into_owned());
            }
        }
    }
    voices.sort();
    voices
}

pub(crate) fn piper_binary() -> Option<String> {
    find(&["piper"]).or_else(|| {
        let home = std::env::var_os("HOME")?;
        let home = PathBuf::from(home);
        let candidates = [
            home.join(".local/bin/piper"),
            home.join(".local/share/uv/tools/piper-tts/bin/piper"),
        ];
        candidates
            .into_iter()
            .find(|path| path.is_file())
            .map(|path| path.to_string_lossy().into_owned())
    })
}

/// Enregistreur micro utilisé pour la dictée et le mode conversation.
pub(crate) fn recorder_binary() -> Option<String> {
    find(&["pw-record"])
}

/// Microphone sélectionné dans Superwhisper (mode conversation).
pub(crate) fn configured_input_device(config: &VoiceConfig) -> Option<String> {
    match resolve_engine(config) {
        Ok(Engine::Superwhisper(binary)) => superwhisper_input_device(&binary),
        _ => None,
    }
}

/// Voix Piper : réglage explicite, sinon première voix .onnx installée par
/// l'application dans `~/.local/share/glm-desktop/tts/voices`.
pub(crate) fn piper_voice(config: &VoiceConfig) -> Option<PathBuf> {
    if let Some(value) = config.piper_voice.as_deref() {
        let path = PathBuf::from(value);
        if path.is_file() {
            return Some(path);
        }
    }
    let directory = glm_core::data_dir().join("tts").join("voices");
    let mut voices: Vec<PathBuf> = std::fs::read_dir(directory)
        .ok()?
        .filter_map(Result::ok)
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

fn resolve_engine(config: &VoiceConfig) -> Result<Engine, String> {
    let superwhisper = superwhisper_binary();
    let whisper = whisper_binary();
    let provider = config.provider.trim().to_lowercase();
    let explicit = |name: &str| provider == name || provider == format!("{name}-local");
    if explicit("superwhisper") {
        let path = superwhisper.ok_or(
            "Superwhisper introuvable. Installez-le depuis Omarchy ou choisissez whisper-cli.",
        )?;
        return Ok(Engine::Superwhisper(path));
    }
    if explicit("whisper") {
        let binary = whisper.ok_or("whisper-cli introuvable.")?;
        let model = config
            .whisper_model
            .clone()
            .ok_or("Choisissez un modèle Whisper (ggml).")?;
        return Ok(Engine::Whisper(binary, model));
    }
    if explicit("custom") || provider == "commande" {
        let command = config
            .stt_command
            .clone()
            .ok_or("Renseignez une commande STT personnalisée contenant {input}.")?;
        return Ok(Engine::Custom(command));
    }
    // auto : Superwhisper d'abord, puis whisper-cli, puis commande.
    if let Some(path) = superwhisper {
        return Ok(Engine::Superwhisper(path));
    }
    if let (Some(binary), Some(model)) = (whisper, config.whisper_model.clone()) {
        return Ok(Engine::Whisper(binary, model));
    }
    if let Some(command) = config.stt_command.clone() {
        return Ok(Engine::Custom(command));
    }
    Err(
        "Aucun moteur de dictée. Activez Superwhisper (Omarchy) ou configurez whisper-cli dans Réglages → Voix."
            .into(),
    )
}

pub fn status(config: &VoiceConfig) -> VoiceStatus {
    let recorder = find(&["pw-record"]);
    let tts = piper_binary();
    let voice = piper_voice(config);
    let (stt, stt_ready) = match resolve_engine(config) {
        Ok(Engine::Superwhisper(path)) => (Some(path), recorder.is_some()),
        Ok(Engine::Whisper(path, _)) => (Some(path), recorder.is_some()),
        Ok(Engine::Custom(_)) => (Some("commande personnalisée".into()), recorder.is_some()),
        Err(_) => (None, false),
    };
    let tts_ready = tts.is_some() && voice.is_some();
    VoiceStatus {
        stt,
        tts,
        recorder,
        stt_ready,
        tts_ready,
    }
}

pub(crate) fn find(candidates: &[&str]) -> Option<String> {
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

/// Enregistre `seconds` secondes puis transcrit avec le moteur choisi.
pub fn dictate(config: &VoiceConfig, seconds: u32) -> Result<String, String> {
    let recorder = find(&["pw-record"])
        .ok_or("Enregistreur introuvable (installez pipewire-tools / pw-record).")?;
    let engine = resolve_engine(config)?;
    let directory = glm_core::data_dir().join("voice");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let wav = directory.join(format!("dictee-{}.wav", glm_memory_now()));
    let seconds = seconds.clamp(1, 60);

    let input_device = match &engine {
        Engine::Superwhisper(binary) => superwhisper_input_device(binary),
        _ => None,
    };
    let mut recorder_command = Command::new(recorder);
    recorder_command.args(["--format", "s16", "--rate", "16000", "--channels", "1"]);
    if let Some(device) = input_device.as_deref() {
        recorder_command.args(["--target", device]);
    }
    let mut child = recorder_command
        .arg(wav.to_str().unwrap_or_default())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|error| format!("Enregistrement : {error}"))?;
    std::thread::sleep(Duration::from_secs(seconds as u64));
    stop_recorder(&mut child);

    if std::fs::metadata(&wav).map(|meta| meta.len()).unwrap_or(0) < 1000 {
        return Err("Aucun son capté (microphone indisponible ?).".into());
    }

    let result = match engine {
        Engine::Superwhisper(binary) => superwhisper_transcribe(&binary, &wav),
        Engine::Custom(template) => custom_transcribe(&template, &wav),
        Engine::Whisper(binary, model) => whisper_transcribe(&binary, &model, &wav, &directory),
    };
    if std::env::var_os("GLM_VOICE_DEBUG").is_some() {
        eprintln!("GLM_VOICE_WAV={}", wav.display());
    } else {
        let _ = std::fs::remove_file(&wav);
    }
    result
}

/// Microphone sélectionné dans Superwhisper, pour enregistrer exactement le
/// même flux que la dictée système.
fn superwhisper_input_device(binary: &str) -> Option<String> {
    let output = Command::new(binary).args(["audio", "show"]).output().ok()?;
    if !output.status.success() {
        return None;
    }
    let value: Value = serde_json::from_slice(&output.stdout).ok()?;
    value
        .get("devices")
        .and_then(Value::as_array)
        .and_then(|devices| {
            devices.iter().find_map(|device| {
                if device.get("selected").and_then(Value::as_bool) == Some(true) {
                    device
                        .get("name")
                        .and_then(Value::as_str)
                        .map(str::to_string)
                } else {
                    None
                }
            })
        })
}

/// Arrête `pw-record` proprement (SIGINT) pour qu'il finalise l'en-tête WAV.
/// Un SIGKILL laisse une taille de données à 0 : Superwhisper ne lit alors
/// aucun échantillon et répond « No speech detected ».
#[cfg(unix)]
fn stop_recorder(child: &mut std::process::Child) {
    let pid = child.id();
    let _ = Command::new("kill")
        .args(["-INT", &pid.to_string()])
        .status();
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(50));
            }
            _ => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

#[cfg(not(unix))]
fn stop_recorder(child: &mut std::process::Child) {
    let _ = child.kill();
    let _ = child.wait();
}

fn superwhisper_transcribe(binary: &str, wav: &Path) -> Result<String, String> {
    let output = Command::new(binary)
        .arg("transcribe")
        .arg(wav)
        .output()
        .map_err(|error| format!("Superwhisper : {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "Superwhisper a échoué : {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let started: Value =
        serde_json::from_slice(&output.stdout).map_err(|_| "Réponse Superwhisper invalide.")?;
    if started.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(format!(
            "Superwhisper a refusé la transcription : {}",
            stdout_text(&output.stdout)
        ));
    }
    let session = started
        .get("session_id")
        .and_then(Value::as_u64)
        .ok_or("Session Superwhisper absente.")?;

    let deadline = Instant::now() + Duration::from_secs(45);
    loop {
        let read = Command::new(binary)
            .arg("read")
            .output()
            .map_err(|error| format!("Superwhisper : {error}"))?;
        if read.status.success() {
            if let Ok(value) = serde_json::from_slice::<Value>(&read.stdout) {
                let current = value.get("session_id").and_then(Value::as_u64);
                if current == Some(session) {
                    let text = value
                        .get("text")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .trim()
                        .to_string();
                    if !text.is_empty() {
                        return Ok(text);
                    }
                    if let Some(warning) = value.get("warning").and_then(Value::as_str) {
                        return Err(superwhisper_warning(warning));
                    }
                }
            }
        }
        if Instant::now() >= deadline {
            return Err("Superwhisper n'a pas renvoyé de transcription (délai dépassé).".into());
        }
        std::thread::sleep(Duration::from_millis(250));
    }
}

fn custom_transcribe(template: &str, wav: &Path) -> Result<String, String> {
    let command = template.replace("{input}", &shell_quote(wav));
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
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn whisper_transcribe(
    binary: &str,
    model: &str,
    wav: &Path,
    directory: &Path,
) -> Result<String, String> {
    let prefix = directory.join(format!("dictee-{}-sortie", glm_memory_now()));
    let output = Command::new(binary)
        .arg("-m")
        .arg(model)
        .arg("-f")
        .arg(wav)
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
    let _ = std::fs::remove_file(&text_path);
    Ok(text.trim().to_string())
}

/// Chemin de la voix Piper effective (réglage ou première voix installée).
pub(crate) fn piper_voice_path(config: &VoiceConfig) -> Option<PathBuf> {
    piper_voice(config)
}

/// Synthèse vocale Piper dans un fichier WAV.
///
/// `--length-scale` règle la vitesse (0.5 = rapide, 2 = lent) et `--volume`
/// le gain. Ces réglages viennent de Réglages → Voix et sont bornés par
/// [`glm_voice::VoiceSettings`].
pub(crate) fn synthesize_wav(config: &VoiceConfig, text: &str, wav: &Path) -> Result<(), String> {
    let piper = piper_binary().ok_or("Piper introuvable (installez piper-tts).")?;
    let voice = piper_voice(config).ok_or("Aucune voix Piper .onnx trouvée (Réglages → Voix).")?;
    let settings = config.settings.sanitized();

    let mut child = Command::new(piper)
        .arg("-m")
        .arg(&voice)
        .arg("-f")
        .arg(wav)
        .arg("--length-scale")
        .arg(format!("{:.2}", settings.length_scale))
        .arg("--volume")
        .arg(format!("{:.2}", settings.volume))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Piper : {error}"))?;
    {
        use std::io::Write;
        if let Some(mut stdin) = child.stdin.take() {
            stdin
                .write_all(text.as_bytes())
                .map_err(|error| format!("Piper (entrée) : {error}"))?;
        }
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
    if std::fs::metadata(wav).map(|meta| meta.len()).unwrap_or(0) < 64 {
        return Err("Piper n'a produit aucun audio.".into());
    }
    Ok(())
}

/// Transcrit un WAV avec le moteur de dictée résolu (Superwhisper prioritaire).
pub(crate) fn transcribe_wav(config: &VoiceConfig, wav: &Path) -> Result<String, String> {
    let engine = resolve_engine(config)?;
    let directory = wav.parent().unwrap_or_else(|| Path::new("."));
    match engine {
        Engine::Superwhisper(binary) => superwhisper_transcribe(&binary, wav),
        Engine::Custom(template) => custom_transcribe(&template, wav),
        Engine::Whisper(binary, model) => whisper_transcribe(&binary, &model, wav, directory),
    }
}

/// Synthèse vocale Piper, jouée localement (lecture simple, non annulable).
///
/// Le mode conversation et la lecture au fil de l'eau passent par
/// `conversation::VoiceEngine`, qui contrôle les PID et permet le barge-in.
pub fn speak(config: &VoiceConfig, text: &str) -> Result<(), String> {
    let directory = glm_core::data_dir().join("voice");
    std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
    let wav = directory.join(format!("lecture-{}.wav", glm_memory_now()));
    synthesize_wav(config, text, &wav)?;

    let played = Command::new("aplay")
        .arg("-q")
        .arg(&wav)
        .status()
        .map_err(|error| format!("aplay : {error}"))?;
    let _ = std::fs::remove_file(&wav);
    if !played.success() {
        return Err("Lecture audio impossible (aplay).".into());
    }
    Ok(())
}

/// Traduit les avertissements Superwhisper en message actionnable.
fn superwhisper_warning(warning: &str) -> String {
    let lower = warning.to_lowercase();
    if lower.contains("no speech") {
        "Aucune parole détectée. Parlez pendant l'enregistrement (vérifiez le microphone dans Superwhisper), puis réessayez."
            .to_string()
    } else {
        format!("Superwhisper : {warning}")
    }
}

fn stdout_text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().to_string()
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
    fn status_reports_ready_state_without_panicking() {
        let config = VoiceConfig::from_env();
        let status = status(&config);
        assert!(status.stt.is_none() || !status.stt.as_deref().unwrap().is_empty());
        assert_eq!(
            status.tts_ready,
            status.tts.is_some() && piper_voice(&config).is_some()
        );
    }

    #[test]
    fn translates_no_speech_warning() {
        let message = superwhisper_warning("No speech detected");
        assert!(message.contains("Aucune parole détectée"));
        assert!(message.contains("microphone"));
        assert_eq!(
            superwhisper_warning("model unavailable"),
            "Superwhisper : model unavailable"
        );
    }

    #[test]
    fn parses_superwhisper_start_and_result() {
        let start: Value = serde_json::from_str(r#"{"ok":true,"session_id":7}"#).expect("json");
        assert_eq!(start.get("session_id").and_then(Value::as_u64), Some(7));
        let result: Value =
            serde_json::from_str(r#"{"session_id":7,"text":"Bonjour Omarchy","warning":null}"#)
                .expect("json");
        assert_eq!(
            result.get("text").and_then(Value::as_str),
            Some("Bonjour Omarchy")
        );
    }

    #[test]
    fn auto_prefers_superwhisper_when_available() {
        // La machine de test expose superwhisper ; sinon le test reste valide
        // en vérifiant que la résolution ne panique pas.
        let config = VoiceConfig {
            provider: "auto".into(),
            ..VoiceConfig::default()
        };
        let resolved = resolve_engine(&config);
        if superwhisper_binary().is_some() {
            assert!(matches!(resolved, Ok(Engine::Superwhisper(_))));
        }
    }

    #[test]
    #[ignore = "nécessite un microphone et Superwhisper"]
    fn records_live_dictation() {
        let config = VoiceConfig::from_env();
        let text = dictate(&config, 5).expect("dictée");
        println!("TRANSCRIPTION={text}");
        assert!(!text.trim().is_empty());
    }

    #[test]
    #[ignore = "nécessite Piper, une voix .onnx et une sortie audio"]
    fn speaks_with_installed_piper() {
        let config = VoiceConfig::from_env();
        let status = status(&config);
        assert!(status.tts_ready, "Piper ou voix .onnx manquant");
        speak(&config, "Bonjour, je suis GLM.").expect("synthèse");
    }

    #[test]
    #[ignore = "nécessite Superwhisper et GLM_TEST_AUDIO (fichier WAV)"]
    fn transcribes_audio_with_superwhisper() {
        let audio = std::env::var("GLM_TEST_AUDIO").expect("GLM_TEST_AUDIO");
        let binary = superwhisper_binary().expect("superwhisper");
        let text = superwhisper_transcribe(&binary, Path::new(&audio)).expect("transcription");
        assert!(
            text.to_lowercase().contains("country") || text.to_lowercase().contains("pays"),
            "texte : {text}"
        );
    }

    #[test]
    fn shell_quoting_is_safe() {
        assert_eq!(shell_quote(Path::new("/tmp/a b.wav")), "'/tmp/a b.wav'");
    }
}
