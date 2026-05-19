use anyhow::Result;
use std::path::PathBuf;

pub fn data_dir() -> Result<PathBuf> { crate::config::app_data_dir() }

pub fn config_path() -> Result<PathBuf> { Ok(data_dir()?.join("config.json")) }
pub fn env_path() -> Result<PathBuf> { Ok(data_dir()?.join(".env")) }
pub fn models_dir() -> Result<PathBuf> { Ok(data_dir()?.join("models")) }
pub fn logs_dir() -> Result<PathBuf> { Ok(data_dir()?.join("logs")) }
pub fn temp_dir() -> Result<PathBuf> {
    let d = std::env::temp_dir().join("bolo");
    std::fs::create_dir_all(&d)?;
    Ok(d)
}
