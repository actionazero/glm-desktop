//! Options d'échantillonnage normalisées et capacités par protocole.
//!
//! Les options voyagent du serveur compatible OpenAI jusqu'au corps HTTP de
//! chaque provider. Une option absente laisse le provider appliquer son défaut
//! historique : `SamplingOptions::default()` ne change donc aucun comportement.

use serde::{Deserialize, Serialize};

use crate::provider::Protocol;

/// Paramètres d'échantillonnage réellement transmissibles.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SamplingOptions {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub temperature: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub top_p: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stop: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub seed: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub presence_penalty: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub frequency_penalty: Option<f64>,
    /// Demande explicite du mode de raisonnement du modèle (Ollama).
    ///
    /// `Some(false)` désactive le *thinking* ; `None` conserve le défaut du
    /// provider. Le champ suit le même chemin que les options d'échantillonnage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub think: Option<bool>,
    /// Durée de maintien du modèle en mémoire et du cache KV/prompt Ollama
    /// entre les tours (ex. `30m`, `-1`). `None` laisse le défaut Ollama.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub keep_alive: Option<String>,
    /// Nombre de jetons brouillon du décodage spéculatif Ollama
    /// (`draft_num_predict`). `0` désactive le brouillon.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draft_num_predict: Option<u32>,
}

impl SamplingOptions {
    /// Vrai si aucune option n'a été demandée.
    pub fn is_empty(&self) -> bool {
        self.temperature.is_none()
            && self.top_p.is_none()
            && self.max_tokens.is_none()
            && self.stop.is_empty()
            && self.seed.is_none()
            && self.presence_penalty.is_none()
            && self.frequency_penalty.is_none()
            && self.think.is_none()
            && self.keep_alive.is_none()
            && self.draft_num_predict.is_none()
    }

    /// Premier paramètre demandé mais non pris en charge par `capabilities`.
    pub fn first_unsupported(&self, capabilities: &SamplingCapabilities) -> Option<&'static str> {
        if self.temperature.is_some() && !capabilities.temperature {
            return Some("temperature");
        }
        if self.top_p.is_some() && !capabilities.top_p {
            return Some("top_p");
        }
        if self.max_tokens.is_some() && !capabilities.max_tokens {
            return Some("max_tokens");
        }
        if !self.stop.is_empty() && !capabilities.stop {
            return Some("stop");
        }
        if self.seed.is_some() && !capabilities.seed {
            return Some("seed");
        }
        if self.presence_penalty.is_some() && !capabilities.presence_penalty {
            return Some("presence_penalty");
        }
        if self.frequency_penalty.is_some() && !capabilities.frequency_penalty {
            return Some("frequency_penalty");
        }
        if self.think.is_some() && !capabilities.think {
            return Some("think");
        }
        if self.keep_alive.is_some() && !capabilities.keep_alive {
            return Some("keep_alive");
        }
        if self.draft_num_predict.is_some() && !capabilities.draft_num_predict {
            return Some("draft_num_predict");
        }
        None
    }
}

/// Paramètres acceptés par un protocole donné.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SamplingCapabilities {
    pub temperature: bool,
    pub top_p: bool,
    pub max_tokens: bool,
    pub stop: bool,
    pub seed: bool,
    pub presence_penalty: bool,
    pub frequency_penalty: bool,
    pub think: bool,
    pub keep_alive: bool,
    pub draft_num_predict: bool,
}

impl SamplingCapabilities {
    /// Tous les paramètres (backend de test, OpenAI-compatible complet).
    pub const fn all() -> Self {
        Self {
            temperature: true,
            top_p: true,
            max_tokens: true,
            stop: true,
            seed: true,
            presence_penalty: true,
            frequency_penalty: true,
            think: true,
            keep_alive: true,
            draft_num_predict: true,
        }
    }

    /// Capacités réelles du protocole.
    ///
    /// - OpenAI-compatible : tout est transmis tel quel (hors options propres
    ///   à Ollama, refusées explicitement).
    /// - Ollama : toutes les options natives, dont `keep_alive` et
    ///   `draft_num_predict` (décodage spéculatif et cache KV/prompt).
    /// - Anthropic : `temperature`, `top_p`, `max_tokens`, `stop_sequences` ;
    ///   pas de `seed` ni de pénalités dans l'API Messages.
    /// - Google Gemini : `temperature`, `topP`, `maxOutputTokens`,
    ///   `stopSequences`, `seed`, `presencePenalty`, `frequencyPenalty`.
    pub const fn for_protocol(protocol: Protocol) -> Self {
        match protocol {
            Protocol::OpenAiCompat => Self {
                think: false,
                keep_alive: false,
                draft_num_predict: false,
                ..Self::all()
            },
            Protocol::Ollama => Self {
                temperature: true,
                top_p: true,
                max_tokens: true,
                stop: true,
                seed: true,
                presence_penalty: true,
                frequency_penalty: true,
                think: true,
                keep_alive: true,
                draft_num_predict: true,
            },
            Protocol::Anthropic => Self {
                temperature: true,
                top_p: true,
                max_tokens: true,
                stop: true,
                seed: false,
                presence_penalty: false,
                frequency_penalty: false,
                think: false,
                keep_alive: false,
                draft_num_predict: false,
            },
            Protocol::Google => Self {
                think: false,
                keep_alive: false,
                draft_num_predict: false,
                ..Self::all()
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::provider::Protocol;

    #[test]
    fn default_options_change_nothing() {
        let options = SamplingOptions::default();
        assert!(options.is_empty());
        assert!(options
            .first_unsupported(&SamplingCapabilities::all())
            .is_none());
    }

    #[test]
    fn detects_unsupported_parameters_by_protocol() {
        let options = SamplingOptions {
            seed: Some(7),
            presence_penalty: Some(0.5),
            ..SamplingOptions::default()
        };
        assert_eq!(
            options.first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Anthropic)),
            Some("seed")
        );
        assert!(options
            .first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Ollama))
            .is_none());
        assert!(options
            .first_unsupported(&SamplingCapabilities::for_protocol(Protocol::OpenAiCompat))
            .is_none());
    }

    #[test]
    fn stop_is_a_list_of_strings() {
        let options = SamplingOptions {
            stop: vec!["STOP".into()],
            ..SamplingOptions::default()
        };
        assert!(!options.is_empty());
        assert_eq!(
            options.first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Google)),
            None
        );
    }

    #[test]
    fn think_is_only_offered_by_ollama() {
        let options = SamplingOptions {
            think: Some(false),
            ..SamplingOptions::default()
        };
        assert!(!options.is_empty());
        assert!(options
            .first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Ollama))
            .is_none());
        assert_eq!(
            options.first_unsupported(&SamplingCapabilities::for_protocol(Protocol::OpenAiCompat)),
            Some("think")
        );
        assert_eq!(
            options.first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Anthropic)),
            Some("think")
        );
        assert_eq!(
            options.first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Google)),
            Some("think")
        );
    }

    #[test]
    fn keep_alive_and_draft_num_predict_are_ollama_only() {
        let options = SamplingOptions {
            keep_alive: Some("30m".into()),
            draft_num_predict: Some(4),
            ..SamplingOptions::default()
        };
        assert!(!options.is_empty());
        assert!(options
            .first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Ollama))
            .is_none());
        assert_eq!(
            options.first_unsupported(&SamplingCapabilities::for_protocol(Protocol::OpenAiCompat)),
            Some("keep_alive")
        );
        assert_eq!(
            options.first_unsupported(&SamplingCapabilities::for_protocol(Protocol::Anthropic)),
            Some("keep_alive")
        );
    }
}
