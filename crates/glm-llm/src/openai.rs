//! Provider OpenAI-compatible : `/chat/completions` (SSE) et `/models`.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio_util::sync::CancellationToken;

use crate::provider::{
    openai_content, trim_trailing_slash, ChatStream, LineBuffer, ModelInfo, PreparedToolPayload,
    Protocol, Provider, ProviderHealth,
};
use crate::sampling::SamplingOptions;
use crate::{ChatEvent, LlmError, Message, Role, ToolDefinition, Usage};

#[derive(Clone)]
pub struct OpenAiProvider {
    http: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
}

impl OpenAiProvider {
    pub fn new(base_url: &str, api_key: Option<String>) -> Self {
        Self {
            http: crate::provider::shared_http_client(),
            base_url: trim_trailing_slash(base_url),
            api_key,
        }
    }

    fn request(&self, method: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.base_url));
        if let Some(key) = self.api_key.as_deref().filter(|key| !key.is_empty()) {
            request = request.bearer_auth(key);
        }
        request
    }
}

#[async_trait]
impl Provider for OpenAiProvider {
    fn protocol(&self) -> Protocol {
        Protocol::OpenAiCompat
    }

    fn base_url(&self) -> String {
        self.base_url.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        let response = self.request(reqwest::Method::GET, "/models").send().await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(LlmError::Provider(format!(
                "Listing des modèles : HTTP {status} — {}",
                body.chars().take(300).collect::<String>()
            )));
        }
        let payload: Value = response.json().await?;
        let models = payload
            .get("data")
            .and_then(Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| {
                        let name = entry.get("id").and_then(Value::as_str)?.to_string();
                        let price = |key: &str| {
                            entry
                                .pointer(&format!("/pricing/{key}"))
                                .and_then(Value::as_str)
                                .and_then(|value| value.parse::<f64>().ok())
                                .filter(|value| *value >= 0.0)
                                .map(|value| value * 1_000_000.0)
                        };
                        let vision = entry
                            .pointer("/architecture/input_modalities")
                            .and_then(Value::as_array)
                            .map(|modalities| modalities.iter().any(|value| value == "image"))
                            .unwrap_or(false);
                        let tools = entry
                            .get("supported_parameters")
                            .and_then(Value::as_array)
                            .map(|parameters| parameters.iter().any(|value| value == "tools"))
                            .unwrap_or(false);
                        Some(ModelInfo {
                            name,
                            context_length: entry
                                .get("context_length")
                                .and_then(Value::as_u64)
                                .map(|value| value as u32),
                            vision,
                            tools,
                            price_in: price("prompt"),
                            price_out: price("completion"),
                            ..ModelInfo::default()
                        })
                    })
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        Ok(models)
    }

    async fn chat_with_options(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let body = openai_chat_body(model, &messages, &tools, &options);
        self.spawn_stream(model.to_string(), body, cancel)
    }

    async fn chat_shared(
        &self,
        model: &str,
        messages: Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        // Sérialisation synchrone : l'historique et les outils ne sont pas
        // retenus par la tâche réseau et restent sans copie côté appelant.
        let body = openai_chat_body(model, &messages, &tools, &options);
        self.spawn_stream(model.to_string(), body, cancel)
    }

    async fn chat_shared_prepared(
        &self,
        model: &str,
        messages: Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        prepared: Option<&PreparedToolPayload>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let tools_payload = match prepared {
            Some(prepared) if !tools.is_empty() => Some(prepared.openai_tools(&tools)),
            _ => None,
        };
        let body = openai_chat_body_prepared(model, &messages, tools_payload, &options);
        self.spawn_stream(model.to_string(), body, cancel)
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
}

impl OpenAiProvider {
    fn spawn_stream(
        &self,
        model: String,
        body: Value,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let (sender, receiver) = unbounded_channel();
        let client = self.clone();
        tokio::spawn(async move {
            if let Err(error) = client
                .stream_chat_prepared(&model, body, &cancel, &sender)
                .await
            {
                let _ = sender.send(ChatEvent::Error {
                    message: error.to_string(),
                });
            }
        });
        Ok(receiver)
    }

    async fn stream_chat_prepared(
        &self,
        model: &str,
        body: Value,
        cancel: &CancellationToken,
        sender: &UnboundedSender<ChatEvent>,
    ) -> Result<(), LlmError> {
        let response = self
            .request(reqwest::Method::POST, "/chat/completions")
            .json(&body)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let detail = response.text().await.unwrap_or_default();
            return Err(LlmError::Provider(format!(
                "Chat : HTTP {status} — {} (modèle {model})",
                detail.chars().take(500).collect::<String>()
            )));
        }

        let mut stream = response.bytes_stream();
        let mut buffer = LineBuffer::default();
        let mut usage = Usage::default();
        let mut tools: BTreeMap<u64, (String, String, String)> = BTreeMap::new();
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
                            return Err(error.into());
                        }
                    };
                    buffer.push(&bytes);
                    while let Some(line) = buffer.next_line() {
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
                            if let Some(cached) = reported
                                .pointer("/prompt_tokens_details/cached_tokens")
                                .and_then(Value::as_u64)
                            {
                                usage.cached_tokens = cached as u32;
                            }
                        }
                        let Some(delta) = value
                            .pointer("/choices/0/delta")
                        else {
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
                                let entry = tools.entry(index).or_default();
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

        for (_, (id, name, arguments)) in tools {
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

/// Corps `/chat/completions` réellement envoyé au provider.
fn openai_chat_body(
    model: &str,
    messages: &[Message],
    tools: &[ToolDefinition],
    options: &SamplingOptions,
) -> Value {
    let tools_payload =
        (!tools.is_empty()).then(|| PreparedToolPayload::default().openai_tools(tools));
    openai_chat_body_prepared(model, messages, tools_payload, options)
}

fn openai_chat_body_prepared(
    model: &str,
    messages: &[Message],
    tools_payload: Option<Value>,
    options: &SamplingOptions,
) -> Value {
    let mut body = json!({
        "model": model,
        "messages": messages.iter().map(openai_message).collect::<Vec<_>>(),
        "stream": true,
        "stream_options": { "include_usage": true },
    });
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
    if let Some(tools_value) = tools_payload {
        body["tools"] = tools_value;
        body["tool_choice"] = json!("auto");
    }
    body
}

fn role_name(message: &Message) -> &'static str {
    match message.role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    }
}

