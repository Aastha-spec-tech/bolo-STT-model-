use anyhow::Result;
use tauri::{AppHandle, Manager, WebviewWindow};

#[cfg(target_os = "windows")]
fn foreground_is_fullscreen() -> bool {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowRect};
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0 == std::ptr::null_mut() { return false; }
        let mut wr = RECT::default();
        if GetWindowRect(hwnd, &mut wr).is_err() { return false; }
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(mon, &mut mi).as_bool() { return false; }
        wr.left <= mi.rcMonitor.left
            && wr.top <= mi.rcMonitor.top
            && wr.right >= mi.rcMonitor.right
            && wr.bottom >= mi.rcMonitor.bottom
    }
}

#[cfg(not(target_os = "windows"))]
fn foreground_is_fullscreen() -> bool { false }

pub fn show(app: &AppHandle) -> Result<()> {
    if foreground_is_fullscreen() {
        tracing::debug!("foreground is fullscreen; suppressing overlay");
        return Ok(());
    }
    if let Some(w) = app.get_webview_window("overlay") {
        position_bottom_center(&w)?;
        w.show()?;
        w.set_always_on_top(true)?;
    }
    Ok(())
}

pub fn hide(app: &AppHandle) -> Result<()> {
    if let Some(w) = app.get_webview_window("overlay") { w.hide()?; }
    Ok(())
}

fn position_bottom_center(w: &WebviewWindow) -> Result<()> {
    let monitors = w.available_monitors()?;
    if let Some(m) = monitors.into_iter().next() {
        let sz = w.outer_size()?;
        let mpos = m.position();
        let msize = m.size();
        let x = mpos.x + ((msize.width as i32 - sz.width as i32) / 2);
        let y = mpos.y + msize.height as i32 - sz.height as i32 - 80;
        w.set_position(tauri::PhysicalPosition::new(x, y))?;
    }
    Ok(())
}
