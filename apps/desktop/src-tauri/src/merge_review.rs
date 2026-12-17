//! Revue LLM d'une proposition de merge de flotte.
//!
//! La revue produit des constats JSON structurés (bloquant / non-bloquant)
//! sans jamais bloquer l'application du merge : toute erreur du provider ou
//! réponse invalide est convertie en `MergeReview.error` (fail-open).

use std::sync::Arc;
use std::time::Duration;

use glm_agents::{MergeReview, MergeReviewFinding, TestReport};
use glm_llm::provider::Provider;
use glm_llm::{ChatEvent, Message, SamplingOptions};
use tokio_util::sync::CancellationToken;

const MAX_REVIEW_DIFF_CHARS: usize = 16_000;
const REVIEW_TIMEOUT: Duration = Duration::from_secs(90);

fn truncate_chars(value: &str, max: usize) -> String {
    if value.chars().count() <= max {
        return value.to_string();
    }
    let mut truncated: String = value.chars().take(max).collect();
    truncated.push_str("\n[… diff tronqué]");
    truncated
}

fn extract_json_object(raw: &str) -> Result<&str, String> {
    let trimmed = raw.trim();
    let start = trimmed
        .find('{')
        .ok_or_else(|| "aucun objet JSON dans la réponse de revue".to_string())?;
    let end = trimmed
        .rfind('}')
        .ok_or_else(|| "objet JSON incomplet dans la réponse de revue".to_string())?;
    if end < start {
        return Err("objet JSON mal formé dans la réponse de revue".into());
    }
    Ok(&trimmed[start..=end])
}

fn normalize_severity(raw: &str) -> String {
    match raw.trim().to_lowercase().as_str() {
        "blocking" | "bloquant" | "bloquante" | "critical" | "critique" => "blocking".to_string(),
        _ => "non_blocking".to_string(),
    }
}

/// Parse la réponse JSON du provider de revue (tolère les fences Markdown et
/// le texte autour de l'objet).
pub fn parse_review_response(raw: &str, model: &str) -> Result<MergeReview, String> {
    let json = extract_json_object(raw)?;
    let value: serde_json::Value =
        serde_json::from_str(json).map_err(|error| format!("JSON de revue invalide : {error}"))?;
    let findings_value = value
        .get("findings")
        .and_then(serde_json::Value::as_array)
        .ok_or_else(|| "champ findings manquant ou invalide".to_string())?;
    let mut findings = Vec::with_capacity(findings_value.len());
    for item in findings_value {
        let Some(object) = item.as_object() else {
            return Err("constat de revue non objet".into());
        };
        let severity = object
            .get("severity")
            .and_then(serde_json::Value::as_str)
            .map(normalize_severity)
            .unwrap_or_else(|| "non_blocking".to_string());
        let file = object
            .get("file")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .unwrap_or("—")
            .to_string();
        let line = object
            .get("line")
            .and_then(serde_json::Value::as_u64)
            .map(|value| value.min(u32::MAX as u64) as u32);
        let justification = object
            .get("justification")
            .or_else(|| object.get("message"))
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "constat de revue sans justification".to_string())?
            .to_string();
        findings.push(MergeReviewFinding {
            severity,
            file,
            line,
            justification,
        });
    }
    let summary = value
        .get("summary")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string);
    Ok(MergeReview {
        findings,
        summary,
        model: Some(model.to_string()),
        error: None,
    })
}

fn review_system_prompt() -> &'static str {
    "Tu es un relecteur de code rigoureux pour un merge de flotte. Analyse le diff fourni et rends des constats actionnables. \
Réponds uniquement par un objet JSON strict, sans markdown ni texte autour, avec exactement ce schéma : \
{\"summary\":\"...\",\"findings\":[{\"severity\":\"blocking|non_blocking\",\"file\":\"chemin\",\"line\":123,\"justification\":\"...\"}]}. \
Règles : blocking uniquement pour un bug réel, une régression, un risque de sécurité ou des tests cassés ; \
non_blocking pour le style, la lisibilité ou des suggestions ; file et line doivent citer le diff quand c'est possible ; \
ne renvoie aucun autre champ ; findings peut être vide si tout va bien."
}

