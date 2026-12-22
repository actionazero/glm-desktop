//! Sonde réelle minimale d'un agent (`glm doctor agents --deep`).
//!
//! Chaque binaire détecté est lancé dans un dossier temporaire avec une
//! mission triviale (créer `.glm-probe` contenant `OK` puis afficher `OK`).
//! Seule la forme de sortie et des messages d'erreur assainis sont conservés :
//! aucune sortie brute, aucun secret, n'est journalisé.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::adapter::AgentSpec;
use crate::endpoint::{EndpointPlan, FLEET_DIR_TOKEN};

pub const PROBE_MISSION: &str =
    "Crée le fichier .glm-probe contenant exactement OK, puis affiche OK.";
pub const PROBE_TIMEOUT_SECS: u64 = 60;
pub const PROBE_FILE: &str = ".glm-probe";
pub const AGENT_PROBE_KEY_PREFIX: &str = "fleet.agentProbe.";

/// Statut persistant (SQLite, clé `fleet.agentProbe.<id>`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AgentProbeStatus {
    pub agent_id: String,
    /// `validated` ou `failed`.
    pub status: String,
    pub validated: bool,
    /// Forme observée de la sortie (ex. `ndjson · 2 ligne(s)`).
    pub output_shape: String,
    pub checked_at: i64,
    pub duration_ms: u64,
    pub error: Option<String>,
}

impl AgentProbeStatus {
    pub fn key(&self) -> String {
        format!("{AGENT_PROBE_KEY_PREFIX}{}", self.agent_id)
    }
}

/// Résultat détaillé d'une sonde (utilisé par les tests et le CLI).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentProbeResult {
    pub success: bool,
    pub output_format: String,
    pub line_count: usize,
    pub file_ok: bool,
    pub output_contains_ok: bool,
    pub output_excerpt: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub duration_ms: u64,
    pub error: Option<String>,
}

impl AgentProbeResult {
    pub fn status(&self, agent_id: &str, checked_at: i64) -> AgentProbeStatus {
        AgentProbeStatus {
            agent_id: agent_id.to_string(),
            status: if self.success {
                "validated".to_string()
            } else {
                "failed".to_string()
            },
            validated: self.success,
            output_shape: format!("{} · {} ligne(s)", self.output_format, self.line_count),
            checked_at,
            duration_ms: self.duration_ms,
            error: self.error.as_deref().map(sanitize_probe_output),
        }
    }
}

/// Masque les valeurs qui ressemblent à des secrets et tronque la sortie.
/// Utilisée uniquement pour les messages d'erreur/extraits de diagnostic.
pub fn sanitize_probe_output(input: &str) -> String {
    let mut output: Vec<String> = Vec::new();
    for word in input.split_whitespace() {
        let lower = word.to_ascii_lowercase();
        let looks_secret = lower.starts_with("sk-")
            || lower.contains("api_key")
            || lower.contains("apikey")
            || lower.contains("token")
            || lower.contains("secret")
            || lower.contains("password")
            || lower.contains("bearer")
            || (word.len() > 16
                && word.chars().any(|value| value.is_ascii_digit())
                && word.chars().any(|value| value.is_ascii_alphabetic()));
        if looks_secret {
            output.push("[masqué]".to_string());
        } else {
            output.push(word.to_string());
        }
    }
    let collapsed = output.join(" ");
    if collapsed.chars().count() <= 200 {
        collapsed
    } else {
        let mut truncated: String = collapsed.chars().take(197).collect();
        truncated.push('…');
        truncated
    }
}

/// Détecte le mot `OK` même s'il est entouré de ponctuation, de backticks ou
/// collé à des échappements JSON (`\n\nOK"`) dans une sortie joliment indentée.
fn contains_ok_word(text: &str) -> bool {
    text.match_indices("OK").any(|(index, _)| {
        let prefix = &text[..index];
        let before_ok = match prefix.chars().next_back() {
            None => true,
            Some(character) if !character.is_alphanumeric() => true,
            Some(_) => {
                prefix.ends_with("\\n") || prefix.ends_with("\\r") || prefix.ends_with("\\t")
            }
        };
        let after = text[index + 2..].chars().next();
        let after_ok = after.is_none_or(|character| !character.is_alphanumeric());
        before_ok && after_ok
    })
}

