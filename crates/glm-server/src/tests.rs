//! Tests HTTP réels : socket local, backend mock, auth, SSE, erreurs,
//! paramètres d'échantillonnage et embeddings.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use glm_llm::provider::ChatStream;
use glm_llm::{ChatEvent, Message, SamplingOptions, ToolDefinition, Usage};
use serde_json::{json, Value};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::*;

#[derive(Default)]
struct MockBackend {
    last_options: Mutex<Option<SamplingOptions>>,
    last_messages: Mutex<Option<Vec<Message>>>,
    last_tools: Mutex<Option<Vec<ToolDefinition>>>,
    persisted_usage: Mutex<HashMap<String, TokenUsage>>,
    audit: Mutex<Vec<Value>>,
}

#[async_trait]
impl Backend for MockBackend {
    async fn models(&self) -> Vec<ModelEntry> {
        let mut echo = ModelEntry::new("mock", "Mock", "echo", true);
        echo.context_length = Some(32_768);
        echo.tools = true;
        echo.vision = true;
        let mut tools = ModelEntry::new("mock", "Mock", "tools", true);
        tools.tools = true;
        vec![
            echo,
            tools,
            ModelEntry::new("mock", "Mock", "stream-error", true),
            ModelEntry::new("mock", "Mock", "rate-limit", true),
            ModelEntry::new("mock", "Mock", "no-seed", true),
        ]
    }

    async fn chat(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        _cancel: CancellationToken,
    ) -> Result<ChatStream, ChatError> {
        *self.last_options.lock().expect("verrou") = Some(options.clone());
        *self.last_messages.lock().expect("verrou") = Some(messages);
        *self.last_tools.lock().expect("verrou") = Some(tools);
        match model {
            "mock/echo" | "mock/tools" | "mock/stream-error" | "mock/no-seed" => {
                if model == "mock/no-seed" {
                    if let Some(param) = options.first_unsupported(&glm_llm::SamplingCapabilities {
                        seed: false,
                        ..glm_llm::SamplingCapabilities::all()
                    }) {
                        return Err(ChatError::UnsupportedParameter {
                            param: param.to_string(),
                            message: format!(
                                "Le paramètre `{param}` n'est pas pris en charge par ce modèle."
                            ),
                        });
                    }
                }
                let (sender, receiver) = unbounded_channel();
                if model == "mock/tools" {
                    let _ = sender.send(ChatEvent::ToolCall {
                        id: "call_read_1".into(),
                        name: "read_file".into(),
                        arguments: json!({ "path": "notes.txt" }),
                    });
                    let _ = sender.send(ChatEvent::Done {
                        usage: Usage {
                            prompt_tokens: 11,
                            eval_tokens: 5,
                            cached_tokens: 0,
                            cache_creation_tokens: 0,
                        },
                        stopped: false,
                    });
                    return Ok(receiver);
                }
                let _ = sender.send(ChatEvent::Thinking {
                    delta: "réfléchit".into(),
                });
                if model == "mock/stream-error" {
                    let _ = sender.send(ChatEvent::Token {
                        delta: "début".into(),
                    });
                    let _ = sender.send(ChatEvent::Error {
                        message: "panne simulée".into(),
                    });
                    return Ok(receiver);
                }
                let _ = sender.send(ChatEvent::Token {
                    delta: "Bonjour".into(),
                });
                let _ = sender.send(ChatEvent::Token { delta: " !".into() });
                let _ = sender.send(ChatEvent::Done {
                    usage: Usage {
                        prompt_tokens: 7,
                        eval_tokens: 3,
                        cached_tokens: 0,
                        cache_creation_tokens: 0,
                    },
                    stopped: false,
                });
                Ok(receiver)
            }
            "mock/rate-limit" => Err(ChatError::RateLimited(
                "Limite de débit du provider atteinte, réessayez plus tard.".into(),
            )),
            other => Err(ChatError::UnknownModel(other.to_string())),
        }
    }

    async fn embeddings(
        &self,
        model: &str,
        inputs: Vec<String>,
    ) -> Result<Vec<Vec<f32>>, ChatError> {
        if model != EMBEDDING_MODEL_ID && model != EMBEDDING_MODEL_ALIAS {
            return Err(ChatError::UnknownModel(model.to_string()));
        }
        Ok(inputs
            .iter()
            .map(|_| {
                let mut vector = vec![0.0f32; EMBEDDING_DIMENSIONS];
                vector[0] = 3.0;
                vector[1] = 4.0;
                vector
            })
            .collect())
    }

    async fn code_search(
        &self,
        query: &str,
        relation: &str,
        limit: u32,
        max_lines: Option<u32>,
    ) -> Result<Value, ChatError> {
        Ok(json!({
            "relation": relation,
            "limit": limit,
            "maxLines": max_lines,
            "results": [{ "name": query, "qualifiedName": query }]
        }))
    }

    async fn rag_search(&self, query: &str, limit: u32) -> Result<Value, ChatError> {
        Ok(json!({
            "query": query,
            "limit": limit,
            "hits": [{ "name": "doc.txt", "content": query }]
        }))
    }

    async fn missions_list(&self) -> Result<Value, ChatError> {
        Ok(json!({ "missions": [{ "id": "m1", "status": "done" }] }))
    }

    async fn create_mission(&self, payload: Value) -> Result<Value, ChatError> {
        if payload.get("goal").and_then(Value::as_str).is_none() {
            return Err(ChatError::InvalidRequest("goal requis".into()));
        }
        if payload.get("goal").and_then(Value::as_str) == Some("not-implemented") {
            return Err(ChatError::NotImplemented(
                "création de mission non prise en charge".into(),
            ));
        }
        if payload.get("goal").and_then(Value::as_str) == Some("queued") {
            return Ok(json!({ "queued": true, "requestId": "req-queued", "status": "queued" }));
        }
        Ok(json!({ "id": "m-new", "status": "running" }))
    }

    async fn mission_detail(&self, id: &str) -> Result<Value, ChatError> {
        if id == "inconnue" {
            return Err(ChatError::NotFound(format!("mission introuvable : {id}")));
        }
        Ok(json!({ "id": id, "status": "done", "goal": "But" }))
    }

    async fn mission_cancel(&self, id: &str) -> Result<Value, ChatError> {
        Ok(json!({ "id": id, "status": "canceled" }))
    }

    async fn automations_list(&self) -> Result<Value, ChatError> {
        Ok(json!({ "automations": [{ "id": "auto-1", "name": "Veille" }] }))
    }

    async fn mission_request_get(&self, id: &str) -> Result<Value, ChatError> {
        if id == "inconnue" {
            return Err(ChatError::NotFound(format!("demande introuvable : {id}")));
        }
        Ok(json!({ "id": id, "status": "queued" }))
    }

    async fn mission_requests_list(
        &self,
        status: Option<&str>,
        limit: u32,
    ) -> Result<Value, ChatError> {
        Ok(json!({
            "requests": [{
                "id": "req-1",
                "status": status.unwrap_or("queued"),
                "limit": limit
            }]
        }))
    }

    async fn mission_request_cancel(&self, id: &str) -> Result<Value, ChatError> {
        match id {
            "inconnue" => Err(ChatError::NotFound(format!("demande introuvable : {id}"))),
            "processed" => Err(ChatError::InvalidRequest(
                "Demande déjà traitée (accepted).".into(),
            )),
            other => Ok(json!({ "id": other, "status": "canceled" })),
        }
    }

    async fn mission_request_retry(&self, id: &str) -> Result<Value, ChatError> {
        match id {
            "inconnue" => Err(ChatError::NotFound(format!("demande introuvable : {id}"))),
            "processed" => Err(ChatError::InvalidRequest(
                "Demande non relançable (accepted).".into(),
            )),
            other => Ok(json!({ "id": other, "status": "queued", "error": null })),
        }
    }

    async fn mission_resume(&self, id: &str) -> Result<Value, ChatError> {
        if id == "inconnue" {
            return Err(ChatError::NotFound(format!("mission introuvable : {id}")));
        }
        Ok(json!({ "id": id, "status": "running" }))
    }

