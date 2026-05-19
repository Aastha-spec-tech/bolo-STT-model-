# Wisper Dictation App — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build a personal push-to-talk dictation app for Windows + macOS — hold a global hotkey, speak, release, auto-paste the transcript at the cursor. Groq Whisper cloud by default; whisper.cpp sidecar fallback offline.

**Architecture:** Tauri 2 app, Rust backend, React webview frontend (2 windows: settings + overlay). Rust orchestrates: cpal mic → temp WAV → Groq HTTPS or whisper-cli sidecar → cleanup + optional Groq LLM polish + replacements → clipboard write → simulated paste → restore prior clipboard.

**Tech Stack:** Tauri 2.x, Rust (cpal, reqwest, hound, rubato, enigo, arboard, rodio, tokio, tracing, serde, dotenvy), prebuilt whisper.cpp `whisper-cli` sidecar, React 18 + Vite + TypeScript + Tailwind CSS.

**Reference spec:** `docs/superpowers/specs/2026-05-14-dictation-app-design.md` — read it before starting.

**Working directory:** `D:\wisper` (Windows primary dev machine; final binary also targets macOS).

---

## Phase 0 — Project Foundation

### Task 0: Initialize git + Tauri scaffold

**Files:**
- Create: `.gitignore`, `package.json`, `vite.config.ts`, `tsconfig.json`, `tailwind.config.js`, `postcss.config.js`, `index.html`, `src/main.tsx`, `src/styles.css`, `src-tauri/Cargo.toml`, `src-tauri/tauri.conf.json`, `src-tauri/src/main.rs`, `src-tauri/src/lib.rs`, `src-tauri/build.rs`, `src-tauri/icons/icon.png`

- [ ] **Step 1: Initialize git repo**

```bash
cd D:\wisper
git init
git config core.autocrlf input
```

- [ ] **Step 2: Create `.gitignore`**

```
# Node
node_modules/
dist/
.vite/

# Tauri / Rust
src-tauri/target/
src-tauri/gen/

# Env / local
.env
.env.local
*.log

# OS
.DS_Store
Thumbs.db

# Models / runtime files (downloaded at first run)
src-tauri/models/

# IDE
.vscode/
.idea/
```

- [ ] **Step 3: Scaffold Vite + React + TS**

```bash
npm create vite@latest . -- --template react-ts
# When prompted for non-empty dir, choose "Ignore files and continue"
npm install
```

- [ ] **Step 4: Add Tailwind**

```bash
npm install -D tailwindcss@3 postcss autoprefixer
npx tailwindcss init -p
```

Edit `tailwind.config.js`:
```js
export default {
  content: ['./index.html', './src/**/*.{ts,tsx}'],
  theme: { extend: {} },
  plugins: [],
}
```

Replace `src/index.css` contents with:
```css
@tailwind base;
@tailwind components;
@tailwind utilities;
```

Rename `src/index.css` → `src/styles.css`. Update import in `src/main.tsx`.

- [ ] **Step 5: Install Tauri CLI + init Tauri**

```bash
npm install -D @tauri-apps/cli@^2 @tauri-apps/api@^2
npx tauri init --app-name wisper --window-title "Wisper" --frontend-dist ../dist --dev-url http://localhost:5173 --before-dev-command "npm run dev" --before-build-command "npm run build"
```

When prompted choose: package manager = npm, identifier = `com.wisper.app`.

- [ ] **Step 6: Verify scaffold builds**

```bash
npx tauri dev
```

Expected: Tauri opens default React window. Close it.

- [ ] **Step 7: Commit baseline**

```bash
git add .
git commit -m "chore: scaffold Tauri 2 + React + Vite + Tailwind"
```

---

### Task 1: Add Rust deps + folder layout

**Files:**
- Modify: `src-tauri/Cargo.toml`
- Create: `src-tauri/src/config.rs`, `src-tauri/src/audio.rs`, `src-tauri/src/hotkey.rs`, `src-tauri/src/paste.rs`, `src-tauri/src/sound.rs`, `src-tauri/src/overlay.rs`, `src-tauri/src/tray.rs`, `src-tauri/src/pipeline.rs`, `src-tauri/src/postprocess.rs`, `src-tauri/src/transcribe/mod.rs`, `src-tauri/src/transcribe/groq.rs`, `src-tauri/src/transcribe/local.rs`, `src-tauri/resources/.gitkeep`, `src-tauri/binaries/.gitkeep`

- [ ] **Step 1: Add Rust dependencies to `src-tauri/Cargo.toml`**

In `[dependencies]` section, add:
```toml
tauri = { version = "2", features = ["tray-icon"] }
tauri-plugin-global-shortcut = "2"
tauri-plugin-autostart = "2"
tauri-plugin-shell = "2"
tauri-plugin-dialog = "2"
tauri-plugin-fs = "2"
tauri-plugin-http = "2"
serde = { version = "1", features = ["derive"] }
serde_json = "1"
tokio = { version = "1", features = ["full"] }
anyhow = "1"
thiserror = "1"
tracing = "0.1"
tracing-subscriber = { version = "0.3", features = ["env-filter"] }
tracing-appender = "0.2"
dotenvy = "0.15"
reqwest = { version = "0.12", features = ["json", "multipart", "rustls-tls"], default-features = false }
hound = "3.5"
cpal = "0.15"
rubato = "0.15"
arboard = "3"
enigo = "0.2"
rodio = { version = "0.19", default-features = false, features = ["wav"] }
uuid = { version = "1", features = ["v4"] }
chrono = { version = "0.4", features = ["serde"] }
sha2 = "0.10"
hex = "0.4"
once_cell = "1"
parking_lot = "0.12"
```

In `[dev-dependencies]` add:
```toml
wiremock = "0.6"
tokio-test = "0.4"
tempfile = "3"
```

- [ ] **Step 2: Create empty module files with `pub` markers**

Each new file under `src-tauri/src/` starts as a single line:
```rust
// will be implemented in later tasks
```

For `src-tauri/src/transcribe/mod.rs`:
```rust
pub mod groq;
pub mod local;
```

- [ ] **Step 3: Wire modules into `src-tauri/src/lib.rs`**

```rust
mod audio;
mod config;
mod hotkey;
mod overlay;
mod paste;
mod pipeline;
mod postprocess;
mod sound;
mod transcribe;
mod tray;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

`src-tauri/src/main.rs` stays minimal:
```rust
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

fn main() {
    wisper_lib::run();
}
```

Rename `name` in `Cargo.toml` `[lib]` to `wisper_lib`.

- [ ] **Step 4: Verify it still compiles**

```bash
cd src-tauri
cargo check
```

Expected: warnings about unused modules are fine; no errors.

- [ ] **Step 5: Commit**

```bash
git add src-tauri/ 
git commit -m "chore: add Rust deps and module skeleton"
```

---

## Phase 1 — Pure Logic (TDD)

### Task 2: `config.rs` — load/save settings with corruption fallback

**Files:**
- Modify: `src-tauri/src/config.rs`
- Test: `src-tauri/src/config.rs` (inline `#[cfg(test)] mod tests`)

- [ ] **Step 1: Write failing tests**

Replace `src-tauri/src/config.rs` with:

```rust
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
    Ok(base.join("wisper"))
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
```

Add `dirs-next = "2"` to Cargo `[dependencies]`.

- [ ] **Step 2: Run tests — expect them to compile and pass**

```bash
cd src-tauri
cargo test --lib config::
```

Expected: 4 passed.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/config.rs src-tauri/Cargo.toml
git commit -m "feat(config): load/save with corruption fallback and usage tracking"
```

---

### Task 3: `postprocess.rs` — cleanup + replacements + LLM polish

**Files:**
- Modify: `src-tauri/src/postprocess.rs`
- Test: inline tests

- [ ] **Step 1: Write failing tests + impl**

Replace `src-tauri/src/postprocess.rs` with:

```rust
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
```

- [ ] **Step 2: Run tests**

```bash
cd src-tauri
cargo test --lib postprocess::
```

Expected: 7 passed.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/postprocess.rs
git commit -m "feat(postprocess): cleanup, replacements, LLM polish via Groq chat"
```

---

### Task 4: `transcribe` trait + Groq client (TDD with wiremock)

**Files:**
- Modify: `src-tauri/src/transcribe/mod.rs`, `src-tauri/src/transcribe/groq.rs`

- [ ] **Step 1: Define trait + Groq impl**

Replace `src-tauri/src/transcribe/mod.rs` with:

```rust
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
```

Add `async-trait = "0.1"` to Cargo `[dependencies]`.

Replace `src-tauri/src/transcribe/groq.rs` with:

```rust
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
```

- [ ] **Step 2: Run tests**

```bash
cd src-tauri
cargo test --lib transcribe::groq::
```

Expected: 2 passed.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/transcribe/ src-tauri/Cargo.toml
git commit -m "feat(transcribe): trait + Groq HTTP client with wiremock tests"
```

---

### Task 5: Local whisper-cli sidecar transcriber

**Files:**
- Modify: `src-tauri/src/transcribe/local.rs`

- [ ] **Step 1: Implement**

Replace `src-tauri/src/transcribe/local.rs` with:

```rust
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
```

- [ ] **Step 2: Run tests**

```bash
cd src-tauri
cargo test --lib transcribe::local::
```

Expected: 1 passed.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/transcribe/local.rs
git commit -m "feat(transcribe): local whisper-cli sidecar with timeout"
```

---

