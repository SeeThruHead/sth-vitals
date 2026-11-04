use crate::reading::Reading;
use sysinfo::{Components, Networks, System};

pub struct SystemProbe {
    system: System,
    networks: Networks,
    components: Components,
}

impl SystemProbe {
    pub fn new() -> Self {
        let mut system = System::new();
        system.refresh_cpu_usage();
        Self {
            system,
            networks: Networks::new_with_refreshed_list(),
            components: Components::new_with_refreshed_list(),
        }
    }

    pub fn read(&mut self) -> Vec<Reading> {
        self.system.refresh_cpu_usage();
        self.system.refresh_memory();
        self.networks.refresh(true);
        self.components.refresh(true);
        let received: u64 = self.networks.values().map(|n| n.total_received()).sum();
        let transmitted: u64 = self.networks.values().map(|n| n.total_transmitted()).sum();
        let load = System::load_average();
        let base = [
            Reading::new("vitals.cpu.utilization", "1", f64::from(self.system.global_cpu_usage()) / 100.0),
            Reading::new("vitals.memory.used", "By", self.system.used_memory() as f64),
            Reading::new("vitals.memory.total", "By", self.system.total_memory() as f64),
            Reading::new("vitals.memory.swap.used", "By", self.system.used_swap() as f64),
            Reading::new("vitals.memory.swap.total", "By", self.system.total_swap() as f64),
            Reading::new("vitals.load.1m", "", load.one),
            Reading::new("vitals.load.5m", "", load.five),
            Reading::new("vitals.load.15m", "", load.fifteen),
            Reading::new("vitals.cpu.count", "{cpu}", self.system.cpus().len() as f64),
            Reading::new("vitals.network.received", "By", received as f64),
            Reading::new("vitals.network.transmitted", "By", transmitted as f64),
            Reading::new("vitals.uptime", "s", System::uptime() as f64),
        ];
        let temperatures = self.components.iter().filter_map(|c| {
            c.temperature()
                .map(|t| Reading::new("vitals.sensor.temperature", "Cel", f64::from(t)).label("sensor", c.label()))
        });
        base.into_iter().chain(temperatures).collect()
    }
}
