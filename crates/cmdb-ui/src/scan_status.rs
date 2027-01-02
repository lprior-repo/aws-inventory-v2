use inventory_read::ScanProgress;

#[derive(Default)]
pub struct ScanStatusPanel {
    pub headline: String,
    pub counts: String,
    pub wait: String,
    previous_known_total: Option<u64>,
}

impl ScanStatusPanel {
    pub fn apply(&mut self, scan: &ScanProgress, now_ms: i64) -> &mut Self {
        self.headline = scan.headline_growing(now_ms, self.previous_known_total);
        self.counts = scan.counts_line();
        self.wait = scan
            .wait_signal()
            .or_else(|| scan.waiting_summary())
            .unwrap_or_default();
        self.previous_known_total = Some(scan.total());
        self
    }

    pub fn clear(&mut self) {
        self.headline.clear();
        self.counts.clear();
        self.wait.clear();
        self.previous_known_total = None;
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
            ended_at_ms: None,
            ready,
            leased,
            finished,
            waiting_services: 1,
            wait_service: None,
            wait_delay_ms: 0,
            services: vec![inventory_read::ServiceWait {
                service: "lambda".to_owned(),
                ready,
                leased,
                finished,
            }],
        }
    }

    #[test]
    fn first_snapshot_shows_done_and_known_remaining() {
        let mut panel = ScanStatusPanel::default();
        panel.apply(&scan(10, 5, 100), 2_000);
        assert_eq!(
            panel.headline,
            "Scan in progress · 100 of 115 done · 15 remaining"
        );
        assert_eq!(
            panel.counts,
            "100 of 115 checks done · 15 remaining (10 ready, 5 leased)"
        );
        assert_eq!(panel.wait, "Waiting on lambda (5 leased)");
    }

    #[test]
    fn growing_total_suppresses_percentage() {
        let mut panel = ScanStatusPanel::default();
        panel.apply(&scan(10, 5, 100), 2_000);
        panel.apply(&scan(20, 5, 110), 3_000);
        assert_eq!(
            panel.headline,
            "Scan in progress · 110 of 135 done · 25 remaining (total still growing)"
        );
    }

    #[test]
    fn wait_text_only_when_signal_present() {
        let mut panel = ScanStatusPanel::default();
        let mut done = scan(0, 0, 42);
        done.ended_at_ms = Some(5_000);
        panel.apply(&done, 6_000);
        assert_eq!(panel.headline, "Scan finished in 4s");
        assert_eq!(panel.counts, "42 checks done");
        assert_eq!(panel.wait, "Waiting on lambda (42 leased)");
    }
}
