//! Voix locale de GLM Desktop : briques pures du mode conversation.
//!
//! Ce crate ne lance aucun processus et ne touche ni au microphone ni à la
//! carte son : il contient la logique testable sans matériel — découpage en
//! phrases pour la lecture au fil de l'eau, VAD énergétique réglable et
//! manipulation de WAV PCM 16 bits. L'orchestration des processus
//! (`pw-record`, Piper, `aplay`) vit dans `apps/desktop/src-tauri`.

use serde::{Deserialize, Serialize};

/// Langue de dictée par défaut.
pub const DEFAULT_VOICE_LANGUAGE: &str = "fr";

/// Taille maximale d'une phrase lue par Piper (en caractères).
pub const DEFAULT_MAX_SENTENCE_CHARS: usize = 220;

/// État visible du mode conversation (badge permanent de l'UI).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum VoiceModeState {
    /// Mode inactif.
    #[default]
    Idle,
    /// Capture micro active, en attente de parole.
    Listening,
    /// Segment capté, transcription ou génération en cours.
    Thinking,
    /// Piper lit une réponse.
    Speaking,
}

impl VoiceModeState {
    pub fn as_str(self) -> &'static str {
        match self {
            VoiceModeState::Idle => "idle",
            VoiceModeState::Listening => "listening",
            VoiceModeState::Thinking => "thinking",
            VoiceModeState::Speaking => "speaking",
        }
    }
}

/// Réglages du mode conversation, bornés côté backend.
///
/// Ils proviennent de la table `settings` (aucun secret) et sont relus à
/// chaque segment : une modification dans Réglages → Voix s'applique sans
/// redémarrer l'application.
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceSettings {
    /// Sensibilité du VAD : 0 = seuil élevé (bruit fort), 1 = très sensible.
    pub vad_sensitivity: f32,
    /// Silence qui clôt un segment, en millisecondes (300–2000).
    pub silence_ms: u32,
    /// Échelle de durée Piper (`--length-scale`, 0.5 = rapide, 2 = lent).
    pub length_scale: f32,
    /// Volume Piper (`--volume`, 0.1–2.0).
    pub volume: f32,
    /// Interrompre la lecture quand l'utilisateur reprend la parole.
    pub barge_in: bool,
}

impl Default for VoiceSettings {
    fn default() -> Self {
        Self {
            vad_sensitivity: 0.5,
            silence_ms: 700,
            length_scale: 1.0,
            volume: 1.0,
            barge_in: true,
        }
    }
}

impl VoiceSettings {
    /// Depuis les paires `clé = valeur` de la table settings.
    pub fn from_pairs<'a, I>(pairs: I) -> Self
    where
        I: IntoIterator<Item = (&'a str, Option<&'a str>)>,
    {
        let mut settings = Self::default();
        for (key, value) in pairs {
            let Some(raw) = value.map(str::trim).filter(|value| !value.is_empty()) else {
                continue;
            };
            match key {
                "voice.vadSensitivity" => {
                    if let Ok(value) = raw.parse() {
                        settings.vad_sensitivity = value;
                    }
                }
                "voice.silenceMs" => {
                    if let Ok(value) = raw.parse() {
                        settings.silence_ms = value;
                    }
                }
                "voice.lengthScale" => {
                    if let Ok(value) = raw.parse() {
                        settings.length_scale = value;
                    }
                }
                "voice.volume" => {
                    if let Ok(value) = raw.parse() {
                        settings.volume = value;
                    }
                }
                "voice.bargeIn" => settings.barge_in = raw != "false",
                _ => {}
            }
        }
        settings.sanitized()
    }

    /// Borne toutes les valeurs : le backend ne fait jamais confiance à l'UI.
    pub fn sanitized(&self) -> Self {
        let mut settings = self.clone();
        settings.vad_sensitivity = if settings.vad_sensitivity.is_finite() {
            settings.vad_sensitivity.clamp(0.0, 1.0)
        } else {
            0.5
        };
        settings.silence_ms = settings.silence_ms.clamp(300, 2_000);
        settings.length_scale = if settings.length_scale.is_finite() {
            settings.length_scale.clamp(0.5, 2.0)
        } else {
            1.0
        };
        settings.volume = if settings.volume.is_finite() {
            settings.volume.clamp(0.1, 2.0)
        } else {
            1.0
        };
        settings
    }

