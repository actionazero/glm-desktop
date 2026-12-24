//! Proxy HTTP local de comptage pour `glm benchmark agents`.
//!
//! Chaque agent configuré pointe son endpoint vers ce proxy (même chemin de
//! base que le provider réel) ; le proxy relaie vers l'amont, compte les
//! jetons annoncés par le provider (OpenAI/Anthropic/Gemini) et estime le coût
//! avec les prix indicatifs. Les clés API transitent uniquement dans les
//! en-têtes, jamais dans les rapports.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use glm_agents::EndpointProtocol;
use serde::Serialize;
use serde_json::{json, Value};

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UsageTotals {
    pub requests: u64,
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cache_read_tokens: u64,
    pub cache_write_tokens: u64,
    pub estimated_cost_usd: f64,
    pub reported_cost_usd: f64,
    pub cost_usd: f64,
}

#[derive(Debug, Clone)]
pub struct ProxyRoute {
    pub upstream_origin: String,
    pub protocol: EndpointProtocol,
    pub openrouter: bool,
    pub price_in: Option<f64>,
    pub price_out: Option<f64>,
}

struct Inner {
    route: Mutex<Option<ProxyRoute>>,
    usage: Mutex<UsageTotals>,
}

pub struct MeteringProxy {
    port: u16,
    inner: Arc<Inner>,
    stop: Arc<AtomicBool>,
    handle: Option<JoinHandle<()>>,
}

impl MeteringProxy {
    pub fn start() -> Result<Self, String> {
        let listener =
            TcpListener::bind("127.0.0.1:0").map_err(|error| format!("proxy bind : {error}"))?;
        listener
            .set_nonblocking(true)
            .map_err(|error| format!("proxy nonblocking : {error}"))?;
        let port = listener
            .local_addr()
            .map_err(|error| format!("proxy adresse : {error}"))?
            .port();
        let inner = Arc::new(Inner {
            route: Mutex::new(None),
            usage: Mutex::new(UsageTotals::default()),
        });
        let stop = Arc::new(AtomicBool::new(false));
        let thread_inner = inner.clone();
        let thread_stop = stop.clone();
        let handle = thread::spawn(move || {
            while !thread_stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let inner = thread_inner.clone();
                        thread::spawn(move || {
                            let _ = handle_connection(stream, inner);
                        });
                    }
                    Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(10));
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            port,
            inner,
            stop,
            handle: Some(handle),
        })
    }

    /// Réécrit l'URL de base d'un provider pour conserver son préfixe de
    /// chemin tout en pointant l'origine sur le proxy local.
    pub fn base_url_for(&self, upstream_base: &str) -> String {
        let trimmed = upstream_base.trim_end_matches('/');
        let origin = upstream_origin(trimmed);
        let suffix = &trimmed[origin.len()..];
        format!("http://127.0.0.1:{}{}", self.port, suffix)
    }

    pub fn set_route(&self, route: ProxyRoute) {
        *self.inner.route.lock().expect("route proxy") = Some(route);
    }

    pub fn reset_usage(&self) {
        *self.inner.usage.lock().expect("usage proxy") = UsageTotals::default();
    }

    pub fn usage(&self) -> UsageTotals {
        self.inner.usage.lock().expect("usage proxy").clone()
    }
}

impl Drop for MeteringProxy {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = TcpStream::connect(("127.0.0.1", self.port));
        if let Some(handle) = self.handle.take() {
            let _ = handle.join();
        }
    }
}

pub fn upstream_origin(base_url: &str) -> String {
    let trimmed = base_url.trim().trim_end_matches('/');
    match trimmed.find("://") {
        Some(scheme_end) => {
            let rest = &trimmed[scheme_end + 3..];
            match rest.find('/') {
                Some(path_start) => trimmed[..scheme_end + 3 + path_start].to_string(),
                None => trimmed.to_string(),
            }
        }
        None => trimmed.to_string(),
    }
}

