//! Résilience d'exécution : classification d'erreurs et backoff exponentiel.

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use glm_llm::provider::{ChatStream, PreparedToolPayload, Provider};
use glm_llm::{Message, SamplingOptions, ToolDefinition};
use tokio_util::sync::CancellationToken;

/// Nombre maximal d'essais (outils et appels provider).
pub const MAX_ATTEMPTS: usize = 4;
/// Délai de base du backoff exponentiel : 200 → 400 → 800 → 1 600 ms.
pub const BASE_DELAY_MS: u64 = 200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    Network,
    RateLimit,
    Timeout,
    Model,
    Client,
    Server,
    Unknown,
}

impl ErrorClass {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Network => "network",
            Self::RateLimit => "rate_limit",
            Self::Timeout => "timeout",
            Self::Model => "model",
            Self::Client => "client",
            Self::Server => "server",
            Self::Unknown => "unknown",
        }
    }

    pub fn is_retryable(self) -> bool {
        !matches!(self, Self::Client | Self::Model)
    }
}

/// Classe une erreur à partir de son message (erreur provider, outil, HTTP).
pub fn classify_error(message: &str) -> ErrorClass {
    let lower = message.to_lowercase();
    if lower.contains("429")
        || lower.contains("rate limit")
        || lower.contains("rate_limit")
        || lower.contains("too many requests")
        || lower.contains("quota exceeded")
    {
        return ErrorClass::RateLimit;
    }
    if lower.contains("timeout")
        || lower.contains("timed out")
        || lower.contains("time out")
        || lower.contains("délai dépassé")
        || lower.contains("delai depasse")
    {
        return ErrorClass::Timeout;
    }
    if (lower.contains("model") || lower.contains("modèle") || lower.contains("modele"))
        && (lower.contains("not found")
            || lower.contains("invalid")
            || lower.contains("inconnu")
            || lower.contains("unknown")
            || lower.contains("does not exist")
            || lower.contains("introuvable")
            || lower.contains("context length")
            || lower.contains("context window")
            || lower.contains("contexte"))
    {
        return ErrorClass::Model;
    }
    if lower.contains("http 5")
        || lower.contains("500")
        || lower.contains("502")
        || lower.contains("503")
        || lower.contains("504")
        || lower.contains("internal server")
        || lower.contains("server error")
    {
        return ErrorClass::Server;
    }
    if lower.contains("http 4")
        || lower.contains("http 400")
        || lower.contains("http 401")
        || lower.contains("http 403")
        || lower.contains("http 404")
        || lower.contains("http 422")
        || lower.contains("bad request")
        || lower.contains("unauthorized")
        || lower.contains("forbidden")
        || lower.contains("not found")
    {
        return ErrorClass::Client;
    }
    if lower.contains("connection")
        || lower.contains("connect")
        || lower.contains("network")
        || lower.contains("réseau")
        || lower.contains("reseau")
        || lower.contains("dns")
        || lower.contains("unreachable")
        || lower.contains("refused")
        || lower.contains("reset")
        || lower.contains("broken pipe")
        || lower.contains("tls")
        || lower.contains("ssl")
        || lower.contains("injoignable")
        || lower.contains("error sending request")
    {
        return ErrorClass::Network;
    }
    if lower.contains("model") || lower.contains("contexte") || lower.contains("context") {
        return ErrorClass::Model;
    }
    ErrorClass::Unknown
}

/// Lit `Retry-After: <secondes>` dans un message d'erreur, s'il est présent.
pub fn retry_after_secs(message: &str) -> Option<u64> {
    let lower = message.to_lowercase();
    let marker = "retry-after";
    let index = lower.find(marker)?;
    let rest = &message[index + marker.len()..];
    let rest = rest.trim_start_matches([':', ' ', '=', '"']);
    let digits: String = rest
        .chars()
        .take_while(|character| character.is_ascii_digit())
        .collect();
    digits.parse::<u64>().ok()
}

/// Délai avant le prochain essai (0-indexé : 200, 400, 800, 1600 ms).
pub fn backoff_delay_ms(attempt: usize, class: ErrorClass, retry_after: Option<u64>) -> u64 {
    if class == ErrorClass::RateLimit {
        if let Some(seconds) = retry_after {
            return seconds.saturating_mul(1000).min(60_000);
        }
    }
    BASE_DELAY_MS.saturating_mul(1u64 << attempt.min(10))
}

#[async_trait::async_trait]
pub trait RetryClock: Send + Sync {
    async fn sleep_ms(&self, millis: u64);
}

pub struct TokioClock;

