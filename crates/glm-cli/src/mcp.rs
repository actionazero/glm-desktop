//! `glm mcp serve-youtube` (et `serve-studio` en Phase C) : serveurs MCP stdio.

use std::process::ExitCode;

use crate::args::{unknown, Global};
use crate::provider::open_db;

pub fn run(global: &Global, args: &[String]) -> ExitCode {
    match args.first().map(String::as_str) {
        Some("serve-youtube") => {
            if args.len() > 1 {
                eprintln!("{}", unknown(&args[1]));
                return ExitCode::from(2);
            }
            let db = match open_db(global) {
                Ok(db) => db,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            match glm_youtube::serve_stdio(db) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Serveur MCP YouTube : {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("serve-studio") => {
            if args.len() > 1 {
                eprintln!("{}", unknown(&args[1]));
                return ExitCode::from(2);
            }
            let db = match open_db(global) {
                Ok(db) => db,
                Err(error) => {
                    eprintln!("{error}");
                    return ExitCode::FAILURE;
                }
            };
            match glm_studio::serve_stdio(db) {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("Serveur MCP Studio : {error}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("help" | "--help" | "-h") | None => {
            println!(
                "Usage :
  glm mcp serve-youtube   Serveur MCP stdio des outils YouTube
  glm mcp serve-studio    Serveur MCP stdio du Studio vidéo"
            );
            ExitCode::SUCCESS
        }
        Some(other) => {
            eprintln!("{}", unknown(other));
            ExitCode::from(2)
        }
    }
}
