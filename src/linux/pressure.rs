use crate::reading::Reading;
use std::fs;
use std::path::Path;

pub const RESOURCES: [&str; 3] = ["cpu", "io", "memory"];

pub fn read() -> Vec<Reading> {
    RESOURCES
        .iter()
        .flat_map(|resource| {
            stalls(&Path::new("/proc/pressure").join(resource)).into_iter().map(move |s| (resource, s))
        })
        .map(|(resource, (kind, seconds))| {
            Reading::counter("vitals.pressure.stalled", "s", seconds).label("resource", *resource).label("kind", kind)
        })
        .collect()
}

pub fn stalls(path: &Path) -> Vec<(&'static str, f64)> {
    let Ok(text) = fs::read_to_string(path) else { return Vec::new() };
    text.lines().filter_map(stall).collect()
}

fn stall(line: &str) -> Option<(&'static str, f64)> {
    let kind = match line.split_whitespace().next()? {
        "some" => "some",
        "full" => "full",
        _ => return None,
    };
    let micros: f64 = line.split_whitespace().find_map(|field| field.strip_prefix("total="))?.parse().ok()?;
    Some((kind, micros / 1_000_000.0))
}

#[cfg(test)]
mod tests {
    use super::stall;

    #[test]
    fn reads_the_total_stall_in_seconds() {
        assert_eq!(stall("some avg10=0.14 avg60=0.03 avg300=0.00 total=113671490"), Some(("some", 113.67149)));
        assert_eq!(stall("full avg10=0.00 avg60=0.00 avg300=0.00 total=0"), Some(("full", 0.0)));
        assert_eq!(stall("other total=5"), None);
    }
}