    /// Seuil RMS (échelle i16) dérivé de la sensibilité.
    ///
    /// Échelle logarithmique : 0 → ~1200 (pièce bruyante), 1 → ~60
    /// (micro lointain, chuchotement). La parole normale à 30 cm d'un micro
    /// se situe vers 400–2500 RMS.
    pub fn vad_threshold(&self) -> f32 {
        let sensitivity = self.vad_sensitivity.clamp(0.0, 1.0);
        10f32.powf(3.08 - 1.30 * sensitivity)
    }
}

// --------------------------------------------------------------------------
// VAD énergétique
// --------------------------------------------------------------------------

/// Décision rendue par le VAD pour une trame audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VadEvent {
    /// Pas de parole (silence ou bruit sous le seuil).
    Silence,
    /// Parole détectée (segment actif).
    Speech,
    /// Fin de parole confirmée après `silence_ms` de silence.
    EndOfSpeech,
}

/// Détecteur d'activité vocale basé sur l'énergie RMS.
///
/// Choix assumé pour M11 : un VAD neuronal (Silero) demanderait `ort` +
/// `onnxruntime` + un modèle de ~2 Mo, soit une dépendance lourde pour un gain
/// marginal en milieu calme. Le VAD énergétique est déterministe, testable et
/// réglable ; ses limites (bruit de fond fort, écho des haut-parleurs) sont
/// documentées dans le CHANGELOG.
#[derive(Debug, Clone)]
pub struct EnergyVad {
    threshold: f32,
    frame_ms: u32,
    silence_frames: u32,
    attack_frames: u32,
    active: bool,
    silence_run: u32,
    speech_run: u32,
    voiced_frames: u32,
}

impl EnergyVad {
    pub fn new(sensitivity: f32, silence_ms: u32, frame_ms: u32) -> Self {
        let frame_ms = frame_ms.max(10);
        let settings = VoiceSettings {
            vad_sensitivity: sensitivity,
            ..VoiceSettings::default()
        }
        .sanitized();
        Self {
            threshold: settings.vad_threshold(),
            frame_ms,
            // Au moins 2 trames de silence pour éviter les coupures sur une
            // respiration, sans dépasser la durée demandée.
            silence_frames: (silence_ms.max(1) / frame_ms).max(2),
            // Attaque : ~3 trames (60 ms) de parole franche.
            attack_frames: 3,
            active: false,
            silence_run: 0,
            speech_run: 0,
            voiced_frames: 0,
        }
    }

    /// VAD calibré sur la durée de silence d'un jeu de réglages.
    pub fn from_settings(settings: &VoiceSettings, frame_ms: u32) -> Self {
        Self::new(settings.vad_sensitivity, settings.silence_ms, frame_ms)
    }

    /// VAD de barge-in : plus strict, pour ne pas se déclencher sur l'écho
    /// des haut-parleurs. Le seuil est multiplié par `factor` et l'attaque
    /// est plus longue.
    pub fn barge_in(settings: &VoiceSettings, frame_ms: u32, factor: f32) -> Self {
        let mut vad = Self::from_settings(settings, frame_ms);
        vad.threshold = (vad.threshold * factor.max(1.0)).max(250.0);
        vad.attack_frames = (480 / frame_ms.max(10)).max(6);
        vad
    }

    pub fn threshold(&self) -> f32 {
        self.threshold
    }

    pub fn active(&self) -> bool {
        self.active
    }

    /// Nombre de trames de parole depuis le début du segment courant.
    pub fn voiced_frames(&self) -> u32 {
        self.voiced_frames
    }

    pub fn frame_duration(&self) -> std::time::Duration {
        std::time::Duration::from_millis(u64::from(self.frame_ms))
    }

    /// Réinitialise l'état sans changer le calibrage.
    pub fn reset(&mut self) {
        self.active = false;
        self.silence_run = 0;
        self.speech_run = 0;
        self.voiced_frames = 0;
    }

