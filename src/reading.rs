#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub enum Kind {
    Gauge,
    Counter,
}

#[derive(Debug, Clone)]
pub struct Reading {
    pub name: &'static str,
    pub unit: &'static str,
    pub value: f64,
    pub kind: Kind,
    pub labels: Vec<(&'static str, String)>,
}

impl Reading {
    pub fn new(name: &'static str, unit: &'static str, value: f64) -> Self {
        Self { name, unit, value, kind: Kind::Gauge, labels: Vec::new() }
    }

    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn counter(name: &'static str, unit: &'static str, value: f64) -> Self {
        Self { kind: Kind::Counter, ..Self::new(name, unit, value) }
    }

    pub fn label(self, key: &'static str, value: impl Into<String>) -> Self {
        let labels = self.labels.into_iter().chain([(key, value.into())]).collect();
        Self { labels, ..self }
    }
}
