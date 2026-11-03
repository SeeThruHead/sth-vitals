#[derive(Debug, Clone)]
pub struct Reading {
    pub name: &'static str,
    pub unit: &'static str,
    pub value: f64,
    pub labels: Vec<(&'static str, String)>,
}

impl Reading {
    pub fn new(name: &'static str, unit: &'static str, value: f64) -> Self {
        Self { name, unit, value, labels: Vec::new() }
    }

    pub fn label(self, key: &'static str, value: impl Into<String>) -> Self {
        let labels = self.labels.into_iter().chain([(key, value.into())]).collect();
        Self { labels, ..self }
    }
}