fn review_user_prompt(diff: &str, files: &[String], tests: Option<&TestReport>) -> String {
    let mut prompt = format!(
        "Fichiers modifiés : {}\n",
        if files.is_empty() {
            "aucun".to_string()
        } else {
            files.join(", ")
        }
    );
    match tests {
        Some(report) => prompt.push_str(&format!(
            "Tests : {} ({})\n",
            if report.success { "verts" } else { "en échec" },
            report.command
        )),
        None => prompt.push_str("Tests : non exécutés\n"),
    }
    prompt.push_str("\nDiff :\n```diff\n");
    prompt.push_str(&truncate_chars(diff.trim(), MAX_REVIEW_DIFF_CHARS));
    prompt.push_str("\n```\n");
    prompt
}

async fn collect_review_text(
    provider: &dyn Provider,
    model: &str,
    messages: Vec<Message>,
) -> Result<String, String> {
    let mut receiver = provider
        .chat_with_options(
            model,
            messages,
            Vec::new(),
            SamplingOptions::default(),
            CancellationToken::new(),
        )
        .await
        .map_err(|error| error.to_string())?;
    let mut text = String::new();
    let collect = async {
        while let Some(event) = receiver.recv().await {
            match event {
                ChatEvent::Token { delta } => text.push_str(&delta),
                ChatEvent::Error { message } => return Err(message),
                ChatEvent::Done { .. } => break,
                ChatEvent::Thinking { .. } | ChatEvent::ToolCall { .. } => {}
            }
        }
        Ok::<(), String>(())
    };
    let timeout = tokio::time::timeout(REVIEW_TIMEOUT, collect).await;
    match timeout {
        Ok(Ok(())) => {}
        Ok(Err(error)) => return Err(error),
        Err(_) => return Err("délai de revue LLM dépassé".into()),
    }
    let text = text.trim().to_string();
    if text.is_empty() {
        Err("réponse vide du relecteur".into())
    } else {
        Ok(text)
    }
}

/// Exécute une revue LLM et renvoie des constats structurés. Toute erreur est
/// remontée à l'appelant (qui applique le fail-open).
pub async fn review_merge_with_provider(
    provider: &dyn Provider,
    model: &str,
    diff: &str,
    files: &[String],
    tests: Option<&TestReport>,
) -> Result<MergeReview, String> {
    let messages = vec![
        Message::system(review_system_prompt()),
        Message::user(review_user_prompt(diff, files, tests)),
    ];
    let raw = collect_review_text(provider, model, messages).await?;
    parse_review_response(&raw, model)
}

