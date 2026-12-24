//! Serveur MCP minimal exposant les outils de GLM Desktop (stdio).
//!
//! Expose les outils locaux historiques (`current_time`, `list_sessions`,
//! `list_bots`, `search_memory`) ainsi que les outils web natifs
//! (`web_search`, `web_fetch`) qui partagent exactement la même logique que
//! l'application (`glm_tools::web`). OpenCode peut connecter ce serveur via
//! `OPENCODE_CONFIG_CONTENT` généré par `glm-agents`.

use std::io::{BufRead, Write};

use glm_memory::Db;
use glm_tools::web::{self, SearchOptions, WebConfig};
use serde_json::{json, Value};

use crate::McpError;

/// Sert le protocole MCP sur stdin/stdout jusqu'à la fermeture du flux.
pub fn serve_stdio(db: Db) -> Result<(), McpError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| McpError::Provider(format!("runtime MCP : {error}")))?;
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
        if let Some(response) = runtime.block_on(handle_request(&db, &request)) {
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
        },
        {
            "name": "web_search",
            "description": "Cherche sur le web via l'API DeepSeek Search (/v1/tools/search) avec repli SearXNG, Tavily ou Brave. Renvoie titre, URL, date, extrait, résumé et score. Lecture seule.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Requête de recherche" },
                    "count": { "type": "integer", "minimum": 1, "maximum": 50 },
                    "need_content": { "type": "boolean" },
                    "ori_question": { "type": "string" }
                },
                "required": ["query"]
            }
        },
        {
            "name": "web_fetch",
            "description": "Lit une page web publique http(s) et renvoie titre, URL et contenu Markdown/texte tronqué (API DeepSeek Fetch, sinon extraction locale). Les adresses locales/privées sont bloquées (anti-SSRF).",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "url": { "type": "string" },
                    "max_chars": { "type": "integer" }
                },
                "required": ["url"]
            }
        },
        {
            "name": "list_prompts",
            "description": "Liste la bibliothèque locale de prompts (titre, catégorie, extrait).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "list_documents",
            "description": "Liste les documents indexés dans le RAG local (nom, type, statut, segments).",
            "inputSchema": { "type": "object", "properties": {} }
        },
        {
            "name": "search_documents",
            "description": "Recherche plein texte dans les documents locaux indexés et renvoie les extraits pertinents.",
            "inputSchema": {
                "type": "object",
                "properties": {
                    "query": { "type": "string", "description": "Texte à rechercher" },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 20 }
                },
                "required": ["query"]
            }
        },
        {
            "name": "list_missions",
            "description": "Liste les missions internes persistées (identifiant, statut, objectif).",
            "inputSchema": { "type": "object", "properties": {} }
        }
    ])
}

fn web_config(db: &Db) -> WebConfig {
    let setting = |key: &str| {
        db.get_setting(key)
            .ok()
            .flatten()
            .filter(|value| !value.trim().is_empty())
    };
    let deepseek_base = db
        .list_providers()
        .ok()
        .and_then(|providers| {
            providers
                .into_iter()
                .find(|provider| {
                    provider.id.eq_ignore_ascii_case("deepseek")
                        || (provider.protocol != "ollama"
                            && provider.name.to_lowercase().contains("deepseek"))
                })
                .map(|provider| provider.base_url)
        })
        .filter(|base_url| !base_url.trim().is_empty())
        .unwrap_or_else(|| web::DEFAULT_DEEPSEEK_BASE_URL.to_string());
    WebConfig {
        deepseek_api_key: glm_core::secrets::load("deepseek").unwrap_or(None),
        deepseek_base_url: deepseek_base,
        searxng_url: setting("integrations.searxngUrl"),
        tavily_api_key: glm_core::secrets::load("integration-tavily").unwrap_or(None),
        brave_api_key: glm_core::secrets::load("integration-brave").unwrap_or(None),
        max_fetch_chars: setting("integrations.webFetchMaxChars")
            .and_then(|value| value.trim().parse::<usize>().ok())
            .unwrap_or(web::DEFAULT_MAX_FETCH_CHARS),
        timeout_secs: 20,
    }
}

