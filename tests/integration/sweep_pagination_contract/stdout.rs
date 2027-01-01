use super::*;
use std::collections::BTreeMap;
use std::fmt::Write;

type Field = (&'static str, Option<u64>);

pub(super) fn assert(actual: &str, expected: &Summary) -> Result<()> {
    ensure!(actual.len() <= 8192, "sweep stdout exceeds golden bound");
    let mut lines = actual.lines();
    let summary = lines.next().context("summary line missing")?;
    let metrics = lines.next().context("metrics line missing")?;
    ensure!(actual.ends_with('\n'), "final newline missing");
    let mut golden = String::with_capacity(actual.len());
    write_summary(&mut golden, expected)?;
    write_metrics(&mut golden, metrics, expected)?;
    append_line(&mut golden, &mut lines, "enabled_regions=")?;
    append_line(&mut golden, &mut lines, "child_scope_census=")?;
    write_timing_diagnostics(&mut golden, &mut lines)?;
    write_throttling_diagnostics(&mut golden, &mut lines, expected)?;
    if lines.clone().next() == Some("collector_writer_synchronous_commit=on") {
        writeln!(golden, "collector_writer_synchronous_commit=on")?;
        lines.next();
    }
    ensure!(
        lines.next().is_none(),
        "unexpected stdout after diagnostics"
    );
    check_eq!(actual, golden);
    ensure!(
        summary.starts_with("resource_writes_scope=invocation "),
        "summary scope missing"
    );
    Ok(())
}

fn write_timing_diagnostics(golden: &mut String, lines: &mut std::str::Lines<'_>) -> Result<()> {
    append_line(golden, lines, "timing_known ")?;
    append_line(golden, lines, "phase_wall_ms ")?;
    append_line(
        golden,
        lines,
        "slowest_scopes service operation region pages wall_ns retries",
    )?;
    write_rows(golden, lines, 6)?;
    append_line(
        golden,
        lines,
        "phase_histograms service operation region phase samples p50_ns p99_ns max_ns",
    )?;
    write_rows(golden, lines, 8)?;
    ensure!(
        lines.next() == Some("longest_lease_chain=deferred (page hooks are Pipeline-owned)"),
        "lease-chain diagnostic missing or out of order"
    );
    writeln!(
        golden,
        "longest_lease_chain=deferred (page hooks are Pipeline-owned)"
    )?;
    Ok(())
}

fn write_rows(golden: &mut String, lines: &mut std::str::Lines<'_>, columns: usize) -> Result<()> {
    let count = lines
        .clone()
        .take_while(|line| line.starts_with("  "))
        .count();
    lines
        .by_ref()
        .take(count)
        .try_for_each(|line| -> Result<()> {
            ensure!(
                line == "  none" || line.split_whitespace().count() == columns,
                "malformed diagnostic row"
            );
            writeln!(golden, "{line}")?;
            Ok(())
        })
}

fn write_throttling_diagnostics(
    golden: &mut String,
    lines: &mut std::str::Lines<'_>,
    expected: &Summary,
) -> Result<()> {
    append_line(golden, lines, "AWS throttling observed")?;
    append_line(
        golden,
        lines,
        "bucket | requests | throttles | peak in-flight | in-flight at first throttle | adaptive target",
    )?;
    let never_throttled = format!("Never-throttled buckets: {}", expected.never_throttled);
    ensure!(
        lines.next() == Some(never_throttled.as_str()),
        "throttled bucket rows or unexpected bucket count"
    );
    writeln!(golden, "{never_throttled}")?;
    append_line(
        golden,
        lines,
        "Observed thresholds; AWS does not publish most read-API rate quotas.",
    )?;
    Ok(())
}

fn append_line(
    golden: &mut String,
    lines: &mut std::str::Lines<'_>,
    expected_prefix: &str,
) -> Result<()> {
    let line = lines.next().context("stdout diagnostic missing")?;
    ensure!(
        line.starts_with(expected_prefix),
        "stdout diagnostic out of order: expected {expected_prefix}"
    );
    writeln!(golden, "{line}")?;
    Ok(())
}

fn write_summary(golden: &mut String, expected: &Summary) -> Result<()> {
    let Summary {
        writes,
        rows,
        complete,
        partial,
        failed,
        pending,
        ..
    } = expected;
    writeln!(
        golden,
        "resource_writes_scope=invocation resource_writes={writes} rows={rows} scopes=1 complete={complete} partial={partial} inaccessible=0 unsupported=0 failed={failed} unobserved=0 graph_pending={pending} work_remaining=0"
    )?;
    Ok(())
}

fn write_metrics(golden: &mut String, actual: &str, expected: &Summary) -> Result<()> {
    let fields = parse_fields(actual, "metrics")?;
    golden.push_str("metrics");
    expectations(expected)
        .into_iter()
        .try_for_each(|(name, expected_value)| -> Result<()> {
            let text = fields
                .get(name)
                .with_context(|| format!("{name} missing"))?;
            match text.parse::<u64>() {
                Ok(value) => {
                    if let Some(present_expected_value) = expected_value {
                        check_eq!(value, present_expected_value, "{name}");
                    }
                    if name == "bytes_read" {
                        ensure!(value > 0, "TLS responses must contribute bytes_read");
                    }
                    if name == "handshake_p99_ns" {
                        ensure!(value > 0, "loopback TLS must record a handshake");
                    }
                }
                Err(_)
                    if expected_value.is_none()
                        && is_transport_metric(name)
                        && *text == "unavailable" => {}
                Err(error) => return Err(error.into()),
            }
            write!(golden, " {name}={text}")?;
            Ok(())
        })?;
    let status = fields
        .get("process_metrics")
        .context("process_metrics missing")?;
    ensure!(
        matches!(*status, "available" | "unavailable"),
        "invalid process_metrics status"
    );
    ensure!(
        fields.len()
            == expectations(expected)
                .len()
                .checked_add(1)
                .context("metrics field count overflow")?,
        "unexpected metrics field"
    );
    writeln!(golden, " process_metrics={status}")?;
    Ok(())
}

fn parse_fields<'a>(line: &'a str, marker: &str) -> Result<BTreeMap<&'a str, &'a str>> {
    let mut fields = line.split_whitespace();
    ensure!(fields.next() == Some(marker), "{marker} line missing");
    fields.try_fold(BTreeMap::new(), |mut values, field| {
        let (key, value) = field.split_once('=').context("metric has no equals sign")?;
        ensure!(
            values.insert(key, value).is_none(),
            "repeated metric key {key}"
        );
        Ok(values)
    })
}