#[async_trait::async_trait]
impl RetryClock for TokioClock {
    async fn sleep_ms(&self, millis: u64) {
        tokio::time::sleep(Duration::from_millis(millis)).await;
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetryFailure {
    pub last_error: String,
    pub class: ErrorClass,
    pub attempts: usize,
}

/// Vrai si une erreur d'outil est réellement transitoire (réseau, timeout,
/// rate limit ou 5xx). Les erreurs déterministes (fichier introuvable,
/// argument invalide, code de sortie non nul) ne doivent jamais être retenties.
pub fn is_transient_tool_error(message: &str) -> bool {
    matches!(
        classify_error(message),
        ErrorClass::RateLimit | ErrorClass::Timeout | ErrorClass::Server | ErrorClass::Network
    )
}

/// Variante de `retry_with_clock` pour les outils : échec immédiat sur toute
/// erreur non transitoire.
pub async fn retry_tool_with_clock<T, F, Fut>(
    max_attempts: usize,
    clock: &dyn RetryClock,
    mut operation: F,
) -> Result<T, RetryFailure>
where
    F: FnMut(usize) -> Fut,
    Fut: Future<Output = Result<T, String>>,
{
    let max_attempts = max_attempts.max(1);
    let mut attempt = 0usize;
    loop {
        match operation(attempt).await {
            Ok(value) => return Ok(value),
            Err(last_error) => {
                let class = classify_error(&last_error);
                let attempts = attempt + 1;
                if attempts >= max_attempts || !is_transient_tool_error(&last_error) {
                    return Err(RetryFailure {
                        last_error,
                        class,
                        attempts,
                    });
                }
                let delay = backoff_delay_ms(attempt, class, retry_after_secs(&last_error));
                clock.sleep_ms(delay).await;
                attempt += 1;
            }
        }
    }
}

/// Exécute une opération avec backoff exponentiel et classification d'erreur.
/// Les erreurs 4xx (hors 429) et erreurs de modèle ne sont jamais réessayées.
#[cfg(test)]
pub async fn retry_with_clock<T, F, Fut>(
    max_attempts: usize,
    clock: &dyn RetryClock,
    mut operation: F,
) -> Result<T, RetryFailure>
where
    F: FnMut(usize) -> Fut,
    Fut: Future<Output = Result<T, String>>,
{
    let max_attempts = max_attempts.max(1);
    let mut attempt = 0usize;
    loop {
        match operation(attempt).await {
            Ok(value) => return Ok(value),
            Err(last_error) => {
                let class = classify_error(&last_error);
                let attempts = attempt + 1;
                if attempts >= max_attempts || !class.is_retryable() {
                    return Err(RetryFailure {
                        last_error,
                        class,
                        attempts,
                    });
                }
                let delay = backoff_delay_ms(attempt, class, retry_after_secs(&last_error));
                clock.sleep_ms(delay).await;
                attempt += 1;
            }
        }
    }
}

/// Variante zéro-copie : chaque tentative ne clone que les `Arc`, jamais
/// l'historique de conversation ni les définitions d'outils.
pub async fn retry_llm_chat_shared(
    provider: &dyn Provider,
    model: &str,
    messages: Arc<Vec<Message>>,
    tools: Arc<Vec<ToolDefinition>>,
    sampling: SamplingOptions,
    cancel: CancellationToken,
    clock: &dyn RetryClock,
) -> Result<ChatStream, RetryFailure> {
    retry_llm_chat_prepared(
        provider, model, messages, tools, None, sampling, cancel, clock,
    )
    .await
}

/// Variante avec charge utile d'outils pré-sérialisée (réutilisée entre les
/// tours et les tentatives tant que la sélection d'outils ne change pas).
#[allow(clippy::too_many_arguments)]
pub async fn retry_llm_chat_prepared(
    provider: &dyn Provider,
    model: &str,
    messages: Arc<Vec<Message>>,
    tools: Arc<Vec<ToolDefinition>>,
    prepared: Option<&PreparedToolPayload>,
    sampling: SamplingOptions,
    cancel: CancellationToken,
    clock: &dyn RetryClock,
) -> Result<ChatStream, RetryFailure> {
    let max_attempts = MAX_ATTEMPTS;
    let mut attempt = 0usize;
    loop {
        if cancel.is_cancelled() {
            return Err(RetryFailure {
                last_error: "génération annulée".into(),
                class: ErrorClass::Client,
                attempts: attempt + 1,
            });
        }
        let result = provider
            .chat_shared_prepared(
                model,
                messages.clone(),
                tools.clone(),
                prepared,
                sampling.clone(),
                cancel.clone(),
            )
            .await
            .map_err(|error| error.to_string());
        match result {
            Ok(stream) => return Ok(stream),
            Err(last_error) => {
                let class = classify_error(&last_error);
                let attempts = attempt + 1;
                if attempts >= max_attempts || !class.is_retryable() {
                    return Err(RetryFailure {
                        last_error,
                        class,
                        attempts,
                    });
                }
                let delay = backoff_delay_ms(attempt, class, retry_after_secs(&last_error));
                clock.sleep_ms(delay).await;
                attempt += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct FakeClock {
        sleeps: Mutex<Vec<u64>>,
    }

    impl FakeClock {
        fn new() -> Self {
            Self {
                sleeps: Mutex::new(Vec::new()),
            }
        }

        fn sleeps(&self) -> Vec<u64> {
            self.sleeps.lock().expect("sleeps").clone()
        }
    }

    #[async_trait::async_trait]
    impl RetryClock for FakeClock {
        async fn sleep_ms(&self, millis: u64) {
            self.sleeps.lock().expect("sleeps").push(millis);
        }
    }

    #[test]
    fn classifies_network_rate_limit_timeout_model_and_4xx() {
        assert_eq!(
            classify_error("Chat : HTTP 429 Too Many Requests — Retry-After: 3"),
            ErrorClass::RateLimit
        );
        assert_eq!(
            classify_error("Ollama a répondu 503 — indisponible"),
            ErrorClass::Server
        );
        assert_eq!(
            classify_error("error sending request: connection refused"),
            ErrorClass::Network
        );
        assert_eq!(
            classify_error("le serveur MCP ne répond pas (timeout)"),
            ErrorClass::Timeout
        );
        assert_eq!(
            classify_error("HTTP 400 — model not found"),
            ErrorClass::Model
        );
        assert_eq!(
            classify_error("Chat : HTTP 401 — clé invalide"),
            ErrorClass::Client
        );
        assert_eq!(retry_after_secs("HTTP 429 Retry-After: 5"), Some(5));
        assert_eq!(retry_after_secs("HTTP 429 sans en-tête"), None);
        assert_eq!(backoff_delay_ms(0, ErrorClass::Network, None), 200);
        assert_eq!(backoff_delay_ms(1, ErrorClass::Network, None), 400);
        assert_eq!(backoff_delay_ms(2, ErrorClass::Network, None), 800);
        assert_eq!(backoff_delay_ms(3, ErrorClass::Network, None), 1600);
        assert_eq!(backoff_delay_ms(0, ErrorClass::RateLimit, Some(4)), 4000);
    }

    #[tokio::test]
    async fn retries_with_exponential_backoff_on_fake_clock() {
        let clock = FakeClock::new();
        let mut calls = 0usize;
        let result = retry_with_clock(MAX_ATTEMPTS, &clock, |_| {
            calls += 1;
            let attempt = calls;
            async move {
                if attempt < 4 {
                    Err("error sending request: connection reset".to_string())
                } else {
                    Ok("ok")
                }
            }
        })
        .await
        .expect("succès au 4e essai");
        assert_eq!(result, "ok");
        assert_eq!(calls, 4);
        assert_eq!(clock.sleeps(), vec![200, 400, 800]);
    }

    #[tokio::test]
    async fn does_not_retry_client_4xx_and_honours_retry_after_for_429() {
        let clock = FakeClock::new();
        let mut calls = 0usize;
        let failure = retry_with_clock::<(), _, _>(4, &clock, |_| {
            calls += 1;
            async { Err("Chat : HTTP 401 — clé invalide".to_string()) }
        })
        .await
        .expect_err("401 non réessayé");
        assert_eq!(calls, 1);
        assert_eq!(failure.class, ErrorClass::Client);
        assert!(clock.sleeps().is_empty());

        let clock_429 = FakeClock::new();
        let mut calls_429 = 0usize;
        let failure = retry_with_clock::<(), _, _>(3, &clock_429, |_| {
            calls_429 += 1;
            async { Err("Chat : HTTP 429 — Retry-After: 2".to_string()) }
        })
        .await
        .expect_err("429 épuisé");
        assert_eq!(calls_429, 3);
        assert_eq!(failure.class, ErrorClass::RateLimit);
        assert_eq!(clock_429.sleeps(), vec![2000, 2000]);
    }

    #[tokio::test]
    async fn tool_retries_fail_fast_on_deterministic_errors() {
        let clock = FakeClock::new();
        let mut calls = 0usize;
        let failure = retry_tool_with_clock::<(), _, _>(4, &clock, |_| {
            calls += 1;
            async { Err("Fichier introuvable : a.txt".to_string()) }
        })
        .await
        .expect_err("erreur déterministe");
        assert_eq!(calls, 1);
        assert_eq!(failure.attempts, 1);
        assert!(clock.sleeps().is_empty());

        let clock = FakeClock::new();
        let mut calls = 0usize;
        let result = retry_tool_with_clock(MAX_ATTEMPTS, &clock, |_| {
            calls += 1;
            let attempt = calls;
            async move {
                if attempt == 1 {
                    Err("timeout réseau".to_string())
                } else {
                    Ok("ok")
                }
            }
        })
        .await
        .expect("réseau transitoire");
        assert_eq!(result, "ok");
        assert_eq!(calls, 2);
        assert_eq!(clock.sleeps(), vec![200]);
    }

    #[tokio::test]
    async fn model_error_and_unknown_exhaustion_are_classified() {
        let clock = FakeClock::new();
        let failure = retry_with_clock::<(), _, _>(4, &clock, |_| async {
            Err("HTTP 404 — model not found".to_string())
        })
        .await
        .expect_err("modèle inconnu");
        assert_eq!(failure.class, ErrorClass::Model);
        assert_eq!(failure.attempts, 1);
        assert!(clock.sleeps().is_empty());
    }
}
