use crate::reading::Reading;
use std::collections::BTreeMap;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};

const CROWD: usize = 25;

pub struct ProcessProbe {
    system: System,
}

impl ProcessProbe {
    pub fn new() -> Self {
        Self { system: System::new() }
    }

    pub fn read(&mut self) -> Vec<Reading> {
        self.system.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
        let commands = self
            .system
            .processes()
            .values()
            .filter(|process| process.thread_kind().is_none())
            .map(|process| process.name().to_string_lossy().into_owned());
        counts(commands)
    }
}

fn counts(commands: impl Iterator<Item = String>) -> Vec<Reading> {
    let by_command = commands.fold(BTreeMap::<String, usize>::new(), |mut seen, command| {
        *seen.entry(command).or_default() += 1;
        seen
    });
    let total: usize = by_command.values().sum();
    let crowds = by_command.into_iter().filter(|(_, count)| *count >= CROWD).map(|(command, count)| {
        Reading::new("vitals.command.process.count", "{process}", count as f64).label("command", command)
    });
    std::iter::once(Reading::new("vitals.process.count", "{process}", total as f64)).chain(crowds).collect()
}

#[cfg(test)]
mod tests {
    use super::{CROWD, counts};

    fn named(name: &str, times: usize) -> impl Iterator<Item = String> {
        std::iter::repeat_n(name.to_string(), times)
    }

    #[test]
    fn counts_every_process_and_names_only_the_crowds() {
        let readings = counts(named("swayidle", 24_000).chain(named("zsh", CROWD)).chain(named("sshd", CROWD - 1)));
        let seen: Vec<_> = readings.iter().map(|r| (r.name, r.labels.clone(), r.value)).collect();

        assert_eq!(
            seen,
            vec![
                ("vitals.process.count", vec![], (24_000 + CROWD + CROWD - 1) as f64),
                ("vitals.command.process.count", vec![("command", "swayidle".to_string())], 24_000.0),
                ("vitals.command.process.count", vec![("command", "zsh".to_string())], CROWD as f64),
            ]
        );
    }
}
