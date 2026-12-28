//! Archive complète d'une conversation (`.zip`) : transcript Markdown, JSON
//! structuré (messages, raisonnement, appels d'outils, pièces jointes) et
//! fichiers joints. L'import restaure la conversation et ses pièces jointes
//! dans la session, avec détection des doublons.

use std::io::{Read, Write};
use std::path::Path;

use glm_memory::{
    fingerprint, ArchiveConversationInput, ArchiveMessageInput, ArchiveToolCallInput, Db,
    ImportedMessage, MessageSkill, ToolCallRecord,
};
use serde::{Deserialize, Serialize};
use tauri::State;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

use crate::state::AppState;

pub const ARCHIVE_FORMAT: &str = "glm-desktop-archive";
pub const ARCHIVE_VERSION: u32 = 1;
const MAX_ARCHIVE_BYTES: u64 = 256 * 1024 * 1024;
const MAX_MANIFEST_BYTES: u64 = 64 * 1024 * 1024;
const MAX_ATTACHMENT_BYTES: u64 = 64 * 1024 * 1024;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveSessionMeta {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub bot_id: Option<String>,
    pub created_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveToolCall {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub arguments: String,
    #[serde(default)]
    pub result: String,
    #[serde(default = "default_status")]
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
    pub created_at: i64,
}

fn default_status() -> String {
    "done".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveMessage {
    #[serde(default)]
    pub id: String,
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
    pub skills: Vec<MessageSkill>,
    #[serde(default)]
    pub tool_calls: Vec<ArchiveToolCall>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveAttachment {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default = "default_kind")]
    pub kind: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub chars: u64,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub archive_path: Option<String>,
    #[serde(default)]
    pub text: String,
}

fn default_kind() -> String {
    "unknown".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveManifest {
    pub format: String,
    pub version: u32,
    #[serde(default)]
    pub app_version: String,
    #[serde(default)]
    pub exported_at: i64,
    pub session: ArchiveSessionMeta,
    #[serde(default)]
    pub messages: Vec<ArchiveMessage>,
    #[serde(default)]
    pub attachments: Vec<ArchiveAttachment>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchivePreview {
    pub file: String,
    pub format: String,
    pub title: String,
    pub source_id: String,
    pub message_count: usize,
    pub attachment_count: usize,
    pub tool_call_count: usize,
    pub duplicate: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub excerpt: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveImportResult {
    pub imported: bool,
    pub skipped: bool,
    pub session_id: Option<String>,
    pub messages: usize,
    pub attachments: usize,
    pub tool_calls: usize,
}

fn safe_name(raw: &str, fallback: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '-' | '_') {
                character
            } else {
                '_'
            }
        })
        .collect();
    let cleaned = cleaned.trim_matches('.').trim_matches('_');
    if cleaned.is_empty() {
        fallback.to_string()
    } else {
        cleaned.chars().take(120).collect()
    }
}

fn archive_fingerprint(manifest: &ArchiveManifest) -> String {
    let messages: Vec<ImportedMessage> = manifest
        .messages
        .iter()
        .map(|message| ImportedMessage {
            role: message.role.clone(),
            content: message.content.clone(),
            created_at: Some(message.created_at),
        })
        .collect();
    fingerprint(
        "glm-archive",
        &manifest.session.id,
        manifest.session.title.trim(),
        &messages,
    )
}

fn archive_input(manifest: &ArchiveManifest) -> ArchiveConversationInput {
    ArchiveConversationInput {
        source_id: if manifest.session.id.trim().is_empty() {
            archive_fingerprint(manifest)
        } else {
            manifest.session.id.clone()
        },
        title: manifest.session.title.clone(),
        model: manifest.session.model.clone(),
        bot_id: manifest.session.bot_id.clone(),
        created_at: manifest.session.created_at,
        updated_at: manifest.session.updated_at,
        fingerprint: archive_fingerprint(manifest),
        messages: manifest
            .messages
            .iter()
            .map(|message| ArchiveMessageInput {
                role: message.role.clone(),
                content: message.content.clone(),
                reasoning: message.reasoning.clone(),
                model: message.model.clone(),
                tokens_in: message.tokens_in,
                tokens_out: message.tokens_out,
                provider_id: message.provider_id.clone(),
                cost_usd: message.cost_usd,
                created_at: message.created_at,
                seq: message.seq,
                skills: message.skills.clone(),
                tool_calls: message
                    .tool_calls
                    .iter()
                    .map(|call| ArchiveToolCallInput {
                        name: call.name.clone(),
                        arguments: call.arguments.clone(),
                        result: call.result.clone(),
                        status: call.status.clone(),
                        duration_ms: call.duration_ms,
                        auto_approved: call.auto_approved,
                        security: call.security.clone(),
                        error_class: call.error_class.clone(),
                        injection_severity: call.injection_severity,
                        injection_excerpt: call.injection_excerpt.clone(),
                        created_at: Some(call.created_at),
                    })
                    .collect(),
            })
            .collect(),
    }
}

fn render_transcript(manifest: &ArchiveManifest) -> String {
    let model = manifest.session.model.as_deref().unwrap_or("local");
    let mut output = format!(
        "# {}\n\n_Exporté depuis GLM Desktop le {} — modèle {}_\n\n",
        manifest.session.title,
        chrono::Local::now().format("%Y-%m-%d %H:%M"),
        model
    );
    for message in &manifest.messages {
        if message.content.trim().is_empty() && message.tool_calls.is_empty() {
            continue;
        }
        let author = if message.role == "user" {
            "Vous"
        } else {
            "GLM"
        };
        output.push_str(&format!("## {author}\n\n{}\n\n", message.content.trim()));
        if let Some(reasoning) = message.reasoning.as_deref() {
            if !reasoning.trim().is_empty() {
                output.push_str(&format!(
                    "<details><summary>Raisonnement</summary>\n\n{}\n\n</details>\n\n",
                    reasoning.trim()
                ));
            }
        }
        if !message.tool_calls.is_empty() {
            output.push_str("<details><summary>Appels d'outils</summary>\n\n");
            for call in &message.tool_calls {
                output.push_str(&format!(
                    "- **{}** ({}) : `{}`\n",
                    call.name,
                    call.status,
                    call.arguments
                        .replace('`', "'")
                        .chars()
                        .take(240)
                        .collect::<String>()
                ));
            }
            output.push_str("\n</details>\n\n");
        }
        output.push_str("---\n\n");
    }
    output
}

fn tool_call_to_archive(call: &ToolCallRecord) -> ArchiveToolCall {
    ArchiveToolCall {
        id: call.id.clone(),
        name: call.name.clone(),
        arguments: call.arguments.clone(),
        result: call.result.clone(),
        status: call.status.clone(),
        duration_ms: call.duration_ms,
        auto_approved: call.auto_approved,
        security: call.security.clone(),
        error_class: call.error_class.clone(),
        injection_severity: call.injection_severity,
        injection_excerpt: call.injection_excerpt.clone(),
        created_at: call.created_at,
    }
}

fn build_manifest(db: &Db, session_id: &str) -> Result<ArchiveManifest, String> {
    let session = db.require_session(session_id).map_err(|e| e.to_string())?;
    let messages = db.list_messages(session_id).map_err(|e| e.to_string())?;
    let tool_calls = db.list_tool_calls(session_id).map_err(|e| e.to_string())?;
    let attachments = db.list_attachments(session_id).map_err(|e| e.to_string())?;
    let archive_messages = messages
        .into_iter()
        .map(|message| {
            let calls: Vec<ArchiveToolCall> = tool_calls
                .iter()
                .filter(|call| call.message_id == message.id)
                .map(tool_call_to_archive)
                .collect();
            ArchiveMessage {
                id: message.id,
                role: message.role,
                content: message.content,
                reasoning: message.reasoning,
                model: message.model,
                tokens_in: message.tokens_in,
                tokens_out: message.tokens_out,
                provider_id: message.provider_id,
                cost_usd: message.cost_usd,
                created_at: message.created_at,
                seq: message.seq,
                skills: message.skills,
                tool_calls: calls,
            }
        })
        .collect();
    let mut archive_attachments = Vec::with_capacity(attachments.len());
    for (index, attachment) in attachments.into_iter().enumerate() {
        let text = db.attachment_text(&attachment.id).unwrap_or_default();
        let source = Path::new(&attachment.path);
        let available = source.is_file()
            && std::fs::metadata(source)
                .map(|meta| meta.len() <= MAX_ATTACHMENT_BYTES)
                .unwrap_or(false);
        let archive_path = if available {
            Some(format!(
                "attachments/{:03}-{}",
                index + 1,
                safe_name(&attachment.name, "piece-jointe")
            ))
        } else {
            None
        };
        archive_attachments.push(ArchiveAttachment {
            id: attachment.id,
            name: attachment.name,
            kind: attachment.kind,
            size: attachment.size,
            chars: attachment.chars,
            created_at: attachment.created_at,
            archive_path,
            text,
        });
    }
    Ok(ArchiveManifest {
        format: ARCHIVE_FORMAT.to_string(),
        version: ARCHIVE_VERSION,
        app_version: glm_core::APP_VERSION.to_string(),
        exported_at: glm_memory::now_ms(),
        session: ArchiveSessionMeta {
            id: session.id,
            title: session.title,
            model: session.model,
            bot_id: Some(session.bot_id),
            created_at: session.created_at,
            updated_at: session.updated_at,
        },
        messages: archive_messages,
        attachments: archive_attachments,
    })
}

/// Exporte une conversation complète dans une archive ZIP.
pub fn export_archive(db: &Db, session_id: &str, path: &str) -> Result<String, String> {
    let manifest = build_manifest(db, session_id)?;
    let target = Path::new(path.trim());
    if target.as_os_str().is_empty() {
        return Err("Chemin d'export vide.".into());
    }
    if let Some(parent) = target.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)
                .map_err(|error| format!("Dossier d'export : {error}"))?;
        }
    }
    let temporary = target.with_extension("zip.part");
    let result = (|| -> Result<(), String> {
        let file = std::fs::File::create(&temporary).map_err(|error| error.to_string())?;
        let mut writer = ZipWriter::new(file);
        let options =
            SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        let manifest_json =
            serde_json::to_vec_pretty(&manifest).map_err(|error| error.to_string())?;
        writer
            .start_file("manifest.json", options)
            .map_err(|error| error.to_string())?;
        writer
            .write_all(&manifest_json)
            .map_err(|error| error.to_string())?;
        writer
            .start_file("transcript.md", options)
            .map_err(|error| error.to_string())?;
        writer
            .write_all(render_transcript(&manifest).as_bytes())
            .map_err(|error| error.to_string())?;
        for attachment in &manifest.attachments {
            let Some(archive_path) = attachment.archive_path.as_deref() else {
                continue;
            };
            let Ok(bytes) = std::fs::read(attachment_original_path(
                db,
                &manifest.session.id,
                attachment,
            )) else {
                continue;
            };
            writer
                .start_file(archive_path, options)
                .map_err(|error| error.to_string())?;
            writer
                .write_all(&bytes)
                .map_err(|error| error.to_string())?;
        }
        writer.finish().map_err(|error| error.to_string())?;
        Ok(())
    })();
    if let Err(error) = result {
        let _ = std::fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = std::fs::rename(&temporary, target) {
        let _ = std::fs::remove_file(&temporary);
        return Err(format!("Écriture de l'archive impossible : {error}"));
    }
    Ok(target.to_string_lossy().into_owned())
}

