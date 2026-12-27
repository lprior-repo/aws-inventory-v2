use super::*;

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn given_summary_when_metrics_printed_then_summary_and_metrics_have_distinct_lines() -> TestResult {
    let mut output = Vec::new();
    write_summary(&mut output, SweepSummary::default(), None)?;
    assert_eq!(
        std::str::from_utf8(&output)?,
        include_str!("../../../../tests/sweep-summary-default.txt")
    );
    Ok(())
}

#[test]
fn retired_roots_are_reported_separately_from_inventory_successes() -> TestResult {
    let mut summary = SweepSummary::default();
    summary.metrics.unavailable_root_scopes = 17;
    summary
        .metrics
        .retired_service_roots
        .insert("lookoutequipment", 15);
    let mut output = Vec::new();
    write_summary(&mut output, summary, None)?;
    let text = std::str::from_utf8(&output)?;
    assert!(
        text.lines().any(|line| line
            == "service_status=retired service=lookoutequipment excluded_root_scopes=15")
    );
    assert!(text.contains("scopes=0 complete=0"));
    assert!(
        text.lines()
            .any(|line| line == "unavailable_root_scopes=17 reason=reviewed_endpoint_availability")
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
    summary.metrics.requests_sent = Some(57);
    summary.metrics.bytes_read = Some(800);
    summary.metrics.request_errors = Some(47);
    summary.metrics.connections_opened = Some(25);
    summary.metrics.connections_closed = Some(0);
    summary.metrics.capacity_evictions = Some(0);
    summary.metrics.idle_gaps = Some(0);
    summary.metrics.idle_gaps_over_timeout = Some(0);
    summary.metrics.idle_gap_reconnects = Some(0);
    summary.metrics.idle_gap_reconnect_rate_ppm = Some(0);
    summary.metrics.requests_reused = Some(3);
    summary.metrics.http2_requests = Some(4);
    summary.metrics.handshake_ns = Some(5);
    summary.metrics.dns_ns = Some(17);
    summary.metrics.tcp_ns = Some(19);
    summary.metrics.tls_ns = Some(23);
    summary.metrics.hosts = Some(6);
    summary.metrics.network_timeouts = Some(46);
    summary.metrics.connection_admission_wait_ns = Some(12);
    summary.metrics.handshake_p99_ns = Some(13);
    summary.metrics.dns_deadlines = Some(14);
    summary.metrics.tcp_deadlines = Some(15);
    summary.metrics.tls_deadlines = Some(16);
    let mut output = Vec::new();
    write_summary(&mut output, summary, None)?;
    let text = std::str::from_utf8(&output)?;
    for metric in [
        "requests_sent=57",
        "bytes_read=800",
        "request_errors=47",
        "connections_opened=25",
        "connections_closed=0",
        "capacity_evictions=0",
        "idle_gaps=0",
        "idle_gaps_over_timeout=0",
        "idle_gap_reconnects=0",
        "idle_gap_reconnect_rate_ppm=0",
        "requests_reused=3",
        "http2_requests=4",
        "handshake_ns=5",
        "dns_ns=17",
        "tcp_ns=19",
        "tls_ns=23",
        "dns_p99_ns=unavailable",
        "dns_max_ns=unavailable",
        "tcp_p99_ns=unavailable",
        "tcp_max_ns=unavailable",
        "tls_p99_ns=unavailable",
        "tls_max_ns=unavailable",
        "hosts=6",
        "network_timeouts=46",
        "dns_deadlines=14",
        "tcp_deadlines=15",
        "tls_deadlines=16",
        "connection_admission_wait_ns=12",
        "handshake_p99_ns=13",
        "decode_ns=0",
    ] {
        assert!(
            text.split_ascii_whitespace().any(|field| field == metric),
            "missing {metric}"
        );
    }
    assert!(
        text.contains("cpu_user_ms=10 cpu_system_ms=20 peak_rss_kb=30 process_metrics=available\n")
    );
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
    write_summary(&mut output, summary, None)?;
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
    write_summary(&mut output, summary, None)?;
    assert!(std::str::from_utf8(&output)?.contains("child_requests_skipped=21"));
    Ok(())
}

#[test]
fn given_throttled_and_unthrottled_buckets_when_printed_then_observations_are_plain_text()
-> TestResult {
    let mut summary = SweepSummary::default();
    summary.aws_limits = vec![
        inventory_sweep::BucketLimit {
            bucket: "s3:us-east-1".to_owned(),
            requests: 12,
            throttles: 2,
            peak_in_flight: 8,
            in_flight_at_first_throttle: Some(6),
            concurrency_target: Some(4),
            cooldown_remaining_ms: 1200,
            longest_retry_chain_ms: 3400,
        },
        inventory_sweep::BucketLimit {
            bucket: "ec2:us-east-1".to_owned(),
            requests: 3,
            throttles: 0,
            peak_in_flight: 3,
            in_flight_at_first_throttle: None,
            concurrency_target: None,
            cooldown_remaining_ms: 0,
            longest_retry_chain_ms: 0,
        },
    ];
    let mut output = Vec::new();
    write_summary(&mut output, summary, None)?;
    let text = std::str::from_utf8(&output)?;
    assert!(text.contains("s3:us-east-1 | 12 | 2 | 8 | 6 | 4"));
    assert!(!text.contains("ec2:us-east-1 |"));
    assert!(
        text.contains("bucket=s3:us-east-1 cooldown_remaining_ms=1200 longest_retry_chain_ms=3400")
    );
    assert!(text.contains("Never-throttled buckets: 1"));
    assert!(text.contains("Observed thresholds; AWS does not publish most read-API rate quotas."));
    Ok(())
}

#[test]
fn given_phase_and_scope_metrics_when_printed_then_timings_are_rendered() -> TestResult {
    let mut summary = SweepSummary::default();
    summary.metrics.bootstrap_ms = 12;
    summary.metrics.pages = 4;
    summary.metrics.api_attempts = 7;
    summary.metrics.api_retries = 2;
    summary.metrics.store_commit_ns = 900;
    summary.metrics.store_commits = 4;
    summary.metrics.phase_timing = Some(inventory_sweep::SweepPhaseTiming {
        catalog_loaded_ms: 4,
        first_aws_request_ms: Some(9),
        last_aws_response_ms: Some(20),
        final_commit_ms: Some(22),
        exit_ms: 30,
    });
    summary
        .metrics
        .slowest_scopes
        .push(inventory_sweep::SlowScopeMetric {
            service: "ec2".to_owned(),
            operation: "DescribeInstances".to_owned(),
            region: "us-east-1".to_owned(),
            wall_ns: 1_250_000,
            pages: 4,
            retries: 2,
        });
    let mut output = Vec::new();
    summary
        .metrics
        .phase_histograms
        .push(inventory_sweep::PhaseHistogramMetric {
            service: "ec2".to_owned(),
            operation: "DescribeInstances".to_owned(),
            region: "us-east-1".to_owned(),
            phase: "attempt_failure".to_owned(),
            samples: 2,
            p50_ns: 10,
            p99_ns: 20,
            max_ns: 25,
        });
    write_summary(&mut output, summary, None)?;
    let text = std::str::from_utf8(&output)?;
    assert!(text.contains(
        "timing_known bootstrap_ms=12 seed_ms=0 drain_ms=0 pages=4 api_attempts=7 api_retries=2 store_commit_ns=900 store_commits=4"
    ));
    assert!(text.contains(
        "phase_wall_ms collection_start_to_catalog_loaded=4 catalog_loaded_to_first_aws_request=5 first_aws_request_to_last_aws_response=11 last_aws_response_to_final_commit=2 final_commit_to_collection_exit=8"
    ));
    assert!(text.contains("  ec2 DescribeInstances us-east-1 4 1250000 2"));
    assert!(text.contains("  ec2 DescribeInstances us-east-1 attempt_failure 2 10 20 25"));
    assert!(text.contains("longest_lease_chain=deferred"));
    Ok(())
}

#[test]
fn given_writer_setting_requested_when_summary_printed_then_setting_is_reported() -> TestResult {
    let mut output = Vec::new();
    write_summary(&mut output, SweepSummary::default(), Some("on"))?;
    assert!(std::str::from_utf8(&output)?.ends_with("collector_writer_synchronous_commit=on\n"));
    Ok(())
}