    /// Traite une trame (RMS en échelle i16).
    pub fn push_rms(&mut self, rms: f32) -> VadEvent {
        if rms >= self.threshold {
            self.silence_run = 0;
            self.voiced_frames = self.voiced_frames.saturating_add(1);
            if self.active {
                return VadEvent::Speech;
            }
            self.speech_run = self.speech_run.saturating_add(1);
            if self.speech_run >= self.attack_frames {
                self.active = true;
                return VadEvent::Speech;
            }
            return VadEvent::Silence;
        }

        self.speech_run = 0;
        if !self.active {
            return VadEvent::Silence;
        }
        self.silence_run = self.silence_run.saturating_add(1);
        if self.silence_run >= self.silence_frames {
            self.active = false;
            return VadEvent::EndOfSpeech;
        }
        // Pendant le segment, le silence interne reste « parole » pour que
        // l'appelant continue d'accumuler les échantillons.
        VadEvent::Silence
    }
}

/// Énergie RMS d'échantillons PCM 16 bits.
pub fn rms(samples: &[i16]) -> f32 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum: f64 = samples
        .iter()
        .map(|sample| {
            let value = f64::from(*sample);
            value * value
        })
        .sum();
    (sum / samples.len() as f64).sqrt() as f32
}

/// Convertit des octets little-endian en échantillons i16.
pub fn pcm16_from_le_bytes(bytes: &[u8]) -> Vec<i16> {
    bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes(*pair))
        .collect()
}

// --------------------------------------------------------------------------
// Découpage en phrases
// --------------------------------------------------------------------------

const ABBREVIATIONS: &[&str] = &[
    "m", "mme", "mlle", "mm", "dr", "pr", "st", "ste", "etc", "ex", "cf", "art", "fig", "no",
    "nos", "vol", "p", "pp", "av", "bd", "env", "réf", "ref",
];

fn is_closing(ch: char) -> bool {
    matches!(
        ch,
        '»' | '"' | '\'' | '”' | '’' | ')' | ']' | '}' | '*' | '_'
    )
}

fn previous_word(text: &str, end: usize) -> String {
    let prefix = &text[..end];
    let word: String = prefix
        .chars()
        .rev()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '\'')
        .collect();
    word.chars().rev().collect()
}

fn is_decimal_point(text: &str, index: usize) -> bool {
    let before = text[..index].chars().next_back();
    let after = text[index + 1..].chars().next();
    matches!((before, after), (Some(a), Some(b)) if a.is_ascii_digit() && b.is_ascii_digit())
}

fn is_abbreviation(text: &str, index: usize) -> bool {
    let word = previous_word(text, index).to_lowercase();
    if word.is_empty() {
        return false;
    }
    if ABBREVIATIONS.contains(&word.as_str()) {
        return true;
    }
    // Initiales : « J.-P. » ou « A. ».
    word.chars().count() == 1 && word.chars().all(|ch| ch.is_alphabetic())
}

/// Fin de phrase valide à partir de `index` (octet de la ponctuation).
/// Renvoie l'octet juste après la ponctuation et les guillemets fermants.
fn sentence_end_at(text: &str, index: usize, strength: u8) -> Option<usize> {
    let ch = text[index..].chars().next()?;
    if strength < 2 && (ch == ';' || ch == ':') {
        // Les deux-points et points-virgules ne coupent que les phrases déjà
        // longues, sinon Piper lit des fragments trop courts.
        if text[..index].chars().count() < 60 {
            return None;
        }
    }
    if ch == '.' && (is_decimal_point(text, index) || is_abbreviation(text, index)) {
        return None;
    }
    let mut end = index + ch.len_utf8();
    if ch == '.' {
        // « ... » : ne pas couper au premier point.
        while text[end..].starts_with('.') {
            end += 1;
        }
    }
    while let Some(next) = text[end..].chars().next() {
        if is_closing(next) {
            end += next.len_utf8();
        } else {
            break;
        }
    }
    // Guillemet fermant séparé par une espace : « … bonjour. » On l'inclut
    // au segment pour que Piper ne lise pas un « » » isolé.
    let mut probe = end;
    while text[probe..].starts_with(' ') {
        probe += 1;
    }
    if probe > end {
        if let Some(next) = text[probe..].chars().next() {
            if is_closing(next) {
                end = probe + next.len_utf8();
                while let Some(suivant) = text[end..].chars().next() {
                    if is_closing(suivant) {
                        end += suivant.len_utf8();
                    } else {
                        break;
                    }
                }
            }
        }
    }
    // Un point isolé suivi d'une lettre minuscule est probablement une
    // abréviation non listée (« version 1.21.0 » est déjà couvert).
    if ch == '.' {
        if let Some(next) = text[end..].chars().find(|value| !value.is_whitespace()) {
            if next.is_lowercase() {
                return None;
            }
        }
    }
    Some(end)
}

