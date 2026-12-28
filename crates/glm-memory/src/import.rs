//! Import de conversations depuis les exports ChatGPT, Claude et GLM Desktop.
//!
//! Le format est détecté automatiquement ; les messages sont normalisés en
//! `user` / `assistant`, remis dans l'ordre chronologique et les doublons sont
//! détectés par identifiant de source ou empreinte du contenu. Aucun secret
//! n'est importé : seules des métadonnées de source (titre, dates, compteur)
//! sont conservées dans `imported_conversations`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Erreurs de lecture d'un export.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("JSON invalide : {0}")]
    Json(#[from] serde_json::Error),
    #[error("format non reconnu : {0}")]
    UnknownFormat(String),
    #[error("export vide : {0}")]
    Empty(String),
}

/// Format d'import demandé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportFormat {
    Auto,
    ChatGpt,
    Claude,
    Glm,
}

impl ImportFormat {
    /// Analyse une valeur de CLI ou d'UI (`auto`, `chatgpt`, `claude`, `glm`).
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "" | "auto" => Some(Self::Auto),
            "chatgpt" | "openai" => Some(Self::ChatGpt),
            "claude" | "anthropic" => Some(Self::Claude),
            "glm" | "glm-desktop" => Some(Self::Glm),
            _ => None,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Auto => "auto",
            Self::ChatGpt => "chatgpt",
            Self::Claude => "claude",
            Self::Glm => "glm",
        }
    }
}

/// Message d'une conversation importée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedMessage {
    pub role: String,
    pub content: String,
    pub created_at: Option<i64>,
}

/// Conversation normalisée, prête à être insérée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportedConversation {
    /// `chatgpt`, `claude` ou `glm`.
    pub source: String,
    pub source_id: String,
    pub title: String,
    pub created_at: i64,
    pub updated_at: i64,
    pub messages: Vec<ImportedMessage>,
    pub fingerprint: String,
}

/// Aperçu d'une conversation avant import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportPreview {
    pub title: String,
    pub source: String,
    pub source_id: String,
    pub message_count: usize,
    pub created_at: i64,
    pub updated_at: i64,
    /// Déjà présente dans la base (même source + identifiant ou empreinte).
    pub duplicate: bool,
    /// Aperçu du premier message utilisateur (140 caractères).
    pub excerpt: String,
}

/// Résultat d'un import.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub imported: usize,
    pub skipped: usize,
    pub messages: usize,
    pub source: String,
    pub sessions: Vec<String>,
    pub items: Vec<ImportPreview>,
}

/// Détecte le format d'un export déjà désérialisé.
pub fn detect_format(root: &Value) -> ImportFormat {
    let candidate = match root {
        Value::Array(items) => items.first(),
        Value::Object(_) => {
            if root.get("mapping").is_some() || root.get("current_node").is_some() {
                return ImportFormat::ChatGpt;
            }
            if root.get("chat_messages").is_some() {
                return ImportFormat::Claude;
            }
            if let Some(first) = root
                .get("conversations")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
            {
                if first.get("mapping").is_some() {
                    return ImportFormat::ChatGpt;
                }
                if first.get("chat_messages").is_some() {
                    return ImportFormat::Claude;
                }
                if first.get("session").is_some() {
                    return ImportFormat::Glm;
                }
            }
            if root.get("session").is_some() {
                return ImportFormat::Glm;
            }
            root.get("items")
                .and_then(Value::as_array)
                .and_then(|items| items.first())
        }
        _ => None,
    };
    match candidate {
        Some(Value::Object(object)) if object.get("mapping").is_some() => ImportFormat::ChatGpt,
        Some(Value::Object(object)) if object.get("chat_messages").is_some() => {
            ImportFormat::Claude
        }
        Some(Value::Object(object)) if object.get("session").is_some() => ImportFormat::Glm,
        _ => ImportFormat::Glm,
    }
}

