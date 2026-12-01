use crate::platform;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Series {
    #[default]
    Auto,
    Rtx30,
    Rtx40,
    Rtx50,
}

impl Series {
    pub fn label(self) -> &'static str {
        match self {
            Self::Auto => "Auto",
            Self::Rtx30 => "RTX 30 Series",
            Self::Rtx40 => "RTX 40 Series",
            Self::Rtx50 => "RTX 50 Series",
        }
    }

    pub fn detect(name: &str) -> Option<Self> {
        let name = name.to_ascii_uppercase();
        [
            ("RTX 30", Self::Rtx30),
            ("RTX 40", Self::Rtx40),
            ("RTX 50", Self::Rtx50),
        ]
        .into_iter()
        .find(|(prefix, _)| name.contains(prefix))
        .map(|(_, series)| series)
    }
}

#[derive(Clone, Debug)]
pub struct Sample {
    pub id: String,
    pub name: String,
    pub driver: String,
    pub core: Option<f32>,
    pub memory: Option<f32>,
    pub temperature: Option<f32>,
    pub vram: Option<f32>,
    pub vram_total: Option<f32>,
    pub utilization: Option<f32>,
    pub power: Option<f32>,
}

pub fn sample() -> Result<Vec<Sample>, String> {
    let result = platform::system_tool("nvidia-smi.exe")
        .args(["--query-gpu=uuid,name,driver_version,clocks.gr,clocks.mem,temperature.gpu,memory.used,memory.total,utilization.gpu,power.draw",
               "--format=csv,noheader,nounits"])
        .output().map_err(|error| format!("nvidia-smi unavailable: {error}"))?;
    if !result.status.success() {
        let output = if result.stderr.is_empty() {
            &result.stdout
        } else {
            &result.stderr
        };
        return Err(format!(
            "nvidia-smi: {}",
            String::from_utf8_lossy(output).trim()
        ));
    }
    let samples: Vec<_> = String::from_utf8_lossy(&result.stdout)
        .lines()
        .filter_map(|line| {
            let columns: Vec<_> = line.split(',').map(str::trim).collect();
            if columns.len() != 10 || !columns[0].starts_with("GPU-") {
                return None;
            }
            let number =
                |index: usize| columns[index].parse::<f32>().ok().filter(|n| n.is_finite());
            Some(Sample {
                id: columns[0].into(),
                name: columns[1].into(),
                driver: columns[2].into(),
                core: number(3),
                memory: number(4),
                temperature: number(5),
                vram: number(6),
                vram_total: number(7),
                utilization: number(8),
                power: number(9),
            })
        })
        .collect();
    if samples.is_empty() {
        return Err("No NVIDIA GPU telemetry returned.".into());
    }
    Ok(samples)
}