fn next_sentence_end(text: &str) -> Option<usize> {
    for (index, ch) in text.char_indices() {
        match ch {
            '!' | '?' | '…' | '\n' => return sentence_end_at(text, index, 2),
            '.' => {
                if let Some(end) = sentence_end_at(text, index, 2) {
                    return Some(end);
                }
            }
            ';' | ':' => {
                if let Some(end) = sentence_end_at(text, index, 1) {
                    return Some(end);
                }
            }
            _ => {}
        }
    }
    None
}

/// Coupe une phrase trop longue aux espaces ou virgules proches de `max_chars`.
fn split_long(sentence: &str, max_chars: usize) -> Vec<String> {
    let max_chars = max_chars.max(40);
    if sentence.chars().count() <= max_chars {
        return vec![sentence.trim().to_string()];
    }
    let mut out = Vec::new();
    let mut current = String::new();
    let mut current_len = 0usize;
    for word in sentence.split_inclusive([' ', '\n']) {
        let length = word.chars().count();
        if current_len > 0 && current_len + length > max_chars {
            let trimmed = current.trim();
            if !trimmed.is_empty() {
                out.push(trimmed.to_string());
            }
            current.clear();
            current_len = 0;
        }
        if length > max_chars && current_len == 0 {
            // Mot démesuré (URL, base64) : découpe dure par caractères.
            for ch in word.chars() {
                current.push(ch);
                current_len += 1;
                if current_len >= max_chars {
                    out.push(current.trim().to_string());
                    current.clear();
                    current_len = 0;
                }
            }
            continue;
        }
        current.push_str(word);
        current_len += length;
    }
    let trimmed = current.trim();
    if !trimmed.is_empty() {
        out.push(trimmed.to_string());
    }
    out.retain(|piece| !piece.is_empty());
    out
}

/// Rend un fragment lisible par Piper : retire le balisage Markdown et les
/// URL, et écarte les blocs de code, tableaux et séparateurs. Renvoie `None`
/// quand il ne reste rien à dire.
pub fn speakable(text: &str) -> Option<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    // Blocs de code, tableaux et traits horizontaux : Piper ne doit pas lire
    // de la syntaxe.
    if trimmed.starts_with("```")
        || trimmed.starts_with('|')
        || trimmed.starts_with("~~~")
        || trimmed
            .chars()
            .all(|ch| matches!(ch, '-' | '*' | '_' | '=' | ' ' | '\t'))
    {
        return None;
    }

    let mut out = String::with_capacity(trimmed.len());
    let mut chars = trimmed.chars().peekable();
    let mut in_link_label = false;
    while let Some(ch) = chars.next() {
        match ch {
            '[' => {
                in_link_label = true;
            }
            ']' if in_link_label => {
                in_link_label = false;
                // Sauter la cible `(url)` du lien.
                if chars.peek() == Some(&'(') {
                    let mut depth = 0usize;
                    for next in chars.by_ref() {
                        if next == '(' {
                            depth += 1;
                        } else if next == ')' {
                            depth = depth.saturating_sub(1);
                            if depth == 0 {
                                break;
                            }
                        }
                    }
                }
            }
            '*' | '_' | '`' | '#' | '~' | '^' => {}
            _ => out.push(ch),
        }
    }

    // URL nues et chemins de code inline : retirés mot à mot.
    let cleaned = out
        .split_whitespace()
        .filter(|word| {
            let lower = word.to_lowercase();
            !(lower.starts_with("http://")
                || lower.starts_with("https://")
                || lower.starts_with("www."))
        })
        .collect::<Vec<_>>()
        .join(" ");
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        None
    } else {
        Some(cleaned.to_string())
    }
}

/// Découpe un texte complet en phrases prêtes à être lues.
pub fn split_sentences(text: &str, max_chars: usize) -> Vec<String> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(end) = next_sentence_end(rest) {
        let (head, tail) = rest.split_at(end);
        let trimmed = head.trim();
        if !trimmed.is_empty() {
            out.extend(split_long(trimmed, max_chars));
        }
        rest = tail;
        if rest.trim().is_empty() {
            return out;
        }
    }
    let trimmed = rest.trim();
    if !trimmed.is_empty() {
        out.extend(split_long(trimmed, max_chars));
    }
    out
}

