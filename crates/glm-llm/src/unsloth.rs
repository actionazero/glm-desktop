//! Client Unsloth Studio : API locale OpenAI-compatible.
//!
//! Unsloth Studio expose `GET /v1/models` (avec `loaded` et
//! `context_length`), `POST /v1/chat/completions` (JSON ou SSE) et
//! `POST /v1/embeddings`. Le serveur du studio n'exécute jamais les outils :
//! GLM Desktop envoie donc **systématiquement** `enable_tools: false` dans le
//! corps de chat et gère le function-calling standard côté client.
//!
//! Les erreurs sont typées pour l'UI et le doctor :
//! - [`LlmError::Unauthorized`] : clé absente/refusée (401/403) ;
//! - [`LlmError::Unreachable`] : studio non démarré ou URL erronée ;
//! - [`LlmError::ModelNotLoaded`] : modèle absent ou non chargé.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio_util::sync::CancellationToken;

use crate::openai::openai_message;
use crate::provider::{
    parse_embedding_vectors, trim_trailing_slash, ChatStream, ModelInfo, Protocol, Provider,
    ProviderHealth,
};
use crate::sampling::SamplingOptions;
use crate::{ChatEvent, LlmError, Message, ToolDefinition, Usage};

/// URL par défaut du studio local (`unsloth studio run`).
pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:8888/v1";
/// Modèle d'embeddings configuré côté studio (384 dimensions).
pub const DEFAULT_EMBEDDING_MODEL: &str = "sentence-transformers:unsloth/bge-small-en-v1.5";
/// Dimension native du modèle d'embeddings par défaut.
pub const DEFAULT_EMBEDDING_DIM: usize = 384;
/// Action de correction proposée quand un modèle n'est pas chargé.
pub const LOAD_GUIDANCE: &str =
    "Chargez-le avec `POST /v1/load` (`{\"model_path\":\"<modèle>\"}`) ou démarrez le \
     studio avec `unsloth studio run --model <modèle>`.";

const CONNECT_TIMEOUT: Duration = Duration::from_secs(3);

/// Résultat d'un chat non streamé (`stream: false`).
#[derive(Debug, Clone, PartialEq)]
pub struct ChatCompletion {
    pub content: String,
    pub tool_calls: Vec<crate::ToolCall>,
    pub usage: Usage,
}

#[derive(Clone)]
pub struct UnslothProvider {
    http: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
}

