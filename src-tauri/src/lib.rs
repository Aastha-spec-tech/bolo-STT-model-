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
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let data_dir = paths::data_dir().expect("data dir");
    std::fs::create_dir_all(&data_dir).ok();

    // Logging.
    let log_dir = paths::logs_dir().expect("log dir");
    std::fs::create_dir_all(&log_dir).ok();
    let appender = tracing_appender::rolling::never(&log_dir, "app.log");
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::new("info,bolo_lib=debug"))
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
            commands::download_model,
            commands::model_exists,
            commands::set_autostart,
            commands::cancel_recording,
        ])
        .setup(|app| {
            // Orphan WAV cleanup: remove temp WAVs older than 1 hour from a previous session.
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

            let handle = app.handle().clone();
            let hk = handle.state::<AppState>().config.lock().hotkey.clone();
            if let Err(e) = hotkey::register(&handle, &hk) {
                tracing::error!("hotkey register failed: {e}");
            }
            if let Err(e) = tray::install(&handle) {
                tracing::error!("tray failed: {e}");
            }
            if let Some(w) = handle.get_webview_window("settings") {
                let _ = w.show();
                let _ = w.set_focus();
            }
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
