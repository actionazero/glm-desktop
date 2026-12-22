//! Registre d'agents de code : détection, templates headless et parsing.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

use crate::endpoint::{builtin_binding, EndpointBinding, EndpointCapability};
use crate::probe::AgentProbeStatus;
use crate::AgentError;

pub const DEFAULT_TIMEOUT_SECS: u64 = 1800;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum AgentKind {
    Builtin,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Plain,
    Ndjson,
    Json,
}

impl OutputFormat {
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Self {
        match value {
            "ndjson" => Self::Ndjson,
            "json" => Self::Json,
            _ => Self::Plain,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Plain => "plain",
            Self::Ndjson => "ndjson",
            Self::Json => "json",
        }
    }
}

/// Description d'un agent, intégré ou personnalisé.
#[derive(Debug, Clone)]
pub struct AgentSpec {
    pub id: String,
    pub name: String,
    pub binary: String,
    pub kind: AgentKind,
    pub detection: String,
    pub template: String,
    pub output_format: OutputFormat,
    pub install_hint: String,
    pub doc_url: String,
    pub avatar: String,
    pub env: Vec<(String, String)>,
    /// Liaison d'endpoint : `None` si l'agent n'accepte que son propre compte.
    pub endpoint: Option<EndpointBinding>,
    /// Vrai si une mission réelle a été exécutée avec cet adaptateur.
    pub validated: bool,
}

impl AgentSpec {
    #[allow(clippy::too_many_arguments)]
    pub fn custom(
        id: String,
        name: String,
        detection: String,
        template: String,
        output_format: OutputFormat,
        env: Vec<(String, String)>,
        avatar: String,
        doc_url: String,
    ) -> Self {
        Self {
            id,
            name,
            binary: String::new(),
            kind: AgentKind::Custom,
            detection,
            template,
            output_format,
            install_hint: String::new(),
            doc_url,
            avatar,
            env,
            endpoint: Some(EndpointBinding::custom()),
            validated: false,
        }
    }

    /// Construit la commande headless à partir du template.
    pub fn build_command(
        &self,
        mission: &str,
        cwd: &str,
        timeout_secs: u64,
    ) -> Result<(String, Vec<String>), AgentError> {
        let mut tokens = render_template(&self.template, mission, cwd, timeout_secs)?;
        if tokens.is_empty() {
            return Err(AgentError::Unavailable(format!(
                "template vide pour {}",
                self.name
            )));
        }
        let binary = tokens.remove(0);
        Ok((binary, tokens))
    }

    /// Détecte le binaire et sa version.
    pub fn detect(&self) -> AgentInfo {
        let detection = if self.detection.trim().is_empty() {
            vec![self.binary.clone()]
        } else {
            match tokenize(&self.detection) {
                Ok(tokens) if !tokens.is_empty() => tokens,
                _ => vec![self.binary.clone()],
            }
        };
        let binary = detection.first().cloned().unwrap_or_default();
        let path = find_binary(&binary);
        let installed = path.is_some();
        let version = path
            .as_ref()
            .and_then(|path| read_version(path, &detection[1..], &self.env));
        let error = if installed {
            None
        } else {
            Some(format!("Commande introuvable : {binary}"))
        };
        AgentInfo {
            id: self.id.clone(),
            name: self.name.clone(),
            binary: path
                .map(|path| path.to_string_lossy().into_owned())
                .unwrap_or_else(|| binary.clone()),
            installed,
            version,
            kind: self.kind,
            output_format: self.output_format,
            install_hint: self.install_hint.clone(),
            doc_url: self.doc_url.clone(),
            avatar: self.avatar.clone(),
            error,
            validated: self.validated,
            enabled: true,
            endpoint: self.endpoint.as_ref().map(EndpointBinding::capability),
            endpoint_provider: None,
            endpoint_model: None,
            probe: None,
        }
    }
}

/// État d'un adaptateur sur la machine.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentInfo {
    pub id: String,
    pub name: String,
    pub binary: String,
    pub installed: bool,
    pub version: Option<String>,
    pub kind: AgentKind,
    pub output_format: OutputFormat,
    pub install_hint: String,
    pub doc_url: String,
    pub avatar: String,
    pub error: Option<String>,
    pub validated: bool,
    /// L'agent participe-t-il à la flotte ?
    pub enabled: bool,
    /// Capacité d'endpoint (`None` = compte ou configuration locale uniquement).
    pub endpoint: Option<EndpointCapability>,
    /// Fournisseur configuré pour cet agent, s'il y en a un.
    pub endpoint_provider: Option<String>,
    /// Modèle imposé à l'agent, s'il y en a un.
    pub endpoint_model: Option<String>,
    /// Dernier statut persistant de la sonde réelle (`glm doctor agents --deep`).
    pub probe: Option<AgentProbeStatus>,
}

