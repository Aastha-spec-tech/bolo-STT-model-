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

    // Also bind Escape to cancel any in-progress recording.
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

    Ok(())
}

pub fn parse_hotkey(s: &str) -> Result<Shortcut> {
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

    if (secs * 1000.0) as u64 >= cfg.max_record_ms {
        let _ = app.emit("overlay:toast", "Max length reached");
    }

    if (secs * 1000.0) as u64 <= cfg.min_record_ms {
        let _ = app.emit("overlay:toast", "Too short");
        let _ = std::fs::remove_file(&wav_path);
        *state.phase.lock() = Phase::Idle;
        let _ = app.emit("overlay:hide", ());
        return;
    }

    let _ = app.emit("state:change", serde_json::json!({ "phase": "transcribing", "backend": "groq" }));

    let groq_key = state.groq_api_key.lock().clone();
    let models_root = crate::paths::models_dir().unwrap_or_else(|_| PathBuf::from("."));
    let model_filename = std::path::Path::new(&cfg.local_model_path)
        .file_name()
        .map(|f| f.to_owned())
        .unwrap_or_else(|| std::ffi::OsString::from("ggml-small.bin"));
    let model_path = models_root.join(&model_filename);

    let primary: Arc<dyn crate::transcribe::Transcriber> = if let Some(k) = groq_key.clone() {
        Arc::new(GroqTranscriber::new(k))
    } else {
        Arc::new(LocalTranscriber {
            model_path: model_path.clone(),
            sidecar_cmd: sidecar_path(app),
            threads: 4,
        })
    };
    let fallback: Option<Arc<dyn crate::transcribe::Transcriber>> = if groq_key.is_some() {
        Some(Arc::new(LocalTranscriber {
            model_path: model_path.clone(),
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
            {
                let mut c = state.config.lock();
                c.record_usage(secs as u64);
                let _ = c.save(&crate::paths::config_path().unwrap_or_else(|_| PathBuf::from("config.json")));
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
