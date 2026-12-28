//! Provider Google Gemini : `streamGenerateContent` (SSE) et listing des modèles.

use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;
use futures_util::StreamExt;
use serde_json::{json, Value};
use tokio::sync::mpsc::{unbounded_channel, UnboundedSender};
use tokio_util::sync::CancellationToken;

use crate::provider::{
    trim_trailing_slash, ChatStream, LineBuffer, ModelInfo, PreparedToolPayload, Protocol,
    Provider, ProviderHealth,
};
use crate::sampling::SamplingOptions;
use crate::{ChatEvent, LlmError, Message, Role, ToolDefinition, Usage};

#[derive(Clone)]
pub struct GoogleProvider {
    http: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
}

impl GoogleProvider {
    pub fn new(base_url: &str, api_key: Option<String>) -> Self {
        Self {
            http: crate::provider::shared_http_client(),
            base_url: trim_trailing_slash(base_url),
            api_key,
        }
    }

    fn api_root(&self) -> String {
        if self.base_url.ends_with("/v1beta") {
            self.base_url.clone()
        } else {
            format!("{}/v1beta", self.base_url)
        }
    }

    fn request(
        &self,
        method: reqwest::Method,
        path: &str,
    ) -> Result<reqwest::RequestBuilder, LlmError> {
        let key = self
            .api_key
            .as_deref()
            .filter(|key| !key.is_empty())
            .ok_or_else(|| LlmError::Provider("Clé API Google manquante.".into()))?;
        Ok(self
            .http
            .request(method, format!("{}{path}", self.api_root()))
            .header("x-goog-api-key", key))
    }
}

#[async_trait]
impl Provider for GoogleProvider {
    fn protocol(&self) -> Protocol {
        Protocol::Google
    }

    fn base_url(&self) -> String {
        self.base_url.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        let response = self
            .request(reqwest::Method::GET, "/models?pageSize=1000")?
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(LlmError::Provider(format!(
                "Listing Gemini : HTTP {status} — {}",
                body.chars().take(300).collect::<String>()
            )));
        }
        let payload: Value = response.json().await?;
        Ok(payload
            .get("models")
            .and_then(Value::as_array)
            .map(|models| {
                models
                    .iter()
                    .filter(|model| {
                        model
                            .get("supportedGenerationMethods")
                            .and_then(Value::as_array)
                            .map(|methods| methods.iter().any(|method| method == "generateContent"))
                            .unwrap_or(false)
                    })
                    .filter_map(|model| model.get("name").and_then(Value::as_str))
                    .map(|name| name.strip_prefix("models/").unwrap_or(name))
                    .map(|name| ModelInfo {
                        name: name.to_string(),
                        vision: true,
                        tools: true,
                        ..ModelInfo::default()
                    })
                    .collect()
            })
            .unwrap_or_default())
    }

    async fn chat_with_options(
        &self,
        model: &str,
        messages: Vec<Message>,
        tools: Vec<ToolDefinition>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let body = google_chat_body(&messages, &tools, &options);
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
        let body = google_chat_body(&messages, &tools, &options);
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
            Some(prepared) if !tools.is_empty() => Some(prepared.google_tools(&tools)),
            _ => None,
        };
        let body = google_chat_body_prepared(&messages, tools_payload, &options);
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

impl GoogleProvider {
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
        let path = format!("/models/{model}:streamGenerateContent?alt=sse");
        let response = self
            .request(reqwest::Method::POST, &path)?
            .json(&body)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let detail = response.text().await.unwrap_or_default();
            return Err(LlmError::Provider(format!(
                "Gemini : HTTP {status} — {}",
                detail.chars().take(500).collect::<String>()
            )));
        }

        let mut stream = response.bytes_stream();
        let mut buffer = LineBuffer::default();
        let mut usage = Usage::default();
        let mut tool_index = 0u64;

        loop {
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
                        let Ok(value) = serde_json::from_str::<Value>(payload.trim()) else {
                            continue;
                        };
                        if let Some(message) = value.pointer("/error/message").and_then(Value::as_str) {
                            return Err(LlmError::Provider(message.to_string()));
                        }
                        if let Some(parts) = value
                            .pointer("/candidates/0/content/parts")
                            .and_then(Value::as_array)
                        {
                            for part in parts {
                                if let Some(text) = part.get("text").and_then(Value::as_str) {
                                    let _ = sender.send(ChatEvent::Token { delta: text.to_string() });
                                }
                                if let Some(call) = part.get("functionCall") {
                                    let name = call
                                        .get("name")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    if !name.is_empty() {
                                        tool_index += 1;
                                        let _ = sender.send(ChatEvent::ToolCall {
                                            id: format!("google-{tool_index}"),
                                            name,
                                            arguments: call.get("args").cloned().unwrap_or(Value::Null),
                                        });
                                    }
                                }
                            }
                        }
                        if let Some(metadata) = value.get("usageMetadata") {
                            usage.prompt_tokens = metadata
                                .get("promptTokenCount")
                                .and_then(Value::as_u64)
                                .unwrap_or(usage.prompt_tokens as u64) as u32;
                            usage.eval_tokens = metadata
                                .get("candidatesTokenCount")
                                .and_then(Value::as_u64)
                                .unwrap_or(usage.eval_tokens as u64) as u32;
                            if let Some(cached) = metadata
                                .get("cachedContentTokenCount")
                                .and_then(Value::as_u64)
                            {
                                usage.cached_tokens = cached as u32;
                            }
                        }
                    }
                }
            }
        }

        let _ = sender.send(ChatEvent::Done {
            usage,
            stopped: cancel.is_cancelled(),
        });
        Ok(())
    }
}

