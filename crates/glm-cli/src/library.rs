//! `glm automations` et `glm prompts` : lecture et usage réels de la base.

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;

use chrono::{Local, TimeZone};
use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, Usage};
use glm_memory::{Automation, Db};
use serde_json::json;
use tokio_util::sync::CancellationToken;

use crate::args::{take_value, unknown, Global};
use crate::provider::{open_db, resolve_target};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationCommand {
    List { json: bool },
    Run { id: String, json: bool },
}

pub fn parse_automations(args: &[String]) -> Result<AutomationCommand, String> {
    let Some(command) = args.first() else {
        return Err("Commande manquante : glm automations list|run".into());
    };
    match command.as_str() {
        "help" | "--help" | "-h" => Err("help".into()),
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
            Ok(AutomationCommand::List { json })
        }
        "run" => {
            let mut id: Option<String> = None;
            let mut json = false;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--json" => {
                        json = true;
                        index += 1;
                    }
                    other if other.starts_with('-') => return Err(unknown(other)),
                    other => {
                        if id.is_some() {
                            return Err(format!("Automatisation en trop : {other}"));
                        }
                        id = Some(other.to_string());
                        index += 1;
                    }
                }
            }
            let id = id
                .ok_or_else(|| "Automatisation manquante : glm automations run <id>".to_string())?;
            Ok(AutomationCommand::Run { id, json })
        }
        other => Err(format!(
            "Commande inconnue : {other}\nUtilisez `glm help` pour l'aide."
        )),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PromptCommand {
    List { json: bool },
    Export { output: Option<PathBuf> },
}

pub fn parse_prompts(args: &[String]) -> Result<PromptCommand, String> {
    let Some(command) = args.first() else {
        return Err("Commande manquante : glm prompts list|export".into());
    };
    match command.as_str() {
        "help" | "--help" | "-h" => Err("help".into()),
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
            Ok(PromptCommand::List { json })
        }
        "export" => {
            let mut output = None;
            let mut index = 1;
            while index < args.len() {
                match args[index].as_str() {
                    "--output" | "-o" => {
                        output = Some(PathBuf::from(take_value(args, &mut index, "--output")?))
                    }
                    other => return Err(unknown(other)),
                }
            }
            Ok(PromptCommand::Export { output })
        }
        other => Err(format!(
            "Commande inconnue : {other}\nUtilisez `glm help` pour l'aide."
        )),
    }
}

fn format_date(ms: Option<i64>) -> String {
    let Some(ms) = ms.filter(|value| *value > 0) else {
        return "jamais".into();
    };
    Local
        .timestamp_millis_opt(ms)
        .single()
        .map(|date| date.format("%Y-%m-%d %H:%M").to_string())
        .unwrap_or_else(|| "date inconnue".into())
}

pub fn run_automations(global: &Global, args: &[String]) -> ExitCode {
    let command = match parse_automations(args) {
        Ok(command) => command,
        Err(error) if error == "help" => {
            println!(
                "Usage :\n  glm automations list [--json]\n  glm automations run <id> [--json]\n\n\
                 `run` exécute le prompt avec le modèle du profil (ou le modèle actif) ;\n\
                 les outils ne sont pas exposés en mode headless."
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
        AutomationCommand::List { json } => {
            let automations = match db.list_automations() {
                Ok(automations) => automations,
                Err(error) => {
                    eprintln!("Automatisations : {error}");
                    return ExitCode::FAILURE;
                }
            };
            let mut rows = Vec::new();
            for automation in automations {
                let last = db
                    .list_automation_runs(Some(&automation.id), 1)
                    .ok()
                    .and_then(|runs| runs.into_iter().next());
                rows.push((automation, last));
            }
            if json {
                let entries: Vec<serde_json::Value> = rows
                    .iter()
                    .map(|(automation, last)| json!({ "automation": automation, "lastRun": last }))
                    .collect();
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "automations": entries }))
                        .unwrap_or_default()
                );
            } else {
                println!("{} automatisation(s) :", rows.len());
                for (automation, last) in rows {
                    println!(
                        "  {} · {} · {} · {} · prochaine {} · dernière {}",
                        automation.id,
                        automation.name,
                        automation.trigger_kind,
                        if automation.enabled {
                            "active"
                        } else {
                            "en pause"
                        },
                        format_date(automation.next_run_at),
                        last.as_ref()
                            .map(|run| format!(
                                "{} ({})",
                                run.status,
                                format_date(Some(run.created_at))
                            ))
                            .unwrap_or_else(|| "aucune".into())
                    );
                }
            }
            ExitCode::SUCCESS
        }
        AutomationCommand::Run { id, json } => {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    eprintln!("Runtime tokio : {error}");
                    return ExitCode::FAILURE;
                }
            };
            runtime.block_on(run_automation(&db, &id, json))
        }
    }
}

