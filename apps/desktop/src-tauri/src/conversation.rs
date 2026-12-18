//! Mode conversation : écoute continue, VAD, transcription et lecture Piper.
//!
//! Architecture audio (M11) :
//!
//! ```text
//! pw-record (raw s16, 16 kHz, mono)
//!   └─ boucle de capture (20 ms par trame)
//!        ├─ VAD énergétique réglable → segment WAV (pré-roll de 300 ms)
//!        ├─ transcription (Superwhisper) dans un fil dédié → voice://transcript
//!        └─ pendant la lecture : VAD de barge-in → interruption Piper/aplay
//!
//! voice_speak_push(delta) → SentenceStream → file de phrases
//!   └─ fil de lecture : piper → WAV → aplay (PID contrôlé, annulable)
//! ```
//!
//! Les réglages Piper (vitesse, volume) sont relus à chaque phrase et les
//! réglages de capture (VAD, silence) au démarrage de l'écoute. Aucun secret
//! n'est stocké en base.

use std::collections::VecDeque;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use glm_voice::{
    pcm16_from_le_bytes, rms, split_sentences, EnergyVad, SentenceStream, VadEvent, VoiceModeState,
    VoiceSettings,
};
use serde::Serialize;
use tauri::{AppHandle, Emitter};
use tokio_util::sync::CancellationToken;

use crate::voice::{self, VoiceConfig};

pub const EVENT_VOICE_STATE: &str = "voice://state";
pub const EVENT_VOICE_TRANSCRIPT: &str = "voice://transcript";
pub const EVENT_VOICE_LEVEL: &str = "voice://level";

/// Taux d'échantillonnage de la capture et de la lecture.
const SAMPLE_RATE: u32 = 16_000;
/// Durée d'une trame du VAD.
const FRAME_MS: u32 = 20;
const FRAME_SAMPLES: usize = (SAMPLE_RATE as usize / 1_000) * FRAME_MS as usize;
const FRAME_BYTES: usize = FRAME_SAMPLES * 2;
/// Pré-roll conservé avant le début de parole (les attaques sont douces).
const PRE_ROLL_FRAMES: usize = 15; // 300 ms
/// Segment minimal transcrit (évite les toux et claquements).
const MIN_SEGMENT_FRAMES: usize = 18; // 360 ms
/// La lecture est sondée à cette fréquence pour pouvoir être tuée vite.
const PLAYBACK_POLL: Duration = Duration::from_millis(30);
/// Fréquence d'émission du niveau micro.
const LEVEL_INTERVAL: Duration = Duration::from_millis(100);

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|error| error.into_inner())
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_millis() as i64)
        .unwrap_or(0)
}

fn unique_suffix() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|value| value.as_nanos())
        .unwrap_or(0)
}

// --------------------------------------------------------------------------
// Payloads IPC
// --------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceStatePayload {
    pub state: VoiceModeState,
    pub active: bool,
    pub barge_in: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceTranscriptPayload {
    pub text: String,
    #[serde(rename = "final")]
    pub is_final: bool,
    pub at: i64,
}

#[derive(Debug, Clone, Serialize)]
pub struct VoiceLevelPayload {
    pub level: f32,
}

/// Statut renvoyé par les commandes et affiché par l'UI.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceSessionStatus {
    pub active: bool,
    pub state: VoiceModeState,
    pub level: f32,
    pub speaking: bool,
    pub pending: usize,
    pub transcript: Option<String>,
    pub error: Option<String>,
}

// --------------------------------------------------------------------------
// État partagé
// --------------------------------------------------------------------------

struct EngineState {
    active: bool,
    mode: VoiceModeState,
    transcript: Option<String>,
    error: Option<String>,
}

struct CaptureSession {
    cancel: CancellationToken,
    thread: Option<std::thread::JoinHandle<()>>,
}

struct PlaybackInner {
    generation: u64,
    worker: Option<u64>,
    queue: VecDeque<String>,
    stream: SentenceStream,
    current_pid: Option<u32>,
    speaking: bool,
}

/// Moteur voix partagé par les commandes Tauri.
pub struct VoiceEngine {
    db: Arc<glm_memory::Db>,
    state: Mutex<EngineState>,
    level: AtomicU32,
    session: Mutex<Option<CaptureSession>>,
    playback: Mutex<PlaybackInner>,
    /// Voix Piper du bot actif (prioritaire sur le réglage global).
    voice_override: Mutex<Option<String>>,
}

impl VoiceEngine {
    pub fn new(db: Arc<glm_memory::Db>) -> Self {
        Self {
            db,
            state: Mutex::new(EngineState {
                active: false,
                mode: VoiceModeState::Idle,
                transcript: None,
                error: None,
            }),
            level: AtomicU32::new(0.0f32.to_bits()),
            session: Mutex::new(None),
            playback: Mutex::new(PlaybackInner {
                generation: 0,
                worker: None,
                queue: VecDeque::new(),
                stream: SentenceStream::default(),
                current_pid: None,
                speaking: false,
            }),
            voice_override: Mutex::new(None),
        }
    }