/// Corps `streamGenerateContent` réellement envoyé à Gemini.
fn google_chat_body(
    messages: &[Message],
    tools: &[ToolDefinition],
    options: &SamplingOptions,
) -> Value {
    let tools_payload =
        (!tools.is_empty()).then(|| PreparedToolPayload::default().google_tools(tools));
    google_chat_body_prepared(messages, tools_payload, options)
}

fn google_chat_body_prepared(
    messages: &[Message],
    tools_payload: Option<Value>,
    options: &SamplingOptions,
) -> Value {
    let system: Vec<String> = messages
        .iter()
        .filter(|message| message.role == Role::System)
        .map(|message| message.content.clone())
        .collect();
    let mut generation = json!({
        "maxOutputTokens": options.max_tokens.unwrap_or(8192),
    });
    if let Some(value) = options.temperature {
        generation["temperature"] = json!(value);
    }
    if let Some(value) = options.top_p {
        generation["topP"] = json!(value);
    }
    if !options.stop.is_empty() {
        generation["stopSequences"] = json!(options.stop);
    }
    if let Some(value) = options.seed {
        generation["seed"] = json!(value);
    }
    if let Some(value) = options.presence_penalty {
        generation["presencePenalty"] = json!(value);
    }
    if let Some(value) = options.frequency_penalty {
        generation["frequencyPenalty"] = json!(value);
    }
    let mut body = json!({
        "contents": google_contents(messages),
        "generationConfig": generation,
    });
    if !system.is_empty() {
        body["systemInstruction"] = json!({ "parts": [{ "text": system.join("\n\n") }] });
    }
    if let Some(tools_value) = tools_payload {
        body["tools"] = tools_value;
    }
    body
}

fn google_contents(messages: &[Message]) -> Vec<Value> {
    let mut output = Vec::new();
    for message in messages {
        if message.role == Role::System {
            continue;
        }
        if message.role == Role::Tool {
            output.push(json!({
                "role": "user",
                "parts": [{
                    "functionResponse": {
                        "name": message.tool_name,
                        "response": { "content": message.content }
                    }
                }]
            }));
            continue;
        }
        if message.role == Role::Assistant && !message.tool_calls.is_empty() {
            let mut parts: Vec<Value> = Vec::new();
            if !message.content.is_empty() {
                parts.push(json!({ "text": message.content }));
            }
            for call in &message.tool_calls {
                parts.push(json!({
                    "functionCall": { "name": call.name, "args": call.arguments }
                }));
            }
            output.push(json!({ "role": "model", "parts": parts }));
            continue;
        }
        let mut parts = vec![json!({ "text": message.content })];
        for image in &message.images {
            parts.push(json!({
                "inlineData": { "mimeType": "image/png", "data": image }
            }));
        }
        output.push(json!({
            "role": if message.role == Role::Assistant { "model" } else { "user" },
            "parts": parts,
        }));
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_api_root_once() {
        let provider = GoogleProvider::new(
            "https://generativelanguage.googleapis.com/v1beta",
            Some("k".into()),
        );
        assert_eq!(
            provider.api_root(),
            "https://generativelanguage.googleapis.com/v1beta"
        );
    }

    #[test]
    fn requires_api_key() {
        let provider = GoogleProvider::new("https://generativelanguage.googleapis.com", None);
        assert!(provider.request(reqwest::Method::GET, "/models").is_err());
    }

    #[test]
    fn sampling_options_are_written_to_the_generation_config() {
        let options = SamplingOptions {
            temperature: Some(0.25),
            top_p: Some(0.75),
            max_tokens: Some(256),
            stop: vec!["FIN".into()],
            seed: Some(11),
            presence_penalty: Some(0.25),
            frequency_penalty: Some(-0.125),
            think: None,
            ..SamplingOptions::default()
        };
        let body = google_chat_body(&[Message::user("Salut")], &[], &options);
        assert_eq!(body["generationConfig"]["temperature"], 0.25);
        assert_eq!(body["generationConfig"]["topP"], 0.75);
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 256);
        assert_eq!(body["generationConfig"]["stopSequences"], json!(["FIN"]));
        assert_eq!(body["generationConfig"]["seed"], 11);
        assert_eq!(body["generationConfig"]["presencePenalty"], 0.25);
        assert_eq!(body["generationConfig"]["frequencyPenalty"], -0.125);
    }

    #[test]
    fn default_options_keep_the_historical_output_limit() {
        let body = google_chat_body(&[Message::user("Salut")], &[], &SamplingOptions::default());
        assert_eq!(body["generationConfig"]["maxOutputTokens"], 8192);
        assert!(body["generationConfig"].get("temperature").is_none());
    }
}
