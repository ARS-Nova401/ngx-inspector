use crate::models::{GpuAdapterSummary, LiveGpuTelemetry};
use std::path::PathBuf;
use std::process::Command;
use std::sync::OnceLock;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

static NVIDIA_SMI_BIN: OnceLock<Option<PathBuf>> = OnceLock::new();

pub fn classify_rtx_series(gpu_name: &str) -> String {
    let lower = gpu_name.to_lowercase();
    if lower.contains("rtx 50")
        || lower.contains("5090")
        || lower.contains("5080")
        || lower.contains("5070")
        || lower.contains("5060")
        || lower.contains("blackwell")
    {
        "rtx_50_series".to_string()
    } else if lower.contains("rtx 40")
        || lower.contains("4090")
        || lower.contains("4080")
        || lower.contains("4070")
        || lower.contains("4060")
        || lower.contains("ada")
    {
        "rtx_40_series".to_string()
    } else if lower.contains("rtx 30")
        || lower.contains("3090")
        || lower.contains("3080")
        || lower.contains("3070")
        || lower.contains("3060")
        || lower.contains("3050")
        || lower.contains("ampere")
    {
        "rtx_30_series".to_string()
    } else if lower.contains("rtx 20")
        || lower.contains("2080")
        || lower.contains("2070")
        || lower.contains("2060")
        || lower.contains("turing")
    {
        "rtx_20_series".to_string()
    } else {
        "legacy_gpu".to_string()
    }
}

#[cfg(windows)]
mod nvml {
    use super::*;
    use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

    const NVML_SUCCESS: i32 = 0;
    const NVML_CLOCK_GRAPHICS: u32 = 0;
    const NVML_CLOCK_MEM: u32 = 2;
    const NVML_TEMPERATURE_GPU: u32 = 0;

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct NvmlMemory {
        total: u64,
        free: u64,
        used: u64,
    }

    #[repr(C)]
    #[derive(Default, Clone, Copy)]
    struct NvmlUtilization {
        gpu: u32,
        memory: u32,
    }

    type InitFn = unsafe extern "C" fn() -> i32;
    type GetCountFn = unsafe extern "C" fn(*mut u32) -> i32;
    type GetHandleFn = unsafe extern "C" fn(u32, *mut usize) -> i32;
    type GetNameFn = unsafe extern "C" fn(usize, *mut u8, u32) -> i32;
    type GetDriverFn = unsafe extern "C" fn(*mut u8, u32) -> i32;
    type GetClockFn = unsafe extern "C" fn(usize, u32, *mut u32) -> i32;
    type GetTempFn = unsafe extern "C" fn(usize, u32, *mut u32) -> i32;
    type GetMemFn = unsafe extern "C" fn(usize, *mut NvmlMemory) -> i32;
    type GetUtilFn = unsafe extern "C" fn(usize, *mut NvmlUtilization) -> i32;
    type GetU32Fn = unsafe extern "C" fn(usize, *mut u32) -> i32;
    type GetI32Fn = unsafe extern "C" fn(usize, *mut i32) -> i32;

    struct NvmlApi {
        get_count: GetCountFn,
        get_handle: GetHandleFn,
        get_name: GetNameFn,
        get_driver: GetDriverFn,
        get_clock: GetClockFn,
        get_temp: GetTempFn,
        get_mem: GetMemFn,
        get_util: GetUtilFn,
        get_power: GetU32Fn,
        get_power_limit: Option<GetU32Fn>,
        get_fan: GetU32Fn,
        get_pstate: Option<GetI32Fn>,
    }

    unsafe impl Send for NvmlApi {}
    unsafe impl Sync for NvmlApi {}

    static NVML_API: OnceLock<Option<NvmlApi>> = OnceLock::new();

