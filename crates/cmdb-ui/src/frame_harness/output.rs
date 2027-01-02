use super::{FrameHarness, report};
use crate::output;

impl FrameHarness {
    pub(super) fn print_totals(&self) -> std::io::Result<()> {
        if let Some(started) = self.started {
            output::stdout(format_args!(
                "harness_start_to_ready_ms={:.3}\n",
                started.duration_since(self.created).as_secs_f64() * 1_000.0
            ))?;
        }
        let presented = self.presented;
        output::stdout(format_args!(
            "duration_requested_s={} duration_observed_s={}\n",
            self.config.duration.as_secs_f64(),
            self.elapsed().as_secs_f64()
        ))?;
        output::stdout(format_args!(
            "frames_presented_handoffs={presented} (all-window compositor handoffs, not glass timestamps)\n"
        ))?;
        output::stdout(format_args!(
            "nodes={} edges={} visible_labels_last={} visible_labels_min_max={:?} scripted_clicks={}\n",
            self.scene.nodes, self.scene.edges, self.scene.labels, self.label_range, self.clicks
        ))?;
        output::stdout(format_args!("capture_status={:?}\n", self.capture_status()))
    }

    fn capture_status(&self) -> &str {
        match self.error.as_deref() {
            Some(error) => error,
            None if self.elapsed() >= self.config.duration => "complete",
            None => "interrupted before scripted duration",
        }
    }

    pub(super) fn print_cadence(&self) -> std::io::Result<()> {
        output::stdout(format_args!(
            "input_resources={} input_edges={} resource_cap=2000 edge_cap=4000 successful_clicks={}\n",
            self.resources, self.source_edges, self.successful_clicks
        ))?;
        let refresh = report::stated("CMDB_UI_FRAME_REFRESH_HZ").parse::<f64>();
        let count = refresh
            .ok()
            .and_then(|hz| report::missed(&self.cadence, hz));
        output::stdout(format_args!(
            "draw_gap_over_1_5_stated_period_count_share={count:?} (not presented missed frames)\n"
        ))
    }

    pub(super) fn print_series(&mut self) -> std::io::Result<()> {
        if self.gpu.is_empty() {
            output::stdout(format_args!(
                "gpu_busy_unavailable_reason=backend supplied no completed GPU timings during capture\n"
            ))?;
        }
        report::series("gpu_busy", &mut self.gpu)?;
        report::series("ui_app_dispatch", &mut self.ui)?;
        report::series("draw_cadence", &mut self.cadence)
    }
}