async fn run_automation(db: &Db, id: &str, json: bool) -> ExitCode {
    let automation = match db.get_automation(id) {
        Ok(Some(automation)) => automation,
        Ok(None) => {
            eprintln!("Automatisation introuvable : {id}");
            return ExitCode::FAILURE;
        }
        Err(error) => {
            eprintln!("Automatisation : {error}");
            return ExitCode::FAILURE;
        }
    };
    let profile = automation
        .profile_id
        .as_deref()
        .and_then(|profile_id| db.get_subagent_profile(profile_id).ok().flatten());
    let provider_id = profile
        .as_ref()
        .and_then(|profile| profile.provider_id.as_deref());
    let model = profile
        .as_ref()
        .and_then(|profile| profile.model.as_deref());
    let target = match resolve_target(db, model, provider_id).await {
        Ok(target) => target,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    match run_with_provider(
        db,
        &automation,
        profile
            .as_ref()
            .map(|profile| profile.system_prompt.clone()),
        target.client,
        &target.model,
        !json,
    )
    .await
    {
        Ok((run_id, content)) => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({
                        "runId": run_id,
                        "automation": automation.id,
                        "provider": target.provider_id,
                        "model": target.model,
                        "content": content,
                    }))
                    .unwrap_or_default()
                );
            } else {
                println!(
                    "\n— {} · {} · exécution {run_id}",
                    target.provider_name, target.model
                );
            }
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("Échec de l'automatisation : {error}");
            ExitCode::FAILURE
        }
    }
}

/// Exécute et journalise une automatisation avec un provider déjà résolu.
/// Les outils ne sont pas fournis : le mode headless reste en lecture pure.
pub async fn run_with_provider(
    db: &Db,
    automation: &Automation,
    system_prompt: Option<String>,
    client: Arc<dyn Provider>,
    model: &str,
    stream_to_stdout: bool,
) -> Result<(String, String), String> {
    run_with_provider_trigger(
        db,
        automation,
        system_prompt,
        client,
        model,
        stream_to_stdout,
        "manual",
        None,
    )
    .await
}

/// Variante avec origine (`manual`, `api`, `webhook`…) et contexte optionnel
/// injecté avant le prompt de l'automatisation.
#[allow(clippy::too_many_arguments)]
pub async fn run_with_provider_trigger(
    db: &Db,
    automation: &Automation,
    system_prompt: Option<String>,
    client: Arc<dyn Provider>,
    model: &str,
    stream_to_stdout: bool,
    trigger: &str,
    context: Option<&str>,
) -> Result<(String, String), String> {
    let run = db
        .create_automation_run(&automation.id, trigger)
        .map_err(|error| format!("Historique : {error}"))?;
    db.start_automation_run(&run.id, glm_memory::now_ms())
        .map_err(|error| format!("Historique : {error}"))?;
    let system = system_prompt
        .filter(|prompt| !prompt.trim().is_empty())
        .unwrap_or_else(|| glm_core::DEFAULT_SYSTEM_PROMPT.to_string());
    let user_prompt = match context.map(str::trim).filter(|value| !value.is_empty()) {
        Some(context) => format!("{context}\n\n{}", automation.prompt),
        None => automation.prompt.clone(),
    };
    let messages = vec![Message::system(system), Message::user(user_prompt)];
    let cancel = CancellationToken::new();
    let mut receiver = match client.chat(model, messages, Vec::new(), cancel).await {
        Ok(receiver) => receiver,
        Err(error) => {
            let message = error.to_string();
            let _ = db.finish_automation_run(
                &run.id,
                "failed",
                "",
                Some(&message),
                glm_memory::now_ms(),
            );
            return Err(message);
        }
    };
    let mut content = String::new();
    let mut usage = Usage::default();
    let mut failure: Option<String> = None;
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => {
                content.push_str(&delta);
                if stream_to_stdout {
                    print!("{delta}");
                }
            }
            ChatEvent::Done {
                usage: completed, ..
            } => usage = completed,
            ChatEvent::Error { message } => {
                failure = Some(message);
                break;
            }
            ChatEvent::Thinking { .. } | ChatEvent::ToolCall { .. } => {}
        }
    }
    let summary: String = content.chars().take(2_000).collect();
    match failure {
        Some(message) => {
            let _ = db.finish_automation_run(
                &run.id,
                "failed",
                &summary,
                Some(&message),
                glm_memory::now_ms(),
            );
            Err(message)
        }
        None => {
            let note = format!(
                "{summary}\n\n[{usage_eval} tokens générés]",
                usage_eval = usage.eval_tokens
            );
            db.finish_automation_run(&run.id, "done", &note, None, glm_memory::now_ms())
                .map_err(|error| format!("Historique : {error}"))?;
            let _ = db.set_automation_last_run(&automation.id, glm_memory::now_ms());
            if stream_to_stdout {
                println!("\n");
            }
            Ok((run.id, content))
        }
    }
}