/// Variante fail-open utilisée par `propose_fleet_merge` : ne renvoie jamais
/// d'erreur et ne bloque jamais l'application du merge.
pub async fn review_merge_fail_open(
    target: Option<(Arc<dyn Provider>, String)>,
    diff: &str,
    files: &[String],
    tests: Option<&TestReport>,
) -> MergeReview {
    match target {
        None => MergeReview {
            findings: Vec::new(),
            summary: None,
            model: None,
            error: Some("Aucun provider disponible pour la revue LLM.".into()),
        },
        Some((provider, model)) => {
            match review_merge_with_provider(provider.as_ref(), &model, diff, files, tests).await {
                Ok(mut review) => {
                    review.model = Some(model);
                    review
                }
                Err(error) => MergeReview {
                    findings: Vec::new(),
                    summary: None,
                    model: Some(model),
                    error: Some(error),
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glm_llm::provider::{ModelInfo, Protocol};
    use glm_llm::{LlmError, ToolDefinition};
    use std::collections::VecDeque;
    use std::sync::Mutex;

    struct FakeProvider {
        responses: Mutex<VecDeque<Result<String, String>>>,
        calls: Mutex<usize>,
    }

    impl FakeProvider {
        fn new(responses: &[Result<&str, &str>]) -> Self {
            Self {
                responses: Mutex::new(
                    responses
                        .iter()
                        .map(|entry| match entry {
                            Ok(text) => Ok(text.to_string()),
                            Err(error) => Err(error.to_string()),
                        })
                        .collect(),
                ),
                calls: Mutex::new(0),
            }
        }

        fn calls(&self) -> usize {
            *self.calls.lock().expect("calls")
        }
    }

    #[async_trait::async_trait]
    impl Provider for FakeProvider {
        fn protocol(&self) -> Protocol {
            Protocol::OpenAiCompat
        }

        fn base_url(&self) -> String {
            "http://127.0.0.1:1/v1".into()
        }

        async fn list_models(&self) -> Result<Vec<ModelInfo>, LlmError> {
            Ok(vec![ModelInfo::simple("fake-model")])
        }

        async fn chat_with_options(
            &self,
            _model: &str,
            _messages: Vec<Message>,
            _tools: Vec<ToolDefinition>,
            _options: SamplingOptions,
            _cancel: CancellationToken,
        ) -> Result<glm_llm::provider::ChatStream, LlmError> {
            *self.calls.lock().expect("calls") += 1;
            let response = self
                .responses
                .lock()
                .expect("responses")
                .pop_front()
                .unwrap_or_else(|| Err("aucune réponse".into()));
            let (sender, receiver) = tokio::sync::mpsc::unbounded_channel();
            match response {
                Ok(text) => {
                    let _ = sender.send(ChatEvent::Token { delta: text });
                    let _ = sender.send(ChatEvent::Done {
                        usage: glm_llm::Usage::default(),
                        stopped: false,
                    });
                }
                Err(error) => {
                    let _ = sender.send(ChatEvent::Error { message: error });
                }
            }
            Ok(receiver)
        }

        async fn test_connection(&self) -> Result<glm_llm::provider::ProviderHealth, LlmError> {
            Ok(glm_llm::provider::ProviderHealth {
                latency_ms: 0,
                version: None,
                models: 0,
            })
        }
    }

    fn review_json() -> String {
        serde_json::json!({
            "summary": "Un blocage et un style",
            "findings": [
                { "severity": "blocking", "file": "src/lib.rs", "line": 42, "justification": "Panic possible" },
                { "severity": "non-blocking", "file": "src/lib.rs", "line": 10, "justification": "Nom peu clair" }
            ]
        })
        .to_string()
    }

    #[tokio::test]
    async fn produces_structured_findings_with_fake_provider() {
        let provider = FakeProvider::new(&[Ok(&review_json())]);
        let review = review_merge_with_provider(
            &provider,
            "fake-model",
            "diff --git a/src/lib.rs b/src/lib.rs",
            &["src/lib.rs".to_string()],
            None,
        )
        .await
        .expect("revue");
        assert_eq!(provider.calls(), 1);
        assert_eq!(review.findings.len(), 2);
        assert_eq!(review.findings[0].severity, "blocking");
        assert_eq!(review.findings[0].file, "src/lib.rs");
        assert_eq!(review.findings[0].line, Some(42));
        assert_eq!(review.findings[1].severity, "non_blocking");
        assert_eq!(review.summary.as_deref(), Some("Un blocage et un style"));
        assert_eq!(review.model.as_deref(), Some("fake-model"));
        assert!(review.error.is_none());
    }

    #[tokio::test]
    async fn review_failure_is_fail_open() {
        let provider = Arc::new(FakeProvider::new(&[Ok("pas du json")]));
        let review = review_merge_fail_open(
            Some((provider.clone(), "fake-model".into())),
            "diff",
            &[],
            None,
        )
        .await;
        assert!(review.findings.is_empty());
        assert!(review.error.is_some());
        assert_eq!(provider.calls(), 1);

        let provider = Arc::new(FakeProvider::new(&[Err("provider down")]));
        let review =
            review_merge_fail_open(Some((provider, "fake-model".into())), "diff", &[], None).await;
        assert!(review.error.unwrap().contains("provider down"));

        let review = review_merge_fail_open(None, "diff", &[], None).await;
        assert!(review.error.is_some());
        assert!(review.findings.is_empty());
    }

    #[test]
    fn parses_french_severity_and_rejects_missing_findings() {
        let raw = r#"```json
        {"summary":"ok","findings":[{"severity":"bloquant","file":"a.rs","line":2,"justification":"bug"}]}
        ```"#;
        let review = parse_review_response(raw, "m").expect("parse");
        assert_eq!(review.findings[0].severity, "blocking");
        assert!(parse_review_response(r#"{"summary":"x"}"#, "m").is_err());
        assert!(parse_review_response("pas du json", "m").is_err());
    }
}
