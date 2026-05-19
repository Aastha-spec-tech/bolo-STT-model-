use anyhow::{Context, Result};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct Config {
    pub hotkey: String,
    pub mic_device_name: Option<String>,
    pub default_backend: Backend,
    pub local_model_path: String,
    pub language: String,
    pub autostart: bool,
    pub play_beeps: bool,
    pub preserve_clipboard: bool,
    pub clipboard_restore_delay_ms: u64,
    pub llm_polish: LlmPolish,
    pub replacements: Vec<Replacement>,
    pub min_record_ms: u64,
    pub max_record_ms: u64,
    pub usage: Usage,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Groq,
    Local,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default)]
pub struct LlmPolish {
    pub enabled: bool,
    pub model: String,
    pub system_prompt: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Replacement {
    pub find: String,
    pub replace: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Default)]
#[serde(default)]
pub struct Usage {
    pub calls_today: u64,
    pub audio_seconds_today: u64,
    pub calls_total: u64,
    pub audio_seconds_total: u64,
    pub day_anchor: Option<NaiveDate>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            hotkey: "F8".to_string(),
            mic_device_name: None,
            default_backend: Backend::Groq,
            local_model_path: "models/ggml-small.bin".to_string(),
            language: "auto".to_string(),
            autostart: false,
            play_beeps: true,
            preserve_clipboard: true,
            clipboard_restore_delay_ms: 1500,
            llm_polish: LlmPolish::default(),
            replacements: vec![],
            min_record_ms: 300,
            max_record_ms: 300_000,
            usage: Usage::default(),
        }
    }
}

impl Default for LlmPolish {
    fn default() -> Self {
        Self {
            enabled: false,
            model: "llama-3.3-70b-versatile".to_string(),
            system_prompt:
                "Fix punctuation, capitalization, and obvious grammar. Preserve meaning and wording. Output only the corrected text."
                    .to_string(),
        }
    }
}

impl Config {
    pub fn load(path: &Path) -> Self {
        match fs::read_to_string(path) {
            Ok(s) => match serde_json::from_str::<Config>(&s) {
                Ok(c) => c,
                Err(e) => {
                    tracing::warn!("config parse failed: {e}; renaming and using defaults");
                    let bak = path.with_extension("json.bak");
                    let _ = fs::rename(path, &bak);
                    Config::default()
                }
            },
            Err(_) => Config::default(),
        }
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).context("create config parent dir")?;
        }
        let s = serde_json::to_string_pretty(self).context("serialize config")?;
        fs::write(path, s).context("write config")?;
        Ok(())
    }

    pub fn record_usage(&mut self, audio_seconds: u64) {
        let today = chrono::Local::now().date_naive();
        if self.usage.day_anchor != Some(today) {
            self.usage.calls_today = 0;
            self.usage.audio_seconds_today = 0;
            self.usage.day_anchor = Some(today);
        }
        self.usage.calls_today += 1;
        self.usage.audio_seconds_today += audio_seconds;
        self.usage.calls_total += 1;
        self.usage.audio_seconds_total += audio_seconds;
    }
}

pub fn app_data_dir() -> Result<PathBuf> {
    #[cfg(target_os = "windows")]
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .context("APPDATA env var missing")?;
    #[cfg(target_os = "macos")]
    let base = dirs_next::config_dir().context("config dir missing")?;
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let base = dirs_next::config_dir().context("config dir missing")?;
    Ok(base.join("bolo"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn defaults_round_trip() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.json");
        let cfg = Config::default();
        cfg.save(&path).unwrap();
        let loaded = Config::load(&path);
        assert_eq!(cfg, loaded);
    }

    #[test]
    fn corrupt_config_falls_back_to_default() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("config.json");
        fs::write(&path, "{ not valid json").unwrap();
        let loaded = Config::load(&path);
        assert_eq!(loaded, Config::default());
        let bak = path.with_extension("json.bak");
        assert!(bak.exists(), "bak file should exist after corrupt load");
    }

    #[test]
    fn missing_config_returns_default() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("nope.json");
        let loaded = Config::load(&path);
        assert_eq!(loaded, Config::default());
    }

    #[test]
    fn record_usage_increments_and_rolls_day() {
        let mut cfg = Config::default();
        cfg.record_usage(5);
        assert_eq!(cfg.usage.calls_today, 1);
        assert_eq!(cfg.usage.audio_seconds_today, 5);
        assert_eq!(cfg.usage.calls_total, 1);

        // simulate yesterday anchor
        cfg.usage.day_anchor = Some(chrono::Local::now().date_naive().pred_opt().unwrap());
        cfg.record_usage(3);
        assert_eq!(cfg.usage.calls_today, 1, "today resets when day rolls");
        assert_eq!(cfg.usage.audio_seconds_today, 3);
        assert_eq!(cfg.usage.calls_total, 2);
    }
}
