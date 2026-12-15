//! Endpoints API des agents : injection de la configuration du fournisseur
//! choisi par l'utilisateur (URL de base, clé, modèle) dans les variables
//! d'environnement ou la configuration inline attendues par chaque CLI.
//!
//! La clé API n'est jamais écrite dans un fichier ni dans la base : elle est
//! lue dans le Secret Service et transmise à l'enfant par l'environnement.

use serde::Serialize;
use serde_json::{json, Value};

/// Nom du fournisseur déclaré dans la configuration OpenCode.
pub const OPENCODE_FLEET_PROVIDER: &str = "glm-fleet";
const OPENCODE_CONFIG_ENV: &str = "OPENCODE_CONFIG_CONTENT";

/// Protocole parlé par un endpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EndpointProtocol {
    Openai,
    Anthropic,
    Gemini,
}

impl EndpointProtocol {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Openai => "openai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        match value {
            "openai" => Some(Self::Openai),
            "anthropic" => Some(Self::Anthropic),
            "gemini" => Some(Self::Gemini),
            _ => None,
        }
    }
}

/// Capacité d'endpoint exposée à l'interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndpointCapability {
    pub protocol: EndpointProtocol,
}

/// Fournisseur ciblé par un agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointTarget {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: Option<String>,
}

/// Variables d'environnement et arguments produits par l'injection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndpointPlan {
    pub env: Vec<(String, String)>,
    pub args: Vec<String>,
}

/// Mode d'injection de la configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointMode {
    /// Variables d'environnement seules.
    Env,
    /// Configuration JSON OpenCode (`OPENCODE_CONFIG_CONTENT`).
    Opencode,
}

/// Liaison d'un agent intégré vers une famille d'endpoints.
#[derive(Debug, Clone)]
pub struct EndpointBinding {
    pub protocol: EndpointProtocol,
    pub mode: EndpointMode,
    /// Variable d'environnement recevant l'URL de base.
    pub base_url_env: &'static str,
    /// Variable d'environnement recevant la clé API.
    pub api_key_env: &'static str,
    /// Variable d'environnement recevant le modèle, si le CLI en a une.
    pub model_env: Option<&'static str>,
    /// Variables forcées en plus (`GOOSE_PROVIDER=openai`, etc.).
    pub extra: &'static [(&'static str, &'static str)],
    /// Variables vidées pour éviter une authentification concurrente
    /// (`ANTHROPIC_API_KEY` quand on passe par un jeton de passerelle).
    pub blank: &'static [&'static str],
    /// Drapeau recevant le modèle (`--model`, `-m`).
    pub model_flag: Option<&'static str>,
    /// Préfixe du modèle passé en argument (`openai/` pour Aider).
    pub model_prefix: &'static str,
    /// Découpe l'URL de base en hôte + chemin (`OPENAI_HOST` / `OPENAI_BASE_PATH`).
    pub host_path: Option<(&'static str, &'static str)>,
}

impl EndpointBinding {
    /// Liaison par configuration JSON OpenCode.
    pub fn opencode(protocol: EndpointProtocol) -> Self {
        Self {
            protocol,
            mode: EndpointMode::Opencode,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        }
    }

    pub fn capability(&self) -> EndpointCapability {
        EndpointCapability {
            protocol: self.protocol,
        }
    }

    /// Construit les variables et arguments à appliquer au processus enfant.
    ///
    /// `existing` est la configuration OpenCode déjà présente
    /// (`OPENCODE_CONFIG_CONTENT`), fusionnée plutôt qu'écrasée.
    pub fn apply(&self, target: &EndpointTarget, existing: Option<&str>) -> EndpointPlan {
        let base = target.base_url.trim().trim_end_matches('/').to_string();
        if base.is_empty() {
            return EndpointPlan::default();
        }
        let key = target
            .api_key
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let model = target
            .model
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty());

        match self.mode {
            EndpointMode::Env => {
                let mut plan = EndpointPlan::default();
                match self.host_path {
                    Some((host_env, path_env)) => {
                        let (host, path) = split_host_path(&base);
                        plan.env.push((host_env.to_string(), host));
                        plan.env.push((path_env.to_string(), path));
                    }
                    None => plan.env.push((self.base_url_env.to_string(), base)),
                }
                if let Some(key) = key {
                    plan.env
                        .push((self.api_key_env.to_string(), key.to_string()));
                }
                for name in self.blank {
                    plan.env.push(((*name).to_string(), String::new()));
                }
                if let Some(model) = model {
                    if let Some(name) = self.model_env {
                        plan.env.push((name.to_string(), model.to_string()));
                    }
                    if let Some(flag) = self.model_flag {
                        plan.args.push(flag.to_string());
                        plan.args.push(format!("{}{model}", self.model_prefix));
                    }
                }
                for (name, value) in self.extra {
                    plan.env.push(((*name).to_string(), (*value).to_string()));
                }
                plan
            }
            EndpointMode::Opencode => opencode_plan(self.protocol, &base, key, model, existing),
        }
    }
}