### Task 6: `pipeline.rs` orchestrator with fallback + post-process + paste hook

**Files:**
- Modify: `src-tauri/src/pipeline.rs`

- [ ] **Step 1: Write impl + tests**

Replace `src-tauri/src/pipeline.rs` with:

```rust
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
```

- [ ] **Step 2: Run tests**

```bash
cd src-tauri
cargo test --lib pipeline::
```

Expected: 5 passed.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/pipeline.rs
git commit -m "feat(pipeline): orchestrator with fallback, cleanup, replacements, polish"
```

---

## Phase 2 — Audio + I/O (mostly non-TDD)

### Task 7: `audio.rs` — cpal capture, resample to 16kHz mono, WAV write

**Files:**
- Modify: `src-tauri/src/audio.rs`

- [ ] **Step 1: Implement**

Replace `src-tauri/src/audio.rs` with:

```rust
use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{Device, SampleFormat, Stream};
use hound::{WavSpec, WavWriter};
use parking_lot::Mutex;
use rubato::{Resampler, SincFixedIn, SincInterpolationParameters, SincInterpolationType, WindowFunction};
use std::path::Path;
use std::sync::Arc;

pub struct Recorder {
    inner: Arc<Mutex<RecorderInner>>,
}

struct RecorderInner {
    stream: Option<Stream>,
    samples: Vec<f32>,
    input_sample_rate: u32,
    input_channels: u16,
}

impl Recorder {
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(RecorderInner {
                stream: None,
                samples: Vec::new(),
                input_sample_rate: 0,
                input_channels: 0,
            })),
        }
    }

    pub fn list_input_devices() -> Vec<String> {
        let host = cpal::default_host();
        host.input_devices()
            .map(|iter| iter.filter_map(|d| d.name().ok()).collect())
            .unwrap_or_default()
    }

    pub fn start(&self, device_name: Option<&str>) -> Result<()> {
        let host = cpal::default_host();
        let device: Device = match device_name {
            Some(name) => host
                .input_devices()?
                .find(|d| d.name().ok().as_deref() == Some(name))
                .with_context(|| format!("input device not found: {name}"))?,
            None => host.default_input_device().context("no default input device")?,
        };
        let cfg = device.default_input_config()?;
        let sample_rate = cfg.sample_rate().0;
        let channels = cfg.channels();
        let sample_format = cfg.sample_format();
        let stream_cfg = cfg.into();

        let inner = self.inner.clone();
        {
            let mut g = inner.lock();
            g.samples.clear();
            g.input_sample_rate = sample_rate;
            g.input_channels = channels;
        }

        let err_fn = |e| tracing::error!("cpal stream error: {e}");
        let inner_for_cb = inner.clone();
        let stream = match sample_format {
            SampleFormat::F32 => device.build_input_stream(
                &stream_cfg,
                move |data: &[f32], _| {
                    let mut g = inner_for_cb.lock();
                    g.samples.extend_from_slice(data);
                },
                err_fn,
                None,
            )?,
            SampleFormat::I16 => device.build_input_stream(
                &stream_cfg,
                move |data: &[i16], _| {
                    let mut g = inner_for_cb.lock();
                    g.samples.extend(data.iter().map(|&s| s as f32 / 32768.0));
                },
                err_fn,
                None,
            )?,
            SampleFormat::U16 => device.build_input_stream(
                &stream_cfg,
                move |data: &[u16], _| {
                    let mut g = inner_for_cb.lock();
                    g.samples.extend(data.iter().map(|&s| (s as f32 - 32768.0) / 32768.0));
                },
                err_fn,
                None,
            )?,
            f => anyhow::bail!("unsupported sample format: {f:?}"),
        };

        stream.play()?;
        inner.lock().stream = Some(stream);
        Ok(())
    }

    /// Stop, downmix to mono, resample to 16kHz, write WAV to `out_path`.
    /// Returns `(audio_seconds, num_samples_written)`.
    pub fn stop_and_write_wav(&self, out_path: &Path) -> Result<(f32, usize)> {
        let mut g = self.inner.lock();
        g.stream = None;
        let interleaved = std::mem::take(&mut g.samples);
        let in_rate = g.input_sample_rate;
        let channels = g.input_channels as usize;
        drop(g);

        if interleaved.is_empty() {
            anyhow::bail!("no audio captured");
        }

        // Downmix to mono.
        let mono: Vec<f32> = if channels == 1 {
            interleaved
        } else {
            interleaved
                .chunks_exact(channels)
                .map(|c| c.iter().sum::<f32>() / channels as f32)
                .collect()
        };

        // Resample to 16kHz.
        let target_rate = 16_000u32;
        let resampled: Vec<f32> = if in_rate == target_rate {
            mono
        } else {
            let params = SincInterpolationParameters {
                sinc_len: 128,
                f_cutoff: 0.95,
                interpolation: SincInterpolationType::Linear,
                oversampling_factor: 128,
                window: WindowFunction::BlackmanHarris2,
            };
            let mut resampler = SincFixedIn::<f32>::new(
                target_rate as f64 / in_rate as f64,
                2.0,
                params,
                mono.len(),
                1,
            )?;
            let out = resampler.process(&[mono], None)?;
            out.into_iter().next().unwrap_or_default()
        };

        if let Some(parent) = out_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let spec = WavSpec {
            channels: 1,
            sample_rate: target_rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut writer = WavWriter::create(out_path, spec)?;
        for &s in &resampled {
            let clamped = s.clamp(-1.0, 1.0);
            writer.write_sample((clamped * i16::MAX as f32) as i16)?;
        }
        writer.finalize()?;
        let secs = resampled.len() as f32 / target_rate as f32;
        Ok((secs, resampled.len()))
    }

    pub fn cancel(&self) {
        let mut g = self.inner.lock();
        g.stream = None;
        g.samples.clear();
    }
}

impl Default for Recorder {
    fn default() -> Self { Self::new() }
}
```

- [ ] **Step 2: Compile check**

```bash
cd src-tauri
cargo check
```

Expected: no errors. (Live mic test deferred to manual.)

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/audio.rs
git commit -m "feat(audio): cpal capture, mono downmix, 16kHz resample, WAV write"
```

---

### Task 8: `paste.rs` — clipboard stash + paste + restore

**Files:**
- Modify: `src-tauri/src/paste.rs`

- [ ] **Step 1: Implement**

Replace `src-tauri/src/paste.rs` with:

```rust
use anyhow::Result;
use arboard::Clipboard;
use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use parking_lot::Mutex;
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinHandle;

pub struct Paster {
    pending_restore: Arc<Mutex<Option<JoinHandle<()>>>>,
}

impl Paster {
    pub fn new() -> Self {
        Self {
            pending_restore: Arc::new(Mutex::new(None)),
        }
    }

    /// Save current clipboard text, write `text`, simulate paste, restore after `restore_delay`.
    /// If `preserve` is false, skips save/restore.
    pub async fn paste(&self, text: &str, preserve: bool, restore_delay: Duration) -> Result<()> {
        if let Some(h) = self.pending_restore.lock().take() {
            h.abort();
        }

        let stash = if preserve {
            let mut cb = Clipboard::new()?;
            cb.get_text().ok()
        } else {
            None
        };

        {
            let mut cb = Clipboard::new()?;
            cb.set_text(text.to_string())?;
        }

        Self::send_paste_chord()?;

        if let Some(prev) = stash {
            let slot = self.pending_restore.clone();
            let handle = tokio::spawn(async move {
                tokio::time::sleep(restore_delay).await;
                if let Ok(mut cb) = Clipboard::new() {
                    let _ = cb.set_text(prev);
                }
                slot.lock().take();
            });
            *self.pending_restore.lock() = Some(handle);
        }
        Ok(())
    }

    fn send_paste_chord() -> Result<()> {
        let mut enigo = Enigo::new(&Settings::default())?;
        let modifier = if cfg!(target_os = "macos") {
            Key::Meta
        } else {
            Key::Control
        };
        enigo.key(modifier, Direction::Press)?;
        enigo.key(Key::Unicode('v'), Direction::Click)?;
        enigo.key(modifier, Direction::Release)?;
        Ok(())
    }

    /// Write text to clipboard only (no paste). Used as a fallback when paste fails.
    pub fn copy_only(&self, text: &str) -> Result<()> {
        let mut cb = Clipboard::new()?;
        cb.set_text(text.to_string())?;
        Ok(())
    }
}

impl Default for Paster {
    fn default() -> Self { Self::new() }
}
```

- [ ] **Step 2: Compile**

```bash
cd src-tauri
cargo check
```

Expected: no errors.

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/paste.rs
git commit -m "feat(paste): clipboard stash + simulated paste + delayed restore"
```

---

### Task 9: `sound.rs` — embedded beep playback

**Files:**
- Modify: `src-tauri/src/sound.rs`
- Create: `src-tauri/resources/beep-start.wav`, `src-tauri/resources/beep-stop.wav`

- [ ] **Step 1: Create beep WAV files**

Use any short tone generator. Quick method (PowerShell):

```powershell
# Generates a 200ms 880Hz beep WAV for start, 660Hz for stop.
# Use any audio tool — Audacity, ffmpeg, etc. — to produce 16-bit mono 16kHz WAVs.
```

Simplest: download two short royalty-free tone WAVs and save as `src-tauri/resources/beep-start.wav` and `src-tauri/resources/beep-stop.wav`. Keep each under 50KB.

- [ ] **Step 2: Implement sound module**

Replace `src-tauri/src/sound.rs` with:

```rust
use anyhow::Result;
use rodio::{Decoder, OutputStream, Sink};
use std::io::Cursor;

