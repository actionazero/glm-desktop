//! Catalogue local vérifié de serveurs MCP, compétences et bots.
//!
//! Chaque entrée est signée avec la clé Minisign du projet ; l'installation
//! refuse une signature invalide ou des permissions inconnues. Les entrées
//! sont embarquées dans le binaire (`catalog/index.json`) et vérifiées à la
//! demande, sans réseau.

use std::collections::BTreeMap;

use base64::Engine;
use glm_memory::BotInput;
use minisign_verify::{PublicKey, Signature};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tauri::State;

use crate::state::AppState;

const CATALOG_SOURCE: &str = include_str!("../../../../catalog/index.json");
const CATALOG_PUBLIC_KEY: &str = "untrusted comment: minisign public key: 261A6BEF927A2A7B\nRWR7KnqS72saJoDW7S1Bfil6OXPujj6jWXXS5PbUHW7ylXv6gHMkm7n5";

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct CatalogEntry {
    id: String,
    kind: String,
    name: String,
    version: String,
    description: String,
    publisher: String,
    permissions: Vec<String>,
    payload: Value,
    signature: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogEntryView {
    pub id: String,
    pub kind: String,
    pub name: String,
    pub version: String,
    pub description: String,
    pub publisher: String,
    pub permissions: Vec<String>,
    pub signature_valid: bool,
    pub installed: bool,
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogInstallResult {
    pub id: String,
    pub kind: String,
    pub message: String,
}

fn catalog_entries() -> Result<Vec<CatalogEntry>, String> {
    serde_json::from_str(CATALOG_SOURCE).map_err(|error| format!("catalogue illisible : {error}"))
}

fn signing_text(entry: &CatalogEntry) -> Result<String, String> {
    let payload = serde_json::to_string(&entry.payload)
        .map_err(|error| format!("payload catalogue invalide : {error}"))?;
    Ok(format!(
        "glm-catalog-v1\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
        entry.id,
        entry.kind,
        entry.name,
        entry.version,
        entry.publisher,
        entry.permissions.join(","),
        payload
    ))
}

fn decode_signature(signature: &str) -> Result<String, String> {
    let trimmed = signature.trim();
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(trimmed)
        .map_err(|_| "signature catalogue illisible".to_string())?;
    String::from_utf8(bytes).map_err(|_| "signature catalogue invalide".to_string())
}

fn verify_entry(entry: &CatalogEntry) -> Result<(), String> {
    let public_key = PublicKey::decode(CATALOG_PUBLIC_KEY)
        .map_err(|error| format!("clé catalogue : {error}"))?;
    let decoded = decode_signature(&entry.signature)?;
    let signature = Signature::decode(&decoded)
        .map_err(|error| format!("signature catalogue invalide : {error}"))?;
    let message = signing_text(entry)?;
    let mut verifier = public_key
        .verify_stream(&signature)
        .map_err(|error| format!("signature catalogue non vérifiable : {error}"))?;
    verifier.update(message.as_bytes());
    verifier
        .finalize()
        .map_err(|error| format!("signature catalogue invalide : {error}"))
}

fn validate_permissions(entry: &CatalogEntry) -> Result<(), String> {
    const KNOWN: &[&str] = &[
        "skills", "mcp", "read", "write", "shell", "network", "outbound", "computer",
    ];
    for permission in &entry.permissions {
        if !KNOWN.contains(&permission.as_str()) {
            return Err(format!("permission inconnue : {permission}"));
        }
    }
    match entry.kind.as_str() {
        "mcp" => {
            if !entry.permissions.iter().any(|p| p == "mcp") {
                return Err("une entrée MCP doit déclarer la permission « mcp »".into());
            }
            if entry
                .permissions
                .iter()
                .any(|p| matches!(p.as_str(), "skills" | "outbound" | "computer"))
            {
                return Err("permission incompatible avec une entrée MCP".into());
            }
        }
        "skill" => {
            if entry.permissions != ["skills"] {
                return Err(
                    "une compétence doit déclarer uniquement la permission « skills »".into(),
                );
            }
        }
        "bot" => {
            if !entry.permissions.iter().any(|p| p == "read") {
                return Err("un bot doit déclarer au minimum la permission « read »".into());
            }
            if entry.permissions.iter().any(|p| {
                matches!(
                    p.as_str(),
                    "mcp" | "write" | "shell" | "outbound" | "computer"
                )
            }) {
                return Err("permission incompatible avec une entrée bot".into());
            }
        }
        other => return Err(format!("type de catalogue inconnu : {other}")),
    }
    Ok(())
}

fn installed(state: &AppState, entry: &CatalogEntry) -> bool {
    match entry.kind.as_str() {
        "mcp" => state
            .db
            .list_mcp_servers()
            .map(|servers| servers.into_iter().any(|server| server.name == entry.name))
            .unwrap_or(false),
        "skill" => crate::skills::list_skills()
            .map(|skills| {
                skills.iter().any(|skill| {
                    skill.id
                        == entry
                            .payload
                            .get("id")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                        || skill.name == entry.name
                })
            })
            .unwrap_or(false),
        "bot" => state
            .db
            .list_bots()
            .map(|bots| {
                bots.iter().any(|bot| {
                    bot.name
                        == entry
                            .payload
                            .get("name")
                            .and_then(Value::as_str)
                            .unwrap_or(&entry.name)
                })
            })
            .unwrap_or(false),
        _ => false,
    }
}

#[tauri::command(async)]
pub fn catalog_list(state: State<'_, AppState>) -> Result<Vec<CatalogEntryView>, String> {
    let entries = catalog_entries()?;
    Ok(entries
        .into_iter()
        .map(|entry| {
            let verification = verify_entry(&entry).and_then(|()| validate_permissions(&entry));
            let (signature_valid, error) = match verification {
                Ok(()) => (true, None),
                Err(message) => (false, Some(message)),
            };
            let installed = signature_valid && installed(&state, &entry);
            CatalogEntryView {
                id: entry.id,
                kind: entry.kind,
                name: entry.name,
                version: entry.version,
                description: entry.description,
                publisher: entry.publisher,
                permissions: entry.permissions,
                signature_valid,
                installed,
                error,
            }
        })
        .collect())
}

#[tauri::command(async)]
pub fn catalog_install(
    state: State<'_, AppState>,
    entry_id: String,
) -> Result<CatalogInstallResult, String> {
    let entries = catalog_entries()?;
    let entry = entries
        .into_iter()
        .find(|entry| entry.id == entry_id)
        .ok_or_else(|| format!("entrée de catalogue introuvable : {entry_id}"))?;
    verify_entry(&entry)?;
    validate_permissions(&entry)?;
    if installed(&state, &entry) {
        return Ok(CatalogInstallResult {
            id: entry.id.clone(),
            kind: entry.kind.clone(),
            message: "Déjà installé.".into(),
        });
    }
    let message = match entry.kind.as_str() {
        "mcp" => {
            let payload = entry.payload.as_object().ok_or("payload MCP invalide")?;
            let name = payload
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&entry.name);
            let command = payload
                .get("command")
                .and_then(Value::as_str)
                .ok_or("commande MCP manquante")?;
            let args: Vec<String> = payload
                .get("args")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let env: BTreeMap<String, String> = payload
                .get("env")
                .and_then(Value::as_object)
                .map(|map| {
                    map.iter()
                        .filter_map(|(key, value)| {
                            value.as_str().map(|text| (key.clone(), text.to_string()))
                        })
                        .collect()
                })
                .unwrap_or_default();
            let transport = payload
                .get("transport")
                .and_then(Value::as_str)
                .unwrap_or("stdio");
            state
                .db
                .save_mcp_server(None, name, command, &args, &env, transport, true)
                .map_err(|error| error.to_string())?;
            format!("Serveur MCP « {name} » ajouté (désactivé de l'envoi automatique, approbations actives).")
        }
        "skill" => {
            let payload = entry
                .payload
                .as_object()
                .ok_or("payload compétence invalide")?;
            let text = |key: &str| {
                payload
                    .get(key)
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string()
            };
            let keywords: Vec<String> = payload
                .get("keywords")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            let draft = crate::skills::SkillDraft {
                source_url: "catalogue GLM Desktop (signé)".into(),
                id: text("id"),
                name: text("name"),
                description: text("description"),
                content: text("content"),
                keywords,
                category: text("category"),
                version: if text("version").is_empty() {
                    entry.version.clone()
                } else {
                    text("version")
                },
                requires: Vec::new(),
                manifest: false,
            };
            let skill = crate::skills::import_skill_draft(&draft)?;
            format!("Compétence « {} » installée.", skill.name)
        }
        "bot" => {
            let payload = entry.payload.as_object().ok_or("payload bot invalide")?;
            let text = |key: &str| payload.get(key).and_then(Value::as_str).map(str::to_string);
            let list = |key: &str| -> Vec<String> {
                payload
                    .get(key)
                    .and_then(Value::as_array)
                    .map(|items| {
                        items
                            .iter()
                            .filter_map(Value::as_str)
                            .map(str::to_string)
                            .collect()
                    })
                    .unwrap_or_default()
            };
            let bot = state
                .db
                .save_bot(&BotInput {
                    id: None,
                    name: text("name").unwrap_or_else(|| entry.name.clone()),
                    persona: text("persona").unwrap_or_default(),
                    avatar_seed: text("avatarSeed"),
                    model: None,
                    provider_id: None,
                    tools: list("tools"),
                    skills: list("skills"),
                    memory_enabled: payload
                        .get("memoryEnabled")
                        .and_then(Value::as_bool)
                        .unwrap_or(true),
                    temperature: None,
                    max_tokens: None,
                    top_p: None,
                    voice_id: None,
                })
                .map_err(|error| error.to_string())?;
            format!("Bot « {} » installé.", bot.name)
        }
        other => return Err(format!("type de catalogue inconnu : {other}")),
    };
    let _ = state.db.record_audit_event(
        "catalog",
        "install",
        &format!("{} : {}", entry.kind, entry.name),
    );
    Ok(CatalogInstallResult {
        id: entry.id,
        kind: entry.kind,
        message,
    })
}

#[tauri::command(async)]
pub fn catalog_uninstall(
    state: State<'_, AppState>,
    entry_id: String,
) -> Result<CatalogInstallResult, String> {
    let entries = catalog_entries()?;
    let entry = entries
        .into_iter()
        .find(|entry| entry.id == entry_id)
        .ok_or_else(|| format!("entrée de catalogue introuvable : {entry_id}"))?;
    verify_entry(&entry)?;
    validate_permissions(&entry)?;
    let message = match entry.kind.as_str() {
        "mcp" => {
            let server = state
                .db
                .list_mcp_servers()
                .map_err(|error| error.to_string())?
                .into_iter()
                .find(|server| server.name == entry.name);
            match server {
                Some(server) => {
                    if let Some(client) = state.mcp.remove(&server.id) {
                        tauri::async_runtime::spawn(async move {
                            client.close().await;
                        });
                    }
                    state
                        .db
                        .delete_mcp_server(&server.id)
                        .map_err(|error| error.to_string())?;
                    format!("Serveur MCP « {} » désinstallé.", entry.name)
                }
                None => "Déjà absent.".into(),
            }
        }
        "skill" => {
            let skill_id = entry.payload.get("id").and_then(Value::as_str);
            let skill = crate::skills::list_skills()?
                .into_iter()
                .find(|skill| Some(skill.id.as_str()) == skill_id || skill.name == entry.name);
            match skill {
                Some(skill) => {
                    crate::skills::delete_skill(&skill.id)?;
                    format!("Compétence « {} » désinstallée.", skill.name)
                }
                None => "Déjà absente.".into(),
            }
        }
        "bot" => {
            let bot_name = entry
                .payload
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or(&entry.name);
            let bot = state
                .db
                .list_bots()
                .map_err(|error| error.to_string())?
                .into_iter()
                .find(|bot| bot.name == bot_name && !bot.is_preset);
            match bot {
                Some(bot) => {
                    state
                        .db
                        .delete_bot(&bot.id)
                        .map_err(|error| error.to_string())?;
                    format!("Bot « {} » désinstallé.", bot.name)
                }
                None => "Déjà absent.".into(),
            }
        }
        other => return Err(format!("type de catalogue inconnu : {other}")),
    };
    let _ = state.db.record_audit_event(
        "catalog",
        "uninstall",
        &format!("{} : {}", entry.kind, entry.name),
    );
    Ok(CatalogInstallResult {
        id: entry.id,
        kind: entry.kind,
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_bundled_entries_have_valid_signature_and_permissions() {
        let entries = catalog_entries().expect("catalogue");
        assert!(entries.len() >= 4);
        for entry in &entries {
            verify_entry(entry).unwrap_or_else(|error| panic!("{} : {error}", entry.id));
            validate_permissions(entry).unwrap_or_else(|error| panic!("{} : {error}", entry.id));
        }
    }

    #[test]
    fn tampered_entry_is_rejected() {
        let mut entries = catalog_entries().expect("catalogue");
        entries[0].name.push_str(" modifié");
        assert!(verify_entry(&entries[0]).is_err());
    }

    #[test]
    fn unknown_or_dangerous_permissions_are_rejected() {
        let mut entries = catalog_entries().expect("catalogue");
        let skill = entries
            .iter_mut()
            .find(|entry| entry.kind == "skill")
            .expect("skill");
        skill.permissions = vec!["skills".into(), "shell".into()];
        assert!(validate_permissions(skill).is_err());
        let mcp = entries
            .iter_mut()
            .find(|entry| entry.kind == "mcp")
            .expect("mcp");
        mcp.permissions = vec!["mcp".into(), "inconnue".into()];
        assert!(validate_permissions(mcp).is_err());
    }
}
