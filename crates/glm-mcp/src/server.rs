//! Serveur MCP minimal exposant les outils de GLM Desktop (stdio).

use std::io::{BufRead, Write};

use glm_memory::Db;
use serde_json::{json, Value};

use crate::McpError;

/// Sert le protocole MCP sur stdin/stdout jusqu'à la fermeture du flux.
pub fn serve_stdio(db: Db) -> Result<(), McpError> {
    let stdin = std::io::stdin();
    let mut stdout = std::io::stdout();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let Ok(request) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if let Some(response) = handle_request(&db, &request) {
            writeln!(stdout, "{}", serde_json::to_string(&response)?)?;
            stdout.flush()?;
        }
    }
    Ok(())
}

fn tool_definitions() -> Value {
    json!([
        {
            "name": "current_time",
            "description": "Renvoie la date et l'heure locales de la machine.",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_sessions",
            "description": "Liste les conversations GLM Desktop (titre, bot).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_bots",
            "description": "Liste les bots disponibles (nom, persona, préréglage).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "search_memory",
            "description": "Recherche dans la mémoire locale de l'utilisateur (FTS5).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Texte à rechercher" }
                },
                "required": ["query"]
            }
        }
    ])
}

/// Traite un message JSON-RPC ; renvoie `None` pour une notification.
pub fn handle_request(db: &Db, request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));

    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => Ok(json!({
            "protocolVersion": crate::PROTOCOL_VERSION,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "glm-desktop", "version": glm_core::APP_VERSION }
        })),
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "tools/call" => call_tool(db, &params),
        other => Err((-32601, format!("méthode inconnue : {other}"))),
    };

    Some(match outcome {
        Ok(result) => json!({ "jsonrpc": "2.0", "id": id, "result": result }),
        Err((code, message)) => json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": code, "message": message }
        }),
    })
}

fn call_tool(db: &Db, params: &Value) -> Result<Value, (i64, String)> {
    let name = params
        .get("name")
        .and_then(Value::as_str)
        .ok_or((-32602, "nom d'outil manquant".to_string()))?;
    let arguments = params
        .get("arguments")
        .cloned()
        .unwrap_or_else(|| json!({}));

    let text = match name {
        "current_time" => chrono::Local::now().format("%Y-%m-%d %H:%M").to_string(),
        "list_sessions" => {
            let sessions = db
                .list_sessions()
                .map_err(|error| (-32000, error.to_string()))?;
            if sessions.is_empty() {
                "Aucune conversation.".to_string()
            } else {
                sessions
                    .into_iter()
                    .map(|session| format!("- {} ({})", session.title, session.bot_id))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "list_bots" => {
            let bots = db
                .list_bots()
                .map_err(|error| (-32000, error.to_string()))?;
            bots.into_iter()
                .map(|bot| {
                    format!(
                        "- {} ({}) : {}",
                        bot.name,
                        if bot.is_preset {
                            "prédéfini"
                        } else {
                            "personnalisé"
                        },
                        bot.persona.lines().next().unwrap_or("")
                    )
                })
                .collect::<Vec<_>>()
                .join("\n")
        }
        "search_memory" => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .ok_or((-32602, "paramètre « query » manquant".to_string()))?;
            let memories = db
                .search_memories(query, None, 8)
                .map_err(|error| (-32000, error.to_string()))?;
            if memories.is_empty() {
                "Aucun fait mémorisé ne correspond.".to_string()
            } else {
                memories
                    .into_iter()
                    .map(|memory| format!("- {}", memory.content))
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        other => return Err((-32602, format!("outil inconnu : {other}"))),
    };

    Ok(json!({
        "content": [{ "type": "text", "text": text }],
        "isError": false
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_memory::NewMessage;

    fn db() -> Db {
        Db::open_in_memory().expect("db")
    }

    #[test]
    fn answers_initialize_with_server_info() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}),
        )
        .expect("réponse");
        assert_eq!(response["id"], 1);
        assert_eq!(response["result"]["serverInfo"]["name"], "glm-desktop");
        assert!(response["result"]["capabilities"]["tools"].is_object());
    }

    #[test]
    fn lists_the_builtin_tools() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        )
        .expect("réponse");
        let tools = response["result"]["tools"].as_array().expect("outils");
        let names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert!(names.contains(&"current_time"));
        assert!(names.contains(&"search_memory"));
        assert!(names.contains(&"list_sessions"));
    }

    #[test]
    fn calls_current_time() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": {"name": "current_time", "arguments": {}}
            }),
        )
        .expect("réponse");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .expect("texte");
        assert!(text.contains('-') && text.contains(':'));
    }

    #[test]
    fn search_memory_returns_user_facts() {
        let db = db();
        db.add_memory(
            "L'utilisateur aime les réponses courtes.",
            "global",
            None,
            None,
        )
        .expect("mémoire");
        let response = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 4, "method": "tools/call",
                "params": {"name": "search_memory", "arguments": {"query": "réponses"}}
            }),
        )
        .expect("réponse");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .expect("texte");
        assert!(text.contains("réponses courtes"));
    }

    #[test]
    fn lists_sessions_and_bots() {
        let db = db();
        let session = db
            .create_session("Ma conversation", None, "coder")
            .expect("session");
        db.append_message(NewMessage {
            session_id: &session.id,
            role: "user",
            content: "salut",
            reasoning: None,
            model: None,
        })
        .expect("message");

        let sessions = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 5, "method": "tools/call",
                "params": {"name": "list_sessions", "arguments": {}}
            }),
        )
        .expect("réponse");
        assert!(sessions["result"]["content"][0]["text"]
            .as_str()
            .expect("texte")
            .contains("Ma conversation"));

        let bots = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 6, "method": "tools/call",
                "params": {"name": "list_bots", "arguments": {}}
            }),
        )
        .expect("réponse");
        assert!(bots["result"]["content"][0]["text"]
            .as_str()
            .expect("texte")
            .contains("Coder"));
    }

    #[test]
    fn reports_unknown_methods() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 7, "method": "inconnu"}),
        )
        .expect("réponse");
        assert_eq!(response["error"]["code"], -32601);
    }
}
