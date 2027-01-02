use std::fmt::Write as _;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceWait {
    pub service: String,
    pub ready: u64,
    pub leased: u64,
    pub finished: u64,
}

impl ServiceWait {
    pub fn pending(&self) -> u64 {
        self.ready.saturating_add(self.leased)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScanProgress {
    pub sweep_id: String,
    pub account: String,
    pub started_at_ms: i64,
    pub ended_at_ms: Option<i64>,
    pub ready: u64,
    pub leased: u64,
    pub finished: u64,
    pub waiting_services: u64,
    pub services: Vec<ServiceWait>,
}

impl ScanProgress {
    pub const MAX_SERVICES: usize = 6;

    pub fn total(&self) -> u64 {
        self.ready
            .saturating_add(self.leased)
            .saturating_add(self.finished)
    }

    pub fn pending(&self) -> u64 {
        self.ready.saturating_add(self.leased)
    }

    pub fn elapsed_ms(&self, now_ms: i64) -> i64 {
        self.ended_at_ms
            .unwrap_or(now_ms)
            .saturating_sub(self.started_at_ms)
            .max(0)
    }

    pub fn percent_done(&self) -> Option<u32> {
        let total = self.total();
        (total != 0).then(|| ((self.finished as u128 * 100) / total as u128) as u32)
    }

    pub fn headline(&self, now_ms: i64) -> String {
        let elapsed = duration(self.elapsed_ms(now_ms));
        if self.pending() == 0 {
            if self.ended_at_ms.is_some() {
                format!("Scan finished in {elapsed}")
            } else {
                format!("All planned checks finished in {elapsed}")
            }
        } else if let Some(percent) = self.percent_done() {
            format!("Scan in progress · {percent}% complete · {elapsed} elapsed")
        } else {
            format!("Scan in progress · {elapsed} elapsed")
        }
    }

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

    pub fn waiting_summary(&self) -> Option<String> {
        if self.pending() == 0 {
            return None;
        }
        let mut text = String::from("Waiting on");
        let mut remaining = self.waiting_services;
        for (index, wait) in self.services.iter().take(3).enumerate() {
            remaining = remaining.saturating_sub(1);
            let separator = if index == 0 { " " } else { ", " };
            let _ = write!(text, "{separator}{} ({})", wait.service, wait_detail(wait));
        }
        if remaining != 0 {
            let _ = write!(text, " · +{} more service(s)", grouped(remaining));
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

pub fn duration(ms: i64) -> String {
    let seconds = (ms / 1_000).max(0) as u64;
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

pub fn grouped(count: u64) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len().saturating_add(digits.len() / 3));
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && digits.len().saturating_sub(index) % 3 == 0 {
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
            ended_at_ms: None,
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
        progress.ended_at_ms = Some(1_000 + 90_000);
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
        progress.ended_at_ms = Some(9_000);
        assert_eq!(progress.elapsed_ms(100), 4_000);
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
