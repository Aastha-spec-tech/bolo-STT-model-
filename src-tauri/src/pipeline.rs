use crate::config::Config;
use crate::postprocess::{apply_replacements, cleanup, llm_polish};
use crate::transcribe::Transcriber;
use anyhow::Result;
use std::path::Path;
use std::sync::Arc;

pub struct PipelineDeps {
    pub primary: Arc<dyn Transcriber>,
    pub fallback: Option<Arc<dyn Transcriber>>,
    pub groq_api_key: Option<String>,
    pub groq_base_url: String,
}

#[derive(Debug, Clone)]
pub struct PipelineOutput {
    pub text: String,
    pub backend_used: &'static str,
    pub polished: bool,
}

pub async fn run(
    deps: &PipelineDeps,
    cfg: &Config,
    wav_path: &Path,
) -> Result<PipelineOutput> {
    let (raw, backend) = match deps.primary.run(wav_path, &cfg.language).await {
        Ok(t) => (t, deps.primary.name()),
        Err(e) => {
            tracing::warn!("primary transcribe failed: {e}; trying fallback");
            match &deps.fallback {
                Some(fb) => {
                    let t = fb.run(wav_path, &cfg.language).await?;
                    (t, fb.name())
                }
                None => anyhow::bail!(e),
            }
        }
    };

    let cleaned = cleanup(&raw);
    let replaced = apply_replacements(&cleaned, &cfg.replacements);

    let (final_text, polished) = if cfg.llm_polish.enabled && !replaced.is_empty() {
        match (&deps.groq_api_key, &cfg.llm_polish) {
            (Some(key), polish_cfg) => {
                match llm_polish(&replaced, polish_cfg, key, &deps.groq_base_url).await {
                    Ok(p) => (p, true),
                    Err(e) => {
                        tracing::warn!("polish failed: {e}; using unpolished");
                        (replaced, false)
                    }
                }
            }
            _ => (replaced, false),
        }
    } else {
        (replaced, false)
    };

    Ok(PipelineOutput {
        text: final_text,
        backend_used: backend,
        polished,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::transcribe::Transcriber;
    use async_trait::async_trait;
    use std::path::Path;
    use std::sync::Arc;
    use tempfile::NamedTempFile;

    struct OkTranscriber(&'static str, &'static str);
    #[async_trait]
    impl Transcriber for OkTranscriber {
        async fn run(&self, _p: &Path, _l: &str) -> Result<String> {
            Ok(self.0.to_string())
        }
        fn name(&self) -> &'static str { self.1 }
    }

    struct ErrTranscriber(&'static str);
    #[async_trait]
    impl Transcriber for ErrTranscriber {
        async fn run(&self, _p: &Path, _l: &str) -> Result<String> {
            anyhow::bail!("boom")
        }
        fn name(&self) -> &'static str { self.0 }
    }

    fn wav() -> NamedTempFile { NamedTempFile::new().unwrap() }

    #[tokio::test]
    async fn primary_success() {
        let deps = PipelineDeps {
            primary: Arc::new(OkTranscriber("Hello world", "groq")),
            fallback: Some(Arc::new(OkTranscriber("never", "local"))),
            groq_api_key: None,
            groq_base_url: "http://unused".into(),
        };
        let cfg = Config::default();
        let w = wav();
        let out = run(&deps, &cfg, w.path()).await.unwrap();
        assert_eq!(out.text, "Hello world");
        assert_eq!(out.backend_used, "groq");
        assert!(!out.polished);
    }

    #[tokio::test]
    async fn primary_fails_fallback_used() {
        let deps = PipelineDeps {
            primary: Arc::new(ErrTranscriber("groq")),
            fallback: Some(Arc::new(OkTranscriber("Backup text", "local"))),
            groq_api_key: None,
            groq_base_url: "http://unused".into(),
        };
        let cfg = Config::default();
        let w = wav();
        let out = run(&deps, &cfg, w.path()).await.unwrap();
        assert_eq!(out.text, "Backup text");
        assert_eq!(out.backend_used, "local");
    }

    #[tokio::test]
    async fn primary_fails_no_fallback_propagates() {
        let deps = PipelineDeps {
            primary: Arc::new(ErrTranscriber("groq")),
            fallback: None,
            groq_api_key: None,
            groq_base_url: "http://unused".into(),
        };
        let cfg = Config::default();
        let w = wav();
        let res = run(&deps, &cfg, w.path()).await;
        assert!(res.is_err());
    }

    #[tokio::test]
    async fn polish_skipped_when_no_key() {
        let deps = PipelineDeps {
            primary: Arc::new(OkTranscriber("hi", "groq")),
            fallback: None,
            groq_api_key: None,
            groq_base_url: "http://unused".into(),
        };
        let mut cfg = Config::default();
        cfg.llm_polish.enabled = true;
        let w = wav();
        let out = run(&deps, &cfg, w.path()).await.unwrap();
        assert!(!out.polished);
    }

    #[tokio::test]
    async fn cleanup_runs_after_transcribe() {
        let deps = PipelineDeps {
            primary: Arc::new(OkTranscriber("  hi   [BLANK_AUDIO] there  ", "groq")),
            fallback: None,
            groq_api_key: None,
            groq_base_url: "http://unused".into(),
        };
        let cfg = Config::default();
        let w = wav();
        let out = run(&deps, &cfg, w.path()).await.unwrap();
        assert_eq!(out.text, "hi there");
    }
}
