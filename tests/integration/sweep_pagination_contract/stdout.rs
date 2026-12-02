use super::*;
use std::collections::BTreeMap;
use std::fmt::Write;

type Field = (&'static str, Option<u64>);

pub(super) fn assert(actual: &str, expected: &Summary) -> Result<()> {
    ensure!(actual.len() <= 2048, "sweep stdout exceeds golden bound");
    let mut lines = actual.lines();
    let summary = lines.next().context("summary line missing")?;
    let metrics = lines.next().context("metrics line missing")?;
    ensure!(
        lines.next().is_none(),
        "unexpected stdout after metrics line"
    );
    ensure!(actual.ends_with('\n'), "final newline missing");
    let mut golden = String::with_capacity(actual.len());
    write_summary(&mut golden, expected)?;
    write_metrics(&mut golden, metrics, expected)?;
    assert_eq!(actual, golden);
    ensure!(
        summary.starts_with("resource_writes_scope=invocation "),
        "summary scope missing"
    );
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
                    if let Some(expected_value) = expected_value {
                        assert_eq!(value, expected_value, "{name}");
                    }
                    if name == "bytes_read" {
                        ensure!(value > 0, "TLS responses must contribute bytes_read");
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
        fields.len() == expectations(expected).len() + 1,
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
    )
}

fn expectations(expected: &Summary) -> [Field; 24] {
    [
        ("bootstrap_ms", None),
        ("seed_ms", None),
        ("drain_ms", None),
        ("api_attempts", Some(expected.requests)),
        ("api_retries", Some(0)),
        ("api_throttles", Some(0)),
        ("connections_opened", None),
        ("requests_sent", Some(expected.requests)),
        ("requests_reused", None),
        ("http2_requests", None),
        ("bytes_read", None),
        ("handshake_ns", None),
        ("hosts", None),
        ("request_errors", Some(0)),
        ("pages", Some(expected.pages)),
        ("decode_ns", None),
        ("store_commit_ns", None),
        ("store_commits", Some(expected.pages)),
        ("claims", Some(expected.claims)),
        ("progress_dropped", Some(0)),
        ("child_requests_skipped", Some(0)),
        ("cpu_user_ms", None),
        ("cpu_system_ms", None),
        ("peak_rss_kb", None),
    ]
}
