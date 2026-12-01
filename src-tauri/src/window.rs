use tauri::WebviewWindow;

/// Applies native Windows 10/11 DWM Dark/Light immersive titlebar and locks WebView2 zoom to 1.0
/// so CSS High-DPI root font scaling + OS PerMonitorV2 render identically to the web UI without double-scaling.
pub fn apply_native_window_appearance(
    window: &WebviewWindow,
    theme: &str,
    _aero_effect: &str,
    _dpi_scale_percent: u32,
) -> Result<(), String> {
    let _ = window.set_zoom(1.0);

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute;

        if let Ok(hwnd_raw) = window.hwnd() {
            let hwnd = hwnd_raw.0 as HWND;
            let dark_mode: i32 = if theme == "dark" { 1 } else { 0 };
            // DWMWA_USE_IMMERSIVE_DARK_MODE = 20 (Windows 10 20H1+ & Windows 11)
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    20,
                    &dark_mode as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = theme;
    }

    Ok(())
}