    async fn automation_get(&self, id: &str) -> Result<Value, ChatError> {
        if id == "inconnue" {
            return Err(ChatError::NotFound(format!(
                "automatisation introuvable : {id}"
            )));
        }
        Ok(json!({ "id": id, "name": "Veille" }))
    }

    async fn run_automation(&self, id: &str) -> Result<Value, ChatError> {
        Ok(json!({ "automationId": id, "queued": false, "runId": "run-1" }))
    }

    fn load_usage(&self) -> HashMap<String, TokenUsage> {
        self.persisted_usage
            .lock()
            .map(|usage| usage.clone())
            .unwrap_or_default()
    }

    fn save_usage(&self, usage: &HashMap<String, TokenUsage>) {
        if let Ok(mut persisted) = self.persisted_usage.lock() {
            *persisted = usage.clone();
        }
    }

    fn record_audit(&self, category: &str, action: &str, detail: &str) {
        if let Ok(mut audit) = self.audit.lock() {
            audit.push(json!({
                "category": category,
                "action": action,
                "detail": detail,
            }));
        }
    }

    async fn audit_events(&self, limit: u32) -> Result<Value, ChatError> {
        let events = self
            .audit
            .lock()
            .map(|audit| audit.clone())
            .unwrap_or_default();
        let events: Vec<Value> = events.into_iter().rev().take(limit as usize).collect();
        Ok(json!({ "events": events }))
    }

    async fn audit_verify(&self) -> Result<Value, ChatError> {
        Ok(json!({
            "ok": true,
            "events": self.audit.lock().map(|audit| audit.len()).unwrap_or(0),
            "brokenAt": null,
            "message": "Chaîne d'audit valide.",
        }))
    }

    async fn health(&self) -> Value {
        json!({ "schemaVersion": 43, "missions": 1, "automations": 1 })
    }
}

struct TestServer {
    running: RunningServer,
    backend: Arc<MockBackend>,
}

impl TestServer {
    async fn start(token: Option<&str>) -> Self {
        Self::start_with_tools(token, &[]).await
    }

    async fn start_with_tools(token: Option<&str>, allowlist: &[&str]) -> Self {
        Self::start_with_config(
            token.map(str::to_string).into_iter().collect(),
            allowlist,
            None,
        )
        .await
    }

    async fn start_with_tokens(tokens: &[&str]) -> Self {
        Self::start_with_config(
            tokens.iter().map(|token| token.to_string()).collect(),
            &[],
            None,
        )
        .await
    }

    async fn start_with_scoped(scoped: Vec<ScopedToken>) -> Self {
        let backend = Arc::new(MockBackend::default());
        let listener = bind(0).await.expect("écoute");
        let config = ServerConfig {
            port: 0,
            tokens: Vec::new(),
            allowed_tools: Vec::new(),
            tls: None,
            scoped_tokens: scoped,
        };
        let running = start_with_listener(listener, backend.clone(), config)
            .await
            .expect("démarrage");
        Self { running, backend }
    }

    async fn start_with_config(
        tokens: Vec<String>,
        allowlist: &[&str],
        tls: Option<TlsConfig>,
    ) -> Self {
        let backend = Arc::new(MockBackend::default());
        let listener = bind(0).await.expect("écoute");
        let config = ServerConfig {
            port: 0,
            tokens,
            allowed_tools: allowlist.iter().map(|name| name.to_string()).collect(),
            tls,
            scoped_tokens: Vec::new(),
        };
        let running = start_with_listener(listener, backend.clone(), config)
            .await
            .expect("démarrage");
        Self { running, backend }
    }

    async fn start_with_backend(backend: Arc<MockBackend>, tokens: Vec<String>) -> Self {
        let listener = bind(0).await.expect("écoute");
        let config = ServerConfig {
            port: 0,
            tokens,
            allowed_tools: Vec::new(),
            tls: None,
            scoped_tokens: Vec::new(),
        };
        let running = start_with_listener(listener, backend.clone(), config)
            .await
            .expect("démarrage");
        Self { running, backend }
    }

    fn url(&self, path: &str) -> String {
        format!("{}{path}", self.running.url)
    }

    fn client() -> reqwest::Client {
        reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .expect("client")
    }

    fn last_options(&self) -> SamplingOptions {
        self.backend
            .last_options
            .lock()
            .expect("verrou")
            .clone()
            .expect("options enregistrées")
    }

    fn last_messages(&self) -> Vec<Message> {
        self.backend
            .last_messages
            .lock()
            .expect("verrou")
            .clone()
            .expect("messages enregistrés")
    }

    fn last_tools(&self) -> Vec<ToolDefinition> {
        self.backend
            .last_tools
            .lock()
            .expect("verrou")
            .clone()
            .expect("outils enregistrés")
    }

    async fn stop(self) {
        self.running.stop().await;
    }
}

fn sse_frames(body: &str) -> Vec<&str> {
    body.lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .collect()
}

#[tokio::test]
async fn health_is_reachable_without_token_and_announces_the_service() {
    let server = TestServer::start(Some("secret")).await;
    let response = TestServer::client()
        .get(server.url("/health"))
        .send()
        .await
        .expect("health");
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["status"], "ok");
    assert_eq!(body["service"], "glm-desktop");
    server.stop().await;
}

#[tokio::test]
async fn models_requires_the_configured_bearer_token() {
    let server = TestServer::start(Some("secret")).await;
    let client = TestServer::client();

    let missing = client
        .get(server.url("/v1/models"))
        .send()
        .await
        .expect("sans jeton");
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    let body: Value = missing.json().await.expect("json");
    assert_eq!(body["error"]["code"], "invalid_api_key");

    let wrong = client
        .get(server.url("/v1/models"))
        .bearer_auth("faux")
        .send()
        .await
        .expect("mauvais jeton");
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);

    let ok = client
        .get(server.url("/v1/models"))
        .bearer_auth("secret")
        .send()
        .await
        .expect("bon jeton");
    assert_eq!(ok.status(), StatusCode::OK);
    let body: Value = ok.json().await.expect("json");
    assert_eq!(body["object"], "list");
    assert_eq!(body["data"][0]["id"], "mock/echo");
    assert_eq!(body["data"][0]["owned_by"], "mock");
    assert_eq!(body["data"][0]["context_length"], 32_768);
    assert_eq!(body["data"][0]["vision"], true);
    assert_eq!(body["data"][0]["tools"], true);
    assert_eq!(body["data"][0]["embeddings"], false);
    assert_eq!(body["data"][0]["capabilities"]["vision"], true);
    assert_eq!(body["data"][0]["capabilities"]["tools"], true);
    assert_eq!(body["data"][0]["capabilities"]["embeddings"], false);
    server.stop().await;
}

#[tokio::test]
async fn models_expose_the_local_embedding_model_and_dimensions() {
    let server = TestServer::start(None).await;
    let body: Value = TestServer::client()
        .get(server.url("/v1/models"))
        .send()
        .await
        .expect("modèles")
        .json()
        .await
        .expect("json");
    let embedding = body["data"]
        .as_array()
        .expect("liste")
        .iter()
        .find(|entry| entry["id"] == EMBEDDING_MODEL_ID)
        .expect("entrée embeddings");
    assert_eq!(embedding["capabilities"]["embeddings"], true);
    assert_eq!(embedding["capabilities"]["tools"], false);
    assert_eq!(embedding["embedding_dimensions"], EMBEDDING_DIMENSIONS);
    assert_eq!(embedding["local"], true);
    server.stop().await;
}

#[tokio::test]
async fn without_a_token_local_requests_are_accepted() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .get(server.url("/v1/models"))
        .send()
        .await
        .expect("modèles");
    assert_eq!(response.status(), StatusCode::OK);
    server.stop().await;
}