fn attachment_original_path(db: &Db, session_id: &str, wanted: &ArchiveAttachment) -> String {
    db.list_attachments(session_id)
        .unwrap_or_default()
        .into_iter()
        .find(|entry| entry.name == wanted.name && entry.created_at == wanted.created_at)
        .map(|entry| entry.path)
        .or_else(|| {
            db.list_attachments(session_id)
                .unwrap_or_default()
                .into_iter()
                .find(|entry| entry.name == wanted.name)
                .map(|entry| entry.path)
        })
        .unwrap_or_default()
}

fn read_manifest(path: &Path) -> Result<ArchiveManifest, String> {
    if !path.is_file() {
        return Err(format!("Fichier introuvable : {}", path.display()));
    }
    let metadata =
        std::fs::metadata(path).map_err(|error| format!("Fichier inaccessible : {error}"))?;
    if metadata.len() > MAX_ARCHIVE_BYTES {
        return Err(format!(
            "Archive trop volumineuse ({} Mio maximum).",
            MAX_ARCHIVE_BYTES / 1024 / 1024
        ));
    }
    let file = std::fs::File::open(path).map_err(|error| format!("Archive illisible : {error}"))?;
    let mut archive =
        ZipArchive::new(file).map_err(|error| format!("Archive ZIP invalide : {error}"))?;
    if archive.len() > 2_000 {
        return Err("Archive refusée : trop d'entrées.".into());
    }
    let mut entry = archive
        .by_name("manifest.json")
        .map_err(|_| "Archive invalide : manifest.json absent.".to_string())?;
    if entry.size() > MAX_MANIFEST_BYTES {
        return Err("Manifeste d'archive trop volumineux.".into());
    }
    let mut raw = String::new();
    entry
        .read_to_string(&mut raw)
        .map_err(|error| format!("Manifeste illisible : {error}"))?;
    let manifest: ArchiveManifest = serde_json::from_str(&raw)
        .map_err(|error| format!("Manifeste d'archive invalide : {error}"))?;
    if manifest.format != ARCHIVE_FORMAT {
        return Err(format!(
            "Format d'archive inconnu : {} (attendu : {ARCHIVE_FORMAT}).",
            manifest.format
        ));
    }
    if manifest.version > ARCHIVE_VERSION {
        return Err(format!(
            "Archive créée par une version plus récente (v{}).",
            manifest.version
        ));
    }
    if manifest.session.title.trim().is_empty() {
        return Err("Archive invalide : titre de session absent.".into());
    }
    Ok(manifest)
}