const BEEP_START: &[u8] = include_bytes!("../resources/beep-start.wav");
const BEEP_STOP: &[u8] = include_bytes!("../resources/beep-stop.wav");

pub fn play_start() -> Result<()> { play(BEEP_START) }
pub fn play_stop() -> Result<()> { play(BEEP_STOP) }

fn play(bytes: &'static [u8]) -> Result<()> {
    std::thread::spawn(move || {
        if let Ok((_stream, handle)) = OutputStream::try_default() {
            if let Ok(sink) = Sink::try_new(&handle) {
                if let Ok(decoder) = Decoder::new(Cursor::new(bytes)) {
                    sink.append(decoder);
                    sink.sleep_until_end();
                }
            }
        }
    });
    Ok(())
}
```

- [ ] **Step 3: Compile**

```bash
cd src-tauri
cargo check
```

Expected: no errors. (Beep audibility tested manually later.)

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/sound.rs src-tauri/resources/
git commit -m "feat(sound): embedded start/stop beeps via rodio"
```

---

## Phase 3 — Tauri integration

### Task 10: App state, IPC commands, paths

**Files:**
- Create: `src-tauri/src/state.rs`, `src-tauri/src/paths.rs`, `src-tauri/src/commands.rs`
- Modify: `src-tauri/src/lib.rs`

- [ ] **Step 1: Create `paths.rs`**

```rust
use anyhow::Result;
use std::path::PathBuf;

pub fn data_dir() -> Result<PathBuf> { crate::config::app_data_dir() }

pub fn config_path() -> Result<PathBuf> { Ok(data_dir()?.join("config.json")) }
pub fn env_path() -> Result<PathBuf> { Ok(data_dir()?.join(".env")) }
pub fn models_dir() -> Result<PathBuf> { Ok(data_dir()?.join("models")) }
pub fn logs_dir() -> Result<PathBuf> { Ok(data_dir()?.join("logs")) }
pub fn temp_dir() -> Result<PathBuf> {
    let d = std::env::temp_dir().join("wisper");
    std::fs::create_dir_all(&d)?;
    Ok(d)
}
```

- [ ] **Step 2: Create `state.rs`**

```rust
use crate::audio::Recorder;
use crate::config::Config;
use crate::paste::Paster;
use parking_lot::Mutex;
use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Recording,
    Transcribing,
    Pasting,
}

pub struct AppState {
    pub config: Arc<Mutex<Config>>,
    pub recorder: Arc<Recorder>,
    pub paster: Arc<Paster>,
    pub phase: Arc<Mutex<Phase>>,
    pub groq_api_key: Arc<Mutex<Option<String>>>,
}

impl AppState {
    pub fn new(config: Config, groq_api_key: Option<String>) -> Self {
        Self {
            config: Arc::new(Mutex::new(config)),
            recorder: Arc::new(Recorder::new()),
            paster: Arc::new(Paster::new()),
            phase: Arc::new(Mutex::new(Phase::Idle)),
            groq_api_key: Arc::new(Mutex::new(groq_api_key)),
        }
    }
}
```

- [ ] **Step 3: Create `commands.rs`**

```rust
use crate::audio::Recorder;
use crate::config::Config;
use crate::state::AppState;
use anyhow::Result;
use serde::Serialize;
use tauri::State;

#[derive(Serialize)]
pub struct ConfigDto(pub Config);

#[tauri::command]
pub fn get_config(state: State<'_, AppState>) -> Config {
    state.config.lock().clone()
}

#[tauri::command]
pub fn save_config(state: State<'_, AppState>, cfg: Config) -> Result<(), String> {
    let path = crate::paths::config_path().map_err(|e| e.to_string())?;
    cfg.save(&path).map_err(|e| e.to_string())?;
    *state.config.lock() = cfg;
    Ok(())
}

#[tauri::command]
pub fn list_mics() -> Vec<String> { Recorder::list_input_devices() }

#[tauri::command]
pub fn set_groq_key(state: State<'_, AppState>, key: String) -> Result<(), String> {
    let path = crate::paths::env_path().map_err(|e| e.to_string())?;
    std::fs::write(&path, format!("GROQ_API_KEY={key}\n")).map_err(|e| e.to_string())?;
    *state.groq_api_key.lock() = Some(key);
    Ok(())
}

#[tauri::command]
pub fn groq_key_status(state: State<'_, AppState>) -> bool {
    state.groq_api_key.lock().as_deref().map(|s| !s.is_empty()).unwrap_or(false)
}
```

- [ ] **Step 4: Wire into `lib.rs`**

Update `src-tauri/src/lib.rs`:

```rust
mod audio;
mod commands;
mod config;
mod hotkey;
mod overlay;
mod paste;
mod paths;
mod pipeline;
mod postprocess;
mod sound;
mod state;
mod transcribe;
mod tray;

use config::Config;
use state::AppState;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = paths::data_dir().expect("data dir");
    std::fs::create_dir_all(&data_dir).ok();

    // Logging.
    let log_dir = paths::logs_dir().expect("log dir");
    std::fs::create_dir_all(&log_dir).ok();
    let appender = tracing_appender::rolling::never(&log_dir, "app.log");
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("info,wisper_lib=debug"))
        .with_writer(appender)
        .with_ansi(false)
        .init();

    // Load config + .env.
    let cfg_path = paths::config_path().expect("cfg path");
    let cfg = Config::load(&cfg_path);
    let env_path = paths::env_path().expect("env path");
    let _ = dotenvy::from_path(&env_path);
    let groq_key = std::env::var("GROQ_API_KEY").ok().filter(|s| !s.is_empty());

    let app_state = AppState::new(cfg, groq_key);

    tauri::Builder::default()
        .plugin(tauri_plugin_shell::init())
        .plugin(tauri_plugin_fs::init())
        .plugin(tauri_plugin_http::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new()
            .args(["--hidden"])
            .build())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            commands::get_config,
            commands::save_config,
            commands::list_mics,
            commands::set_groq_key,
            commands::groq_key_status,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

- [ ] **Step 5: Verify build**

```bash
cd src-tauri
cargo check
```

Expected: clean.

- [ ] **Step 6: Commit**

```bash
git add src-tauri/src/
git commit -m "feat(tauri): app state, paths, basic IPC commands"
```

---

### Task 11: Sidecar binaries + Tauri config

**Files:**
- Add binary files under `src-tauri/binaries/`
- Modify: `src-tauri/tauri.conf.json`

- [ ] **Step 1: Download prebuilt whisper-cli binaries**

From https://github.com/ggerganov/whisper.cpp/releases pick the latest release.

For Windows x64: download `whisper-bin-x64.zip` (or current name), extract `whisper-cli.exe`. Rename to `src-tauri/binaries/whisper-cli-x86_64-pc-windows-msvc.exe`.

For macOS arm64: download arm64 build, extract `whisper-cli`. Rename to `src-tauri/binaries/whisper-cli-aarch64-apple-darwin`. Apply `chmod +x` on Mac.

For macOS x64: same with x86_64 build → `whisper-cli-x86_64-apple-darwin`.

Note: filename suffix must exactly match the target triple Tauri expects. To learn yours: `rustc -vV | findstr host`.

- [ ] **Step 2: Update `src-tauri/tauri.conf.json`**

Set windows config and `externalBin`:

```json
{
  "$schema": "https://schema.tauri.app/config/2",
  "productName": "wisper",
  "version": "0.1.0",
  "identifier": "com.wisper.app",
  "build": {
    "beforeDevCommand": "npm run dev",
    "devUrl": "http://localhost:5173",
    "beforeBuildCommand": "npm run build",
    "frontendDist": "../dist"
  },
  "app": {
    "windows": [
      {
        "label": "settings",
        "title": "Wisper Settings",
        "width": 600,
        "height": 500,
        "resizable": true,
        "visible": false,
        "url": "index.html"
      },
      {
        "label": "overlay",
        "title": "Wisper",
        "width": 220,
        "height": 70,
        "decorations": false,
        "transparent": true,
        "alwaysOnTop": true,
        "focus": false,
        "skipTaskbar": true,
        "resizable": false,
        "visible": false,
        "url": "index.html?window=overlay"
      }
    ],
    "security": { "csp": null },
    "trayIcon": {
      "iconPath": "icons/icon.png",
      "iconAsTemplate": true
    }
  },
  "bundle": {
    "active": true,
    "targets": ["msi", "dmg"],
    "icon": ["icons/icon.png"],
    "externalBin": ["binaries/whisper-cli"]
  },
  "plugins": {
    "globalShortcut": {},
    "autostart": {}
  }
}
```

- [ ] **Step 3: Verify Tauri picks up sidecars**

```bash
npx tauri info
```

Expected: no errors related to externalBin lookup. (Tauri appends the target triple to `whisper-cli` and expects the matching file.)

- [ ] **Step 4: Commit**

```bash
git add src-tauri/binaries/ src-tauri/tauri.conf.json
git commit -m "chore: bundle whisper.cpp sidecar binaries per platform"
```

---

### Task 12: Hotkey registration + recording lifecycle

**Files:**
- Modify: `src-tauri/src/hotkey.rs`, `src-tauri/src/lib.rs`

- [ ] **Step 1: Implement `hotkey.rs`**

```rust
use crate::pipeline::{self, PipelineDeps};
use crate::state::{AppState, Phase};
use crate::transcribe::{groq::GroqTranscriber, local::LocalTranscriber};
use anyhow::Result;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

