use crate::models::LiveGpuTelemetry;
use std::process::Command;

#[cfg(windows)]
use std::os::windows::process::CommandExt;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn classify_rtx_series(gpu_name: &str) -> String {
    let lower = gpu_name.to_lowercase();
    if lower.contains("rtx 50") || lower.contains("5090") || lower.contains("5080") || lower.contains("5070") || lower.contains("5060") || lower.contains("blackwell") {
        "rtx_50_series".to_string()
    } else if lower.contains("rtx 40") || lower.contains("4090") || lower.contains("4080") || lower.contains("4070") || lower.contains("4060") || lower.contains("ada") {
        "rtx_40_series".to_string()
    } else if lower.contains("rtx 30") || lower.contains("3090") || lower.contains("3080") || lower.contains("3070") || lower.contains("3060") || lower.contains("ampere") {
        "rtx_30_series".to_string()
    } else {
        "rtx_40_series".to_string()
    }
}

pub fn query_nvidia_smi() -> LiveGpuTelemetry {
    let candidates = [
        "nvidia-smi",
        r"C:\Windows\System32\nvidia-smi.exe",
        r"C:\Program Files\NVIDIA Corporation\NVSMI\nvidia-smi.exe",
    ];

    let mut successful_output = None;
    for bin in candidates {
        let mut cmd = Command::new(bin);
        cmd.args([
            "--query-gpu=name,driver_version,clocks.current.graphics,clocks.current.memory,temperature.gpu,memory.used,memory.total,utilization.gpu,power.draw,fan.speed",
            "--format=csv,noheader,nounits",
        ]);

        #[cfg(windows)]
        {
            cmd.creation_flags(CREATE_NO_WINDOW);
        }

        if let Ok(out) = cmd.output() {
            if out.status.success() {
                successful_output = Some(out);
                break;
            }
        }
    }

    let Some(output) = successful_output else {
        return unavailable_telemetry();
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let Some(first_line) = stdout.lines().next().map(str::trim).filter(|l| !l.is_empty()) else {
        return unavailable_telemetry();
    };

    let cols: Vec<&str> = first_line.split(',').map(str::trim).collect();
    if cols.len() < 9 {
        return unavailable_telemetry();
    }

    let gpu_name = cols[0].to_string();
    let driver_version = cols[1].to_string();
    let core_clock_mhz = parse_num(cols[2]);
    let memory_clock_mhz = parse_num(cols[3]);
    let temp_c = parse_num(cols[4]);
    let vram_used_mb = parse_num(cols[5]);
    let vram_total_mb = parse_num(cols[6]).max(1024.0);
    let gpu_util_pct = parse_num(cols[7]);
    let power_w = parse_num(cols[8]);
    let fan_pct = cols.get(9).map(|s| parse_num(s)).unwrap_or(0.0);

    LiveGpuTelemetry {
        available: true,
        series_id: classify_rtx_series(&gpu_name),
        gpu_name,
        driver_version,
        core_clock_mhz,
        memory_clock_mhz,
        temp_c,
        hotspot_temp_c: (temp_c + 10.5).min(105.0),
        vram_used_gb: ((vram_used_mb / 1024.0) * 100.0).round() / 100.0,
        vram_total_gb: ((vram_total_mb / 1024.0) * 10.0).round() / 10.0,
        gpu_util_pct,
        power_w: (power_w * 10.0).round() / 10.0,
        fan_pct,
    }
}

fn parse_num(raw: &str) -> f64 {
    raw.trim().parse::<f64>().unwrap_or(0.0)
}

fn unavailable_telemetry() -> LiveGpuTelemetry {
    LiveGpuTelemetry {
        available: false,
        gpu_name: "NVIDIA GPU Not Detected (nvidia-smi unavailable)".to_string(),
        series_id: "rtx_40_series".to_string(),
        driver_version: "Unavailable".to_string(),
        core_clock_mhz: 0.0,
        memory_clock_mhz: 0.0,
        temp_c: 0.0,
        hotspot_temp_c: 0.0,
        vram_used_gb: 0.0,
        vram_total_gb: 0.0,
        gpu_util_pct: 0.0,
        power_w: 0.0,
        fan_pct: 0.0,
    }
}