#[tokio::test]
async fn non_local_clients_are_refused_without_a_token() {
    let backend = Arc::new(MockBackend::default());
    let state = ServerState {
        backend: backend.clone(),
        tokens: Vec::new(),
        allowed_tools: HashSet::new(),
        bind: "127.0.0.1:0".into(),
        usage: Mutex::new(HashMap::new()),
    };
    let remote = SocketAddr::from(([203, 0, 113, 7], 4242));
    let error = authorize(&state, &HeaderMap::new(), remote.ip()).expect_err("refus");
    assert_eq!(error.status, StatusCode::FORBIDDEN);

    let state = ServerState {
        backend,
        tokens: vec![TokenEntry {
            token: "secret".into(),
            label: "token-1".into(),
            scopes: SCOPES.iter().map(|scope| scope.to_string()).collect(),
        }],
        allowed_tools: HashSet::new(),
        bind: "127.0.0.1:0".into(),
        usage: Mutex::new(HashMap::new()),
    };
    let mut headers = HeaderMap::new();
    headers.insert("authorization", "Bearer secret".parse().expect("entête"));
    assert!(authorize(&state, &headers, remote.ip()).is_ok());
}

#[tokio::test]
async fn chat_completion_requires_a_token_when_configured() {
    let server = TestServer::start(Some("secret")).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Salut"}]
        }))
        .send()
        .await
        .expect("chat sans jeton");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert_eq!(body["error"]["code"], "invalid_api_key");
    server.stop().await;
}

#[tokio::test]
async fn chat_completion_returns_openai_json() {
    let server = TestServer::start(Some("secret")).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .bearer_auth("secret")
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Salut"}],
            "stream": false
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["object"], "chat.completion");
    assert!(body["id"].as_str().expect("id").starts_with("chatcmpl-"));
    assert!(body["created"].as_i64().expect("created") > 0);
    assert_eq!(body["model"], "mock/echo");
    assert_eq!(body["choices"][0]["index"], 0);
    assert_eq!(body["choices"][0]["message"]["role"], "assistant");
    assert_eq!(body["choices"][0]["message"]["content"], "Bonjour !");
    assert_eq!(body["choices"][0]["finish_reason"], "stop");
    assert_eq!(body["usage"]["prompt_tokens"], 7);
    assert_eq!(body["usage"]["completion_tokens"], 3);
    assert_eq!(body["usage"]["total_tokens"], 10);
    server.stop().await;
}

#[tokio::test]
async fn chat_stream_is_a_golden_openai_sse_sequence() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Salut"}],
            "stream": true
        }))
        .send()
        .await
        .expect("stream");
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
        .starts_with("text/event-stream"));
    let body = response.text().await.expect("corps");
    let frames = sse_frames(&body);
    assert_eq!(frames.last().copied(), Some("[DONE]"));
    let payloads: Vec<Value> = frames[..frames.len() - 1]
        .iter()
        .map(|frame| serde_json::from_str(frame).expect("JSON SSE"))
        .collect();
    assert_eq!(payloads.len(), 4);
    let id = payloads[0]["id"].as_str().expect("id");
    assert!(id.starts_with("chatcmpl-"));
    let created = payloads[0]["created"].as_i64().expect("created");
    let mut content = String::new();
    for payload in &payloads {
        assert_eq!(payload["id"], id);
        assert_eq!(payload["created"], created);
        assert_eq!(payload["object"], "chat.completion.chunk");
        assert_eq!(payload["model"], "mock/echo");
    }
    assert_eq!(payloads[0]["choices"][0]["delta"]["role"], "assistant");
    assert_eq!(payloads[0]["choices"][0]["delta"]["content"], "");
    assert_eq!(payloads[1]["choices"][0]["delta"]["content"], "Bonjour");
    assert_eq!(payloads[2]["choices"][0]["delta"]["content"], " !");
    assert!(payloads[1]["choices"][0]["finish_reason"].is_null());
    assert_eq!(payloads[3]["choices"][0]["finish_reason"], "stop");
    assert_eq!(payloads[3]["usage"]["prompt_tokens"], 7);
    assert_eq!(payloads[3]["usage"]["completion_tokens"], 3);
    assert_eq!(payloads[3]["usage"]["total_tokens"], 10);
    for payload in &payloads[..3] {
        content.push_str(
            payload["choices"][0]["delta"]["content"]
                .as_str()
                .unwrap_or(""),
        );
    }
    assert_eq!(content, "Bonjour !");
    server.stop().await;
}

#[tokio::test]
async fn sampling_options_are_forwarded_to_the_backend() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Salut"}],
            "temperature": 0.25,
            "top_p": 0.75,
            "max_tokens": 64,
            "stop": ["FIN", "STOP"],
            "seed": 42,
            "presence_penalty": 0.5,
            "frequency_penalty": -0.25
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::OK);
    let options = server.last_options();
    assert_eq!(options.temperature, Some(0.25));
    assert_eq!(options.top_p, Some(0.75));
    assert_eq!(options.max_tokens, Some(64));
    assert_eq!(options.stop, vec!["FIN".to_string(), "STOP".to_string()]);
    assert_eq!(options.seed, Some(42));
    assert_eq!(options.presence_penalty, Some(0.5));
    assert_eq!(options.frequency_penalty, Some(-0.25));
    server.stop().await;
}

#[tokio::test]
async fn invalid_sampling_values_are_rejected_with_the_parameter_name() {
    let server = TestServer::start(None).await;
    let client = TestServer::client();
    let cases = [
        (json!({"temperature": 2.5}), "temperature"),
        (json!({"temperature": "chaud"}), "temperature"),
        (json!({"top_p": -0.1}), "top_p"),
        (json!({"max_tokens": 0}), "max_tokens"),
        (json!({"max_tokens": 1.5}), "max_tokens"),
        (json!({"seed": 1.5}), "seed"),
        (json!({"presence_penalty": 2.5}), "presence_penalty"),
        (json!({"frequency_penalty": -3}), "frequency_penalty"),
        (json!({"stop": 7}), "stop"),
        (json!({"stop": [""]}), "stop"),
        (json!({"stop": ["a", "b", "c", "d", "e"]}), "stop"),
    ];
    for (extra, param) in cases {
        let mut body = json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Salut"}]
        });
        for (key, value) in extra.as_object().expect("objet") {
            body[key] = value.clone();
        }
        let response = client
            .post(server.url("/v1/chat/completions"))
            .json(&body)
            .send()
            .await
            .expect("chat");
        assert_eq!(
            response.status(),
            StatusCode::BAD_REQUEST,
            "cas {param} : {body}"
        );
        let error: Value = response.json().await.expect("json");
        assert_eq!(error["error"]["type"], "invalid_request_error");
        assert_eq!(error["error"]["code"], "invalid_parameter_value");
        assert_eq!(error["error"]["param"], param);
        assert!(error["error"]["message"].is_string());
    }
    server.stop().await;
}

#[tokio::test]
async fn unsupported_sampling_parameters_are_rejected_not_ignored() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/no-seed",
            "messages": [{"role": "user", "content": "Salut"}],
            "seed": 42
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert_eq!(body["error"]["code"], "unsupported_parameter");
    assert_eq!(body["error"]["param"], "seed");
    assert!(body["error"]["message"]
        .as_str()
        .expect("message")
        .contains("seed"));
    server.stop().await;
}

#[tokio::test]
async fn provider_rate_limits_map_to_429() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/rate-limit",
            "messages": [{"role": "user", "content": "Salut"}]
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["error"]["type"], "rate_limit_error");
    assert_eq!(body["error"]["code"], "rate_limit_exceeded");
    assert!(body["error"]["message"]
        .as_str()
        .expect("message")
        .contains("Limite de débit"));
    server.stop().await;
}