    fn get_nvml() -> Option<&'static NvmlApi> {
        NVML_API
            .get_or_init(|| unsafe {
                let candidates = [
                    "nvml.dll",
                    r"C:\Windows\System32\nvml.dll",
                    r"C:\Program Files\NVIDIA Corporation\NVSMI\nvml.dll",
                ];
                let mut hmod = std::ptr::null_mut();
                for cand in candidates {
                    let w: Vec<u16> = cand.encode_utf16().chain([0]).collect();
                    let h = LoadLibraryW(w.as_ptr());
                    if !h.is_null() {
                        hmod = h;
                        break;
                    }
                }
                if hmod.is_null() {
                    return None;
                }

                let init_sym = GetProcAddress(hmod, b"nvmlInit_v2\0".as_ptr())
                    .or_else(|| GetProcAddress(hmod, b"nvmlInit\0".as_ptr()))?;
                let init: InitFn = std::mem::transmute(init_sym);
                if init() != NVML_SUCCESS {
                    return None;
                }

                let get_count: GetCountFn = std::mem::transmute(
                    GetProcAddress(hmod, b"nvmlDeviceGetCount_v2\0".as_ptr())
                        .or_else(|| GetProcAddress(hmod, b"nvmlDeviceGetCount\0".as_ptr()))?,
                );
                let get_handle: GetHandleFn = std::mem::transmute(
                    GetProcAddress(hmod, b"nvmlDeviceGetHandleByIndex_v2\0".as_ptr())
                        .or_else(|| GetProcAddress(hmod, b"nvmlDeviceGetHandleByIndex\0".as_ptr()))?,
                );
                let get_name: GetNameFn =
                    std::mem::transmute(GetProcAddress(hmod, b"nvmlDeviceGetName\0".as_ptr())?);
                let get_driver: GetDriverFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    b"nvmlSystemGetDriverVersion\0".as_ptr(),
                )?);
                let get_clock: GetClockFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    b"nvmlDeviceGetClockInfo\0".as_ptr(),
                )?);
                let get_temp: GetTempFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    b"nvmlDeviceGetTemperature\0".as_ptr(),
                )?);
                let get_mem: GetMemFn = std::mem::transmute(
                    GetProcAddress(hmod, b"nvmlDeviceGetMemoryInfo\0".as_ptr())?,
                );
                let get_util: GetUtilFn = std::mem::transmute(GetProcAddress(
                    hmod,
                    b"nvmlDeviceGetUtilizationRates\0".as_ptr(),
                )?);
                let get_power: GetU32Fn = std::mem::transmute(GetProcAddress(
                    hmod,
                    b"nvmlDeviceGetPowerUsage\0".as_ptr(),
                )?);
                let get_power_limit =
                    GetProcAddress(hmod, b"nvmlDeviceGetEnforcedPowerLimit\0".as_ptr())
                        .map(|p| std::mem::transmute(p));
                let get_fan: GetU32Fn = std::mem::transmute(
                    GetProcAddress(hmod, b"nvmlDeviceGetFanSpeed\0".as_ptr())?,
                );
                let get_pstate =
                    GetProcAddress(hmod, b"nvmlDeviceGetPerformanceState\0".as_ptr())
                        .map(|p| std::mem::transmute(p));

                Some(NvmlApi {
                    get_count,
                    get_handle,
                    get_name,
                    get_driver,
                    get_clock,
                    get_temp,
                    get_mem,
                    get_util,
                    get_power,
                    get_power_limit,
                    get_fan,
                    get_pstate,
                })
            })
            .as_ref()
    }

    fn read_cstr(buf: &[u8]) -> String {
        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        String::from_utf8_lossy(&buf[..end]).trim().to_string()
    }

    pub fn list_gpus() -> Option<Vec<GpuAdapterSummary>> {
        let api = get_nvml()?;
        let mut count = 0u32;
        if unsafe { (api.get_count)(&mut count) } != NVML_SUCCESS || count == 0 {
            return None;
        }
        let mut drv_buf = [0u8; 80];
        let driver_version = if unsafe { (api.get_driver)(drv_buf.as_mut_ptr(), 80) } == NVML_SUCCESS {
            read_cstr(&drv_buf)
        } else {
            "Unknown".to_string()
        };

        let mut list = Vec::with_capacity(count as usize);
        for idx in 0..count {
            let mut dev = 0usize;
            if unsafe { (api.get_handle)(idx, &mut dev) } != NVML_SUCCESS || dev == 0 {
                continue;
            }
            let mut name_buf = [0u8; 96];
            let name = if unsafe { (api.get_name)(dev, name_buf.as_mut_ptr(), 96) } == NVML_SUCCESS {
                read_cstr(&name_buf)
            } else {
                format!("NVIDIA GPU #{idx}")
            };
            let mut mem = NvmlMemory::default();
            let vram_total_gb = if unsafe { (api.get_mem)(dev, &mut mem) } == NVML_SUCCESS {
                let gb = (mem.total as f64) / (1024.0 * 1024.0 * 1024.0);
                (gb * 10.0).round() / 10.0
            } else {
                0.0
            };
            list.push(GpuAdapterSummary {
                index: idx,
                series_id: classify_rtx_series(&name),
                name,
                driver_version: driver_version.clone(),
                vram_total_gb,
                backend: "nvml".to_string(),
            });
        }
        if list.is_empty() {
            None
        } else {
            Some(list)
        }
    }

    pub fn query_telemetry(gpu_index: Option<u32>) -> Option<LiveGpuTelemetry> {
        let api = get_nvml()?;
        let mut count = 0u32;
        if unsafe { (api.get_count)(&mut count) } != NVML_SUCCESS || count == 0 {
            return None;
        }
        let target_idx = gpu_index.unwrap_or(0).min(count.saturating_sub(1));
        let mut dev = 0usize;
        if unsafe { (api.get_handle)(target_idx, &mut dev) } != NVML_SUCCESS || dev == 0 {
            return None;
        }

        let mut name_buf = [0u8; 96];
        let gpu_name = if unsafe { (api.get_name)(dev, name_buf.as_mut_ptr(), 96) } == NVML_SUCCESS {
            read_cstr(&name_buf)
        } else {
            format!("NVIDIA GPU #{target_idx}")
        };
        let mut drv_buf = [0u8; 80];
        let driver_version = if unsafe { (api.get_driver)(drv_buf.as_mut_ptr(), 80) } == NVML_SUCCESS {
            read_cstr(&drv_buf)
        } else {
            "Unknown".to_string()
        };

        let mut gfx_clk = 0u32;
        let core_clock_mhz = if unsafe { (api.get_clock)(dev, NVML_CLOCK_GRAPHICS, &mut gfx_clk) } == NVML_SUCCESS {
            gfx_clk as f64
        } else {
            0.0
        };
        let mut mem_clk = 0u32;
        let memory_clock_mhz = if unsafe { (api.get_clock)(dev, NVML_CLOCK_MEM, &mut mem_clk) } == NVML_SUCCESS {
            mem_clk as f64
        } else {
            0.0
        };
        let mut temp = 0u32;
        let temp_c = if unsafe { (api.get_temp)(dev, NVML_TEMPERATURE_GPU, &mut temp) } == NVML_SUCCESS {
            temp as f64
        } else {
            0.0
        };

        let mut mem = NvmlMemory::default();
        let (vram_used_gb, vram_total_gb) = if unsafe { (api.get_mem)(dev, &mut mem) } == NVML_SUCCESS {
            let used = ((mem.used as f64) / (1024.0 * 1024.0 * 1024.0) * 100.0).round() / 100.0;
            let total = ((mem.total as f64) / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0;
            (used, total)
        } else {
            (0.0, 0.0)
        };

        let mut util = NvmlUtilization::default();
        let (gpu_util_pct, mem_util_pct) = if unsafe { (api.get_util)(dev, &mut util) } == NVML_SUCCESS {
            (util.gpu as f64, Some(util.memory as f64))
        } else {
            (0.0, None)
        };

        let mut power_mw = 0u32;
        let power_w = if unsafe { (api.get_power)(dev, &mut power_mw) } == NVML_SUCCESS {
            ((power_mw as f64) / 100.0).round() / 10.0
        } else {
            0.0
        };
        let power_limit_w = api.get_power_limit.and_then(|f| {
            let mut limit_mw = 0u32;
            if unsafe { f(dev, &mut limit_mw) } == NVML_SUCCESS {
                Some(((limit_mw as f64) / 100.0).round() / 10.0)
            } else {
                None
            }
        });

        let mut fan = 0u32;
        let fan_pct = if unsafe { (api.get_fan)(dev, &mut fan) } == NVML_SUCCESS {
            fan as f64
        } else {
            0.0
        };

        let pstate = api.get_pstate.and_then(|f| {
            let mut ps = -1i32;
            if unsafe { f(dev, &mut ps) } == NVML_SUCCESS && (0..=15).contains(&ps) {
                Some(format!("P{ps}"))
            } else {
                None
            }
        });

        Some(LiveGpuTelemetry {
            available: true,
            gpu_index: target_idx,
            gpu_count: count,
            series_id: classify_rtx_series(&gpu_name),
            gpu_name,
            driver_version,
            core_clock_mhz,
            memory_clock_mhz,
            temp_c,
            hotspot_temp_c: None,
            vram_used_gb,
            vram_total_gb,
            gpu_util_pct,
            mem_util_pct,
            power_w,
            power_limit_w,
            fan_pct,
            pstate,
            telemetry_backend: "nvml".to_string(),
        })
    }
}

