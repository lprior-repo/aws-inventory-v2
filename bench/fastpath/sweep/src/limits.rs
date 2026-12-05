//! Process limits. Every chain holds a socket, so the open-file soft limit
//! (often 1024 on Linux) caps concurrency long before the hardware does.

use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};

/// macOS refuses an open-file soft limit above `OPEN_MAX` (`sys/syslimits.h`).
const OPEN_MAX_MACOS: u64 = 10_240;
/// Ceiling used when the hard limit is "unlimited". Raising it further is pointless:
/// the kernel caps descriptors by `nr_open`, and the database and TLS need some too.
/// On macOS the ceiling is `OPEN_MAX`, because a higher `setrlimit` fails with EINVAL.
const UNLIMITED_CAP: u64 = if cfg!(target_os = "macos") {
    OPEN_MAX_MACOS
} else {
    1 << 20
};

/// Raises the soft open-file limit to the hard limit and returns the soft limit in
/// effect. `None` when the limit cannot be read, in which case no clamp applies.
/// A failed raise keeps the old soft limit, which is then returned.
pub fn raise_open_file_limit() -> Option<u64> {
    let current = getrlimit(Resource::Nofile);
    let soft = current.current;
    let target = match current.maximum {
        Some(hard) => hard,
        None => UNLIMITED_CAP,
    };
    if soft.is_some_and(|s| s >= target) {
        return soft;
    }
    let raised = setrlimit(
        Resource::Nofile,
        Rlimit {
            current: Some(target),
            maximum: current.maximum,
        },
    );
    match raised {
        Ok(()) => Some(target),
        Err(_) => soft,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_open_file_limit_is_readable_and_never_lowered() {
        let before = getrlimit(Resource::Nofile).current;
        let after = raise_open_file_limit();
        if let (Some(b), Some(a)) = (before, after) {
            assert!(a >= b, "soft limit went from {b} to {a}");
        }
        // Raising again is a no-op that reports the same limit.
        assert_eq!(raise_open_file_limit(), after);
    }
}
