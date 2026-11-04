use super::pressure::{RESOURCES, stalls};
use super::{entries, text};
use crate::reading::Reading;
use std::path::{Path, PathBuf};

const ROOT: &str = "/sys/fs/cgroup";

pub fn read() -> Vec<Reading> {
    units().into_iter().flat_map(|(scope, dir)| unit(scope, &dir)).collect()
}

fn units() -> Vec<(&'static str, PathBuf)> {
    let system = leaves(&Path::new(ROOT).join("system.slice")).into_iter().map(|dir| ("system", dir));
    let users = entries(&format!("{ROOT}/user.slice")).into_iter().flat_map(|user| user_units(&user));
    system.chain(users).collect()
}

fn user_units(user: &Path) -> Vec<(&'static str, PathBuf)> {
    let children = entries(&user.to_string_lossy());
    let logins = children.iter().filter(|dir| has_suffix(dir, ".scope")).cloned().map(|dir| ("login", dir));
    let managers = children.iter().filter(|dir| has_suffix(dir, ".service")).flat_map(|manager| {
        ["app.slice", "session.slice", "background.slice"]
            .into_iter()
            .flat_map(|slice| leaves(&manager.join(slice)))
            .map(|dir| ("user", dir))
    });
    logins.chain(managers).collect()
}

fn leaves(slice: &Path) -> Vec<PathBuf> {
    entries(&slice.to_string_lossy())
        .into_iter()
        .filter(|dir| dir.join("cpu.stat").exists())
        .flat_map(|dir| if has_suffix(&dir, ".slice") { leaves(&dir) } else { vec![dir] })
        .collect()
}

fn has_suffix(dir: &Path, suffix: &str) -> bool {
    dir.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.ends_with(suffix))
}

fn unit(scope: &'static str, dir: &Path) -> Vec<Reading> {
    let name = dir.file_name().and_then(|n| n.to_str()).unwrap_or("unknown").replace("\\x2d", "-");
    let cpu = keyed(dir, "cpu.stat", "usage_usec").map(|us| Reading::counter("vitals.unit.cpu", "s", us / 1e6));
    let memory = text(&dir.join("memory.current"))
        .and_then(|t| t.parse::<f64>().ok())
        .map(|bytes| Reading::new("vitals.unit.memory", "By", bytes));
    let io = io_bytes(dir)
        .into_iter()
        .map(|(direction, bytes)| Reading::counter("vitals.unit.io", "By", bytes).label("direction", direction));
    let pressure = RESOURCES.iter().flat_map(|resource| {
        stalls(&dir.join(format!("{resource}.pressure"))).into_iter().filter(|(kind, _)| *kind == "some").map(
            move |(kind, seconds)| {
                Reading::counter("vitals.unit.pressure.stalled", "s", seconds)
                    .label("resource", *resource)
                    .label("kind", kind)
            },
        )
    });
    cpu.into_iter()
        .chain(memory)
        .chain(io)
        .chain(pressure)
        .map(|r| r.label("scope", scope).label("unit", name.clone()))
        .collect()
}

fn keyed(dir: &Path, file: &str, key: &str) -> Option<f64> {
    text(&dir.join(file))?.lines().find_map(|line| line.strip_prefix(key)?.trim().parse().ok())
}

fn io_bytes(dir: &Path) -> [(&'static str, f64); 2] {
    let stat = text(&dir.join("io.stat")).unwrap_or_default();
    let total = |key: &str| -> f64 {
        stat.split_whitespace().filter_map(|field| field.strip_prefix(key)?.parse::<f64>().ok()).sum()
    };
    [("read", total("rbytes=")), ("write", total("wbytes="))]
}
