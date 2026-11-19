# sth-vitals

A small Rust binary that reads a machine's vitals every 15 s and pushes them as OTLP/HTTP JSON to the homelab's Alloy
(`http://192.168.0.29:4318/v1/metrics`), which writes them to Prometheus. Every series carries `host` (the machine
name) and `job="sth-vitals"`; Grafana reads them as `vitals_*`.

| Metric | Source |
|---|---|
| `vitals_cpu_utilization_ratio`, `vitals_cpu_count`, `vitals_memory_*` (with swap), `vitals_load_{1m,5m,15m}`, `vitals_network_*`, `vitals_uptime_seconds` | sysinfo, every OS |
| `vitals_process_count`: how many processes exist (kernel threads left out); `vitals_command_process_count{command}`: how many share one command name, for each name with 25 or more (so a leak of one program shows by name) | sysinfo, every OS |
| `vitals_pressure_stalled_seconds_total{resource,kind}`: time anything waited for cpu, io or memory (`rate()` is the share of time) | Linux: `/proc/pressure` |
| `vitals_unit_cpu_seconds_total`, `vitals_unit_memory_bytes`, `vitals_unit_io_bytes_total{direction}`, `vitals_unit_pressure_stalled_seconds_total{resource}`, each `{scope,unit}`: per systemd service and scope (system, user, login), so the encode worker, herdr-server (the agents) and the rest are told apart | Linux: cgroup v2 |
| `vitals_disk_io_bytes_total{device,direction}`, `vitals_disk_busy_seconds_total{device}`, `vitals_filesystem_{size,available}_bytes{mount}` (local filesystems only, so a dead network share never blocks a read) | Linux: `/proc/diskstats`, `statvfs` |
| `vitals_sensor_temperature_celsius{sensor}` | sysinfo components (Linux hwmon, macOS SMC); empty on Windows |
| `vitals_fan_speed{chip,fan}` (rpm), `vitals_gpu_*{gpu="cardN"}` | Linux: hwmon `fanN_input`; AMD GPUs from sysfs (`gpu_busy_percent`, `mem_busy_percent`, VRAM, power, temperature) |
| `vitals_gpu_*{gpu}`: temperature, utilization, encoder/decoder utilization, power, memory, fan | NVIDIA NVML, when present |
| `vitals_cpu_temperature_celsius{sensor="tctl"/"ccdN"}` | Windows on AMD Zen: SMN registers through the PawnIO driver Fan Control installs |
| `vitals_disk_temperature_celsius{disk,sensor}`, `vitals_disk_wear_ratio`, `vitals_disk_media_errors`, `vitals_disk_warning_temperature_minutes`, `vitals_disk_critical_temperature_minutes` | Windows: each NVMe drive's SMART/health log |

Settings, all optional: `VITALS_ENDPOINT`, `VITALS_HOST`, `VITALS_INTERVAL` (seconds), `VITALS_AMD_MODULE` (defaults
to `C:\ProgramData\sth-vitals\AMDFamily17.bin` when it exists). `sth-vitals --once` prints one round of readings as
OTLP JSON instead of pushing.

## Windows

Build (on ubuntu-docker, no Windows toolchain needed):

    docker run --rm -v "$PWD":/src -w /src rust:1-bookworm bash -c \
      "apt-get update -qq && apt-get install -y -qq gcc-mingw-w64-x86-64 && \
       rustup target add x86_64-pc-windows-gnu && cargo build --release --target x86_64-pc-windows-gnu"

Install from an elevated shell on the machine: `windows\install.ps1 -Binary <path to sth-vitals.exe>`. It copies the
binary to `C:\Program Files\sth-vitals\`, extracts PawnIO's `AMDFamily17.bin` module from Fan Control's
LibreHardwareMonitor into `C:\ProgramData\sth-vitals\`, and registers the `sth-vitals` scheduled task (at startup, as
SYSTEM, restarted every minute if it exits).

The CPU reads take the same `Global\Access_PCI` mutex LibreHardwareMonitor and Fan Control use, so the two never touch
the SMN registers at the same time.

## macOS and Linux

Install with Homebrew, on the LAN (the source is on the homelab's Gitea): `brew install seethruhead/tap/sth-vitals`.
`sth-vitals --version` prints the version without starting anything.

The formula has no service, because each machine runs it under its own name. On macOS, a launchd agent
(`~/Library/LaunchAgents/com.shanekeulen.sth-vitals.plist`: KeepAlive, `VITALS_HOST=mac-mini`, stderr to
`~/Library/Logs/sth-vitals.log`) runs `/opt/homebrew/opt/sth-vitals/bin/sth-vitals`. On Apple silicon the temperatures
come from the SMC sensors as `vitals_sensor_temperature_celsius{sensor}`.

On Linux, a systemd user unit with lingering on (`~/.config/systemd/user/sth-vitals.service`:
`ExecStart=/home/linuxbrew/.linuxbrew/opt/sth-vitals/bin/sth-vitals`, `Environment=VITALS_HOST=<name>`,
`Restart=always`, `Nice=10`) runs it. Some
Super I/O inputs that have nothing wired report nonsense (0, 100+, -128 °C); alerts use the named metrics, not
`vitals_sensor_temperature_celsius`.

Installed on: STHGAME and the Mac mini (2 Nov 2026), STHBAZZ (Bazzite, 3 Nov 2026), STHDEV (Omarchy, 4 Nov 2026). The
pressure, per-service and disk readings (4 Nov 2026) are running on STHDEV, STHBAZZ and the Mac; STHGAME's Windows
build has not been rebuilt since.