impl UnslothProvider {
    pub fn new(base_url: &str, api_key: Option<String>) -> Self {
        Self {
            http: reqwest::Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .build()
                .expect("client HTTP"),
            base_url: normalize_base_url(base_url),
            api_key: api_key.filter(|key| !key.trim().is_empty()),
        }
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    pub fn has_key(&self) -> bool {
        self.api_key.is_some()
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.base_url));
        if let Some(key) = self.api_key.as_deref() {
            request = request.bearer_auth(key);
        }
        request
    }

    /// Embeddings réels via `/v1/embeddings`.
    pub async fn embed_texts(
        &self,
        model: &str,
        inputs: Vec<String>,
    ) -> Result<Vec<Vec<f32>>, LlmError> {
        if inputs.is_empty() {
            return Ok(Vec::new());
        }
        let response = self
            .request(reqwest::Method::POST, "/embeddings")
            .json(&json!({ "model": model, "input": inputs }))
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        let payload: Value = response.json().await.map_err(transport_error)?;
        if !status.is_success() {
            return Err(studio_error(status.as_u16(), &payload));
        }
        parse_embedding_vectors(&payload)
    }

    /// Chat non streamé (`stream: false`) : utile aux intégrations qui
    /// attendent une réponse JSON unique. Le corps contient toujours
    /// `enable_tools: false`.
    pub async fn chat_once(
        &self,
        model: &str,
        messages: &[Message],
        tools: &[ToolDefinition],
        options: &SamplingOptions,
    ) -> Result<ChatCompletion, LlmError> {
        let body = chat_body(model, messages, tools, options, false);
        let response = self
            .request(reqwest::Method::POST, "/chat/completions")
            .json(&body)
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        let payload: Value = response.json().await.map_err(transport_error)?;
        if !status.is_success() {
            return Err(studio_error(status.as_u16(), &payload));
        }
        parse_completion(&payload)
    }

    async fn stream_chat(
        &self,
        model: &str,
        messages: &[Message],
        tools: &[ToolDefinition],
        options: &SamplingOptions,
        cancel: &CancellationToken,
        sender: &UnboundedSender<ChatEvent>,
    ) -> Result<(), LlmError> {
        let body = chat_body(model, messages, tools, options, true);
        let response = self
            .request(reqwest::Method::POST, "/chat/completions")
            .json(&body)
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        if !status.is_success() {
            let payload = response
                .json::<Value>()
                .await
                .unwrap_or_else(|_| json!({ "error": { "message": "réponse illisible" } }));
            return Err(studio_error(status.as_u16(), &payload));
        }

        // Certains déploiements ignorent `stream: true` et renvoient un JSON
        // unique : on l'accepte sans casser le flux normalisé.
        let is_json = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(|value| value.contains("application/json"))
            .unwrap_or(false);
        if is_json {
            let payload: Value = response.json().await.map_err(transport_error)?;
            let completion = parse_completion(&payload)?;
            if !completion.content.is_empty() {
                let _ = sender.send(ChatEvent::Token {
                    delta: completion.content,
                });
            }
            for call in completion.tool_calls {
                let _ = sender.send(ChatEvent::ToolCall {
                    id: call.id,
                    name: call.name,
                    arguments: call.arguments,
                });
            }
            let _ = sender.send(ChatEvent::Done {
                usage: completion.usage,
                stopped: cancel.is_cancelled(),
            });
            return Ok(());
        }

        let mut stream = response.bytes_stream();
        let mut buffer = String::new();
        let mut usage = Usage::default();
        let mut tool_calls: BTreeMap<u64, (String, String, String)> = BTreeMap::new();
        let mut finished = false;

        'outer: loop {
            tokio::select! {
                _ = cancel.cancelled() => {
                    let _ = sender.send(ChatEvent::Done { usage, stopped: true });
                    return Ok(());
                }
                chunk = stream.next() => {
                    let Some(chunk) = chunk else { break };
                    let bytes = match chunk {
                        Ok(bytes) => bytes,
                        Err(error) => {
                            if cancel.is_cancelled() {
                                let _ = sender.send(ChatEvent::Done { usage, stopped: true });
                                return Ok(());
                            }
                            return Err(transport_error(error));
                        }
                    };
                    buffer.push_str(&String::from_utf8_lossy(&bytes));
                    while let Some(position) = buffer.find('\n') {
                        let line: String = buffer.drain(..=position).collect();
                        let line = line.trim();
                        let Some(payload) = line.strip_prefix("data:") else {
                            continue;
                        };
                        let payload = payload.trim();
                        if payload == "[DONE]" {
                            finished = true;
                            break 'outer;
                        }
                        if payload.is_empty() {
                            continue;
                        }
                        let Ok(value) = serde_json::from_str::<Value>(payload) else {
                            continue;
                        };
                        if let Some(reported) = value.get("usage").filter(|usage| !usage.is_null()) {
                            usage.prompt_tokens = reported
                                .get("prompt_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(usage.prompt_tokens as u64)
                                as u32;
                            usage.eval_tokens = reported
                                .get("completion_tokens")
                                .and_then(Value::as_u64)
                                .unwrap_or(usage.eval_tokens as u64)
                                as u32;
                        }
                        let Some(delta) = value.pointer("/choices/0/delta") else {
                            continue;
                        };
                        if let Some(content) = delta.get("content").and_then(Value::as_str) {
                            if !content.is_empty() {
                                let _ = sender.send(ChatEvent::Token { delta: content.to_string() });
                            }
                        }
                        for key in ["reasoning_content", "reasoning"] {
                            if let Some(thinking) = delta.get(key).and_then(Value::as_str) {
                                if !thinking.is_empty() {
                                    let _ = sender.send(ChatEvent::Thinking { delta: thinking.to_string() });
                                }
                            }
                        }
                        if let Some(calls) = delta.get("tool_calls").and_then(Value::as_array) {
                            for call in calls {
                                let index = call.get("index").and_then(Value::as_u64).unwrap_or(0);
                                let entry = tool_calls.entry(index).or_default();
                                if let Some(id) = call.get("id").and_then(Value::as_str) {
                                    if !id.is_empty() {
                                        entry.0 = id.to_string();
                                    }
                                }
                                if let Some(name) = call.pointer("/function/name").and_then(Value::as_str) {
                                    entry.1 = name.to_string();
                                }
                                if let Some(arguments) = call.pointer("/function/arguments").and_then(Value::as_str) {
                                    entry.2.push_str(arguments);
                                }
                            }
                        }
                    }
                }
            }
        }

        for (_, (id, name, arguments)) in tool_calls {
            if name.is_empty() {
                continue;
            }
            let parsed = serde_json::from_str(&arguments).unwrap_or(Value::String(arguments));
            let _ = sender.send(ChatEvent::ToolCall {
                id,
                name,
                arguments: parsed,
            });
        }
        let _ = sender.send(ChatEvent::Done {
            usage,
            stopped: cancel.is_cancelled() && !finished,
        });
        Ok(())
    }
}

