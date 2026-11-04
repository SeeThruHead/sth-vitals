use super::text;
use crate::reading::Reading;
use std::ffi::CString;
use std::path::Path;

const LOCAL_FILESYSTEMS: [&str; 6] = ["ext4", "btrfs", "xfs", "f2fs", "vfat", "zfs"];
const SECTOR: f64 = 512.0;

pub fn read() -> Vec<Reading> {
    devices().into_iter().chain(filesystems()).collect()
}

fn devices() -> Vec<Reading> {
    text(Path::new("/proc/diskstats")).unwrap_or_default().lines().flat_map(device).collect()
}

fn device(line: &str) -> Vec<Reading> {
    let fields: Vec<&str> = line.split_whitespace().collect();
    let Some(name) = fields.get(2).copied() else { return Vec::new() };
    if !is_whole_disk(name) {
        return Vec::new();
    }
    let field = |index: usize| fields.get(index).and_then(|f| f.parse::<f64>().ok());
    [
        field(5).map(|sectors| Reading::counter("vitals.disk.io", "By", sectors * SECTOR).label("direction", "read")),
        field(9).map(|sectors| Reading::counter("vitals.disk.io", "By", sectors * SECTOR).label("direction", "write")),
        field(12).map(|ms| Reading::counter("vitals.disk.busy", "s", ms / 1000.0)),
    ]
    .into_iter()
    .flatten()
    .map(|r| r.label("device", name))
    .collect()
}

fn is_whole_disk(name: &str) -> bool {
    if ["loop", "ram", "zram"].iter().any(|prefix| name.starts_with(prefix)) {
        return false;
    }
    Path::new("/sys/block").join(name).exists()
}

fn filesystems() -> Vec<Reading> {
    let mounts = text(Path::new("/proc/self/mounts")).unwrap_or_default();
    let local: Vec<(String, String)> = mounts
        .lines()
        .filter_map(|line| {
            let fields: Vec<&str> = line.split_whitespace().collect();
            let (source, mount, kind) = (fields.first()?, fields.get(1)?, fields.get(2)?);
            LOCAL_FILESYSTEMS.contains(kind).then(|| (source.to_string(), mount.replace("\\040", " ")))
        })
        .collect();
    let first_per_source = local
        .iter()
        .enumerate()
        .filter(|(i, (source, _))| local.iter().position(|(other, _)| other == source) == Some(*i));
    first_per_source.flat_map(|(_, (_, mount))| space(mount)).collect()
}

fn space(mount: &str) -> Vec<Reading> {
    let Ok(path) = CString::new(mount) else { return Vec::new() };
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    if unsafe { libc::statvfs(path.as_ptr(), &mut stat) } != 0 {
        return Vec::new();
    }
    let block = stat.f_frsize as f64;
    [
        Reading::new("vitals.filesystem.size", "By", stat.f_blocks as f64 * block),
        Reading::new("vitals.filesystem.available", "By", stat.f_bavail as f64 * block),
    ]
    .into_iter()
    .map(|r| r.label("mount", mount))
    .collect()
}