/// Prix indicatifs ($/million de jetons), alignés sur l'estimation de
/// l'application desktop.
pub fn estimate_prices(model: Option<&str>) -> Option<(f64, f64)> {
    let id = model.unwrap_or("").to_lowercase();
    if id.contains("deepseek") {
        Some((0.27, 1.10))
    } else if id.contains("claude") {
        Some((3.0, 15.0))
    } else if id.contains("gemini") && id.contains("flash") {
        Some((0.10, 0.40))
    } else if id.contains("gemini") {
        Some((1.25, 5.0))
    } else if id.contains("gpt-4o-mini") {
        Some((0.15, 0.60))
    } else if id.contains("gpt-4o") {
        Some((2.50, 10.0))
    } else if id.contains("o3") || id.contains("o4") {
        Some((1.10, 4.40))
    } else if id.contains("mistral-large") {
        Some((2.0, 6.0))
    } else if id.contains("grok") {
        Some((3.0, 15.0))
    } else if id.contains("llama-3.3-70b") {
        Some((0.59, 0.79))
    } else {
        None
    }
}

fn handle_connection(mut stream: TcpStream, inner: Arc<Inner>) -> Result<(), String> {
    stream.set_read_timeout(Some(Duration::from_secs(120))).ok();
    stream
        .set_write_timeout(Some(Duration::from_secs(120)))
        .ok();
    let mut reader = BufReader::new(stream.try_clone().map_err(|error| error.to_string())?);
    let mut request_line = String::new();
    if reader
        .read_line(&mut request_line)
        .map_err(|error| error.to_string())?
        == 0
    {
        return Ok(());
    }
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_string();
    let target = parts.next().unwrap_or("/").to_string();
    let mut headers: Vec<(String, String)> = Vec::new();
    loop {
        let mut line = String::new();
        if reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            break;
        }
        let trimmed = line.trim_end_matches(['\r', '\n']);
        if trimmed.is_empty() {
            break;
        }
        if let Some((key, value)) = trimmed.split_once(':') {
            headers.push((key.trim().to_string(), value.trim().to_string()));
        }
    }
    let header_value = |name: &str| {
        headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.clone())
    };
    if header_value("expect")
        .is_some_and(|value| value.to_ascii_lowercase().contains("100-continue"))
    {
        let _ = stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        let _ = stream.flush();
    }
    let body = if let Some(length) =
        header_value("content-length").and_then(|value| value.parse::<usize>().ok())
    {
        let mut buffer = vec![0u8; length];
        reader
            .read_exact(&mut buffer)
            .map_err(|error| error.to_string())?;
        buffer
    } else if header_value("transfer-encoding")
        .is_some_and(|value| value.to_ascii_lowercase().contains("chunked"))
    {
        read_chunked(&mut reader)?
    } else {
        Vec::new()
    };
    let route = inner
        .route
        .lock()
        .map_err(|_| "route proxy verrouillée".to_string())?
        .clone()
        .ok_or_else(|| "aucune route proxy active".to_string())?;
    let body = maybe_inject_usage(&route, &target, &body);
    let path = if target.starts_with("http://") || target.starts_with("https://") {
        match target.find("://") {
            Some(index) => match target[index + 3..].find('/') {
                Some(path_index) => target[index + 3 + path_index..].to_string(),
                None => "/".to_string(),
            },
            None => target.clone(),
        }
    } else {
        target.clone()
    };
    let url = format!("{}{}", route.upstream_origin, path);
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(600))
        .build()
        .map_err(|error| format!("client proxy : {error}"))?;
    let request_method = reqwest::Method::from_bytes(method.as_bytes())
        .map_err(|error| format!("méthode proxy : {error}"))?;
    let mut builder = client.request(request_method, &url);
    for (key, value) in &headers {
        let lower = key.to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "host"
                | "content-length"
                | "transfer-encoding"
                | "connection"
                | "accept-encoding"
                | "expect"
                | "proxy-connection"
        ) {
            continue;
        }
        if let (Ok(name), Ok(header_value)) = (
            reqwest::header::HeaderName::from_bytes(key.as_bytes()),
            reqwest::header::HeaderValue::from_str(value),
        ) {
            builder = builder.header(name, header_value);
        }
    }
    builder = builder.header("accept-encoding", "identity");
    if !body.is_empty() {
        builder = builder.body(body);
    }
    let mut response = match builder.send() {
        Ok(response) => response,
        Err(error) => {
            let payload =
                json!({ "error": { "message": format!("proxy amont : {error}") } }).to_string();
            let _ = write_plain_error(&mut stream, 502, "Bad Gateway", &payload);
            return Ok(());
        }
    };
    let status = response.status();
    let mut head = format!(
        "HTTP/1.1 {} {}\r\n",
        status.as_u16(),
        status.canonical_reason().unwrap_or("")
    );
    for (name, value) in response.headers().iter() {
        let lower = name.as_str().to_ascii_lowercase();
        if matches!(
            lower.as_str(),
            "content-length" | "transfer-encoding" | "connection" | "content-encoding"
        ) {
            continue;
        }
        if let Ok(text) = value.to_str() {
            head.push_str(&format!("{}: {}\r\n", name.as_str(), text));
        }
    }
    head.push_str("Transfer-Encoding: chunked\r\nConnection: close\r\n\r\n");
    stream
        .write_all(head.as_bytes())
        .map_err(|error| error.to_string())?;
    stream.flush().map_err(|error| error.to_string())?;
    let is_sse = response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.to_ascii_lowercase().contains("text/event-stream"));
    let mut collected = Vec::new();
    let mut pending = Vec::new();
    let mut buffer = [0u8; 8192];
    loop {
        match response.read(&mut buffer) {
            Ok(0) => break,
            Ok(count) => {
                let chunk = &buffer[..count];
                if collected.len() < 20 * 1024 * 1024 {
                    collected.extend_from_slice(chunk);
                }
                if is_sse {
                    pending.extend_from_slice(chunk);
                    let mut forwarded = Vec::new();
                    while let Some(position) = pending.iter().position(|byte| *byte == b'\n') {
                        let line: Vec<u8> = pending.drain(..=position).collect();
                        let first = line.iter().find(|byte| !matches!(byte, b' ' | b'\t'));
                        if first == Some(&b':') {
                            continue;
                        }
                        forwarded.extend_from_slice(&line);
                    }
                    if !forwarded.is_empty() {
                        write_chunk(&mut stream, &forwarded)?;
                        stream.flush().map_err(|error| error.to_string())?;
                    }
                } else {
                    write_chunk(&mut stream, chunk)?;
                    stream.flush().map_err(|error| error.to_string())?;
                }
            }
            Err(_) => break,
        }
    }
    if is_sse && !pending.is_empty() {
        let first = pending.iter().find(|byte| !matches!(byte, b' ' | b'\t'));
        if first != Some(&b':') {
            let _ = write_chunk(&mut stream, &pending);
        }
    }
    let _ = stream.write_all(b"0\r\n\r\n");
    let _ = stream.flush();
    let text = String::from_utf8_lossy(&collected);
    let per_request = parse_usage_body(&text);
    let estimated = match (route.price_in, route.price_out) {
        (Some(input), Some(output)) => {
            (per_request.prompt as f64 * input + per_request.completion as f64 * output)
                / 1_000_000.0
        }
        _ => 0.0,
    };
    let reported = per_request.reported_cost.unwrap_or(0.0);
    let cost = if reported > 0.0 { reported } else { estimated };
    let mut usage = inner
        .usage
        .lock()
        .map_err(|_| "usage proxy verrouillé".to_string())?;
    usage.requests += 1;
    usage.prompt_tokens += per_request.prompt;
    usage.completion_tokens += per_request.completion;
    usage.cache_read_tokens += per_request.cache_read;
    usage.cache_write_tokens += per_request.cache_write;
    usage.reported_cost_usd += reported;
    usage.estimated_cost_usd += estimated;
    usage.cost_usd += cost;
    Ok(())
}

