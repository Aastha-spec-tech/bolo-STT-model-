pub mod groq;
pub mod local;

use anyhow::Result;
use async_trait::async_trait;
use std::path::Path;

#[async_trait]
pub trait Transcriber: Send + Sync {
    async fn run(&self, wav_path: &Path, language: &str) -> Result<String>;
    fn name(&self) -> &'static str;
}
