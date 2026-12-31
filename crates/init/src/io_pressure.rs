use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

const PSI_FILE: &str = "/proc/pressure/io";
const SAMPLE_INTERVAL: Duration = Duration::from_secs(1);
const HEALTHY_SAMPLES_TO_RAMP: u8 = 5;
const RAMP_STEP: u64 = 2 * 1024 * 1024;
const MIB: u64 = 1024 * 1024;
const QUIET_MAX: u64 = 8 * MIB;
const FAST_MAX: u64 = 128 * MIB;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CopySpeed {
    Quiet,
    #[default]
    Adaptive,
    Fast,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct DeviceProfile {
    start: u64,
    ceiling: u64,
}

impl DeviceProfile {
    const CONSERVATIVE: Self = Self {
        start: 3 * MIB,
        ceiling: 12 * MIB,
    };

    fn slower(self, other: Self) -> Self {
        Self {
            start: self.start.min(other.start),
            ceiling: self.ceiling.min(other.ceiling),
        }
    }

    fn for_sysfs(sys: &Path, major: u32, minor: u32) -> Option<Self> {
        let link = sys.join(format!("dev/block/{major}:{minor}"));
        let mut node = fs::canonicalize(link).ok()?;

        if node.join("partition").exists() {
            node = node.parent()?.to_path_buf();
        }

        let read = |name: &str| fs::read_to_string(node.join(name)).ok();
        let rotational = read("queue/rotational")?.trim() == "1";
        let removable = read("removable").is_some_and(|v| v.trim() == "1");
        let path = node.to_string_lossy().to_ascii_lowercase();
        let name = node.file_name()?.to_string_lossy();

        if removable || path.contains("/usb") {
            Some(Self {
                start: 3 * MIB,
                ceiling: 24 * MIB,
            })
        } else if rotational {
            Some(Self {
                start: 4 * MIB,
                ceiling: 32 * MIB,
            })
        } else if path.contains("/nvme") || name.starts_with("nvme") {
            Some(Self {
                start: 16 * MIB,
                ceiling: 96 * MIB,
            })
        } else {
            Some(Self {
                start: 8 * MIB,
                ceiling: 64 * MIB,
            })
        }
    }
}

#[cfg(target_os = "linux")]
fn device_profile(path: &Path) -> Option<DeviceProfile> {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};

    let metadata = fs::metadata(path).ok()?;
    let number = if metadata.file_type().is_block_device() {
        metadata.rdev()
    } else {
        metadata.dev()
    };

    let major = (((number >> 8) & 0x0fff) | ((number >> 32) & 0xfffff000)) as u32;
    let minor = ((number & 0x00ff) | ((number >> 12) & 0xffffff00)) as u32;
    DeviceProfile::for_sysfs(Path::new("/sys"), major, minor)
}

#[cfg(not(target_os = "linux"))]
fn device_profile(_path: &Path) -> Option<DeviceProfile> {
    None
}

fn paired_profile(source: &Path, destination: &Path) -> DeviceProfile {
    let live = fs::read_to_string("/run/astra-live")
        .ok()
        .map(|value| PathBuf::from(value.trim()))
        .filter(|path| !path.as_os_str().is_empty());
    let source_profile = live
        .as_deref()
        .and_then(device_profile)
        .or_else(|| device_profile(source));
    let destination_profile = device_profile(destination);
    match (source_profile, destination_profile) {
        (Some(source), Some(destination)) => source.slower(destination),
        (Some(source), None) => source.slower(DeviceProfile::CONSERVATIVE),
        (None, Some(destination)) => destination.slower(DeviceProfile::CONSERVATIVE),
        (None, None) => DeviceProfile::CONSERVATIVE,
    }
}

#[derive(Default)]
struct Controller {
    healthy: u8,
}

impl Controller {
    fn observe(
        &mut self,
        current: u64,
        floor: u64,
        ceiling: u64,
        some_percent: f64,
        full_percent: f64,
    ) -> u64 {
        if some_percent >= 60.0 || full_percent >= 10.0 {
            self.healthy = 0;
            (current / 2).max(floor)
        } else if some_percent >= 20.0 || full_percent >= 3.0 {
            self.healthy = 0;
            (current * 3 / 4).max(floor)
        } else if some_percent < 5.0 && full_percent < 1.0 {
            self.healthy = self.healthy.saturating_add(1);
            if self.healthy >= HEALTHY_SAMPLES_TO_RAMP {
                self.healthy = 0;
                current.saturating_add(RAMP_STEP).min(ceiling)
            } else {
                current
            }
        } else {
            self.healthy = 0;
            current
        }
    }

