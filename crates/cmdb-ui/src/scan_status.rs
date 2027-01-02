use inventory_read::ScanProgress;

#[derive(Default)]
pub struct ScanStatusPanel {
    pub headline: String,
    pub counts: String,
    pub wait: String,
    previous_known_total: Option<u64>,
    sweep_id: Option<String>,
    grown_in_sweep: bool,
}

impl ScanStatusPanel {
    pub fn apply(&mut self, scan: &ScanProgress, now_ms: i64) -> &mut Self {
        if self.sweep_id.as_deref() != Some(scan.sweep_id.as_str()) {
            self.sweep_id = Some(scan.sweep_id.clone());
            self.previous_known_total = None;
            self.grown_in_sweep = false;
        }
        let grown = self.grown_in_sweep || scan.total_still_growing(self.previous_known_total);
        self.headline = if grown {
            scan.headline_growing(now_ms)
        } else {
            scan.headline(now_ms)
        };
        self.counts = scan.counts_line();
        self.wait = scan.waiting_summary().unwrap_or_default();
        self.grown_in_sweep = grown;
        self.previous_known_total = Some(scan.total());
        self
    }

    pub fn clear(&mut self) {
        self.headline.clear();
        self.counts.clear();
        self.wait.clear();
        self.previous_known_total = None;
        self.sweep_id = None;
        self.grown_in_sweep = false;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scan(ready: u64, leased: u64, finished: u64) -> ScanProgress {
        ScanProgress {
            sweep_id: "s".to_owned(),
            account: "111111111111".to_owned(),
            started_at_ms: 1_000,
            outcome: inventory_read::ScanOutcome::Running,
            ready,
            leased,
            finished,
            waiting_services: 1,
            services: vec![inventory_read::ServiceWait {
                service: "lambda".to_owned(),
                ready,
                leased,
                finished,
            }],
        }
    }

    fn scan_in_sweep(sweep: &str, ready: u64, leased: u64, finished: u64) -> ScanProgress {
        let mut scan = scan(ready, leased, finished);
        scan.sweep_id = sweep.to_owned();
        scan
    }

    #[test]
    fn new_sweep_with_larger_total_is_not_still_growing() {
        let mut panel = ScanStatusPanel::default();
        panel.apply(&scan_in_sweep("a", 10, 5, 100), 2_000);
        panel.apply(&scan_in_sweep("b", 20, 5, 110), 3_000);
        assert_eq!(
            panel.headline,
            "Scan in progress · 81% complete · 2s elapsed"
        );
    }

    #[test]
    fn growth_followed_by_unchanged_total_stays_growing() {
        let mut panel = ScanStatusPanel::default();
        panel.apply(&scan(10, 5, 100), 2_000);
        panel.apply(&scan(20, 5, 110), 3_000);
        panel.apply(&scan(20, 5, 110), 4_000);
        assert_eq!(
            panel.headline,
            "Scan in progress · total still growing · 3s elapsed"
        );
    }

    #[test]
    fn first_snapshot_shows_done_and_known_remaining() {
        let mut panel = ScanStatusPanel::default();
        panel.apply(&scan(10, 5, 100), 2_000);
        assert_eq!(
            panel.headline,
            "Scan in progress · 86% complete · 1s elapsed"
        );
        assert_eq!(
            panel.counts,
            "100 of 115 checks done · 15 remaining (10 ready, 5 leased)"
        );
        assert_eq!(panel.wait, "Waiting on lambda (15: 10 ready, 5 leased)");
    }

    #[test]
    fn growing_total_suppresses_percentage() {
        let mut panel = ScanStatusPanel::default();
        panel.apply(&scan(10, 5, 100), 2_000);
        panel.apply(&scan(20, 5, 110), 3_000);
        assert_eq!(
            panel.headline,
            "Scan in progress · total still growing · 2s elapsed"
        );
    }

    #[test]
    fn wait_text_only_when_signal_present() {
        let mut panel = ScanStatusPanel::default();
        let mut done = scan(0, 0, 42);
        done.outcome = inventory_read::ScanOutcome::Completed { ended_at_ms: 5_000 };
        panel.apply(&done, 6_000);
        assert_eq!(panel.headline, "Scan finished in 4s");
        assert_eq!(panel.counts, "42 checks done");
        assert_eq!(panel.wait, "");
    }
}
