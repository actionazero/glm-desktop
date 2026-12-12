//! Registre d'outils du tool-calling : outils intégrés + outils MCP connectés.

use std::path::PathBuf;
use std::time::{Duration, Instant};

use glm_connect::{Capability, ConnectorId};
use glm_llm::ToolDefinition;
use glm_tools::Sandbox;
use serde_json::{json, Value};

use crate::secrets;
use crate::state::AppState;
use crate::web;

const MAX_RESULT_CHARS: usize = 20_000;

#[derive(Debug, Clone)]
pub struct ToolSpec {
    pub definition: ToolDefinition,
    pub requires_approval: bool,
    pub mcp: Option<(String, String)>,
    pub connection: Option<(ConnectorId, Capability)>,
}

fn schema(properties: Value, required: Vec<&str>) -> Value {
    json!({ "type": "object", "properties": properties, "required": required })
}

pub fn definitions(state: &AppState) -> Vec<ToolSpec> {
    let mut tools = vec![
        ToolSpec {
            definition: ToolDefinition {
                name: "read_file".into(),
                description:
                    "Lit un fichier texte du répertoire personnel ou du dossier de travail.".into(),
                parameters: schema(json!({ "path": { "type": "string" } }), vec!["path"]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "list_directory".into(),
                description: "Liste un dossier du répertoire personnel ou du dossier de travail."
                    .into(),
                parameters: schema(json!({ "path": { "type": "string" } }), vec!["path"]),
            },
            requires_approval: false,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "write_file".into(),
                description: "Écrit un fichier texte (approbation requise).".into(),
                parameters: schema(
                    json!({
                        "path": { "type": "string" },
                        "content": { "type": "string" }
                    }),
                    vec!["path", "content"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "run_shell".into(),
                description: "Exécute une commande shell sandboxée (approbation requise).".into(),
                parameters: schema(json!({ "command": { "type": "string" } }), vec!["command"]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "run_command".into(),
                description: "Exécute une commande shell réelle dans un dossier de travail (approbation requise, timeout 120 s par défaut).".into(),
                parameters: schema(
                    json!({
                        "command": { "type": "string" },
                        "cwd": { "type": "string" },
                        "timeout": { "type": "number" }
                    }),
                    vec!["command"],
                ),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "web_search".into(),
                description: "Cherche sur le web configuré (approbation requise).".into(),
                parameters: schema(json!({ "query": { "type": "string" } }), vec!["query"]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "fetch_url".into(),
                description: "Lit une page web et renvoie son texte (approbation requise).".into(),
                parameters: schema(json!({ "url": { "type": "string" } }), vec!["url"]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
        ToolSpec {
            definition: ToolDefinition {
                name: "screenshot".into(),
                description: "Capture l'écran courant dans un fichier (approbation requise)."
                    .into(),
                parameters: schema(json!({ "path": { "type": "string" } }), vec![]),
            },
            requires_approval: true,
            mcp: None,
            connection: None,
        },
    ];

    if let Ok(skills) = crate::skills::list_skills() {
        for skill in skills {
            tools.push(ToolSpec {
                definition: ToolDefinition {
                    name: format!("skill__{}", skill.id),
                    description: format!("Compétence « {} » : {}", skill.name, skill.description),
                    parameters: schema(json!({}), vec![]),
                },
                requires_approval: false,
                mcp: None,
                connection: None,
            });
        }
    }

    for (server_id, server_tools) in state.mcp.tools() {
        for tool in server_tools {
            tools.push(ToolSpec {
                definition: ToolDefinition {
                    name: format!("mcp__{server_id}__{}", tool.name),
                    description: format!("MCP {server_id} : {}", tool.description),
                    parameters: tool.input_schema,
                },
                requires_approval: true,
                mcp: Some((server_id.clone(), tool.name)),
                connection: None,
            });
        }
    }

    for (id, capability) in state.connections.tool_specs() {
        let name = format!("connection_{}_{}", id.as_str(), capability.as_str());
        tools.push(ToolSpec {
            definition: ToolDefinition {
                name,
                description: format!(
                    "Connecteur {} : {}. Lecture seule par défaut ; les envois nécessitent l'autorisation du connecteur et une approbation.",
                    id.label(),
                    capability.as_str()
                ),
                parameters: schema(
                    json!({
                        "channel": { "type": "string" },
                        "text": { "type": "string" },
                        "query": { "type": "string" },
                        "to": { "type": "string" },
                        "subject": { "type": "string" },
                        "title": { "type": "string" },
                        "start": { "type": "string" },
                        "end": { "type": "string" },
                        "path": { "type": "string" },
                        "repo": { "type": "string" },
                        "parent": { "type": "string" },
                        "id": { "type": "string" },
                        "limit": { "type": "number" }
                    }),
                    vec![],
                ),
            },
            requires_approval: capability.requires_approval(),
            mcp: None,
            connection: Some((id, capability)),
        });
    }

    tools
}

fn sandbox(state: &AppState) -> Result<Sandbox, String> {
    let home = std::env::var_os("HOME").ok_or("HOME introuvable")?;
    let working_dir: Vec<PathBuf> = state
        .db
        .get_setting(crate::commands_settings::WORKING_DIR_KEY)
        .ok()
        .flatten()
        .filter(|value| !value.trim().is_empty())
        .map(PathBuf::from)
        .into_iter()
        .collect();
    Sandbox::with_extra_roots(PathBuf::from(home), working_dir).map_err(|error| error.to_string())
}

pub async fn execute(
    state: &AppState,
    spec: &ToolSpec,
    arguments: &Value,
) -> Result<String, String> {
    let name = spec.definition.name.as_str();
    let text = match name {
        "run_command" => return run_command(state, arguments).await,
        "read_file" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            sandbox(state)?
                .read_text(path)
                .map_err(|error| error.to_string())?
        }
        "list_directory" => {
            let path = arguments.get("path").and_then(Value::as_str).unwrap_or(".");
            let entries = sandbox(state)?
                .list_dir(path)
                .map_err(|error| error.to_string())?;
            entries
                .into_iter()
                .map(|entry| {
                    format!(
                        "{} {}{}",
                        if entry.is_dir { "[DIR]" } else { "[FILE]" },
                        entry.name,
                        if entry.is_dir {
                            String::new()
                        } else {
                            format!(" ({} o)", entry.size)
                        }
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        "write_file" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .ok_or("path manquant")?;
            let content = arguments
                .get("content")
                .and_then(Value::as_str)
                .ok_or("content manquant")?;
            let written = sandbox(state)?
                .write_text(path, content)
                .map_err(|error| error.to_string())?;
            format!("Fichier écrit : {}", written.to_string_lossy())
        }
        "run_shell" => {
            let command = arguments
                .get("command")
                .and_then(Value::as_str)
                .ok_or("command manquante")?;
            let output = sandbox(state)?
                .run_shell(command, false, true)
                .map_err(|error| error.to_string())?;
            format!(
                "code {}\n{}{}",
                output.status.code().unwrap_or(-1),
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            )
        }
        "web_search" => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .ok_or("query manquante")?;
            let searxng = state
                .db
                .get_setting("integrations.searxngUrl")
                .ok()
                .flatten();
            let tavily = secrets::load("integration-tavily")?;
            let brave = secrets::load("integration-brave")?;
            let results = web::search(
                query,
                searxng.as_deref(),
                tavily.as_deref(),
                brave.as_deref(),
            )
            .await?;
            results
                .into_iter()
                .map(|result| format!("- {} — {}\n  {}", result.title, result.url, result.snippet))
                .collect::<Vec<_>>()
                .join("\n")
        }
        "fetch_url" => {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .ok_or("url manquante")?;
            let page = web::fetch_page(url).await?;
            format!("{}\n{}\n\n{}", page.title, page.url, page.text)
        }
        name if name.starts_with("skill__") => {
            let skill_id = name.trim_start_matches("skill__");
            let skills = crate::skills::list_skills()?;
            let skill = skills
                .into_iter()
                .find(|skill| skill.id == skill_id)
                .ok_or_else(|| format!("Compétence introuvable : {skill_id}"))?;
            format!("# {}\n\n{}", skill.name, skill.content)
        }
        "screenshot" => {
            let path = arguments
                .get("path")
                .and_then(Value::as_str)
                .unwrap_or("Captures/capture-glm.png");
            let written = sandbox(state)?
                .screenshot(path)
                .map_err(|error| error.to_string())?;
            format!("Capture enregistrée : {}", written.to_string_lossy())
        }
        _ => {
            if let Some((connection_id, capability)) = spec.connection {
                return state
                    .connections
                    .execute(connection_id, capability, arguments)
                    .await;
            }
            if let Some((server_id, tool_name)) = &spec.mcp {
                let client = state
                    .mcp
                    .client(server_id)
                    .ok_or_else(|| format!("Serveur MCP {server_id} non connecté"))?;
                let result = client
                    .call_tool(tool_name, arguments.clone())
                    .await
                    .map_err(|error| error.to_string())?;
                result.text
            } else {
                return Err(format!("Outil inconnu : {name}"));
            }
        }
    };

    Ok(text.chars().take(MAX_RESULT_CHARS).collect())
}

pub fn requires_approval(spec: &ToolSpec, _arguments: &Value) -> bool {
    spec.requires_approval
}

/// Petit utilitaire pour mesurer une durée d'outil.
pub fn elapsed_ms(started: Instant) -> u64 {
    started.elapsed().as_millis() as u64
}

async fn run_command(state: &AppState, arguments: &Value) -> Result<String, String> {
    let command = arguments
        .get("command")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "Commande vide.".to_string())?;
    let timeout_secs = arguments
        .get("timeout")
        .and_then(Value::as_u64)
        .unwrap_or(120)
        .clamp(1, 600);
    let cwd = arguments
        .get("cwd")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            state
                .db
                .get_setting(crate::commands_settings::WORKING_DIR_KEY)
                .ok()
                .flatten()
                .filter(|value| !value.trim().is_empty())
                .map(PathBuf::from)
        })
        .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
        .ok_or_else(|| "Dossier de travail introuvable.".to_string())?;
    if !cwd.is_dir() {
        return Err(format!(
            "Dossier de travail introuvable : {}",
            cwd.display()
        ));
    }

    let shell = std::env::var("SHELL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "/bin/sh".to_string());
    let mut process = tokio::process::Command::new(shell);
    process
        .arg("-lc")
        .arg(command)
        .current_dir(&cwd)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);

    let output = tokio::time::timeout(Duration::from_secs(timeout_secs), process.output())
        .await
        .map_err(|_| format!("Commande interrompue après {timeout_secs} s (timeout)."))?
        .map_err(|error| format!("Exécution impossible : {error}"))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let code = output.status.code().unwrap_or(-1);
    let mut report = format!("$ {command}\nDossier : {}\n", cwd.display());
    if !stdout.trim().is_empty() {
        report.push_str("stdout:\n");
        report.push_str(&stdout);
        if !stdout.ends_with('\n') {
            report.push('\n');
        }
    }
    if !stderr.trim().is_empty() {
        report.push_str("stderr:\n");
        report.push_str(&stderr);
        if !stderr.ends_with('\n') {
            report.push('\n');
        }
    }
    report.push_str(&format!("[code de sortie : {code}]"));
    Ok(report.chars().take(MAX_RESULT_CHARS).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn run_command_reports_output_and_exit_code() {
        let state = crate::state::AppState::new(glm_memory::Db::open_in_memory().expect("base"));
        let out = run_command(
            &state,
            &json!({ "command": "printf bonjour; exit 3", "timeout": 10 }),
        )
        .await
        .expect("commande");
        assert!(out.contains("bonjour"));
        assert!(out.contains("[code de sortie : 3]"));
    }

    #[tokio::test]
    async fn run_command_times_out() {
        let state = crate::state::AppState::new(glm_memory::Db::open_in_memory().expect("base"));
        let error = run_command(&state, &json!({ "command": "sleep 3", "timeout": 1 }))
            .await
            .expect_err("timeout");
        assert!(error.contains("timeout"));
    }
}