/// Analyse un export complet selon le format demandé (ou détecté).
pub fn parse_export(
    text: &str,
    format: ImportFormat,
) -> Result<Vec<ImportedConversation>, ImportError> {
    if text.trim().is_empty() {
        return Err(ImportError::Empty("fichier vide".into()));
    }
    let root: Value = serde_json::from_str(text)?;
    let resolved = if format == ImportFormat::Auto {
        detect_format(&root)
    } else {
        format
    };
    let mut conversations = match resolved {
        ImportFormat::ChatGpt => parse_chatgpt(&root),
        ImportFormat::Claude => parse_claude(&root),
        ImportFormat::Glm => parse_glm(&root),
        ImportFormat::Auto => unreachable!("auto est résolu ci-dessus"),
    };
    conversations.retain(|conversation| !conversation.messages.is_empty());
    if conversations.is_empty() {
        return Err(ImportError::Empty(format!(
            "aucune conversation {} avec des messages texte",
            resolved.as_str()
        )));
    }
    Ok(conversations)
}

fn parse_chatgpt(root: &Value) -> Vec<ImportedConversation> {
    let items: Vec<&Value> = match root {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => root
            .get("conversations")
            .and_then(Value::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_else(|| vec![root]),
        _ => Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|item| {
            let mapping = item.get("mapping")?.as_object()?;
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|title| !title.is_empty())
                .unwrap_or("Conversation ChatGPT")
                .to_string();
            let current = item
                .get("current_node")
                .and_then(Value::as_str)
                .filter(|node| mapping.contains_key(*node))
                .map(str::to_string);
            let chain = chatgpt_chain(mapping, current.as_deref());
            let mut messages = Vec::new();
            for node in chain {
                let Some(message) = node.get("message") else {
                    continue;
                };
                let role = message
                    .pointer("/author/role")
                    .and_then(Value::as_str)
                    .unwrap_or("");
                let normalized = match role {
                    "user" => "user",
                    "assistant" => "assistant",
                    // Les messages système, outils et exécutions ne font pas
                    // partie de la conversation affichée : ils sont ignorés.
                    _ => continue,
                };
                let content_type = message
                    .pointer("/content/content_type")
                    .and_then(Value::as_str)
                    .unwrap_or("text");
                if content_type != "text"
                    && content_type != "multimodal_text"
                    && content_type != "code"
                {
                    continue;
                }
                let content = chatgpt_parts(message.pointer("/content/parts"));
                if content.trim().is_empty() {
                    continue;
                }
                messages.push(ImportedMessage {
                    role: normalized.to_string(),
                    content,
                    created_at: message
                        .get("create_time")
                        .and_then(Value::as_f64)
                        .map(seconds_to_ms),
                });
            }
            let created_at = item
                .get("create_time")
                .and_then(Value::as_f64)
                .map(seconds_to_ms)
                .or_else(|| messages.first().and_then(|message| message.created_at))
                .unwrap_or_else(crate::now_ms);
            let updated_at = item
                .get("update_time")
                .and_then(Value::as_f64)
                .map(seconds_to_ms)
                .or_else(|| messages.iter().rev().find_map(|message| message.created_at))
                .unwrap_or(created_at)
                .max(created_at);
            let source_id = item
                .get("id")
                .or_else(|| item.get("conversation_id"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            Some(finish(
                "chatgpt", source_id, title, created_at, updated_at, messages,
            ))
        })
        .collect()
}

fn chatgpt_chain<'a>(
    mapping: &'a serde_json::Map<String, Value>,
    current: Option<&str>,
) -> Vec<&'a Value> {
    let mut chain = Vec::new();
    let mut cursor = current.map(str::to_string);
    if cursor.is_none() {
        // Sans `current_node`, on part de la feuille la plus récente puis on
        // remonte les parents : la branche abandonnée n'est pas incluse.
        let leaf = mapping
            .iter()
            .filter(|(_, node)| {
                node.get("children")
                    .and_then(Value::as_array)
                    .map(|children| children.is_empty())
                    .unwrap_or(false)
            })
            .max_by_key(|(_, node)| node_time(node))
            .or_else(|| mapping.iter().max_by_key(|(_, node)| node_time(node)));
        cursor = leaf.map(|(id, _)| id.clone());
    }
    let mut guard = 0usize;
    while let Some(id) = cursor {
        guard += 1;
        if guard > 10_000 {
            break;
        }
        let Some(node) = mapping.get(&id) else {
            break;
        };
        chain.push(node);
        cursor = node
            .get("parent")
            .and_then(Value::as_str)
            .map(str::to_string);
    }
    chain.reverse();
    if chain.is_empty() {
        // Aucun chemin exploitable : parcours déterministe par date.
        let mut nodes: Vec<&Value> = mapping.values().collect();
        nodes.sort_by_key(|node| node_time(node));
        return nodes;
    }
    chain
}

