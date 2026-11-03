use crate::reading::Reading;
use serde_json::{Value, json};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn payload(host: &str, readings: &[Reading]) -> Value {
    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0).to_string();
    let metrics: Vec<Value> = readings.iter().map(|r| metric(r, host, &now)).collect();
    json!({
        "resourceMetrics": [{
            "resource": { "attributes": [attribute("host.name", host), attribute("service.name", "sth-vitals")] },
            "scopeMetrics": [{ "scope": { "name": "sth-vitals", "version": env!("CARGO_PKG_VERSION") }, "metrics": metrics }]
        }]
    })
}

fn metric(reading: &Reading, host: &str, now: &str) -> Value {
    let labels = reading.labels.iter().map(|(k, v)| attribute(k, v));
    let attributes: Vec<Value> = [attribute("host", host)].into_iter().chain(labels).collect();
    json!({
        "name": reading.name,
        "unit": reading.unit,
        "gauge": { "dataPoints": [{ "timeUnixNano": now, "asDouble": reading.value, "attributes": attributes }] }
    })
}

fn attribute(key: &str, value: &str) -> Value {
    json!({ "key": key, "value": { "stringValue": value } })
}