fn resolve_nvidia_smi_bin() -> Option<&'static PathBuf> {
    NVIDIA_SMI_BIN
        .get_or_init(|| {
            let candidates = [
                r"C:\Windows\System32\nvidia-smi.exe",
                r"C:\Program Files\NVIDIA Corporation\NVSMI\nvidia-smi.exe",
                "nvidia-smi",
            ];
            for cand in candidates {
                let p = PathBuf::from(cand);
                if cand.contains('\\') && !p.is_file() {
                    continue;
                }
                let mut cmd = Command::new(&p);
                cmd.arg("-L");
                #[cfg(windows)]
                {
                    cmd.creation_flags(CREATE_NO_WINDOW);
                }
                if let Ok(out) = cmd.output() {
                    if out.status.success() {
                        return Some(p);
                    }
                }
            }
            None
        })
        .as_ref()
}

fn run_nvidia_smi_csv() -> Option<String> {
    let bin = resolve_nvidia_smi_bin()?;
    let mut cmd = Command::new(bin);
    cmd.args([
        "--query-gpu=index,name,driver_version,clocks.current.graphics,clocks.current.memory,temperature.gpu,memory.used,memory.total,utilization.gpu,utilization.memory,power.draw,power.limit,fan.speed,pstate",
        "--format=csv,noheader,nounits",
    ]);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    let out = cmd.output().ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn parse_nvidia_smi_rows(stdout: &str) -> Vec<LiveGpuTelemetry> {
    let lines: Vec<&str> = stdout
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let count = lines.len() as u32;
    let mut results = Vec::with_capacity(lines.len());

    for (fallback_idx, line) in lines.iter().enumerate() {
        let cols: Vec<&str> = line.split(',').map(str::trim).collect();
        if cols.len() < 12 {
            continue;
        }
        let gpu_index = cols[0].parse::<u32>().unwrap_or(fallback_idx as u32);
        let gpu_name = cols[1].to_string();
        let driver_version = cols[2].to_string();
        let core_clock_mhz = parse_num(cols[3]);
        let memory_clock_mhz = parse_num(cols[4]);
        let temp_c = parse_num(cols[5]);
        let vram_used_mb = parse_num(cols[6]);
        let vram_total_mb = parse_num(cols[7]).max(1024.0);
        let gpu_util_pct = parse_num(cols[8]);
        let mem_util_pct = parse_opt_num(cols[9]);
        let power_w = parse_num(cols[10]);
        let power_limit_w = parse_opt_num(cols[11]);
        let fan_pct = cols.get(12).map(|s| parse_num(s)).unwrap_or(0.0);
        let pstate = cols
            .get(13)
            .map(|s| s.trim())
            .filter(|s| !s.is_empty() && !s.starts_with('[') && !s.eq_ignore_ascii_case("N/A"))
            .map(|s| s.to_string());

        results.push(LiveGpuTelemetry {
            available: true,
            gpu_index,
            gpu_count: count,
            series_id: classify_rtx_series(&gpu_name),
            gpu_name,
            driver_version,
            core_clock_mhz,
            memory_clock_mhz,
            temp_c,
            hotspot_temp_c: None,
            vram_used_gb: ((vram_used_mb / 1024.0) * 100.0).round() / 100.0,
            vram_total_gb: ((vram_total_mb / 1024.0) * 10.0).round() / 10.0,
            gpu_util_pct,
            mem_util_pct,
            power_w: (power_w * 10.0).round() / 10.0,
            power_limit_w: power_limit_w.map(|v| (v * 10.0).round() / 10.0),
            fan_pct,
            pstate,
            telemetry_backend: "nvidia-smi".to_string(),
        });
    }

    results
}

pub fn list_gpus() -> Vec<GpuAdapterSummary> {
    #[cfg(windows)]
    if let Some(gpus) = nvml::list_gpus() {
        return gpus;
    }

    if let Some(csv) = run_nvidia_smi_csv() {
        return parse_nvidia_smi_rows(&csv)
            .into_iter()
            .map(|t| GpuAdapterSummary {
                index: t.gpu_index,
                name: t.gpu_name,
                series_id: t.series_id,
                driver_version: t.driver_version,
                vram_total_gb: t.vram_total_gb,
                backend: t.telemetry_backend,
            })
            .collect();
    }

    Vec::new()
}

pub fn query_telemetry(gpu_index: Option<u32>) -> LiveGpuTelemetry {
    #[cfg(windows)]
    if let Some(telemetry) = nvml::query_telemetry(gpu_index) {
        return telemetry;
    }

    if let Some(csv) = run_nvidia_smi_csv() {
        let rows = parse_nvidia_smi_rows(&csv);
        if !rows.is_empty() {
            let wanted = gpu_index.unwrap_or(0);
            if let Some(matched) = rows.iter().find(|r| r.gpu_index == wanted) {
                return matched.clone();
            }
            return rows[0].clone();
        }
    }

    unavailable_telemetry()
}

pub fn query_nvidia_smi() -> LiveGpuTelemetry {
    query_telemetry(None)
}

fn parse_opt_num(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.starts_with('[') || trimmed.eq_ignore_ascii_case("N/A") {
        return None;
    }
    trimmed.parse::<f64>().ok().filter(|v| v.is_finite())
}

fn parse_num(raw: &str) -> f64 {
    parse_opt_num(raw).unwrap_or(0.0)
}

fn unavailable_telemetry() -> LiveGpuTelemetry {
    LiveGpuTelemetry {
        available: false,
        gpu_index: 0,
        gpu_count: 0,
        gpu_name: "NVIDIA GPU Not Detected (NVML / nvidia-smi unavailable)".to_string(),
        series_id: "legacy_gpu".to_string(),
        driver_version: "Unavailable".to_string(),
        core_clock_mhz: 0.0,
        memory_clock_mhz: 0.0,
        temp_c: 0.0,
        hotspot_temp_c: None,
        vram_used_gb: 0.0,
        vram_total_gb: 0.0,
        gpu_util_pct: 0.0,
        mem_util_pct: None,
        power_w: 0.0,
        power_limit_w: None,
        fan_pct: 0.0,
        pstate: None,
        telemetry_backend: "unavailable".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classifies_gpu_generations_without_misclassifying_legacy_as_rtx40() {
        assert_eq!(classify_rtx_series("NVIDIA GeForce RTX 5090"), "rtx_50_series");
        assert_eq!(classify_rtx_series("NVIDIA GeForce RTX 4080 SUPER"), "rtx_40_series");
        assert_eq!(classify_rtx_series("NVIDIA GeForce RTX 3070 Ti"), "rtx_30_series");
        assert_eq!(classify_rtx_series("NVIDIA GeForce RTX 2080 Ti"), "rtx_20_series");
        assert_eq!(classify_rtx_series("NVIDIA GeForce GTX 1080 Ti"), "legacy_gpu");
    }

    #[test]
    fn parses_multi_gpu_smi_csv_without_fabricating_hotspot() {
        let sample = "0, NVIDIA GeForce RTX 4090, 572.60, 2610, 10501, 61, 8192, 24576, 87, 54, 342.4, 450.0, 48, P0\n1, NVIDIA GeForce RTX 2060, 572.60, 1680, 7000, 42, 512, 6144, 4, [N/A], 18.2, [Not Supported], 0, P8\n";
        let rows = parse_nvidia_smi_rows(sample);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].gpu_count, 2);
        assert_eq!(rows[0].hotspot_temp_c, None);
        assert_eq!(rows[0].power_limit_w, Some(450.0));
        assert_eq!(rows[0].pstate.as_deref(), Some("P0"));
        assert_eq!(rows[1].series_id, "rtx_20_series");
        assert_eq!(rows[1].mem_util_pct, None);
        assert_eq!(rows[1].power_limit_w, None);
    }
}