    /// Assigne la voix Piper du bot actif pour les lectures suivantes.
    pub fn set_voice_override(&self, voice: Option<String>) {
        let voice = voice
            .map(|value| value.trim().to_string())
            .filter(|value| !value.is_empty());
        *lock(&self.voice_override) = voice;
    }

    fn config(&self) -> VoiceConfig {
        let mut config = VoiceConfig::load(&self.db);
        if let Some(voice) = lock(&self.voice_override).clone() {
            config.piper_voice = Some(voice);
        }
        config
    }

    pub fn status(&self) -> VoiceSessionStatus {
        let state = lock(&self.state);
        let playback = lock(&self.playback);
        VoiceSessionStatus {
            active: state.active,
            state: state.mode,
            level: f32::from_bits(self.level.load(Ordering::Relaxed)),
            speaking: playback.speaking,
            pending: playback.queue.len(),
            transcript: state.transcript.clone(),
            error: state.error.clone(),
        }
    }

    fn is_active(&self) -> bool {
        lock(&self.state).active
    }

    fn emit_state(
        &self,
        app: &Option<AppHandle>,
        mode: VoiceModeState,
        barge_in: bool,
        error: Option<String>,
    ) {
        let active = {
            let mut state = lock(&self.state);
            if state.mode == mode && state.error == error {
                return;
            }
            state.mode = mode;
            state.error = error.clone();
            state.active
        };
        if let Some(app) = app {
            let _ = app.emit(
                EVENT_VOICE_STATE,
                VoiceStatePayload {
                    state: mode,
                    active,
                    barge_in,
                    error,
                },
            );
        }
    }

    fn emit_level(&self, app: &Option<AppHandle>, level: f32) {
        self.level.store(level.to_bits(), Ordering::Relaxed);
        if let Some(app) = app {
            let _ = app.emit(EVENT_VOICE_LEVEL, VoiceLevelPayload { level });
        }
    }

    /// Démarre l'écoute continue. Idempotent : un second appel renvoie le
    /// statut courant sans ouvrir un deuxième `pw-record`.
    pub fn start(self: &Arc<Self>, app: Option<AppHandle>) -> Result<VoiceSessionStatus, String> {
        if self.is_active() {
            return Ok(self.status());
        }
        let config = self.config();
        if voice::recorder_binary().is_none() {
            return Err("Enregistreur introuvable (installez pipewire-tools / pw-record).".into());
        }
        if !voice::status(&config).stt_ready {
            return Err(
                "Aucun moteur de dictée prêt. Activez Superwhisper dans Réglages → Voix.".into(),
            );
        }

        {
            let mut state = lock(&self.state);
            state.active = true;
            state.error = None;
        }
        self.emit_state(&app, VoiceModeState::Listening, false, None);

        let cancel = CancellationToken::new();
        let engine = self.clone();
        let thread_cancel = cancel.clone();
        let thread_app = app.clone();
        let thread = std::thread::Builder::new()
            .name("glm-voice-capture".into())
            .spawn(move || engine.capture_loop(thread_app, thread_cancel))
            .map_err(|error| format!("Démarrage de la capture : {error}"))?;

        let mut session = lock(&self.session);
        *session = Some(CaptureSession {
            cancel,
            thread: Some(thread),
        });
        Ok(self.status())
    }

    /// Arrête l'écoute, la transcription en cours et la lecture.
    pub fn stop(&self, app: Option<AppHandle>) -> VoiceSessionStatus {
        let session = lock(&self.session).take();
        if let Some(mut session) = session {
            session.cancel.cancel();
            if let Some(thread) = session.thread.take() {
                let _ = thread.join();
            }
        }
        self.interrupt_playback();
        {
            let mut state = lock(&self.state);
            state.active = false;
            state.error = None;
        }
        self.emit_level(&app, 0.0);
        self.emit_state(&app, VoiceModeState::Idle, false, None);
        self.status()
    }

    /// Arrête la lecture en cours depuis le bouton d'un message, sans
    /// marquer de barge-in ni toucher à l'écoute continue.
    pub fn stop_speaking(&self, app: Option<AppHandle>) -> VoiceSessionStatus {
        let was_speaking = self.interrupt_playback();
        if was_speaking || lock(&self.state).mode == VoiceModeState::Speaking {
            let active = self.is_active();
            self.emit_state(
                &app,
                if active {
                    VoiceModeState::Listening
                } else {
                    VoiceModeState::Idle
                },
                false,
                None,
            );
        }
        self.status()
    }