pub fn preview_archive(db: &Db, path: &str) -> Result<ArchivePreview, String> {
    let manifest = read_manifest(Path::new(path.trim()))?;
    let input = archive_input(&manifest);
    let duplicate = db
        .archive_exists(&input.source_id, &input.fingerprint)
        .map_err(|error| error.to_string())?;
    let excerpt = manifest
        .messages
        .iter()
        .find(|message| message.role == "user")
        .or_else(|| manifest.messages.first())
        .map(|message| {
            message
                .content
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
                .chars()
                .take(140)
                .collect()
        })
        .unwrap_or_default();
    let tool_call_count = manifest
        .messages
        .iter()
        .map(|message| message.tool_calls.len())
        .sum();
    Ok(ArchivePreview {
        file: path.to_string(),
        format: format!("archive v{}", manifest.version),
        title: manifest.session.title.clone(),
        source_id: input.source_id,
        message_count: manifest.messages.len(),
        attachment_count: manifest.attachments.len(),
        tool_call_count,
        duplicate,
        created_at: manifest.session.created_at,
        updated_at: manifest.session.updated_at,
        excerpt,
    })
}

pub fn import_archive(
    db: &Db,
    path: &str,
    allow_duplicate: bool,
) -> Result<ArchiveImportResult, String> {
    import_archive_into(
        db,
        path,
        allow_duplicate,
        &glm_core::data_dir().join("attachments").join("imported"),
    )
}

