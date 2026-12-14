//! `glm models` et `glm chat` : appel réel du provider configuré.

use std::io::Write;
use std::process::ExitCode;

use glm_llm::{ChatEvent, Message, Role, Usage};
use glm_memory::Db;
use serde_json::json;
use tokio_util::sync::CancellationToken;

use crate::args::{take_value, unknown, Global};
use crate::provider::{list_all_models, open_db, resolve_target};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ModelsArgs {
    pub json: bool,
}

pub fn parse_models(args: &[String]) -> Result<ModelsArgs, String> {
    let mut parsed = ModelsArgs::default();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                parsed.json = true;
                index += 1;
            }
            other => return Err(unknown(other)),
        }
    }
    Ok(parsed)
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ChatArgs {
    pub prompt: String,
    pub model: Option<String>,
    pub provider: Option<String>,
    pub json: bool,
}

pub fn parse_chat(args: &[String]) -> Result<ChatArgs, String> {
    let mut parsed = ChatArgs::default();
    let mut positionals: Vec<String> = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--model" | "-m" => parsed.model = Some(take_value(args, &mut index, "--model")?),
            "--provider" | "-p" => {
                parsed.provider = Some(take_value(args, &mut index, "--provider")?)
            }
            "--json" => {
                parsed.json = true;
                index += 1;
            }
            "--help" | "-h" => return Err("help".into()),
            other if other.starts_with('-') => return Err(unknown(other)),
            other => {
                positionals.push(other.to_string());
                index += 1;
            }
        }
    }
    parsed.prompt = positionals.join(" ").trim().to_string();
    if parsed.prompt.is_empty() {
        return Err("Message manquant : glm chat \"votre question\"".into());
    }
    Ok(parsed)
}

fn runtime() -> Result<tokio::runtime::Runtime, String> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("Runtime tokio : {error}"))
}

pub fn models(global: &Global, args: &[String]) -> ExitCode {
    let parsed = match parse_models(args) {
        Ok(parsed) => parsed,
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
    let runtime = match runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let results = runtime.block_on(list_all_models(&db));
    if parsed.json {
        println!(
            "{}",
            serde_json::to_string_pretty(&json!({ "providers": results })).unwrap_or_default()
        );
        return ExitCode::SUCCESS;
    }
    let mut found = 0usize;
    for provider in &results {
        println!(
            "{} ({}) — {}{}",
            provider.provider_name,
            if provider.provider_id.is_empty() {
                "?"
            } else {
                &provider.provider_id
            },
            provider.protocol,
            if provider.local {
                " · local"
            } else {
                " · cloud"
            },
        );
        if let Some(error) = &provider.error {
            println!("  ! {error}");
        }
        for model in &provider.models {
            found += 1;
            println!(
                "  {}{}",
                model.name,
                model
                    .context_length
                    .map(|context| format!(" · {context} tokens de contexte"))
                    .unwrap_or_default()
                    + match model.loaded {
                        Some(true) => " · chargé",
                        Some(false) => " · disponible",
                        None => "",
                    }
            );
        }
    }
    if found == 0 {
        eprintln!(
            "\nAucun modèle listé. Vérifiez qu'un provider est actif et joignable (Réglages → Modèles)."
        );
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

pub fn chat(global: &Global, args: &[String]) -> ExitCode {
    let parsed = match parse_chat(args) {
        Ok(parsed) => parsed,
        Err(error) if error == "help" => {
            println!(
                "Usage : glm chat \"votre question\" [--model <nom>] [--provider <id>] [--json]"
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
    let runtime = match runtime() {
        Ok(runtime) => runtime,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(run_chat(&db, parsed))
}

async fn run_chat(db: &Db, parsed: ChatArgs) -> ExitCode {
    let target = match resolve_target(db, parsed.model.as_deref(), parsed.provider.as_deref()).await
    {
        Ok(target) => target,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let messages = vec![
        Message {
            role: Role::System,
            content: glm_core::DEFAULT_SYSTEM_PROMPT.to_string(),
            images: Vec::new(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            tool_name: None,
        },
        Message::user(parsed.prompt.clone()),
    ];
    let cancel = CancellationToken::new();
    let mut receiver = match target
        .client
        .chat(&target.model, messages, Vec::new(), cancel)
        .await
    {
        Ok(receiver) => receiver,
        Err(error) => {
            eprintln!("{} : {error}", target.provider_name);
            return ExitCode::FAILURE;
        }
    };
    let mut content = String::new();
    let mut usage = Usage::default();
    let mut failed: Option<String> = None;
    while let Some(event) = receiver.recv().await {
        match event {
            ChatEvent::Token { delta } => {
                content.push_str(&delta);
                if !parsed.json {
                    print!("{delta}");
                    let _ = std::io::stdout().flush();
                }
            }
            ChatEvent::Thinking { .. } | ChatEvent::ToolCall { .. } => {}
            ChatEvent::Done {
                usage: completed, ..
            } => usage = completed,
            ChatEvent::Error { message } => {
                failed = Some(message);
                break;
            }
        }
    }
    if parsed.json {
        let payload = json!({
            "provider": target.provider_id,
            "providerName": target.provider_name,
            "model": target.model,
            "content": content,
            "usage": {
                "promptTokens": usage.prompt_tokens,
                "evalTokens": usage.eval_tokens,
            },
            "error": failed,
        });
        println!(
            "{}",
            serde_json::to_string_pretty(&payload).unwrap_or_default()
        );
    } else {
        println!();
        if failed.is_none() {
            eprintln!(
                "\n— {} · {} · {} · {} tokens générés",
                target.provider_name,
                target.model,
                if target.local { "local" } else { "cloud" },
                usage.eval_tokens
            );
        }
    }
    match failed {
        Some(message) => {
            eprintln!("Erreur du provider : {message}");
            ExitCode::FAILURE
        }
        None => ExitCode::SUCCESS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn parses_models_options() {
        assert_eq!(
            parse_models(&args(&["--json"])).expect("analyse"),
            ModelsArgs { json: true }
        );
        assert!(parse_models(&args(&["--inconnu"])).is_err());
    }

    #[test]
    fn parses_chat_options_and_positionals() {
        let parsed = parse_chat(&args(&[
            "Explique",
            "ceci",
            "--model",
            "qwen3:8b",
            "--provider",
            "unsloth-local",
            "--json",
        ]))
        .expect("analyse");
        assert_eq!(parsed.prompt, "Explique ceci");
        assert_eq!(parsed.model.as_deref(), Some("qwen3:8b"));
        assert_eq!(parsed.provider.as_deref(), Some("unsloth-local"));
        assert!(parsed.json);
    }

    #[test]
    fn rejects_a_chat_without_prompt_or_with_unknown_option() {
        assert!(parse_chat(&[]).is_err());
        assert!(parse_chat(&args(&["--model"])).is_err());
        assert!(parse_chat(&args(&["salut", "--faux"])).is_err());
        assert_eq!(parse_chat(&args(&["-h"])).expect_err("aide"), "help");
    }
}
