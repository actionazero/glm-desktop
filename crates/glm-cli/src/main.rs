//! Binaire `glm` : diagnostic, benchmark, serveur compatible OpenAI, chat et
//! outils de bibliothèque (conversations, automatisations, prompts).

mod args;
mod chat;
mod conversations;
mod doctor;
mod library;
mod mcp;
mod plugins;
mod provider;
mod serve;
mod youtube;

use std::process::ExitCode;

use args::{split_global, Global};

fn main() -> ExitCode {
    let raw: Vec<String> = std::env::args().skip(1).collect();
    let (global, args) = match split_global(&raw) {
        Ok(parsed) => parsed,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::from(2);
        }
    };
    dispatch(&global, &args)
}

fn dispatch(global: &Global, args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("doctor") => match args.get(1).map(String::as_str) {
            Some("benchmark") => doctor::run_benchmark(&args[2..]),
            Some("agents") => doctor::run_agents(&args[2..], global.db.as_deref()),
            _ => doctor::run_doctor(),
        },
        Some("serve") => serve::run(global, &args[1..]),
        Some("models") => chat::models(global, &args[1..]),
        Some("chat") => chat::chat(global, &args[1..]),
        Some("conversations") => conversations::run(global, &args[1..]),
        Some("automations") => library::run_automations(global, &args[1..]),
        Some("prompts") => library::run_prompts(global, &args[1..]),
        Some("youtube") => youtube::run(global, &args[1..]),
        Some("mcp") => mcp::run(global, &args[1..]),
        Some("plugins") => plugins::run(global, &args[1..]),
        Some("--version" | "-v") => {
            println!("glm {}", glm_core::APP_VERSION);
            ExitCode::SUCCESS
        }
        Some("help" | "--help" | "-h") | None => {
            help();
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("Commande inconnue : {other}\n");
            help();
            ExitCode::from(2)
        }
    }
}

fn help() {
    println!(
        "GLM Desktop {version}

Usage :
  glm doctor                        Diagnostic matériel, Ollama, agents et outils
  glm doctor agents [--deep]        Liste les adaptateurs ; --deep sonde chaque binaire
  glm doctor benchmark [--model m]  Benchmark réel (latence, tok/s, VRAM/RAM)
  glm serve [--port 8765] [--token <jeton>]
                                    Serveur local compatible OpenAI (127.0.0.1)
  glm models [--json]               Modèles des providers actifs
  glm chat \"question\" [--model m] [--provider id] [--json]
                                    Appel réel du provider configuré
  glm conversations import <fichier> [--format auto|chatgpt|claude|glm] [--dry-run] [--json]
                                    Importe un export de conversations
  glm conversations list [--json]   Liste les conversations locales
  glm automations list [--json]     Automatisations enregistrées
  glm automations run <id> [--json] Exécute une automatisation (sans outils)
  glm prompts list [--json]         Bibliothèque de prompts
  glm prompts export [--output f]   Exporte les prompts en JSON
  glm youtube login --client <json> Connecte une chaîne YouTube (OAuth Desktop)
  glm youtube status                Chaîne, scopes et validité du jeton YouTube
  glm youtube logout                Supprime les jetons et la connexion YouTube
  glm mcp serve-youtube             Serveur MCP stdio YouTube (utilisé par l'agent)
  glm mcp serve-studio              Serveur MCP stdio Studio vidéo (utilisé par l'agent)
  glm plugins list|check|install|remove
                                    Plugins de capacité déclaratifs
  glm --version                     Version
  glm help                          Cette aide

Options globales :
  --db <chemin>                     Base SQLite alternative (tests, dépannage)

Serveur local :
  - Écoute uniquement 127.0.0.1, port par défaut {port}.
  - Jeton Bearer optionnel (--token ou GLM_SERVER_TOKEN), jamais affiché.
  - Sans jeton, seules les connexions locales sont acceptées.
  - Endpoints : GET /health, GET /v1/models, POST /v1/chat/completions
    (JSON ou SSE `data:` + `[DONE]`), POST /v1/completions, POST /v1/embeddings.
  - temperature, top_p, max_tokens, stop, seed et pénalités sont transmis
    lorsqu'ils sont supportés ; sinon la requête est refusée en 400.
  - tools/tool_choice sont ignorés (aucun outil exposé).

Codes de sortie : 0 si l'essentiel est prêt, 1 à l'exécution, 2 en cas d'usage
incorrect.",
        version = glm_core::APP_VERSION,
        port = glm_server::DEFAULT_PORT
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    #[test]
    fn global_options_are_extracted_before_dispatch() {
        let (global, rest) =
            split_global(&args(&["models", "--json", "--db", "/tmp/x.db"])).expect("analyse");
        assert!(global.db.is_some());
        assert_eq!(rest, args(&["models", "--json"]));
    }

    #[test]
    fn unknown_commands_return_usage_exit_code() {
        let global = Global::default();
        let code = dispatch(&global, &args(&["commande-inconnue"]));
        assert_eq!(
            format!("{code:?}"),
            format!("{:?}", ExitCode::from(2)),
            "commande inconnue = code 2"
        );
    }

    #[test]
    fn help_and_version_succeed() {
        let global = Global::default();
        assert_eq!(
            format!("{:?}", dispatch(&global, &args(&["help"]))),
            format!("{:?}", ExitCode::SUCCESS)
        );
        assert_eq!(
            format!("{:?}", dispatch(&global, &args(&["--version"]))),
            format!("{:?}", ExitCode::SUCCESS)
        );
    }
}