pub fn run_prompts(global: &Global, args: &[String]) -> ExitCode {
    let command = match parse_prompts(args) {
        Ok(command) => command,
        Err(error) if error == "help" => {
            println!(
                "Usage :\n  glm prompts list [--json]\n  glm prompts export [--output <fichier>]\n\n\
                 L'export produit le même JSON que l'application (Réglages → Automatisations)."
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
    let prompts = match db.list_prompts() {
        Ok(prompts) => prompts,
        Err(error) => {
            eprintln!("Prompts : {error}");
            return ExitCode::FAILURE;
        }
    };
    match command {
        PromptCommand::List { json } => {
            if json {
                println!(
                    "{}",
                    serde_json::to_string_pretty(&json!({ "prompts": prompts }))
                        .unwrap_or_default()
                );
            } else {
                println!("{} prompt(s) :", prompts.len());
                for prompt in prompts {
                    println!(
                        "  {} · {} · {} · {} · {}",
                        prompt.id,
                        format_date(Some(prompt.updated_at)),
                        if prompt.favorite { "★" } else { "·" },
                        if prompt.category.is_empty() {
                            "sans catégorie"
                        } else {
                            &prompt.category
                        },
                        prompt.title
                    );
                }
            }
            ExitCode::SUCCESS
        }
        PromptCommand::Export { output } => {
            let payload = serde_json::to_string_pretty(&prompts).unwrap_or_default();
            match output {
                Some(path) => {
                    if let Some(parent) = path.parent() {
                        if !parent.as_os_str().is_empty() {
                            if let Err(error) = std::fs::create_dir_all(parent) {
                                eprintln!("Dossier d'export : {error}");
                                return ExitCode::FAILURE;
                            }
                        }
                    }
                    if let Err(error) = std::fs::write(&path, payload) {
                        eprintln!("Écriture impossible : {error}");
                        return ExitCode::FAILURE;
                    }
                    println!(
                        "{} prompt(s) exporté(s) vers {}",
                        prompts.len(),
                        path.to_string_lossy()
                    );
                }
                None => println!("{payload}"),
            }
            ExitCode::SUCCESS
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use async_trait::async_trait;
    use glm_llm::provider::ChatStream;
    use glm_llm::provider::{ModelInfo, Protocol, ProviderHealth};
    use glm_llm::{LlmError, Role, SamplingOptions, ToolDefinition};
    use glm_memory::{AutomationInput, PromptInput};
    use tokio::sync::mpsc::unbounded_channel;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    struct MockProvider;

    #[async_trait]
    impl Provider for MockProvider {
        fn protocol(&self) -> Protocol {
            Protocol::Ollama
        }
        fn base_url(&self) -> String {
            "mock://".into()
        }
        async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
            Ok(vec![ModelInfo::simple("mock")])
        }
        async fn chat_with_options(
            &self,
            _model: &str,
            messages: Vec<Message>,
            _tools: Vec<ToolDefinition>,
            _options: SamplingOptions,
            _cancel: CancellationToken,
        ) -> Result<ChatStream, LlmError> {
            assert!(messages.iter().any(|message| message.role == Role::User));
            let (sender, receiver) = unbounded_channel();
            let _ = sender.send(ChatEvent::Token {
                delta: "Résumé".into(),
            });
            let _ = sender.send(ChatEvent::Token {
                delta: " final.".into(),
            });
            let _ = sender.send(ChatEvent::Done {
                usage: Usage {
                    prompt_tokens: 4,
                    eval_tokens: 2,
                    cached_tokens: 0,
                    cache_creation_tokens: 0,
                },
                stopped: false,
            });
            Ok(receiver)
        }
        async fn test_connection(&self) -> Result<ProviderHealth, LlmError> {
            Ok(ProviderHealth {
                latency_ms: 0,
                version: None,
                models: 1,
            })
        }
    }

    #[test]
    fn parses_automation_and_prompt_commands() {
        assert_eq!(
            parse_automations(&args(&["list", "--json"])).expect("liste"),
            AutomationCommand::List { json: true }
        );
        assert_eq!(
            parse_automations(&args(&["run", "auto-1", "--json"])).expect("exécution"),
            AutomationCommand::Run {
                id: "auto-1".into(),
                json: true
            }
        );
        assert!(parse_automations(&args(&["run"])).is_err());
        assert_eq!(
            parse_prompts(&args(&["export", "--output", "/tmp/p.json"])).expect("export"),
            PromptCommand::Export {
                output: Some(PathBuf::from("/tmp/p.json"))
            }
        );
        assert!(parse_prompts(&args(&["inconnu"])).is_err());
    }

    #[test]
    fn lists_automations_and_exports_prompts_from_a_temporary_database() {
        let directory = tempfile::tempdir().expect("répertoire");
        let db = Db::open(directory.path().join("glm.db")).expect("base");
        db.save_automation(&AutomationInput {
            id: None,
            name: "Veille".into(),
            description: String::new(),
            prompt: "Résume les nouveautés.".into(),
            profile_id: None,
            trigger_kind: "interval".into(),
            trigger_config: serde_json::json!({ "minutes": 60 }),
            enabled: true,
            next_run_at: None,
            action_kind: "prompt".into(),
            action_config: serde_json::json!({}),
        })
        .expect("automatisation");
        db.save_prompt(&PromptInput {
            id: None,
            title: "Revue".into(),
            content: "Relis ceci.".into(),
            tags: vec![],
            category: "development".into(),
            favorite: true,
        })
        .expect("prompt");
        assert_eq!(db.list_automations().expect("liste").len(), 1);
        assert_eq!(db.list_prompts().expect("liste").len(), 1);
    }

    #[tokio::test]
    async fn runs_an_automation_and_records_the_history() {
        let directory = tempfile::tempdir().expect("répertoire");
        let db = Db::open(directory.path().join("glm.db")).expect("base");
        let automation = db
            .save_automation(&AutomationInput {
                id: None,
                name: "Résumé quotidien".into(),
                description: String::new(),
                prompt: "Résume la journée.".into(),
                profile_id: None,
                trigger_kind: "cron".into(),
                trigger_config: serde_json::json!({ "expression": "0 8 * * *" }),
                enabled: true,
                next_run_at: None,
                action_kind: "prompt".into(),
                action_config: serde_json::json!({}),
            })
            .expect("automatisation");
        let (run_id, content) = run_with_provider(
            &db,
            &automation,
            Some("Tu es un assistant de veille.".into()),
            Arc::new(MockProvider),
            "mock",
            false,
        )
        .await
        .expect("exécution");
        assert_eq!(content, "Résumé final.");
        let run = db
            .get_automation_run(&run_id)
            .expect("lecture")
            .expect("exécution");
        assert_eq!(run.status, "done");
        assert!(run.summary.contains("Résumé final."));
        let stored = db
            .get_automation(&automation.id)
            .expect("lecture")
            .expect("automatisation");
        assert!(stored.last_run_at.is_some());
    }
}