fn import_archive_into(
    db: &Db,
    path: &str,
    allow_duplicate: bool,
    attachments_dir: &Path,
) -> Result<ArchiveImportResult, String> {
    let manifest = read_manifest(Path::new(path.trim()))?;
    let input = archive_input(&manifest);
    let tool_calls: usize = input
        .messages
        .iter()
        .map(|message| message.tool_calls.len())
        .sum();
    let Some(session_id) = db
        .import_archive(&input, allow_duplicate)
        .map_err(|error| error.to_string())?
    else {
        return Ok(ArchiveImportResult {
            imported: false,
            skipped: true,
            session_id: None,
            messages: 0,
            attachments: 0,
            tool_calls: 0,
        });
    };

    let mut restored_attachments = 0usize;
    if !manifest.attachments.is_empty() {
        std::fs::create_dir_all(attachments_dir)
            .map_err(|error| format!("Dossier des pièces jointes : {error}"))?;
    }
    let archive_file =
        std::fs::File::open(path.trim()).map_err(|error| format!("Archive illisible : {error}"))?;
    let mut archive =
        ZipArchive::new(archive_file).map_err(|error| format!("Archive ZIP invalide : {error}"))?;
    for attachment in &manifest.attachments {
        let name = attachment.name.trim();
        if name.is_empty() {
            continue;
        }
        if let Some(archive_path) = attachment.archive_path.as_deref() {
            let mut entry = archive
                .by_name(archive_path)
                .map_err(|_| format!("Pièce jointe absente de l'archive : {archive_path}"))?;
            if entry.size() > MAX_ATTACHMENT_BYTES {
                return Err(format!("Pièce jointe trop volumineuse : {name}"));
            }
            let mut bytes = Vec::new();
            entry
                .read_to_end(&mut bytes)
                .map_err(|error| format!("Lecture de la pièce jointe : {error}"))?;
            let target_name = format!(
                "{}-{}",
                uuid::Uuid::new_v4(),
                safe_name(name, "piece-jointe")
            );
            let target = attachments_dir.join(target_name);
            std::fs::write(&target, &bytes)
                .map_err(|error| format!("Restauration de la pièce jointe : {error}"))?;
            let size = bytes.len() as u64;
            db.add_attachment(
                &session_id,
                name,
                &target.to_string_lossy(),
                &attachment.kind,
                size,
                &attachment.text,
            )
        } else {
            db.add_attachment(
                &session_id,
                name,
                "",
                &attachment.kind,
                attachment.size,
                &attachment.text,
            )
        }
        .map_err(|error| error.to_string())?;
        restored_attachments += 1;
    }

    Ok(ArchiveImportResult {
        imported: true,
        skipped: false,
        session_id: Some(session_id),
        messages: manifest.messages.len(),
        attachments: restored_attachments,
        tool_calls,
    })
}