#[async_trait]
impl Provider for UnslothProvider {
    fn protocol(&self) -> Protocol {
        Protocol::Unsloth
    }

    fn base_url(&self) -> String {
        self.base_url.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        let response = self
            .request(reqwest::Method::GET, "/models")
            .send()
            .await
            .map_err(transport_error)?;
        let status = response.status();
        let payload: Value = response.json().await.map_err(transport_error)?;
        if !status.is_success() {
            return Err(studio_error(status.as_u16(), &payload));
        }
        Ok(parse_models_payload(&payload))
    }

    async fn chat_with_options(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let (sender, receiver) = unbounded_channel();
        let client = self.clone();
        let model = model.to_string();
        tokio::spawn(async move {
            if let Err(error) = client
                .stream_chat(&model, &messages, &tools, &options, &cancel, &sender)
                .await
            {
                let _ = sender.send(ChatEvent::Error {
                    message: error.to_string(),
                });
            }
        });
        Ok(receiver)
    }

    async fn test_connection(&self) -> Result<ProviderHealth, LlmError> {
        let started = Instant::now();
        let models = self.list_models().await?;
        Ok(ProviderHealth {
            latency_ms: started.elapsed().as_millis(),
            version: None,
            models: models.len(),
        })
    }

    fn supports_embeddings(&self) -> bool {
        true
    }

    async fn embed(&self, model: &str, inputs: Vec<String>) -> Result<Vec<Vec<f32>>, LlmError> {
        self.embed_texts(model, inputs).await
    }
}

fn normalize_base_url(base_url: &str) -> String {
    let base = trim_trailing_slash(base_url.trim());
    if base.is_empty() {
        return DEFAULT_BASE_URL.to_string();
    }
    let after_scheme = base
        .split_once("://")
        .map(|(_, rest)| rest)
        .unwrap_or(base.as_str());
    if after_scheme.contains('/') {
        base
    } else {
        format!("{base}/v1")
    }
}

/// Corps `/chat/completions` réellement envoyé au studio.
///
/// `enable_tools` vaut **toujours** `false` : le serveur Unsloth n'exécute
/// aucun outil. Les définitions `tools` restent transmises pour le
/// function-calling standard côté client.
fn chat_body(
    model: &str,
    messages: &[Message],
    tools: &[ToolDefinition],
    options: &SamplingOptions,
    stream: bool,
) -> Value {
    let mut body = json!({
        "model": model,
        "messages": messages.iter().map(openai_message).collect::<Vec<_>>(),
        "stream": stream,
        "enable_tools": false,
    });
    if stream {
        // Le studio honore `stream_options` : l'usage arrive dans le dernier
        // chunk `data:` avant `[DONE]`.
        body["stream_options"] = json!({ "include_usage": true });
    }
    if let Some(value) = options.temperature {
        body["temperature"] = json!(value);
    }
    if let Some(value) = options.top_p {
        body["top_p"] = json!(value);
    }
    if let Some(value) = options.max_tokens {
        body["max_tokens"] = json!(value);
    }
    if !options.stop.is_empty() {
        body["stop"] = json!(options.stop);
    }
    if let Some(value) = options.seed {
        body["seed"] = json!(value);
    }
    if let Some(value) = options.presence_penalty {
        body["presence_penalty"] = json!(value);
    }
    if let Some(value) = options.frequency_penalty {
        body["frequency_penalty"] = json!(value);
    }
    if !tools.is_empty() {
        body["tools"] = json!(tools
            .iter()
            .map(|tool| json!({
                "type": "function",
                "function": {
                    "name": tool.name,
                    "description": tool.description,
                    "parameters": tool.parameters,
                }
            }))
            .collect::<Vec<_>>());
        body["tool_choice"] = json!("auto");
    }
    body
}

