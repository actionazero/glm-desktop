//! Endpoints API des agents : injection de la configuration du fournisseur
//! choisi par l'utilisateur (URL de base, clé, modèle) dans les variables
//! d'environnement, les arguments ou les fichiers de configuration inline
//! attendus par chaque CLI.
//!
//! La clé API n'est jamais écrite dans un fichier ni dans la base : elle est
//! lue dans le Secret Service et transmise à l'enfant par l'environnement.
//! Les fichiers générés (Hermes, DSH) référencent une variable
//! d'environnement et sont créés en mode 0600.

use serde::Serialize;
use serde_json::{json, Value};

/// Nom du fournisseur déclaré dans la configuration OpenCode.
pub const OPENCODE_FLEET_PROVIDER: &str = "glm-fleet";
const OPENCODE_CONFIG_ENV: &str = "OPENCODE_CONFIG_CONTENT";
/// Variable d'environnement portant la clé du fournisseur sélectionné.
pub const FLEET_API_KEY_ENV: &str = "GLM_FLEET_API_KEY";
/// Jeton remplacé par le dossier temporaire généré pour un run.
pub const FLEET_DIR_TOKEN: &str = "{GLM_FLEET_DIR}";
/// Mode des fichiers de configuration générés (lisibles par le seul
/// propriétaire, jamais de secret en clair).
pub const CONFIG_FILE_MODE: u32 = 0o600;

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
        match value.trim().to_ascii_lowercase().as_str() {
            "openai" | "ollama" => Some(Self::Openai),
            "anthropic" => Some(Self::Anthropic),
            "gemini" | "google" => Some(Self::Gemini),
            _ => None,
        }
    }
}

/// Normalise l'URL de base d'un provider pour les clients OpenAI-compatibles.
/// Ollama expose son API compatible OpenAI sous `/v1`.
pub fn normalize_provider_base(protocol: &str, base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if protocol.trim().eq_ignore_ascii_case("ollama") && !base.ends_with("/v1") {
        format!("{base}/v1")
    } else {
        base.to_string()
    }
}

/// Capacité d'endpoint exposée à l'interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct EndpointCapability {
    pub protocol: EndpointProtocol,
    pub protocols: Vec<EndpointProtocol>,
}

/// Fournisseur ciblé par un agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointTarget {
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: Option<String>,
    pub protocol: EndpointProtocol,
    pub provider_id: Option<String>,
}

/// Fichier de configuration généré pour un run (sans aucun secret en clair).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndpointFile {
    pub name: String,
    pub content: String,
    pub mode: u32,
}

/// Variables d'environnement, arguments et fichiers produits par l'injection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EndpointPlan {
    pub env: Vec<(String, String)>,
    /// Arguments insérés juste après le binaire, avant le template.
    pub pre_args: Vec<String>,
    /// Arguments ajoutés après le template.
    pub args: Vec<String>,
    /// Fichiers générés dans le dossier `{GLM_FLEET_DIR}` (mode 0600).
    pub files: Vec<EndpointFile>,
    /// Fichiers persistants (cache applicatif) au lieu du dossier temporaire du run.
    pub persistent: bool,
}

impl EndpointPlan {
    pub fn is_empty(&self) -> bool {
        self.env.is_empty()
            && self.pre_args.is_empty()
            && self.args.is_empty()
            && self.files.is_empty()
    }
}

/// Mode d'injection de la configuration.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EndpointMode {
    /// Variables d'environnement seules.
    Env,
    /// Configuration JSON OpenCode (`OPENCODE_CONFIG_CONTENT`) + `--standalone`.
    Opencode,
    /// Surcharges Codex par `-c` et clé par variable d'environnement.
    Codex,
    /// Configuration Claude Code isolée (`CLAUDE_CONFIG_DIR`, settings.json 0600).
    Claude,
    /// Home Hermes isolé avec `config.yaml` 0600 et `key_env`.
    Hermes,
    /// Patch DSH `cordis` 0600 avec `apiKeyEnv` et modèle par défaut.
    Dsh,
    /// Configuration JSON Crush 0600 (`crush.json`) avec clé via env.
    Crush,
    /// Configuration JSON Droid 0600 passée par `--settings`.
    Droid,
    /// Configuration JSON Plandex 0600 dans un `PLANDEX_HOME` isolé.
    Plandex,
    /// `models.json` Pi 0600 dans un `PI_CODING_AGENT_DIR` isolé.
    Pi,
    /// Configuration JSON OpenClaw 0600 via `OPENCLAW_CONFIG_PATH`.
    Openclaw,
    /// Configuration JSON Cline 0600 via `CLINE_CONFIG_PATH`.
    Cline,
    /// `config.toml` Mistral Vibe 0600 dans un `VIBE_HOME` isolé.
    Vibe,
    /// Home isolé avec `.iflow/settings.json` 0600 (auth OpenAI-compatible).
    Iflow,
    /// Variables Gemini officielles + `--settings` éphémère (Antigravity).
    Antigravity,
    /// Agent personnalisé : variables OpenAI/Anthropic standard.
    Custom,
}

/// Liaison d'un agent intégré vers une famille d'endpoints.
#[derive(Debug, Clone)]
pub struct EndpointBinding {
    /// Protocoles supportés, le premier servant de libellé principal.
    pub protocols: &'static [EndpointProtocol],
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
    pub fn opencode(protocols: &'static [EndpointProtocol]) -> Self {
        Self {
            protocols,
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

    /// Liaison d'un agent personnalisé (OpenAI/Anthropic/Gemini standard).
    pub fn custom() -> Self {
        Self {
            protocols: &[
                EndpointProtocol::Openai,
                EndpointProtocol::Anthropic,
                EndpointProtocol::Gemini,
            ],
            mode: EndpointMode::Custom,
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
            protocol: self
                .protocols
                .first()
                .copied()
                .unwrap_or(EndpointProtocol::Openai),
            protocols: self.protocols.to_vec(),
        }
    }

    /// Construit les variables, arguments et fichiers à appliquer au processus
    /// enfant.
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
            EndpointMode::Opencode => opencode_plan(target.protocol, &base, key, model, existing),
            EndpointMode::Codex => codex_plan(&base, key, model),
            EndpointMode::Claude => claude_plan(&base, key, model),
            EndpointMode::Hermes => hermes_plan(
                &base,
                key,
                model,
                target.protocol,
                target.provider_id.as_deref(),
            ),
            EndpointMode::Dsh => dsh_plan(&base, key, model, target.protocol),
            EndpointMode::Crush => crush_plan(&base, key, model, target.protocol),
            EndpointMode::Droid => droid_plan(&base, key, model, target.protocol),
            EndpointMode::Plandex => plandex_plan(&base, key, model, target.protocol),
            EndpointMode::Pi => pi_plan(&base, key, model, target.protocol),
            EndpointMode::Openclaw => openclaw_plan(&base, key, model, target.protocol),
            EndpointMode::Cline => cline_plan(&base, key, model, target.protocol),
            EndpointMode::Vibe => vibe_plan(&base, key, model, target.protocol),
            EndpointMode::Iflow => iflow_plan(&base, key, model),
            EndpointMode::Antigravity => antigravity_plan(&base, key, model),
            EndpointMode::Custom => custom_plan(target.protocol, &base, key, model),
        }
    }

