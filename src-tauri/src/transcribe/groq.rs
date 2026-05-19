use super::Transcriber;
use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::Deserialize;
use std::path::Path;
use std::time::Duration;

pub struct GroqTranscriber {
    pub api_key: String,
    pub base_url: String,
    pub model: String,
}

impl GroqTranscriber {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: "https://api.groq.com".to_string(),
            model: "whisper-large-v3".to_string(),
        }
    }
}

#[derive(Deserialize)]
struct GroqResp {
    text: String,
}

#[async_trait]
impl Transcriber for GroqTranscriber {
    async fn run(&self, wav_path: &Path, language: &str) -> Result<String> {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(8))
            .build()?;
        let bytes = tokio::fs::read(wav_path).await.context("read wav file")?;
        let part = reqwest::multipart::Part::bytes(bytes)
            .file_name("audio.wav")
            .mime_str("audio/wav")?;
        let mut form = reqwest::multipart::Form::new()
            .text("model", self.model.clone())
            .text("response_format", "json")
            .part("file", part);
        if language != "auto" {
            form = form.text("language", language.to_string());
        }
        let resp = client
            .post(format!("{}/openai/v1/audio/transcriptions", self.base_url))
            .bearer_auth(&self.api_key)
            .multipart(form)
            .send()
            .await?
            .error_for_status()?
            .json::<GroqResp>()
            .await?;
        Ok(resp.text)
    }

    fn name(&self) -> &'static str {
        "groq"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    #[tokio::test]
    async fn groq_happy_path_returns_text() {
        let mock = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("POST"))
            .and(wiremock::matchers::path("/openai/v1/audio/transcriptions"))
            .respond_with(wiremock::ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "text": "Hello there."
            })))
            .mount(&mock)
            .await;

        let mut wav = NamedTempFile::new().unwrap();
        wav.write_all(b"RIFF....").unwrap();
        let g = GroqTranscriber {
            api_key: "k".into(),
            base_url: mock.uri(),
            model: "whisper-large-v3".into(),
        };
        let out = g.run(wav.path(), "auto").await.unwrap();
        assert_eq!(out, "Hello there.");
    }

    #[tokio::test]
    async fn groq_401_is_error() {
        let mock = wiremock::MockServer::start().await;
        wiremock::Mock::given(wiremock::matchers::method("POST"))
            .respond_with(wiremock::ResponseTemplate::new(401))
            .mount(&mock)
            .await;
        let mut wav = NamedTempFile::new().unwrap();
        wav.write_all(b"RIFF").unwrap();
        let g = GroqTranscriber {
            api_key: "k".into(),
            base_url: mock.uri(),
            model: "whisper-large-v3".into(),
        };
        let res = g.run(wav.path(), "auto").await;
        assert!(res.is_err());
    }
}
