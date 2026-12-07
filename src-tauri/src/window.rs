use crate::models::DisplayMetrics;
use tauri::WebviewWindow;

#[cfg(windows)]
fn read_monitor_refresh_rate_hz(device_name: Option<&str>) -> Option<f64> {
    use windows_sys::Win32::Graphics::Gdi::{
        EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
    };

    let wide_name: Option<Vec<u16>> = device_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.encode_utf16().chain(std::iter::once(0)).collect());
    let name_ptr = wide_name
        .as_ref()
        .map(|v| v.as_ptr())
        .unwrap_or(std::ptr::null());

    unsafe {
        let mut mode: DEVMODEW = std::mem::zeroed();
        mode.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(name_ptr, ENUM_CURRENT_SETTINGS, &mut mode) != 0
            && mode.dmDisplayFrequency > 1
        {
            Some(mode.dmDisplayFrequency as f64)
        } else {
            None
        }
    }
}

#[cfg(not(windows))]
fn read_monitor_refresh_rate_hz(_device_name: Option<&str>) -> Option<f64> {
    None
}

/// Reads real-time physical monitor resolution (e.g. 3840x2160 on 4K displays),
/// OS DPI scale factor (e.g. 1.50 for 150%), and active viewport dimensions directly from the OS monitor API.
pub fn read_window_display_metrics(window: &WebviewWindow) -> DisplayMetrics {
    let win_scale = window.scale_factor().unwrap_or(1.0).max(0.5);
    let inner = window
        .inner_size()
        .unwrap_or_else(|_| tauri::PhysicalSize::new(1440, 900));

    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());

    if let Some(mon) = monitor {
        let scale = mon.scale_factor().max(0.5);
        let phys_w = mon.size().width.max(1);
        let phys_h = mon.size().height.max(1);
        let log_w = ((phys_w as f64) / scale).round().max(1.0) as u32;
        let log_h = ((phys_h as f64) / scale).round().max(1.0) as u32;
        let vp_w = ((inner.width as f64) / scale).round().max(1.0) as u32;
        let vp_h = ((inner.height as f64) / scale).round().max(1.0) as u32;
        let monitor_name = mon.name().map(|s| s.to_string());
        let refresh_rate_hz = read_monitor_refresh_rate_hz(monitor_name.as_deref());

        DisplayMetrics {
            physical_width: phys_w,
            physical_height: phys_h,
            logical_width: log_w,
            logical_height: log_h,
            viewport_width: vp_w,
            viewport_height: vp_h,
            scale_factor: scale,
            monitor_name,
            refresh_rate_hz,
        }
    } else {
        let vp_w = ((inner.width as f64) / win_scale).round().max(1.0) as u32;
        let vp_h = ((inner.height as f64) / win_scale).round().max(1.0) as u32;
        DisplayMetrics {
            physical_width: inner.width.max(1920),
            physical_height: inner.height.max(1080),
            logical_width: vp_w,
            logical_height: vp_h,
            viewport_width: vp_w,
            viewport_height: vp_h,
            scale_factor: win_scale,
            monitor_name: None,
            refresh_rate_hz: None,
        }
    }
}

/// Applies native Windows 10/11 DWM Dark/Light immersive titlebar, Windows 11 Mica / Desktop Acrylic
/// system backdrop materials, extends client frame margins cleanly, and locks WebView2 zoom to 1.0.
pub fn apply_native_window_appearance(
    window: &WebviewWindow,
    theme: &str,
    aero_effect: &str,
    _dpi_scale_percent: u32,
) -> Result<(), String> {
    let _ = window.set_zoom(1.0);

    #[cfg(windows)]
    {
        use windows_sys::Win32::Foundation::HWND;
        use windows_sys::Win32::Graphics::Dwm::{
            DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
        };
        use windows_sys::Win32::UI::Controls::MARGINS;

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

            // DWMWA_SYSTEMBACKDROP_TYPE = 38 (Windows 11 22H2+ Build 22621+)
            // 1 = DWMSBT_NONE, 2 = DWMSBT_MAINWINDOW (Mica), 3 = DWMSBT_TRANSIENTWINDOW (Desktop Acrylic), 4 = DWMSBT_TABBEDWINDOW (Mica Alt)
            let backdrop_type: i32 = match aero_effect {
                "off" => 1,
                "subtle" => 2,
                "mica" => 4,
                "acrylic" => 3,
                _ => 2,
            };
            let legacy_mica: i32 = if aero_effect == "off" { 0 } else { 1 };
            let margins = if aero_effect == "off" {
                MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 0,
                    cyBottomHeight: 0,
                }
            } else {
                MARGINS {
                    cxLeftWidth: -1,
                    cxRightWidth: -1,
                    cyTopHeight: -1,
                    cyBottomHeight: -1,
                }
            };

            unsafe {
                let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    38,
                    &backdrop_type as *const i32 as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
                // Fallback DWMWA_MICA_EFFECT = 1029 for Windows 11 21H2 (Build 22000)
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    1029,
                    &legacy_mica as *const i32 as *const _,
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