fn is_transport_metric(name: &str) -> bool {
    matches!(
        name,
        "connections_opened"
            | "requests_sent"
            | "requests_reused"
            | "http2_requests"
            | "bytes_read"
            | "handshake_ns"
            | "hosts"
            | "request_errors"
            | "connections_closed"
            | "capacity_evictions"
            | "idle_gaps"
            | "idle_gaps_over_timeout"
            | "idle_gap_reconnects"
            | "idle_gap_reconnect_rate_ppm"
            | "dns_ns"
            | "tcp_ns"
            | "tls_ns"
            | "dns_p99_ns"
            | "dns_max_ns"
            | "tcp_p99_ns"
            | "tcp_max_ns"
            | "tls_p99_ns"
            | "tls_max_ns"
    )
}

fn expectations(expected: &Summary) -> [Field; 46] {
    [
        ("bootstrap_ms", None),
        ("seed_ms", None),
        ("drain_ms", None),
        ("api_attempts", Some(expected.requests)),
        ("api_retries", Some(0)),
        ("api_throttles", Some(0)),
        ("connections_opened", None),
        ("connections_closed", None),
        ("capacity_evictions", None),
        ("idle_gaps", None),
        ("idle_gaps_over_timeout", None),
        ("idle_gap_reconnects", None),
        ("idle_gap_reconnect_rate_ppm", None),
        ("requests_sent", Some(expected.requests)),
        ("requests_reused", None),
        ("http2_requests", None),
        ("bytes_read", None),
        ("handshake_ns", None),
        ("dns_ns", None),
        ("tcp_ns", None),
        ("tls_ns", None),
        ("hosts", None),
        ("network_timeouts", Some(0)),
        ("dns_deadlines", Some(0)),
        ("tcp_deadlines", Some(0)),
        ("tls_deadlines", Some(0)),
        ("connection_admission_wait_ns", Some(0)),
        ("handshake_p99_ns", None),
        ("dns_p99_ns", None),
        ("dns_max_ns", None),
        ("tcp_p99_ns", None),
        ("tcp_max_ns", None),
        ("tls_p99_ns", None),
        ("tls_max_ns", None),
        ("request_errors", Some(0)),
        ("pages", Some(expected.pages)),
        ("decode_ns", None),
        ("store_commit_ns", None),
        ("store_commits", Some(expected.pages)),
        ("claims", Some(expected.claims)),
        ("claim_calls", None),
        ("progress_dropped", Some(0)),
        ("child_requests_skipped", Some(0)),
        ("cpu_user_ms", None),
        ("cpu_system_ms", None),
        ("peak_rss_kb", None),
    ]
}