fn detect_output_format(output: &str) -> (String, usize) {
    let lines: Vec<&str> = output
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect();
    let count = lines.len();
    if lines.is_empty() {
        return ("plain".to_string(), 0);
    }
    let all_json = lines
        .iter()
        .all(|line| serde_json::from_str::<serde_json::Value>(line).is_ok());
    let format = if all_json && count == 1 {
        "json"
    } else if all_json {
        "ndjson"
    } else {
        "plain"
    };
    (format.to_string(), count)
}

/// Lance la sonde réelle dans un dossier temporaire (supprimé ensuite).
pub fn probe_spec(spec: &AgentSpec, timeout_secs: u64) -> AgentProbeResult {
    probe_spec_with_plan(spec, None, timeout_secs)
}

/// Variante utilisée par `glm doctor agents --deep` lorsqu'un endpoint est
/// configuré pour l'agent : le plan d'injection (env, arguments, fichiers
/// privés) est matérialisé dans le dossier temporaire de la sonde. Les plans
/// persistants (Hermes) utilisent leur cache dédié hors du dossier temporaire.
pub fn probe_spec_with_plan(
    spec: &AgentSpec,
    plan: Option<&EndpointPlan>,
    timeout_secs: u64,
) -> AgentProbeResult {
    let timeout_secs = timeout_secs.clamp(1, PROBE_TIMEOUT_SECS);
    let started = Instant::now();
    let directory = match tempfile::tempdir() {
        Ok(directory) => directory,
        Err(error) => return failed_result(started, None, format!("dossier temporaire : {error}")),
    };
    let directory_text = directory.path().to_string_lossy().into_owned();
    let persistent_dir = plan
        .filter(|plan| plan.persistent)
        .map(|_| persistent_home(spec));
    if let Some(config_dir) = &persistent_dir {
        if let Err(error) = std::fs::create_dir_all(config_dir) {
            return failed_result(
                started,
                None,
                format!("dossier de configuration persistant : {error}"),
            );
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(config_dir, std::fs::Permissions::from_mode(0o700));
        }
    }
    let config_root = persistent_dir.as_deref().unwrap_or(directory.path());
    let config_text = config_root.to_string_lossy().into_owned();
    let (binary, template_args) =
        match spec.build_command(PROBE_MISSION, &directory_text, timeout_secs) {
            Ok(command) => command,
            Err(error) => {
                return failed_result(started, None, format!("commande invalide : {error}"))
            }
        };
    let mut env = spec.env.clone();
    let mut pre_args: Vec<String> = Vec::new();
    let mut post_args: Vec<String> = Vec::new();
    if let Some(plan) = plan {
        for file in &plan.files {
            let relative = Path::new(&file.name);
            let valid = !file.name.is_empty()
                && !relative.is_absolute()
                && relative
                    .components()
                    .all(|component| matches!(component, std::path::Component::Normal(_)));
            if !valid {
                return failed_result(
                    started,
                    None,
                    format!("nom de fichier de configuration invalide : {}", file.name),
                );
            }
            let path = config_root.join(relative);
            if let Some(parent) = path.parent() {
                if parent != config_root {
                    if let Err(error) = std::fs::create_dir_all(parent) {
                        return failed_result(
                            started,
                            None,
                            format!("dossier de configuration : {error}"),
                        );
                    }
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        let _ = std::fs::set_permissions(
                            parent,
                            std::fs::Permissions::from_mode(0o700),
                        );
                    }
                }
            }
            let content = file.content.replace(FLEET_DIR_TOKEN, &config_text);
            if let Err(error) = std::fs::write(&path, content) {
                return failed_result(started, None, format!("écriture {} : {error}", file.name));
            }
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if let Err(error) =
                    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(file.mode))
                {
                    return failed_result(
                        started,
                        None,
                        format!("permissions {} : {error}", file.name),
                    );
                }
            }
        }
        for (key, value) in &plan.env {
            env.retain(|(candidate, _)| candidate != key);
            env.push((key.clone(), value.replace(FLEET_DIR_TOKEN, &config_text)));
        }
        pre_args = plan
            .pre_args
            .iter()
            .map(|value| value.replace(FLEET_DIR_TOKEN, &config_text))
            .collect();
        post_args = plan
            .args
            .iter()
            .map(|value| value.replace(FLEET_DIR_TOKEN, &config_text))
            .collect();
    }
    let mut args = pre_args;
    args.extend(template_args);
    args.extend(post_args);
    let mut command = Command::new(&binary);
    command
        .args(&args)
        .envs(env.iter().map(|(key, value)| (key, value)))
        .current_dir(directory.path())
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Sous forte charge parallèle, un exécutable temporaire peut renvoyer
    // brièvement ETXTBSY (fichier encore ouvert en écriture par un autre test) :
    // quelques tentatives suffisent.
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            let mut last_error = error;
            let mut spawned = None;
            for _ in 0..3 {
                if last_error.raw_os_error() != Some(26) {
                    break;
                }
                std::thread::sleep(Duration::from_millis(30));
                match command.spawn() {
                    Ok(child) => {
                        spawned = Some(child);
                        break;
                    }
                    Err(retry_error) => last_error = retry_error,
                }
            }
            match spawned {
                Some(child) => child,
                None => {
                    return failed_result(
                        started,
                        None,
                        format!("lancement impossible ({binary}) : {last_error}"),
                    )
                }
            }
        }
    };

    let stdout_handle = child.stdout.take().map(|mut stdout| {
        std::thread::spawn(move || {
            let mut buffer = String::new();
            let _ = stdout.read_to_string(&mut buffer);
            buffer
        })
    });
    let stderr_handle = child.stderr.take().map(|mut stderr| {
        std::thread::spawn(move || {
            let mut buffer = String::new();
            let _ = stderr.read_to_string(&mut buffer);
            buffer
        })
    });

    let deadline = Instant::now() + Duration::from_secs(timeout_secs);
    let mut timed_out = false;
    let exit_status = loop {
        match child.try_wait() {
            Ok(Some(status)) => break Some(status),
            Ok(None) => {
                if Instant::now() >= deadline {
                    timed_out = true;
                    let _ = child.kill();
                    break child.wait().ok();
                }
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(_) => {
                let _ = child.kill();
                break None;
            }
        }
    };
    let stdout = stdout_handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr_handle
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let combined = if stderr.trim().is_empty() {
        stdout
    } else if stdout.trim().is_empty() {
        stderr
    } else {
        format!("{stdout}\n{stderr}")
    };
    let file_ok = std::fs::read_to_string(directory.path().join(PROBE_FILE))
        .map(|content| content.trim() == "OK")
        .unwrap_or(false);
    let output_contains_ok = contains_ok_word(&combined)
        || combined
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line.trim()).ok())
            .any(|value| json_contains_ok(&value));
    let (output_format, line_count) = detect_output_format(&combined);
    let exit_code = exit_status.as_ref().and_then(|status| status.code());
    let exit_success = exit_status
        .as_ref()
        .map(|status| status.success())
        .unwrap_or(false);
    let success = exit_success && !timed_out && file_ok && output_contains_ok;
    let error = if timed_out {
        Some(format!("délai de {timeout_secs} s dépassé"))
    } else if !exit_success {
        Some(format!("code de sortie {:?}", exit_code))
    } else if !file_ok {
        Some(format!("{PROBE_FILE} absent ou ne contient pas OK"))
    } else if !output_contains_ok {
        Some("sortie sans OK".to_string())
    } else {
        None
    };
    AgentProbeResult {
        success,
        output_format,
        line_count,
        file_ok,
        output_contains_ok,
        output_excerpt: sanitize_probe_output(&combined),
        exit_code,
        timed_out,
        duration_ms: started.elapsed().as_millis() as u64,
        error,
    }
}

