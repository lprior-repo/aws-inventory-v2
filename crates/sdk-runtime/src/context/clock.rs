use std::sync::atomic::{AtomicI64, Ordering};
use std::time::{Duration, SystemTime};

const TOLERATED_SKEW_MS: u64 = 4 * 60 * 1_000;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ClockOffset(i64);

impl ClockOffset {
    #[must_use]
    pub fn now(self) -> SystemTime {
        self.apply(SystemTime::now())
    }

    fn apply(self, local: SystemTime) -> SystemTime {
        let distance = Duration::from_millis(self.0.unsigned_abs());
        let shifted = if self.0 < 0 {
            local.checked_sub(distance)
        } else {
            local.checked_add(distance)
        };
        match shifted {
            Some(time) => time,
            None => local,
        }
    }

    fn between(local: SystemTime, server: SystemTime) -> Option<Self> {
        let millis = |distance: Duration| i64::try_from(distance.as_millis()).ok();
        match server.duration_since(local) {
            Ok(ahead) => millis(ahead).map(Self),
            Err(behind) => millis(behind.duration())
                .and_then(i64::checked_neg)
                .map(Self),
        }
    }
}

#[derive(Default)]
pub(super) struct ServerClock(AtomicI64);

impl ServerClock {
    pub(super) fn offset(&self) -> ClockOffset {
        ClockOffset(self.0.load(Ordering::Relaxed))
    }

    pub(super) fn observe(&self, date: Option<&str>, local: SystemTime) {
        let Some(server) = date.and_then(|parsed_date| httpdate::parse_http_date(parsed_date).ok())
        else {
            return;
        };
        let Some(measured) = ClockOffset::between(local, server) else {
            return;
        };
        if measured.0.abs_diff(self.offset().0) >= TOLERATED_SKEW_MS {
            self.0.store(measured.0, Ordering::Relaxed);
        }
    }
}

#[cfg(test)]
#[allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate clock errors with `?`"
)]
mod tests {
    use super::*;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn local() -> TestResult<SystemTime> {
        Ok(httpdate::parse_http_date("Thu, 01 Oct 2026 12:00:00 GMT")?)
    }

    #[test]
    fn only_a_large_skew_moves_the_signing_time_and_recovery_moves_it_back() -> TestResult {
        let clock = ServerClock::default();
        let local = local()?;
        for (date, signed_at) in [
            (None, "Thu, 01 Oct 2026 12:00:00 GMT"),
            (Some("not a date"), "Thu, 01 Oct 2026 12:00:00 GMT"),
            (
                Some("Thu, 01 Oct 2026 12:03:59 GMT"),
                "Thu, 01 Oct 2026 12:00:00 GMT",
            ),
            (
                Some("Thu, 01 Oct 2026 12:20:00 GMT"),
                "Thu, 01 Oct 2026 12:20:00 GMT",
            ),
            (
                Some("Thu, 01 Oct 2026 12:20:05 GMT"),
                "Thu, 01 Oct 2026 12:20:00 GMT",
            ),
            (
                Some("Thu, 01 Oct 2026 11:30:00 GMT"),
                "Thu, 01 Oct 2026 11:30:00 GMT",
            ),
            (
                Some("Thu, 01 Oct 2026 12:00:00 GMT"),
                "Thu, 01 Oct 2026 12:00:00 GMT",
            ),
        ] {
            clock.observe(date, local);
            assert_eq!(
                httpdate::fmt_http_date(clock.offset().apply(local)),
                signed_at,
                "{date:?}"
            );
        }
        Ok(())
    }
}
