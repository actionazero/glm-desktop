//! Point d'entrée du banc d'essai agentique.
//!
//! Construit uniquement avec `--features benchmark` (la feature active
//! `tauri/test` pour le runtime Tauri simulé). Exemple :
//! `cargo run -p glm-desktop --features benchmark --bin glm-agent-benchmark -- --list`.

#[tokio::main]
async fn main() {
    let args = std::env::args().skip(1).collect();
    match glm_desktop_lib::benchmark::run_cli(args).await {
        Ok(code) => std::process::exit(code),
        Err(error) => {
            eprintln!("benchmark : {error}");
            std::process::exit(2);
        }
    }
}
