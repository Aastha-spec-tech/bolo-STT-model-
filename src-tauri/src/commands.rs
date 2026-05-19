use crate::audio::Recorder;
use crate::config::Config;
use crate::state::AppState;
use tauri::{AppHandle, Emitter, Manager, State};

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

use tauri_plugin_autostart::ManagerExt;

#[tauri::command]
pub fn set_autostart(app: AppHandle, enable: bool) -> Result<(), String> {
    let mgr = app.autolaunch();
    if enable { mgr.enable().map_err(|e| e.to_string())?; }
    else { mgr.disable().map_err(|e| e.to_string())?; }
    Ok(())
}

#[tauri::command]
pub fn cancel_recording(app: AppHandle) -> Result<(), String> {
    let state = app.state::<crate::state::AppState>();
    {
        let mut phase = state.phase.lock();
        if *phase == crate::state::Phase::Idle { return Ok(()); }
        *phase = crate::state::Phase::Idle;
    }
    state.recorder.cancel();
    let _ = app.emit("overlay:hide", ());
    Ok(())
}