    /// Libellé court du mode d'injection (documentation générée).
    pub fn mode_label(&self) -> &'static str {
        match self.mode {
            EndpointMode::Env => "env",
            EndpointMode::Opencode => "opencode-config",
            EndpointMode::Codex => "codex-flags",
            EndpointMode::Claude => "claude-home",
            EndpointMode::Hermes => "hermes-home",
            EndpointMode::Dsh => "dsh-patch",
            EndpointMode::Crush => "crush-config",
            EndpointMode::Droid => "droid-settings",
            EndpointMode::Plandex => "plandex-home",
            EndpointMode::Pi => "pi-models",
            EndpointMode::Openclaw => "openclaw-config",
            EndpointMode::Cline => "cline-config",
            EndpointMode::Vibe => "vibe-config",
            EndpointMode::Iflow => "iflow-config",
            EndpointMode::Antigravity => "antigravity-env",
            EndpointMode::Custom => "custom-env",
        }
    }

    /// Résumé lisible des variables et fichiers injectés (sans secret).
    pub fn injection_summary(&self) -> String {
        match self.mode {
            EndpointMode::Env => {
                let mut parts = vec![self.base_url_env.to_string()];
                if !self.api_key_env.is_empty() {
                    parts.push(self.api_key_env.to_string());
                }
                if let Some(model) = self.model_env {
                    parts.push(model.to_string());
                }
                if let Some(flag) = self.model_flag {
                    parts.push(format!("{flag} <modele>"));
                }
                if !self.extra.is_empty() {
                    parts.push(
                        self.extra
                            .iter()
                            .map(|(key, _)| (*key).to_string())
                            .collect::<Vec<_>>()
                            .join(", "),
                    );
                }
                format!("env {}", parts.join(" / "))
            }
            EndpointMode::Opencode => "OPENCODE_CONFIG_CONTENT + --standalone".into(),
            EndpointMode::Codex => "-c provider glm-fleet + env GLM_FLEET_API_KEY".into(),
            EndpointMode::Claude => "CLAUDE_CONFIG_DIR + settings.json 0600 + env".into(),
            EndpointMode::Hermes => "HERMES_HOME + config.yaml 0600 + env".into(),
            EndpointMode::Dsh => "DSH_HOME + patch.yml 0600 + env".into(),
            EndpointMode::Crush => "CRUSH_CONFIG + crush.json 0600 + env".into(),
            EndpointMode::Droid => "--settings settings.json 0600 + env".into(),
            EndpointMode::Plandex => "PLANDEX_HOME + models.json 0600 + env".into(),
            EndpointMode::Pi => "PI_CODING_AGENT_DIR + models.json 0600 + env".into(),
            EndpointMode::Openclaw => "OPENCLAW_CONFIG_PATH + openclaw.json 0600 + env".into(),
            EndpointMode::Cline => "CLINE_CONFIG_PATH + cline.json 0600 + env".into(),
            EndpointMode::Vibe => "VIBE_HOME + config.toml 0600 + env".into(),
            EndpointMode::Iflow => "HOME isolé + .iflow/settings.json 0600 + env".into(),
            EndpointMode::Antigravity => {
                "GEMINI_API_KEY + GOOGLE_GEMINI_BASE_URL + --settings".into()
            }
            EndpointMode::Custom => "OPENAI_*/ANTHROPIC_*/GOOGLE_GEMINI_* + env".into(),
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

fn json_string(value: &str) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| "\"\"".into())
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

    let package = match protocol {
        EndpointProtocol::Anthropic => "@opencode/ai/providers/anthropic",
        EndpointProtocol::Gemini => "@opencode/ai/providers/google",
        EndpointProtocol::Openai => "@opencode/ai/providers/openai-compatible",
    };
    let mut settings = json!({ "baseURL": base });
    if key.is_some() {
        // Référence à la variable d'environnement : aucun secret dans le JSON.
        settings["apiKey"] = json!(format!("{{env:{FLEET_API_KEY_ENV}}}"));
    }
    let mut provider = json!({
        "package": package,
        "name": "GLM Desktop",
        "settings": settings,
    });
    if let Some(model) = model {
        let mut models = serde_json::Map::new();
        models.insert(model.to_string(), json!({ "name": model }));
        provider["models"] = Value::Object(models);
    }
    if !root.get("providers").map(Value::is_object).unwrap_or(false) {
        root["providers"] = json!({});
    }
    root["providers"][OPENCODE_FLEET_PROVIDER] = provider;
    if let Some(model) = model {
        root["model"] = json!(format!("{OPENCODE_FLEET_PROVIDER}/{model}"));
    }

    let mut env = vec![(OPENCODE_CONFIG_ENV.to_string(), root.to_string())];
    if let Some(key) = key {
        env.push((FLEET_API_KEY_ENV.to_string(), key.to_string()));
    }
    EndpointPlan {
        env,
        // Le serveur d'arrière-plan OpenCode ignore la configuration injectée :
        // `--standalone` démarre un serveur privé qui la lit.
        pre_args: vec!["--standalone".to_string()],
        args: Vec::new(),
        files: Vec::new(),
        persistent: false,
    }
}

fn claude_plan(base: &str, key: Option<&str>, model: Option<&str>) -> EndpointPlan {
    let mut env = vec![
        (
            String::from("CLAUDE_CONFIG_DIR"),
            FLEET_DIR_TOKEN.to_string(),
        ),
        (String::from("ANTHROPIC_API_KEY"), String::new()),
        (String::from("CLAUDE_CODE_OAUTH_TOKEN"), String::new()),
    ];
    if let Some(key) = key {
        env.push((String::from("ANTHROPIC_AUTH_TOKEN"), key.to_string()));
    }
    let mut settings_env = serde_json::Map::new();
    settings_env.insert("ANTHROPIC_BASE_URL".into(), json!(base));
    if let Some(model) = model {
        settings_env.insert("ANTHROPIC_MODEL".into(), json!(model));
        for key in [
            "ANTHROPIC_SMALL_FAST_MODEL",
            "ANTHROPIC_DEFAULT_OPUS_MODEL",
            "ANTHROPIC_DEFAULT_SONNET_MODEL",
            "ANTHROPIC_DEFAULT_HAIKU_MODEL",
        ] {
            settings_env.insert(key.into(), json!(model));
        }
    }
    let content = serde_json::to_string_pretty(&json!({ "env": settings_env }))
        .unwrap_or_else(|_| "{}".into());
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args: Vec::new(),
        files: vec![EndpointFile {
            name: "settings.json".to_string(),
            content: format!("{content}\n"),
            mode: CONFIG_FILE_MODE,
        }],
        persistent: false,
    }
}