#[tokio::test]
async fn errors_use_the_exact_openai_json_shape() {
    let server = TestServer::start(None).await;
    let client = TestServer::client();

    let invalid = client
        .post(server.url("/v1/chat/completions"))
        .header("content-type", "application/json")
        .body("{not json")
        .send()
        .await
        .expect("invalide");
    assert_eq!(invalid.status(), StatusCode::BAD_REQUEST);
    let body: Value = invalid.json().await.expect("json");
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert!(body["error"]["param"].is_null());
    assert!(body["error"]["code"].is_null());
    assert!(body["error"]["message"].is_string());

    let missing_model = client
        .post(server.url("/v1/chat/completions"))
        .json(&json!({"messages": [{"role": "user", "content": "x"}]}))
        .send()
        .await
        .expect("modèle absent");
    assert_eq!(missing_model.status(), StatusCode::BAD_REQUEST);

    let unknown = client
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/absent",
            "messages": [{"role": "user", "content": "x"}]
        }))
        .send()
        .await
        .expect("modèle inconnu");
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    let body: Value = unknown.json().await.expect("json");
    assert_eq!(body["error"]["code"], "model_not_found");
    assert_eq!(body["error"]["param"], "model");
    assert_eq!(body["error"]["type"], "invalid_request_error");

    let empty = client
        .post(server.url("/v1/chat/completions"))
        .json(&json!({"model": "mock/echo", "messages": []}))
        .send()
        .await
        .expect("messages vides");
    assert_eq!(empty.status(), StatusCode::BAD_REQUEST);

    let stream_error = client
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/stream-error",
            "messages": [{"role": "user", "content": "x"}],
            "stream": true
        }))
        .send()
        .await
        .expect("erreur streamée");
    let body = stream_error.text().await.expect("corps");
    assert!(body.contains("panne simulée"), "corps : {body}");
    assert!(body.contains("upstream_error"));
    server.stop().await;
}

#[tokio::test]
async fn completions_bridge_maps_a_prompt_to_a_chat() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/completions"))
        .json(&json!({
            "model": "mock/echo",
            "prompt": "Bonjour",
            "temperature": 0.5
        }))
        .send()
        .await
        .expect("completion");
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["object"], "text_completion");
    assert_eq!(body["choices"][0]["text"], "Bonjour !");
    assert_eq!(server.last_options().temperature, Some(0.5));
    server.stop().await;
}

#[tokio::test]
async fn embeddings_round_trip_dimensions_usage_and_indexes() {
    let server = TestServer::start(Some("secret")).await;
    let client = TestServer::client();
    let response = client
        .post(server.url("/v1/embeddings"))
        .bearer_auth("secret")
        .json(&json!({
            "model": EMBEDDING_MODEL_ID,
            "input": ["Bonjour", "le monde"]
        }))
        .send()
        .await
        .expect("embeddings");
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["object"], "list");
    assert_eq!(body["model"], EMBEDDING_MODEL_ID);
    assert_eq!(body["data"].as_array().expect("data").len(), 2);
    assert_eq!(body["data"][0]["object"], "embedding");
    assert_eq!(body["data"][0]["index"], 0);
    assert_eq!(body["data"][1]["index"], 1);
    let first = body["data"][0]["embedding"].as_array().expect("vecteur");
    assert_eq!(first.len(), EMBEDDING_DIMENSIONS);
    let norm: f64 = first
        .iter()
        .map(|value| {
            let value = value.as_f64().expect("nombre");
            value * value
        })
        .sum::<f64>()
        .sqrt();
    assert!((norm - 1.0).abs() < 1e-5, "norme : {norm}");
    assert_eq!(body["usage"]["prompt_tokens"], 4);
    assert_eq!(body["usage"]["total_tokens"], 4);
    server.stop().await;
}

#[tokio::test]
async fn embeddings_can_be_truncated_and_renormalized() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/embeddings"))
        .json(&json!({
            "model": EMBEDDING_MODEL_ALIAS,
            "input": "Bonjour",
            "dimensions": 2
        }))
        .send()
        .await
        .expect("embeddings");
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.expect("json");
    let vector = body["data"][0]["embedding"].as_array().expect("vecteur");
    assert_eq!(vector.len(), 2);
    assert!((vector[0].as_f64().expect("x") - 0.6).abs() < 1e-5);
    assert!((vector[1].as_f64().expect("y") - 0.8).abs() < 1e-5);
    let norm = (0.6f64 * 0.6 + 0.8 * 0.8).sqrt();
    assert!((norm - 1.0).abs() < 1e-9);

    let again = TestServer::client()
        .post(server.url("/v1/embeddings"))
        .json(&json!({
            "model": EMBEDDING_MODEL_ID,
            "input": "Bonjour",
            "dimensions": 64
        }))
        .send()
        .await
        .expect("embeddings 64");
    let body: Value = again.json().await.expect("json");
    assert_eq!(
        body["data"][0]["embedding"]
            .as_array()
            .expect("vecteur")
            .len(),
        64
    );
    server.stop().await;
}

#[tokio::test]
async fn embeddings_reject_invalid_requests_like_openai() {
    let server = TestServer::start(None).await;
    let client = TestServer::client();

    let unknown = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({"model": "inconnu", "input": "x"}))
        .send()
        .await
        .expect("modèle inconnu");
    assert_eq!(unknown.status(), StatusCode::NOT_FOUND);
    let body: Value = unknown.json().await.expect("json");
    assert_eq!(body["error"]["code"], "model_not_found");

    let missing_model = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({"input": "x"}))
        .send()
        .await
        .expect("sans modèle");
    assert_eq!(missing_model.status(), StatusCode::BAD_REQUEST);

    let wrong_model_type = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({"model": 42, "input": "x"}))
        .send()
        .await
        .expect("modèle non textuel");
    assert_eq!(wrong_model_type.status(), StatusCode::BAD_REQUEST);
    let body: Value = wrong_model_type.json().await.expect("json");
    assert_eq!(body["error"]["param"], "model");
    assert_eq!(body["error"]["code"], "invalid_parameter_value");

    for dimensions in [json!(-1), json!(1.5), json!(0), json!(257)] {
        let response = client
            .post(server.url("/v1/embeddings"))
            .json(&json!({
                "model": EMBEDDING_MODEL_ID,
                "input": "x",
                "dimensions": dimensions
            }))
            .send()
            .await
            .expect("dimensions");
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body: Value = response.json().await.expect("json");
        assert_eq!(body["error"]["code"], "invalid_parameter_value");
        assert_eq!(body["error"]["param"], "dimensions");
    }

    let empty = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({"model": EMBEDDING_MODEL_ID, "input": []}))
        .send()
        .await
        .expect("vide");
    assert_eq!(empty.status(), StatusCode::BAD_REQUEST);

    let bad_input = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({"model": EMBEDDING_MODEL_ID, "input": [1, 2]}))
        .send()
        .await
        .expect("entrées non textuelles");
    assert_eq!(bad_input.status(), StatusCode::BAD_REQUEST);

    let oversized_entry = "x".repeat(8_193);
    let oversized_input = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({"model": EMBEDDING_MODEL_ID, "input": oversized_entry}))
        .send()
        .await
        .expect("entrée trop longue");
    assert_eq!(oversized_input.status(), StatusCode::BAD_REQUEST);
    let body: Value = oversized_input.json().await.expect("json");
    assert_eq!(body["error"]["param"], "input");
    assert_eq!(body["error"]["code"], "invalid_parameter_value");

    let too_many: Vec<String> = (0..65).map(|index| format!("entrée {index}")).collect();
    let oversized = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({"model": EMBEDDING_MODEL_ID, "input": too_many}))
        .send()
        .await
        .expect("trop d'entrées");
    assert_eq!(oversized.status(), StatusCode::BAD_REQUEST);

    let base64 = client
        .post(server.url("/v1/embeddings"))
        .json(&json!({
            "model": EMBEDDING_MODEL_ID,
            "input": "x",
            "encoding_format": "base64"
        }))
        .send()
        .await
        .expect("format");
    assert_eq!(base64.status(), StatusCode::BAD_REQUEST);
    let body: Value = base64.json().await.expect("json");
    assert_eq!(body["error"]["code"], "unsupported_parameter");
    assert_eq!(body["error"]["param"], "encoding_format");
    server.stop().await;
}

#[tokio::test]
async fn embeddings_require_the_bearer_token() {
    let server = TestServer::start(Some("secret")).await;
    let response = TestServer::client()
        .post(server.url("/v1/embeddings"))
        .json(&json!({"model": EMBEDDING_MODEL_ID, "input": "x"}))
        .send()
        .await
        .expect("embeddings sans jeton");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    server.stop().await;
}

