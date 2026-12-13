//! `glm conversations import|list` : import ChatGPT, Claude et GLM Desktop.

use std::path::PathBuf;
use std::process::ExitCode;

use chrono::{Local, TimeZone};
use glm_memory::{Db, ImportFormat, ImportPreview, ImportReport};
use serde_json::json;

use crate::args::{take_value, unknown, Global};
use crate::provider::open_db;

const MAX_IMPORT_BYTES: u64 = 50 * 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportArgs {
    pub file: PathBuf,
    pub format: ImportFormat,
    pub dry_run: bool,
    pub json: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationsCommand {
    Import(ImportArgs),
    List { json: bool },
}

pub fn parse_conversations(args: &[String]) -> Result<ConversationsCommand, String> {
    let Some(command) = args.first() else {
        return Err("Commande manquante : glm conversations import|list".into());
    };
    match command.as_str() {
        "help" | "--help" | "-h" => Err("help".into()),
        "import" => {
            let mut file: Option<PathBuf> = None;
            let mut format = ImportFormat::Auto;
            let mut dry_run = false;
            let mut json = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--format" | "-f" => {
                        let value = take_value(args, &mut index, "--format")?;
                        format = ImportFormat::parse(&value).ok_or_else(|| {
                            format!("Format inconnu : {value} (auto, chatgpt, claude, glm)")
                        })?;
                    }
                    "--dry-run" => {
                        dry_run = true;
                        index += 1;
                    }
                    "--json" => {
                        json = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => return Err(unknown(other)),
                    other => {
                        if file.is_some() {
                            return Err(format!("Fichier en trop : {other}"));
                        }
                        file = Some(PathBuf::from(other));
                        index += 1;
                    }
                }
            }
            let file = file.ok_or_else(|| {
                "Fichier manquant : glm conversations import <fichier>".to_string()
            })?;
            Ok(ConversationsCommand::Import(ImportArgs {
                file,
                format,
                dry_run,
                json,
            }))
        }
        "list" => {
            let mut json = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--json" => {
                        json = true;
                        index += 1;
                    }
                    other => return Err(unknown(other)),
                }
            }
            Ok(ConversationsCommand::List { json })
        }
        other => Err(format!(
            "Commande inconnue : {other}\nUtilisez `glm help` pour l'aide."
        )),
    }
}

/// Aperçu et rapport d'un import (séparé de l'affichage pour les tests).
pub struct ImportOutcome {
    pub preview: Vec<ImportPreview>,
    pub report: Option<ImportReport>,
    pub format: String,
    pub file: String,
}

pub fn import_file(db: &Db, args: &ImportArgs) -> Result<ImportOutcome, String> {
    let metadata = std::fs::metadata(&args.file)
        .map_err(|error| format!("Fichier introuvable : {} ({error})", args.file.display()))?;
    if metadata.len() > MAX_IMPORT_BYTES {
        return Err(format!(
            "Fichier trop volumineux ({} Mio maximum).",
            MAX_IMPORT_BYTES / 1024 / 1024
        ));
    }
    let text = std::fs::read_to_string(&args.file)
        .map_err(|error| format!("Lecture impossible : {error}"))?;
    let conversations = glm_memory::parse_export(&text, args.format)
        .map_err(|error| format!("Import impossible : {error}"))?;
    let preview = db
        .import_preview(&conversations)
        .map_err(|error| format!("Aperçu impossible : {error}"))?;
    let format = preview
        .first()
        .map(|item| item.source.clone())
        .unwrap_or_else(|| args.format.as_str().to_string());
    let report = if args.dry_run {
        None
    } else {
        Some(
            db.import_conversations(&conversations)
                .map_err(|error| format!("Import impossible : {error}"))?,
        )
    };
    Ok(ImportOutcome {
        preview,
        report,
        format,
        file: args.file.to_string_lossy().into_owned(),
    })
}

fn format_date(ms: i64) -> String {
    if ms <= 0 {
        return "date inconnue".into();
    }
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|date| date.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "date inconnue".into())
}

