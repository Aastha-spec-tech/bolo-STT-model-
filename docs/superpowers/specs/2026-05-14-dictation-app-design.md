# Wisper — Personal Dictation App Design

**Date:** 2026-05-14
**Owner:** arhantbhalerao1@gmail.com
**Status:** Design approved, ready for implementation plan

## 1. Purpose

A personal, locally-installable push-to-talk dictation app for Windows and macOS. Hold a hotkey, speak, release — transcribed text is auto-pasted at the cursor in whatever app is focused. Uses Groq's hosted Whisper for fast cloud transcription by default and falls back to a local whisper.cpp build when offline or on error. Built with Tauri so it ships as a single small native app per platform.

## 2. Goals / Non-Goals

### Goals
- One global push-to-talk hotkey: hold → record, release → paste transcript at cursor.
- Default backend: Groq cloud Whisper (`whisper-large-v3`).
- Automatic fallback to local Whisper (whisper.cpp sidecar, `ggml-small.bin` multilingual model) when Groq is unreachable or errors.
- Light cleanup + optional Groq LLM polish + user-defined custom replacements before paste.
- Minimal settings window for hotkey, mic, models, API key, replacements, autostart.
- Recording overlay + start/stop sound cues.
- Runs on Windows 10+ and macOS 12+ (Apple Silicon + Intel).

### Non-Goals (YAGNI)
- Code signing / notarization for public distribution.
- Update channel / auto-updates.
- Transcript history, search, or editing UI.
- Streaming / partial transcription.
- Voice commands ("new line", "delete that").
- Multiple user profiles.
- Telemetry or analytics.
- Cross-platform installer beyond `.msi` + unsigned `.dmg`.

## 3. User Flow

### 3.1 Steady-state usage
1. App lives in tray. User focuses any text field in any app.
2. User holds **F8** (default; configurable). Right Alt avoided because it doubles as AltGr on many international keyboard layouts.
3. Small always-on-top overlay appears: `● Recording 00:00`. Start beep plays.
4. User speaks. Timer increments.
5. User releases F8. Stop beep plays. Overlay: `⋯ Transcribing (Groq)`.
6. Groq returns text → cleanup → custom replacements → optional LLM polish → save current clipboard → write transcript to clipboard → simulate `Ctrl/Cmd+V` → restore previous clipboard after 1.5s.
7. Overlay flashes `✓ Pasted` then hides.

### 3.2 First run
1. App opens settings window automatically.
2. User pastes Groq API key into field → written to `.env` in app data dir.
3. User clicks "Download local model (small, ~466MB)" → downloads from huggingface.co/ggerganov/whisper.cpp → progress bar.
4. User accepts mic permission prompt (Mac on first record).
5. App registers default hotkey, lives in tray.

### 3.3 Cancel
- Press `Esc` while overlay visible → abort recording or in-flight transcription, hide overlay, no paste.

## 4. Architecture

```
┌─────────────────────────────────────────────────────────┐
│ Tauri App (single process)                              │
│                                                         │
│  ┌──────────────────┐    ┌─────────────────────────┐    │
│  │ Rust Backend     │    │ React Webview           │    │
│  │ (src-tauri)      │◄──►│ (Settings + Overlay)    │    │
│  │                  │ IPC│                         │    │
│  │ • Hotkey listen  │    │ • Settings window       │    │
│  │ • cpal recorder  │    │ • Recording overlay     │    │
│  │ • Sidecar spawn  │    │   (separate window)     │    │
│  │ • Groq HTTP      │    └─────────────────────────┘    │
│  │ • Paste sim      │                                   │
│  │ • Tray icon      │                                   │
│  └────────┬─────────┘                                   │
│           │                                             │
│           ├─► whisper-cli sidecar (per-platform binary) │
│           ├─► HTTPS → api.groq.com (audio transcribe)   │
│           ├─► HTTPS → api.groq.com (chat completions)   │
│           └─► OS paste (enigo crate)                    │
└─────────────────────────────────────────────────────────┘

Config: %APPDATA%\wisper\.env  +  config.json   (Mac: ~/Library/Application Support/wisper/)
Models: %APPDATA%\wisper\models\ggml-small.bin
Logs:   %APPDATA%\wisper\logs\app.log           (rolling, 1MB cap)
Temp:   %TEMP%\wisper\rec-<uuid>.wav            (deleted after pipeline)
```

