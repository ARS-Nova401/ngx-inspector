use tauri::WebviewWindow;

/// Applies native Windows 11 DWM Dark/Light titlebar, Mica/Acrylic backdrop attribute,
/// and crisp WebView2 High-DPI zoom scaling.
pub fn apply_native_window_appearance(
    window: &WebviewWindow,
    theme: &str,
    aero_effect: &str,
    dpi_scale_percent: u32,
) -> Result<(), String> {
    let clamped_zoom = ((dpi_scale_percent as f64) / 100.0).clamp(0.85, 2.0);
    let _ = window.set_zoom(clamped_zoom);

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

            // DWMWA_SYSTEMBACKDROP_TYPE = 38 (Windows 11 22H2+):
            // 1 = None, 2 = Mica, 3 = Acrylic, 4 = Tabbed Mica
            let backdrop: i32 = match aero_effect {
                "mica" => 2,
                "acrylic" => 3,
                "subtle" => 4,
                _ => 1,
            };
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    38,
                    &backdrop as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }

    #[cfg(not(windows))]
    {
        let _ = (theme, aero_effect);
    }

    Ok(())
}