pub fn run(global: &Global, args: &[String]) -> ExitCode {
    let command = match parse_conversations(args) {
        Ok(command) => command,
        Err(error) if error == "help" => {
            println!(
                "Usage :\n  glm conversations import <fichier> [--format auto|chatgpt|claude|glm] [--dry-run] [--json]\n  glm conversations list [--json]"
            );
            return ExitCode::SUCCESS;
        }
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    let db = match open_db(global) {
        Ok(db) => db,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    match command {
        ConversationsCommand::Import(args) => {
            let outcome = match import_file(&db, &args) {
                Ok(outcome) => outcome,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            if args.json {
                let payload = json!({
                    "file": outcome.file,
                    "format": outcome.format,
                    "dryRun": args.dry_run,
                    "preview": outcome.preview,
                    "report": outcome.report,
                });
                println!(
                    "{}",
                    serde_json::to_string_pretty(&payload).unwrap_or_default()
                );
                return ExitCode::SUCCESS;
            }
            println!(
                "Aperçu de {} conversation(s) — format {} :",
                outcome.preview.len(),
                outcome.format
            );
            for item in &outcome.preview {
                println!(
                    "  {} {} · {} message(s) · {}",
                    if item.duplicate {
                        "[doublon]"
                    } else {
                        "[nouveau]"
                    },
                    format_date(item.created_at),
                    item.message_count,
                    item.title
                );
                if !item.excerpt.is_empty() {
                    println!("      « {} »", item.excerpt);
                }
            }
            match &outcome.report {
                None => {
                    println!("\nMode aperçu : rien n'a été importé.");
                    ExitCode::SUCCESS
                }
                Some(report) => {
                    println!(
                        "\n{} conversation(s) importée(s), {} ignorée(s), {} message(s).",
                        report.imported, report.skipped, report.messages
                    );
                    ExitCode::SUCCESS
                }
            }
        }
        ConversationsCommand::List { json } => {
            let sessions = match db.list_sessions() {
                Ok(sessions) => sessions,
                Err(error) => {
                    eprintln!("Sessions : {error}");
                    return ExitCode::FAILURE;
                }
            };
            let mut rows = Vec::new();
            for session in sessions {
                let count = db
                    .list_messages(&session.id)
                    .map(|messages| messages.len())
                    .unwrap_or(0);
                rows.push((session, count));
            }
            if json {
                let entries: Vec<serde_json::Value> = rows
                    .iter()
                    .map(|(session, count)| {
                        json!({
                            "id": session.id,
                            "title": session.title,
                            "messageCount": count,
                            "createdAt": session.created_at,
                            "updatedAt": session.updated_at,
                        })
                    })
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "sessions": entries }))
                        .unwrap_or_default()
                );
            } else {
                println!("{} conversation(s) :", rows.len());
                for (session, count) in rows {
                    println!(
                        "  {} · {} message(s) · {} · {}",
                        format_date(session.updated_at),
                        count,
                        session.id,
                        session.title
                    );
                }
            }
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::ImportFormat;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    const CHATGPT: &str = r#"[{
      "id": "conv-cli-1",
      "title": "Import CLI",
      "create_time": 1714550400.0,
      "update_time": 1714550401.0,
      "current_node": "a",
      "mapping": {
        "u": {"id": "u", "parent": null, "children": ["a"], "message": {
          "author": {"role": "user"}, "content": {"content_type": "text", "parts": ["Bonjour"]},
          "create_time": 1714550400.0}},
        "a": {"id": "a", "parent": "u", "children": [], "message": {
          "author": {"role": "assistant"}, "content": {"content_type": "text", "parts": ["Salut"]},
          "create_time": 1714550401.0}}
      }
    }]"#;

    #[test]
    fn parses_import_arguments() {
        let command = parse_conversations(&args(&[
            "import",
            "/tmp/export.json",
            "--format",
            "claude",
            "--dry-run",
            "--json",
        ]))
        .expect("analyse");
        match command {
            ConversationsCommand::Import(parsed) => {
                assert_eq!(parsed.file, PathBuf::from("/tmp/export.json"));
                assert_eq!(parsed.format, ImportFormat::Claude);
                assert!(parsed.dry_run);
                assert!(parsed.json);
            }
            other => panic!("commande inattendue : {other:?}"),
        }
    }

    #[test]
    fn rejects_invalid_conversation_commands() {
        assert!(parse_conversations(&[]).is_err());
        assert!(parse_conversations(&args(&["import"])).is_err());
        assert!(parse_conversations(&args(&["import", "a", "--format", "x"])).is_err());
        assert!(parse_conversations(&args(&["list", "--port", "1"])).is_err());
        assert_eq!(
            parse_conversations(&args(&["help"])).expect_err("aide"),
            "help"
        );
    }

    #[test]
    fn imports_into_a_temporary_database_and_dedupes() {
        let directory = tempfile::tempdir().expect("répertoire");
        let file = directory.path().join("conversations.json");
        std::fs::write(&file, CHATGPT).expect("écriture");
        let db = Db::open(directory.path().join("glm.db")).expect("base");
        let parsed = ImportArgs {
            file: file.clone(),
            format: ImportFormat::Auto,
            dry_run: true,
            json: false,
        };
        let preview = import_file(&db, &parsed).expect("aperçu");
        assert_eq!(preview.preview.len(), 1);
        assert!(!preview.preview[0].duplicate);
        assert!(preview.report.is_none());
        assert_eq!(
            db.list_sessions().expect("sessions").len(),
            0,
            "un aperçu ne doit rien écrire"
        );

        let parsed = ImportArgs {
            file,
            format: ImportFormat::Auto,
            dry_run: false,
            json: false,
        };
        let outcome = import_file(&db, &parsed).expect("import");
        let report = outcome.report.expect("rapport");
        assert_eq!(report.imported, 1);
        assert_eq!(report.messages, 2);
        let sessions = db.list_sessions().expect("sessions");
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].title, "Import CLI");
        let messages = db.list_messages(&sessions[0].id).expect("messages");
        assert_eq!(messages[0].content, "Bonjour");

        let second = import_file(&db, &parsed).expect("second import");
        let report = second.report.expect("rapport");
        assert_eq!(report.imported, 0);
        assert_eq!(report.skipped, 1);
    }

    #[test]
    fn rejects_missing_and_oversized_files() {
        let directory = tempfile::tempdir().expect("répertoire");
        let db = Db::open(directory.path().join("glm.db")).expect("base");
        let missing = ImportArgs {
            file: directory.path().join("absent.json"),
            format: ImportFormat::Auto,
            dry_run: true,
            json: false,
        };
        assert!(import_file(&db, &missing).is_err());
    }
}
