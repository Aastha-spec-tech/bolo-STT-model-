use super::Transcriber;
use anyhow::{Context, Result};
use async_trait::async_trait;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::time::Duration;
use tokio::process::Command;
use tokio::time::timeout;

pub struct LocalTranscriber {
    pub model_path: PathBuf,
    pub sidecar_cmd: PathBuf,
    pub threads: u32,
}

#[derive(Deserialize)]
struct WhisperJson {
    transcription: Vec<WhisperSegment>,
}

#[derive(Deserialize)]
struct WhisperSegment {
    text: String,
}

#[async_trait]
impl Transcriber for LocalTranscriber {
    async fn run(&self, wav_path: &Path, language: &str) -> Result<String> {
        if !self.model_path.exists() {
            anyhow::bail!("model file missing: {}", self.model_path.display());
        }
        if !self.sidecar_cmd.exists() {
            anyhow::bail!("sidecar binary missing: {}", self.sidecar_cmd.display());
        }
        // whisper-cli writes <wav>.json alongside the input when -oj is used.
        let json_out = wav_path.with_extension("wav.json");
        let _ = tokio::fs::remove_file(&json_out).await;

        let mut cmd = Command::new(&self.sidecar_cmd);
        cmd.arg("-m").arg(&self.model_path)
            .arg("-f").arg(wav_path)
            .arg("-l").arg(language)
            .arg("-t").arg(self.threads.to_string())
            .arg("-oj")
            .arg("--no-prints");

        let child = cmd.spawn().context("spawn whisper-cli")?;
        let output = timeout(Duration::from_secs(60), child.wait_with_output())
            .await
            .context("whisper-cli timeout")??;

        if !output.status.success() {
            anyhow::bail!(
                "whisper-cli exited {}: {}",
                output.status,
                String::from_utf8_lossy(&output.stderr)
            );
        }

        let json_bytes = tokio::fs::read(&json_out).await
            .with_context(|| format!("read whisper json {}", json_out.display()))?;
        let parsed: WhisperJson = serde_json::from_slice(&json_bytes)
            .context("parse whisper-cli json")?;
        let _ = tokio::fs::remove_file(&json_out).await;
        Ok(parsed
            .transcription
            .into_iter()
            .map(|s| s.text)
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .to_string())
    }

    fn name(&self) -> &'static str {
        "local"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[tokio::test]
    async fn missing_model_returns_error() {
        let t = LocalTranscriber {
            model_path: PathBuf::from("nope.bin"),
            sidecar_cmd: PathBuf::from("nope.exe"),
            threads: 4,
        };
        let res = t.run(Path::new("audio.wav"), "auto").await;
        assert!(res.is_err());
    }
}
