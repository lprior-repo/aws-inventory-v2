use std::time::Duration;

pub(super) struct Timeline {
    pub(super) startup: Duration,
    pub(super) active: Duration,
    pub(super) tail: Duration,
    pub(super) verification: Duration,
    total: Duration,
}

impl Timeline {
    pub(super) fn new(
        first_request: Duration,
        last_reply_ready: Duration,
        cli_report: Duration,
        sql_verified: Duration,
    ) -> Option<Self> {
        Some(Self {
            startup: first_request,
            active: last_reply_ready.checked_sub(first_request)?,
            tail: cli_report.checked_sub(last_reply_ready)?,
            verification: sql_verified.checked_sub(cli_report)?,
            total: sql_verified,
        })
    }

    pub(super) fn total(&self) -> Duration {
        self.total
    }
}

#[cfg(test)]
mod tests {
    use super::Timeline;
    use std::time::Duration;

    #[test]
    fn probe_stages_partition_wall_time() -> Result<(), &'static str> {
        let micros = Duration::from_micros;
        let timing = Timeline::new(micros(11), micros(55), micros(76), micros(80))
            .ok_or("ordered timeline rejected")?;
        assert_eq!(timing.startup, micros(11));
        assert_eq!(timing.active, micros(44));
        assert_eq!(timing.tail, micros(21));
        assert_eq!(timing.verification, micros(4));
        assert_eq!(timing.total(), micros(80));
        Ok(())
    }

    #[test]
    fn probe_stages_reject_invalid_checkpoint_order() {
        let micros = Duration::from_micros;
        for (first, last, report, verified) in [(5, 4, 7, 9), (4, 7, 6, 9), (4, 7, 9, 8)] {
            assert!(
                Timeline::new(
                    micros(first),
                    micros(last),
                    micros(report),
                    micros(verified)
                )
                .is_none()
            );
        }
    }
}