fn node_time(node: &Value) -> i64 {
    node.pointer("/message/create_time")
        .and_then(Value::as_f64)
        .map(seconds_to_ms)
        .unwrap_or(0)
}

fn chatgpt_parts(parts: Option<&Value>) -> String {
    let Some(parts) = parts.and_then(Value::as_array) else {
        return String::new();
    };
    let mut text = String::new();
    for part in parts {
        match part {
            Value::String(value) => {
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(value);
            }
            Value::Object(object) => {
                if let Some(value) = object.get("text").and_then(Value::as_str) {
                    if !text.is_empty() {
                        text.push_str("\n\n");
                    }
                    text.push_str(value);
                }
            }
            _ => {}
        }
    }
    text.trim().to_string()
}

fn parse_claude(root: &Value) -> Vec<ImportedConversation> {
    let items: Vec<&Value> = match root {
        Value::Array(items) => items.iter().collect(),
        Value::Object(_) => root
            .get("conversations")
            .and_then(Value::as_array)
            .map(|items| items.iter().collect())
            .unwrap_or_else(|| vec![root]),
        _ => Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|item| {
            let raw_messages = item.get("chat_messages")?.as_array()?;
            let mut messages = Vec::new();
            for message in raw_messages {
                let sender = message
                    .get("sender")
                    .and_then(Value::as_str)
                    .or_else(|| message.get("role").and_then(Value::as_str))
                    .unwrap_or("");
                let role = match sender {
                    "human" | "user" => "user",
                    "assistant" | "ai" => "assistant",
                    _ => continue,
                };
                let content = claude_text(message);
                if content.trim().is_empty() {
                    continue;
                }
                messages.push(ImportedMessage {
                    role: role.to_string(),
                    content,
                    created_at: message
                        .get("created_at")
                        .and_then(Value::as_str)
                        .and_then(parse_iso8601_ms),
                });
            }
            let title = item
                .get("name")
                .or_else(|| item.get("title"))
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|title| !title.is_empty())
                .unwrap_or("Conversation Claude")
                .to_string();
            let created_at = item
                .get("created_at")
                .and_then(Value::as_str)
                .and_then(parse_iso8601_ms)
                .or_else(|| messages.first().and_then(|message| message.created_at))
                .unwrap_or_else(crate::now_ms);
            let updated_at = item
                .get("updated_at")
                .and_then(Value::as_str)
                .and_then(parse_iso8601_ms)
                .or_else(|| messages.iter().rev().find_map(|message| message.created_at))
                .unwrap_or(created_at)
                .max(created_at);
            let source_id = item
                .get("uuid")
                .or_else(|| item.get("id"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            Some(finish(
                "claude", source_id, title, created_at, updated_at, messages,
            ))
        })
        .collect()
}

fn claude_text(message: &Value) -> String {
    if let Some(text) = message.get("text").and_then(Value::as_str) {
        if !text.trim().is_empty() {
            return text.trim().to_string();
        }
    }
    let Some(content) = message.get("content").and_then(Value::as_array) else {
        return String::new();
    };
    let mut text = String::new();
    for part in content {
        if part.get("type").and_then(Value::as_str) == Some("text") {
            if let Some(value) = part.get("text").and_then(Value::as_str) {
                if !text.is_empty() {
                    text.push_str("\n\n");
                }
                text.push_str(value);
            }
        }
    }
    text.trim().to_string()
}

fn parse_glm(root: &Value) -> Vec<ImportedConversation> {
    let items: Vec<&Value> = match root {
        Value::Array(items) => items.iter().collect(),
        Value::Object(object) => {
            if object.get("session").is_some() {
                vec![root]
            } else {
                object
                    .get("conversations")
                    .and_then(Value::as_array)
                    .map(|items| items.iter().collect())
                    .unwrap_or_default()
            }
        }
        _ => Vec::new(),
    };
    items
        .into_iter()
        .filter_map(|item| {
            let session = item.get("session")?;
            let raw_messages = item.get("messages")?.as_array()?;
            let mut messages = Vec::new();
            for message in raw_messages {
                let role = match message.get("role").and_then(Value::as_str).unwrap_or("") {
                    "user" => "user",
                    "assistant" => "assistant",
                    _ => continue,
                };
                let content = message
                    .get("content")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .trim()
                    .to_string();
                if content.is_empty() {
                    continue;
                }
                messages.push(ImportedMessage {
                    role: role.to_string(),
                    content,
                    created_at: message.get("createdAt").and_then(Value::as_i64),
                });
            }
            messages.sort_by_key(|message| message.created_at.unwrap_or(0));
            let title = session
                .get("title")
                .and_then(Value::as_str)
                .map(str::trim)
                .filter(|title| !title.is_empty())
                .unwrap_or("Conversation GLM")
                .to_string();
            let created_at = session
                .get("createdAt")
                .and_then(Value::as_i64)
                .or_else(|| messages.first().and_then(|message| message.created_at))
                .unwrap_or_else(crate::now_ms);
            let updated_at = session
                .get("updatedAt")
                .and_then(Value::as_i64)
                .or_else(|| messages.iter().rev().find_map(|message| message.created_at))
                .unwrap_or(created_at)
                .max(created_at);
            let source_id = session
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            Some(finish(
                "glm", source_id, title, created_at, updated_at, messages,
            ))
        })
        .collect()
}

fn finish(
    source: &str,
    source_id: String,
    title: String,
    created_at: i64,
    updated_at: i64,
    messages: Vec<ImportedMessage>,
) -> ImportedConversation {
    let fingerprint = fingerprint(source, &source_id, &title, &messages);
    let source_id = if source_id.trim().is_empty() {
        fingerprint.clone()
    } else {
        source_id
    };
    ImportedConversation {
        source: source.to_string(),
        source_id,
        title: truncate(&title, 120),
        created_at,
        updated_at,
        messages,
        fingerprint,
    }
}

fn truncate(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        value.to_string()
    } else {
        value.chars().take(max).collect()
    }
}