    /// Interrompt la lecture en cours (bouton UI ou barge-in) sans arrêter
    /// l'écoute. Retourne le statut mis à jour.
    pub fn interrupt(&self, app: Option<AppHandle>) -> VoiceSessionStatus {
        let was_speaking = self.interrupt_playback();
        // Même sans PID (fenêtre entre deux phrases), l'état doit revenir à
        // l'écoute pour ne pas laisser l'UI bloquée sur « Parole ».
        if was_speaking || lock(&self.state).mode == VoiceModeState::Speaking {
            let active = self.is_active();
            self.emit_state(
                &app,
                if active {
                    VoiceModeState::Listening
                } else {
                    VoiceModeState::Idle
                },
                true,
                None,
            );
        }
        self.status()
    }

    /// Tue le processus Piper/aplay courant, vide la file et invalide le fil
    /// de lecture. Retourne `true` si quelque chose était en cours.
    fn interrupt_playback(&self) -> bool {
        let (pid, was_speaking) = {
            let mut playback = lock(&self.playback);
            playback.generation = playback.generation.wrapping_add(1);
            playback.queue.clear();
            playback.stream.clear();
            playback.speaking = false;
            let pid = playback.current_pid.take();
            (pid, pid.is_some())
        };
        if let Some(pid) = pid {
            terminate(pid);
        }
        was_speaking
    }

    /// Barge-in : l'utilisateur parle pendant la lecture. On repasse toujours
    /// en écoute, même si le fil de lecture était entre deux phrases.
    fn barge_in(self: &Arc<Self>, app: Option<AppHandle>) {
        self.interrupt_playback();
        self.emit_state(&app, VoiceModeState::Listening, true, None);
    }

    /// Transcrit un segment capturé, dans un fil dédié pour ne pas bloquer
    /// la lecture du micro (le tampon PipeWire resterait plein sinon).
    fn transcribe_segment(self: &Arc<Self>, app: Option<AppHandle>, samples: Vec<i16>) {
        self.emit_state(&app, VoiceModeState::Thinking, false, None);
        let engine = self.clone();
        let directory = glm_core::data_dir().join("voice");
        let _ = std::fs::create_dir_all(&directory);
        let wav = directory.join(format!("segment-{}.wav", unique_suffix()));
        let bytes = glm_voice::write_wav_pcm16(SAMPLE_RATE, &samples);
        if let Err(error) = std::fs::write(&wav, bytes) {
            self.emit_state(
                &app,
                VoiceModeState::Listening,
                false,
                Some(format!("Écriture du segment impossible : {error}")),
            );
            return;
        }
        let thread_app = app.clone();
        let spawned = std::thread::Builder::new()
            .name("glm-voice-transcribe".into())
            .spawn(move || {
                let config = engine.config();
                let result = voice::transcribe_wav(&config, &wav);
                if std::env::var_os("GLM_VOICE_DEBUG").is_none() {
                    let _ = std::fs::remove_file(&wav);
                } else {
                    eprintln!("GLM_VOICE_SEGMENT={}", wav.display());
                }
                if !engine.is_active() {
                    return;
                }
                match result {
                    Ok(text) if !text.trim().is_empty() => {
                        let text = text.trim().to_string();
                        {
                            let mut state = lock(&engine.state);
                            state.transcript = Some(text.clone());
                        }
                        if let Some(app) = &thread_app {
                            let _ = app.emit(
                                EVENT_VOICE_TRANSCRIPT,
                                VoiceTranscriptPayload {
                                    text,
                                    is_final: true,
                                    at: now_ms(),
                                },
                            );
                        }
                        engine.emit_state(&thread_app, VoiceModeState::Thinking, false, None);
                    }
                    Ok(_) => engine.emit_state(&thread_app, VoiceModeState::Listening, false, None),
                    Err(error) => {
                        // Un segment raté ne doit pas tuer le mode : on revient
                        // à l'écoute avec un message visible.
                        engine.emit_state(
                            &thread_app,
                            VoiceModeState::Listening,
                            false,
                            Some(error),
                        );
                    }
                }
            });
        if spawned.is_err() {
            self.emit_state(
                &app,
                VoiceModeState::Listening,
                false,
                Some("Impossible de lancer la transcription.".into()),
            );
        }
    }