/// Accumulateur de texte streamé qui rend les phrases complètes au fil de
/// l'eau, sans attendre la fin de la réponse.
#[derive(Debug, Clone)]
pub struct SentenceStream {
    buffer: String,
    max_chars: usize,
}

impl Default for SentenceStream {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_SENTENCE_CHARS)
    }
}

impl SentenceStream {
    pub fn new(max_chars: usize) -> Self {
        Self {
            buffer: String::new(),
            max_chars: max_chars.max(40),
        }
    }

    pub fn push(&mut self, delta: &str) -> Vec<String> {
        self.buffer.push_str(delta);
        let mut out = Vec::new();
        loop {
            if let Some(end) = next_sentence_end(&self.buffer) {
                let rest = self.buffer.split_off(end);
                let piece = std::mem::replace(&mut self.buffer, rest);
                let trimmed = piece.trim();
                if !trimmed.is_empty() {
                    out.extend(split_long(trimmed, self.max_chars));
                }
                continue;
            }
            // Aucune ponctuation : éviter un tampon non borné (modèle qui
            // débite une longue liste) en coupant au dernier espace.
            if self.buffer.chars().count() > self.max_chars * 2 {
                let cut = self
                    .buffer
                    .char_indices()
                    .nth(self.max_chars)
                    .map(|(index, _)| index)
                    .unwrap_or(self.buffer.len());
                let head = self.buffer[..cut].to_string();
                let tail = self.buffer[cut..].to_string();
                self.buffer = tail;
                let trimmed = head.trim();
                if !trimmed.is_empty() {
                    out.extend(split_long(trimmed, self.max_chars));
                }
            }
            break;
        }
        out
    }

    /// Rend le reliquat (fin de réponse sans ponctuation finale).
    pub fn flush(&mut self) -> Option<String> {
        let trimmed = self.buffer.trim().to_string();
        self.buffer.clear();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.buffer.trim().is_empty()
    }
}

// --------------------------------------------------------------------------
// WAV PCM 16 bits (segments capturés, tests hors microphone)
// --------------------------------------------------------------------------

/// Écrit un WAV PCM 16 bits mono en mémoire.
pub fn write_wav_pcm16(sample_rate: u32, samples: &[i16]) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&sample_rate.to_le_bytes());
    out.extend_from_slice(&(sample_rate * 2).to_le_bytes()); // débit d'octets
    out.extend_from_slice(&2u16.to_le_bytes()); // alignement de bloc
    out.extend_from_slice(&16u16.to_le_bytes()); // bits par échantillon
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for sample in samples {
        out.extend_from_slice(&sample.to_le_bytes());
    }
    out
}