fn openai_message(message: &Message) -> Value {
    if message.role == Role::Tool {
        return json!({
            "role": "tool",
            "tool_call_id": message.tool_call_id,
            "content": message.content,
        });
    }
    if !message.tool_calls.is_empty() {
        return json!({
            "role": "assistant",
            "content": if message.content.is_empty() { Value::Null } else { Value::String(message.content.clone()) },
            "tool_calls": message
                .tool_calls
                .iter()
                .map(|call| json!({
                    "id": call.id,
                    "type": "function",
                    "function": {
                        "name": call.name,
                        "arguments": serde_json::to_string(&call.arguments).unwrap_or_else(|_| "{}".into()),
                    }
                }))
                .collect::<Vec<_>>(),
        });
    }
    json!({
        "role": role_name(message),
        "content": openai_content(message),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_provider_with_base_url() {
        let provider = OpenAiProvider::new("https://api.example.com/v1/", None);
        assert_eq!(provider.base_url(), "https://api.example.com/v1");
        assert_eq!(provider.protocol(), Protocol::OpenAiCompat);
    }

    #[test]
    fn maps_roles() {
        assert_eq!(role_name(&Message::user("x")), "user");
        assert_eq!(role_name(&Message::assistant("x")), "assistant");
        assert_eq!(role_name(&Message::system("x")), "system");
    }

    #[test]
    fn sampling_options_are_written_to_the_provider_request() {
        let options = SamplingOptions {
            temperature: Some(0.25),
            top_p: Some(0.75),
            max_tokens: Some(64),
            stop: vec!["STOP".into(), "FIN".into()],
            seed: Some(42),
            presence_penalty: Some(0.5),
            frequency_penalty: Some(-0.25),
            think: None,
            ..SamplingOptions::default()
        };
        let body = openai_chat_body("glm-4", &[Message::user("Salut")], &[], &options);
        assert_eq!(body["temperature"], 0.25);
        assert_eq!(body["top_p"], 0.75);
        assert_eq!(body["max_tokens"], 64);
        assert_eq!(body["stop"], json!(["STOP", "FIN"]));
        assert_eq!(body["seed"], 42);
        assert_eq!(body["presence_penalty"], 0.5);
        assert_eq!(body["frequency_penalty"], -0.25);
    }

    #[test]
    fn default_options_do_not_add_sampling_fields() {
        let body = openai_chat_body(
            "glm-4",
            &[Message::user("Salut")],
            &[],
            &SamplingOptions::default(),
        );
        for key in [
            "temperature",
            "top_p",
            "max_tokens",
            "stop",
            "seed",
            "presence_penalty",
            "frequency_penalty",
        ] {
            assert!(body.get(key).is_none(), "champ inattendu : {key}");
        }
    }

    #[test]
    fn forwards_web_search_and_web_fetch_tools_to_openai_compatible_providers() {
        let tools = vec![
            ToolDefinition {
                name: "web_search".into(),
                description: "Cherche sur le web".into(),
                parameters: json!({
                    "type": "object",
                    "properties": { "query": { "type": "string" } },
                    "required": ["query"]
                }),
            },
            ToolDefinition {
                name: "web_fetch".into(),
                description: "Lit une page web".into(),
                parameters: json!({
                    "type": "object",
                    "properties": { "url": { "type": "string" } },
                    "required": ["url"]
                }),
            },
        ];
        let body = openai_chat_body(
            "deepseek-chat",
            &[Message::user("Lis la page")],
            &tools,
            &SamplingOptions::default(),
        );
        assert_eq!(body["tool_choice"], "auto");
        let names: Vec<&str> = body["tools"]
            .as_array()
            .expect("tools")
            .iter()
            .filter_map(|tool| tool.pointer("/function/name").and_then(Value::as_str))
            .collect();
        assert_eq!(names, vec!["web_search", "web_fetch"]);
    }

    #[tokio::test]
    #[ignore = "nécessite GLM_TEST_KEY / GLM_TEST_BASE / GLM_TEST_MODEL"]
    async fn streams_from_a_real_endpoint() {
        let Ok(key) = std::env::var("GLM_TEST_KEY") else {
            return;
        };
        let base = std::env::var("GLM_TEST_BASE").expect("base");
        let model = std::env::var("GLM_TEST_MODEL").expect("modèle");
        let provider = OpenAiProvider::new(&base, Some(key));
        let mut receiver = provider
            .chat(
                &model,
                vec![Message::user("Réponds uniquement par le mot bonjour.")],
                Vec::new(),
                CancellationToken::new(),
            )
            .await
            .expect("stream");
        let mut text = String::new();
        let mut done = false;
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => text.push_str(&delta),
                ChatEvent::Done { .. } => {
                    done = true;
                    break;
                }
                ChatEvent::Error { message } => panic!("erreur provider : {message}"),
                _ => {}
            }
        }
        assert!(done, "stream non terminé");
        assert!(!text.trim().is_empty(), "aucun token reçu");
    }
}
