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
