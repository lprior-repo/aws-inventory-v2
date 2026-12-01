use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn given_summary_when_metrics_printed_then_summary_and_metrics_have_distinct_lines() -> TestResult {
    let mut output = Vec::new();
    write_summary(&mut output, SweepSummary::default())?;
    assert_eq!(
        std::str::from_utf8(&output)?,
        include_str!("../../../../tests/sweep-summary-default.txt")
    );
    Ok(())
}

#[test]
fn given_available_process_metrics_when_printed_then_values_and_availability_are_reported()
-> TestResult {
    let mut summary = SweepSummary::default();
    summary.metrics.process_metrics_available = true;
    summary.metrics.cpu_user_ms = 10;
    summary.metrics.cpu_system_ms = 20;
    summary.metrics.peak_rss_kb = 30;
    summary.metrics.requests_sent = Some(7);
    summary.metrics.bytes_read = Some(800);
    summary.metrics.request_errors = Some(1);
    let mut output = Vec::new();
    write_summary(&mut output, summary)?;
    let text = std::str::from_utf8(&output)?;
    assert!(text.contains("requests_sent=7 bytes_read=800 request_errors=1"));
    assert!(
        text.contains("cpu_user_ms=10 cpu_system_ms=20 peak_rss_kb=30 process_metrics=available\n")
    );
    assert!(!text.contains("connections_opened"));
    assert!(!text.contains("requests_reused"));
    assert!(!text.contains("http2_requests"));
    assert!(!text.contains("handshake_ns"));
    assert!(!text.contains("hosts="));
    assert!(!text.contains("decode_ns"));
    Ok(())
}

#[test]
fn given_failed_without_partial_when_summary_printed_then_failure_remains_visible() -> TestResult {
    let mut summary = SweepSummary {
        scopes: 1,
        ..SweepSummary::default()
    };
    summary.outcomes.failed = 1;
    let mut output = Vec::new();
    write_summary(&mut output, summary)?;
    let text = std::str::from_utf8(&output)?;
    let first = text.lines().next().ok_or("summary line missing")?;
    assert!(first.contains("scopes=1 complete=0 partial=0"));
    assert!(first.contains("failed=1"));
    Ok(())
}

#[test]
fn given_missing_child_sources_when_summary_printed_then_skipped_count_is_visible() -> TestResult {
    let mut summary = SweepSummary::default();
    summary.metrics.child_requests_skipped = 21;
    let mut output = Vec::new();
    write_summary(&mut output, summary)?;
    assert!(std::str::from_utf8(&output)?.contains("child_requests_skipped=21"));
    Ok(())
}
