use crate::config::{LlmPolish, Replacement};
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::time::Duration;

const ARTIFACT_TOKENS: &[&str] = &[
    "[BLANK_AUDIO]",
    "[silence]",
    "(silence)",
    "[Music]",
    "(Music)",
];

pub fn cleanup(raw: &str) -> String {
    let mut s = raw.to_string();
    for t in ARTIFACT_TOKENS {
        s = s.replace(t, "");
    }
    s.split_whitespace().collect::<Vec<_>>().join(" ").trim().to_string()
}

pub fn apply_replacements(text: &str, replacements: &[Replacement]) -> String {
    let mut s = text.to_string();
    for r in replacements {
        if !r.find.is_empty() {
            s = s.replace(&r.find, &r.replace);
        }
    }
    s
}

#[derive(Serialize)]
struct ChatRequest<'a> {
    model: &'a str,
    messages: Vec<ChatMessage<'a>>,
    temperature: f32,
    max_tokens: u32,
}

#[derive(Serialize)]
struct ChatMessage<'a> {
    role: &'a str,
    content: &'a str,
}

#[derive(Deserialize)]
struct ChatResponse {
    choices: Vec<ChatChoice>,
}

#[derive(Deserialize)]
struct ChatChoice {
    message: ChatRespMessage,
}

#[derive(Deserialize)]
struct ChatRespMessage {
    content: String,
}

pub async fn llm_polish(
    text: &str,
    cfg: &LlmPolish,
    api_key: &str,
    base_url: &str,
) -> Result<String> {
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()?;
    let body = ChatRequest {
        model: &cfg.model,
        messages: vec![
            ChatMessage { role: "system", content: &cfg.system_prompt },
            ChatMessage { role: "user", content: text },
        ],
        temperature: 0.1,
        max_tokens: ((text.len() as u32) * 2).max(64),
    };
    let resp = client
        .post(format!("{base_url}/openai/v1/chat/completions"))
        .bearer_auth(api_key)
        .json(&body)
        .send()
        .await?
        .error_for_status()?
        .json::<ChatResponse>()
        .await?;
    Ok(resp
        .choices
        .into_iter()
        .next()
        .map(|c| c.message.content)
        .unwrap_or_else(|| text.to_string())
        .trim()
        .to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_strips_artifacts_and_whitespace() {
        let out = cleanup("  Hello [BLANK_AUDIO]  world   ");
        assert_eq!(out, "Hello world");
    }

    #[test]
    fn cleanup_preserves_normal_text() {
        let out = cleanup("Hello world.");
        assert_eq!(out, "Hello world.");
    }

    #[test]
    fn cleanup_empty_returns_empty() {
        assert_eq!(cleanup(""), "");
        assert_eq!(cleanup("   "), "");
    }

    #[test]
    fn replacements_apply_in_order() {
        let r = vec![
            Replacement { find: "newline".into(), replace: "\n".into() },
            Replacement { find: "period.".into(), replace: ".".into() },
        ];
        let out = apply_replacements("hello newline world period.", &r);
        assert_eq!(out, "hello \n world .");
    }

    #[test]
    fn replacements_empty_find_is_ignored() {
        let r = vec![Replacement { find: "".into(), replace: "XX".into() }];
        let out = apply_replacements("hello", &r);
        assert_eq!(out, "hello");
    }

    #[tokio::test]
    async fn llm_polish_returns_polished_text() {
        let mock = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("POST"))
            .and(wiremock::matchers::path("/openai/v1/chat/completions"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{ "message": { "content": "Hello, world." } }]
            })))
            .mount(&mock)
            .await;

        let cfg = LlmPolish::default();
        let out = llm_polish("hello world", &cfg, "test-key", &mock.uri()).await.unwrap();
        assert_eq!(out, "Hello, world.");
    }

    #[tokio::test]
    async fn llm_polish_errors_on_5xx() {
        let mock = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("POST"))
            .respond_with(wiremock::ResponseTemplate::new(500))
            .mount(&mock)
            .await;
        let cfg = LlmPolish::default();
        let res = llm_polish("x", &cfg, "k", &mock.uri()).await;
        assert!(res.is_err());
    }
}