pub fn register(app: &AppHandle, hotkey_str: &str) -> Result<()> {
    let shortcut = parse_hotkey(hotkey_str)?;
    let app_handle = app.clone();
    app.global_shortcut().on_shortcut(shortcut, move |_app, _sc, ev| {
        let app = app_handle.clone();
        let pressed = ev.state == ShortcutState::Pressed;
        tauri::async_runtime::spawn(async move {
            if pressed {
                on_press(&app).await;
            } else {
                on_release(&app).await;
            }
        });
    })?;
    Ok(())
}

pub fn parse_hotkey(s: &str) -> Result<Shortcut> {
    // Accepts strings like "F8", "Ctrl+Space", "ControlRight", "AltRight".
    let mut mods = Modifiers::empty();
    let mut code: Option<Code> = None;
    for part in s.split('+') {
        let trimmed = part.trim();
        match trimmed.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => mods |= Modifiers::CONTROL,
            "shift" => mods |= Modifiers::SHIFT,
            "alt" => mods |= Modifiers::ALT,
            "meta" | "cmd" | "super" => mods |= Modifiers::META,
            "space" => code = Some(Code::Space),
            "f1" => code = Some(Code::F1),
            "f2" => code = Some(Code::F2),
            "f3" => code = Some(Code::F3),
            "f4" => code = Some(Code::F4),
            "f5" => code = Some(Code::F5),
            "f6" => code = Some(Code::F6),
            "f7" => code = Some(Code::F7),
            "f8" => code = Some(Code::F8),
            "f9" => code = Some(Code::F9),
            "f10" => code = Some(Code::F10),
            "f11" => code = Some(Code::F11),
            "f12" => code = Some(Code::F12),
            "f13" => code = Some(Code::F13),
            "altright" => code = Some(Code::AltRight),
            "altleft" => code = Some(Code::AltLeft),
            "controlright" => code = Some(Code::ControlRight),
            other => anyhow::bail!("unknown key: {other}"),
        }
    }
    let code = code.ok_or_else(|| anyhow::anyhow!("hotkey missing main key"))?;
    Ok(Shortcut::new(Some(mods), code))
}

async fn on_press(app: &AppHandle) {
    let state = app.state::<AppState>();
    {
        let mut phase = state.phase.lock();
        if *phase != Phase::Idle {
            let _ = app.emit("overlay:toast", "Wait — still transcribing");
            return;
        }
        *phase = Phase::Recording;
    }
    let device = state.config.lock().mic_device_name.clone();
    if let Err(e) = state.recorder.start(device.as_deref()) {
        tracing::error!("start mic failed: {e}");
        *state.phase.lock() = Phase::Idle;
        let _ = app.emit("overlay:toast", "Mic error — check permissions");
        return;
    }
    if state.config.lock().play_beeps {
        let _ = crate::sound::play_start();
    }
    let _ = crate::overlay::show(app);
    let _ = app.emit("state:change", serde_json::json!({ "phase": "recording" }));
}

async fn on_release(app: &AppHandle) {
    let state = app.state::<AppState>();
    let start_at = Instant::now();
    {
        let mut phase = state.phase.lock();
        if *phase != Phase::Recording { return; }
        *phase = Phase::Transcribing;
    }
    let cfg = state.config.lock().clone();
    if cfg.play_beeps {
        let _ = crate::sound::play_stop();
    }

    let wav_path: PathBuf = crate::paths::temp_dir()
        .map(|d| d.join(format!("rec-{}.wav", uuid::Uuid::new_v4())))
        .unwrap_or_else(|_| PathBuf::from("rec.wav"));

    let (secs, _) = match state.recorder.stop_and_write_wav(&wav_path) {
        Ok(v) => v,
        Err(e) => {
            tracing::warn!("record stop failed: {e}");
            *state.phase.lock() = Phase::Idle;
            let _ = app.emit("overlay:hide", ());
            return;
        }
    };

    if (secs * 1000.0) as u64 <= cfg.min_record_ms {
        let _ = app.emit("overlay:toast", "Too short");
        let _ = std::fs::remove_file(&wav_path);
        *state.phase.lock() = Phase::Idle;
        let _ = app.emit("overlay:hide", ());
        return;
    }

    let _ = app.emit("state:change", serde_json::json!({ "phase": "transcribing", "backend": "groq" }));

    let groq_key = state.groq_api_key.lock().clone();
    let primary: Arc<dyn crate::transcribe::Transcriber> = if let Some(k) = groq_key.clone() {
        Arc::new(GroqTranscriber::new(k))
    } else {
        Arc::new(LocalTranscriber {
            model_path: crate::paths::models_dir().unwrap().join(&cfg.local_model_path).to_path_buf(),
            sidecar_cmd: sidecar_path(app),
            threads: 4,
        })
    };
    let fallback: Option<Arc<dyn crate::transcribe::Transcriber>> = if groq_key.is_some() {
        Some(Arc::new(LocalTranscriber {
            model_path: crate::paths::models_dir().unwrap().join(&cfg.local_model_path).to_path_buf(),
            sidecar_cmd: sidecar_path(app),
            threads: 4,
        }))
    } else {
        None
    };

    let deps = PipelineDeps {
        primary,
        fallback,
        groq_api_key: groq_key,
        groq_base_url: "https://api.groq.com".to_string(),
    };
    let result = pipeline::run(&deps, &cfg, &wav_path).await;
    let _ = std::fs::remove_file(&wav_path);

    match result {
        Ok(out) => {
            // Update usage counter.
            {
                let mut c = state.config.lock();
                c.record_usage(secs as u64);
                let _ = c.save(&crate::paths::config_path().unwrap());
            }
            if out.text.trim().is_empty() {
                let _ = app.emit("overlay:toast", "No speech detected");
                *state.phase.lock() = Phase::Idle;
                let _ = app.emit("overlay:hide", ());
                return;
            }
            *state.phase.lock() = Phase::Pasting;
            let _ = app.emit("state:change", serde_json::json!({ "phase": "pasting" }));
            let paste_res = state
                .paster
                .paste(
                    &out.text,
                    cfg.preserve_clipboard,
                    Duration::from_millis(cfg.clipboard_restore_delay_ms),
                )
                .await;
            if let Err(e) = paste_res {
                tracing::warn!("paste failed: {e}");
                let _ = state.paster.copy_only(&out.text);
                let _ = app.emit("overlay:toast", "Copied — paste manually");
            }
            let _ = app.emit("state:change", serde_json::json!({ "phase": "pasted", "took_ms": start_at.elapsed().as_millis() as u64 }));
        }
        Err(e) => {
            tracing::error!("pipeline failed: {e}");
            let _ = app.emit("overlay:toast", "Transcribe failed");
        }
    }

    *state.phase.lock() = Phase::Idle;
    let _ = app.emit("overlay:hide", ());
}

fn sidecar_path(app: &AppHandle) -> PathBuf {
    use tauri::path::BaseDirectory;
    let target = if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
        "binaries/whisper-cli-x86_64-pc-windows-msvc.exe"
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        "binaries/whisper-cli-aarch64-apple-darwin"
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        "binaries/whisper-cli-x86_64-apple-darwin"
    } else {
        "binaries/whisper-cli"
    };
    app.path()
        .resolve(target, BaseDirectory::Resource)
        .unwrap_or_else(|_| PathBuf::from(target))
}
```

- [ ] **Step 2: Register hotkey at app setup**

In `src-tauri/src/lib.rs`, replace the builder with:

```rust
tauri::Builder::default()
    .plugin(tauri_plugin_shell::init())
    .plugin(tauri_plugin_fs::init())
    .plugin(tauri_plugin_http::init())
    .plugin(tauri_plugin_dialog::init())
    .plugin(tauri_plugin_global_shortcut::Builder::new().build())
    .plugin(tauri_plugin_autostart::Builder::new().args(["--hidden"]).build())
    .manage(app_state)
    .invoke_handler(tauri::generate_handler![
        commands::get_config,
        commands::save_config,
        commands::list_mics,
        commands::set_groq_key,
        commands::groq_key_status,
    ])
    .setup(|app| {
        let handle = app.handle().clone();
        let hk = handle.state::<AppState>().config.lock().hotkey.clone();
        if let Err(e) = hotkey::register(&handle, &hk) {
            tracing::error!("hotkey register failed: {e}");
        }
        Ok(())
    })
    .run(tauri::generate_context!())
    .expect("error while running tauri application");
```

- [ ] **Step 3: Build**

```bash
cd src-tauri
cargo check
```

Expected: clean.

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/
git commit -m "feat(hotkey): push-to-talk lifecycle + pipeline wiring"
```

---

### Task 13: Overlay window controller

**Files:**
- Modify: `src-tauri/src/overlay.rs`

- [ ] **Step 1: Implement**