    /// Boucle de capture micro : lit des trames de 20 ms tant que le mode est
    /// actif. Les erreurs fatales (micro perdu) arrêtent proprement le mode.
    fn capture_loop(self: Arc<Self>, app: Option<AppHandle>, cancel: CancellationToken) {
        {
            if cancel.is_cancelled() {
                return;
            }
            let config = self.config();
            let Some(recorder) = voice::recorder_binary() else {
                self.fail(&app, "Enregistreur introuvable (pw-record).");
                return;
            };
            let mut command = Command::new(recorder);
            command.args([
                "--raw",
                "--format",
                "s16",
                "--rate",
                "16000",
                "--channels",
                "1",
            ]);
            if let Some(device) = voice::configured_input_device(&config) {
                command.args(["--target", &device]);
            }
            let mut child = match command
                .arg("-")
                .stdin(Stdio::null())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
            {
                Ok(child) => child,
                Err(error) => {
                    self.fail(&app, &format!("Microphone : {error}"));
                    return;
                }
            };
            let mut stdout = child.stdout.take();

            let mut vad = EnergyVad::from_settings(&config.settings, FRAME_MS);
            let mut barge = EnergyVad::barge_in(&config.settings, FRAME_MS, 2.5);
            let mut pre_roll: VecDeque<Vec<i16>> = VecDeque::new();
            let mut segment: Vec<i16> = Vec::new();
            let mut in_segment = false;
            let mut last_level = Instant::now();
            let mut frame = [0u8; FRAME_BYTES];

            loop {
                if cancel.is_cancelled() {
                    break;
                }
                let Some(reader) = stdout.as_mut() else {
                    break;
                };
                match read_exact_frame(reader, &mut frame) {
                    Ok(true) => {}
                    Ok(false) => break, // fin de flux : pw-record s'est arrêté
                    Err(_) => break,
                }
                let samples = pcm16_from_le_bytes(&frame);
                let level = rms(&samples);
                if last_level.elapsed() >= LEVEL_INTERVAL {
                    self.emit_level(&app, level / 8_192.0);
                    last_level = Instant::now();
                }

                pre_roll.push_back(samples.clone());
                while pre_roll.len() > PRE_ROLL_FRAMES {
                    pre_roll.pop_front();
                }

                let mode = lock(&self.state).mode;
                match mode {
                    VoiceModeState::Listening => match vad.push_rms(level) {
                        VadEvent::Speech => {
                            if !in_segment {
                                in_segment = true;
                                segment.clear();
                                for frame in &pre_roll {
                                    segment.extend_from_slice(frame);
                                }
                            } else {
                                segment.extend_from_slice(&samples);
                            }
                        }
                        VadEvent::Silence if in_segment => {
                            segment.extend_from_slice(&samples);
                        }
                        VadEvent::EndOfSpeech => {
                            let captured = std::mem::take(&mut segment);
                            in_segment = false;
                            vad.reset();
                            barge.reset();
                            if captured.len() >= FRAME_SAMPLES * MIN_SEGMENT_FRAMES {
                                self.transcribe_segment(app.clone(), captured);
                            }
                        }
                        _ => {}
                    },
                    VoiceModeState::Speaking => {
                        // Le VAD d'écoute reste réinitialisé ; seul le VAD de
                        // barge-in (plus strict) peut interrompre Piper.
                        vad.reset();
                        if in_segment {
                            // Segment commencé juste avant l'interruption.
                            segment.extend_from_slice(&samples);
                        }
                        if config.settings.barge_in && barge.push_rms(level) == VadEvent::Speech {
                            self.barge_in(app.clone());
                            in_segment = true;
                            segment.clear();
                            // Le pré-roll contient déjà la trame courante.
                            for frame in &pre_roll {
                                segment.extend_from_slice(frame);
                            }
                            barge.reset();
                            vad.reset();
                        }
                    }
                    VoiceModeState::Thinking | VoiceModeState::Idle => {
                        in_segment = false;
                        segment.clear();
                        // Ne pas réinjecter de l'audio de la réflexion dans
                        // le prochain segment.
                        pre_roll.clear();
                        vad.reset();
                        barge.reset();
                    }
                }
            }

            stop_process(&mut child);
            if cancel.is_cancelled() || !self.is_active() {
                return;
            }
            self.fail(&app, "Le microphone s'est arrêté (pw-record).");
        }
    }

    fn fail(&self, app: &Option<AppHandle>, message: &str) {
        {
            let mut state = lock(&self.state);
            state.active = false;
            state.error = Some(message.to_string());
        }
        self.emit_state(app, VoiceModeState::Idle, false, Some(message.to_string()));
    }

    /// Pousse une transcription (utile aux tests et aux moteurs externes).
    pub fn push_transcript(&self, text: &str, app: Option<AppHandle>) -> VoiceSessionStatus {
        let text = text.trim().to_string();
        if text.is_empty() {
            return self.status();
        }
        {
            let mut state = lock(&self.state);
            state.transcript = Some(text.clone());
        }
        if let Some(app) = &app {
            let _ = app.emit(
                EVENT_VOICE_TRANSCRIPT,
                VoiceTranscriptPayload {
                    text,
                    is_final: true,
                    at: now_ms(),
                },
            );
        }
        if self.is_active() {
            self.emit_state(&app, VoiceModeState::Thinking, false, None);
        }
        self.status()
    }

