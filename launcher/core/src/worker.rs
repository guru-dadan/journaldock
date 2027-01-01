use std::time::{Duration, Instant};

use crate::config::{Config, Secrets};
use crate::paths::Paths;
use crate::process::Process;
use crate::server;

/// How long to wait before starting a worker again, after the first, second, and later failures.
const WAITS: [u64; 4] = [1, 5, 15, 60];
/// A worker that ran this long was healthy, so its next failure counts as the first.
const HEALTHY_AFTER: Duration = Duration::from_secs(600);

/// A background program that is started again when it stops, while the site stays up.
pub struct Worker {
    name: &'static str,
    task: &'static str,
    process: Option<Process>,
    failures: usize,
    since: Instant,
}

impl Worker {
    pub fn new(name: &'static str, task: &'static str) -> Self {
        Self {
            name,
            task,
            process: None,
            failures: 0,
            since: Instant::now(),
        }
    }

    /// Start the worker when it isn't running and its wait is over. Returns whether it runs.
    pub fn check(&mut self, paths: &Paths, config: &Config, secrets: &Secrets) -> bool {
        if let Some(process) = &mut self.process {
            let Some(status) = process.exited() else {
                return true;
            };
            self.process = None;
            self.failed(&format!("stopped ({status})"));
        }

        if self.failures > 0 && self.since.elapsed() < wait(self.failures) {
            return false;
        }

        match server::start_worker(paths, config, secrets, self.name, self.task) {
            Ok(process) => {
                self.process = Some(process);
                self.since = Instant::now();
                true
            }
            Err(error) => {
                self.failed(&format!("did not start: {error}"));
                false
            }
        }
    }

    pub fn into_process(self) -> Option<Process> {
        self.process
    }

    fn failed(&mut self, what: &str) {
        self.failures = failures_after(self.failures, self.since.elapsed());
        self.since = Instant::now();
        eprintln!(
            "{} {}: {what}. Starting it again in {} seconds.",
            chrono::Local::now().format("%Y-%m-%d %H:%M:%S"),
            self.name,
            wait(self.failures).as_secs()
        );
    }
}

fn failures_after(failures: usize, ran: Duration) -> usize {
    if ran >= HEALTHY_AFTER { 1 } else { failures + 1 }
}

fn wait(failures: usize) -> Duration {
    Duration::from_secs(WAITS[failures.clamp(1, WAITS.len()) - 1])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn waits_grow_until_a_worker_is_healthy_again() {
        let mut failures = 0;
        let waits: Vec<_> = (0..6)
            .map(|_| {
                failures = failures_after(failures, Duration::from_secs(2));
                wait(failures).as_secs()
            })
            .collect();

        assert_eq!(waits, [1, 5, 15, 60, 60, 60]);
        assert_eq!(wait(failures_after(failures, HEALTHY_AFTER)).as_secs(), 1);
    }
}