fn write_chunk(stream: &mut TcpStream, chunk: &[u8]) -> Result<(), String> {
    let prefix = format!("{:x}\r\n", chunk.len());
    stream
        .write_all(prefix.as_bytes())
        .map_err(|error| error.to_string())?;
    stream.write_all(chunk).map_err(|error| error.to_string())?;
    stream.write_all(b"\r\n").map_err(|error| error.to_string())
}

fn write_plain_error(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    payload: &str,
) -> Result<(), String> {
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    stream
        .write_all(head.as_bytes())
        .map_err(|error| error.to_string())?;
    stream
        .write_all(payload.as_bytes())
        .map_err(|error| error.to_string())?;
    stream.flush().map_err(|error| error.to_string())
}

fn read_chunked(reader: &mut impl BufRead) -> Result<Vec<u8>, String> {
    let mut result = Vec::new();
    loop {
        let mut line = String::new();
        if reader
            .read_line(&mut line)
            .map_err(|error| error.to_string())?
            == 0
        {
            break;
        }
        let size_text = line.trim().split(';').next().unwrap_or("").trim();
        let size = usize::from_str_radix(size_text, 16)
            .map_err(|error| format!("chunk proxy invalide : {error}"))?;
        if size == 0 {
            let mut trailer = String::new();
            let _ = reader.read_line(&mut trailer);
            break;
        }
        let mut chunk = vec![0u8; size];
        reader
            .read_exact(&mut chunk)
            .map_err(|error| error.to_string())?;
        result.extend_from_slice(&chunk);
        let mut crlf = [0u8; 2];
        reader
            .read_exact(&mut crlf)
            .map_err(|error| error.to_string())?;
    }
    Ok(result)
}