    fn reset(&mut self) {
        self.healthy = 0;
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

/// A conservative per-copy rate controller. Missing PSI keeps the safe start
/// rate; it never turns the limiter off or assumes the storage is healthy.
pub(crate) struct Pacer {
    enabled: bool,
    previous: Totals,
    sampled_at: Instant,
    controller: Controller,
    current_rate: u64,
    floor: u64,
    ceiling: u64,
    next_deadline: Option<Instant>,
    _priority: IoPriorityGuard,
}

impl Pacer {
    pub(crate) fn new(source: &Path, destination: &Path, speed: CopySpeed) -> Self {
        let profile = paired_profile(source, destination);
        let (floor, ceiling) = match speed {
            CopySpeed::Quiet => (profile.start.min(2 * MIB), QUIET_MAX),
            CopySpeed::Adaptive => (profile.start, profile.ceiling),
            CopySpeed::Fast => (
                profile.start,
                profile.ceiling.saturating_mul(2).min(FAST_MAX),
            ),
        };
        let now = Instant::now();
        let previous = read_totals();

        Self {
            enabled: previous.is_some(),
            previous: previous.unwrap_or_default(),
            sampled_at: now,
            controller: Controller::default(),
            current_rate: floor.min(ceiling),
            floor: floor.min(ceiling),
            ceiling: ceiling.max(floor),
            next_deadline: None,
            _priority: IoPriorityGuard::lower(),
        }
    }

    pub(crate) fn pace(&mut self, bytes: usize) {
        self.sample();
        let now = Instant::now();
        let start = self
            .next_deadline
            .filter(|deadline| *deadline > now)
            .unwrap_or(now);
        let deadline =
            start + Duration::from_secs_f64(bytes as f64 / self.current_rate.max(1) as f64);

        if deadline > now {
            thread::sleep(deadline - now);
        }

        self.next_deadline = Some(deadline);
    }

    fn sample(&mut self) {
        if !self.enabled {
            return;
        }

        let now = Instant::now();
        let elapsed_time = now.duration_since(self.sampled_at);
        if elapsed_time < SAMPLE_INTERVAL {
            return;
        }

        let Some(current) = read_totals() else {
            self.enabled = false;
            self.controller.reset();
            self.current_rate = self.floor;
            self.next_deadline = None;
            return;
        };

        let elapsed = elapsed_time.as_micros().max(1) as f64;
        if current.some < self.previous.some || current.full < self.previous.full {
            self.controller.reset();
            self.current_rate = self.floor;
            self.previous = current;
            self.sampled_at = now;
            self.next_deadline = None;
            return;
        }

        let some = (current.some - self.previous.some) as f64 * 100.0 / elapsed;
        let full = (current.full - self.previous.full) as f64 * 100.0 / elapsed;
        self.current_rate =
            self.controller
                .observe(self.current_rate, self.floor, self.ceiling, some, full);

        self.previous = current;
        self.sampled_at = now;
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_totals, Controller, CopySpeed, DeviceProfile, Totals, MIB};
    use std::fs;
    use std::os::unix::fs::symlink;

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
    fn pressure_backs_off_immediately_and_only_ramps_after_clean_samples() {
        let floor = 3 * MIB;
        let ceiling = 24 * MIB;
        let mut controller = Controller::default();
        let mut rate = 8 * MIB;

        rate = controller.observe(rate, floor, ceiling, 35.0, 4.0);
        assert_eq!(rate, 6 * MIB);

        rate = controller.observe(rate, floor, ceiling, 70.0, 12.0);
        assert_eq!(rate, 3 * MIB);

        for _ in 0..4 {
            rate = controller.observe(rate, floor, ceiling, 0.0, 0.0);
        }
        assert_eq!(rate, floor);

        rate = controller.observe(rate, floor, ceiling, 0.0, 0.0);
        assert_eq!(rate, 5 * MIB);
    }

    #[test]
    fn no_pressure_spikes_are_required_before_recovery() {
        let mut controller = Controller::default();
        let mut rate = 4 * MIB;
        for _ in 0..4 {
            rate = controller.observe(rate, 3 * MIB, 20 * MIB, 0.0, 0.0);
        }
        assert_eq!(rate, 4 * MIB);
        rate = controller.observe(rate, 3 * MIB, 20 * MIB, 0.0, 0.0);
        assert_eq!(rate, 6 * MIB);
    }

    #[test]
    fn device_profile_uses_parent_disk_characteristics() {
        let root = std::env::temp_dir().join(format!("astra-psi-sysfs-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let disk = root.join("devices/pci/block/sda");
        fs::create_dir_all(disk.join("queue")).unwrap();
        fs::create_dir_all(root.join("dev/block")).unwrap();
        fs::write(disk.join("queue/rotational"), "1\n").unwrap();
        fs::write(disk.join("removable"), "0\n").unwrap();
        let partition = disk.join("sda1");
        fs::create_dir_all(&partition).unwrap();
        fs::write(partition.join("partition"), "1\n").unwrap();
        symlink(&partition, root.join("dev/block/8:1")).unwrap();

        let profile = DeviceProfile::for_sysfs(&root, 8, 1).unwrap();
        assert_eq!(profile.start, 4 * MIB);
        assert_eq!(profile.ceiling, 32 * MIB);
        let _ = fs::remove_dir_all(root);
    }

    #[test]
    fn speed_presets_remain_explicit() {
        assert_eq!(CopySpeed::default(), CopySpeed::Adaptive);
        assert_ne!(CopySpeed::Quiet, CopySpeed::Fast);
    }
}