#[tokio::test]
async fn an_occupied_port_is_reported_and_the_server_can_stop() {
    let blocker = bind(0).await.expect("écoute de blocage");
    let port = blocker.local_addr().expect("adresse").port();
    let error = start(
        Arc::new(MockBackend::default()),
        ServerConfig {
            port,
            tokens: Vec::new(),
            allowed_tools: Vec::new(),
            tls: None,
            scoped_tokens: Vec::new(),
        },
    )
    .await
    .expect_err("port occupé");
    assert!(matches!(error, ServerError::PortInUse(_)));
    drop(blocker);

    let server = TestServer::start(None).await;
    let url = server.url("/health");
    let client = TestServer::client();
    assert!(client.get(&url).send().await.is_ok());
    server.stop().await;
    let after = client.get(&url).send().await;
    assert!(after.is_err(), "le serveur doit être arrêté");
}

#[test]
fn rejects_privileged_ports_and_generates_tokens() {
    assert!(matches!(
        validate_port(80),
        Err(ServerError::InvalidPort(80))
    ));
    assert_eq!(validate_port(8765).expect("port"), 8765);
    let token = generate_token();
    assert!(token.starts_with("sk-glm-"));
    assert!(token.len() >= 40);
    assert_ne!(token, generate_token());
}

#[test]
fn dedupes_models_by_identifier() {
    let entries = vec![
        ModelEntry::new("p", "P", "m", true),
        ModelEntry::new("p", "P", "m", true),
    ];
    assert_eq!(dedupe_models(entries).len(), 1);
}

#[test]
fn truncates_and_normalizes_vectors() {
    let vector = vec![0.0, 3.0, 4.0, 0.0];
    assert_eq!(truncate_and_normalize(&vector, 3), vec![0.0, 0.6, 0.8]);
    assert_eq!(truncate_and_normalize(&vector, 256).len(), 4);
}

#[test]
fn estimates_tokens_like_the_rag() {
    assert_eq!(estimated_tokens(&["Bonjour".into()]), 2);
    assert_eq!(estimated_tokens(&["a".into(), "bb".into()]), 2);
    assert_eq!(estimated_tokens(&["".into()]), 1);
}

// ---- Outils / function calling (v2.2.0) -------------------------------

fn read_file_tool() -> Value {
    json!({
        "type": "function",
        "function": {
            "name": "read_file",
            "description": "Lit un fichier texte.",
            "parameters": {
                "type": "object",
                "properties": { "path": { "type": "string" } },
                "required": ["path"]
            }
        }
    })
}

#[tokio::test]
async fn tools_are_refused_until_an_allowlist_is_configured() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Lis notes.txt"}],
            "tools": [read_file_tool()]
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["error"]["code"], "tools_not_enabled");
    assert_eq!(body["error"]["param"], "tools");
    assert_eq!(body["error"]["type"], "invalid_request_error");
    assert!(body["error"]["message"]
        .as_str()
        .expect("message")
        .contains("allowlist"));
    server.stop().await;
}

#[tokio::test]
async fn tool_calls_are_returned_as_openai_json() {
    let server = TestServer::start_with_tools(None, &["read_file"]).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/tools",
            "messages": [{"role": "user", "content": "Lis notes.txt"}],
            "tools": [read_file_tool()]
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["object"], "chat.completion");
    assert!(body["id"].as_str().expect("id").starts_with("chatcmpl-"));
    assert_eq!(body["model"], "mock/tools");
    assert_eq!(body["choices"][0]["finish_reason"], "tool_calls");
    let message = &body["choices"][0]["message"];
    assert_eq!(message["role"], "assistant");
    assert!(message["content"].is_null());
    let calls = message["tool_calls"].as_array().expect("tool_calls");
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0]["id"], "call_read_1");
    assert_eq!(calls[0]["type"], "function");
    assert_eq!(calls[0]["function"]["name"], "read_file");
    assert_eq!(
        calls[0]["function"]["arguments"],
        "{\"path\":\"notes.txt\"}"
    );
    assert_eq!(body["usage"]["prompt_tokens"], 11);
    assert_eq!(body["usage"]["completion_tokens"], 5);
    assert_eq!(body["usage"]["total_tokens"], 16);

    let tools = server.last_tools();
    assert_eq!(tools.len(), 1);
    assert_eq!(tools[0].name, "read_file");
    assert_eq!(tools[0].parameters["type"], "object");
    assert_eq!(tools[0].parameters["properties"]["path"]["type"], "string");
    server.stop().await;
}

#[tokio::test]
async fn tool_calls_are_streamed_with_the_openai_golden_sequence() {
    let server = TestServer::start_with_tools(None, &["read_file"]).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/tools",
            "messages": [{"role": "user", "content": "Lis notes.txt"}],
            "stream": true,
            "tools": [read_file_tool()]
        }))
        .send()
        .await
        .expect("stream");
    assert_eq!(response.status(), StatusCode::OK);
    let body = response.text().await.expect("corps");
    let frames = sse_frames(&body);
    assert_eq!(frames.last().copied(), Some("[DONE]"));
    let payloads: Vec<Value> = frames[..frames.len() - 1]
        .iter()
        .map(|frame| serde_json::from_str(frame).expect("JSON SSE"))
        .collect();
    assert_eq!(payloads.len(), 3, "rôle, tool_call, fin");
    let id = payloads[0]["id"].as_str().expect("id");
    let created = payloads[0]["created"].as_i64().expect("created");
    for payload in &payloads {
        assert_eq!(payload["id"], id);
        assert_eq!(payload["created"], created);
        assert_eq!(payload["object"], "chat.completion.chunk");
        assert_eq!(payload["model"], "mock/tools");
    }
    assert_eq!(payloads[0]["choices"][0]["delta"]["role"], "assistant");
    assert!(payloads[0]["choices"][0]["finish_reason"].is_null());

    let delta = &payloads[1]["choices"][0]["delta"]["tool_calls"][0];
    assert_eq!(delta["index"], 0);
    assert_eq!(delta["id"], "call_read_1");
    assert_eq!(delta["type"], "function");
    assert_eq!(delta["function"]["name"], "read_file");
    assert_eq!(delta["function"]["arguments"], "{\"path\":\"notes.txt\"}");
    assert!(payloads[1]["choices"][0]["finish_reason"].is_null());

    assert_eq!(payloads[2]["choices"][0]["finish_reason"], "tool_calls");
    assert_eq!(payloads[2]["usage"]["prompt_tokens"], 11);
    assert_eq!(payloads[2]["usage"]["completion_tokens"], 5);
    server.stop().await;
}

#[tokio::test]
async fn tool_result_turn_is_forwarded_with_ids_and_names() {
    let server = TestServer::start_with_tools(None, &["read_file"]).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [
                {"role": "system", "content": "Tu es un assistant."},
                {"role": "user", "content": "Lis notes.txt"},
                {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "call_read_1",
                        "type": "function",
                        "function": {
                            "name": "read_file",
                            "arguments": "{\"path\":\"notes.txt\"}"
                        }
                    }]
                },
                {
                    "role": "tool",
                    "tool_call_id": "call_read_1",
                    "name": "read_file",
                    "content": "contenu du fichier"
                }
            ],
            "tools": [read_file_tool()]
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::OK);
    let messages = server.last_messages();
    assert_eq!(messages.len(), 4);
    assert_eq!(messages[0].role, glm_llm::Role::System);
    assert_eq!(messages[1].role, glm_llm::Role::User);
    let assistant = &messages[2];
    assert_eq!(assistant.role, glm_llm::Role::Assistant);
    assert_eq!(assistant.tool_calls.len(), 1);
    assert_eq!(assistant.tool_calls[0].id, "call_read_1");
    assert_eq!(assistant.tool_calls[0].name, "read_file");
    assert_eq!(assistant.tool_calls[0].arguments["path"], "notes.txt");
    let result = &messages[3];
    assert_eq!(result.role, glm_llm::Role::Tool);
    assert_eq!(result.tool_call_id.as_deref(), Some("call_read_1"));
    assert_eq!(result.tool_name.as_deref(), Some("read_file"));
    assert_eq!(result.content, "contenu du fichier");
    assert_eq!(server.last_tools().len(), 1);
    server.stop().await;
}

