use std::num::NonZeroUsize;

use serde::Serialize;

pub const FALLBACK_PAGE_MEMORY: u64 = 17_179_869_184;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Host {
    pub memory: HostMemory,
    pub parallelism: Parallelism,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Parallelism {
    Measured(NonZeroUsize),
    Unavailable,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub struct HostMemory {
    pub bytes: u64,
    pub source: MemorySource,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum MemorySource {
    Cgroup,
    MemAvailable,
    Fallback,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct MemoryReadings<'a> {
    pub meminfo: Option<&'a str>,
    pub cgroup_max: Option<&'a str>,
    pub cgroup_current: Option<&'a str>,
}

impl Host {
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
    #[must_use]
    pub fn from_readings(readings: MemoryReadings<'_>) -> Self {
        let host = readings.meminfo.and_then(mem_available_bytes);
        let cgroup = cgroup_room(readings.cgroup_max, readings.cgroup_current);
        match (host, cgroup) {
            (Some(present_host), Some(present_cgroup)) if present_cgroup < present_host => {
                headroom(present_cgroup, MemorySource::Cgroup)
            }
            (Some(present_host), _) => headroom(present_host, MemorySource::MemAvailable),
            (None, Some(present_cgroup)) => headroom(present_cgroup, MemorySource::Cgroup),
            (None, None) => Self {
                bytes: FALLBACK_PAGE_MEMORY,
                source: MemorySource::Fallback,
            },
        }
    }
}

#[must_use]
pub fn machine_parallelism() -> Parallelism {
    std::thread::available_parallelism().map_or(Parallelism::Unavailable, Parallelism::Measured)
}

#[must_use]
pub const fn resolve_account_workers(requested: Option<usize>, machine: Parallelism) -> usize {
    match (requested, machine) {
        (Some(workers), _) => workers,
        (None, Parallelism::Measured(cpus)) => cpus.get(),
        (None, Parallelism::Unavailable) => 1,
    }
}

fn read_optional(path: &std::path::Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

const fn headroom(bytes: u64, source: MemorySource) -> HostMemory {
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

fn cgroup_room(max: Option<&str>, current: Option<&str>) -> Option<u64> {
    let parsed_max = match max?.trim().parse::<u64>() {
        Ok(parsed) => parsed,
        Err(_) => return None,
    };
    let room = current.map_or(parsed_max, |present_current| {
        match present_current.trim().parse::<u64>() {
            Ok(used) => parsed_max.saturating_sub(used),
            Err(_) => parsed_max,
        }
    });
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

#[cfg(test)]
mod invariant_tests;