```rust
use anyhow::Result;
use tauri::{AppHandle, Manager, WebviewWindow};

pub fn show(app: &AppHandle) -> Result<()> {
    if let Some(w) = app.get_webview_window("overlay") {
        position_top_center(&w)?;
        w.show()?;
        w.set_always_on_top(true)?;
    }
    Ok(())
}

pub fn hide(app: &AppHandle) -> Result<()> {
    if let Some(w) = app.get_webview_window("overlay") { w.hide()?; }
    Ok(())
}

fn position_top_center(w: &WebviewWindow) -> Result<()> {
    let monitors = w.available_monitors()?;
    if let Some(m) = monitors.into_iter().next() {
        let sz = w.outer_size()?;
        let mpos = m.position();
        let msize = m.size();
        let x = mpos.x + ((msize.width as i32 - sz.width as i32) / 2);
        let y = mpos.y + 40;
        w.set_position(tauri::PhysicalPosition::new(x, y))?;
    }
    Ok(())
}
```

- [ ] **Step 2: Compile**

```bash
cd src-tauri
cargo check
```

- [ ] **Step 3: Commit**

```bash
git add src-tauri/src/overlay.rs
git commit -m "feat(overlay): show/hide and top-center positioning"
```

---

### Task 14: Tray icon + menu

**Files:**
- Modify: `src-tauri/src/tray.rs`, `src-tauri/src/lib.rs`

- [ ] **Step 1: Implement tray**

```rust
use anyhow::Result;
use tauri::{
    image::Image,
    menu::{Menu, MenuItem, PredefinedMenuItem},
    tray::{TrayIconBuilder, TrayIconEvent, MouseButton, MouseButtonState},
    AppHandle, Manager,
};

pub fn install(app: &AppHandle) -> Result<()> {
    let open_settings = MenuItem::with_id(app, "open_settings", "Open Settings", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let sep = PredefinedMenuItem::separator(app)?;
    let menu = Menu::with_items(app, &[&open_settings, &sep, &quit])?;

    let _tray = TrayIconBuilder::new()
        .icon(app.default_window_icon().cloned().unwrap_or_else(default_icon))
        .menu(&menu)
        .on_menu_event(|app, ev| match ev.id.as_ref() {
            "open_settings" => {
                if let Some(w) = app.get_webview_window("settings") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
            "quit" => std::process::exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = event {
                let app = tray.app_handle();
                if let Some(w) = app.get_webview_window("settings") {
                    let _ = w.show();
                    let _ = w.set_focus();
                }
            }
        })
        .build(app)?;
    Ok(())
}

fn default_icon() -> Image<'static> {
    Image::new_owned(vec![0u8; 16 * 16 * 4], 16, 16)
}
```

- [ ] **Step 2: Register tray in `lib.rs` setup**

Inside the `.setup(|app| { ... })` closure, after hotkey register:

```rust
if let Err(e) = tray::install(&handle) { tracing::error!("tray failed: {e}"); }
```

- [ ] **Step 3: Compile**

```bash
cd src-tauri
cargo check
```

- [ ] **Step 4: Commit**

```bash
git add src-tauri/src/
git commit -m "feat(tray): tray icon with Open Settings / Quit"
```

---

## Phase 4 — Frontend (React)

### Task 15: Frontend window routing + shared lib

**Files:**
- Modify: `src/main.tsx`, `index.html`
- Create: `src/windows/settings/App.tsx`, `src/windows/overlay/App.tsx`, `src/lib/ipc.ts`, `src/lib/types.ts`

- [ ] **Step 1: Replace `src/main.tsx`**

```tsx
import React from 'react';
import ReactDOM from 'react-dom/client';
import './styles.css';
import SettingsApp from './windows/settings/App';
import OverlayApp from './windows/overlay/App';

const params = new URLSearchParams(window.location.search);
const which = params.get('window') ?? 'settings';

const root = ReactDOM.createRoot(document.getElementById('root')!);
root.render(
  <React.StrictMode>
    {which === 'overlay' ? <OverlayApp /> : <SettingsApp />}
  </React.StrictMode>,
);
```

- [ ] **Step 2: Create `src/lib/types.ts`**

```ts
export type Backend = 'groq' | 'local';

export interface Replacement { find: string; replace: string }

export interface LlmPolish {
  enabled: boolean;
  model: string;
  system_prompt: string;
}

export interface Usage {
  calls_today: number;
  audio_seconds_today: number;
  calls_total: number;
  audio_seconds_total: number;
  day_anchor: string | null;
}

export interface Config {
  hotkey: string;
  mic_device_name: string | null;
  default_backend: Backend;
  local_model_path: string;
  language: string;
  autostart: boolean;
  play_beeps: boolean;
  preserve_clipboard: boolean;
  clipboard_restore_delay_ms: number;
  llm_polish: LlmPolish;
  replacements: Replacement[];
  min_record_ms: number;
  max_record_ms: number;
  usage: Usage;
}
```

- [ ] **Step 3: Create `src/lib/ipc.ts`**

```ts
import { invoke } from '@tauri-apps/api/core';
import type { Config } from './types';

export const ipc = {
  getConfig: () => invoke<Config>('get_config'),
  saveConfig: (cfg: Config) => invoke<void>('save_config', { cfg }),
  listMics: () => invoke<string[]>('list_mics'),
  setGroqKey: (key: string) => invoke<void>('set_groq_key', { key }),
  groqKeyStatus: () => invoke<boolean>('groq_key_status'),
};
```

- [ ] **Step 4: Create overlay stub `src/windows/overlay/App.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';

type Phase = 'recording' | 'transcribing' | 'pasted' | 'idle';

export default function OverlayApp() {
  const [phase, setPhase] = useState<Phase>('idle');
  const [backend, setBackend] = useState<string>('groq');
  const [toast, setToast] = useState<string | null>(null);
  const [elapsed, setElapsed] = useState(0);

  useEffect(() => {
    const u1 = listen('state:change', (e) => {
      const p = e.payload as { phase: Phase; backend?: string };
      setPhase(p.phase);
      if (p.backend) setBackend(p.backend);
    });
    const u2 = listen('overlay:toast', (e) => {
      setToast(e.payload as string);
      setTimeout(() => setToast(null), 2000);
    });
    return () => { u1.then(f => f()); u2.then(f => f()); };
  }, []);

  useEffect(() => {
    if (phase !== 'recording') { setElapsed(0); return; }
    const t = setInterval(() => setElapsed(e => e + 0.1), 100);
    return () => clearInterval(t);
  }, [phase]);

  const label = toast
    ? toast
    : phase === 'recording' ? `● Recording ${elapsed.toFixed(1)}s`
    : phase === 'transcribing' ? `⋯ Transcribing (${backend})`
    : phase === 'pasted' ? '✓ Pasted'
    : '';

  return (
    <div className="w-full h-full flex items-center justify-center bg-black/70 text-white rounded-2xl select-none">
      <span className="font-medium text-sm">{label}</span>
    </div>
  );
}
```

- [ ] **Step 5: Create settings stub `src/windows/settings/App.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { ipc } from '../../lib/ipc';
import type { Config } from '../../lib/types';

export default function SettingsApp() {
  const [cfg, setCfg] = useState<Config | null>(null);

  useEffect(() => { ipc.getConfig().then(setCfg); }, []);

  if (!cfg) return <div className="p-6">Loading…</div>;
  return (
    <div className="p-6 space-y-6 max-w-2xl mx-auto">
      <h1 className="text-2xl font-semibold">Wisper Settings</h1>
      <div className="text-sm text-gray-600">Hotkey: <code>{cfg.hotkey}</code></div>
      <div className="text-sm text-gray-600">Default backend: <code>{cfg.default_backend}</code></div>
      <div className="text-sm text-gray-600">Local model: <code>{cfg.local_model_path}</code></div>
    </div>
  );
}
```

- [ ] **Step 6: Update `index.html`**

```html
<!doctype html>
<html lang="en">
  <head>
    <meta charset="UTF-8" />
    <meta name="viewport" content="width=device-width, initial-scale=1.0" />
    <title>Wisper</title>
  </head>
  <body class="m-0 p-0">
    <div id="root"></div>
    <script type="module" src="/src/main.tsx"></script>
  </body>
</html>
```

- [ ] **Step 7: Dev sanity check**

```bash
npm run tauri dev
```

Expected: settings window opens. Close it.

- [ ] **Step 8: Commit**

```bash
git add src/ index.html
git commit -m "feat(ui): settings + overlay React stubs with shared ipc layer"
```

---

### Task 16: Settings sections — hotkey, backend, mic, model, beeps, polish, replacements, API key, usage

**Files:**
- Modify: `src/windows/settings/App.tsx`
- Create: `src/windows/settings/sections/HotkeySection.tsx`, `BackendSection.tsx`, `MicSection.tsx`, `ModelSection.tsx`, `PolishSection.tsx`, `ReplacementsSection.tsx`, `ApiKeySection.tsx`, `UsageSection.tsx`, `GeneralSection.tsx`

- [ ] **Step 1: Create section components**

`src/windows/settings/sections/HotkeySection.tsx`:
```tsx
import { useState } from 'react';
import type { Config } from '../../../lib/types';

interface Props { cfg: Config; onChange: (next: Config) => void }

export default function HotkeySection({ cfg, onChange }: Props) {
  const [value, setValue] = useState(cfg.hotkey);
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Hotkey</h2>
      <p className="text-sm text-gray-600">Hold this key to record. Try F8, F13, or Ctrl+Space.</p>
      <input
        className="border rounded px-2 py-1 w-48"
        value={value}
        onChange={e => setValue(e.target.value)}
        onBlur={() => onChange({ ...cfg, hotkey: value })}
      />
      <p className="text-xs text-gray-500">App must restart to apply hotkey changes (for v1).</p>
    </section>
  );
}
```