#[tokio::test]
async fn unknown_and_blocked_tools_are_rejected() {
    let server = TestServer::start_with_tools(None, &["read_file"]).await;
    let client = TestServer::client();

    let not_allowed = client
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Liste"}],
            "tools": [{
                "type": "function",
                "function": { "name": "list_files", "parameters": { "type": "object" } }
            }]
        }))
        .send()
        .await
        .expect("outil non autorisé");
    assert_eq!(not_allowed.status(), StatusCode::BAD_REQUEST);
    let body: Value = not_allowed.json().await.expect("json");
    assert_eq!(body["error"]["code"], "tool_not_allowed");
    assert!(body["error"]["message"]
        .as_str()
        .expect("message")
        .contains("list_files"));

    let blocked = client
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Exécute"}],
            "tools": [{
                "type": "function",
                "function": { "name": "run_shell", "parameters": { "type": "object" } }
            }]
        }))
        .send()
        .await
        .expect("outil bloqué");
    assert_eq!(blocked.status(), StatusCode::BAD_REQUEST);
    let body: Value = blocked.json().await.expect("json");
    assert_eq!(body["error"]["code"], "tool_blocked");
    assert!(body["error"]["message"]
        .as_str()
        .expect("message")
        .contains("run_shell"));
    server.stop().await;

    // Même si une configuration contourne `parse_tool_allowlist`, le serveur
    // refuse toujours l'outil bloqué (liste noire non contournable).
    let bypass = TestServer::start_with_tools(None, &["read_file", "run_shell"]).await;
    let response = TestServer::client()
        .post(bypass.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Exécute"}],
            "tools": [{
                "type": "function",
                "function": { "name": "run_shell", "parameters": { "type": "object" } }
            }]
        }))
        .send()
        .await
        .expect("contournement");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["error"]["code"], "tool_blocked");
    bypass.stop().await;
}

#[tokio::test]
async fn malformed_tools_are_rejected_explicitly() {
    let server = TestServer::start_with_tools(None, &["read_file", "list_files"]).await;
    let client = TestServer::client();

    let duplicate = json!([
        read_file_tool(),
        { "type": "function", "function": { "name": "read_file", "parameters": { "type": "object" } } }
    ]);
    let array_schema = json!([{
        "type": "function",
        "function": { "name": "read_file", "parameters": { "type": "array" } }
    }]);
    let string_schema = json!([{
        "type": "function",
        "function": { "name": "read_file", "parameters": "objet" }
    }]);
    let unknown_field = json!([{
        "type": "function",
        "function": { "name": "read_file", "parameters": { "type": "object" }, "strict": true }
    }]);
    let unknown_tool_field = json!([{
        "type": "function",
        "function": { "name": "read_file", "parameters": { "type": "object" } },
        "cache": true
    }]);
    let wrong_type = json!([{
        "type": "code_interpreter",
        "function": { "name": "read_file", "parameters": { "type": "object" } }
    }]);
    let mut many = Vec::new();
    for index in 0..33 {
        many.push(json!({
            "type": "function",
            "function": {
                "name": format!("tool_{index}"),
                "parameters": { "type": "object" }
            }
        }));
    }
    let large = json!([{
        "type": "function",
        "function": {
            "name": "read_file",
            "parameters": {
                "type": "object",
                "properties": {
                    "path": { "type": "string", "description": "x".repeat(40_000) },
                    "other": { "type": "string", "description": "y".repeat(40_000) }
                }
            }
        }
    }]);

    let cases: Vec<(&str, Value)> = vec![
        ("chaîne", json!("read_file")),
        ("entrée non objet", json!([true])),
        (
            "type manquant",
            json!([{"function": {"name": "read_file"}}]),
        ),
        ("function manquante", json!([{"type": "function"}])),
        (
            "nom manquant",
            json!([{"type": "function", "function": {"parameters": {"type": "object"}}}]),
        ),
        (
            "nom invalide",
            json!([{"type": "function", "function": {"name": "read file"}}]),
        ),
        ("nom en double", duplicate),
        ("schéma tableau", array_schema),
        ("schéma chaîne", string_schema),
        ("champ inconnu", unknown_field),
        ("champ outil inconnu", unknown_tool_field),
        ("type non supporté", wrong_type),
        ("plus de 32 outils", Value::Array(many)),
        ("plus de 64 Kio", large),
    ];
    for (label, tools) in cases {
        let response = client
            .post(server.url("/v1/chat/completions"))
            .json(&json!({
                "model": "mock/echo",
                "messages": [{"role": "user", "content": "Lis"}],
                "tools": tools
            }))
            .send()
            .await
            .expect("chat");
        assert_eq!(
            response.status(),
            StatusCode::BAD_REQUEST,
            "cas {label} : doit être refusé"
        );
        let body: Value = response.json().await.expect("json");
        assert_eq!(
            body["error"]["type"], "invalid_request_error",
            "cas {label}"
        );
        assert!(
            body["error"]["code"].as_str().is_some(),
            "cas {label} : code attendu"
        );
        assert!(
            body["error"]["message"].as_str().is_some(),
            "cas {label} : message attendu"
        );
    }
    server.stop().await;
}

#[tokio::test]
async fn tool_choice_is_validated_and_none_hides_tools() {
    let server = TestServer::start_with_tools(None, &["read_file"]).await;
    let client = TestServer::client();
    let body = |choice: Value| {
        json!({
            "model": "mock/echo",
            "messages": [{"role": "user", "content": "Lis notes.txt"}],
            "tools": [read_file_tool()],
            "tool_choice": choice
        })
    };

    let auto = client
        .post(server.url("/v1/chat/completions"))
        .json(&body(json!("auto")))
        .send()
        .await
        .expect("auto");
    assert_eq!(auto.status(), StatusCode::OK);
    assert_eq!(server.last_tools().len(), 1);

    let none = client
        .post(server.url("/v1/chat/completions"))
        .json(&body(json!("none")))
        .send()
        .await
        .expect("none");
    assert_eq!(none.status(), StatusCode::OK);
    assert!(server.last_tools().is_empty());

    let required = client
        .post(server.url("/v1/chat/completions"))
        .json(&body(json!("required")))
        .send()
        .await
        .expect("required");
    assert_eq!(required.status(), StatusCode::BAD_REQUEST);
    let error: Value = required.json().await.expect("json");
    assert_eq!(error["error"]["code"], "unsupported_parameter");
    assert_eq!(error["error"]["param"], "tool_choice");

    let forced = client
        .post(server.url("/v1/chat/completions"))
        .json(&body(json!({
            "type": "function",
            "function": { "name": "read_file" }
        })))
        .send()
        .await
        .expect("forcé");
    assert_eq!(forced.status(), StatusCode::BAD_REQUEST);
    let error: Value = forced.json().await.expect("json");
    assert_eq!(error["error"]["code"], "unsupported_parameter");

    let unknown = client
        .post(server.url("/v1/chat/completions"))
        .json(&body(json!("bogus")))
        .send()
        .await
        .expect("inconnu");
    assert_eq!(unknown.status(), StatusCode::BAD_REQUEST);
    let error: Value = unknown.json().await.expect("json");
    assert_eq!(error["error"]["code"], "invalid_parameter_value");
    assert_eq!(error["error"]["param"], "tool_choice");
    server.stop().await;
}

#[tokio::test]
async fn tool_messages_require_a_tool_call_id() {
    let server = TestServer::start(None).await;
    let response = TestServer::client()
        .post(server.url("/v1/chat/completions"))
        .json(&json!({
            "model": "mock/echo",
            "messages": [
                {"role": "user", "content": "Lis"},
                {"role": "tool", "content": "résultat sans identifiant"}
            ]
        }))
        .send()
        .await
        .expect("chat");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let error: Value = response.json().await.expect("json");
    assert_eq!(error["error"]["code"], "invalid_parameter_value");
    assert_eq!(error["error"]["param"], "messages");
    server.stop().await;
}