/// Lit un WAV PCM 16 bits (mono ou multicanal) et renvoie ses échantillons.
pub fn read_wav_pcm16(bytes: &[u8]) -> Result<(u32, u16, Vec<i16>), String> {
    if bytes.len() < 12 || &bytes[..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("Fichier WAV invalide.".into());
    }
    let mut offset = 12usize;
    let mut sample_rate = 0u32;
    let mut channels = 0u16;
    let mut data: Option<&[u8]> = None;
    while offset + 8 <= bytes.len() {
        let id = &bytes[offset..offset + 4];
        let size = u32::from_le_bytes([
            bytes[offset + 4],
            bytes[offset + 5],
            bytes[offset + 6],
            bytes[offset + 7],
        ]) as usize;
        let start = offset + 8;
        let end = start.saturating_add(size).min(bytes.len());
        match id {
            b"fmt " => {
                if end - start < 16 {
                    return Err("En-tête WAV tronqué.".into());
                }
                let format = u16::from_le_bytes([bytes[start], bytes[start + 1]]);
                if format != 1 {
                    return Err("Seul le PCM 16 bits est pris en charge.".into());
                }
                channels = u16::from_le_bytes([bytes[start + 2], bytes[start + 3]]);
                sample_rate = u32::from_le_bytes([
                    bytes[start + 4],
                    bytes[start + 5],
                    bytes[start + 6],
                    bytes[start + 7],
                ]);
                let bits = u16::from_le_bytes([bytes[start + 14], bytes[start + 15]]);
                if bits != 16 {
                    return Err("Seul le PCM 16 bits est pris en charge.".into());
                }
            }
            b"data" => data = Some(&bytes[start..end]),
            _ => {}
        }
        // Les blocs WAV sont alignés sur deux octets.
        offset = start + size + (size & 1);
    }
    let data = data.ok_or("Bloc data absent du WAV.")?;
    if channels == 0 || sample_rate == 0 {
        return Err("En-tête WAV incomplet.".into());
    }
    Ok((sample_rate, channels, pcm16_from_le_bytes(data)))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- Phrases ---------------------------------------------------------

    #[test]
    fn split_sentences_sur_la_ponctuation() {
        let phrases = split_sentences(
            "Bonjour. Comment vas-tu ? Très bien ! Dernière phrase sans point",
            DEFAULT_MAX_SENTENCE_CHARS,
        );
        assert_eq!(
            phrases,
            vec![
                "Bonjour.",
                "Comment vas-tu ?",
                "Très bien !",
                "Dernière phrase sans point"
            ]
        );
    }

    #[test]
    fn split_sentences_preserve_les_nombres_et_abreviations() {
        let phrases = split_sentences(
            "La version 1.21.0 sort en 2026. M. Dupont arrive demain. Fin.",
            DEFAULT_MAX_SENTENCE_CHARS,
        );
        assert_eq!(
            phrases,
            vec![
                "La version 1.21.0 sort en 2026.",
                "M. Dupont arrive demain.",
                "Fin."
            ]
        );
    }

    #[test]
    fn split_sentences_garde_les_guillemets_fermants() {
        let phrases = split_sentences("Il a dit « bonjour. » Puis il est parti.", 220);
        assert_eq!(phrases[0], "Il a dit « bonjour. »");
        assert_eq!(phrases[1], "Puis il est parti.");
    }

    #[test]
    fn split_sentences_decoupe_les_phrases_longues() {
        let texte = "mot ".repeat(200);
        let phrases = split_sentences(&texte, 80);
        assert!(phrases.len() > 1);
        assert!(phrases.iter().all(|phrase| phrase.chars().count() <= 80));
    }

    #[test]
    fn sentence_stream_emet_au_fil_de_l_eau() {
        let mut stream = SentenceStream::new(220);
        assert!(stream.push("Bonjour, je ").is_empty());
        let phrases = stream.push("suis GLM. Comment ");
        assert_eq!(phrases, vec!["Bonjour, je suis GLM."]);
        assert_eq!(stream.flush().as_deref(), Some("Comment"));
        assert!(stream.flush().is_none());
    }

    #[test]
    fn sentence_stream_ne_coupe_pas_les_decimaux() {
        let mut stream = SentenceStream::new(220);
        assert!(stream.push("La version 1.21").is_empty());
        assert_eq!(
            stream.push(".0 arrive. Ensuite"),
            vec!["La version 1.21.0 arrive."]
        );
        let phrases = stream.push(" rien.");
        assert_eq!(phrases, vec!["Ensuite rien."]);
    }

    #[test]
    fn sentence_stream_borne_un_texte_sans_ponctuation() {
        let mut stream = SentenceStream::new(60);
        let phrases = stream.push(&"mot ".repeat(80));
        assert!(!phrases.is_empty());
        assert!(stream.flush().is_some());
    }

    #[test]
    fn speakable_retire_le_balisage_markdown() {
        assert_eq!(
            speakable("**Bonjour** le _monde_.").as_deref(),
            Some("Bonjour le monde.")
        );
        assert_eq!(
            speakable("Voir [la documentation](https://exemple.fr/doc).").as_deref(),
            Some("Voir la documentation.")
        );
        assert_eq!(
            speakable("### Titre du jour").as_deref(),
            Some("Titre du jour")
        );
        assert!(speakable("```rust\nfn main() {}\n```").is_none());
        assert!(speakable("---").is_none());
        assert!(speakable("https://exemple.fr/seul").is_none());
        assert!(speakable("   ").is_none());
    }

    // ---- VAD -------------------------------------------------------------

    fn trame(amplitude: i16) -> Vec<i16> {
        (0..320)
            .map(|index| {
                if index % 2 == 0 {
                    amplitude
                } else {
                    -amplitude
                }
            })
            .collect()
    }

    #[test]
    fn vad_detecte_debut_et_fin_de_parole() {
        let settings = VoiceSettings {
            vad_sensitivity: 0.5,
            silence_ms: 200,
            ..VoiceSettings::default()
        };
        let mut vad = EnergyVad::from_settings(&settings, 20);
        let silence = rms(&trame(0));
        let parole = rms(&trame(2_500));

        assert_eq!(vad.push_rms(silence), VadEvent::Silence);
        // Attaque : 3 trames au-dessus du seuil.
        assert_eq!(vad.push_rms(parole), VadEvent::Silence);
        assert_eq!(vad.push_rms(parole), VadEvent::Silence);
        assert_eq!(vad.push_rms(parole), VadEvent::Speech);
        assert!(vad.active());
        for _ in 0..5 {
            assert_eq!(vad.push_rms(parole), VadEvent::Speech);
        }
        // 200 ms de silence = 10 trames de 20 ms.
        let mut fin = None;
        for _ in 0..12 {
            if vad.push_rms(silence) == VadEvent::EndOfSpeech {
                fin = Some(());
                break;
            }
        }
        assert!(fin.is_some(), "fin de parole non détectée");
        assert!(!vad.active());
    }

    #[test]
    fn vad_ignore_le_bruit_sous_le_seuil() {
        let settings = VoiceSettings {
            vad_sensitivity: 0.7,
            silence_ms: 700,
            ..VoiceSettings::default()
        };
        let mut vad = EnergyVad::from_settings(&settings, 20);
        let bruit = rms(&trame(80));
        for _ in 0..100 {
            assert_eq!(vad.push_rms(bruit), VadEvent::Silence);
        }
        assert!(!vad.active());
    }

    #[test]
    fn vad_barge_in_est_plus_strict() {
        let settings = VoiceSettings::default();
        let normal = EnergyVad::from_settings(&settings, 20);
        let barge = EnergyVad::barge_in(&settings, 20, 2.5);
        assert!(barge.threshold() > normal.threshold());
        assert!(barge.threshold() >= 250.0);
    }

    #[test]
    fn energie_rms_de_reference() {
        assert_eq!(rms(&[]), 0.0);
        assert_eq!(rms(&[0, 0, 0]), 0.0);
        let full = rms(&[i16::MAX, i16::MIN]);
        assert!(full > 32_000.0);
    }

    // ---- Paramètres ------------------------------------------------------

    #[test]
    fn les_reglages_sont_bornees() {
        let settings = VoiceSettings {
            vad_sensitivity: 12.0,
            silence_ms: 10,
            length_scale: 0.01,
            volume: 9.0,
            barge_in: true,
        }
        .sanitized();
        assert_eq!(settings.vad_sensitivity, 1.0);
        assert_eq!(settings.silence_ms, 300);
        assert_eq!(settings.length_scale, 0.5);
        assert_eq!(settings.volume, 2.0);
    }

    #[test]
    fn les_reglages_lisent_la_table_settings() {
        let settings = VoiceSettings::from_pairs([
            ("voice.vadSensitivity", Some("0.8")),
            ("voice.silenceMs", Some("1200")),
            ("voice.lengthScale", Some("0.9")),
            ("voice.volume", Some("0.7")),
            ("voice.bargeIn", Some("false")),
            ("voice.inconnu", Some("x")),
        ]);
        assert!((settings.vad_sensitivity - 0.8).abs() < f32::EPSILON);
        assert_eq!(settings.silence_ms, 1200);
        assert!((settings.length_scale - 0.9).abs() < f32::EPSILON);
        assert!((settings.volume - 0.7).abs() < f32::EPSILON);
        assert!(!settings.barge_in);
    }

    #[test]
    fn le_seuil_suit_la_sensibilite() {
        let basse = VoiceSettings {
            vad_sensitivity: 0.0,
            ..VoiceSettings::default()
        };
        let haute = VoiceSettings {
            vad_sensitivity: 1.0,
            ..VoiceSettings::default()
        };
        assert!(basse.vad_threshold() > haute.vad_threshold());
    }

    // ---- WAV -------------------------------------------------------------

    #[test]
    fn wav_aller_retour() {
        let samples: Vec<i16> = (0..1_600).map(|index| (index * 7) as i16).collect();
        let bytes = write_wav_pcm16(16_000, &samples);
        let (rate, channels, decoded) = read_wav_pcm16(&bytes).expect("WAV");
        assert_eq!(rate, 16_000);
        assert_eq!(channels, 1);
        assert_eq!(decoded, samples);
    }

    #[test]
    fn wav_rejette_un_fichier_invalide() {
        assert!(read_wav_pcm16(b"pas un wav").is_err());
    }
}
