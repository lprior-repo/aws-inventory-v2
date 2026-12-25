use std::num::NonZeroUsize;

use serde::Serialize;

/// Page memory used when neither `/proc/meminfo` nor a cgroup v2 ceiling is readable.
pub const FALLBACK_PAGE_MEMORY: u64 = 17_179_869_184;

/// Machine facts that resolve host-derived budget defaults.
///
/// Built once by the [`Host::probe`] action at process start, or from fixed
/// values; budget calculations only ever receive the value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Host {
    pub memory: HostMemory,
    pub parallelism: Parallelism,
}

/// Logical CPUs available to this process, as reported by the platform.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Parallelism {
    Measured(NonZeroUsize),
    /// The platform could not report parallelism; one worker is used.
    Unavailable,
}

/// Page memory available to this process, keeping a quarter as headroom.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct HostMemory {
    pub bytes: u64,
    pub source: MemorySource,
}

/// Which reading bounded [`HostMemory::bytes`]; `Fallback` means neither was readable.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MemorySource {
    Cgroup,
    MemAvailable,
    Fallback,
}

/// Raw procfs/cgroupfs text. `None` marks a file that does not exist on this
/// host (non-Linux, cgroup v1, no memory controller); the resulting
/// [`MemorySource`] records which readings were usable.
#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryReadings<'a> {
    pub meminfo: Option<&'a str>,
    pub cgroup_max: Option<&'a str>,
    pub cgroup_current: Option<&'a str>,
}

impl Host {
    /// Action: reads `/proc/meminfo`, this process's cgroup v2 memory files,
    /// and `available_parallelism`.
    pub fn probe() -> Self {
        let meminfo = read_optional(std::path::Path::new("/proc/meminfo"));
        let cgroup_dir = read_optional(std::path::Path::new("/proc/self/cgroup"))
            .as_deref()
            .and_then(cgroup_v2_path)
            .map(|path| std::path::Path::new("/sys/fs/cgroup").join(path.trim_start_matches('/')));
        let cgroup_max = cgroup_dir
            .as_ref()
            .and_then(|dir| read_optional(&dir.join("memory.max")));
        let cgroup_current = cgroup_dir
            .as_ref()
            .and_then(|dir| read_optional(&dir.join("memory.current")));
        Self {
            memory: HostMemory::from_readings(MemoryReadings {
                meminfo: meminfo.as_deref(),
                cgroup_max: cgroup_max.as_deref(),
                cgroup_current: cgroup_current.as_deref(),
            }),
            parallelism: machine_parallelism(),
        }
    }
}

impl HostMemory {
    /// The smaller of `MemAvailable` and the cgroup room (`memory.max - memory.current`),
    /// scaled to three quarters; [`FALLBACK_PAGE_MEMORY`] when neither parses.
    #[must_use]
    pub fn from_readings(readings: MemoryReadings<'_>) -> Self {
        let host = readings.meminfo.and_then(mem_available_bytes);
        let cgroup = cgroup_room(readings.cgroup_max, readings.cgroup_current);
        match (host, cgroup) {
            (Some(host), Some(cgroup)) if cgroup < host => headroom(cgroup, MemorySource::Cgroup),
            (Some(host), _) => headroom(host, MemorySource::MemAvailable),
            (None, Some(cgroup)) => headroom(cgroup, MemorySource::Cgroup),
            (None, None) => Self {
                bytes: FALLBACK_PAGE_MEMORY,
                source: MemorySource::Fallback,
            },
        }
    }
}

/// Action: logical CPUs available to this process.
#[must_use]
pub fn machine_parallelism() -> Parallelism {
    match std::thread::available_parallelism() {
        Ok(cpus) => Parallelism::Measured(cpus),
        Err(_) => Parallelism::Unavailable,
    }
}

/// Account execution workers: the operator's explicit count, else one per logical CPU.
#[must_use]
pub fn resolve_account_workers(requested: Option<usize>, machine: Parallelism) -> usize {
    match (requested, machine) {
        (Some(workers), _) => workers,
        (None, Parallelism::Measured(cpus)) => cpus.get(),
        (None, Parallelism::Unavailable) => 1,
    }
}