#[tokio::test]
async fn multiple_bearer_tokens_allow_rotation_without_downtime() {
    let server =
        TestServer::start_with_tokens(&["ancien-jeton", "nouveau-jeton", "ancien-jeton"]).await;
    let client = TestServer::client();
    for token in ["ancien-jeton", "nouveau-jeton"] {
        let response = client
            .get(server.url("/v1/models"))
            .bearer_auth(token)
            .send()
            .await
            .expect("modèles");
        assert_eq!(response.status(), StatusCode::OK, "jeton {token}");
    }
    let wrong = client
        .get(server.url("/v1/models"))
        .bearer_auth("revoque")
        .send()
        .await
        .expect("jeton invalide");
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    let missing = client
        .get(server.url("/v1/models"))
        .send()
        .await
        .expect("sans jeton");
    assert_eq!(missing.status(), StatusCode::UNAUTHORIZED);
    server.stop().await;
}

const TEST_TLS_CERT: &[u8] = include_bytes!("../tests/fixtures/tls-cert.pem");
const TEST_TLS_KEY: &[u8] = include_bytes!("../tests/fixtures/tls-key.pem");

#[tokio::test]
async fn serves_https_with_the_configured_pem_pair_and_keeps_auth() {
    let server = TestServer::start_with_config(
        vec!["secret-tls".into()],
        &[],
        Some(TlsConfig {
            cert_pem: TEST_TLS_CERT.to_vec(),
            key_pem: TEST_TLS_KEY.to_vec(),
        }),
    )
    .await;
    assert!(
        server.running.url.starts_with("https://127.0.0.1:"),
        "{}",
        server.running.url
    );
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .danger_accept_invalid_certs(true)
        .build()
        .expect("client TLS");
    let health = client
        .get(server.url("/health"))
        .send()
        .await
        .expect("health TLS");
    assert_eq!(health.status(), StatusCode::OK);
    let unauthorized = client
        .get(server.url("/v1/models"))
        .send()
        .await
        .expect("sans jeton TLS");
    assert_eq!(unauthorized.status(), StatusCode::UNAUTHORIZED);
    let ok = client
        .get(server.url("/v1/models"))
        .bearer_auth("secret-tls")
        .send()
        .await
        .expect("modèles TLS");
    assert_eq!(ok.status(), StatusCode::OK);
    server.stop().await;
}

#[tokio::test]
async fn invalid_tls_material_is_rejected_before_starting() {
    let error = start_with_listener(
        bind(0).await.expect("écoute"),
        Arc::new(MockBackend::default()),
        ServerConfig {
            port: 0,
            tokens: Vec::new(),
            allowed_tools: Vec::new(),
            scoped_tokens: Vec::new(),
            tls: Some(TlsConfig {
                cert_pem: b"pas un certificat".to_vec(),
                key_pem: b"pas une cle".to_vec(),
            }),
        },
    )
    .await
    .expect_err("TLS invalide");
    assert!(matches!(error, ServerError::Tls(_)), "{error}");
}

#[test]
fn scoped_token_parser_validates_scopes_and_token() {
    let parsed = parse_scoped_token("read,write:secret").expect("parse");
    assert_eq!(parsed.token, "secret");
    assert_eq!(parsed.scopes, vec!["read", "write"]);
    assert!(parse_scoped_token("read,telepathie:secret").is_err());
    assert!(parse_scoped_token("read:").is_err());
    assert!(parse_scoped_token("secret").is_err());
    assert!(parse_scoped_token(":secret").is_err());
}