### 4.1 Stack
- **Tauri 2.x** — webview shell, plugin ecosystem.
- **Rust crates:**
  - `cpal` — cross-platform audio capture.
  - `tauri-plugin-global-shortcut` — global hotkey registration.
  - `tauri-plugin-autostart` — launch-on-login toggle.
  - `enigo` — synthesized keyboard input for paste.
  - `arboard` — clipboard read/write.
  - `reqwest` (with `multipart`) — HTTPS to Groq.
  - `hound` — WAV file write.
  - `rubato` — sample-rate conversion to 16kHz mono.
  - `rodio` — beep playback.
  - `dotenvy` — `.env` load/save.
  - `serde` / `serde_json` — config + IPC payloads.
  - `tokio` — async runtime.
  - `tracing` + `tracing-appender` — logging.
- **Sidecar:** prebuilt `whisper-cli` from official whisper.cpp releases, one binary per target triple, shipped via Tauri's `externalBin` mechanism.
- **Frontend:** React 18 + Vite + Tailwind CSS. Two webview windows (settings + overlay).

### 4.2 Default models
- **Cloud (Groq):** `whisper-large-v3` for transcription. `llama-3.3-70b-versatile` for optional LLM polish.
- **Local:** `ggml-small.bin` (multilingual, auto language detection, ~466MB) is the default. Settings model picker offers `tiny` (~75MB), `base` (~142MB), `small` (~466MB, default), `medium` (~1.5GB). Selection triggers lazy download; switching is instant once cached.

## 5. Components

### 5.1 Rust modules (`src-tauri/src/`)