fn parse_models_payload(payload: &Value) -> Vec<ModelInfo> {
    payload
        .get("data")
        .and_then(Value::as_array)
        .map(|entries| {
            entries
                .iter()
                .filter_map(|entry| {
                    let name = entry.get("id").and_then(Value::as_str)?.to_string();
                    let loaded = entry
                        .get("loaded")
                        .and_then(Value::as_bool)
                        .or_else(|| {
                            entry
                                .pointer("/status/value")
                                .and_then(Value::as_str)
                                .map(|value| value == "loaded")
                        })
                        .unwrap_or(false);
                    let lowered = name.to_lowercase();
                    let vision = lowered.contains("vl")
                        || lowered.contains("vision")
                        || entry
                            .pointer("/architecture/input_modalities")
                            .and_then(Value::as_array)
                            .map(|modalities| modalities.iter().any(|value| value == "image"))
                            .unwrap_or(false);
                    Some(ModelInfo {
                        name,
                        context_length: entry
                            .get("context_length")
                            .and_then(Value::as_u64)
                            .map(|value| value as u32),
                        vision,
                        tools: !lowered.contains("embed") && !lowered.contains("whisper"),
                        loaded: Some(loaded),
                        ..ModelInfo::default()
                    })
                })
                .collect()
        })
        .unwrap_or_default()
}