fn seconds_to_ms(value: f64) -> i64 {
    if value <= 0.0 {
        return 0;
    }
    (value * 1000.0).round() as i64
}

/// Empreinte FNV-1a 64 bits stable et sans dépendance externe.
pub fn fingerprint(
    source: &str,
    source_id: &str,
    title: &str,
    messages: &[ImportedMessage],
) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    feed(source.as_bytes());
    feed(&[0x1f]);
    feed(source_id.as_bytes());
    feed(&[0x1f]);
    feed(title.as_bytes());
    for message in messages {
        feed(&[0x1e]);
        feed(message.role.as_bytes());
        feed(&[0x1f]);
        feed(message.content.as_bytes());
    }
    format!("{hash:016x}")
}

/// Parse une date ISO 8601 (`2024-05-01T12:00:00Z` ou avec fraction/décalage).
pub fn parse_iso8601_ms(value: &str) -> Option<i64> {
    let value = value.trim();
    let (date, rest) = value.split_once('T')?;
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: i64 = parts.next()?.parse().ok()?;
    let day: i64 = parts.next()?.parse().ok()?;
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let rest = rest.trim_end_matches('Z');
    let (time, offset_minutes) = if let Some((time, offset)) = rest.split_once('+') {
        (time, parse_offset(offset)?)
    } else if let Some((time, offset)) = rest.rsplit_once('-') {
        (time, -parse_offset(offset)?)
    } else {
        (rest, 0)
    };
    let mut time_parts = time.split(':');
    let hour: i64 = time_parts.next()?.parse().ok()?;
    let minute: i64 = time_parts.next()?.parse().ok()?;
    let seconds_part = time_parts.next().unwrap_or("0");
    let seconds: f64 = seconds_part.parse().ok()?;
    let days = days_from_civil(year, month, day);
    let ms =
        days * 86_400_000 + hour * 3_600_000 + minute * 60_000 + (seconds * 1000.0).round() as i64
            - offset_minutes * 60_000;
    Some(ms)
}