fn codex_plan(base: &str, key: Option<&str>, model: Option<&str>) -> EndpointPlan {
    let mut env = Vec::new();
    if let Some(key) = key {
        env.push((FLEET_API_KEY_ENV.to_string(), key.to_string()));
    }
    let mut args = vec![
        "-c".to_string(),
        "model_provider=\"glm-fleet\"".to_string(),
        "-c".to_string(),
        "model_providers.glm-fleet.name=\"GLM Desktop\"".to_string(),
        "-c".to_string(),
        format!("model_providers.glm-fleet.base_url={}", json_string(base)),
        "-c".to_string(),
        "model_providers.glm-fleet.wire_api=\"responses\"".to_string(),
        "-c".to_string(),
        "approval_policy=\"never\"".to_string(),
    ];
    if key.is_some() {
        args.push("-c".to_string());
        args.push(format!(
            "model_providers.glm-fleet.env_key=\"{FLEET_API_KEY_ENV}\""
        ));
    } else {
        args.push("-c".to_string());
        args.push("model_providers.glm-fleet.requires_openai_auth=false".to_string());
    }
    if let Some(model) = model {
        args.push("-m".to_string());
        args.push(model.to_string());
    }
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args,
        files: Vec::new(),
        persistent: false,
    }
}

fn hermes_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
    provider_id: Option<&str>,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut env = vec![(String::from("HERMES_HOME"), FLEET_DIR_TOKEN.to_string())];
    if let Some(key) = key {
        env.push((FLEET_API_KEY_ENV.to_string(), key.to_string()));
    }
    let mut lines = vec![
        "providers:".to_string(),
        "  glm-fleet:".to_string(),
        format!("    base_url: {}", json_string(base)),
    ];
    if let (Some(_), Some(provider_id)) = (key, provider_id) {
        let escaped = provider_id.replace('\'', "'\\''");
        lines.push(format!(
            "    key_cmd: \"secret-tool lookup service glm-desktop account '{escaped}'\""
        ));
    } else if key.is_some() {
        lines.push(format!("    key_env: {FLEET_API_KEY_ENV}"));
    }
    match protocol {
        EndpointProtocol::Anthropic => lines.push("    api_mode: anthropic_messages".to_string()),
        EndpointProtocol::Gemini => lines.push("    api_mode: chat_completions".to_string()),
        EndpointProtocol::Openai => lines.push("    api_mode: chat_completions".to_string()),
    }
    lines.push("    models:".to_string());
    lines.push(format!("      {}: {{}}", json_string(model_id)));
    lines.push("model:".to_string());
    lines.push("  provider: glm-fleet".to_string());
    lines.push(format!("  default: {}", json_string(model_id)));
    lines.push("gateway:".to_string());
    lines.push("  unmanaged_idle_exit_seconds: 2".to_string());
    let content = format!("{}\n", lines.join("\n"));
    let mut args = Vec::new();
    if let Some(model) = model {
        args.push("-m".to_string());
        args.push(model.to_string());
    }
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args,
        files: vec![EndpointFile {
            name: "config.yaml".to_string(),
            content,
            mode: CONFIG_FILE_MODE,
        }],
        persistent: true,
    }
}

fn dsh_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let api = match protocol {
        EndpointProtocol::Anthropic => "anthropic-messages",
        EndpointProtocol::Gemini => "google-generative-ai",
        EndpointProtocol::Openai => "openai-completions",
    };
    let mut env = vec![(String::from("DSH_HOME"), FLEET_DIR_TOKEN.to_string())];
    if let Some(key) = key {
        env.push((FLEET_API_KEY_ENV.to_string(), key.to_string()));
    }
    let mut lines = vec![
        "- id: llm-pi-ai".to_string(),
        "  config:".to_string(),
        "    providers:".to_string(),
        "      glm-fleet:".to_string(),
    ];
    if key.is_some() {
        lines.push(format!("        apiKeyEnv: {FLEET_API_KEY_ENV}"));
    }
    lines.push(format!("        api: {api}"));
    lines.push(format!("        baseURL: {}", json_string(base)));
    lines.push("        models:".to_string());
    lines.push(format!("          - id: {}", json_string(model_id)));
    lines.push("- id: agent-default-model".to_string());
    lines.push("  config:".to_string());
    lines.push("    provider: glm-fleet".to_string());
    lines.push(format!("    model: {}", json_string(model_id)));
    let content = format!("{}\n", lines.join("\n"));
    EndpointPlan {
        env,
        pre_args: vec![
            "--patch".to_string(),
            format!("{FLEET_DIR_TOKEN}/patch.yml"),
        ],
        args: Vec::new(),
        files: vec![EndpointFile {
            name: "patch.yml".to_string(),
            content,
            mode: CONFIG_FILE_MODE,
        }],
        persistent: false,
    }
}

fn custom_plan(
    protocol: EndpointProtocol,
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
) -> EndpointPlan {
    let mut env = Vec::new();
    match protocol {
        EndpointProtocol::Anthropic => {
            env.push((String::from("ANTHROPIC_BASE_URL"), base.to_string()));
            if let Some(key) = key {
                env.push((String::from("ANTHROPIC_API_KEY"), key.to_string()));
            }
            if let Some(model) = model {
                env.push((String::from("ANTHROPIC_MODEL"), model.to_string()));
            }
        }
        EndpointProtocol::Gemini => {
            env.push((String::from("GOOGLE_GEMINI_BASE_URL"), base.to_string()));
            if let Some(key) = key {
                env.push((String::from("GEMINI_API_KEY"), key.to_string()));
            }
            if let Some(model) = model {
                env.push((String::from("GEMINI_MODEL"), model.to_string()));
            }
        }
        EndpointProtocol::Openai => {
            env.push((String::from("OPENAI_BASE_URL"), base.to_string()));
            if let Some(key) = key {
                env.push((String::from("OPENAI_API_KEY"), key.to_string()));
            }
            if let Some(model) = model {
                env.push((String::from("OPENAI_MODEL"), model.to_string()));
            }
        }
    }
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args: Vec::new(),
        files: Vec::new(),
        persistent: false,
    }
}

fn provider_type(protocol: EndpointProtocol) -> &'static str {
    match protocol {
        EndpointProtocol::Openai => "openai",
        EndpointProtocol::Anthropic => "anthropic",
        EndpointProtocol::Gemini => "google",
    }
}

fn protocol_api(protocol: EndpointProtocol) -> &'static str {
    match protocol {
        EndpointProtocol::Openai => "openai-completions",
        EndpointProtocol::Anthropic => "anthropic-messages",
        EndpointProtocol::Gemini => "google-generative-ai",
    }
}

fn key_env(key: Option<&str>) -> Vec<(String, String)> {
    key.map(|value| vec![(FLEET_API_KEY_ENV.to_string(), value.to_string())])
        .unwrap_or_default()
}

