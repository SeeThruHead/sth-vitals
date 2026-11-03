use crate::reading::Reading;
use nvml_wrapper::Nvml;
use nvml_wrapper::enum_wrappers::device::TemperatureSensor;

pub struct NvidiaProbe {
    nvml: Option<Nvml>,
}

impl NvidiaProbe {
    pub fn new() -> Self {
        Self { nvml: Nvml::init().ok() }
    }

    pub fn read(&self) -> Vec<Reading> {
        let Some(nvml) = &self.nvml else { return Vec::new() };
        let count = nvml.device_count().unwrap_or(0);
        (0..count).flat_map(|index| device_readings(nvml, index)).collect()
    }
}

fn device_readings(nvml: &Nvml, index: u32) -> Vec<Reading> {
    let Ok(device) = nvml.device_by_index(index) else { return Vec::new() };
    let name = device.name().unwrap_or_else(|_| format!("gpu{index}"));
    let gpu = |r: Reading| r.label("gpu", name.clone());
    let fans = device.num_fans().unwrap_or(0);
    let fixed = [
        device
            .temperature(TemperatureSensor::Gpu)
            .ok()
            .map(|t| Reading::new("vitals.gpu.temperature", "Cel", f64::from(t))),
        device.utilization_rates().ok().map(|u| Reading::new("vitals.gpu.utilization", "1", f64::from(u.gpu) / 100.0)),
        device
            .encoder_utilization()
            .ok()
            .map(|u| Reading::new("vitals.gpu.encoder.utilization", "1", f64::from(u.utilization) / 100.0)),
        device
            .decoder_utilization()
            .ok()
            .map(|u| Reading::new("vitals.gpu.decoder.utilization", "1", f64::from(u.utilization) / 100.0)),
        device.power_usage().ok().map(|mw| Reading::new("vitals.gpu.power", "W", f64::from(mw) / 1000.0)),
        device.memory_info().ok().map(|m| Reading::new("vitals.gpu.memory.used", "By", m.used as f64)),
    ];
    let fan_speeds = (0..fans).filter_map(|fan| {
        device
            .fan_speed(fan)
            .ok()
            .map(|pct| Reading::new("vitals.gpu.fan", "1", f64::from(pct) / 100.0).label("fan", fan.to_string()))
    });
    fixed.into_iter().flatten().chain(fan_speeds).map(gpu).collect()
}
