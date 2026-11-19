#[cfg(target_os = "linux")]
mod linux;
mod nvidia;
mod otlp;
mod processes;
mod reading;
mod system;
#[cfg(windows)]
mod windows;

use nvidia::NvidiaProbe;
use processes::ProcessProbe;
use reading::Reading;
use std::time::Duration;
use system::SystemProbe;

struct Config {
    endpoint: String,
    host: String,
    interval: Duration,
    #[cfg_attr(not(windows), allow(dead_code))]
    amd_module: Option<String>,
    once: bool,
}

impl Config {
    fn from_env() -> Self {
        let var = |key: &str| std::env::var(key).ok().filter(|v| !v.is_empty());
        Self {
            endpoint: var("VITALS_ENDPOINT").unwrap_or_else(|| "http://192.168.0.29:4318/v1/metrics".into()),
            host: var("VITALS_HOST").unwrap_or_else(default_host),
            interval: Duration::from_secs(var("VITALS_INTERVAL").and_then(|v| v.parse().ok()).unwrap_or(15)),
            amd_module: var("VITALS_AMD_MODULE").or_else(default_amd_module),
            once: std::env::args().any(|a| a == "--once"),
        }
    }
}

fn default_amd_module() -> Option<String> {
    let path = r"C:\ProgramData\sth-vitals\AMDFamily17.bin";
    std::path::Path::new(path).exists().then(|| path.to_string())
}

fn default_host() -> String {
    sysinfo::System::host_name().unwrap_or_else(|| "unknown".into())
}

struct Probes {
    system: SystemProbe,
    processes: ProcessProbe,
    nvidia: NvidiaProbe,
    #[cfg(windows)]
    amd: Option<windows::amd::AmdProbe>,
}

impl Probes {
    #[cfg_attr(not(windows), allow(unused_variables))]
    fn open(config: &Config) -> Self {
        Self {
            system: SystemProbe::new(),
            processes: ProcessProbe::new(),
            nvidia: NvidiaProbe::new(),
            #[cfg(windows)]
            amd: config.amd_module.as_ref().and_then(|path| {
                windows::amd::AmdProbe::open(std::path::Path::new(path))
                    .map_err(|e| eprintln!("cpu temperatures off: {e}"))
                    .ok()
            }),
        }
    }

    fn read(&mut self) -> Vec<Reading> {
        let common = self.system.read().into_iter().chain(self.processes.read()).chain(self.nvidia.read());
        #[cfg(target_os = "linux")]
        let common = common.chain(linux::read());
        #[cfg(windows)]
        let common =
            common.chain(self.amd.as_ref().map(|amd| amd.read()).unwrap_or_default()).chain(windows::disk::read());
        common.collect()
    }
}

fn asked_for_version() -> bool {
    std::env::args().skip(1).any(|a| a == "--version" || a == "-V")
}

fn main() {
    if asked_for_version() {
        println!("sth-vitals {}", env!("CARGO_PKG_VERSION"));
        return;
    }
    let config = Config::from_env();
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).build().into();
    let mut probes = Probes::open(&config);
    std::thread::sleep(Duration::from_millis(500));
    if config.once {
        let readings = probes.read();
        println!("{}", serde_json::to_string_pretty(&otlp::payload(&config.host, &readings)).unwrap_or_default());
        return;
    }
    eprintln!(
        "sth-vitals {} pushing {} every {:?} as {}",
        env!("CARGO_PKG_VERSION"),
        config.endpoint,
        config.interval,
        config.host
    );
    loop {
        let body = otlp::payload(&config.host, &probes.read()).to_string();
        let sent = agent.post(&config.endpoint).header("Content-Type", "application/json").send(&body);
        if let Err(e) = sent {
            eprintln!("push failed: {e}");
        }
        std::thread::sleep(config.interval);
    }
}