fn json_contains_ok(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(text) => text.trim() == "OK",
        serde_json::Value::Array(items) => items.iter().any(json_contains_ok),
        serde_json::Value::Object(map) => map.values().any(json_contains_ok),
        _ => false,
    }
}

/// Cache persistant des plans qui l'exigent (profil Hermes), aligné sur
/// l'application (`~/.cache/glm-desktop/fleet/<agent>`).
fn persistent_home(spec: &AgentSpec) -> PathBuf {
    if let Some(custom) = std::env::var_os("GLM_FLEET_HOME") {
        let path = PathBuf::from(custom);
        if path.is_absolute() {
            return path;
        }
    }
    let base = std::env::var_os("XDG_CACHE_HOME")
        .map(PathBuf::from)
        .filter(|path| path.is_absolute())
        .or_else(|| std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".cache")))
        .unwrap_or_else(std::env::temp_dir);
    base.join("glm-desktop").join("fleet").join(&spec.id)
}

fn failed_result(started: Instant, exit_code: Option<i32>, error: String) -> AgentProbeResult {
    AgentProbeResult {
        success: false,
        output_format: "plain".to_string(),
        line_count: 0,
        file_ok: false,
        output_contains_ok: false,
        output_excerpt: String::new(),
        exit_code,
        timed_out: false,
        duration_ms: started.elapsed().as_millis() as u64,
        error: Some(sanitize_probe_output(&error)),
    }
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|duration| duration.as_millis() as i64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::adapter::OutputFormat;
    use crate::endpoint::{EndpointFile, FLEET_API_KEY_ENV};
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    fn script_spec(directory: &Path, name: &str, body: &str) -> AgentSpec {
        let script = directory.join(name);
        std::fs::write(&script, format!("#!/bin/sh\n{body}")).expect("script");
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755))
            .expect("permissions");
        AgentSpec::custom(
            name.to_string(),
            name.to_string(),
            format!("{} --version", script.display()),
            format!("{} \"{{{{mission}}}}\"", script.display()),
            OutputFormat::Ndjson,
            Vec::new(),
            name.to_string(),
            String::new(),
        )
    }

    #[test]
    fn probes_three_ndjson_fake_binaries() {
        let directory = tempfile::tempdir().expect("répertoire");
        let scripts = [
            (
                "agent-claude",
                "cat > .glm-probe <<'EOF'\nOK\nEOF\nprintf '%s\\n' '{\"type\":\"session\",\"id\":\"1\"}' '{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":\"OK\"}]}}'\n",
            ),
            (
                "agent-codex",
                "cat > .glm-probe <<'EOF'\nOK\nEOF\nprintf '%s\\n' '{\"type\":\"status\",\"phase\":\"start\"}' '{\"type\":\"text\",\"text\":\"OK\"}'\n",
            ),
            (
                "agent-json",
                "cat > .glm-probe <<'EOF'\nOK\nEOF\nprintf '%s\\n' '{\"type\":\"start\"}' '{\"type\":\"result\",\"result\":\"OK\"}'\n",
            ),
        ];
        for (name, body) in scripts {
            let spec = script_spec(directory.path(), name, body);
            let result = probe_spec(&spec, 5);
            assert!(result.success, "{name} devrait réussir : {result:?}");
            assert_eq!(result.output_format, "ndjson");
            assert!(result.line_count >= 2);
            assert!(result.file_ok);
            assert!(result.output_contains_ok);
            assert!(result.error.is_none());
            let status = result.status(name, 1_700_000_000_000);
            assert_eq!(status.status, "validated");
            assert!(status.validated);
            assert!(status.output_shape.contains("ndjson"));
        }
    }

    #[test]
    fn probe_applies_endpoint_plan_env_and_private_files() {
        let directory = tempfile::tempdir().expect("répertoire");
        let spec = script_spec(
            directory.path(),
            "agent-plan",
            "test \"$GLM_FLEET_API_KEY\" = \"sk-plan-secret\" || exit 4\n\
             test -f \"$CLAUDE_CONFIG_DIR/settings.json\" || exit 5\n\
             test \"$1\" = \"--standalone\" || exit 6\n\
             cat > .glm-probe <<'EOF'\nOK\nEOF\n\
             echo OK\n",
        );
        let plan = EndpointPlan {
            env: vec![
                ("CLAUDE_CONFIG_DIR".into(), FLEET_DIR_TOKEN.into()),
                (FLEET_API_KEY_ENV.into(), "sk-plan-secret".into()),
            ],
            pre_args: vec!["--standalone".into()],
            args: Vec::new(),
            files: vec![EndpointFile {
                name: "settings.json".into(),
                content: "{}".into(),
                mode: 0o600,
            }],
            persistent: false,
        };
        let result = probe_spec_with_plan(&spec, Some(&plan), 5);
        assert!(result.success, "sonde avec plan : {result:?}");
    }

    #[test]
    fn persistent_plan_uses_dedicated_cache_outside_probe_directory() {
        let directory = tempfile::tempdir().expect("répertoire");
        let cache = tempfile::tempdir().expect("cache");
        let previous = std::env::var_os("GLM_FLEET_HOME");
        std::env::set_var("GLM_FLEET_HOME", cache.path());
        let spec = script_spec(
            directory.path(),
            "agent-persistent",
            "test -f \"$HERMES_HOME/config.yaml\" || exit 7\n\
             cat > .glm-probe <<'EOF'\nOK\nEOF\n\
             echo OK\n",
        );
        let plan = EndpointPlan {
            env: vec![("HERMES_HOME".into(), FLEET_DIR_TOKEN.into())],
            pre_args: Vec::new(),
            args: Vec::new(),
            files: vec![EndpointFile {
                name: "config.yaml".into(),
                content: "provider: test\n".into(),
                mode: 0o600,
            }],
            persistent: true,
        };
        let result = probe_spec_with_plan(&spec, Some(&plan), 5);
        match previous {
            Some(value) => std::env::set_var("GLM_FLEET_HOME", value),
            None => std::env::remove_var("GLM_FLEET_HOME"),
        }
        assert!(result.success, "sonde persistante : {result:?}");
        assert!(cache.path().join("config.yaml").is_file());
        assert!(!directory.path().join("config.yaml").exists());
    }

    #[test]
    fn reports_failure_without_leaking_output_secrets() {
        let directory = tempfile::tempdir().expect("répertoire");
        let spec = script_spec(
            directory.path(),
            "agent-fail",
            "printf '%s\\n' '{\"type\":\"error\",\"message\":\"sk-supersecret-1234567\"}'\nexit 3\n",
        );
        let result = probe_spec(&spec, 5);
        assert!(!result.success);
        assert_eq!(result.exit_code, Some(3));
        assert!(!result.file_ok);
        assert!(result.output_excerpt.contains("[masqué]"));
        assert!(!result.output_excerpt.contains("sk-supersecret-1234567"));
        let status = result.status("agent-fail", 1_700_000_000_000);
        assert_eq!(status.status, "failed");
        assert!(!status.validated);
        let serialized = serde_json::to_string(&status).expect("json");
        assert!(!serialized.contains("sk-supersecret-1234567"));
        assert!(status.key().ends_with("agent-fail"));
    }

    #[test]
    fn detects_ok_in_pretty_json_with_warnings_and_escaped_newlines() {
        let payload = "Warning: terminal\n{\n  \"response\": \"Fichier créé.\\n\\nOK\"\n}";
        assert!(contains_ok_word(payload));
        assert!(contains_ok_word("`` `OK`. ``"));
        assert!(!contains_ok_word("{\"response\":\"OKAY\"}"));
        assert!(!contains_ok_word("BOOK"));
    }

    #[test]
    fn probe_accepts_pretty_json_preceded_by_warnings() {
        let directory = tempfile::tempdir().expect("répertoire");
        let spec = script_spec(
            directory.path(),
            "agent-pretty-json",
            "cat > .glm-probe <<'EOF'\nOK\nEOF\n\
             printf '%s\\n' 'Warning: basic terminal' '{' '  \"response\": \"Fichier créé.\\n\\nOK\"' '}'\n",
        );
        let result = probe_spec(&spec, 5);
        assert!(result.success, "sonde JSON indenté : {result:?}");
        assert!(result.file_ok);
        assert!(result.output_contains_ok);
        assert_eq!(result.output_format, "plain");
    }

    #[test]
    fn output_format_detection_distinguishes_plain_json_and_ndjson() {
        assert_eq!(detect_output_format("OK").0, "plain");
        assert_eq!(detect_output_format("{\"result\":\"OK\"}").0, "json");
        assert_eq!(detect_output_format("{\"a\":1}\n{\"b\":2}").0, "ndjson");
        assert_eq!(detect_output_format("").1, 0);
    }
}