    /// Lit un texte complet (découpé en phrases), de façon annulable.
    pub fn speak_text(self: &Arc<Self>, text: &str, app: Option<AppHandle>) -> Result<(), String> {
        let phrases = split_sentences(text, glm_voice::DEFAULT_MAX_SENTENCE_CHARS);
        if phrases.is_empty() {
            return Err("Texte vide.".into());
        }
        if self.enqueue(app, phrases) == 0 {
            return Err("Aucun texte lisible à voix haute.".into());
        }
        Ok(())
    }

    /// Lecture au fil de l'eau : chaque delta de génération est découpé en
    /// phrases complètes, jouées dès qu'elles sont disponibles.
    pub fn speak_push(
        self: &Arc<Self>,
        delta: &str,
        app: Option<AppHandle>,
    ) -> Result<usize, String> {
        let playback = &self.playback;
        let phrases = {
            let mut inner = lock(playback);
            inner.stream.push(delta)
        };
        let count = phrases.len();
        if count > 0 {
            self.enqueue(app, phrases);
        }
        Ok(count)
    }

    /// Fin de génération : lit le reliquat et rend l'écoute si nécessaire.
    pub fn speak_flush(self: &Arc<Self>, app: Option<AppHandle>) -> VoiceSessionStatus {
        let remainder = {
            let mut inner = lock(&self.playback);
            inner.stream.flush()
        };
        if let Some(text) = remainder {
            let phrases = split_sentences(&text, glm_voice::DEFAULT_MAX_SENTENCE_CHARS);
            self.enqueue(app.clone(), phrases);
        }
        let busy = {
            let inner = lock(&self.playback);
            inner.worker.is_some() || inner.speaking
        };
        if !busy {
            let active = self.is_active();
            self.emit_state(
                &app,
                if active {
                    VoiceModeState::Listening
                } else {
                    VoiceModeState::Idle
                },
                false,
                None,
            );
        }
        self.status()
    }

    fn enqueue(self: &Arc<Self>, app: Option<AppHandle>, phrases: Vec<String>) -> usize {
        // Piper ne doit pas lire de Markdown ni d'URL (réponses du modèle).
        let phrases: Vec<String> = phrases
            .into_iter()
            .filter_map(|phrase| glm_voice::speakable(&phrase))
            .collect();
        let count = phrases.len();
        if count == 0 {
            return 0;
        }
        let generation = {
            let mut inner = lock(&self.playback);
            inner.queue.extend(phrases);
            inner.generation
        };
        self.emit_state(&app, VoiceModeState::Speaking, false, None);
        self.spawn_playback(app, generation);
        count
    }

    fn spawn_playback(self: &Arc<Self>, app: Option<AppHandle>, generation: u64) {
        {
            let mut inner = lock(&self.playback);
            if inner.worker == Some(generation) {
                return;
            }
            inner.worker = Some(generation);
        }
        let engine = self.clone();
        let _ = std::thread::Builder::new()
            .name("glm-voice-playback".into())
            .spawn(move || engine.playback_loop(app, generation));
    }

    /// Fil de lecture : dépile une phrase, la synthétise et la joue. Il
    /// s'arrête dès que sa génération n'est plus la génération courante
    /// (interruption, barge-in, arrêt).
    fn playback_loop(self: Arc<Self>, app: Option<AppHandle>, generation: u64) {
        loop {
            let next = {
                let mut inner = lock(&self.playback);
                if inner.generation != generation {
                    if inner.worker == Some(generation) {
                        inner.worker = None;
                    }
                    return;
                }
                match inner.queue.pop_front() {
                    Some(text) => {
                        inner.speaking = true;
                        Some(text)
                    }
                    None => {
                        inner.worker = None;
                        inner.speaking = false;
                        None
                    }
                }
            };
            let Some(text) = next else {
                let active = self.is_active();
                self.emit_state(
                    &app,
                    if active {
                        VoiceModeState::Listening
                    } else {
                        VoiceModeState::Idle
                    },
                    false,
                    None,
                );
                return;
            };
            let config = self.config();
            match self.play_sentence(&config, &text, generation) {
                Ok(()) => {}
                Err(error) if error == INTERRUPTED => {
                    // Nouvelle génération : le worker suivant reprend la file.
                }
                Err(error) => {
                    if self.is_active() {
                        self.emit_state(&app, VoiceModeState::Listening, false, Some(error));
                    }
                }
            }
            let mut inner = lock(&self.playback);
            if inner.generation != generation {
                if inner.worker == Some(generation) {
                    inner.worker = None;
                }
                return;
            }
        }
    }