/// Traite un message JSON-RPC ; renvoie `None` pour une notification.
pub async fn handle_request(db: &Db, request: &Value) -> Option<Value> {
    let id = request.get("id")?.clone();
    let method = request.get("method").and_then(Value::as_str).unwrap_or("");
    let params = request.get("params").cloned().unwrap_or_else(|| json!({}));

    let outcome: Result<Value, (i64, String)> = match method {
        "initialize" => {
            let requested = params.get("protocolVersion").and_then(Value::as_str);
            Ok(json!({
                "protocolVersion": crate::negotiate_protocol_version(requested),
                "capabilities": {
                    "tools": { "listChanged": false },
                    "resources": { "subscribe": false, "listChanged": false },
                    "prompts": { "listChanged": false }
                },
                "serverInfo": { "name": "glm-desktop", "version": glm_core::APP_VERSION },
                "instructions": "Passerelle MCP locale GLM Desktop (lecture seule) : web_search, web_fetch, mémoire, sessions, bots, prompts, documents et missions."
            }))
        }
        "ping" => Ok(json!({})),
        "tools/list" => Ok(json!({ "tools": tool_definitions() })),
        "resources/list" => Ok(json!({ "resources": [] })),
        "prompts/list" => Ok(json!({ "prompts": [] })),
        "tools/call" => call_tool(db, &params).await,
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

async fn call_tool(db: &Db, params: &Value) -> Result<Value, (i64, String)> {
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
        "web_search" => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .ok_or((-32602, "paramètre « query » manquant".to_string()))?;
            let options = SearchOptions {
                query: query.to_string(),
                count: arguments
                    .get("count")
                    .and_then(Value::as_u64)
                    .map(|value| value as usize)
                    .unwrap_or(8)
                    .clamp(1, 50),
                need_content: arguments
                    .get("need_content")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                ori_question: arguments
                    .get("ori_question")
                    .and_then(Value::as_str)
                    .map(str::to_string),
            };
            let results = web::search(&web_config(db), &options)
                .await
                .map_err(|error| (-32000, error))?;
            web::format_search_results(&results)
        }
        "web_fetch" => {
            let url = arguments
                .get("url")
                .and_then(Value::as_str)
                .ok_or((-32602, "paramètre « url » manquant".to_string()))?;
            let max_chars = arguments
                .get("max_chars")
                .and_then(Value::as_u64)
                .map(|value| value as usize);
            let page = web::fetch(&web_config(db), url, max_chars)
                .await
                .map_err(|error| (-32000, error))?;
            web::format_fetched_page(&page)
        }
        "list_prompts" => {
            let prompts = db
                .list_prompts()
                .map_err(|error| (-32000, error.to_string()))?;
            if prompts.is_empty() {
                "Aucun prompt enregistré.".to_string()
            } else {
                prompts
                    .into_iter()
                    .map(|prompt| {
                        let excerpt: String = prompt
                            .content
                            .lines()
                            .find(|line| !line.trim().is_empty())
                            .unwrap_or("")
                            .chars()
                            .take(120)
                            .collect();
                        format!(
                            "- [{}] {} : {}",
                            if prompt.category.trim().is_empty() {
                                "général"
                            } else {
                                prompt.category.trim()
                            },
                            prompt.title,
                            excerpt
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "list_documents" => {
            let documents = db
                .list_documents()
                .map_err(|error| (-32000, error.to_string()))?;
            if documents.is_empty() {
                "Aucun document indexé.".to_string()
            } else {
                documents
                    .into_iter()
                    .map(|document| {
                        format!(
                            "- {} ({}, {}, {} segment(s), statut {})",
                            document.name,
                            document.kind,
                            document
                                .title
                                .as_deref()
                                .filter(|title| !title.trim().is_empty())
                                .unwrap_or("sans titre"),
                            document.chunk_count,
                            document.status
                        )
                    })
                    .collect::<Vec<_>>()
                    .join("\n")
            }
        }
        "search_documents" => {
            let query = arguments
                .get("query")
                .and_then(Value::as_str)
                .ok_or((-32602, "paramètre « query » manquant".to_string()))?;
            let limit = arguments
                .get("limit")
                .and_then(Value::as_u64)
                .map(|value| value as u32)
                .unwrap_or(5)
                .clamp(1, 20);
            let hits = db
                .search_document_chunks_fts(query, limit)
                .map_err(|error| (-32000, error.to_string()))?;
            if hits.is_empty() {
                "Aucun passage correspondant.".to_string()
            } else {
                hits.into_iter()
                    .map(|hit| {
                        let location = match hit.page {
                            Some(page) => format!("{} (page {})", hit.name, page),
                            None => match hit.section {
                                Some(section) if !section.trim().is_empty() => {
                                    format!("{} ({})", hit.name, section)
                                }
                                _ => hit.name,
                            },
                        };
                        format!("- {} : {}", location, hit.content.trim())
                    })
                    .collect::<Vec<_>>()
                    .join("\n\n")
            }
        }
        "list_missions" => {
            let states = db
                .list_mission_states()
                .map_err(|error| (-32000, error.to_string()))?;
            if states.is_empty() {
                "Aucune mission persistée.".to_string()
            } else {
                states
                    .into_iter()
                    .filter_map(|state| {
                        let value: Value = serde_json::from_str(&state).ok()?;
                        let id = value.get("id").and_then(Value::as_str)?;
                        let status = value
                            .get("status")
                            .and_then(Value::as_str)
                            .unwrap_or("inconnu");
                        let goal = value
                            .get("goal")
                            .and_then(Value::as_str)
                            .unwrap_or("")
                            .lines()
                            .next()
                            .unwrap_or("");
                        let goal: String = goal.chars().take(160).collect();
                        Some(format!("- {id} [{status}] {goal}"))
                    })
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

    #[tokio::test]
    async fn answers_initialize_with_server_info() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 1, "method": "initialize"}),
        )
        .await
        .expect("réponse");
        assert_eq!(response["id"], 1);
        assert_eq!(response["result"]["serverInfo"]["name"], "glm-desktop");
        assert!(response["result"]["capabilities"]["tools"].is_object());
        assert!(response["result"]["instructions"]
            .as_str()
            .expect("instructions")
            .contains("web_search"));
        assert_eq!(
            response["result"]["protocolVersion"],
            crate::PROTOCOL_VERSION
        );
        let legacy = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 10, "method": "initialize",
                "params": {"protocolVersion": "2024-11-05"}
            }),
        )
        .await
        .expect("réponse legacy");
        assert_eq!(legacy["result"]["protocolVersion"], "2024-11-05");
    }

    #[tokio::test]
    async fn lists_the_builtin_tools() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list"}),
        )
        .await
        .expect("réponse");
        let tools = response["result"]["tools"].as_array().expect("outils");
        let names: Vec<&str> = tools
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert!(names.contains(&"current_time"));
        assert!(names.contains(&"search_memory"));
        assert!(names.contains(&"list_sessions"));
        assert!(names.contains(&"web_search"));
        assert!(names.contains(&"web_fetch"));
    }

    #[tokio::test]
    async fn calls_current_time() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 3, "method": "tools/call",
                "params": {"name": "current_time", "arguments": {}}
            }),
        )
        .await
        .expect("réponse");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .expect("texte");
        assert!(text.contains('-') && text.contains(':'));
    }

    #[tokio::test]
    async fn search_memory_returns_user_facts() {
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
        .await
        .expect("réponse");
        let text = response["result"]["content"][0]["text"]
            .as_str()
            .expect("texte");
        assert!(text.contains("réponses courtes"));
    }

    #[tokio::test]
    async fn lists_sessions_and_bots() {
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
        .await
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
        .await
        .expect("réponse");
        assert!(bots["result"]["content"][0]["text"]
            .as_str()
            .expect("texte")
            .contains("Coder"));
    }

    #[tokio::test]
    async fn reports_unknown_methods() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 7, "method": "inconnu"}),
        )
        .await
        .expect("réponse");
        assert_eq!(response["error"]["code"], -32601);
    }

    #[tokio::test]
    async fn web_fetch_blocks_private_targets() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 8, "method": "tools/call",
                "params": {"name": "web_fetch", "arguments": {"url": "http://192.168.1.10/"}}
            }),
        )
        .await
        .expect("réponse");
        assert_eq!(response["error"]["code"], -32000);
        assert!(response["error"]["message"]
            .as_str()
            .expect("message")
            .contains("SSRF"));
    }

    #[tokio::test]
    async fn exposes_prompts_documents_and_missions_as_readonly_gateway() {
        let db = db();
        db.save_prompt(&glm_memory::PromptInput {
            id: None,
            title: "Audit rapide".into(),
            content: "Inspecte le dépôt puis liste les risques.".into(),
            tags: vec!["audit".into()],
            category: "code".into(),
            favorite: false,
        })
        .expect("prompt");
        db.save_mission_state(
            "m1",
            r#"{"id":"m1","status":"running","goal":"Corriger le module"}"#,
        )
        .expect("mission");

        let tools = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 10, "method": "tools/list"}),
        )
        .await
        .expect("outils");
        let names: Vec<&str> = tools["result"]["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|tool| tool["name"].as_str())
            .collect();
        assert!(names.contains(&"list_prompts"));
        assert!(names.contains(&"list_documents"));
        assert!(names.contains(&"search_documents"));
        assert!(names.contains(&"list_missions"));

        let prompts = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 11, "method": "tools/call",
                "params": {"name": "list_prompts", "arguments": {}}}),
        )
        .await
        .expect("prompts");
        assert!(prompts["result"]["content"][0]["text"]
            .as_str()
            .expect("texte")
            .contains("Audit rapide"));

        let missions = handle_request(
            &db,
            &json!({"jsonrpc": "2.0", "id": 12, "method": "tools/call",
                "params": {"name": "list_missions", "arguments": {}}}),
        )
        .await
        .expect("missions");
        let text = missions["result"]["content"][0]["text"]
            .as_str()
            .expect("texte");
        assert!(text.contains("m1") && text.contains("running"));
    }

    #[tokio::test]
    async fn web_search_rejects_empty_query() {
        let db = db();
        let response = handle_request(
            &db,
            &json!({
                "jsonrpc": "2.0", "id": 9, "method": "tools/call",
                "params": {"name": "web_search", "arguments": {"query": "   "}}
            }),
        )
        .await
        .expect("réponse");
        assert_eq!(response["error"]["code"], -32000);
        assert!(response["error"]["message"]
            .as_str()
            .expect("message")
            .contains("vide"));
    }
}