fn private_file(name: &str, content: String) -> EndpointFile {
    EndpointFile {
        name: name.to_string(),
        content,
        mode: CONFIG_FILE_MODE,
    }
}

fn crush_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut env = vec![(
        String::from("CRUSH_CONFIG"),
        format!("{FLEET_DIR_TOKEN}/crush.json"),
    )];
    env.extend(key_env(key));
    let mut provider = json!({
        "type": provider_type(protocol),
        "base_url": base,
        "models": [{ "id": model_id, "name": model_id }],
    });
    if key.is_some() {
        provider["api_key"] = json!(format!("${FLEET_API_KEY_ENV}"));
    }
    let config = json!({
        "providers": { "glm-fleet": provider },
        "models": {
            "large": { "provider": "glm-fleet", "model": model_id },
            "small": { "provider": "glm-fleet", "model": model_id },
        },
    });
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args: Vec::new(),
        files: vec![private_file(
            "crush.json",
            format!(
                "{}\n",
                serde_json::to_string_pretty(&config).unwrap_or_default()
            ),
        )],
        persistent: false,
    }
}

fn droid_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut entry = json!({
        "model": model_id,
        "displayName": "GLM Desktop",
        "baseUrl": base,
        "provider": match protocol {
            EndpointProtocol::Anthropic => "anthropic",
            EndpointProtocol::Openai | EndpointProtocol::Gemini => {
                "generic-chat-completion-api"
            }
        },
        "maxOutputTokens": 16384,
        "noImageSupport": true,
    });
    if key.is_some() {
        entry["apiKey"] = json!(format!("${{{FLEET_API_KEY_ENV}}}"));
    }
    let config = json!({ "customModels": [entry] });
    let mut args = Vec::new();
    if let Some(model) = model {
        args.push("-m".to_string());
        args.push(model.to_string());
    }
    EndpointPlan {
        env: key_env(key),
        pre_args: vec![
            "--settings".to_string(),
            format!("{FLEET_DIR_TOKEN}/settings.json"),
        ],
        args,
        files: vec![private_file(
            "settings.json",
            format!(
                "{}\n",
                serde_json::to_string_pretty(&config).unwrap_or_default()
            ),
        )],
        persistent: false,
    }
}

fn plandex_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut env = vec![(String::from("PLANDEX_HOME"), FLEET_DIR_TOKEN.to_string())];
    env.extend(key_env(key));
    let mut custom = json!({
        "name": "glm-fleet",
        "provider": provider_type(protocol),
        "baseUrl": base,
        "model": model_id,
    });
    if key.is_some() {
        custom["apiKeyEnv"] = json!(FLEET_API_KEY_ENV);
    }
    let config = json!({ "customModels": [custom] });
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args: Vec::new(),
        files: vec![private_file(
            "models.json",
            format!(
                "{}\n",
                serde_json::to_string_pretty(&config).unwrap_or_default()
            ),
        )],
        persistent: false,
    }
}

fn pi_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut env = vec![(
        String::from("PI_CODING_AGENT_DIR"),
        FLEET_DIR_TOKEN.to_string(),
    )];
    env.extend(key_env(key));
    let mut provider = json!({
        "baseUrl": base,
        "api": protocol_api(protocol),
        "models": [{ "id": model_id, "name": model_id }],
    });
    if key.is_some() {
        provider["apiKey"] = json!(format!("${{{FLEET_API_KEY_ENV}}}"));
    }
    let config = json!({ "providers": { "glm-fleet": provider } });
    let mut args = Vec::new();
    if let Some(model) = model {
        args.push("--model".to_string());
        args.push(model.to_string());
    }
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args,
        files: vec![private_file(
            "models.json",
            format!(
                "{}\n",
                serde_json::to_string_pretty(&config).unwrap_or_default()
            ),
        )],
        persistent: false,
    }
}

fn openclaw_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut env = vec![
        (
            String::from("OPENCLAW_CONFIG_PATH"),
            format!("{FLEET_DIR_TOKEN}/openclaw.json"),
        ),
        (String::from("HOME"), FLEET_DIR_TOKEN.to_string()),
    ];
    env.extend(key_env(key));
    let mut provider = json!({
        "baseUrl": base,
        "api": protocol_api(protocol),
        "models": [{ "id": model_id, "name": model_id }],
    });
    if key.is_some() {
        provider["apiKey"] = json!(format!("${{{FLEET_API_KEY_ENV}}}"));
    }
    let config = json!({
        "models": { "providers": { "glm-fleet": provider } },
        "agents": {
            "defaults": {
                "workspace": FLEET_DIR_TOKEN,
                "model": { "primary": format!("glm-fleet/{model_id}") },
            }
        },
    });
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args: Vec::new(),
        files: vec![private_file(
            "openclaw.json",
            format!(
                "{}\n",
                serde_json::to_string_pretty(&config).unwrap_or_default()
            ),
        )],
        persistent: false,
    }
}

fn cline_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    _protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut env = vec![
        (String::from("OPENAI_BASE_URL"), base.to_string()),
        (String::from("CLINE_TRUST_WORKSPACE"), "1".to_string()),
    ];
    if let Some(key) = key {
        env.push((String::from("OPENAI_API_KEY"), key.to_string()));
    }
    let config = json!({
        "version": 1,
        "lastUsedProvider": "openai-compatible",
        "modes": {},
        "providers": {
            "openai-compatible": {
                "settings": {
                    "provider": "openai-compatible",
                    "apiKey": "",
                    "model": model_id,
                    "baseUrl": base,
                },
                "updatedAt": "2026-01-01T00:00:00.000Z",
                "tokenSource": "manual",
            }
        },
    });
    EndpointPlan {
        env,
        pre_args: vec!["--data-dir".to_string(), format!("{FLEET_DIR_TOKEN}/data")],
        args: Vec::new(),
        files: vec![private_file(
            "data/settings/providers.json",
            format!(
                "{}\n",
                serde_json::to_string_pretty(&config).unwrap_or_default()
            ),
        )],
        persistent: false,
    }
}

fn vibe_plan(
    base: &str,
    key: Option<&str>,
    model: Option<&str>,
    protocol: EndpointProtocol,
) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let alias = "glm-fleet-model";
    let mut env = vec![(String::from("VIBE_HOME"), FLEET_DIR_TOKEN.to_string())];
    env.extend(key_env(key));
    let api_style = match protocol {
        EndpointProtocol::Openai => "openai",
        EndpointProtocol::Anthropic => "anthropic",
        EndpointProtocol::Gemini => "google",
    };
    let mut lines = vec![
        format!("active_model = {}", json_string(alias)),
        "default_approval_policy = \"auto-approve\"".to_string(),
        "enable_auto_approve = true".to_string(),
        "".to_string(),
        "[[providers]]".to_string(),
        "name = \"glm-fleet\"".to_string(),
        format!("api_base = {}", json_string(base)),
        format!("api_style = {}", json_string(api_style)),
    ];
    if key.is_some() {
        lines.push(format!(
            "api_key_env_var = {}",
            json_string(FLEET_API_KEY_ENV)
        ));
    }
    lines.push("".to_string());
    lines.push(format!("[models.{}]", alias));
    lines.push(format!("name = {}", json_string(model_id)));
    lines.push("provider = \"glm-fleet\"".to_string());
    lines.push(format!("alias = {}", json_string(alias)));
    lines.push(format!("display_name = {}", json_string(model_id)));
    let content = format!("{}\n", lines.join("\n"));
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args: Vec::new(),
        files: vec![private_file("config.toml", content)],
        persistent: false,
    }
}

