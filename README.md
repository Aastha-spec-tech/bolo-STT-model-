# Wisper

Personal push-to-talk dictation app. Tauri 2 + Rust + React. Cloud transcription via Groq Whisper with automatic fallback to local whisper.cpp.

## Features

- Global push-to-talk hotkey (default **F8**, configurable)
- Auto-paste at cursor in any focused app
- Groq cloud transcription (`whisper-large-v3`) — fast and accurate
- Offline fallback via bundled whisper.cpp sidecar
- Optional Groq LLM polish for punctuation/grammar cleanup
- Custom find/replace rules
- Multi-language auto-detect
- Recording overlay + start/stop beeps
- Tray icon with Open Settings / Quit
- Launch-at-login toggle
- Clipboard contents preserved across paste
- Local-only — no telemetry, no transcripts ever logged

## Setup

1. Install the `.msi` (Windows) or `.dmg` (macOS, right-click → Open the first time — unsigned)
2. On first launch, settings opens automatically:
   - Paste your Groq API key from https://console.groq.com
   - Download the local model (default: small, ~466MB)
3. Hold **F8** anywhere to record. Release to paste at your cursor.

## Configuration

Config and runtime files live in:
- **Windows**: `%APPDATA%\wisper\`
- **macOS**: `~/Library/Application Support/wisper/`

Files:
- `config.json` — settings (also editable from the in-app UI)
- `.env` — `GROQ_API_KEY=...`
- `models/` — downloaded whisper.cpp models
- `logs/app.log` — rolling log (no transcript text, no API key)

## Develop

```bash
npm install
npm run tauri dev
```

## Tests

```bash
cd src-tauri
cargo test --lib
```

20 unit tests covering config, postprocess, transcribe (with wiremock), pipeline orchestration, and the audio resampler.

## Build

```bash
npm run tauri build
```

Outputs:
- Windows: `src-tauri/target/release/bundle/msi/wisper_0.1.0_x64_en-US.msi`
- macOS: `src-tauri/target/release/bundle/dmg/wisper_0.1.0_<arch>.dmg`

### macOS sidecar

The whisper.cpp `v1.8.4` release does not ship a Mac CLI binary. On macOS you must compile `whisper-cli` from source and place it at:
- `src-tauri/binaries/whisper-cli-aarch64-apple-darwin` (Apple Silicon)
- `src-tauri/binaries/whisper-cli-x86_64-apple-darwin` (Intel)

Build steps (on a Mac):
```bash
git clone https://github.com/ggerganov/whisper.cpp
cd whisper.cpp
make
cp whisper-cli /path/to/wisper/src-tauri/binaries/whisper-cli-aarch64-apple-darwin
chmod +x /path/to/wisper/src-tauri/binaries/whisper-cli-aarch64-apple-darwin
```

### Windows sidecar

The Windows binary is already bundled in `src-tauri/binaries/`. The release also ships `ggml.dll`, `ggml-base.dll`, `ggml-cpu.dll`, and `whisper.dll` — these are required at runtime alongside `whisper-cli.exe`.

## Architecture

- **Frontend**: React 19 + Vite + Tailwind, two windows (settings + overlay) sharing one `index.html` via `?window=` query param.
- **Backend (Rust)**: cpal mic capture → 16kHz mono WAV → Groq HTTPS or whisper-cli sidecar → cleanup + optional LLM polish + custom replacements → clipboard write → simulated Ctrl/Cmd+V → restore previous clipboard after 1.5s.
- **State**: `AppState` shared via `Arc<Mutex<…>>`, phases are `Idle | Recording | Transcribing | Pasting`.
- **Logging**: `tracing` to rolling file; transcripts and API key are never logged.

## License

Personal use; no license terms.