    /// Synthèse Piper puis `aplay`, avec PID publié pour être tué à distance.
    fn play_sentence(
        &self,
        config: &VoiceConfig,
        text: &str,
        generation: u64,
    ) -> Result<(), String> {
        let directory = glm_core::data_dir().join("voice");
        std::fs::create_dir_all(&directory).map_err(|error| error.to_string())?;
        let wav: PathBuf = directory.join(format!("lecture-{}.wav", unique_suffix()));

        // Piper : le PID est publié avant l'attente pour que `interrupt`
        // puisse le tuer pendant la synthèse.
        let piper = voice::piper_binary().ok_or("Piper introuvable (installez piper-tts).")?;
        let voice_file = voice::piper_voice_path(config)
            .ok_or("Aucune voix Piper .onnx trouvée (Réglages → Voix).")?;
        let settings: VoiceSettings = config.settings.sanitized();
        let mut child = Command::new(piper)
            .arg("-m")
            .arg(&voice_file)
            .arg("-f")
            .arg(&wav)
            .arg("--length-scale")
            .arg(format!("{:.2}", settings.length_scale))
            .arg("--volume")
            .arg(format!("{:.2}", settings.volume))
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("Piper : {error}"))?;
        if !self.publish_pid(generation, Some(child.id())) {
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(&wav);
            return Err(INTERRUPTED.into());
        }
        {
            use std::io::Write;
            let mut stdin = child
                .stdin
                .take()
                .ok_or("Piper : entrée standard indisponible.")?;
            stdin
                .write_all(text.as_bytes())
                .map_err(|error| format!("Piper (texte) : {error}"))?;
        }
        let status = child.wait().map_err(|error| error.to_string())?;
        self.publish_pid(generation, None);
        if !self.is_generation(generation) {
            let _ = std::fs::remove_file(&wav);
            return Err(INTERRUPTED.into());
        }
        if !status.success() {
            let _ = std::fs::remove_file(&wav);
            return Err("Piper a échoué.".into());
        }

        // aplay : même mécanisme de PID + sondage.
        let mut player = Command::new("aplay")
            .arg("-q")
            .arg(&wav)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("aplay : {error}"))?;
        if !self.publish_pid(generation, Some(player.id())) {
            let _ = player.kill();
            let _ = player.wait();
            let _ = std::fs::remove_file(&wav);
            return Err(INTERRUPTED.into());
        }
        let result = wait_or_kill(&mut player, || !self.is_generation(generation));
        self.publish_pid(generation, None);
        let _ = std::fs::remove_file(&wav);
        match result {
            Ok(Some(status)) if status.success() => Ok(()),
            Ok(Some(code)) => Err(format!("aplay a échoué (code {code}).")),
            Ok(None) => Err(INTERRUPTED.into()),
            Err(error) => Err(error),
        }
    }

    fn is_generation(&self, generation: u64) -> bool {
        lock(&self.playback).generation == generation
    }

    fn publish_pid(&self, generation: u64, pid: Option<u32>) -> bool {
        let mut inner = lock(&self.playback);
        if inner.generation != generation {
            return false;
        }
        inner.current_pid = pid;
        true
    }
}

const INTERRUPTED: &str = "lecture interrompue";

/// Termine un processus proprement puis, à défaut, le tue.
fn terminate(pid: u32) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        std::thread::sleep(Duration::from_millis(40));
        // Ne pas envoyer SIGKILL à un PID déjà terminé (et potentiellement
        // réutilisé) : `kill -0` vérifie que le processus existe encore.
        let alive = Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .map(|status| status.success())
            .unwrap_or(false);
        if alive {
            let _ = Command::new("kill")
                .args(["-KILL", &pid.to_string()])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
    }
}

fn stop_process(child: &mut Child) {
    let pid = child.id();
    terminate(pid);
    let _ = child.wait();
}

/// Attend un processus en sondant `cancelled` toutes les 30 ms.
/// Retourne `Ok(None)` si l'attente a été annulée (le processus est tué).
fn wait_or_kill(
    child: &mut Child,
    cancelled: impl Fn() -> bool,
) -> Result<Option<std::process::ExitStatus>, String> {
    loop {
        if cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Ok(None);
        }
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) => return Ok(Some(status)),
            None => std::thread::sleep(PLAYBACK_POLL),
        }
    }
}