fn iflow_plan(base: &str, key: Option<&str>, model: Option<&str>) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    let mut env = vec![(String::from("HOME"), FLEET_DIR_TOKEN.to_string())];
    if let Some(key) = key {
        env.push((FLEET_API_KEY_ENV.to_string(), key.to_string()));
    }
    let api_key = if key.is_some() {
        format!("${{{FLEET_API_KEY_ENV}}}")
    } else {
        String::new()
    };
    let config = json!({
        "selectedAuthType": "openai-compatible",
        "apiKey": api_key,
        "baseUrl": base,
        "modelName": model_id,
    });
    EndpointPlan {
        env,
        pre_args: Vec::new(),
        args: Vec::new(),
        files: vec![private_file(
            ".iflow/settings.json",
            format!(
                "{}\n",
                serde_json::to_string_pretty(&config).unwrap_or_default()
            ),
        )],
        persistent: false,
    }
}

fn antigravity_plan(base: &str, key: Option<&str>, model: Option<&str>) -> EndpointPlan {
    let model_id = model.unwrap_or("default");
    // Le CLI Antigravity lit settings.json dans son propre dossier
    // (`~/.gemini/antigravity-cli`) et ignore `ANTIGRAVITY_CONFIG_DIR`. On
    // passe donc la configuration éphémère par `--settings` et l'auth Gemini
    // par les variables officielles (`GEMINI_API_KEY`,
    // `GOOGLE_GEMINI_BASE_URL`). L'URL de base Gemini ne doit pas finir par
    // `/v1` : le SDK ajoute lui-même `/v1beta`.
    let trimmed = base.trim_end_matches('/');
    let gemini_base = trimmed.strip_suffix("/v1").unwrap_or(trimmed);
    let mut env = vec![(
        String::from("GOOGLE_GEMINI_BASE_URL"),
        gemini_base.to_string(),
    )];
    if let Some(key) = key {
        env.push((String::from("GEMINI_API_KEY"), key.to_string()));
    }
    let settings = json!({
        "modelProvider": "gemini",
        "model": model_id,
    })
    .to_string();
    EndpointPlan {
        env,
        pre_args: vec!["--settings".to_string(), settings],
        args: Vec::new(),
        files: Vec::new(),
        persistent: false,
    }
}

const OPENAI_ONLY: &[EndpointProtocol] = &[EndpointProtocol::Openai];
const ANTHROPIC_ONLY: &[EndpointProtocol] = &[EndpointProtocol::Anthropic];
const GEMINI_ONLY: &[EndpointProtocol] = &[EndpointProtocol::Gemini];
const HERMES_PROTOCOLS: &[EndpointProtocol] =
    &[EndpointProtocol::Openai, EndpointProtocol::Anthropic];
const ALL_PROTOCOLS: &[EndpointProtocol] = &[
    EndpointProtocol::Openai,
    EndpointProtocol::Anthropic,
    EndpointProtocol::Gemini,
];

