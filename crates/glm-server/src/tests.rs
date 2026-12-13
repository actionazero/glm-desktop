//! Tests HTTP réels : socket local, backend mock, auth, SSE et erreurs.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use axum::http::HeaderMap;
use axum::http::StatusCode;
use glm_llm::provider::ChatStream;
use glm_llm::{ChatEvent, Message, Usage};
use serde_json::{json, Value};
use tokio::sync::mpsc::unbounded_channel;
use tokio_util::sync::CancellationToken;

use super::*;

struct MockBackend;

#[async_trait]
impl Backend for MockBackend {
    async fn models(&self) -> Vec<ModelEntry> {
        vec![ModelEntry::new("mock", "Mock", "echo", true)]
    }

    async fn chat(
        &self,
        model: &str,
        _messages: Vec<Message>,
        _cancel: CancellationToken,
    ) -> Result<ChatStream, ChatError> {
        match model {
            "mock/echo" | "echo" => {
                let (sender, receiver) = unbounded_channel();
                let _ = sender.send(ChatEvent::Thinking {
                    delta: "réfléchit".into(),
                });
                let _ = sender.send(ChatEvent::Token {
                    delta: "Bonjour".into(),
                });
                let _ = sender.send(ChatEvent::Token { delta: " !".into() });
                let _ = sender.send(ChatEvent::Done {
                    usage: Usage {
                        prompt_tokens: 7,
                        eval_tokens: 3,
                    },
                    stopped: false,
                });
                Ok(receiver)
            }
            "mock/stream-error" => {
                let (sender, receiver) = unbounded_channel();
                let _ = sender.send(ChatEvent::Token {
                    delta: "début".into(),
                });
                let _ = sender.send(ChatEvent::Error {
                    message: "panne simulée".into(),
                });
                Ok(receiver)
            }
            other => Err(ChatError::UnknownModel(other.to_string())),
        }
    }
}

struct TestServer {
    running: RunningServer,
}

impl TestServer {
    async fn start(token: Option<&str>) -> Self {
        let listener = bind(0).await.expect("écoute");
        let running =
            start_with_listener(listener, Arc::new(MockBackend), token.map(str::to_string))
                .await
                .expect("démarrage");
        Self { running }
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

    async fn stop(self) {
        self.running.stop().await;
    }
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
    let state = ServerState {
        backend: Arc::new(MockBackend),
        token: None,
        bind: "127.0.0.1:0".into(),
    };
    let remote = SocketAddr::from(([203, 0, 113, 7], 4242));
    let error = authorize(&state, &HeaderMap::new(), remote.ip()).expect_err("refus");
    assert_eq!(error.status, StatusCode::FORBIDDEN);

    let state = ServerState {
        backend: Arc::new(MockBackend),
        token: Some("secret".into()),
        bind: "127.0.0.1:0".into(),
    };
    let mut headers = HeaderMap::new();
    headers.insert("authorization", "Bearer secret".parse().expect("entête"));
    assert!(authorize(&state, &headers, remote.ip()).is_ok());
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
    assert_eq!(body["choices"][0]["message"]["role"], "assistant");
    assert_eq!(body["choices"][0]["message"]["content"], "Bonjour !");
    assert_eq!(body["usage"]["prompt_tokens"], 7);
    assert_eq!(body["usage"]["completion_tokens"], 3);
    assert_eq!(body["usage"]["total_tokens"], 10);
    server.stop().await;
}

#[tokio::test]
async fn chat_stream_uses_sse_data_frames_and_done() {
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
    let body = response.text().await.expect("corps");
    let frames: Vec<&str> = body
        .lines()
        .filter_map(|line| line.strip_prefix("data: "))
        .collect();
    assert!(frames.len() >= 3, "frames : {body}");
    assert_eq!(frames.last().copied(), Some("[DONE]"));
    let mut content = String::new();
    for frame in &frames[..frames.len() - 1] {
        let value: Value = serde_json::from_str(frame).expect("JSON SSE");
        assert_eq!(value["object"], "chat.completion.chunk");
        if let Some(delta) = value["choices"][0]["delta"]["content"].as_str() {
            content.push_str(delta);
        }
    }
    assert_eq!(content, "Bonjour !");
    server.stop().await;
}

#[tokio::test]
async fn errors_use_the_openai_json_shape() {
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
        .json(&json!({"model": "mock/echo", "prompt": "Bonjour"}))
        .send()
        .await
        .expect("completion");
    assert_eq!(response.status(), StatusCode::OK);
    let body: Value = response.json().await.expect("json");
    assert_eq!(body["object"], "text_completion");
    assert_eq!(body["choices"][0]["text"], "Bonjour !");
    server.stop().await;
}

#[tokio::test]
async fn an_occupied_port_is_reported_and_the_server_can_stop() {
    let blocker = bind(0).await.expect("écoute de blocage");
    let port = blocker.local_addr().expect("adresse").port();
    let error = start(Arc::new(MockBackend), ServerConfig { port, token: None })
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