fn parse_offset(value: &str) -> Option<i64> {
    let digits: String = value.chars().filter(|char| char.is_ascii_digit()).collect();
    if digits.len() != 4 {
        return None;
    }
    let hours: i64 = digits[..2].parse().ok()?;
    let minutes: i64 = digits[2..].parse().ok()?;
    Some(hours * 60 + minutes)
}

/// Jours depuis l'époque Unix (algorithme de Howard Hinnant).
fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let month_index = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * month_index + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

// ---- Archives complètes de conversation (.zip) -------------------------

/// Appel d'outil restauré depuis une archive complète.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveToolCallInput {
    pub name: String,
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub result: String,
    #[serde(default = "default_tool_status")]
    pub status: String,
    #[serde(default)]
    pub duration_ms: Option<u64>,
    #[serde(default)]
    pub auto_approved: bool,
    #[serde(default)]
    pub security: Option<String>,
    #[serde(default)]
    pub error_class: Option<String>,
    #[serde(default)]
    pub injection_severity: Option<u8>,
    #[serde(default)]
    pub injection_excerpt: Option<String>,
    #[serde(default)]
    pub created_at: Option<i64>,
}

fn default_tool_status() -> String {
    "done".to_string()
}

/// Message complet restauré depuis une archive (raisonnement et outils inclus).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveMessageInput {
    #[serde(default = "default_message_role")]
    pub role: String,
    #[serde(default)]
    pub content: String,
    #[serde(default)]
    pub reasoning: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub tokens_in: Option<u32>,
    #[serde(default)]
    pub tokens_out: Option<u32>,
    #[serde(default)]
    pub provider_id: Option<String>,
    #[serde(default)]
    pub cost_usd: Option<f64>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub seq: i64,
    #[serde(default)]
    pub skills: Vec<crate::MessageSkill>,
    #[serde(default)]
    pub tool_calls: Vec<ArchiveToolCallInput>,
}

fn default_message_role() -> String {
    "assistant".to_string()
}