/// Sépare une URL de base en hôte et chemin OpenAI (`/v1` → `v1/chat/completions`).
fn split_host_path(base: &str) -> (String, String) {
    let trimmed = base.trim_end_matches('/');
    let host = trimmed
        .strip_suffix("/v1")
        .unwrap_or(trimmed)
        .trim_end_matches('/')
        .to_string();
    (host, "v1/chat/completions".to_string())
}

fn opencode_plan(
    protocol: EndpointProtocol,
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    existing: Option<&str>,
) -> EndpointPlan {
    let mut root: Value = existing
        .and_then(|text| serde_json::from_str::<Value>(text).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));

    let npm = match protocol {
        EndpointProtocol::Anthropic => "@ai-sdk/anthropic",
        _ => "@ai-sdk/openai-compatible",
    };
    let mut options = json!({ "baseURL": base });
    if let Some(key) = key {
        options["apiKey"] = json!(key);
    }
    let mut provider = json!({
        "npm": npm,
        "name": "GLM Desktop",
        "options": options,
    });
    if let Some(model) = model {
        let mut models = serde_json::Map::new();
        models.insert(model.to_string(), json!({ "name": model }));
        provider["models"] = Value::Object(models);
    }
    root["provider"][OPENCODE_FLEET_PROVIDER] = provider;
    if let Some(model) = model {
        root["model"] = json!(format!("{OPENCODE_FLEET_PROVIDER}/{model}"));
    }

    EndpointPlan {
        env: vec![(OPENCODE_CONFIG_ENV.to_string(), root.to_string())],
        args: Vec::new(),
    }
}