fn maybe_inject_usage(route: &ProxyRoute, target: &str, body: &[u8]) -> Vec<u8> {
    if route.protocol != EndpointProtocol::Openai
        || !target.contains("/chat/completions")
        || body.is_empty()
    {
        return body.to_vec();
    }
    let Ok(mut value) = serde_json::from_slice::<Value>(body) else {
        return body.to_vec();
    };
    let Some(object) = value.as_object_mut() else {
        return body.to_vec();
    };
    if object.get("stream").and_then(Value::as_bool) == Some(true) {
        let entry = object.entry("stream_options").or_insert_with(|| json!({}));
        if let Some(options) = entry.as_object_mut() {
            options.insert("include_usage".to_string(), json!(true));
        }
    }
    if route.openrouter {
        let entry = object.entry("usage").or_insert_with(|| json!({}));
        if let Some(options) = entry.as_object_mut() {
            options.insert("include".to_string(), json!(true));
        }
    }
    serde_json::to_vec(&value).unwrap_or_else(|_| body.to_vec())
}

#[derive(Debug, Default)]
struct ResponseUsage {
    prompt: u64,
    completion: u64,
    cache_read: u64,
    cache_write: u64,
    reported_cost: Option<f64>,
}

fn parse_usage_body(text: &str) -> ResponseUsage {
    let mut usage = ResponseUsage::default();
    if let Ok(value) = serde_json::from_str::<Value>(text.trim()) {
        scan_value(&value, &mut usage);
    }
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let payload = line.strip_prefix("data:").map(str::trim).unwrap_or(line);
        if payload == "[DONE]" || payload.is_empty() {
            continue;
        }
        if let Ok(value) = serde_json::from_str::<Value>(payload) {
            scan_value(&value, &mut usage);
        }
    }
    usage
}

fn scan_value(value: &Value, usage: &mut ResponseUsage) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                if matches!(key.as_str(), "usage" | "usageMetadata" | "usage_metadata") {
                    scan_usage(child, usage);
                }
                scan_value(child, usage);
            }
        }
        Value::Array(items) => {
            for item in items {
                scan_value(item, usage);
            }
        }
        _ => {}
    }
}

