#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceWait {
    pub service: String,
    pub ready: u64,
    pub leased: u64,
    pub finished: u64,
}

impl ServiceWait {
    #[must_use]
    pub fn pending(&self) -> u64 {
        self.ready.saturating_add(self.leased)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScanOutcome {
    Running,
    Completed { ended_at_ms: i64 },
    EndedIncomplete { ended_at_ms: i64 },
}

impl ScanOutcome {
    #[must_use]
    pub fn ended_at_ms(&self) -> Option<i64> {
        match self {
            Self::Running => None,
            Self::Completed { ended_at_ms } | Self::EndedIncomplete { ended_at_ms } => {
                Some(*ended_at_ms)
            }
        }
    }

    #[must_use]
    pub fn is_ended(&self) -> bool {
        self.ended_at_ms().is_some()
    }

    #[must_use]
    pub fn is_completed(&self) -> bool {
        matches!(self, Self::Completed { .. })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanProgress {
    pub sweep_id: String,
    pub account: String,
    pub started_at_ms: i64,
    pub outcome: ScanOutcome,
    pub ready: u64,
    pub leased: u64,
    pub finished: u64,
    pub waiting_services: u64,
    pub services: Vec<ServiceWait>,
}

impl ScanProgress {
    pub const MAX_SERVICES: usize = 6;

    #[must_use]
    pub fn total(&self) -> u64 {
        self.ready
            .saturating_add(self.leased)
            .saturating_add(self.finished)
    }

    #[must_use]
    pub fn pending(&self) -> u64 {
        self.ready.saturating_add(self.leased)
    }

    #[must_use]
    pub fn ended_at_ms(&self) -> Option<i64> {
        self.outcome.ended_at_ms()
    }

    #[must_use]
    pub fn elapsed_ms(&self, now_ms: i64) -> i64 {
        self.ended_at_ms()
            .unwrap_or(now_ms)
            .saturating_sub(self.started_at_ms)
            .max(0)
    }

    #[must_use]
    pub fn total_still_growing(&self, previous_known_total: Option<u64>) -> bool {
        previous_known_total.is_some_and(|previous| self.total() > previous)
    }

    #[must_use]
    pub fn headline_growing(&self, now_ms: i64, previous_known_total: Option<u64>) -> String {
        self.headline_growing_grown(now_ms, self.total_still_growing(previous_known_total))
    }

    #[must_use]
    pub fn headline_growing_grown(&self, now_ms: i64, grown: bool) -> String {
        if self.outcome.is_ended() {
            return self.ended_headline(now_ms);
        }
        if self.pending() == 0 {
            return format!(
                "All planned checks finished in {}",
                duration(self.elapsed_ms(now_ms))
            );
        }
        if grown {
            format!(
                "Scan in progress · {} of {} done · {} remaining (total still growing)",
                grouped(self.finished),
                grouped(self.total()),
                grouped(self.pending())
            )
        } else {
            format!(
                "Scan in progress · {} of {} done · {} remaining",
                grouped(self.finished),
                grouped(self.total()),
                grouped(self.pending())
            )
        }
    }

    #[must_use]
    fn ended_headline(&self, now_ms: i64) -> String {
        let elapsed = duration(self.elapsed_ms(now_ms));
        let base = match self.outcome {
            ScanOutcome::Completed { .. } => format!("Scan finished in {elapsed}"),
            ScanOutcome::EndedIncomplete { .. } => {
                format!("Scan ended incomplete in {elapsed}")
            }
            ScanOutcome::Running => format!("All planned checks finished in {elapsed}"),
        };
        if self.pending() == 0 {
            base
        } else {
            format!("{base} · {} remaining", grouped(self.pending()))
        }
    }

    #[must_use]
    pub fn percent_done(&self) -> Option<u32> {
        let percent = u128::from(self.finished)
            .checked_mul(100)?
            .checked_div(u128::from(self.total()))?;
        u32::try_from(percent).ok()
    }

    #[must_use]
    pub fn headline(&self, now_ms: i64) -> String {
        if self.outcome.is_ended() {
            return self.ended_headline(now_ms);
        }
        let elapsed = duration(self.elapsed_ms(now_ms));
        if self.pending() == 0 {
            format!("All planned checks finished in {elapsed}")
        } else if let Some(percent) = self.percent_done() {
            format!("Scan in progress · {percent}% complete · {elapsed} elapsed")
        } else {
            format!("Scan in progress · {elapsed} elapsed")
        }
    }

    #[must_use]
    pub fn counts_line(&self) -> String {
        if self.pending() == 0 {
            return format!("{} checks done", grouped(self.total()));
        }
        format!(
            "{} of {} checks done · {} remaining ({} ready, {} leased)",
            grouped(self.finished),
            grouped(self.total()),
            grouped(self.pending()),
            grouped(self.ready),
            grouped(self.leased)
        )
    }

    #[must_use]
    pub fn waiting_summary(&self) -> Option<String> {
        if self.outcome.is_ended() || self.pending() == 0 || self.services.is_empty() {
            return None;
        }
        let mut text = String::from("Waiting on");
        let mut remaining = self.waiting_services;
        for (index, wait) in self.services.iter().take(3).enumerate() {
            remaining = remaining.saturating_sub(1);
            text.push_str(if index == 0 { " " } else { ", " });
            text.push_str(&wait.service);
            text.push_str(" (");
            text.push_str(&wait_detail(wait));
            text.push(')');
        }
        if remaining != 0 {
            text.push_str(" · +");
            text.push_str(&grouped(remaining));
            text.push_str(" more service(s)");
        }
        Some(text)
    }
}

fn wait_detail(wait: &ServiceWait) -> String {
    match (wait.ready, wait.leased) {
        (0, leased) => format!("{} leased", grouped(leased)),
        (ready, 0) => format!("{} ready", grouped(ready)),
        (ready, leased) => format!(
            "{}: {} ready, {} leased",
            grouped(wait.pending()),
            grouped(ready),
            grouped(leased)
        ),
    }
}

#[must_use]
pub fn duration(ms: i64) -> String {
    let seconds = u64::try_from(ms / 1_000).unwrap_or(0);
    let hours = seconds / 3_600;
    let minutes = (seconds % 3_600) / 60;
    let seconds = seconds % 60;
    if hours != 0 {
        format!("{hours}h {minutes:02}m")
    } else if minutes != 0 {
        format!("{minutes}m {seconds:02}s")
    } else {
        format!("{seconds}s")
    }
}

#[must_use]
pub fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && digits.len().saturating_sub(index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn progress() -> ScanProgress {
        ScanProgress {
            sweep_id: "s".to_owned(),
            account: "111111111111".to_owned(),
            started_at_ms: 1_000,
            outcome: ScanOutcome::Running,
            ready: 8_900,
            leased: 28,
            finished: 34_216,
            waiting_services: 4,
            services: vec![
                ServiceWait {
                    service: "lambda".to_owned(),
                    ready: 3_400,
                    leased: 12,
                    finished: 1_000,
                },
                ServiceWait {
                    service: "ec2".to_owned(),
                    ready: 1_200,
                    leased: 0,
                    finished: 500,
                },
            ],
        }
    }

    #[test]
    fn running_progress_reports_counts_elapsed_and_waiters() {
        let progress = progress();
        assert_eq!(progress.total(), 43_144);
        assert_eq!(progress.pending(), 8_928);
        assert_eq!(progress.percent_done(), Some(79));
        assert_eq!(
            progress.headline(1_000 + 12 * 60 * 1_000 + 3_000),
            "Scan in progress · 79% complete · 12m 03s elapsed"
        );
        assert_eq!(
            progress.counts_line(),
            "34,216 of 43,144 checks done · 8,928 remaining (8,900 ready, 28 leased)"
        );
        assert_eq!(
            progress.waiting_summary().as_deref(),
            Some(
                "Waiting on lambda (3,412: 3,400 ready, 12 leased), ec2 (1,200 ready) · +2 more service(s)"
            )
        );
    }

    #[test]
    fn finished_progress_freezes_elapsed_and_hides_waiters() {
        let mut progress = progress();
        progress.finished = progress.total();
        progress.ready = 0;
        progress.leased = 0;
        progress.outcome = ScanOutcome::Completed { ended_at_ms: 1_000 + 90_000 };
        assert_eq!(progress.headline(9_000_000), "Scan finished in 1m 30s");
        assert_eq!(progress.counts_line(), "43,144 checks done");
        assert_eq!(progress.waiting_summary(), None);
    }

    #[test]
    fn duration_scales_and_elapsed_never_goes_backwards() {
        assert_eq!(duration(0), "0s");
        assert_eq!(duration(59_999), "59s");
        assert_eq!(duration(61_000), "1m 01s");
        assert_eq!(duration(3_723_000), "1h 02m");
        let mut progress = progress();
        progress.started_at_ms = 5_000;
        assert_eq!(progress.elapsed_ms(4_000), 0);
        progress.outcome = ScanOutcome::Completed { ended_at_ms: 9_000 };
        assert_eq!(progress.elapsed_ms(100), 4_000);
    }

    #[test]
    fn ended_incomplete_reports_ended_incomplete_headline() {
        let mut progress = progress();
        progress.ready = 0;
        progress.leased = 0;
        progress.finished = progress.total();
        progress.outcome = ScanOutcome::EndedIncomplete { ended_at_ms: 1_000 + 90_000 };
        assert_eq!(progress.headline(9_000_000), "Scan ended incomplete in 1m 30s");
        assert_eq!(progress.headline_growing(9_000_000, None), "Scan ended incomplete in 1m 30s");
        assert_eq!(progress.waiting_summary(), None);
    }

    #[test]
    fn running_reports_all_planned_checks_finished_when_pending_is_zero() {
        let mut progress = progress();
        progress.ready = 0;
        progress.leased = 0;
        progress.finished = 0;
        progress.waiting_services = 0;
        progress.services.clear();
        assert_eq!(progress.headline(2_000), "All planned checks finished in 1s");
    }

    #[test]
    fn empty_services_waiting_summary_is_none() {
        let mut progress = progress();
        progress.services.clear();
        assert_eq!(progress.waiting_summary(), None);
    }

    #[test]
    fn ended_incomplete_with_pending_work_reports_ended_incomplete() {
        let mut progress = progress();
        progress.outcome = ScanOutcome::EndedIncomplete { ended_at_ms: 1_000 + 90_000 };
        assert_eq!(
            progress.headline(9_000_000),
            "Scan ended incomplete in 1m 30s · 8,928 remaining"
        );
        assert_eq!(
            progress.headline_growing(9_000_000, None),
            "Scan ended incomplete in 1m 30s · 8,928 remaining"
        );
    }

    #[test]
    fn empty_queue_reports_done_without_a_percentage() {
        let mut progress = progress();
        progress.ready = 0;
        progress.leased = 0;
        progress.finished = 0;
        progress.waiting_services = 0;
        progress.services.clear();
        assert_eq!(progress.percent_done(), None);
        assert_eq!(
            progress.headline(2_000),
            "All planned checks finished in 1s"
        );
        assert_eq!(progress.counts_line(), "0 checks done");
    }
}