`BackendSection.tsx`:
```tsx
import type { Config, Backend } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function BackendSection({ cfg, onChange }: Props) {
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Default backend</h2>
      <select
        className="border rounded px-2 py-1"
        value={cfg.default_backend}
        onChange={e => onChange({ ...cfg, default_backend: e.target.value as Backend })}
      >
        <option value="groq">Groq cloud (fast, requires API key)</option>
        <option value="local">Local whisper.cpp</option>
      </select>
    </section>
  );
}
```

`MicSection.tsx`:
```tsx
import { useEffect, useState } from 'react';
import { ipc } from '../../../lib/ipc';
import type { Config } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function MicSection({ cfg, onChange }: Props) {
  const [mics, setMics] = useState<string[]>([]);
  useEffect(() => { ipc.listMics().then(setMics); }, []);
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Microphone</h2>
      <select
        className="border rounded px-2 py-1 w-80"
        value={cfg.mic_device_name ?? ''}
        onChange={e => onChange({ ...cfg, mic_device_name: e.target.value || null })}
      >
        <option value="">System default</option>
        {mics.map(m => <option key={m} value={m}>{m}</option>)}
      </select>
    </section>
  );
}
```

`ModelSection.tsx`:
```tsx
import type { Config } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
const MODELS = [
  { id: 'models/ggml-tiny.bin',   label: 'tiny (~75MB)' },
  { id: 'models/ggml-base.bin',   label: 'base (~142MB)' },
  { id: 'models/ggml-small.bin',  label: 'small (~466MB) — default' },
  { id: 'models/ggml-medium.bin', label: 'medium (~1.5GB)' },
];
export default function ModelSection({ cfg, onChange }: Props) {
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Local model</h2>
      <select
        className="border rounded px-2 py-1"
        value={cfg.local_model_path}
        onChange={e => onChange({ ...cfg, local_model_path: e.target.value })}
      >
        {MODELS.map(m => <option key={m.id} value={m.id}>{m.label}</option>)}
      </select>
      <p className="text-xs text-gray-500">Model downloads on first use; switching is instant if already cached.</p>
    </section>
  );
}
```

`PolishSection.tsx`:
```tsx
import type { Config } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function PolishSection({ cfg, onChange }: Props) {
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">LLM polish (optional)</h2>
      <label className="flex items-center gap-2">
        <input
          type="checkbox"
          checked={cfg.llm_polish.enabled}
          onChange={e => onChange({ ...cfg, llm_polish: { ...cfg.llm_polish, enabled: e.target.checked } })}
        />
        Enable polishing via Groq LLM (adds ~1-2s)
      </label>
      {cfg.llm_polish.enabled && (
        <textarea
          className="border rounded p-2 w-full text-sm"
          rows={4}
          value={cfg.llm_polish.system_prompt}
          onChange={e => onChange({ ...cfg, llm_polish: { ...cfg.llm_polish, system_prompt: e.target.value } })}
        />
      )}
    </section>
  );
}
```

`ReplacementsSection.tsx`:
```tsx
import type { Config, Replacement } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function ReplacementsSection({ cfg, onChange }: Props) {
  const set = (next: Replacement[]) => onChange({ ...cfg, replacements: next });
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Custom replacements</h2>
      <table className="text-sm w-full">
        <thead><tr className="text-left"><th>Find</th><th>Replace</th><th></th></tr></thead>
        <tbody>
          {cfg.replacements.map((r, i) => (
            <tr key={i}>
              <td><input className="border rounded px-1 py-0.5 w-40" value={r.find} onChange={e => set(cfg.replacements.map((x, j) => j === i ? { ...x, find: e.target.value } : x))} /></td>
              <td><input className="border rounded px-1 py-0.5 w-40" value={r.replace} onChange={e => set(cfg.replacements.map((x, j) => j === i ? { ...x, replace: e.target.value } : x))} /></td>
              <td><button className="text-xs text-red-600" onClick={() => set(cfg.replacements.filter((_, j) => j !== i))}>Remove</button></td>
            </tr>
          ))}
        </tbody>
      </table>
      <button className="text-sm border rounded px-2 py-1" onClick={() => set([...cfg.replacements, { find: '', replace: '' }])}>+ Add row</button>
    </section>
  );
}
```

`ApiKeySection.tsx`:
```tsx
import { useEffect, useState } from 'react';
import { ipc } from '../../../lib/ipc';
export default function ApiKeySection() {
  const [hasKey, setHasKey] = useState(false);
  const [draft, setDraft] = useState('');
  useEffect(() => { ipc.groqKeyStatus().then(setHasKey); }, []);
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Groq API key</h2>
      <p className="text-sm">Status: {hasKey ? <span className="text-green-700">set</span> : <span className="text-red-700">not set</span>}</p>
      <input
        className="border rounded px-2 py-1 w-96"
        placeholder="gsk_xxxxxxxxxxxx"
        type="password"
        value={draft}
        onChange={e => setDraft(e.target.value)}
      />
      <button
        className="border rounded px-3 py-1 text-sm"
        onClick={async () => { await ipc.setGroqKey(draft); setHasKey(true); setDraft(''); }}
        disabled={!draft}
      >Save</button>
    </section>
  );
}
```

`UsageSection.tsx`:
```tsx
import type { Config } from '../../../lib/types';
interface Props { cfg: Config }
export default function UsageSection({ cfg }: Props) {
  const u = cfg.usage;
  return (
    <section className="space-y-1">
      <h2 className="text-lg font-medium">Usage</h2>
      <div className="text-sm">Today: {u.calls_today} calls · {u.audio_seconds_today}s</div>
      <div className="text-sm">All-time: {u.calls_total} calls · {u.audio_seconds_total}s</div>
    </section>
  );
}
```

`GeneralSection.tsx`:
```tsx
import type { Config } from '../../../lib/types';
interface Props { cfg: Config; onChange: (next: Config) => void }
export default function GeneralSection({ cfg, onChange }: Props) {
  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">General</h2>
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={cfg.play_beeps} onChange={e => onChange({ ...cfg, play_beeps: e.target.checked })} />
        Play start/stop beeps
      </label>
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={cfg.preserve_clipboard} onChange={e => onChange({ ...cfg, preserve_clipboard: e.target.checked })} />
        Preserve clipboard contents across paste
      </label>
      <label className="flex items-center gap-2 text-sm">
        <input type="checkbox" checked={cfg.autostart} onChange={e => onChange({ ...cfg, autostart: e.target.checked })} />
        Launch at login
      </label>
    </section>
  );
}
```

- [ ] **Step 2: Compose them in `src/windows/settings/App.tsx`**

```tsx
import { useEffect, useState } from 'react';
import { ipc } from '../../lib/ipc';
import type { Config } from '../../lib/types';
import HotkeySection from './sections/HotkeySection';
import BackendSection from './sections/BackendSection';
import MicSection from './sections/MicSection';
import ModelSection from './sections/ModelSection';
import PolishSection from './sections/PolishSection';
import ReplacementsSection from './sections/ReplacementsSection';
import ApiKeySection from './sections/ApiKeySection';
import UsageSection from './sections/UsageSection';
import GeneralSection from './sections/GeneralSection';

export default function SettingsApp() {
  const [cfg, setCfg] = useState<Config | null>(null);
  const [savedAt, setSavedAt] = useState<number | null>(null);

  useEffect(() => { ipc.getConfig().then(setCfg); }, []);
  useEffect(() => {
    if (!cfg) return;
    const t = setTimeout(() => { ipc.saveConfig(cfg).then(() => setSavedAt(Date.now())); }, 500);
    return () => clearTimeout(t);
  }, [cfg]);

  if (!cfg) return <div className="p-6">Loading…</div>;
  return (
    <div className="p-6 space-y-6 max-w-2xl mx-auto">
      <header className="flex items-center justify-between">
        <h1 className="text-2xl font-semibold">Wisper</h1>
        {savedAt && <span className="text-xs text-gray-500">Saved</span>}
      </header>
      <HotkeySection cfg={cfg} onChange={setCfg} />
      <BackendSection cfg={cfg} onChange={setCfg} />
      <MicSection cfg={cfg} onChange={setCfg} />
      <ModelSection cfg={cfg} onChange={setCfg} />
      <ApiKeySection />
      <PolishSection cfg={cfg} onChange={setCfg} />
      <ReplacementsSection cfg={cfg} onChange={setCfg} />
      <GeneralSection cfg={cfg} onChange={setCfg} />
      <UsageSection cfg={cfg} />
    </div>
  );
}
```

- [ ] **Step 3: Run dev**

```bash
npm run tauri dev
```

Expected: settings window shows all sections; edits persist after closing/reopening.

- [ ] **Step 4: Commit**

```bash
git add src/
git commit -m "feat(ui): settings sections — hotkey, backend, mic, model, polish, replacements, key, usage, general"
```

---

### Task 17: Model download flow

**Files:**
- Modify: `src-tauri/src/commands.rs`, `src/windows/settings/sections/ModelSection.tsx`

- [ ] **Step 1: Add backend download command**

Add to `src-tauri/src/commands.rs`:

```rust
use tauri::{AppHandle, Emitter};

#[tauri::command]
pub async fn download_model(app: AppHandle, model_path: String) -> Result<String, String> {
    let models_dir = crate::paths::models_dir().map_err(|e| e.to_string())?;
    std::fs::create_dir_all(&models_dir).map_err(|e| e.to_string())?;
    let filename = std::path::Path::new(&model_path)
        .file_name().ok_or("invalid path")?.to_string_lossy().to_string();
    let dest = models_dir.join(&filename);
    if dest.exists() {
        return Ok(dest.to_string_lossy().to_string());
    }

    let url = format!("https://huggingface.co/ggerganov/whisper.cpp/resolve/main/{}", filename);
    let client = reqwest::Client::new();
    let mut resp = client.get(&url).send().await.map_err(|e| e.to_string())?;
    let total = resp.content_length().unwrap_or(0);
    let mut file = tokio::fs::File::create(&dest).await.map_err(|e| e.to_string())?;
    let mut downloaded: u64 = 0;
    use tokio::io::AsyncWriteExt;
    while let Some(chunk) = resp.chunk().await.map_err(|e| e.to_string())? {
        file.write_all(&chunk).await.map_err(|e| e.to_string())?;
        downloaded += chunk.len() as u64;
        let _ = app.emit("model:download:progress",
            serde_json::json!({ "bytes": downloaded, "total": total, "filename": filename }));
    }
    Ok(dest.to_string_lossy().to_string())
}

#[tauri::command]
pub fn model_exists(model_path: String) -> bool {
    let models_dir = crate::paths::models_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    let filename = std::path::Path::new(&model_path)
        .file_name().map(|f| f.to_string_lossy().to_string()).unwrap_or_default();
    models_dir.join(filename).exists()
}
```

Add both to `invoke_handler!` macro in `lib.rs`.

- [ ] **Step 2: Add to `src/lib/ipc.ts`**

```ts
downloadModel: (modelPath: string) => invoke<string>('download_model', { modelPath }),
modelExists: (modelPath: string) => invoke<boolean>('model_exists', { modelPath }),
```

- [ ] **Step 3: Update `ModelSection.tsx` to show download button + progress**

```tsx
import { useEffect, useState } from 'react';
import { listen } from '@tauri-apps/api/event';
import { ipc } from '../../../lib/ipc';
import type { Config } from '../../../lib/types';

interface Props { cfg: Config; onChange: (next: Config) => void }
const MODELS = [
  { id: 'models/ggml-tiny.bin',   label: 'tiny (~75MB)' },
  { id: 'models/ggml-base.bin',   label: 'base (~142MB)' },
  { id: 'models/ggml-small.bin',  label: 'small (~466MB) — default' },
  { id: 'models/ggml-medium.bin', label: 'medium (~1.5GB)' },
];

export default function ModelSection({ cfg, onChange }: Props) {
  const [exists, setExists] = useState(false);
  const [pct, setPct] = useState<number | null>(null);

  useEffect(() => { ipc.modelExists(cfg.local_model_path).then(setExists); }, [cfg.local_model_path]);
  useEffect(() => {
    const u = listen<{ bytes: number; total: number }>('model:download:progress', e => {
      const { bytes, total } = e.payload;
      if (total > 0) setPct((bytes / total) * 100);
    });
    return () => { u.then(f => f()); };
  }, []);

  const download = async () => {
    setPct(0);
    try {
      await ipc.downloadModel(cfg.local_model_path);
      setExists(true);
    } finally {
      setPct(null);
    }
  };

  return (
    <section className="space-y-2">
      <h2 className="text-lg font-medium">Local model</h2>
      <select
        className="border rounded px-2 py-1"
        value={cfg.local_model_path}
        onChange={e => onChange({ ...cfg, local_model_path: e.target.value })}
      >
        {MODELS.map(m => <option key={m.id} value={m.id}>{m.label}</option>)}
      </select>
      <div className="text-sm">
        {exists ? <span className="text-green-700">Installed</span> : <span className="text-red-700">Not downloaded</span>}
        {!exists && pct === null && (
          <button className="ml-3 border rounded px-2 py-0.5 text-xs" onClick={download}>Download</button>
        )}
        {pct !== null && <span className="ml-3">Downloading… {pct.toFixed(0)}%</span>}
      </div>
    </section>
  );
}
```

- [ ] **Step 4: Test in dev**

```bash
npm run tauri dev
```

Click Download next to `tiny` model (75MB, fastest to test). Verify progress bar updates and file appears in `%APPDATA%\wisper\models\`.

- [ ] **Step 5: Commit**

```bash
git add src/ src-tauri/src/
git commit -m "feat(model): download with progress events"
```

---

### Task 18: First-run / autostart wiring

**Files:**
- Modify: `src-tauri/src/lib.rs`, `src/windows/settings/App.tsx`

- [ ] **Step 1: Auto-show settings on first run if key/model missing**

In `lib.rs` setup closure add:

```rust
{
    let key_missing = handle.state::<AppState>().groq_api_key.lock().is_none();
    let model_missing = {
        let cfg = handle.state::<AppState>().config.lock();
        let p = crate::paths::models_dir().unwrap().join(std::path::Path::new(&cfg.local_model_path).file_name().unwrap_or_default());
        !p.exists()
    };
    if key_missing || model_missing {
        if let Some(w) = handle.get_webview_window("settings") {
            let _ = w.show();
            let _ = w.set_focus();
        }
    }
}
```

- [ ] **Step 2: Wire autostart toggle**

Add to `commands.rs`:

```rust
use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn set_autostart(app: AppHandle, enable: bool) -> Result<(), String> {
    let mgr = app.autolaunch();
    if enable { mgr.enable().map_err(|e| e.to_string())?; }
    else { mgr.disable().map_err(|e| e.to_string())?; }
    Ok(())
}
```

Register in `invoke_handler!`. Add to `ipc.ts`:

```ts
setAutostart: (enable: boolean) => invoke<void>('set_autostart', { enable }),
```

In `GeneralSection.tsx`, change the autostart checkbox to also call `ipc.setAutostart` when toggled.

- [ ] **Step 3: Compile + test**

```bash
npm run tauri dev
```

Toggle autostart on, quit app, reboot machine (or sign out/in) — app should launch automatically.

- [ ] **Step 4: Commit**

```bash
git add src/ src-tauri/src/
git commit -m "feat(first-run): auto-open settings if missing key/model; wire autostart"
```

---

## Phase 4b — Spec edge cases

### Task 19: ESC cancel, max-record cap, fullscreen suppression, orphan cleanup

**Files:**
- Modify: `src-tauri/src/hotkey.rs`, `src-tauri/src/overlay.rs`, `src-tauri/src/lib.rs`, `src-tauri/src/commands.rs`, `src/windows/overlay/App.tsx`

- [ ] **Step 1: Add ESC cancel command in `commands.rs`**

```rust
use crate::state::Phase;
use tauri::Manager;

#[tauri::command]
pub fn cancel_recording(app: AppHandle) -> Result<(), String> {
    let state = app.state::<crate::state::AppState>();
    {
        let mut phase = state.phase.lock();
        if *phase == Phase::Idle { return Ok(()); }
        *phase = Phase::Idle;
    }
    state.recorder.cancel();
    let _ = app.emit("overlay:hide", ());
    Ok(())
}
```

Register in `invoke_handler!`. Add to `ipc.ts`: `cancelRecording: () => invoke<void>('cancel_recording')`.

- [ ] **Step 2: Wire ESC in overlay React app**

In `src/windows/overlay/App.tsx`, inside the component:

```tsx
useEffect(() => {
  const onKey = (e: KeyboardEvent) => {
    if (e.key === 'Escape') ipc.cancelRecording();
  };
  window.addEventListener('keydown', onKey);
  return () => window.removeEventListener('keydown', onKey);
}, []);
```

Add `import { ipc } from '../../lib/ipc';` at top.

Because the overlay is `focus: false`, key events on the overlay window won't fire. As a workaround for v1, also register ESC as a global shortcut while recording. In `hotkey.rs`, after registering the main hotkey, also register `Escape`:

```rust
let esc = Shortcut::new(None, Code::Escape);
let app_clone = app.clone();
app.global_shortcut().on_shortcut(esc, move |_app, _sc, ev| {
    if ev.state == ShortcutState::Pressed {
        let app = app_clone.clone();
        tauri::async_runtime::spawn(async move {
            let state = app.state::<AppState>();
            let phase = *state.phase.lock();
            if phase != Phase::Idle {
                state.recorder.cancel();
                *state.phase.lock() = Phase::Idle;
                let _ = app.emit("overlay:hide", ());
            }
        });
    }
})?;
```

- [ ] **Step 3: Add max-record cap to `audio.rs`**

In `Recorder::start`, after `inner.lock().stream = Some(stream);`, spawn a watchdog:

```rust
// Watchdog: enforces max recording length.
let inner_watch = self.inner.clone();
let app_for_emit = None::<()>; // emit handled by caller; just stop the stream
std::thread::spawn(move || {
    use std::time::Duration;
    let start = std::time::Instant::now();
    loop {
        std::thread::sleep(Duration::from_millis(200));
        let g = inner_watch.lock();
        if g.stream.is_none() { break; }
        let sample_rate = g.input_sample_rate.max(1) as f64;
        let channels = g.input_channels.max(1) as f64;
        let captured_secs = g.samples.len() as f64 / (sample_rate * channels);
        if captured_secs >= 300.0 {  // 5 minute hard cap
            drop(g);
            tracing::warn!("max record duration reached; auto-stopping");
            // signal stop: drop stream, leave samples in buffer
            inner_watch.lock().stream = None;
            break;
        }
        let _ = start;
    }
});
```

Then in `hotkey.rs::on_release`, after the recorder stops, emit a toast if captured > max_record_ms:

```rust
if (secs * 1000.0) as u64 >= cfg.max_record_ms {
    let _ = app.emit("overlay:toast", "Max length reached");
}
```

- [ ] **Step 4: Overlay suppression on exclusive-fullscreen foreground**

Add to `overlay.rs`:

```rust
#[cfg(target_os = "windows")]
fn foreground_is_fullscreen() -> bool {
    use windows::Win32::Foundation::{HWND, RECT};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};
    use windows::Win32::Graphics::Gdi::{MonitorFromWindow, GetMonitorInfoW, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    unsafe {
        let hwnd: HWND = GetForegroundWindow();
        if hwnd.0 == 0 { return false; }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() { return false; }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() { return false; }
        wr.left <= mi.rcMonitor.left &&
        wr.top <= mi.rcMonitor.top &&
        wr.right >= mi.rcMonitor.right &&
        wr.bottom >= mi.rcMonitor.bottom
    }
}