#[tokio::test]
async fn scoped_tokens_restrict_routes_and_usage_is_per_token() {
    let server = TestServer::start_with_scoped(vec![
        ScopedToken {
            token: "read-only-token".into(),
            scopes: vec!["read".into()],
        },
        ScopedToken {
            token: "writer-token".into(),
            scopes: vec!["write".into()],
        },
        ScopedToken {
            token: "mission-token".into(),
            scopes: vec!["read".into(), "missions".into()],
        },
    ])
    .await;
    let client = TestServer::client();

    // read peut lister les modèles et les endpoints étendus.
    let models = client
        .get(server.url("/v1/models"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("models");
    assert_eq!(models.status(), StatusCode::OK);

    // read ne peut pas lancer de génération.
    let forbidden = client
        .post(server.url("/v1/chat/completions"))
        .bearer_auth("read-only-token")
        .json(&json!({"model": "mock/echo", "messages": [{"role": "user", "content": "x"}]}))
        .send()
        .await
        .expect("chat");
    assert_eq!(forbidden.status(), StatusCode::FORBIDDEN);

    // write peut générer mais pas lire les missions.
    let chat = client
        .post(server.url("/v1/chat/completions"))
        .bearer_auth("writer-token")
        .json(&json!({"model": "mock/echo", "messages": [{"role": "user", "content": "x"}]}))
        .send()
        .await
        .expect("chat write");
    assert_eq!(chat.status(), StatusCode::OK);
    let missions_forbidden = client
        .get(server.url("/v1/missions"))
        .bearer_auth("writer-token")
        .send()
        .await
        .expect("missions");
    assert_eq!(missions_forbidden.status(), StatusCode::FORBIDDEN);

    // Endpoints étendus avec scope read / missions.
    for path in [
        "/v1/missions",
        "/v1/automations",
        "/v1/code/search?q=alpha",
        "/v1/rag/search?q=test",
    ] {
        let response = client
            .get(server.url(path))
            .bearer_auth("mission-token")
            .send()
            .await
            .expect(path);
        assert_eq!(response.status(), StatusCode::OK, "{path}");
        let payload: Value = response.json().await.expect("json");
        assert!(payload.is_object(), "{path} : {payload}");
    }
    let created = client
        .post(server.url("/v1/missions"))
        .bearer_auth("mission-token")
        .json(&json!({"goal": "But", "repo": "/repo"}))
        .send()
        .await
        .expect("create mission");
    assert_eq!(created.status(), StatusCode::OK);
    let queued = client
        .post(server.url("/v1/missions"))
        .bearer_auth("mission-token")
        .json(&json!({"goal": "queued", "repo": "/repo"}))
        .send()
        .await
        .expect("queued mission");
    assert_eq!(queued.status(), StatusCode::ACCEPTED);
    let queued: Value = queued.json().await.expect("queued json");
    assert_eq!(queued.get("queued").and_then(Value::as_bool), Some(true));
    assert_eq!(
        queued.get("requestId").and_then(Value::as_str),
        Some("req-queued")
    );
    let created_read = client
        .post(server.url("/v1/missions"))
        .bearer_auth("read-only-token")
        .json(&json!({"goal": "But", "repo": "/repo"}))
        .send()
        .await
        .expect("create mission read");
    assert_eq!(created_read.status(), StatusCode::FORBIDDEN);

    let run = client
        .post(server.url("/v1/automations/auto-1/run"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("run automation");
    assert_eq!(run.status(), StatusCode::OK);
    let run_forbidden = client
        .post(server.url("/v1/automations/auto-1/run"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("run forbidden");
    assert_eq!(run_forbidden.status(), StatusCode::FORBIDDEN);

    let usage = client
        .get(server.url("/v1/usage"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("usage");
    assert_eq!(usage.status(), StatusCode::OK);
    let usage: Value = usage.json().await.expect("usage json");
    let tokens = usage
        .get("tokens")
        .and_then(Value::as_array)
        .expect("tokens");
    let writer = tokens
        .iter()
        .find(|entry| entry.get("label").and_then(Value::as_str) == Some("token-2"))
        .expect("writer token");
    assert!(
        writer
            .get("chatRequests")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            >= 1
    );
    assert!(writer.get("requests").and_then(Value::as_u64).unwrap_or(0) >= 1);
    assert!(
        writer
            .get("endpoints")
            .and_then(|value| value.get("/v1/chat/completions"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
            >= 1
    );
    let reader = tokens
        .iter()
        .find(|entry| entry.get("label").and_then(Value::as_str) == Some("token-1"))
        .expect("reader token");
    assert!(
        reader
            .get("endpoints")
            .and_then(|value| value.get("/v1/models"))
            .and_then(Value::as_u64)
            .unwrap_or(0)
            >= 1
    );
    assert!(tokens.iter().all(|entry| entry.get("token").is_none()));

    let not_implemented = client
        .post(server.url("/v1/missions"))
        .bearer_auth("mission-token")
        .json(&json!({"goal": "not-implemented", "repo": "/repo"}))
        .send()
        .await
        .expect("mission 501");
    assert_eq!(not_implemented.status(), StatusCode::NOT_IMPLEMENTED);
    let payload: Value = not_implemented.json().await.expect("json 501");
    assert_eq!(
        payload
            .get("error")
            .and_then(|value| value.get("code"))
            .and_then(Value::as_str),
        Some("not_implemented")
    );

    // Nouveaux endpoints de détail/annulation/automatisation.
    for path in ["/v1/missions/m1", "/v1/automations/auto-1"] {
        let detail = client
            .get(server.url(path))
            .bearer_auth("read-only-token")
            .send()
            .await
            .expect(path);
        assert_eq!(detail.status(), StatusCode::OK, "{path}");
        let missing = client
            .get(server.url(&path.replace("m1", "inconnue").replace("auto-1", "inconnue")))
            .bearer_auth("read-only-token")
            .send()
            .await
            .expect("absent");
        assert_eq!(missing.status(), StatusCode::NOT_FOUND);
    }
    let request = client
        .get(server.url("/v1/mission-requests/req-1"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("mission request");
    assert_eq!(request.status(), StatusCode::OK);
    let request: Value = request.json().await.expect("request json");
    assert_eq!(
        request.get("status").and_then(Value::as_str),
        Some("queued")
    );
    let request_forbidden = client
        .get(server.url("/v1/mission-requests/req-1"))
        .bearer_auth("writer-token")
        .send()
        .await
        .expect("request forbidden");
    assert_eq!(request_forbidden.status(), StatusCode::FORBIDDEN);
    let listed = client
        .get(server.url("/v1/mission-requests?status=queued&limit=5"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("requests list");
    assert_eq!(listed.status(), StatusCode::OK);
    let listed: Value = listed.json().await.expect("list json");
    let rows = listed
        .get("requests")
        .and_then(Value::as_array)
        .expect("requests");
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].get("limit").and_then(Value::as_u64), Some(5));
    let listed_forbidden = client
        .get(server.url("/v1/mission-requests"))
        .bearer_auth("writer-token")
        .send()
        .await
        .expect("list forbidden");
    assert_eq!(listed_forbidden.status(), StatusCode::FORBIDDEN);
    let request_cancel = client
        .post(server.url("/v1/mission-requests/req-1/cancel"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("cancel request");
    assert_eq!(request_cancel.status(), StatusCode::OK);
    let request_cancel: Value = request_cancel.json().await.expect("cancel json");
    assert_eq!(
        request_cancel.get("status").and_then(Value::as_str),
        Some("canceled")
    );
    let request_cancel_read = client
        .post(server.url("/v1/mission-requests/req-1/cancel"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("cancel request read");
    assert_eq!(request_cancel_read.status(), StatusCode::FORBIDDEN);
    let request_cancel_missing = client
        .post(server.url("/v1/mission-requests/inconnue/cancel"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("cancel request missing");
    assert_eq!(request_cancel_missing.status(), StatusCode::NOT_FOUND);
    let request_cancel_processed = client
        .post(server.url("/v1/mission-requests/processed/cancel"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("cancel request processed");
    assert_eq!(request_cancel_processed.status(), StatusCode::BAD_REQUEST);
    let request_retry = client
        .post(server.url("/v1/mission-requests/req-1/retry"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("retry request");
    assert_eq!(request_retry.status(), StatusCode::OK);
    let request_retry: Value = request_retry.json().await.expect("retry json");
    assert_eq!(
        request_retry.get("status").and_then(Value::as_str),
        Some("queued")
    );
    let request_retry_read = client
        .post(server.url("/v1/mission-requests/req-1/retry"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("retry request read");
    assert_eq!(request_retry_read.status(), StatusCode::FORBIDDEN);
    let request_retry_processed = client
        .post(server.url("/v1/mission-requests/processed/retry"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("retry processed");
    assert_eq!(request_retry_processed.status(), StatusCode::BAD_REQUEST);
    let cancel_forbidden = client
        .post(server.url("/v1/missions/m1/cancel"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("cancel read");
    assert_eq!(cancel_forbidden.status(), StatusCode::FORBIDDEN);
    let cancel = client
        .post(server.url("/v1/missions/m1/cancel"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("cancel");
    assert_eq!(cancel.status(), StatusCode::OK);
    let snippet = client
        .get(server.url("/v1/code/search?q=alpha&relation=snippet&max_lines=12"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("snippet");
    assert_eq!(snippet.status(), StatusCode::OK);
    let snippet: Value = snippet.json().await.expect("snippet json");
    assert_eq!(snippet.get("maxLines").and_then(Value::as_u64), Some(12));

    let audit_forbidden = client
        .get(server.url("/v1/audit"))
        .bearer_auth("writer-token")
        .send()
        .await
        .expect("audit forbidden");
    assert_eq!(audit_forbidden.status(), StatusCode::FORBIDDEN);
    let audit = client
        .get(server.url("/v1/audit?limit=500"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("audit");
    assert_eq!(audit.status(), StatusCode::OK);
    let audit: Value = audit.json().await.expect("audit json");
    let events = audit
        .get("events")
        .and_then(Value::as_array)
        .expect("events");
    assert!(
        events.iter().any(|event| {
            event.get("category").and_then(Value::as_str) == Some("api")
                && event
                    .get("action")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .contains("/v1/models")
        }),
        "événements audit : {events:?}"
    );
    assert!(events.iter().all(|event| !event
        .get("detail")
        .and_then(Value::as_str)
        .unwrap_or("")
        .contains("read-only-token")));

    let verify_forbidden = client
        .get(server.url("/v1/audit/verify"))
        .bearer_auth("writer-token")
        .send()
        .await
        .expect("verify forbidden");
    assert_eq!(verify_forbidden.status(), StatusCode::FORBIDDEN);
    let verify = client
        .get(server.url("/v1/audit/verify"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("verify");
    assert_eq!(verify.status(), StatusCode::OK);
    let verify: Value = verify.json().await.expect("verify json");
    assert_eq!(verify.get("ok").and_then(Value::as_bool), Some(true));

    let resume_forbidden = client
        .post(server.url("/v1/missions/m1/resume"))
        .bearer_auth("read-only-token")
        .send()
        .await
        .expect("resume forbidden");
    assert_eq!(resume_forbidden.status(), StatusCode::FORBIDDEN);
    let resume = client
        .post(server.url("/v1/missions/m1/resume"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("resume");
    assert_eq!(resume.status(), StatusCode::OK);
    let resume_missing = client
        .post(server.url("/v1/missions/inconnue/resume"))
        .bearer_auth("mission-token")
        .send()
        .await
        .expect("resume missing");
    assert_eq!(resume_missing.status(), StatusCode::NOT_FOUND);

    let health = client
        .get(server.url("/health"))
        .send()
        .await
        .expect("health");
    assert_eq!(health.status(), StatusCode::OK);
    let health: Value = health.json().await.expect("health json");
    assert_eq!(
        health.get("schemaVersion").and_then(Value::as_u64),
        Some(43)
    );
    server.stop().await;
}

#[tokio::test]
async fn usage_counters_are_persisted_across_restarts() {
    let backend = Arc::new(MockBackend::default());
    let server = TestServer::start_with_backend(backend.clone(), vec!["secret".into()]).await;
    let client = TestServer::client();
    let models = client
        .get(server.url("/v1/models"))
        .bearer_auth("secret")
        .send()
        .await
        .expect("models");
    assert_eq!(models.status(), StatusCode::OK);
    server.stop().await;

    let restarted = TestServer::start_with_backend(backend, vec!["secret".into()]).await;
    let usage = client
        .get(restarted.url("/v1/usage"))
        .bearer_auth("secret")
        .send()
        .await
        .expect("usage");
    assert_eq!(usage.status(), StatusCode::OK);
    let usage: Value = usage.json().await.expect("usage json");
    let token = &usage["tokens"][0];
    assert!(token["requests"].as_u64().unwrap_or(0) >= 1, "{usage}");
    assert!(
        token["endpoints"]["/v1/models"].as_u64().unwrap_or(0) >= 1,
        "{usage}"
    );
    restarted.stop().await;
}