/// Liaison d'endpoint des agents intégrés. `None` pour les agents qui ne
/// fonctionnent qu'avec leur propre compte ou leur propre configuration.
pub fn builtin_binding(id: &str) -> Option<EndpointBinding> {
    // Amp, Cursor CLI et Kiro CLI s'authentifient uniquement auprès de leur
    // service éditeur (compte, jeton ou portail dédié) : aucune injection de
    // fournisseur arbitraire n'est fiable avec ces CLI.
    if matches!(id, "amp" | "cursor" | "kiro") {
        return None;
    }
    let binding = match id {
        // Claude Code : config isolée CLAUDE_CONFIG_DIR (settings 0600 sans
        // secret) pour que ~/.claude/settings.json ne détourne pas le run.
        "claude-code" => EndpointBinding {
            protocols: ANTHROPIC_ONLY,
            mode: EndpointMode::Claude,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Configuration OpenCode V2 fusionnée dans OPENCODE_CONFIG_CONTENT.
        "opencode" => EndpointBinding::opencode(ALL_PROTOCOLS),
        // Codex : provider dédié par `-c`, clé transmise par variable d'env.
        "codex" => EndpointBinding {
            protocols: OPENAI_ONLY,
            mode: EndpointMode::Codex,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        "gemini" => EndpointBinding {
            protocols: GEMINI_ONLY,
            mode: EndpointMode::Env,
            base_url_env: "GOOGLE_GEMINI_BASE_URL",
            api_key_env: "GEMINI_API_KEY",
            model_env: None,
            extra: &[("GEMINI_CLI_AUTH_OVERRIDE", "gemini-api-key")],
            blank: &["GOOGLE_API_KEY"],
            model_flag: Some("-m"),
            model_prefix: "",
            host_path: None,
        },
        "aider" => EndpointBinding {
            protocols: OPENAI_ONLY,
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
            protocols: OPENAI_ONLY,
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
            protocols: OPENAI_ONLY,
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
        // Hermes Agent : home isolé généré (config 0600, key_env) pour que
        // la configuration utilisateur (provider/fournisseur) ne détourne pas
        // la mission et que la clé reste dans l'environnement.
        "hermes" => EndpointBinding {
            protocols: HERMES_PROTOCOLS,
            mode: EndpointMode::Hermes,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // DSH : patch cordis 0600 dans un DSH_HOME isolé, apiKeyEnv.
        "dsh" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Dsh,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // GitHub Copilot CLI : fournisseur personnalisé documenté par variables.
        "copilot" => EndpointBinding {
            protocols: OPENAI_ONLY,
            mode: EndpointMode::Env,
            base_url_env: "COPILOT_PROVIDER_BASE_URL",
            api_key_env: "COPILOT_PROVIDER_API_KEY",
            model_env: Some("COPILOT_MODEL"),
            extra: &[("COPILOT_PROVIDER_TYPE", "openai")],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // iFlow CLI : variables officielles de configuration (auth
        // OpenAI-compatible lue via BASE_URL / API_KEY / MODEL_NAME).
        "iflow" => EndpointBinding {
            protocols: OPENAI_ONLY,
            mode: EndpointMode::Iflow,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Kimi Code : variables KIMI_MODEL_* documentées.
        "kimi" => EndpointBinding {
            protocols: OPENAI_ONLY,
            mode: EndpointMode::Env,
            base_url_env: "KIMI_MODEL_BASE_URL",
            api_key_env: "KIMI_MODEL_API_KEY",
            model_env: Some("KIMI_MODEL_NAME"),
            extra: &[("KIMI_MODEL_PROVIDER_TYPE", "openai")],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Amp : endpoint et clé par variables dédiées.
        "amp" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Env,
            base_url_env: "AMP_URL",
            api_key_env: "AMP_API_KEY",
            model_env: Some("AMP_MODEL"),
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Droid : settings.json 0600 passé par --settings, clé en env.
        "droid" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Droid,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Crush : crush.json 0600 avec api_key référencée par env.
        "crush" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Crush,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Cursor CLI : variables CURSOR_*.
        "cursor" => EndpointBinding {
            protocols: OPENAI_ONLY,
            mode: EndpointMode::Env,
            base_url_env: "CURSOR_BASE_URL",
            api_key_env: "CURSOR_API_KEY",
            model_env: Some("CURSOR_MODEL"),
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Cline : cline.json 0600 via CLINE_CONFIG_PATH, clé en env.
        "cline" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Cline,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Plandex : models.json 0600 dans un PLANDEX_HOME isolé.
        "plandex" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Plandex,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Pi : models.json 0600 dans un PI_CODING_AGENT_DIR isolé.
        "pi" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Pi,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // OpenClaw : openclaw.json 0600 via OPENCLAW_CONFIG_PATH.
        "openclaw" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Openclaw,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Antigravity : variables Gemini officielles + `--settings` éphémère.
        "antigravity" => EndpointBinding {
            protocols: GEMINI_ONLY,
            mode: EndpointMode::Antigravity,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Kiro CLI : variables KIRO_MODEL_* (alias de migration d'Amazon Q).
        "kiro" => EndpointBinding {
            protocols: OPENAI_ONLY,
            mode: EndpointMode::Env,
            base_url_env: "KIRO_MODEL_BASE_URL",
            api_key_env: "KIRO_MODEL_API_KEY",
            model_env: Some("KIRO_MODEL_NAME"),
            extra: &[],
            blank: &[],
            model_flag: None,
            model_prefix: "",
            host_path: None,
        },
        // Mistral Vibe : config.toml 0600 dans un VIBE_HOME isolé.
        "vibe" => EndpointBinding {
            protocols: ALL_PROTOCOLS,
            mode: EndpointMode::Vibe,
            base_url_env: "",
            api_key_env: "",
            model_env: None,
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
            api_key: Some("sk-test-secret".into()),
            model: model.map(str::to_string),
            protocol: EndpointProtocol::Openai,
            provider_id: Some("prov-test".into()),
        }
    }

    fn target_with(base: &str, model: Option<&str>, protocol: EndpointProtocol) -> EndpointTarget {
        EndpointTarget {
            protocol,
            ..target(base, model)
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
            .contains(&("OPENAI_API_KEY".into(), "sk-test-secret".into())));
        assert!(plan
            .env
            .contains(&("OPENAI_MODEL".into(), "glm-4.6".into())));
        assert!(plan.args.is_empty());
    }

    #[test]
    fn injects_claude_gateway_and_blanks_api_key() {
        let binding = builtin_binding("claude-code").expect("liaison claude");
        let plan = binding.apply(
            &target_with(
                "https://gw.exemple.fr",
                Some("claude-sonnet-4"),
                EndpointProtocol::Anthropic,
            ),
            None,
        );
        assert!(plan
            .env
            .contains(&("CLAUDE_CONFIG_DIR".into(), FLEET_DIR_TOKEN.into())));
        assert!(plan
            .env
            .contains(&("ANTHROPIC_AUTH_TOKEN".into(), "sk-test-secret".into())));
        assert!(plan
            .env
            .contains(&("ANTHROPIC_API_KEY".into(), String::new())));
        let file = plan.files.first().expect("settings claude");
        assert_eq!(file.mode, CONFIG_FILE_MODE);
        assert!(!file.content.contains("sk-test-secret"));
        let settings: Value = serde_json::from_str(&file.content).expect("json");
        assert_eq!(
            settings["env"]["ANTHROPIC_BASE_URL"],
            "https://gw.exemple.fr"
        );
        assert_eq!(settings["env"]["ANTHROPIC_MODEL"], "claude-sonnet-4");
    }

    #[test]
    fn injects_gemini_skip_trust_and_model_flag() {
        let binding = builtin_binding("gemini").expect("liaison gemini");
        let plan = binding.apply(
            &target_with(
                "https://gemini.exemple.fr",
                Some("gemini-2.5-pro"),
                EndpointProtocol::Gemini,
            ),
            None,
        );
        assert!(plan.env.contains(&(
            "GOOGLE_GEMINI_BASE_URL".into(),
            "https://gemini.exemple.fr".into()
        )));
        assert!(plan
            .env
            .contains(&("GEMINI_API_KEY".into(), "sk-test-secret".into())));
        assert!(plan.env.contains(&("GOOGLE_API_KEY".into(), String::new())));
        assert_eq!(
            plan.args,
            vec!["-m".to_string(), "gemini-2.5-pro".to_string()]
        );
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
    fn opencode_v2_config_uses_env_ref_and_standalone() {
        let binding = builtin_binding("opencode").expect("liaison opencode");
        let existing = r#"{"mcp":{"servers":{"other":{"type":"local"}}}}"#;
        let plan = binding.apply(
            &target("https://api.exemple.fr/v1", Some("glm-4.6")),
            Some(existing),
        );
        assert_eq!(plan.pre_args, vec!["--standalone".to_string()]);
        let config = plan
            .env
            .iter()
            .find(|(key, _)| key == "OPENCODE_CONFIG_CONTENT")
            .map(|(_, value)| value)
            .expect("configuration opencode");
        assert!(!config.contains("sk-test-secret"), "clé en clair interdite");
        assert!(config.contains(&format!("{{env:{FLEET_API_KEY_ENV}}}")));
        let root: Value = serde_json::from_str(config).expect("json valide");
        let provider = &root["providers"]["glm-fleet"];
        assert_eq!(
            provider["package"],
            "@opencode/ai/providers/openai-compatible"
        );
        assert_eq!(provider["settings"]["baseURL"], "https://api.exemple.fr/v1");
        assert_eq!(
            provider["settings"]["apiKey"],
            format!("{{env:{FLEET_API_KEY_ENV}}}")
        );
        assert_eq!(provider["models"]["glm-4.6"]["name"], "glm-4.6");
        assert_eq!(root["model"], "glm-fleet/glm-4.6");
        assert!(root["mcp"]["servers"]["other"].is_object());
        assert!(plan
            .env
            .contains(&(FLEET_API_KEY_ENV.into(), "sk-test-secret".into())));
    }

    #[test]
    fn opencode_protocol_selects_package() {
        let binding = builtin_binding("opencode").expect("liaison opencode");
        let anthropic = binding.apply(
            &target_with(
                "https://anthropic.exemple.fr",
                Some("claude"),
                EndpointProtocol::Anthropic,
            ),
            None,
        );
        let config: Value = serde_json::from_str(
            &anthropic
                .env
                .iter()
                .find(|(key, _)| key == "OPENCODE_CONFIG_CONTENT")
                .expect("config")
                .1,
        )
        .expect("json");
        assert_eq!(
            config["providers"]["glm-fleet"]["package"],
            "@opencode/ai/providers/anthropic"
        );
        let gemini = binding.apply(
            &target_with(
                "https://gemini.exemple.fr",
                Some("gem"),
                EndpointProtocol::Gemini,
            ),
            None,
        );
        let config: Value = serde_json::from_str(
            &gemini
                .env
                .iter()
                .find(|(key, _)| key == "OPENCODE_CONFIG_CONTENT")
                .expect("config")
                .1,
        )
        .expect("json");
        assert_eq!(
            config["providers"]["glm-fleet"]["package"],
            "@opencode/ai/providers/google"
        );
    }

    #[test]
    fn codex_overrides_provider_without_secret_in_args() {
        let binding = builtin_binding("codex").expect("liaison codex");
        let plan = binding.apply(
            &target("http://127.0.0.1:8799/v1", Some("mock-model")),
            None,
        );
        assert!(plan
            .env
            .contains(&(FLEET_API_KEY_ENV.into(), "sk-test-secret".into())));
        assert!(plan.files.is_empty());
        assert!(plan
            .args
            .windows(2)
            .any(|pair| pair[0] == "-c" && pair[1] == "model_provider=\"glm-fleet\""));
        assert!(plan.args.windows(2).any(|pair| {
            pair[0] == "-c"
                && pair[1] == format!("model_providers.glm-fleet.env_key=\"{FLEET_API_KEY_ENV}\"")
        }));
        assert!(plan.args.windows(2).any(|pair| {
            pair[0] == "-c"
                && pair[1] == "model_providers.glm-fleet.base_url=\"http://127.0.0.1:8799/v1\""
        }));
        assert!(plan
            .args
            .iter()
            .any(|arg| arg == "model_providers.glm-fleet.wire_api=\"responses\""));
        assert!(plan
            .args
            .windows(2)
            .any(|pair| pair[0] == "-m" && pair[1] == "mock-model"));
        assert!(
            !plan.args.iter().any(|arg| arg.contains("sk-test-secret")),
            "la clé ne doit jamais figurer dans les arguments"
        );
    }

    #[test]
    fn hermes_generates_private_config_with_env_key() {
        let binding = builtin_binding("hermes").expect("liaison hermes");
        let plan = binding.apply(
            &target("http://127.0.0.1:8799/v1", Some("mock-model")),
            None,
        );
        assert!(plan
            .env
            .contains(&("HERMES_HOME".into(), FLEET_DIR_TOKEN.into())));
        assert!(plan
            .env
            .contains(&(FLEET_API_KEY_ENV.into(), "sk-test-secret".into())));
        assert_eq!(plan.args, vec!["-m".to_string(), "mock-model".to_string()]);
        assert!(plan.persistent);
        let file = plan.files.first().expect("config hermes");
        assert_eq!(file.name, "config.yaml");
        assert_eq!(file.mode, CONFIG_FILE_MODE);
        assert!(!file.content.contains("sk-test-secret"));
        assert!(file.content.contains("providers:"));
        assert!(file
            .content
            .contains("key_cmd: \"secret-tool lookup service glm-desktop account 'prov-test'\""));
        assert!(file.content.contains("provider: glm-fleet"));
        assert!(file.content.contains("default: \"mock-model\""));
        assert!(file.content.contains("unmanaged_idle_exit_seconds: 2"));
    }

    #[test]
    fn dsh_generates_private_patch_with_protocol_and_env_key() {
        let binding = builtin_binding("dsh").expect("liaison dsh");
        let plan = binding.apply(
            &target_with(
                "http://127.0.0.1:8799/v1",
                Some("mock-model"),
                EndpointProtocol::Anthropic,
            ),
            None,
        );
        assert!(plan
            .env
            .contains(&("DSH_HOME".into(), FLEET_DIR_TOKEN.into())));
        assert!(plan
            .env
            .contains(&(FLEET_API_KEY_ENV.into(), "sk-test-secret".into())));
        assert_eq!(
            plan.pre_args,
            vec![
                "--patch".to_string(),
                format!("{FLEET_DIR_TOKEN}/patch.yml")
            ]
        );
        let file = plan.files.first().expect("patch dsh");
        assert_eq!(file.name, "patch.yml");
        assert_eq!(file.mode, CONFIG_FILE_MODE);
        assert!(!file.content.contains("sk-test-secret"));
        assert!(file
            .content
            .contains(&format!("apiKeyEnv: {FLEET_API_KEY_ENV}")));
        assert!(file.content.contains("api: anthropic-messages"));
        assert!(file.content.contains("provider: glm-fleet"));
        assert!(file.content.contains("model: \"mock-model\""));
    }

    #[test]
    fn custom_agent_injects_standard_openai_and_anthropic_env() {
        let binding = EndpointBinding::custom();
        let openai = binding.apply(&target("https://api.exemple.fr/v1", Some("gpt-x")), None);
        assert!(openai
            .env
            .contains(&("OPENAI_BASE_URL".into(), "https://api.exemple.fr/v1".into())));
        assert!(openai
            .env
            .contains(&("OPENAI_API_KEY".into(), "sk-test-secret".into())));
        assert!(openai
            .env
            .contains(&("OPENAI_MODEL".into(), "gpt-x".into())));
        let anthropic = binding.apply(
            &target_with(
                "https://anthropic.exemple.fr",
                Some("claude-x"),
                EndpointProtocol::Anthropic,
            ),
            None,
        );
        assert!(anthropic.env.contains(&(
            "ANTHROPIC_BASE_URL".into(),
            "https://anthropic.exemple.fr".into()
        )));
        assert!(anthropic
            .env
            .contains(&("ANTHROPIC_API_KEY".into(), "sk-test-secret".into())));
        assert!(anthropic
            .env
            .contains(&("ANTHROPIC_MODEL".into(), "claude-x".into())));
    }

    #[test]
    fn documented_env_bindings_inject_official_variables() {
        let copilot = builtin_binding("copilot").expect("copilot");
        let plan = copilot.apply(&target("https://api.exemple.fr/v1", Some("gpt-x")), None);
        assert!(plan.env.contains(&(
            "COPILOT_PROVIDER_BASE_URL".into(),
            "https://api.exemple.fr/v1".into()
        )));
        assert!(plan
            .env
            .contains(&("COPILOT_PROVIDER_API_KEY".into(), "sk-test-secret".into())));
        assert!(plan
            .env
            .contains(&("COPILOT_PROVIDER_TYPE".into(), "openai".into())));
        assert!(plan.env.contains(&("COPILOT_MODEL".into(), "gpt-x".into())));
        let iflow = builtin_binding("iflow").expect("iflow");
        let plan = iflow.apply(&target("https://api.exemple.fr/v1", Some("m")), None);
        assert!(plan
            .env
            .iter()
            .any(|(k, v)| k == "HOME" && v == FLEET_DIR_TOKEN));
        assert!(plan
            .env
            .iter()
            .any(|(k, v)| k == FLEET_API_KEY_ENV && v == "sk-test-secret"));
        let settings = plan.files.first().expect("settings iflow");
        assert_eq!(settings.name, ".iflow/settings.json");
        assert_eq!(settings.mode, CONFIG_FILE_MODE);
        assert!(!settings.content.contains("sk-test-secret"));
        let parsed: Value = serde_json::from_str(&settings.content).expect("json");
        assert_eq!(parsed["selectedAuthType"], "openai-compatible");
        assert_eq!(parsed["baseUrl"], "https://api.exemple.fr/v1");
        assert_eq!(parsed["modelName"], "m");
        assert_eq!(parsed["apiKey"], format!("${{{FLEET_API_KEY_ENV}}}"));
        let kimi = builtin_binding("kimi").expect("kimi");
        let plan = kimi.apply(&target("https://api.exemple.fr/v1", Some("k2")), None);
        assert!(plan
            .env
            .iter()
            .any(|(k, v)| k == "KIMI_MODEL_BASE_URL" && v == "https://api.exemple.fr/v1"));
        assert!(plan
            .env
            .iter()
            .any(|(k, v)| k == "KIMI_MODEL_API_KEY" && v == "sk-test-secret"));
        assert!(plan
            .env
            .iter()
            .any(|(k, v)| k == "KIMI_MODEL_NAME" && v == "k2"));
    }

    #[test]
    fn ollama_base_url_gets_v1_suffix() {
        assert_eq!(
            normalize_provider_base("ollama", "http://127.0.0.1:11434/"),
            "http://127.0.0.1:11434/v1"
        );
        assert_eq!(
            normalize_provider_base("ollama", "http://127.0.0.1:11434/v1"),
            "http://127.0.0.1:11434/v1"
        );
        assert_eq!(
            normalize_provider_base("openai", "https://api.deepseek.com/v1/"),
            "https://api.deepseek.com/v1"
        );
        assert_eq!(
            EndpointProtocol::from_str("google"),
            Some(EndpointProtocol::Gemini)
        );
        assert_eq!(
            EndpointProtocol::from_str("ollama"),
            Some(EndpointProtocol::Openai)
        );
    }

    #[test]
    fn extended_adapters_are_routable_and_removed_amazon_q_is_absent() {
        for id in [
            "droid",
            "crush",
            "cline",
            "plandex",
            "pi",
            "openclaw",
            "antigravity",
            "vibe",
        ] {
            let binding = builtin_binding(id).unwrap_or_else(|| panic!("liaison {id}"));
            assert!(!binding.capability().protocols.is_empty());
        }
        assert!(builtin_binding("amazon-q").is_none());
        assert!(crate::adapter::builtins()
            .iter()
            .all(|spec| spec.id != "amazon-q"));
    }

    #[test]
    fn new_file_bindings_are_private_and_never_embed_the_secret() {
        let secret = "sk-test-secret";
        for id in [
            "droid", "crush", "plandex", "pi", "openclaw", "vibe", "iflow",
        ] {
            let binding = builtin_binding(id).unwrap_or_else(|| panic!("liaison {id}"));
            let plan = binding.apply(
                &target("http://127.0.0.1:8799/v1", Some("mock-model")),
                None,
            );
            assert!(
                plan.files.iter().all(|file| file.mode == CONFIG_FILE_MODE),
                "{id} : fichiers 0600 requis"
            );
            assert!(
                plan.files.iter().all(|file| !file.content.contains(secret)),
                "{id} : secret en clair dans le fichier"
            );
            assert!(
                plan.env
                    .iter()
                    .any(|(key, value)| key == FLEET_API_KEY_ENV && value == secret),
                "{id} : clé absente de l'environnement"
            );
        }
        for id in ["amp", "cursor", "kiro"] {
            assert!(
                builtin_binding(id).is_none(),
                "{id} doit rester lié au compte éditeur"
            );
        }
        let cline = builtin_binding("cline").expect("liaison cline");
        let plan = cline.apply(
            &target("http://127.0.0.1:8799/v1", Some("mock-model")),
            None,
        );
        assert!(plan
            .env
            .iter()
            .any(|(key, value)| key == "OPENAI_API_KEY" && value == secret));
        assert!(plan
            .env
            .iter()
            .any(|(key, value)| key == "OPENAI_BASE_URL" && value == "http://127.0.0.1:8799/v1"));
        assert!(plan
            .env
            .iter()
            .any(|(key, value)| key == "CLINE_TRUST_WORKSPACE" && value == "1"));
        assert_eq!(
            plan.pre_args,
            vec!["--data-dir", &format!("{FLEET_DIR_TOKEN}/data")]
        );
        let file = plan.files.first().expect("providers.json");
        assert_eq!(file.name, "data/settings/providers.json");
        assert_eq!(file.mode, CONFIG_FILE_MODE);
        assert!(!file.content.contains(secret));
    }

    #[test]
    fn antigravity_uses_official_gemini_env_and_ephemeral_settings() {
        let binding = builtin_binding("antigravity").expect("liaison antigravity");
        let plan = binding.apply(
            &target(
                "https://openrouter.ai/api/v1",
                Some("google/gemini-3.5-flash"),
            ),
            None,
        );
        assert!(plan.files.is_empty());
        assert!(plan
            .env
            .contains(&("GEMINI_API_KEY".into(), "sk-test-secret".into())));
        assert!(plan.env.contains(&(
            "GOOGLE_GEMINI_BASE_URL".into(),
            "https://openrouter.ai/api".into()
        )));
        assert_eq!(
            plan.pre_args.first().map(String::as_str),
            Some("--settings")
        );
        let settings: Value = serde_json::from_str(&plan.pre_args[1]).expect("settings JSON");
        assert_eq!(settings["modelProvider"], "gemini");
        assert_eq!(settings["model"], "google/gemini-3.5-flash");
        assert!(!plan
            .pre_args
            .iter()
            .any(|arg| arg.contains("sk-test-secret")));
        assert!(!plan
            .env
            .iter()
            .any(|(key, _)| key == "ANTIGRAVITY_CONFIG_DIR" || key == FLEET_API_KEY_ENV));
    }

    #[test]
    fn all_builtin_routable_ids_have_capability_protocols() {
        for spec in crate::adapter::builtins() {
            if let Some(binding) = builtin_binding(&spec.id) {
                assert!(!binding.capability().protocols.is_empty());
                assert!(!binding.injection_summary().is_empty());
            } else {
                assert!(
                    matches!(spec.id.as_str(), "amp" | "cursor" | "kiro"),
                    "{} devrait être routable",
                    spec.id
                );
            }
        }
    }
}