#[allow(clippy::too_many_arguments)]
fn builtin_with_avatar(
    id: &str,
    name: &str,
    binary: &str,
    template: &str,
    output_format: OutputFormat,
    install_hint: &str,
    doc_url: &str,
    avatar: &str,
    validated: bool,
) -> AgentSpec {
    AgentSpec {
        id: id.into(),
        name: name.into(),
        binary: binary.into(),
        kind: AgentKind::Builtin,
        detection: format!("{binary} --version"),
        template: template.into(),
        output_format,
        install_hint: install_hint.into(),
        doc_url: doc_url.into(),
        avatar: avatar.into(),
        env: Vec::new(),
        endpoint: builtin_binding(id),
        validated,
    }
}

#[allow(clippy::too_many_arguments)]
fn builtin(
    id: &str,
    name: &str,
    binary: &str,
    template: &str,
    output_format: OutputFormat,
    install_hint: &str,
    doc_url: &str,
    validated: bool,
) -> AgentSpec {
    builtin_with_avatar(
        id,
        name,
        binary,
        template,
        output_format,
        install_hint,
        doc_url,
        id,
        validated,
    )
}

/// Les 23 adaptateurs intégrés (Amazon Q a migré vers Kiro CLI et n'est plus
/// déclaré séparément).
pub fn builtins() -> Vec<AgentSpec> {
    vec![
        builtin(
            "claude-code",
            "Claude Code",
            "claude",
            r#"claude -p "{{mission}}" --output-format stream-json --verbose --permission-mode acceptEdits"#,
            OutputFormat::Ndjson,
            "npm install -g @anthropic-ai/claude-code",
            "https://docs.anthropic.com/en/docs/claude-code",
            true,
        ),
        builtin(
            "opencode",
            "OpenCode",
            "opencode",
            r#"opencode run --format json --auto --archived "{{mission}}""#,
            OutputFormat::Ndjson,
            "curl -fsSL https://opencode.ai/install | bash",
            "https://opencode.ai/docs/",
            true,
        ),
        builtin(
            "codex",
            "Codex CLI",
            "codex",
            r#"codex exec --json --ignore-user-config --skip-git-repo-check --sandbox workspace-write "{{mission}}""#,
            OutputFormat::Ndjson,
            "npm install -g @openai/codex",
            "https://developers.openai.com/codex/cli/",
            true,
        ),
        builtin(
            "gemini",
            "Gemini CLI",
            "gemini",
            r#"gemini --skip-trust -p "{{mission}}" --output-format json --yolo"#,
            OutputFormat::Json,
            "npm install -g @google/gemini-cli",
            "https://github.com/google-gemini/gemini-cli",
            true,
        ),
        builtin(
            "aider",
            "Aider",
            "aider",
            r#"aider --message "{{mission}}" --yes --no-auto-commits"#,
            OutputFormat::Plain,
            "python -m pip install aider-chat",
            "https://aider.chat/docs/scripting.html",
            true,
        ),
        builtin(
            "goose",
            "Goose",
            "goose",
            r#"goose run -t "{{mission}}" --no-session --output-format json"#,
            OutputFormat::Json,
            "curl -fsSL https://github.com/block/goose/releases/download/stable/download_cli.sh | bash",
            "https://block.github.io/goose/docs/guides/goose-cli-commands/",
            false,
        ),
        builtin(
            "crush",
            "Crush",
            "crush",
            r#"crush -y run "{{mission}}""#,
            OutputFormat::Plain,
            "npm install -g @charmland/crush",
            "https://crush.charm.land/reference/cli",
            false,
        ),
        builtin(
            "amp",
            "Amp",
            "amp",
            r#"amp -x "{{mission}}""#,
            OutputFormat::Plain,
            "npm install -g @sourcegraph/amp",
            "https://ampcode.com/docs/cli/execute-mode",
            false,
        ),
        builtin(
            "qwen",
            "Qwen Code",
            "qwen",
            r#"qwen -p "{{mission}}" --output-format json --yolo"#,
            OutputFormat::Json,
            "npm install -g @qwen-code/qwen-code",
            "https://qwenlm.github.io/qwen-code-docs/en/users/overview/",
            false,
        ),
        builtin(
            "copilot",
            "GitHub Copilot CLI",
            "copilot",
            r#"copilot -p "{{mission}}" --allow-all-tools"#,
            OutputFormat::Plain,
            "npm install -g @github/copilot",
            "https://docs.github.com/copilot/concepts/agents/about-copilot-cli",
            false,
        ),
        builtin(
            "droid",
            "Droid",
            "droid",
            r#"droid exec --auto medium -o stream-json "{{mission}}""#,
            OutputFormat::Ndjson,
            "curl -fsSL https://app.factory.ai/cli | sh",
            "https://docs.factory.ai/docs/droid-exec/overview",
            false,
        ),
        builtin(
            "iflow",
            "iFlow CLI",
            "iflow",
            r#"iflow -p "{{mission}}" --yolo"#,
            OutputFormat::Plain,
            "npm i -g @iflow-ai/iflow-cli",
            "https://github.com/iflow-ai/iflow-cli",
            false,
        ),
        builtin(
            "plandex",
            "Plandex",
            "plandex",
            r#"plandex tell "{{mission}}" --apply --auto-exec --auto-load-context --auto-update-context --skip-menu"#,
            OutputFormat::Plain,
            "curl -sL https://plandex.ai/install.sh | bash",
            "https://docs.plandex.ai/",
            false,
        ),
        builtin(
            "hermes",
            "Hermes Agent",
            "hermes",
            r#"hermes chat --yolo -q "{{mission}}""#,
            OutputFormat::Plain,
            "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash",
            "https://hermes-agent.nousresearch.com/docs/reference/cli-commands",
            true,
        ),
        builtin(
            "pi",
            "Pi Coding Agent",
            "pi",
            r#"pi -p "{{mission}}""#,
            OutputFormat::Plain,
            "npm install -g @earendil-works/pi-coding-agent",
            "https://pi.dev/docs",
            false,
        ),
        builtin(
            "openclaw",
            "OpenClaw",
            "openclaw",
            r#"openclaw agent --local --agent main --message "{{mission}}""#,
            OutputFormat::Plain,
            "curl -fsSL https://openclaw.ai/install.sh | bash",
            "https://clawdocs.org/reference/cli",
            false,
        ),
        builtin(
            "antigravity",
            "Antigravity CLI",
            "agy",
            r#"agy -p "{{mission}}""#,
            OutputFormat::Plain,
            "curl -fsSL https://antigravity.google/cli/install.sh | bash",
            "https://antigravity.google/docs/cli/",
            false,
        ),
        builtin(
            "kimi",
            "Kimi Code",
            "kimi",
            r#"kimi -p "{{mission}}""#,
            OutputFormat::Plain,
            "curl -fsSL https://code.kimi.com/kimi-code/install.sh | bash",
            "https://www.kimi.ai/academy/kimi-code-cheat-sheet",
            false,
        ),
        builtin(
            "cursor",
            "Cursor CLI",
            "cursor-agent",
            r#"cursor-agent -p "{{mission}}" --force"#,
            OutputFormat::Plain,
            "curl https://cursor.com/install -fsS | bash",
            "https://cursor.com/docs/cli/headless",
            false,
        ),
        builtin(
            "kiro",
            "Kiro CLI",
            "kiro-cli",
            r#"kiro-cli chat --no-interactive "{{mission}}""#,
            OutputFormat::Plain,
            "curl -fsSL https://cli.kiro.dev/install | bash",
            "https://kiro.dev/docs/cli/",
            false,
        ),
        builtin(
            "vibe",
            "Mistral Vibe",
            "vibe",
            r#"vibe -p "{{mission}}""#,
            OutputFormat::Plain,
            "curl -LsSf https://mistral.ai/vibe/install.sh | bash",
            "https://github.com/mistralai/mistral-vibe",
            false,
        ),
        builtin(
            "cline",
            "Cline CLI",
            "cline",
            r#"cline "{{mission}}""#,
            OutputFormat::Plain,
            "npm install -g cline",
            "https://docs.cline.bot/usage/cli-overview",
            false,
        ),
        builtin_with_avatar(
            "dsh",
            "DSH (DeepSeek Harness)",
            "dsh",
            r#"dsh --profile headless --json "{{mission}}""#,
            OutputFormat::Ndjson,
            "npm install -g @deepseek-ai/dsh",
            "https://github.com/deepseek-ai/deepseek-harness",
            "deepseek-harness",
            true,
        ),
    ]
}

