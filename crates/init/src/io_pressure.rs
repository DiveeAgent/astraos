use std::fs;
use std::thread;
use std::time::{Duration, Instant};

const PSI_FILE: &str = "/proc/pressure/io";
const SAMPLE_INTERVAL: Duration = Duration::from_millis(250);
const HIGH_SAMPLES: u8 = 2;
const RECOVERY_SAMPLES: u8 = 8;
const MODERATE_BYTES_PER_SECOND: u64 = 32 * 1024 * 1024;
const HEAVY_BYTES_PER_SECOND: u64 = 8 * 1024 * 1024;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Totals {
    some: u64,
    full: u64,
}

fn parse_totals(contents: &str) -> Option<Totals> {
    let mut totals = Totals::default();
    let mut found_some = false;

    for line in contents.lines() {
        let mut fields = line.split_whitespace();
        let Some(kind) = fields.next() else {
            continue;
        };
        let total = fields
            .find_map(|field| field.strip_prefix("total="))
            .and_then(|value| value.parse::<u64>().ok());

        match (kind, total) {
            ("some", Some(value)) => {
                totals.some = value;
                found_some = true;
            }
            ("full", Some(value)) => totals.full = value,
            _ => {}
        }
    }

    found_some.then_some(totals)
}

#[cfg(target_os = "linux")]
fn read_totals() -> Option<Totals> {
    fs::read_to_string(PSI_FILE)
        .ok()
        .as_deref()
        .and_then(parse_totals)
}

#[cfg(not(target_os = "linux"))]
fn read_totals() -> Option<Totals> {
    None
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Level {
    #[default]
    Normal,
    Moderate,
    Heavy,
}

impl Level {
    fn rate(self) -> Option<u64> {
        match self {
            Self::Normal => None,
            Self::Moderate => Some(MODERATE_BYTES_PER_SECOND),
            Self::Heavy => Some(HEAVY_BYTES_PER_SECOND),
        }
    }
}

#[derive(Default)]
struct Controller {
    level: Level,
    high: u8,
    critical: u8,
    quiet: u8,
}

impl Controller {
    fn observe(&mut self, some_percent: f64, full_percent: f64) {
        let high = some_percent >= 25.0 || full_percent >= 5.0;
        let critical = some_percent >= 60.0 || full_percent >= 15.0;
        let quiet = some_percent < 10.0 && full_percent < 1.0;

        self.high = if high { self.high.saturating_add(1) } else { 0 };
        self.critical = if critical {
            self.critical.saturating_add(1)
        } else {
            0
        };
        self.quiet = if quiet {
            self.quiet.saturating_add(1)
        } else {
            0
        };

        if self.critical >= HIGH_SAMPLES {
            self.level = Level::Heavy;
            self.quiet = 0;
        } else if self.high >= HIGH_SAMPLES && self.level == Level::Normal {
            self.level = Level::Moderate;
            self.quiet = 0;
        } else if self.quiet >= RECOVERY_SAMPLES {
            self.level = match self.level {
                Level::Heavy => Level::Moderate,
                Level::Moderate => Level::Normal,
                Level::Normal => Level::Normal,
            };
            self.quiet = 0;
        }
    }

    fn reset(&mut self) {
        *self = Self::default();
    }
}

/// Temporarily lowers this process to best-effort priority 7 while it copies.
/// Failure is harmless: the copy remains correct and PSI pacing still works.
struct IoPriorityGuard {
    previous: Option<i32>,
}

impl IoPriorityGuard {
    fn lower() -> Self {
        #[cfg(target_os = "linux")]
        {
            const WHO_PROCESS: libc::c_long = 1;
            const CLASS_BE: i32 = 2;
            const CLASS_IDLE: i32 = 3;
            const DATA_LOWEST: i32 = 7;
            const CLASS_SHIFT: i32 = 13;

            let previous = unsafe {
                libc::syscall(
                    libc::SYS_ioprio_get as libc::c_long,
                    WHO_PROCESS,
                    0 as libc::c_long,
                )
            } as i32;

            if previous < 0 {
                return Self { previous: None };
            }

            let class = previous >> CLASS_SHIFT;
            let data = previous & ((1 << CLASS_SHIFT) - 1);
            if class == 1 || class == CLASS_IDLE || (class == CLASS_BE && data >= DATA_LOWEST) {
                return Self { previous: None };
            }

            let wanted = (CLASS_BE << CLASS_SHIFT) | DATA_LOWEST;
            let result = unsafe {
                libc::syscall(
                    libc::SYS_ioprio_set as libc::c_long,
                    WHO_PROCESS,
                    0 as libc::c_long,
                    wanted as libc::c_long,
                )
            };

            Self {
                previous: (result == 0).then_some(previous),
            }
        }

        #[cfg(not(target_os = "linux"))]
        {
            Self { previous: None }
        }
    }
}

impl Drop for IoPriorityGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "linux")]
        if let Some(previous) = self.previous {
            unsafe {
                libc::syscall(
                    libc::SYS_ioprio_set as libc::c_long,
                    1 as libc::c_long,
                    0 as libc::c_long,
                    previous as libc::c_long,
                );
            }
        }
    }
}