/// Conversation complète prête à être restaurée depuis une archive `.zip`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveConversationInput {
    #[serde(default)]
    pub source_id: String,
    pub title: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub bot_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub fingerprint: String,
    #[serde(default)]
    pub messages: Vec<ArchiveMessageInput>,
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHATGPT: &str = r#"[
      {
        "id": "conv-chatgpt-1",
        "title": "Voyage à Kyoto",
        "create_time": 1714550400.0,
        "update_time": 1714554000.0,
        "current_node": "leaf",
        "mapping": {
          "root": {"id": "root", "parent": null, "children": ["system"], "message": null},
          "system": {"id": "system", "parent": "root", "children": ["u1"], "message": {
            "author": {"role": "system"}, "content": {"content_type": "text", "parts": ["Tu es un assistant."]},
            "create_time": 1714550400.0}},
          "u1": {"id": "u1", "parent": "system", "children": ["a1", "a1-branch"], "message": {
            "author": {"role": "user"}, "content": {"content_type": "text", "parts": ["Deux jours à Kyoto ?"]},
            "create_time": 1714550500.0}},
          "a1": {"id": "a1", "parent": "u1", "children": ["tool1"], "message": {
            "author": {"role": "assistant"}, "content": {"content_type": "text", "parts": ["Voici un programme."]},
            "create_time": 1714550600.0}},
          "tool1": {"id": "tool1", "parent": "a1", "children": ["u2"], "message": {
            "author": {"role": "tool"}, "content": {"content_type": "text", "parts": ["{\"ok\":true}"]},
            "create_time": 1714550700.0}},
          "u2": {"id": "u2", "parent": "tool1", "children": ["leaf"], "message": {
            "author": {"role": "user"}, "content": {"content_type": "text", "parts": ["Merci !"]},
            "create_time": 1714550800.0}},
          "leaf": {"id": "leaf", "parent": "u2", "children": [], "message": {
            "author": {"role": "assistant"}, "content": {"content_type": "text", "parts": ["Avec plaisir."]},
            "create_time": 1714550900.0}},
          "a1-branch": {"id": "a1-branch", "parent": "u1", "children": [], "message": {
            "author": {"role": "assistant"}, "content": {"content_type": "text", "parts": ["Branche abandonnée."]},
            "create_time": 1714551000.0}}
        }
      }
    ]"#;

    const CLAUDE: &str = r#"[
      {
        "uuid": "conv-claude-1",
        "name": "Résumé de réunion",
        "created_at": "2024-05-01T09:00:00.000Z",
        "updated_at": "2024-05-01T09:30:00Z",
        "chat_messages": [
          {"sender": "human", "text": "Résume ceci.", "created_at": "2024-05-01T09:00:00Z"},
          {"sender": "assistant", "content": [{"type": "text", "text": "Voici le résumé."}],
           "created_at": "2024-05-01T09:01:00Z"},
          {"sender": "assistant", "content": [{"type": "tool_use", "name": "x"}], "created_at": "2024-05-01T09:02:00Z"}
        ]
      }
    ]"#;

    const GLM: &str = r#"{
      "app": "GLM Desktop",
      "version": "1.23.0",
      "conversations": [
        {
          "session": {"id": "s-glm-1", "title": "Idées de projet", "createdAt": 1714550400000, "updatedAt": 1714554000000},
          "messages": [
            {"role": "user", "content": "Une idée ?", "createdAt": 1714550400000},
            {"role": "assistant", "content": "Un serveur local.", "createdAt": 1714550500000},
            {"role": "system", "content": "ignore", "createdAt": 1714550600000}
          ]
        }
      ]
    }"#;

    #[test]
    fn detects_the_three_formats() {
        let chatgpt: Value = serde_json::from_str(CHATGPT).expect("json");
        assert_eq!(detect_format(&chatgpt), ImportFormat::ChatGpt);
        let claude: Value = serde_json::from_str(CLAUDE).expect("json");
        assert_eq!(detect_format(&claude), ImportFormat::Claude);
        let glm: Value = serde_json::from_str(GLM).expect("json");
        assert_eq!(detect_format(&glm), ImportFormat::Glm);
        assert_eq!(ImportFormat::parse("ChatGPT"), Some(ImportFormat::ChatGpt));
        assert_eq!(ImportFormat::parse("inconnu"), None);
    }

    #[test]
    fn chatgpt_follows_the_current_branch_and_ignores_system_and_tool() {
        let conversations = parse_export(CHATGPT, ImportFormat::Auto).expect("import");
        assert_eq!(conversations.len(), 1);
        let conversation = &conversations[0];
        assert_eq!(conversation.source, "chatgpt");
        assert_eq!(conversation.source_id, "conv-chatgpt-1");
        assert_eq!(conversation.title, "Voyage à Kyoto");
        assert_eq!(conversation.messages.len(), 4);
        let roles: Vec<&str> = conversation
            .messages
            .iter()
            .map(|message| message.role.as_str())
            .collect();
        assert_eq!(roles, vec!["user", "assistant", "user", "assistant"]);
        assert!(!conversation
            .messages
            .iter()
            .any(|message| message.content.contains("Branche abandonnée")));
        assert!(!conversation
            .messages
            .iter()
            .any(|message| message.content.contains("assistant.")));
        assert_eq!(conversation.created_at, 1_714_550_400_000);
    }

    #[test]
    fn detects_wrapped_exports_by_inspecting_the_first_conversation() {
        let wrapped = format!("{{\"conversations\": {CHATGPT}}}");
        let value: Value = serde_json::from_str(&wrapped).expect("json");
        assert_eq!(detect_format(&value), ImportFormat::ChatGpt);
        let wrapped = format!("{{\"conversations\": {CLAUDE}}}");
        let value: Value = serde_json::from_str(&wrapped).expect("json");
        assert_eq!(detect_format(&value), ImportFormat::Claude);
    }

    #[test]
    fn chatgpt_without_current_node_picks_the_latest_leaf() {
        let export = CHATGPT
            .replace("\"current_node\": \"leaf\",", "")
            .replace("1714551000.0", "1714540000.0");
        let conversations = parse_export(&export, ImportFormat::Auto).expect("import");
        let messages: Vec<&str> = conversations[0]
            .messages
            .iter()
            .map(|message| message.content.as_str())
            .collect();
        assert!(messages.contains(&"Merci !"));
        assert!(!messages.contains(&"Branche abandonnée."));
    }

    #[test]
    fn claude_parses_text_and_dates() {
        let conversations = parse_export(CLAUDE, ImportFormat::Auto).expect("import");
        let conversation = &conversations[0];
        assert_eq!(conversation.source, "claude");
        assert_eq!(conversation.messages.len(), 2);
        assert_eq!(conversation.messages[0].role, "user");
        assert_eq!(conversation.messages[1].content, "Voici le résumé.");
        assert_eq!(conversation.created_at, 1_714_554_000_000);
        assert_eq!(conversation.updated_at, 1_714_555_800_000);
    }

    #[test]
    fn glm_import_keeps_chronology_and_drops_system() {
        let conversations = parse_export(GLM, ImportFormat::Glm).expect("import");
        let conversation = &conversations[0];
        assert_eq!(conversation.messages.len(), 2);
        assert_eq!(conversation.messages[0].content, "Une idée ?");
        assert_eq!(conversation.source_id, "s-glm-1");
    }

    #[test]
    fn explicit_format_wins_over_detection() {
        let error = parse_export(GLM, ImportFormat::ChatGpt).expect_err("format incompatible");
        assert!(matches!(error, ImportError::Empty(_)));
    }

    #[test]
    fn iso_dates_accept_offsets_and_fractions() {
        assert_eq!(
            parse_iso8601_ms("2024-05-01T09:00:00.500Z"),
            Some(1_714_554_000_500)
        );
        assert_eq!(
            parse_iso8601_ms("2024-05-01T11:00:00+02:00"),
            Some(1_714_554_000_000)
        );
        assert_eq!(parse_iso8601_ms("pas une date"), None);
    }

    #[test]
    fn fingerprint_is_stable_and_changes_with_content() {
        let messages = vec![ImportedMessage {
            role: "user".into(),
            content: "bonjour".into(),
            created_at: None,
        }];
        let first = fingerprint("glm", "id", "titre", &messages);
        assert_eq!(first, fingerprint("glm", "id", "titre", &messages));
        let mut changed = messages.clone();
        changed[0].content = "salut".into();
        assert_ne!(first, fingerprint("glm", "id", "titre", &changed));
    }
}