pub fn detect_all() -> Vec<AgentInfo> {
    builtins().iter().map(AgentSpec::detect).collect()
}

/// Découpe un template en arguments, en respectant les quotes.
pub fn tokenize(input: &str) -> Result<Vec<String>, AgentError> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut has_token = false;
    let mut chars = input.chars().peekable();
    #[derive(PartialEq)]
    enum Quote {
        None,
        Single,
        Double,
    }
    let mut quote = Quote::None;

    while let Some(character) = chars.next() {
        match quote {
            Quote::Single => {
                if character == '\'' {
                    quote = Quote::None;
                } else {
                    current.push(character);
                }
            }
            Quote::Double => match character {
                '"' => quote = Quote::None,
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                    }
                }
                _ => current.push(character),
            },
            Quote::None => match character {
                '\'' => {
                    quote = Quote::Single;
                    has_token = true;
                }
                '"' => {
                    quote = Quote::Double;
                    has_token = true;
                }
                '\\' => {
                    if let Some(next) = chars.next() {
                        current.push(next);
                        has_token = true;
                    }
                }
                value if value.is_whitespace() => {
                    if has_token {
                        tokens.push(std::mem::take(&mut current));
                        has_token = false;
                    }
                }
                _ => {
                    current.push(character);
                    has_token = true;
                }
            },
        }
    }
    if quote != Quote::None {
        return Err(AgentError::Unavailable(
            "guillemet non fermé dans le template".into(),
        ));
    }
    if has_token {
        tokens.push(current);
    }
    Ok(tokens)
}

