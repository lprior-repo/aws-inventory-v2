use std::num::NonZeroUsize;

use super::{
    FALLBACK_PAGE_MEMORY, HostMemory, MemoryReadings, MemorySource, Parallelism, cgroup_v2_path,
    resolve_account_workers,
};

fn memory_from(
    meminfo: Option<&str>,
    cgroup_max: Option<&str>,
    cgroup_current: Option<&str>,
) -> HostMemory {
    HostMemory::from_readings(MemoryReadings {
        meminfo,
        cgroup_max,
        cgroup_current,
    })
}

#[test]
fn headroom_reserves_three_bytes_per_complete_four_byte_group() {
    const CASES: [(u64, u64); 9] = [
        (0, 0),
        (1, 0),
        (3, 0),
        (4, 3),
        (5, 3),
        (7, 3),
        (8, 6),
        (12, 9),
        (u64::MAX, 13_835_058_055_282_163_709),
    ];
    for (max, expected) in CASES {
        let max_text = max.to_string();
        assert_eq!(
            memory_from(None, Some(max_text.as_str()), None),
            HostMemory {
                bytes: expected,
                source: MemorySource::Cgroup
            }
        );
    }
}

#[test]
fn overcommitted_cgroup_collapses_to_zero_headroom() {
    const HOST_KIB: &str = "MemAvailable: 1024 kB\n";
    const CASES: [(&str, &str); 3] = [
        ("1048576", "1048577"),
        ("100", "18446744073709551615"),
        ("0", "0"),
    ];
    for (max, current) in CASES {
        assert_eq!(
            memory_from(Some(HOST_KIB), Some(max), Some(current)),
            HostMemory {
                bytes: 0,
                source: MemorySource::Cgroup
            }
        );
    }
}

#[test]
fn cgroup_only_wins_when_strictly_below_host_memory() {
    const HOST_KIB: &str = "MemAvailable: 1024 kB\n";
    const CASES: [(&str, &str, MemorySource, u64); 3] = [
        ("1048576", "0", MemorySource::MemAvailable, 786_432),
        ("1048577", "0", MemorySource::MemAvailable, 786_432),
        ("1048575", "0", MemorySource::Cgroup, 786_429),
    ];
    for (max, current, source, bytes) in CASES {
        assert_eq!(
            memory_from(Some(HOST_KIB), Some(max), Some(current)),
            HostMemory { bytes, source }
        );
    }
}

#[test]
fn malformed_meminfo_falls_back_and_the_largest_kib_value_survives() {
    const REJECTED: [&str; 7] = [
        "",
        "MemTotal: 100 kB\n",
        "MemAvailable: abc kB\n",
        "MemAvailable: -1 kB\n",
        "MemAvailable:\n",
        " MemAvailable: 8 kB\n",
        "MemAvailable: 18014398509481984 kB\n",
    ];
    for meminfo in REJECTED {
        assert_eq!(
            memory_from(Some(meminfo), None, None),
            HostMemory {
                bytes: FALLBACK_PAGE_MEMORY,
                source: MemorySource::Fallback
            }
        );
    }
    let largest = memory_from(Some("MemAvailable: 18014398509481983 kB\n"), None, None);
    assert_eq!(
        largest,
        HostMemory {
            bytes: 13_835_058_055_282_162_944,
            source: MemorySource::MemAvailable
        }
    );
}

#[test]
fn unified_hierarchy_entry_takes_the_first_zero_line() {
    const CASES: [(&str, Option<&str>); 5] = [
        ("0::/\n", Some("/")),
        ("0::\n", Some("")),
        ("0::/a.scope\n0::/b.scope\n", Some("/a.scope")),
        ("1:name=systemd:/init.scope\n", None),
        (
            "12::/later.scope\n0::/unified.scope\n",
            Some("/unified.scope"),
        ),
    ];
    for (cgroup, expected) in CASES {
        assert_eq!(cgroup_v2_path(cgroup), expected);
    }
}

#[test]
fn explicit_worker_requests_bypass_machine_clamping() -> Result<(), Box<dyn std::error::Error>> {
    let machine =
        Parallelism::Measured(NonZeroUsize::new(2).ok_or("machine parallelism must be nonzero")?);
    const REQUESTS: [usize; 3] = [0, 1, usize::MAX];
    for requested in REQUESTS {
        assert_eq!(resolve_account_workers(Some(requested), machine), requested);
        assert_eq!(
            resolve_account_workers(Some(requested), Parallelism::Unavailable),
            requested
        );
    }
    assert_eq!(resolve_account_workers(None, machine), 2);
    assert_eq!(resolve_account_workers(None, Parallelism::Unavailable), 1);
    Ok(())
}

#[test]
fn cgroup_usage_is_subtracted_before_comparison_and_rounding() {
    for (limit, used, bytes, source) in [
        (" 2048\n", "1025\n", 765, MemorySource::Cgroup),
        ("2048", "1024", 768, MemorySource::MemAvailable),
        ("100", "invalid", 75, MemorySource::Cgroup),
        ("max", "100", 768, MemorySource::MemAvailable),
    ] {
        assert_eq!(
            memory_from(Some("MemAvailable: 1 kB"), Some(limit), Some(used)),
            HostMemory { bytes, source }
        );
    }
}
