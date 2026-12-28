//! Provider Anthropic : Messages API + SSE.

use std::collections::BTreeMap;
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

const ANTHROPIC_VERSION: &str = "2023-06-01";
const MAX_TOKENS: u32 = 8192;

#[derive(Clone)]
pub struct AnthropicProvider {
    http: reqwest::Client,
    base_url: String,
    api_key: Option<String>,
}

impl AnthropicProvider {
    pub fn new(base_url: &str, api_key: Option<String>) -> Self {
        Self {
            http: crate::provider::shared_http_client(),
            base_url: trim_trailing_slash(base_url),
            api_key,
        }
    }

    fn api_root(&self) -> String {
        if self.base_url.ends_with("/v1") {
            self.base_url.clone()
        } else {
            format!("{}/v1", self.base_url)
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
            .ok_or_else(|| LlmError::Provider("Clé API Anthropic manquante.".into()))?;
        let mut request = self
            .http
            .request(method, format!("{}{path}", self.api_root()))
            .header("x-api-key", key)
            .header("anthropic-version", ANTHROPIC_VERSION);
        if crate::provider::anthropic_cache_ttl_1h() {
            request = request.header("anthropic-beta", "extended-cache-ttl-2025-04-11");
        }
        Ok(request)
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    fn protocol(&self) -> Protocol {
        Protocol::Anthropic
    }

    fn base_url(&self) -> String {
        self.base_url.clone()
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
        let response = self
            .request(reqwest::Method::GET, "/models")?
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let body = response.text().await.unwrap_or_default();
            return Err(LlmError::Provider(format!(
                "Listing Anthropic : HTTP {status} — {}",
                body.chars().take(300).collect::<String>()
            )));
        }
        let payload: Value = response.json().await?;
        Ok(payload
            .get("data")
            .and_then(Value::as_array)
            .map(|entries| {
                entries
                    .iter()
                    .filter_map(|entry| entry.get("id").and_then(Value::as_str))
                    .map(ModelInfo::simple)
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
        let body = anthropic_chat_body(model, &messages, &tools, &options);
        self.spawn_stream(body, cancel)
    }

    async fn chat_shared(
        &self,
        model: &str,
        messages: Arc<Vec<Message>>,
        tools: Arc<Vec<ToolDefinition>>,
        options: SamplingOptions,
        cancel: CancellationToken,
    ) -> Result<ChatStream, LlmError> {
        let body = anthropic_chat_body(model, &messages, &tools, &options);
        self.spawn_stream(body, cancel)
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
            Some(prepared) if !tools.is_empty() => Some(prepared.anthropic_tools(&tools)),
            _ => None,
        };
        let body = anthropic_chat_body_prepared(model, &messages, tools_payload, &options);
        self.spawn_stream(body, cancel)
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

impl AnthropicProvider {
    fn spawn_stream(&self, body: Value, cancel: CancellationToken) -> Result<ChatStream, LlmError> {
        let (sender, receiver) = unbounded_channel();
        let client = self.clone();
        tokio::spawn(async move {
            if let Err(error) = client.stream_chat_prepared(body, &cancel, &sender).await {
                let _ = sender.send(ChatEvent::Error {
                    message: error.to_string(),
                });
            }
        });
        Ok(receiver)
    }

    async fn stream_chat_prepared(
        &self,
        body: Value,
        cancel: &CancellationToken,
        sender: &UnboundedSender<ChatEvent>,
    ) -> Result<(), LlmError> {
        let response = self
            .request(reqwest::Method::POST, "/messages")?
            .json(&body)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            let detail = response.text().await.unwrap_or_default();
            return Err(LlmError::Provider(format!(
                "Anthropic : HTTP {status} — {}",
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
                        let Ok(value) = serde_json::from_str::<Value>(payload.trim()) else {
                            continue;
                        };
                        match value.get("type").and_then(Value::as_str).unwrap_or("") {
                            "message_start" => {
                                if let Some(tokens) = value
                                    .pointer("/message/usage/input_tokens")
                                    .and_then(Value::as_u64)
                                {
                                    usage.prompt_tokens = tokens as u32;
                                }
                                if let Some(tokens) = value
                                    .pointer("/message/usage/cache_read_input_tokens")
                                    .and_then(Value::as_u64)
                                {
                                    usage.cached_tokens = tokens as u32;
                                }
                                if let Some(tokens) = value
                                    .pointer("/message/usage/cache_creation_input_tokens")
                                    .and_then(Value::as_u64)
                                {
                                    usage.cache_creation_tokens = tokens as u32;
                                }
                            }
                            "content_block_start" => {
                                let index = value.get("index").and_then(Value::as_u64).unwrap_or(0);
                                if value.pointer("/content_block/type").and_then(Value::as_str) == Some("tool_use") {
                                    let entry = tools.entry(index).or_default();
                                    entry.0 = value.pointer("/content_block/id").and_then(Value::as_str).unwrap_or("").to_string();
                                    entry.1 = value.pointer("/content_block/name").and_then(Value::as_str).unwrap_or("").to_string();
                                }
                            }
                            "content_block_delta" => {
                                let index = value.get("index").and_then(Value::as_u64).unwrap_or(0);
                                match value.pointer("/delta/type").and_then(Value::as_str) {
                                    Some("text_delta") => {
                                        if let Some(text) = value.pointer("/delta/text").and_then(Value::as_str) {
                                            let _ = sender.send(ChatEvent::Token { delta: text.to_string() });
                                        }
                                    }
                                    Some("thinking_delta") => {
                                        if let Some(text) = value.pointer("/delta/thinking").and_then(Value::as_str) {
                                            let _ = sender.send(ChatEvent::Thinking { delta: text.to_string() });
                                        }
                                    }
                                    Some("input_json_delta") => {
                                        if let Some(partial) = value.pointer("/delta/partial_json").and_then(Value::as_str) {
                                            tools.entry(index).or_default().2.push_str(partial);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            "message_delta" => {
                                if let Some(tokens) = value
                                    .pointer("/usage/output_tokens")
                                    .and_then(Value::as_u64)
                                {
                                    usage.eval_tokens = tokens as u32;
                                }
                                if let Some(tokens) = value
                                    .pointer("/usage/cache_read_input_tokens")
                                    .and_then(Value::as_u64)
                                {
                                    usage.cached_tokens = tokens as u32;
                                }
                                if let Some(tokens) = value
                                    .pointer("/usage/cache_creation_input_tokens")
                                    .and_then(Value::as_u64)
                                {
                                    usage.cache_creation_tokens = tokens as u32;
                                }
                            }
                            "message_stop" => {
                                finished = true;
                                break 'outer;
                            }
                            "error" => {
                                let message = value
                                    .pointer("/error/message")
                                    .and_then(Value::as_str)
                                    .unwrap_or("erreur Anthropic");
                                return Err(LlmError::Provider(message.to_string()));
                            }
                            _ => {}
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

/// Corps `/messages` réellement envoyé à Anthropic.
fn anthropic_chat_body(
    model: &str,
    messages: &[Message],
    tools: &[ToolDefinition],
    options: &SamplingOptions,
) -> Value {
    let tools_payload =
        (!tools.is_empty()).then(|| PreparedToolPayload::default().anthropic_tools(tools));
    anthropic_chat_body_prepared(model, messages, tools_payload, options)
}

fn anthropic_chat_body_prepared(
    model: &str,
    messages: &[Message],
    tools_payload: Option<Value>,
    options: &SamplingOptions,
) -> Value {
    let system: Vec<String> = messages
        .iter()
        .filter(|message| message.role == Role::System)
        .map(|message| message.content.clone())
        .collect();
    let mut conversation = anthropic_messages(messages);
    // Points de cache incrémentaux adaptatifs : on conserve le dernier
    // message du tour précédent (ancre len-3 après ajout de la réponse
    // assistant + du résultat d'outil ou du nouveau message) et le dernier
    // message courant. Avec le système et le dernier outil, on reste dans la
    // limite Anthropic de 4 points de cache.
    mark_conversation_cache_breakpoints(&mut conversation);
    let mut body = json!({
        "model": model,
        "max_tokens": options.max_tokens.unwrap_or(MAX_TOKENS),
        "stream": true,
        "messages": conversation,
    });
    if let Some(value) = options.temperature {
        body["temperature"] = json!(value);
    }
    if let Some(value) = options.top_p {
        body["top_p"] = json!(value);
    }
    if !options.stop.is_empty() {
        body["stop_sequences"] = json!(options.stop);
    }
    if !system.is_empty() {
        body["system"] = json!([{
            "type": "text",
            "text": system.join("\n\n"),
            "cache_control": crate::provider::anthropic_cache_control(),
        }]);
    }
    if let Some(tools_value) = tools_payload {
        body["tools"] = tools_value;
    }
    body
}

/// Ajoute `cache_control: ephemeral` aux blocs de conversation servant
/// d'ancres incrémentales : dernier message du tour précédent (`len - 3`) et
/// dernier message courant (`len - 1`). Les messages plus courts sont tous
/// marqués. Convertit le contenu texte simple en bloc si nécessaire.
fn mark_conversation_cache_breakpoints(messages: &mut [Value]) {
    let length = messages.len();
    if length == 0 {
        return;
    }
    let indices: Vec<usize> = if length <= 2 {
        (0..length).collect()
    } else {
        vec![length - 3, length - 1]
    };
    for index in indices {
        let Some(message) = messages.get_mut(index) else {
            continue;
        };
        let Some(content) = message.get_mut("content") else {
            continue;
        };
        if let Some(text) = content.as_str().map(str::to_string) {
            *content = json!([{ "type": "text", "text": text }]);
        }
        let Some(block) = content.as_array_mut().and_then(|blocks| blocks.last_mut()) else {
            continue;
        };
        if let Some(object) = block.as_object_mut() {
            object.insert(
                "cache_control".into(),
                crate::provider::anthropic_cache_control(),
            );
        }
    }
}

fn anthropic_messages(messages: &[Message]) -> Vec<Value> {
    let mut output: Vec<Value> = Vec::new();
    for message in messages {
        if message.role == Role::System {
            continue;
        }
        if message.role == Role::Tool {
            let block = json!({
                "type": "tool_result",
                "tool_use_id": message.tool_call_id,
                "content": message.content,
            });
            if let Some(last) = output.last_mut() {
                if last.get("role").and_then(Value::as_str) == Some("user") {
                    if let Some(blocks) = last.get_mut("content").and_then(Value::as_array_mut) {
                        blocks.push(block);
                        continue;
                    }
                }
            }
            output.push(json!({ "role": "user", "content": [block] }));
            continue;
        }
        if message.role == Role::Assistant && !message.tool_calls.is_empty() {
            let mut blocks: Vec<Value> = Vec::new();
            if !message.content.is_empty() {
                blocks.push(json!({ "type": "text", "text": message.content }));
            }
            for call in &message.tool_calls {
                blocks.push(json!({
                    "type": "tool_use",
                    "id": call.id,
                    "name": call.name,
                    "input": call.arguments,
                }));
            }
            output.push(json!({ "role": "assistant", "content": blocks }));
            continue;
        }
        let role = if message.role == Role::Assistant {
            "assistant"
        } else {
            "user"
        };
        if message.images.is_empty() {
            output.push(json!({ "role": role, "content": message.content }));
        } else {
            let mut blocks = vec![json!({ "type": "text", "text": message.content })];
            for image in &message.images {
                blocks.push(json!({
                    "type": "image",
                    "source": { "type": "base64", "media_type": "image/png", "data": image }
                }));
            }
            output.push(json!({ "role": role, "content": blocks }));
        }
    }
    output
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requires_api_key() {
        let provider = AnthropicProvider::new("https://api.anthropic.com", None);
        assert!(provider.request(reqwest::Method::GET, "/models").is_err());
    }

    #[test]
    fn builds_v1_root_once() {
        let provider = AnthropicProvider::new("https://api.anthropic.com/v1/", Some("k".into()));
        assert_eq!(provider.api_root(), "https://api.anthropic.com/v1");
    }

    #[test]
    fn sampling_options_are_written_to_the_messages_request() {
        let options = SamplingOptions {
            temperature: Some(0.25),
            top_p: Some(0.5),
            max_tokens: Some(128),
            stop: vec!["FIN".into()],
            ..SamplingOptions::default()
        };
        let body = anthropic_chat_body("claude", &[Message::user("Salut")], &[], &options);
        assert_eq!(body["temperature"], 0.25);
        assert_eq!(body["top_p"], 0.5);
        assert_eq!(body["max_tokens"], 128);
        assert_eq!(body["stop_sequences"], json!(["FIN"]));
    }

    #[test]
    fn default_options_keep_the_historical_max_tokens() {
        let body = anthropic_chat_body(
            "claude",
            &[Message::user("Salut")],
            &[],
            &SamplingOptions::default(),
        );
        assert_eq!(body["max_tokens"], MAX_TOKENS);
        assert!(body.get("temperature").is_none());
        assert!(body.get("stop_sequences").is_none());
    }
    #[test]
    fn cache_breakpoints_anchor_previous_turn_and_latest_message() {
        let body = anthropic_chat_body(
            "claude",
            &[
                Message::system("préfixe stable"),
                Message::user("premier"),
                Message::assistant("réponse"),
                Message::user("dernier"),
            ],
            &[],
            &SamplingOptions::default(),
        );
        let messages = body["messages"].as_array().expect("messages");
        assert_eq!(messages.len(), 3);
        // Tour précédent (index 0 = len-3) et dernier message (index 2).
        assert_eq!(
            messages[0]["content"][0]["cache_control"]["type"],
            "ephemeral"
        );
        assert!(messages[1]["content"][0].get("cache_control").is_none());
        assert_eq!(
            messages[2]["content"][0]["cache_control"]["type"],
            "ephemeral"
        );
    }

    #[test]
    fn cache_breakpoints_survive_tool_turns_with_intermediate_assistant() {
        let mut conversation = vec![
            json!({ "role": "user", "content": "demande" }),
            json!({ "role": "assistant", "content": [{ "type": "tool_use", "id": "t1", "name": "read_file", "input": {} }] }),
            json!({ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "t1", "content": "ok" }] }),
            json!({ "role": "assistant", "content": [{ "type": "tool_use", "id": "t2", "name": "read_file", "input": {} }] }),
            json!({ "role": "user", "content": [{ "type": "tool_result", "tool_use_id": "t2", "content": "ok" }] }),
        ];
        mark_conversation_cache_breakpoints(&mut conversation);
        assert!(conversation[0]["content"][0].get("cache_control").is_none());
        assert!(conversation[1]["content"][0].get("cache_control").is_none());
        // Ancien dernier résultat (index 2 = len-3) conservé + nouveau dernier (index 4).
        assert_eq!(
            conversation[2]["content"][0]["cache_control"]["type"],
            "ephemeral"
        );
        assert!(conversation[3]["content"][0].get("cache_control").is_none());
        assert_eq!(
            conversation[4]["content"][0]["cache_control"]["type"],
            "ephemeral"
        );
    }

    #[test]
    fn system_and_last_tool_enable_ephemeral_prompt_cache() {
        let tool = |name: &str| ToolDefinition {
            name: name.into(),
            description: "desc".into(),
            parameters: json!({ "type": "object" }),
        };
        let body = anthropic_chat_body(
            "claude",
            &[Message::system("préfixe stable"), Message::user("Salut")],
            &[tool("read_file"), tool("edit_file")],
            &SamplingOptions::default(),
        );
        assert_eq!(body["system"][0]["cache_control"]["type"], "ephemeral");
        assert!(body["tools"][0].get("cache_control").is_none());
        assert_eq!(body["tools"][1]["cache_control"]["type"], "ephemeral");
    }
}