/// Optional system-wide I/O-pressure feedback for one sequential tree copy.
/// Missing PSI support disables pacing; it never prevents an installation.
pub(crate) struct Pacer {
    enabled: bool,
    previous: Totals,
    sampled_at: Instant,
    controller: Controller,
    next_deadline: Option<Instant>,
    _priority: IoPriorityGuard,
}

impl Pacer {
    pub(crate) fn new() -> Self {
        let now = Instant::now();
        let previous = read_totals();

        Self {
            enabled: previous.is_some(),
            previous: previous.unwrap_or_default(),
            sampled_at: now,
            controller: Controller::default(),
            next_deadline: None,
            _priority: IoPriorityGuard::lower(),
        }
    }

    pub(crate) fn pace(&mut self, bytes: usize) {
        if !self.enabled {
            return;
        }

        self.sample();
        let Some(rate) = self.controller.level.rate() else {
            self.next_deadline = None;
            return;
        };

        let now = Instant::now();
        let start = self
            .next_deadline
            .filter(|deadline| *deadline > now)
            .unwrap_or(now);
        let deadline = start + Duration::from_secs_f64(bytes as f64 / rate as f64);

        if deadline > now {
            thread::sleep(deadline - now);
        }

        self.next_deadline = Some(deadline);
    }

    fn sample(&mut self) {
        let now = Instant::now();
        if now.duration_since(self.sampled_at) < SAMPLE_INTERVAL {
            return;
        }

        let Some(current) = read_totals() else {
            self.enabled = false;
            self.controller.reset();
            self.next_deadline = None;
            return;
        };

        let elapsed = now.duration_since(self.sampled_at).as_micros().max(1) as f64;
        if current.some >= self.previous.some && current.full >= self.previous.full {
            let some = (current.some - self.previous.some) as f64 * 100.0 / elapsed;
            let full = (current.full - self.previous.full) as f64 * 100.0 / elapsed;
            self.controller.observe(some, full);
        } else {
            self.controller.reset();
            self.next_deadline = None;
        }

        self.previous = current;
        self.sampled_at = now;
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_totals, Controller, Level, Totals};

    #[test]
    fn parses_psi_cumulative_counters() {
        let input = "some avg10=12.34 avg60=5.00 avg300=1.00 total=123456\nfull avg10=2.00 avg60=1.00 avg300=0.50 total=23456\n";
        assert_eq!(
            parse_totals(input),
            Some(Totals {
                some: 123456,
                full: 23456,
            })
        );
    }

    #[test]
    fn psi_without_some_counter_is_unavailable() {
        assert_eq!(parse_totals("full avg10=0.00 total=10\n"), None);
        assert_eq!(parse_totals("some avg10=0.00 total=nope\n"), None);
    }

    #[test]
    fn controller_requires_sustained_pressure_and_recovers_gradually() {
        let mut controller = Controller::default();

        controller.observe(30.0, 0.0);
        assert_eq!(controller.level, Level::Normal);
        controller.observe(30.0, 0.0);
        assert_eq!(controller.level, Level::Moderate);

        controller.observe(70.0, 20.0);
        assert_eq!(controller.level, Level::Moderate);
        controller.observe(70.0, 20.0);
        assert_eq!(controller.level, Level::Heavy);

        for _ in 0..7 {
            controller.observe(0.0, 0.0);
        }
        assert_eq!(controller.level, Level::Heavy);
        controller.observe(0.0, 0.0);
        assert_eq!(controller.level, Level::Moderate);

        for _ in 0..8 {
            controller.observe(0.0, 0.0);
        }
        assert_eq!(controller.level, Level::Normal);
    }

    #[test]
    fn one_high_sample_does_not_change_copy_rate() {
        let mut controller = Controller::default();
        controller.observe(80.0, 25.0);
        assert_eq!(controller.level, Level::Normal);
        controller.observe(5.0, 0.0);
        assert_eq!(controller.level, Level::Normal);
    }
}