#[cfg(not(target_os = "windows"))]
fn foreground_is_fullscreen() -> bool { false }
```

Add Windows-only dep to `Cargo.toml`:
```toml
[target.'cfg(target_os = "windows")'.dependencies]
windows = { version = "0.58", features = ["Win32_Foundation", "Win32_Graphics_Gdi", "Win32_UI_WindowsAndMessaging"] }
```

Update `show()` to skip when fullscreen detected:

```rust
pub fn show(app: &AppHandle) -> Result<()> {
    if foreground_is_fullscreen() {
        tracing::debug!("foreground is fullscreen; suppressing overlay");
        return Ok(());
    }
    if let Some(w) = app.get_webview_window("overlay") {
        position_top_center(&w)?;
        w.show()?;
        w.set_always_on_top(true)?;
    }
    Ok(())
}
```

For macOS, fullscreen detection is more involved (NSWindow.styleMask + Spaces); v1 ships without it on Mac and falls back to always-show overlay. Document in README.

- [ ] **Step 5: Orphan WAV cleanup at app start**

Add to `lib.rs` setup closure, before the hotkey register:

```rust
if let Ok(temp) = paths::temp_dir() {
    if let Ok(entries) = std::fs::read_dir(&temp) {
        for e in entries.flatten() {
            if let Ok(meta) = e.metadata() {
                if let Ok(modified) = meta.modified() {
                    if modified.elapsed().map(|d| d.as_secs() > 3600).unwrap_or(false) {
                        let _ = std::fs::remove_file(e.path());
                    }
                }
            }
        }
    }
}
```

- [ ] **Step 6: Add audio resampler unit test**

Append to `src-tauri/src/audio.rs`:

```rust
#[cfg(test)]
mod tests {
    use super::*;
    use hound::WavReader;
    use tempfile::tempdir;

    #[test]
    fn wav_writer_produces_16khz_mono_pcm() {
        let dir = tempdir().unwrap();
        let path = dir.path().join("out.wav");
        // Synthesize 1 second of silence at 48kHz stereo, push through downmix + resample.
        let rec = Recorder::new();
        {
            let mut g = rec.inner.lock();
            g.input_sample_rate = 48_000;
            g.input_channels = 2;
            g.samples = vec![0.0f32; 48_000 * 2];
        }
        let (secs, n) = rec.stop_and_write_wav(&path).unwrap();
        assert!((secs - 1.0).abs() < 0.05);
        assert!(n > 0);
        let reader = WavReader::open(&path).unwrap();
        let spec = reader.spec();
        assert_eq!(spec.sample_rate, 16_000);
        assert_eq!(spec.channels, 1);
    }
}
```

Note: this requires making `inner` `pub(crate)` so the test can mutate it. Adjust accordingly.

- [ ] **Step 7: Run tests + cargo check**

```bash
cd src-tauri
cargo test --lib
cargo check
```

Expected: all green.

- [ ] **Step 8: Commit**

```bash
git add src-tauri/ src/
git commit -m "feat(edge-cases): ESC cancel, max-record cap, fullscreen overlay suppress, orphan cleanup, audio test"
```

---

## Phase 5 — Manual verification + packaging

### Task 20: End-to-end manual test pass

- [ ] **Step 1: Run dev build**

```bash
npm run tauri dev
```

- [ ] **Step 2: Walk the manual checklist (from spec §10)**

Verify each of:
1. First-run: settings opens, prompts for key, model download works.
2. Hotkey register: tap F8 (default) — overlay appears.
3. Push-to-talk: hold F8, speak, release → text pastes at cursor in Notepad.
4. Groq path: with key + internet → backend label says "groq".
5. Network-off fallback: disable network, repeat → backend label says "local"; transcript still pastes.
6. Paste targets: works in Notepad, browser address bar, VS Code, Slack.
7. Clipboard preserved: copy "PREVIOUS" → dictate "hello" → wait 2s → Ctrl+V → "PREVIOUS" returns.
8. Re-press during transcribe: hold F8, release, immediately hold again → overlay shows "Wait — still transcribing".
9. Mic permission denied (Mac): deny → overlay shows guidance to Settings.
10. Hotkey conflict: edit hotkey to one already bound → settings input flashes / shows error (best-effort for v1).
11. Model picker: switch to `tiny`, download, dictate → still works.
12. Empty audio: hold + release without speaking → overlay shows "No speech detected".
13. Autostart: enable, reboot → app launches in tray.
14. Overlay in fullscreen: open a fullscreen YouTube video, push-to-talk → overlay suppressed; paste still works when you switch back.

- [ ] **Step 3: Note any bugs found, file as new tasks under Phase 6**

(Stop iteration only when this checklist passes end-to-end.)

---

### Task 21: Release build + packaging

**Files:**
- Modify: `src-tauri/icons/icon.png`, `src-tauri/tauri.conf.json`
- Create: `README.md`

- [ ] **Step 1: Replace default icon with project icon**

Drop a 1024×1024 PNG at `src-tauri/icons/icon.png`. Generate all required sizes:

```bash
npx tauri icon src-tauri/icons/icon.png
```

This populates `src-tauri/icons/` with all platform-specific icon files Tauri needs.

- [ ] **Step 2: Build release**

Windows:
```bash
npm run tauri build
```
Output: `src-tauri/target/release/bundle/msi/wisper_0.1.0_x64_en-US.msi`.

macOS (on a Mac):
```bash
npm run tauri build
```
Output: `src-tauri/target/release/bundle/dmg/wisper_0.1.0_aarch64.dmg` (or `x86_64`).

- [ ] **Step 3: Install + smoke test the release artifact**

Install the `.msi` / open the `.dmg`. On Mac first run, right-click app → Open to bypass Gatekeeper (unsigned). Verify the full manual checklist again on installed app.

- [ ] **Step 4: Write minimal `README.md`**

```md
# Wisper

Personal push-to-talk dictation app. Tauri + Rust + React. Cloud transcription via Groq Whisper, local fallback via whisper.cpp.

## Setup
1. Install the `.msi` (Windows) or `.dmg` (macOS, right-click → Open the first time — unsigned).
2. On first run, paste your Groq API key (https://console.groq.com).
3. Download the local model (default: small, ~466MB).
4. Hold **F8** to record, release to paste at your cursor.

## Develop
- `npm install`
- `npm run tauri dev`

## Tests
- `cd src-tauri && cargo test`

## Build
- `npm run tauri build`
```

- [ ] **Step 5: Final commit + tag**

```bash
git add .
git commit -m "chore: release build + README + final icons"
git tag v0.1.0
```

---

## Notes for the engineer

- **TDD discipline:** Phases 1-2 are heavily TDD'd. Phase 3+ (Tauri integration, UI) is largely glue — manual verification suffices.
- **Sidecar acquisition (Task 11):** the whisper.cpp release filenames vary across releases. Pick the latest stable; record the exact release tag in the README.
- **Sidecar path resolution (Task 12):** the `sidecar_path()` helper resolves via `BaseDirectory::Resource`. Validate this works in both `tauri dev` (binary lives in `src-tauri/binaries/`) and the bundled MSI/DMG (Tauri copies sidecars into the app's Resources/`_up_` dir). If resolution fails, refactor `LocalTranscriber` to take a `tokio::process::Command` builder produced by `tauri_plugin_shell::ShellExt::sidecar("whisper-cli")` instead of a raw path.
- **Whisper-cli JSON filename (Task 5):** `whisper-cli -oj <wav>` writes alongside the input; current code expects `<wav>.json`. Some builds write `<wav_stem>.json` instead. Verify with one local invocation before relying on the path. If wrong, adjust `local.rs`'s `wav_path.with_extension("wav.json")` accordingly.
- **Mac signing:** out of scope for v1. Users must right-click → Open on first launch. If you later want signing, configure `bundle.macOS.signingIdentity` in `tauri.conf.json`.
- **Hotkey conflicts on Windows:** F8 is generally free. If the user picks a conflicting combo, `tauri-plugin-global-shortcut`'s `register()` returns an error — surface that in settings (v1 just logs it; a polished error toast is a v1.1 follow-up).
- **Logging:** `tracing` writes to `%APPDATA%\wisper\logs\app.log`. Logs include backend choice and errors only — never transcript text or API key.
- **DRY/YAGNI:** if a section in this plan smells over-engineered for your taste, push back before implementing — the spec is the source of truth, this plan is one path.
- **Hotkey live-rebind** (no app restart needed) is a v1.1 polish — for v1, the registered hotkey is whatever was in config at startup.