/// A missing or unreadable file is an expected host shape, not a failure:
/// callers fall back and record the fallback in [`MemorySource`].
fn read_optional(path: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

fn headroom(bytes: u64, source: MemorySource) -> HostMemory {
    HostMemory {
        bytes: bytes.saturating_div(4).saturating_mul(3),
        source,
    }
}

fn mem_available_bytes(meminfo: &str) -> Option<u64> {
    meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemAvailable:"))
        .and_then(|value| value.split_whitespace().next()?.parse::<u64>().ok())
        .and_then(|kib| kib.checked_mul(1024))
}

fn cgroup_v2_path(cgroup: &str) -> Option<&str> {
    cgroup.lines().find_map(|line| line.strip_prefix("0::"))
}

/// Room available under the cgroup ceiling. With a numeric `memory.max` but a
/// missing or unparseable `memory.current`, the limit itself is the room.
/// `None` when the cgroup has no memory ceiling (`max`).
fn cgroup_room(max: Option<&str>, current: Option<&str>) -> Option<u64> {
    let max = max?.trim().parse::<u64>().ok()?;
    let room = match current {
        Some(current) => current
            .trim()
            .parse::<u64>()
            .map_or(max, |used| max.saturating_sub(used)),
        None => max,
    };
    Some(room)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEMINFO: &str = "MemTotal: 9 kB\nMemAvailable:    1048576 kB\n";

    #[test]
    fn cgroup_room_below_host_memory_bounds_the_budget() {
        let memory = HostMemory::from_readings(MemoryReadings {
            meminfo: Some(MEMINFO),
            cgroup_max: Some("536870912\n"),
            cgroup_current: Some("268435456\n"),
        });
        assert_eq!(
            memory,
            HostMemory {
                bytes: 201_326_592,
                source: MemorySource::Cgroup
            }
        );
    }

    #[test]
    fn unlimited_cgroup_uses_mem_available() {
        let memory = HostMemory::from_readings(MemoryReadings {
            meminfo: Some(MEMINFO),
            cgroup_max: Some("max\n"),
            cgroup_current: Some("1\n"),
        });
        assert_eq!(
            memory,
            HostMemory {
                bytes: 805_306_368,
                source: MemorySource::MemAvailable
            }
        );
    }

    #[test]
    fn cgroup_limit_holds_when_current_is_unreadable() {
        for current in [None, Some("garbage\n")] {
            assert_eq!(
                HostMemory::from_readings(MemoryReadings {
                    meminfo: Some(MEMINFO),
                    cgroup_max: Some("536870912\n"),
                    cgroup_current: current,
                }),
                HostMemory {
                    bytes: 402_653_184,
                    source: MemorySource::Cgroup
                }
            );
        }
        assert_eq!(
            HostMemory::from_readings(MemoryReadings {
                meminfo: Some(MEMINFO),
                cgroup_max: Some("max\n"),
                cgroup_current: None,
            }),
            HostMemory {
                bytes: 805_306_368,
                source: MemorySource::MemAvailable
            }
        );
    }

    #[test]
    fn unreadable_host_reports_the_fallback() {
        assert_eq!(
            HostMemory::from_readings(MemoryReadings::default()),
            HostMemory {
                bytes: FALLBACK_PAGE_MEMORY,
                source: MemorySource::Fallback
            }
        );
    }

    #[test]
    fn cgroup_path_is_the_unified_hierarchy_entry() {
        assert_eq!(
            cgroup_v2_path("1:cpu:/legacy\n0::/user.slice/run.scope\n"),
            Some("/user.slice/run.scope")
        );
    }

    #[test]
    fn explicit_workers_override_machine_parallelism() -> Result<(), &'static str> {
        let machine = Parallelism::Measured(NonZeroUsize::new(12).ok_or("zero")?);
        assert_eq!(resolve_account_workers(Some(3), machine), 3);
        assert_eq!(resolve_account_workers(None, machine), 12);
        assert_eq!(resolve_account_workers(None, Parallelism::Unavailable), 1);
        Ok(())
    }
}
