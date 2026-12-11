// Empêche l'ouverture d'une console supplémentaire sous Windows (sans effet sous Linux).
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    // Mode serveur MCP : `glm-desktop --mcp` parle JSON-RPC sur stdin/stdout.
    if std::env::args().skip(1).any(|argument| argument == "--mcp") {
        run_mcp_server();
        return;
    }
    glm_desktop_lib::run()
}

fn run_mcp_server() {
    let data_dir = glm_core::data_dir();
    if let Err(error) = std::fs::create_dir_all(&data_dir) {
        eprintln!("GLM MCP : répertoire de données : {error}");
        std::process::exit(1);
    }
    let db = match glm_memory::Db::open(data_dir.join(glm_memory::DATABASE_FILE)) {
        Ok(db) => db,
        Err(error) => {
            eprintln!("GLM MCP : base de données : {error}");
            std::process::exit(1);
        }
    };
    if let Err(error) = glm_mcp::serve_stdio(db) {
        eprintln!("GLM MCP : {error}");
        std::process::exit(1);
    }
}