fn scan_usage(value: &Value, usage: &mut ResponseUsage) {
    match value {
        Value::Object(map) => {
            for (key, child) in map {
                let number = match child {
                    Value::Number(number) => number.as_f64(),
                    Value::String(text) => text.parse::<f64>().ok(),
                    _ => None,
                };
                if let Some(number) = number {
                    match key.as_str() {
                        "prompt_tokens" | "input_tokens" | "promptTokenCount" => {
                            usage.prompt = usage.prompt.max(number.max(0.0) as u64);
                        }
                        "completion_tokens"
                        | "output_tokens"
                        | "candidatesTokenCount"
                        | "outputTokenCount" => {
                            usage.completion = usage.completion.max(number.max(0.0) as u64);
                        }
                        "cache_read_input_tokens" | "cached_tokens" | "cachedContentTokenCount" => {
                            usage.cache_read = usage.cache_read.max(number.max(0.0) as u64);
                        }
                        "cache_creation_input_tokens" => {
                            usage.cache_write = usage.cache_write.max(number.max(0.0) as u64);
                        }
                        "cost" | "total_cost" | "totalCost" | "cost_usd" => {
                            let cost = number.max(0.0);
                            usage.reported_cost =
                                Some(usage.reported_cost.unwrap_or(0.0).max(cost));
                        }
                        _ => {}
                    }
                }
                scan_usage(child, usage);
            }
        }
        Value::Array(items) => {
            for item in items {
                scan_usage(item, usage);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    #[test]
    fn rewrites_base_url_preserving_path_prefix() {
        let proxy = MeteringProxy::start().expect("proxy");
        assert_eq!(
            proxy.base_url_for("https://api.deepseek.com/v1"),
            format!("http://127.0.0.1:{}/v1", proxy.port)
        );
        assert_eq!(
            proxy.base_url_for("https://openrouter.ai/api"),
            format!("http://127.0.0.1:{}/api", proxy.port)
        );
        assert_eq!(
            upstream_origin("https://openrouter.ai/api/v1"),
            "https://openrouter.ai"
        );
    }

    #[test]
    fn estimates_indicative_prices() {
        assert_eq!(estimate_prices(Some("deepseek-flash")), Some((0.27, 1.10)));
        assert_eq!(
            estimate_prices(Some("google/gemini-3.5-flash")),
            Some((0.10, 0.40))
        );
        assert_eq!(estimate_prices(Some("custom-inconnu")), None);
    }

    #[test]
    fn parses_usage_from_openai_anthropic_and_gemini_payloads() {
        let openai = "data: {\"choices\":[{\"delta\":{\"content\":\"OK\"}}]}\n\ndata: {\"choices\":[],\"usage\":{\"prompt_tokens\":120,\"completion_tokens\":8,\"total_tokens\":128}}\n\ndata: [DONE]\n";
        let usage = parse_usage_body(openai);
        assert_eq!(usage.prompt, 120);
        assert_eq!(usage.completion, 8);
        assert_eq!(usage.reported_cost, None);

        let anthropic = "event: message_start\ndata: {\"message\":{\"usage\":{\"input_tokens\":200,\"output_tokens\":1}}}\n\nevent: message_delta\ndata: {\"usage\":{\"output_tokens\":42}}\n";
        let usage = parse_usage_body(anthropic);
        assert_eq!(usage.prompt, 200);
        assert_eq!(usage.completion, 42);

        let gemini = r#"{"usageMetadata":{"promptTokenCount":300,"candidatesTokenCount":25,"cachedContentTokenCount":40}}"#;
        let usage = parse_usage_body(gemini);
        assert_eq!(usage.prompt, 300);
        assert_eq!(usage.completion, 25);
        assert_eq!(usage.cache_read, 40);

        let openrouter =
            "{\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":50,\"cost\":0.00042}}";
        let usage = parse_usage_body(openrouter);
        assert_eq!(usage.reported_cost, Some(0.00042));
    }

    #[test]
    fn forwards_sse_response_and_counts_tokens_and_cost() {
        let upstream = TcpListener::bind("127.0.0.1:0").expect("amont");
        let up_port = upstream.local_addr().unwrap().port();
        let (tx, rx) = mpsc::channel();
        let server = thread::spawn(move || {
            let (mut stream, _) = upstream.accept().expect("accept");
            let mut reader = BufReader::new(stream.try_clone().unwrap());
            let mut request_line = String::new();
            reader.read_line(&mut request_line).unwrap();
            let mut length = 0usize;
            loop {
                let mut line = String::new();
                reader.read_line(&mut line).unwrap();
                let trimmed = line.trim_end_matches(['\r', '\n']);
                if trimmed.is_empty() {
                    break;
                }
                if let Some((key, value)) = trimmed.split_once(':') {
                    if key.eq_ignore_ascii_case("content-length") {
                        length = value.trim().parse().unwrap_or(0);
                    }
                }
            }
            let mut body = vec![0u8; length];
            reader.read_exact(&mut body).unwrap();
            tx.send(String::from_utf8_lossy(&body).into_owned())
                .unwrap();
            let response = ": OPENROUTER PROCESSING\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"O\"}}]}\n\ndata: {\"choices\":[{\"delta\":{\"content\":\"K\"}}],\"usage\":{\"prompt_tokens\":100,\"completion_tokens\":20}}\n\ndata: [DONE]\n\n";
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                response.len()
            );
            stream.write_all(head.as_bytes()).unwrap();
            stream.write_all(response.as_bytes()).unwrap();
            stream.flush().unwrap();
        });
        let proxy = MeteringProxy::start().expect("proxy");
        let prices = estimate_prices(Some("deepseek-flash")).unwrap();
        proxy.set_route(ProxyRoute {
            upstream_origin: format!("http://127.0.0.1:{up_port}"),
            protocol: EndpointProtocol::Openai,
            openrouter: false,
            price_in: Some(prices.0),
            price_out: Some(prices.1),
        });
        proxy.reset_usage();
        let client = reqwest::blocking::Client::new();
        let url = format!(
            "{}/chat/completions",
            proxy.base_url_for(&format!("http://127.0.0.1:{up_port}/v1"))
        );
        let response = client
            .post(&url)
            .bearer_auth("sk-test-ne-doit-pas-fuiter")
            .json(&json!({
                "model": "deepseek-flash",
                "stream": true,
                "messages": [{"role": "user", "content": "bonjour"}]
            }))
            .send()
            .expect("réponse proxy");
        assert!(response.status().is_success());
        let body = response.text().expect("corps");
        assert!(body.contains("\"content\":\"O\""));
        assert!(body.contains("\"content\":\"K\""));
        assert!(!body.contains("OPENROUTER PROCESSING"));
        let received = rx
            .recv_timeout(Duration::from_secs(5))
            .expect("requête amont");
        assert!(received.contains("include_usage"));
        assert!(!received.contains("sk-test-ne-doit-pas-fuiter"));
        server.join().unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let usage = loop {
            let usage = proxy.usage();
            if usage.requests >= 1 || std::time::Instant::now() >= deadline {
                break usage;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        assert_eq!(usage.requests, 1);
        assert_eq!(usage.prompt_tokens, 100);
        assert_eq!(usage.completion_tokens, 20);
        assert!(
            (usage.estimated_cost_usd - (100.0 * 0.27 + 20.0 * 1.10) / 1_000_000.0).abs() < 1e-12
        );
        assert!((usage.cost_usd - usage.estimated_cost_usd).abs() < 1e-12);
        let serialized = serde_json::to_string(&usage).unwrap();
        assert!(!serialized.contains("sk-test-ne-doit-pas-fuiter"));
    }
}
