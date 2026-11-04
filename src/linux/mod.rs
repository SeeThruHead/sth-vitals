mod cgroups;
mod disks;
mod pressure;

use crate::reading::Reading;
use std::fs;
use std::path::{Path, PathBuf};

pub fn read() -> Vec<Reading> {
    hwmon_fans()
        .into_iter()
        .chain(amd_gpus())
        .chain(pressure::read())
        .chain(cgroups::read())
        .chain(disks::read())
        .collect()
}

fn entries(dir: &str) -> Vec<PathBuf> {
    fs::read_dir(dir).map(|it| it.filter_map(|e| e.ok().map(|e| e.path())).collect()).unwrap_or_default()
}

fn text(path: &Path) -> Option<String> {
    fs::read_to_string(path).ok().map(|s| s.trim().to_string())
}

fn number(path: &Path) -> Option<f64> {
    text(path)?.parse().ok()
}

fn hwmon_fans() -> Vec<Reading> {
    entries("/sys/class/hwmon").into_iter().flat_map(|dir| chip_fans(&dir)).collect()
}

fn chip_fans(dir: &Path) -> Vec<Reading> {
    let chip = text(&dir.join("name")).unwrap_or_else(|| "unknown".into());
    (1..=10)
        .filter_map(|n| {
            let rpm = number(&dir.join(format!("fan{n}_input")))?;
            let label = text(&dir.join(format!("fan{n}_label"))).unwrap_or_else(|| format!("fan{n}"));
            Some(Reading::new("vitals.fan.speed", "{rpm}", rpm).label("chip", chip.clone()).label("fan", label))
        })
        .collect()
}

fn amd_gpus() -> Vec<Reading> {
    entries("/sys/class/drm")
        .into_iter()
        .filter(|path| is_card(path))
        .map(|path| path.join("device"))
        .filter(|device| device.join("gpu_busy_percent").exists())
        .flat_map(|device| amd_gpu(&device))
        .collect()
}

fn is_card(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else { return false };
    name.starts_with("card") && !name.contains('-')
}

fn amd_gpu(device: &Path) -> Vec<Reading> {
    let gpu = device.parent().and_then(|p| p.file_name()).and_then(|n| n.to_str()).unwrap_or("card").to_string();
    let hwmon = entries(&device.join("hwmon").to_string_lossy()).into_iter().next();
    let power =
        hwmon.as_ref().and_then(|h| number(&h.join("power1_average")).or_else(|| number(&h.join("power1_input"))));
    let temperature = hwmon.as_ref().and_then(|h| number(&h.join("temp1_input")));
    [
        number(&device.join("gpu_busy_percent")).map(|p| Reading::new("vitals.gpu.utilization", "1", p / 100.0)),
        number(&device.join("mem_busy_percent")).map(|p| Reading::new("vitals.gpu.memory.utilization", "1", p / 100.0)),
        number(&device.join("mem_info_vram_used")).map(|b| Reading::new("vitals.gpu.memory.used", "By", b)),
        power.map(|uw| Reading::new("vitals.gpu.power", "W", uw / 1_000_000.0)),
        temperature.map(|mc| Reading::new("vitals.gpu.temperature", "Cel", mc / 1000.0)),
    ]
    .into_iter()
    .flatten()
    .map(|r| r.label("gpu", gpu.clone()))
    .collect()
}