fn parse_completion(payload: &Value) -> Result<ChatCompletion, LlmError> {
    let message = payload
        .pointer("/choices/0/message")
        .ok_or_else(|| LlmError::Provider("Réponse de chat sans `choices[0].message`.".into()))?;
    let content = message
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let mut tool_calls = Vec::new();
    if let Some(calls) = message.get("tool_calls").and_then(Value::as_array) {
        for (index, call) in calls.iter().enumerate() {
            let name = call
                .pointer("/function/name")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            if name.is_empty() {
                continue;
            }
            let id = call
                .get("id")
                .and_then(Value::as_str)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .unwrap_or_else(|| format!("call_{index}"));
            let raw = call
                .pointer("/function/arguments")
                .and_then(Value::as_str)
                .unwrap_or("{}");
            let arguments =
                serde_json::from_str(raw).unwrap_or_else(|_| Value::String(raw.to_string()));
            tool_calls.push(crate::ToolCall {
                id,
                name,
                arguments,
            });
        }
    }
    let usage = payload
        .get("usage")
        .map(|usage| Usage {
            prompt_tokens: usage
                .get("prompt_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32,
            eval_tokens: usage
                .get("completion_tokens")
                .and_then(Value::as_u64)
                .unwrap_or(0) as u32,
        })
        .unwrap_or_default();
    Ok(ChatCompletion {
        content,
        tool_calls,
        usage,
    })
}

fn body_message(body: &Value) -> String {
    body.get("error")
        .and_then(|error| error.get("message"))
        .and_then(Value::as_str)
        .or_else(|| body.get("message").and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

/// Traduit un statut HTTP du studio en erreur typée et actionnable.
fn studio_error(status: u16, payload: &Value) -> LlmError {
    let detail = body_message(payload);
    match status {
        401 | 403 => LlmError::Unauthorized(format!(
            "Clé API Unsloth refusée ou absente (HTTP {status}). Reconfigurez la clé dans \
             Réglages → Connexions.{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(" Détail : {detail}.")
            }
        )),
        404 => LlmError::ModelNotLoaded(format!(
            "Modèle absent ou non chargé côté Unsloth Studio (HTTP 404). {LOAD_GUIDANCE}{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(" Détail : {detail}.")
            }
        )),
        _ if detail.to_lowercase().contains("not loaded")
            || detail.to_lowercase().contains("load the model") =>
        {
            LlmError::ModelNotLoaded(format!(
                "Modèle non chargé côté Unsloth Studio (HTTP {status}). {LOAD_GUIDANCE} \
                 Détail : {detail}."
            ))
        }
        _ => LlmError::Provider(format!(
            "Unsloth Studio : HTTP {status}{}",
            if detail.is_empty() {
                String::new()
            } else {
                format!(" — {detail}")
            }
        )),
    }
}

fn transport_error(error: reqwest::Error) -> LlmError {
    if error.is_connect() || error.is_timeout() {
        return LlmError::Unreachable(format!(
            "Unsloth Studio injoignable ({error}). Démarrez-le avec \
             `unsloth studio run --model <modèle>` puis vérifiez l'URL dans \
             Réglages → Connexions."
        ));
    }
    LlmError::Http(error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{SocketAddr, TcpListener};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::{Arc, Mutex};
    use std::thread::JoinHandle;

    struct MockStudio {
        addr: SocketAddr,
        requests: Arc<Mutex<Vec<String>>>,
        stop: Arc<AtomicBool>,
        handle: Option<JoinHandle<()>>,
    }

    impl MockStudio {
        fn start(
            responder: impl Fn(&str) -> (u16, &'static str, String) + Send + Sync + 'static,
        ) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").expect("écoute");
            listener.set_nonblocking(true).expect("non bloquant");
            let addr = listener.local_addr().expect("adresse");
            let requests = Arc::new(Mutex::new(Vec::new()));
            let stop = Arc::new(AtomicBool::new(false));
            let captured = requests.clone();
            let flag = stop.clone();
            let handle = std::thread::spawn(move || {
                let responder = Arc::new(responder);
                while !flag.load(Ordering::Relaxed) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            stream.set_read_timeout(Some(Duration::from_secs(2))).ok();
                            let request = read_request(&mut stream);
                            captured.lock().expect("verrou").push(request.clone());
                            let (status, content_type, body) = responder(&request);
                            let response = format!(
                                "HTTP/1.1 {status} {}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                                if status == 200 { "OK" } else { "Error" },
                                body.len()
                            );
                            let _ = stream.write_all(response.as_bytes());
                        }
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            std::thread::sleep(Duration::from_millis(5));
                        }
                        Err(_) => break,
                    }
                }
            });
            Self {
                addr,
                requests,
                stop,
                handle: Some(handle),
            }
        }

        fn base_url(&self) -> String {
            format!("http://{}/v1", self.addr)
        }

        fn last_request(&self) -> String {
            self.requests
                .lock()
                .expect("verrou")
                .last()
                .cloned()
                .unwrap_or_default()
        }
    }

    impl Drop for MockStudio {
        fn drop(&mut self) {
            self.stop.store(true, Ordering::Relaxed);
            if let Some(handle) = self.handle.take() {
                handle.join().ok();
            }
        }
    }

    fn read_request(stream: &mut std::net::TcpStream) -> String {
        let mut buffer = Vec::new();
        let mut chunk = [0u8; 4096];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(read) => {
                    buffer.extend_from_slice(&chunk[..read]);
                    if let Some(position) = find_header_end(&buffer) {
                        let head = String::from_utf8_lossy(&buffer[..position]).to_string();
                        let length = head
                            .lines()
                            .find_map(|line| {
                                line.to_ascii_lowercase()
                                    .strip_prefix("content-length:")
                                    .map(|value| value.trim().parse::<usize>().ok())
                            })
                            .flatten()
                            .unwrap_or(0);
                        if buffer.len() >= position + 4 + length {
                            break;
                        }
                    }
                }
                Err(_) => break,
            }
        }
        String::from_utf8_lossy(&buffer).to_string()
    }

    fn find_header_end(buffer: &[u8]) -> Option<usize> {
        buffer.windows(4).position(|window| window == b"\r\n\r\n")
    }

    fn models_payload() -> String {
        json!({
            "data": [
                {
                    "id": "unsloth/LFM2.5-VL-3B-GGUF",
                    "loaded": true,
                    "status": { "value": "loaded" },
                    "context_length": 128000
                },
                {
                    "id": "unsloth/Qwen3-8B-GGUF",
                    "loaded": false,
                    "status": { "value": "available" }
                }
            ]
        })
        .to_string()
    }

    #[test]
    fn base_url_defaults_and_normalizes() {
        assert_eq!(UnslothProvider::new("", None).base_url(), DEFAULT_BASE_URL);
        assert_eq!(
            UnslothProvider::new("http://127.0.0.1:8888/", None).base_url(),
            "http://127.0.0.1:8888/v1"
        );
        assert_eq!(
            UnslothProvider::new("http://127.0.0.1:8888/v1/", None).base_url(),
            DEFAULT_BASE_URL
        );
    }

    #[test]
    fn chat_body_always_disables_server_side_tools() {
        let tools = vec![ToolDefinition {
            name: "read_file".into(),
            description: "Lit un fichier".into(),
            parameters: json!({ "type": "object", "properties": {} }),
        }];
        for tools in [Vec::new(), tools] {
            let body = chat_body(
                "unsloth/LFM2.5-VL-3B-GGUF",
                &[Message::user("Bonjour")],
                &tools,
                &SamplingOptions::default(),
                true,
            );
            assert_eq!(body["enable_tools"], false);
            assert_eq!(body["stream"], true);
        }
        let body = chat_body(
            "unsloth/LFM2.5-VL-3B-GGUF",
            &[Message::user("Bonjour")],
            &[ToolDefinition {
                name: "read_file".into(),
                description: "Lit un fichier".into(),
                parameters: json!({ "type": "object", "properties": {} }),
            }],
            &SamplingOptions::default(),
            true,
        );
        assert_eq!(body["tools"][0]["function"]["name"], "read_file");
    }

    #[test]
    fn parses_loaded_models_and_context() {
        let payload: Value = serde_json::from_str(&models_payload()).expect("json");
        let models = parse_models_payload(&payload);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].loaded, Some(true));
        assert_eq!(models[0].context_length, Some(128_000));
        assert!(models[0].vision);
        assert_eq!(models[1].loaded, Some(false));
        assert_eq!(models[1].context_length, None);
        assert!(models[1].tools);
    }

    #[test]
    fn maps_statuses_to_typed_errors() {
        let unauthorized =
            studio_error(401, &json!({ "error": { "message": "Not authenticated" } }));
        assert!(matches!(unauthorized, LlmError::Unauthorized(_)));
        let missing = studio_error(404, &json!({ "error": { "message": "model not found" } }));
        assert!(matches!(missing, LlmError::ModelNotLoaded(_)));
        let not_loaded = studio_error(
            400,
            &json!({ "error": { "message": "The model is not loaded" } }),
        );
        assert!(matches!(not_loaded, LlmError::ModelNotLoaded(_)));
    }

    #[tokio::test]
    async fn lists_models_with_bearer_and_loaded_status() {
        let studio = MockStudio::start(|_request| (200, "application/json", models_payload()));
        let provider = UnslothProvider::new(&studio.base_url(), Some("sk-test".into()));
        let models = provider.list_models().await.expect("listing");
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].loaded, Some(true));
        let request = studio.last_request();
        assert!(
            request
                .to_ascii_lowercase()
                .contains("authorization: bearer sk-test"),
            "en-tête Bearer absent : {request}"
        );
        assert!(request.starts_with("GET /v1/models"));
    }

    #[tokio::test]
    async fn streams_sse_chat_with_usage() {
        let studio = MockStudio::start(|_request| {
            (
                200,
                "text/event-stream",
                concat!(
                    "data: {\"choices\":[{\"delta\":{\"content\":\"Bon\"}}]}\n\n",
                    "data: {\"choices\":[{\"delta\":{\"content\":\"jour\"}}]}\n\n",
                    "data: {\"choices\":[{\"delta\":{},\"finish_reason\":\"stop\"}],",
                    "\"usage\":{\"prompt_tokens\":3,\"completion_tokens\":2}}\n\n",
                    "data: [DONE]\n\n"
                )
                .to_string(),
            )
        });
        let provider = UnslothProvider::new(&studio.base_url(), Some("sk-test".into()));
        let mut receiver = provider
            .chat(
                "unsloth/LFM2.5-VL-3B-GGUF",
                vec![Message::user("Bonjour")],
                Vec::new(),
                CancellationToken::new(),
            )
            .await
            .expect("chat");
        let mut text = String::new();
        let mut usage = Usage::default();
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => text.push_str(&delta),
                ChatEvent::Done { usage: done, .. } => {
                    usage = done;
                    break;
                }
                ChatEvent::Error { message } => panic!("erreur : {message}"),
                _ => {}
            }
        }
        assert_eq!(text, "Bonjour");
        assert_eq!(
            usage,
            Usage {
                prompt_tokens: 3,
                eval_tokens: 2
            }
        );
        let request = studio.last_request();
        assert!(request.contains("\"enable_tools\":false"));
        assert!(request.contains("\"stream\":true"));
        assert!(request.contains("\"include_usage\":true"));
    }

    #[tokio::test]
    async fn chat_once_parses_a_json_completion() {
        let studio = MockStudio::start(|_request| {
            (
                200,
                "application/json",
                json!({
                    "choices": [{
                        "message": { "role": "assistant", "content": "Bonjour" },
                        "finish_reason": "stop"
                    }],
                    "usage": { "prompt_tokens": 8, "completion_tokens": 4 }
                })
                .to_string(),
            )
        });
        let provider = UnslothProvider::new(&studio.base_url(), Some("sk-test".into()));
        let completion = provider
            .chat_once(
                "unsloth/LFM2.5-VL-3B-GGUF",
                &[Message::user("Bonjour")],
                &[],
                &SamplingOptions::default(),
            )
            .await
            .expect("complétion");
        assert_eq!(completion.content, "Bonjour");
        assert_eq!(completion.usage.eval_tokens, 4);
        assert!(studio.last_request().contains("\"stream\":false"));
        assert!(studio.last_request().contains("\"enable_tools\":false"));
    }

    #[tokio::test]
    async fn a_json_body_is_accepted_on_the_stream_endpoint() {
        let studio = MockStudio::start(|_request| {
            (
                200,
                "application/json",
                json!({
                    "choices": [{
                        "message": { "role": "assistant", "content": "JSON" }
                    }]
                })
                .to_string(),
            )
        });
        let provider = UnslothProvider::new(&studio.base_url(), Some("sk-test".into()));
        let mut receiver = provider
            .chat(
                "unsloth/LFM2.5-VL-3B-GGUF",
                vec![Message::user("Bonjour")],
                Vec::new(),
                CancellationToken::new(),
            )
            .await
            .expect("chat");
        let mut text = String::new();
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => text.push_str(&delta),
                ChatEvent::Done { .. } => break,
                ChatEvent::Error { message } => panic!("erreur : {message}"),
                _ => {}
            }
        }
        assert_eq!(text, "JSON");
    }

    #[tokio::test]
    async fn invalid_key_is_a_typed_unauthorized_error() {
        let studio = MockStudio::start(|_request| {
            (
                401,
                "application/json",
                json!({ "error": { "message": "Not authenticated", "type": "authentication_error" } })
                    .to_string(),
            )
        });
        let provider = UnslothProvider::new(&studio.base_url(), Some("sk-faux".into()));
        let error = provider.list_models().await.expect_err("401 attendu");
        assert!(matches!(error, LlmError::Unauthorized(_)));
        assert!(error.to_string().contains("Réglages → Connexions"));
    }

    #[tokio::test]
    async fn refused_connection_is_a_typed_unreachable_error() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("écoute");
        let port = listener.local_addr().expect("adresse").port();
        drop(listener);
        let provider = UnslothProvider::new(&format!("http://127.0.0.1:{port}/v1"), None);
        let error = provider.list_models().await.expect_err("refus attendu");
        assert!(matches!(error, LlmError::Unreachable(_)));
        assert!(error.to_string().contains("injoignable"));
    }

    #[tokio::test]
    async fn embeddings_use_v1_embeddings() {
        let studio = MockStudio::start(|_request| {
            (
                200,
                "application/json",
                json!({
                    "object": "list",
                    "data": [
                        { "object": "embedding", "index": 0, "embedding": [0.1, 0.2, 0.3] },
                        { "object": "embedding", "index": 1, "embedding": [0.4, 0.5, 0.6] }
                    ],
                    "model": "sentence-transformers:unsloth/bge-small-en-v1.5"
                })
                .to_string(),
            )
        });
        let provider = UnslothProvider::new(&studio.base_url(), Some("sk-test".into()));
        let vectors = provider
            .embed_texts(
                DEFAULT_EMBEDDING_MODEL,
                vec!["Bonjour".into(), "Monde".into()],
            )
            .await
            .expect("embeddings");
        assert_eq!(vectors.len(), 2);
        assert_eq!(vectors[1], vec![0.4, 0.5, 0.6]);
        let request = studio.last_request();
        assert!(request.starts_with("POST /v1/embeddings"));
        assert!(request.contains(DEFAULT_EMBEDDING_MODEL));
    }
}