/// Lit exactement une trame ; `false` sur fin de flux.
fn read_exact_frame(reader: &mut impl Read, buffer: &mut [u8]) -> std::io::Result<bool> {
    let mut filled = 0;
    while filled < buffer.len() {
        match reader.read(&mut buffer[filled..]) {
            Ok(0) => return Ok(false),
            Ok(read) => filled += read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_fin_de_lecture_est_detectee_par_sondage() {
        let mut child = Command::new("sleep")
            .arg("30")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("sleep");
        let started = Instant::now();
        let result = wait_or_kill(&mut child, || {
            started.elapsed() > Duration::from_millis(150)
        })
        .expect("attente");
        assert!(result.is_none(), "la lecture aurait dû être annulée");
        assert!(started.elapsed() < Duration::from_secs(5));
        assert!(child.try_wait().expect("statut").is_some());
    }

    #[test]
    fn un_processus_court_se_termine_normalement() {
        let mut child = Command::new("true")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("true");
        let status = wait_or_kill(&mut child, || false).expect("attente");
        assert_eq!(status.map(|value| value.success()), Some(true));
    }

    #[test]
    fn voix_du_bot_prioritaire_sur_le_reglage_global() {
        let db = std::sync::Arc::new(glm_memory::Db::open_in_memory().expect("base"));
        db.set_setting("voice.piperVoice", "/voix/globale.onnx")
            .expect("réglage");
        let engine = VoiceEngine::new(db);
        assert_eq!(
            engine.config().piper_voice.as_deref(),
            Some("/voix/globale.onnx")
        );
        engine.set_voice_override(Some("/voix/bot.onnx".into()));
        assert_eq!(
            engine.config().piper_voice.as_deref(),
            Some("/voix/bot.onnx")
        );
        engine.set_voice_override(None);
        assert_eq!(
            engine.config().piper_voice.as_deref(),
            Some("/voix/globale.onnx")
        );
    }

    #[test]
    fn les_payloads_sont_serialises_en_camel_case() {
        let payload = VoiceStatePayload {
            state: VoiceModeState::Listening,
            active: true,
            barge_in: true,
            error: None,
        };
        let json = serde_json::to_value(payload).expect("json");
        assert_eq!(json["state"], "listening");
        assert_eq!(json["bargeIn"], true);
        let transcript = VoiceTranscriptPayload {
            text: "Bonjour".into(),
            is_final: true,
            at: 1,
        };
        let json = serde_json::to_value(transcript).expect("json");
        assert_eq!(json["final"], true);
        assert_eq!(json["text"], "Bonjour");
    }

    #[test]
    fn le_requeteur_de_trames_lit_un_flux_partiel() {
        use std::io::Cursor;
        let data = vec![7u8; FRAME_BYTES + 10];
        let mut cursor = Cursor::new(data);
        let mut frame = [0u8; FRAME_BYTES];
        assert!(read_exact_frame(&mut cursor, &mut frame).expect("trame"));
        assert_eq!(frame[0], 7);
        assert!(!read_exact_frame(&mut cursor, &mut frame).expect("fin"));
    }

    #[test]
    fn un_moteur_neuf_est_inactif() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = glm_memory::Db::open(directory.path().join("test.db")).expect("db");
        let engine = VoiceEngine::new(Arc::new(db));
        let status = engine.status();
        assert!(!status.active);
        assert_eq!(status.state, VoiceModeState::Idle);
        assert_eq!(status.pending, 0);
    }

    /// Pipeline réel sans microphone : Piper génère une phrase, le VAD la
    /// segmente, Superwhisper la transcrit. Lancer avec :
    /// `cargo test -p glm-desktop --lib -- --ignored voice_pipeline --nocapture`
    #[test]
    #[ignore = "nécessite Piper, une voix .onnx et Superwhisper"]
    fn voice_pipeline_avec_wav_piper_et_superwhisper() {
        use glm_voice::{read_wav_pcm16, EnergyVad, VadEvent};
        let config = VoiceConfig::from_env();
        let directory = tempfile::tempdir().expect("tempdir");
        let wav = directory.path().join("phrase.wav");
        voice::synthesize_wav(
            &config,
            "Bonjour, ceci est un test du mode conversation.",
            &wav,
        )
        .expect("synthèse Piper");
        let bytes = std::fs::read(&wav).expect("wav");
        let (rate, channels, mut samples) = read_wav_pcm16(&bytes).expect("wav pcm");
        assert!(rate >= 16_000, "fréquence inattendue : {rate}");
        assert_eq!(channels, 1);
        // Trames de 20 ms à la fréquence réelle de la voix Piper.
        let frame_samples = (rate as usize / 1_000) * FRAME_MS as usize;
        // Piper s'arrête net : on ajoute le silence de fin que le micro réel
        // fournit toujours, pour vérifier la clôture du segment.
        samples.extend(std::iter::repeat_n(0i16, rate as usize));

        // VAD sur le WAV généré : silence, phrase, silence.
        let settings = VoiceSettings {
            vad_sensitivity: 0.5,
            silence_ms: 400,
            ..VoiceSettings::default()
        };
        let mut vad = EnergyVad::from_settings(&settings, FRAME_MS);
        let mut voiced = 0;
        let mut ended = false;
        for frame in samples.chunks(frame_samples) {
            match vad.push_rms(rms(frame)) {
                VadEvent::Speech => voiced += 1,
                VadEvent::EndOfSpeech => {
                    ended = true;
                    break;
                }
                VadEvent::Silence => {}
            }
        }
        assert!(voiced > 10, "segment vocal trop court : {voiced} trames");
        assert!(ended, "fin de parole non détectée");

        let text = voice::transcribe_wav(&config, &wav).expect("transcription");
        println!("TRANSCRIPTION_M11={text}");
        let lower = text.to_lowercase();
        assert!(
            lower.contains("bonjour") || lower.contains("test") || lower.contains("conversation"),
            "texte : {text}"
        );
    }

    /// Silence pur : le VAD ne doit jamais ouvrir de segment.
    #[test]
    fn le_silence_ne_declenche_pas_le_vad() {
        use glm_voice::write_wav_pcm16;
        let silence = vec![0i16; SAMPLE_RATE as usize * 2];
        let bytes = write_wav_pcm16(SAMPLE_RATE, &silence);
        let directory = tempfile::tempdir().expect("tempdir");
        let wav = directory.path().join("silence.wav");
        std::fs::write(&wav, bytes).expect("wav");
        let (_, _, samples) =
            glm_voice::read_wav_pcm16(&std::fs::read(&wav).expect("lu")).expect("pcm");
        let settings = VoiceSettings::default();
        let mut vad = EnergyVad::from_settings(&settings, FRAME_MS);
        for frame in samples.chunks(FRAME_SAMPLES) {
            assert_eq!(vad.push_rms(rms(frame)), VadEvent::Silence);
        }
    }

    fn moteur_de_test() -> (Arc<VoiceEngine>, tempfile::TempDir) {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = glm_memory::Db::open(directory.path().join("voice.db")).expect("db");
        (Arc::new(VoiceEngine::new(Arc::new(db))), directory)
    }

    #[test]
    fn une_transcription_poussee_est_conservee() {
        let (engine, _dir) = moteur_de_test();
        engine.push_transcript("  Bonjour depuis un moteur externe  ", None);
        assert_eq!(
            engine.status().transcript.as_deref(),
            Some("Bonjour depuis un moteur externe")
        );
        engine.push_transcript("   ", None);
        assert_eq!(
            engine.status().transcript.as_deref(),
            Some("Bonjour depuis un moteur externe")
        );
    }

    #[test]
    fn le_reglage_barge_in_est_lu_depuis_la_base() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = glm_memory::Db::open(directory.path().join("voice.db")).expect("db");
        db.set_setting("voice.bargeIn", "false").expect("setting");
        db.set_setting("voice.silenceMs", "150").expect("setting");
        db.set_setting("voice.vadSensitivity", "2")
            .expect("setting");
        let config = VoiceConfig::load(&db);
        assert!(!config.settings.barge_in);
        assert_eq!(config.settings.silence_ms, 300);
        assert_eq!(config.settings.vad_sensitivity, 1.0);
    }

    #[test]
    fn une_lecture_sans_texte_lisible_est_refusee() {
        let (engine, _dir) = moteur_de_test();
        let error = engine
            .speak_text("https://exemple.fr/seul", None)
            .expect_err("texte illisible");
        assert!(error.contains("lisible"), "{error}");
        let status = engine.stop_speaking(None);
        assert!(!status.speaking);
        assert_eq!(status.state, VoiceModeState::Idle);
    }

    /// Annulation réelle d'une lecture Piper : le PID d'aplay/Piper est tué
    /// et la file est vidée. Lancer avec `--ignored --nocapture`.
    #[test]
    #[ignore = "nécessite Piper, une voix .onnx et une sortie audio (aplay)"]
    fn l_interruption_tue_la_lecture_piper() {
        let (engine, _dir) = moteur_de_test();
        engine
            .speak_text(
                "Ceci est une phrase assez longue pour vérifier que la lecture peut être interrompue proprement par le backend.",
                None,
            )
            .expect("lecture");
        std::thread::sleep(Duration::from_millis(600));
        assert_eq!(engine.status().state, VoiceModeState::Speaking);
        let status = engine.interrupt(None);
        assert_eq!(status.pending, 0);
        assert!(!status.speaking);
        assert_eq!(status.state, VoiceModeState::Idle);
    }

    /// Démarrage/arrêt réel de l'écoute continue (nécessite un micro).
    #[test]
    #[ignore = "nécessite un microphone et Superwhisper"]
    fn le_mode_conversation_demarre_et_s_arrete() {
        let (engine, _dir) = moteur_de_test();
        let status = engine.start(None).expect("démarrage");
        assert!(status.active);
        assert_ne!(status.state, VoiceModeState::Idle);
        std::thread::sleep(Duration::from_millis(1_200));
        let status = engine.stop(None);
        assert!(!status.active);
        assert_eq!(status.state, VoiceModeState::Idle);
        assert_eq!(status.level, 0.0);
    }
}