#[tauri::command(async)]
pub fn conversation_archive_preview(
    state: State<'_, AppState>,
    path: String,
) -> Result<ArchivePreview, String> {
    preview_archive(&state.db, &path)
}

#[tauri::command(async)]
pub fn conversation_archive_import(
    state: State<'_, AppState>,
    path: String,
    allow_duplicate: Option<bool>,
) -> Result<ArchiveImportResult, String> {
    import_archive(&state.db, &path, allow_duplicate.unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::NewMessage;

    fn make_message<'a>(
        session_id: &'a str,
        role: &'a str,
        content: &'a str,
        reasoning: Option<&'a str>,
    ) -> NewMessage<'a> {
        NewMessage {
            session_id,
            role,
            content,
            reasoning,
            model: None,
        }
    }

    #[test]
    fn archive_roundtrip_restores_messages_tools_attachments_and_detects_duplicate() {
        let directory = tempfile::tempdir().expect("tempdir");
        let db = Db::open(directory.path().join("source.db")).expect("db");
        let session = db
            .create_session("Archive test", Some("glm-4"), "glm")
            .expect("session");
        db.append_message(make_message(&session.id, "user", "Bonjour", None))
            .expect("user");
        let assistant = db
            .append_message(make_message(
                &session.id,
                "assistant",
                "Voici",
                Some("Réflexion"),
            ))
            .expect("assistant");
        db.add_tool_call(
            &assistant.id,
            "read_file",
            "{\"path\":\"a.txt\"}",
            "contenu",
            "done",
            Some(12),
            false,
            None,
            None,
            None,
            None,
        )
        .expect("tool");
        let source_file = directory.path().join("note.txt");
        std::fs::write(&source_file, "Contenu joint").expect("fichier");
        db.add_attachment(
            &session.id,
            "note.txt",
            &source_file.to_string_lossy(),
            "text",
            12,
            "Contenu joint",
        )
        .expect("attachment");

        let archive_path = directory.path().join("export.zip");
        let written =
            export_archive(&db, &session.id, &archive_path.to_string_lossy()).expect("export");
        assert!(Path::new(&written).is_file());

        let preview = preview_archive(&db, &written).expect("preview");
        assert_eq!(preview.title, "Archive test");
        assert_eq!(preview.message_count, 2);
        assert_eq!(preview.tool_call_count, 1);
        assert_eq!(preview.attachment_count, 1);
        assert!(!preview.duplicate);

        let imported_dir = directory.path().join("imported-attachments");
        let result = import_archive_into(&db, &written, false, &imported_dir).expect("import");
        assert!(result.imported);
        assert_eq!(result.messages, 2);
        assert_eq!(result.tool_calls, 1);
        assert_eq!(result.attachments, 1);
        let new_session = result.session_id.expect("session");
        let messages = db.list_messages(&new_session).expect("messages");
        assert_eq!(messages[0].content, "Bonjour");
        assert_eq!(messages[1].reasoning.as_deref(), Some("Réflexion"));
        let calls = db.list_tool_calls(&new_session).expect("calls");
        assert_eq!(calls[0].name, "read_file");
        let attachments = db.list_attachments(&new_session).expect("attachments");
        assert_eq!(attachments[0].name, "note.txt");
        assert!(Path::new(&attachments[0].path).is_file());

        let preview = preview_archive(&db, &written).expect("preview 2");
        assert!(preview.duplicate);
        let skipped = import_archive(&db, &written, false).expect("skip");
        assert!(skipped.skipped);
        let forced = import_archive(&db, &written, true).expect("force");
        assert!(forced.imported);
    }
}