| Module | Responsibility |
|---|---|
| `main.rs` | Tauri builder, plugin init, windows + tray setup |
| `config.rs` | Load/save `config.json`, `.env` read/write for Groq key |
| `hotkey.rs` | Register global shortcut; emit `record:start`/`record:stop` |
| `audio.rs` | cpal stream, sample buffer, resample to 16kHz mono, write WAV |
| `transcribe/mod.rs` | `trait Transcriber { async fn run(&self, wav: &Path) -> Result<String> }` |
| `transcribe/groq.rs` | Multipart POST to `api.groq.com/openai/v1/audio/transcriptions` |
| `transcribe/local.rs` | Spawn sidecar `whisper-cli -m <model> -f <wav> -oj -l auto`, parse JSON |
| `pipeline.rs` | Try Groq → on Err fall back to local → run postprocess → paste |
| `postprocess.rs` | Trim, strip artifacts, apply replacements, optional LLM polish |
| `paste.rs` | Save prior clipboard → `arboard` write transcript → `enigo` Ctrl/Cmd+V → restore prior clipboard after 1.5s (preserves user's clipboard contents). Per-call task; cancelled if new paste begins |
| `overlay.rs` | Show/hide overlay window, push state updates. Detects exclusive-fullscreen foreground window and suppresses overlay (sound + paste still work) |
| `sound.rs` | Play embedded start/stop WAVs via rodio |
| `tray.rs` | System tray icon + context menu |

### 5.2 Frontend windows (`src/`)

| Window | Size / chrome | Purpose |
|---|---|---|
| Settings | 600×500, normal | Hotkey rebind, mic picker, local model picker (tiny / base / small / medium with file size shown, lazy-download on selection), backend default, Groq API key field (status: set / not set), custom replacements editor (key→value table), LLM polish toggle + system prompt, autostart toggle, **usage counter** (today's transcription calls + total audio seconds, click to reset) |
| Overlay | 200×60, frameless, transparent, always-on-top, non-focusable | States: hidden / `● Recording mm:ss` / `⋯ Transcribing (<backend>)` / `✓ Pasted` / error toast |

### 5.3 IPC events
- `record:start` — backend → frontend overlay (open)
- `record:stop` — frontend hotkey UI hint
- `record:cancel` — frontend (Esc) → backend
- `state:change` — backend → overlay, payload `{phase, elapsed_ms, backend}`
- `config:updated` — frontend settings → backend (reload)
- `model:download:progress` — backend → settings, payload `{bytes, total}`

## 6. Data Flow

### 6.1 Happy path (Groq)
1. Hotkey down → `hotkey.rs` emits `record:start`.
2. `audio.rs` opens cpal stream; PCM samples buffer to `Vec<f32>`. Overlay shows recording state (suppressed if foreground app is exclusive-fullscreen); start beep plays.
3. Hotkey up → stream closes. Buffer resampled to 16kHz mono → written to `%TEMP%\wisper\rec-<uuid>.wav`. Stop beep plays. Overlay → "Transcribing (Groq)". Increment usage counter (calls + audio seconds).
4. `pipeline.rs` calls `transcribe/groq.rs` (8s timeout). Returns `String`.
5. `postprocess.rs`:
   - Trim whitespace, strip `[BLANK_AUDIO]`, `(silence)`, etc.
   - Apply user replacement map (find → replace, case-sensitive).
   - If `llm_polish` enabled: chat completion with user-configured system prompt, 4s timeout, max 1.5× input length. On error, skip polish.
6. `paste.rs`:
   a. Read current clipboard via `arboard` and stash in memory.
   b. Write transcript to clipboard.
   c. `enigo` types Ctrl+V (Cmd+V on macOS).
   d. Spawn 1.5s delayed task: restore stashed clipboard contents. Task cancelled if another paste begins before delay elapses.
7. Overlay flashes "Pasted", hides after 500ms. Temp WAV deleted.

### 6.2 Fallback path (Groq fails)
- Any of: no API key, HTTP error, network error, timeout, 401/403/429 → catch in `pipeline.rs`.
- Overlay updates: "Transcribing (local fallback)".
- `transcribe/local.rs` spawns sidecar with model path + WAV. Reads JSON from stdout. 60s hard kill cap.
- Continue from step 5 above.

### 6.3 Cancel
- Esc → frontend emits `record:cancel` → backend drops audio buffer or aborts in-flight `reqwest` / kills sidecar → overlay hides → no paste.

### 6.4 First-run
1. App start → check `models/ggml-small.bin`.
2. If missing → open settings window with download CTA.
3. Click → stream from `huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-small.bin` → progress events → save → verify size.
4. Prompt for Groq key. Write to `.env` (`GROQ_API_KEY=...`).

## 7. Error Handling

| Failure | Behavior |
|---|---|
| No Groq API key in `.env` | Skip Groq, use local. Overlay: "Transcribing (local)" |
| Groq 401/403 | Treat as missing key. Toast: "Groq auth failed → local". Log |
| Groq network / 8s timeout | Silent fallback to local |
| Groq 429 | Fallback to local. Toast: "Groq rate limited" |
| Local model file missing | Overlay error "Model not downloaded"; open settings. No paste |
| Sidecar non-zero exit | Capture stderr, log, overlay error "Local transcribe failed" |
| Sidecar exceeds 60s | Kill process. Overlay error. No paste |
| Mic perm denied (Mac) | Surface OS dialog on first record. If denied, overlay: "Mic blocked — System Settings > Privacy > Microphone" |
| Hotkey conflict | `register()` returns Err → settings field shown red, "Conflict — pick another" |
| Recording < 300ms | Discard. Overlay: "Too short" |
| Recording > 5min | Hard cap, transcribe what was captured. Overlay warns |
| Empty transcript | Don't paste. Overlay: "No speech detected" |
| Paste fails (no focused field / Mac accessibility off) | Keep text in clipboard, skip clipboard restore. Overlay: "Copied — paste manually". Log |
| Clipboard read for stash fails | Skip save/restore; paste anyway (transcript still works, user's prior clipboard lost). Log warning |
| LLM polish error / 4s timeout | Use cleaned-but-unpolished text. Don't block paste |
| Corrupt config | Rename to `config.json.bak`, load defaults, log warning |
| Hotkey re-press during transcribe/paste | Ignore `record:start`. Overlay shows visible toast: "Wait — still transcribing". No queueing (avoids pasting into wrong focused window) |
| Foreground window is exclusive-fullscreen | Suppress overlay window (some apps/games minimize on overlay). Recording, transcribe, and paste still run normally |
| App quits mid-record | Drop buffer. Orphan WAV cleanup on next start |

### 7.1 Logging
- `tracing` to rolling file `%APPDATA%\wisper\logs\app.log`, 1MB cap.
- Logs: state transitions, errors, backend chosen.
- **Never logs:** transcript text, Groq API key, audio data.

### 7.2 Security / safety
- Groq key stored in plaintext `.env` in app data dir (user accepted tradeoff for personal use).
- Sidecar binary SHA256 verified against value embedded in app at first launch; refuse to run on mismatch.
- HTTPS only for Groq endpoints. `reqwest` with default cert verification.
- No outbound HTTP except Groq endpoints and model download from huggingface.co.

## 8. Settings Schema

`config.json`:
```json
{
  "hotkey": "F8",
  "mic_device_name": null,
  "default_backend": "groq",
  "local_model_path": "models/ggml-small.bin",
  "language": "auto",
  "autostart": false,
  "play_beeps": true,
  "preserve_clipboard": true,
  "clipboard_restore_delay_ms": 1500,
  "llm_polish": {
    "enabled": false,
    "model": "llama-3.3-70b-versatile",
    "system_prompt": "Fix punctuation, capitalization, and obvious grammar. Preserve meaning and wording. Output only the corrected text."
  },
  "replacements": [
    {"find": "newline", "replace": "\n"},
    {"find": "period.", "replace": "."}
  ],
  "min_record_ms": 300,
  "max_record_ms": 300000,
  "usage": {
    "calls_today": 0,
    "audio_seconds_today": 0,
    "calls_total": 0,
    "audio_seconds_total": 0,
    "day_anchor": "2026-05-14"
  }
}
```

`usage` resets `*_today` fields whenever `day_anchor` differs from current local date. Shown in settings header. No remote billing API call — local estimate only.

`.env`:
```
GROQ_API_KEY=gsk_xxxxxxxxxxxx
```

## 9. Project Layout

```
D:\wisper\
├── src-tauri\
│   ├── Cargo.toml
│   ├── tauri.conf.json
│   ├── icons\
│   ├── binaries\
│   │   ├── whisper-cli-x86_64-pc-windows-msvc.exe
│   │   ├── whisper-cli-aarch64-apple-darwin
│   │   └── whisper-cli-x86_64-apple-darwin
│   ├── resources\
│   │   ├── beep-start.wav
│   │   └── beep-stop.wav
│   └── src\
│       ├── main.rs
│       ├── config.rs
│       ├── hotkey.rs
│       ├── audio.rs
│       ├── transcribe\
│       │   ├── mod.rs
│       │   ├── groq.rs
│       │   └── local.rs
│       ├── pipeline.rs
│       ├── postprocess.rs
│       ├── paste.rs
│       ├── overlay.rs
│       ├── sound.rs
│       └── tray.rs
├── src\
│   ├── main.tsx
│   ├── windows\
│   │   ├── settings\
│   │   │   ├── App.tsx
│   │   │   └── sections\
│   │   │       ├── HotkeySection.tsx
│   │   │       ├── BackendSection.tsx
│   │   │       ├── ModelSection.tsx
│   │   │       ├── ReplacementsSection.tsx
│   │   │       ├── PolishSection.tsx
│   │   │       └── GeneralSection.tsx
│   │   └── overlay\
│   │       └── App.tsx
│   ├── lib\ipc.ts
│   └── styles.css
├── package.json
├── vite.config.ts
├── tailwind.config.js
├── docs\superpowers\specs\2026-05-14-dictation-app-design.md
└── README.md
```

## 10. Testing Strategy

| Layer | Tests |
|---|---|
| Rust unit | `postprocess.rs` (replacement map, whitespace, blank-audio filter); `config.rs` (load/save round-trip, corrupt-file fallback) |
| Rust integration | `pipeline.rs` with mocked `Transcriber` — assert fallback fires on Groq error, polish skipped on failure. Uses `wiremock` for Groq HTTP |
| Audio | `audio.rs` resampler: feed known WAV, assert sample rate + length |
| Sidecar smoke | Invoke real sidecar with shipped 1s sample WAV, assert non-empty output. Marked `#[ignore]` so CI/dev can skip if binary absent |
| Manual checklist | First-run download → hotkey register → push-to-talk → Groq path → network-off fallback → paste into Notepad/TextEdit → autostart toggle → hotkey conflict UX → mic permission denied UX → clipboard preserved across paste (copy something, dictate, verify original returns) → re-press hotkey during transcribe shows "still transcribing" toast → overlay behavior in exclusive-fullscreen window (game / video) → model picker download + switch |

No frontend unit tests for v1 — settings UI is simple enough that manual click-through is sufficient.

## 11. Build / Dev

- `npm run tauri dev` — local development with frontend hot reload.
- `npm run tauri build` — produces `.msi` (Win) and unsigned `.dmg` (Mac).
- No CI for v1; local builds only.
- Mac unsigned `.dmg`: first launch requires right-click → Open.

## 12. Open Questions / Deferred

- Sample of LLM polish system prompt may need tuning after live use; ship a sensible default, iterate.
- Exact sidecar acceleration flavor per platform (Metal on Mac, Vulkan vs CPU on Win) — pick the official prebuilt that matches each target at implementation time; document in README.