/// Rend un template en arguments, sans passer par un shell.
pub fn render_template(
    template: &str,
    mission: &str,
    cwd: &str,
    timeout_secs: u64,
) -> Result<Vec<String>, AgentError> {
    let timeout = timeout_secs.to_string();
    Ok(tokenize(template)?
        .into_iter()
        .map(|token| {
            token
                .replace("{{mission}}", mission)
                .replace("{{cwd}}", cwd)
                .replace("{{timeout}}", &timeout)
        })
        .collect())
}

/// Extrait un texte lisible d'une ligne de sortie selon le format.
pub fn display_line(raw: &str, format: OutputFormat) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if format == OutputFormat::Plain {
        return Some(trimmed.to_string());
    }
    if let Ok(value) = serde_json::from_str::<serde_json::Value>(trimmed) {
        let kind = value.get("type").and_then(serde_json::Value::as_str);
        if kind == Some("step_start") {
            return None;
        }
        // Événements NDJSON réels de `dsh --profile headless --json`
        // (vérifiés en réel sur @deepseek-ai/dsh 0.3.0-rc.2).
        match kind {
            Some("session") if value.get("sessionId").is_some() && value.get("cwd").is_some() => {
                return None;
            }
            Some("status") if value.get("phase").is_some() => {
                if value.get("phase").and_then(serde_json::Value::as_str) == Some("step_end") {
                    if let Some(usage) = value.get("usage") {
                        let input = usage
                            .get("inputTokens")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0);
                        let output = usage
                            .get("outputTokens")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0);
                        if input > 0 || output > 0 {
                            return Some(format!("[tokens {input} entrée / {output} sortie]"));
                        }
                    }
                }
                return None;
            }
            Some("thinking") if value.get("text").is_some() && value.get("part").is_none() => {
                return None;
            }
            Some("tool_result") if value.get("callId").is_some() => return None,
            Some("final") if value.get("sessionId").is_some() => return None,
            _ => {}
        }
        if let Some(text) = extract_json_text(&value) {
            return if text.trim().is_empty() {
                None
            } else {
                Some(text)
            };
        }
    }
    Some(trimmed.to_string())
}