/// Liaison d'endpoint des agents intégrés. `None` pour les agents qui ne
/// fonctionnent qu'avec leur propre compte ou leur propre configuration.
pub fn builtin_binding(id: &str) -> Option<EndpointBinding> {
    let binding = match id {
        // Passerelle Anthropic : ANTHROPIC_BASE_URL + jeton de passerelle.
        "claude-code" => EndpointBinding {
            protocol: EndpointProtocol::Anthropic,
            mode: EndpointMode::Env,
            base_url_env: "ANTHROPIC_BASE_URL",
            api_key_env: "ANTHROPIC_AUTH_TOKEN",
            model_env: Some("ANTHROPIC_MODEL"),
            extra: &[],
            blank: &["ANTHROPIC_API_KEY"],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Endpoint OpenAI-compatible : la configuration fournisseur est
        // fusionnée dans OPENCODE_CONFIG_CONTENT (voir opencode_plan).
        "opencode" => EndpointBinding::opencode(EndpointProtocol::Openai),
        "codex" => EndpointBinding {
            protocol: EndpointProtocol::Openai,
            mode: EndpointMode::Env,
            base_url_env: "OPENAI_BASE_URL",
            api_key_env: "OPENAI_API_KEY",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: Some("-m"),
            model_prefix: "",
            host_path: None,
        },
        "gemini" => EndpointBinding {
            protocol: EndpointProtocol::Gemini,
            mode: EndpointMode::Env,
            base_url_env: "GOOGLE_GEMINI_BASE_URL",
            api_key_env: "GEMINI_API_KEY",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: Some("-m"),
            model_prefix: "",
            host_path: None,
        },
        "aider" => EndpointBinding {
            protocol: EndpointProtocol::Openai,
            mode: EndpointMode::Env,
            base_url_env: "OPENAI_API_BASE",
            api_key_env: "OPENAI_API_KEY",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: Some("--model"),
            model_prefix: "openai/",
            host_path: None,
        },
        "goose" => EndpointBinding {
            protocol: EndpointProtocol::Openai,
            mode: EndpointMode::Env,
            base_url_env: "OPENAI_HOST",
            api_key_env: "OPENAI_API_KEY",
            model_env: Some("GOOSE_MODEL"),
            extra: &[("GOOSE_PROVIDER", "openai")],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: Some(("OPENAI_HOST", "OPENAI_BASE_PATH")),
        },
        "qwen" => EndpointBinding {
            protocol: EndpointProtocol::Openai,
            mode: EndpointMode::Env,
            base_url_env: "OPENAI_BASE_URL",
            api_key_env: "OPENAI_API_KEY",
            model_env: Some("OPENAI_MODEL"),
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Hermes Agent (Nous Research) : références OpenAI documentées
        // (OPENAI_BASE_URL, OPENAI_API_KEY) et HERMES_MODEL pour le modèle.
        "hermes" => EndpointBinding {
            protocol: EndpointProtocol::Openai,
            mode: EndpointMode::Env,
            base_url_env: "OPENAI_BASE_URL",
            api_key_env: "OPENAI_API_KEY",
            model_env: Some("HERMES_MODEL"),
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        _ => return None,
    };
    Some(binding)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(base: &str, model: Option<&str>) -> EndpointTarget {
        EndpointTarget {
            base_url: base.into(),
            api_key: Some("sk-test".into()),
            model: model.map(str::to_string),
        }
    }

    #[test]
    fn injects_qwen_endpoint() {
        let binding = builtin_binding("qwen").expect("liaison qwen");
        let plan = binding.apply(&target("https://api.exemple.fr/v1/", Some("glm-4.6")), None);
        assert!(plan
            .env
            .contains(&("OPENAI_BASE_URL".into(), "https://api.exemple.fr/v1".into())));
        assert!(plan
            .env
            .contains(&("OPENAI_API_KEY".into(), "sk-test".into())));
        assert!(plan
            .env
            .contains(&("OPENAI_MODEL".into(), "glm-4.6".into())));
        assert!(plan.args.is_empty());
    }

    #[test]
    fn injects_claude_gateway_and_blanks_api_key() {
        let binding = builtin_binding("claude-code").expect("liaison claude");
        let plan = binding.apply(
            &target("https://gw.exemple.fr", Some("claude-sonnet-4")),
            None,
        );
        assert!(plan
            .env
            .contains(&("ANTHROPIC_BASE_URL".into(), "https://gw.exemple.fr".into())));
        assert!(plan
            .env
            .contains(&("ANTHROPIC_AUTH_TOKEN".into(), "sk-test".into())));
        assert!(plan
            .env
            .contains(&("ANTHROPIC_API_KEY".into(), String::new())));
        assert!(plan
            .env
            .contains(&("ANTHROPIC_MODEL".into(), "claude-sonnet-4".into())));
    }

    #[test]
    fn splits_goose_host_and_path() {
        let binding = builtin_binding("goose").expect("liaison goose");
        let plan = binding.apply(&target("http://localhost:11434/v1", Some("qwen3")), None);
        assert!(plan
            .env
            .contains(&("OPENAI_HOST".into(), "http://localhost:11434".into())));
        assert!(plan
            .env
            .contains(&("OPENAI_BASE_PATH".into(), "v1/chat/completions".into())));
        assert!(plan
            .env
            .contains(&("GOOSE_PROVIDER".into(), "openai".into())));
        assert!(plan.env.contains(&("GOOSE_MODEL".into(), "qwen3".into())));
    }

    #[test]
    fn prefixe_le_modele_pour_aider() {
        let binding = builtin_binding("aider").expect("liaison aider");
        let plan = binding.apply(&target("https://api.exemple.fr/v1", Some("glm-4.6")), None);
        assert!(plan
            .env
            .contains(&("OPENAI_API_BASE".into(), "https://api.exemple.fr/v1".into())));
        assert_eq!(
            plan.args,
            vec!["--model".to_string(), "openai/glm-4.6".to_string()]
        );
    }

    #[test]
    fn fusionne_la_configuration_opencode() {
        let binding = builtin_binding("opencode").expect("liaison opencode");
        let existing = r#"{"mcp":{"glm-desktop":{"type":"local"}}}"#;
        let plan = binding.apply(
            &target("https://api.exemple.fr/v1", Some("glm-4.6")),
            Some(existing),
        );
        let (key, value) = plan.env.first().expect("configuration opencode");
        assert_eq!(key, "OPENCODE_CONFIG_CONTENT");
        let root: Value = serde_json::from_str(value).expect("json valide");
        assert_eq!(root["model"], "glm-fleet/glm-4.6");
        assert_eq!(
            root["provider"]["glm-fleet"]["options"]["baseURL"],
            "https://api.exemple.fr/v1"
        );
        assert_eq!(
            root["provider"]["glm-fleet"]["options"]["apiKey"],
            "sk-test"
        );
        assert_eq!(
            root["provider"]["glm-fleet"]["models"]["glm-4.6"]["name"],
            "glm-4.6"
        );
        // La configuration existante (pont MCP) est conservée.
        assert!(root["mcp"]["glm-desktop"].is_object());
    }

    #[test]
    fn injects_hermes_endpoint() {
        let binding = builtin_binding("hermes").expect("liaison hermes");
        let plan = binding.apply(&target("https://api.exemple.fr/v1/", Some("glm-4.6")), None);
        assert!(plan.args.is_empty());
        assert!(plan
            .env
            .contains(&("OPENAI_BASE_URL".into(), "https://api.exemple.fr/v1".into())));
        assert!(plan
            .env
            .contains(&("OPENAI_API_KEY".into(), "sk-test".into())));
        assert!(plan
            .env
            .contains(&("HERMES_MODEL".into(), "glm-4.6".into())));
        assert!(plan.args.is_empty());
    }

    #[test]
    fn les_agents_lies_au_compte_nont_pas_de_liaison() {
        for id in [
            "amp",
            "copilot",
            "droid",
            "iflow",
            "crush",
            "plandex",
            // Nouveaux adaptateurs liés à leur propre compte (pas de variable
            // d'environnement d'URL de base documentée pour l'instant).
            "pi",
            "openclaw",
            "antigravity",
            "kimi",
            "cursor",
            "kiro",
            "vibe",
            "cline",
            // DSH garde son authentification propre (`DEEPSEEK_API_KEY` dans
            // l'environnement ou le service de credentials de dsh).
            "dsh",
        ] {
            assert!(
                builtin_binding(id).is_none(),
                "{id} ne doit pas exposer d'endpoint"
            );
        }
    }
}