fn extract_json_text(value: &serde_json::Value) -> Option<String> {
    let kind = value.get("type").and_then(serde_json::Value::as_str);
    match kind {
        Some("text") => value
            .pointer("/part/text")
            .or_else(|| value.get("text"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        Some("tool_use") | Some("tool_call") => {
            let tool = value
                .pointer("/part/tool")
                .or_else(|| value.get("toolName"))
                .or_else(|| value.get("name"))
                .or_else(|| value.get("tool"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("outil");
            Some(format!("[outil] {tool}"))
        }
        Some("step_finish") => {
            let tokens = value
                .pointer("/part/tokens")
                .cloned()
                .unwrap_or(serde_json::Value::Null);
            let cost = value
                .pointer("/part/cost")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let input = tokens
                .get("input")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            let output = tokens
                .get("output")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            if input == 0 && output == 0 && cost == 0.0 {
                return None;
            }
            Some(format!(
                "[tokens {input} entrée / {output} sortie · {cost:.4} $]"
            ))
        }
        Some("error") => {
            let message = value
                .pointer("/error/message")
                .or_else(|| value.get("message"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("erreur");
            Some(format!("[erreur] {message}"))
        }
        Some("step_start") => None,
        Some("assistant") => {
            let content = value.pointer("/message/content")?;
            let parts: Vec<String> = content
                .as_array()?
                .iter()
                .filter_map(|part| {
                    if part.get("type").and_then(serde_json::Value::as_str) == Some("text") {
                        part.get("text")
                            .and_then(serde_json::Value::as_str)
                            .map(str::to_string)
                    } else {
                        None
                    }
                })
                .collect();
            if parts.is_empty() {
                None
            } else {
                Some(parts.join("\n"))
            }
        }
        Some("result") => value
            .get("result")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        Some("message") => value
            .get("content")
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
        _ => value
            .get("text")
            .or_else(|| value.get("result"))
            .or_else(|| value.get("message"))
            .and_then(serde_json::Value::as_str)
            .map(str::to_string),
    }
}

fn find_binary(binary: &str) -> Option<PathBuf> {
    let candidate = Path::new(binary);
    if candidate.is_absolute() || binary.contains('/') {
        return is_executable(candidate).then(|| candidate.to_path_buf());
    }
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|directory| directory.join(binary))
        .find(|candidate| is_executable(candidate))
}

fn is_executable(path: &Path) -> bool {
    std::fs::metadata(path)
        .map(|metadata| metadata.is_file())
        .unwrap_or(false)
}

fn read_version(binary: &Path, args: &[String], env: &[(String, String)]) -> Option<String> {
    let mut command = Command::new(binary);
    command.args(args);
    for (key, value) in env {
        command.env(key, value);
    }
    let output = match command.output() {
        Ok(output) => output,
        Err(_) => {
            // Sous forte charge parallèle, un exécutable temporaire peut
            // renvoyer brièvement ETXTBSY/EAGAIN : une seconde tentative suffit.
            std::thread::sleep(std::time::Duration::from_millis(20));
            command.output().ok()?
        }
    };
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    let line = stdout.lines().next().or_else(|| stderr.lines().next())?;
    let trimmed = line.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.chars().take(120).collect())
    }
}

/// Vérifie que le chemin est un dépôt git et renvoie sa racine canonique.
pub fn repository_root(path: &Path) -> Result<PathBuf, AgentError> {
    let output = Command::new("git")
        .arg("-C")
        .arg(path)
        .args(["rev-parse", "--show-toplevel"])
        .output()?;
    if !output.status.success() {
        return Err(AgentError::NotARepository(
            path.to_string_lossy().into_owned(),
        ));
    }
    let root = String::from_utf8_lossy(&output.stdout).trim().to_string();
    Ok(PathBuf::from(root))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_has_twenty_three_unique_builtins() {
        let agents = builtins();
        assert_eq!(agents.len(), 23);
        let mut ids: Vec<&str> = agents.iter().map(|agent| agent.id.as_str()).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), 23);
        assert!(agents.iter().all(|agent| agent.id != "amazon-q"));
        assert!(agents.iter().all(|agent| !agent.doc_url.is_empty()));
        assert!(agents
            .iter()
            .filter(|agent| agent.kind == AgentKind::Builtin)
            .all(|agent| !agent.install_hint.is_empty()));
    }

    #[test]
    fn registry_counters_match_expected_routable_and_validated() {
        let agents = builtins();
        let routable = agents
            .iter()
            .filter(|agent| agent.endpoint.is_some())
            .count();
        let validated = agents.iter().filter(|agent| agent.validated).count();
        assert_eq!(routable, agents.len() - 3);
        assert_eq!(validated, 7);
        for id in ["amp", "cursor", "kiro"] {
            let spec = agents
                .iter()
                .find(|agent| agent.id == id)
                .unwrap_or_else(|| panic!("agent {id}"));
            assert!(spec.endpoint.is_none(), "{id} n'est pas routable");
        }
    }

    fn dsh_spec() -> AgentSpec {
        builtins()
            .into_iter()
            .find(|agent| agent.id == "dsh")
            .expect("dsh")
    }

    #[test]
    fn dsh_builtin_matches_verified_profile_facts() {
        let spec = dsh_spec();
        assert_eq!(spec.name, "DSH (DeepSeek Harness)");
        assert_eq!(spec.binary, "dsh");
        assert_eq!(spec.detection, "dsh --version");
        assert_eq!(
            spec.template,
            r#"dsh --profile headless --json "{{mission}}""#
        );
        assert_eq!(spec.output_format, OutputFormat::Ndjson);
        assert_eq!(spec.install_hint, "npm install -g @deepseek-ai/dsh");
        assert_eq!(
            spec.doc_url,
            "https://github.com/deepseek-ai/deepseek-harness"
        );
        assert_eq!(spec.avatar, "deepseek-harness");
        assert!(spec.validated);
        assert!(spec.endpoint.is_some(), "dsh expose un endpoint routable");
    }

    #[test]
    fn dsh_template_keeps_mission_as_single_argument() {
        let spec = dsh_spec();
        let mission = "crée \"test.txt\" et $HOME; echo danger";
        let (binary, args) = spec
            .build_command(mission, "/tmp/worktree", DEFAULT_TIMEOUT_SECS)
            .expect("commande dsh");
        assert_eq!(binary, "dsh");
        assert_eq!(
            args,
            vec![
                "--profile".to_string(),
                "headless".to_string(),
                "--json".to_string(),
                mission.to_string(),
            ]
        );
    }

    #[test]
    fn dsh_detection_handles_present_and_missing_binary() {
        // Binaire absent : état Disponible avec message explicite.
        let absent = AgentSpec {
            binary: "dsh-binaire-absent-test".into(),
            detection: "dsh-binaire-absent-test --version".into(),
            ..dsh_spec()
        };
        let info = absent.detect();
        assert!(!info.installed);
        assert!(info.version.is_none());
        assert!(info
            .error
            .as_deref()
            .is_some_and(|message| message.contains("Commande introuvable")));

        // Binaire présent : état Installé et version lue via `--version`.
        let directory = tempfile::tempdir().expect("répertoire temporaire");
        let script = directory.path().join("dsh");
        std::fs::write(&script, "#!/bin/sh\necho 0.3.0-rc.2\n").expect("script");
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
            .expect("permissions");
        let present = AgentSpec {
            binary: script.to_string_lossy().into_owned(),
            detection: format!("{} --version", script.display()),
            ..dsh_spec()
        };
        let info = present.detect();
        assert!(info.installed);
        assert_eq!(info.version.as_deref(), Some("0.3.0-rc.2"));
        assert!(info.error.is_none());
    }

    #[test]
    fn parses_real_dsh_ndjson_fixture_lines() {
        // Lignes réelles capturées avec `dsh --profile headless --json`
        // (@deepseek-ai/dsh 0.3.0-rc.2).
        let lines = [
            r#"{"type":"session","sessionId":"session-8d89d981-155b-4e68-8fa6-ddeb92a0dd00","cwd":"/tmp/dsh"}"#,
            r#"{"type":"status","phase":"turn_start","turn":1}"#,
            r#"{"type":"status","phase":"step_start","turn":1,"step":1}"#,
            r#"{"type":"thinking","text":"Simple task: create test.txt."}"#,
            r#"{"type":"tool_call","callId":"call_1","tool":"write","input":{"file_path":"test.txt","content":"ok\n"}}"#,
            r#"{"type":"tool_result","callId":"call_1","status":"completed","result":"Created file"}"#,
            r#"{"type":"status","phase":"step_end","turn":1,"step":1,"usage":{"inputTokens":1594,"outputTokens":77,"cacheReadTokens":6272,"cacheWriteTokens":0,"totalTokens":7943}}"#,
            r#"{"type":"text","text":"OK"}"#,
            r#"{"type":"status","phase":"turn_end","turn":1,"reason":{"kind":"completed"}}"#,
            r#"{"type":"final","sessionId":"session-8d89d981-155b-4e68-8fa6-ddeb92a0dd00","reason":{"kind":"completed"},"text":"OK"}"#,
        ];
        let rendered: Vec<String> = lines
            .iter()
            .filter_map(|line| display_line(line, OutputFormat::Ndjson))
            .collect();
        assert_eq!(
            rendered,
            vec![
                "[outil] write".to_string(),
                "[tokens 1594 entrée / 77 sortie]".to_string(),
                "OK".to_string(),
            ]
        );

        // Erreur réelle d'auth sans clé : la sortie stderr de dsh est affichée
        // telle quelle avec sa guidance, sans crash ni parsing JSON.
        let auth_error = r#"dsh: MISSING_CREDENTIAL: llm-deepseek: no API key for provider route "deepseek-official"; store DEEPSEEK_API_KEY through the credentials service (the web Models page writes it), or export DEEPSEEK_API_KEY in the launching environment"#;
        assert_eq!(
            display_line(auth_error, OutputFormat::Ndjson).as_deref(),
            Some(auth_error)
        );
    }

    #[test]
    fn builds_headless_commands_from_templates() {
        let opencode = builtins()
            .into_iter()
            .find(|agent| agent.id == "opencode")
            .expect("opencode");
        let (binary, args) = opencode
            .build_command("fais X", "/tmp", DEFAULT_TIMEOUT_SECS)
            .expect("commande");
        assert_eq!(binary, "opencode");
        assert!(args.contains(&"run".to_string()));
        assert_eq!(args.last().map(String::as_str), Some("fais X"));

        let codex = builtins()
            .into_iter()
            .find(|agent| agent.id == "codex")
            .expect("codex");
        let (binary, args) = codex
            .build_command("fais Y", "/tmp", DEFAULT_TIMEOUT_SECS)
            .expect("commande");
        assert_eq!(binary, "codex");
        assert_eq!(args.first().map(String::as_str), Some("exec"));
    }

    #[test]
    fn template_keeps_quotes_and_dollars_in_one_argument() {
        let spec = AgentSpec::custom(
            "custom-1".into(),
            "Test".into(),
            "echo ok".into(),
            r#"agent --prompt "{{mission}}" --cwd "{{cwd}}" --timeout "{{timeout}}""#.into(),
            OutputFormat::Plain,
            Vec::new(),
            "custom-1".into(),
            String::new(),
        );
        let mission = "corrige \"ceci\" et $HOME; echo danger";
        let (binary, args) = spec
            .build_command(mission, "/tmp/a b", 42)
            .expect("commande");
        assert_eq!(binary, "agent");
        assert_eq!(
            args,
            vec!["--prompt", mission, "--cwd", "/tmp/a b", "--timeout", "42"]
        );
        assert!(args.contains(&mission.to_string()));
    }

    #[test]
    fn rejects_unclosed_quotes() {
        assert!(tokenize(r#"agent --prompt "oops"#).is_err());
    }

    #[test]
    fn parses_plain_ndjson_and_common_events() {
        assert_eq!(
            display_line("hello", OutputFormat::Plain),
            Some("hello".into())
        );
        assert_eq!(
            display_line("hello", OutputFormat::Ndjson),
            Some("hello".into())
        );
        assert_eq!(
            display_line(
                r#"{"type":"text","part":{"text":"Bonjour"}}"#,
                OutputFormat::Ndjson
            ),
            Some("Bonjour".into())
        );
        assert_eq!(
            display_line(
                r#"{"type":"assistant","message":{"content":[{"type":"text","text":"Salut"}]}}"#,
                OutputFormat::Ndjson
            ),
            Some("Salut".into())
        );
        assert_eq!(
            display_line(r#"{"type":"result","result":"fini"}"#, OutputFormat::Json),
            Some("fini".into())
        );
        assert_eq!(
            display_line(
                r#"{"type":"step_finish","part":{"cost":0.0042,"tokens":{"input":120,"output":40}}}"#,
                OutputFormat::Ndjson
            )
            .unwrap(),
            "[tokens 120 entrée / 40 sortie · 0.0042 $]"
        );
    }

    #[test]
    fn detection_returns_twenty_three_entries() {
        let agents = detect_all();
        assert_eq!(agents.len(), 23);
        assert!(agents.iter().all(|agent| !agent.id.is_empty()));
        assert!(agents.iter().all(|agent| agent.kind == AgentKind::Builtin));
        assert!(agents.iter().all(|agent| agent.probe.is_none()));
    }
}
