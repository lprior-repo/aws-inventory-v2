use crate::error::{BenchResult, text};
use std::collections::{BTreeMap, BTreeSet};

const OUTCOME: &[&str] = &[
    "resource_writes",
    "rows",
    "scopes",
    "complete",
    "partial",
    "inaccessible",
    "unsupported",
    "failed",
    "unobserved",
    "graph_pending",
    "work_remaining",
];
const METRICS: &[&str] = &[
    "bootstrap_ms",
    "seed_ms",
    "drain_ms",
    "api_attempts",
    "api_retries",
    "api_throttles",
    "connections_opened",
    "connections_closed",
    "capacity_evictions",
    "idle_gaps",
    "idle_gaps_over_timeout",
    "idle_gap_reconnects",
    "idle_gap_reconnect_rate_ppm",
    "requests_sent",
    "requests_reused",
    "http2_requests",
    "bytes_read",
    "handshake_ns",
    "dns_p99_ns",
    "dns_max_ns",
    "tcp_p99_ns",
    "tcp_max_ns",
    "tls_p99_ns",
    "tls_max_ns",
    "dns_ns",
    "tcp_ns",
    "tls_ns",
    "hosts",
    "request_errors",
    "pages",
    "decode_ns",
    "store_commit_ns",
    "store_commits",
    "claims",
    "progress_dropped",
    "child_requests_skipped",
    "cpu_user_ms",
    "cpu_system_ms",
    "peak_rss_kb",
];
const MAYBE_METRICS: &[&str] = &[
    "connections_opened",
    "connections_closed",
    "capacity_evictions",
    "idle_gaps",
    "idle_gaps_over_timeout",
    "idle_gap_reconnects",
    "idle_gap_reconnect_rate_ppm",
    "requests_sent",
    "requests_reused",
    "http2_requests",
    "bytes_read",
    "handshake_ns",
    "dns_p99_ns",
    "dns_max_ns",
    "tcp_p99_ns",
    "tcp_max_ns",
    "tls_p99_ns",
    "tls_max_ns",
    "dns_ns",
    "tcp_ns",
    "tls_ns",
    "hosts",
    "request_errors",
];

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct EndpointPhaseLine {
    pub service: String,
    pub region: String,
    pub phase: String,
    pub samples: u64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) struct SweepLines {
    numbers: BTreeMap<String, Option<u64>>,
    pub enabled_regions: BTreeSet<String>,
    pub child_scope_census: (u64, [u8; 32], [u8; 32]),
    pub process_metrics_available: bool,
    pub writer_synchronous_commit: Option<String>,
    pub endpoint_phases: Vec<EndpointPhaseLine>,
}
impl SweepLines {
    pub(crate) fn get(&self, key: &str) -> BenchResult<u64> {
        self.numbers
            .get(key)
            .copied()
            .flatten()
            .ok_or_else(|| text(format!("missing or unavailable numeric key {key}")))
    }
}
fn line<'a>(output: &'a str, mark: &str) -> BenchResult<&'a str> {
    let mut found = output
        .lines()
        .filter(|line| line.split_whitespace().next() == Some(mark));
    let first = found
        .next()
        .ok_or_else(|| text(format!("{mark} line missing")))?;
    if found.next().is_some() {
        return Err(text(format!("{mark} line repeated")));
    }
    Ok(first)
}
fn fields(line: &str) -> BenchResult<BTreeMap<&str, &str>> {
    line.split_whitespace()
        .skip(1)
        .try_fold(BTreeMap::new(), |mut fields, token| {
            let (key, value) = token
                .split_once('=')
                .ok_or_else(|| text(format!("token without '=': {token}")))?;
            if fields.insert(key, value).is_some() {
                return Err(text(format!("repeated key {key}")));
            }
            Ok(fields)
        })
}
fn numbers(
    fields: &BTreeMap<&str, &str>,
    keys: &[&str],
    maybe: &[&str],
) -> BenchResult<BTreeMap<String, Option<u64>>> {
    keys.iter()
        .map(|key| {
            let value = fields
                .get(key)
                .ok_or_else(|| text(format!("missing key {key}")))?;
            let number = match value.parse::<u64>() {
                Ok(number) => Some(number),
                Err(_) if maybe.contains(key) && *value == "unavailable" => None,
                Err(_) => return Err(text(format!("{key} is not a number: {value}"))),
            };
            Ok(((*key).to_owned(), number))
        })
        .collect()
}
pub(crate) fn parse(output: &str) -> BenchResult<SweepLines> {
    let outcome = fields(line(output, "resource_writes_scope=invocation")?)?;
    let metrics = fields(line(output, "metrics")?)?;
    let process_metrics_available = match metrics.get("process_metrics") {
        Some(&"available") => true,
        Some(&"unavailable") => false,
        _ => return Err("missing or invalid process_metrics".into()),
    };
    let mut all = numbers(&outcome, OUTCOME, &[])?;
    all.extend(numbers(&metrics, METRICS, MAYBE_METRICS)?);
    let (count, xor, sum) = child_scope_census(output)?;
    Ok(SweepLines {
        numbers: all,
        enabled_regions: enabled_regions(output)?,
        child_scope_census: (count, xor, sum),
        process_metrics_available,
        writer_synchronous_commit: writer_synchronous_commit(output),
        endpoint_phases: endpoint_phase_lines(output)?,
    })
}

fn enabled_regions(output: &str) -> BenchResult<BTreeSet<String>> {
    let mut lines = output
        .lines()
        .filter_map(|line| line.strip_prefix("enabled_regions="));
    let value = lines.next().ok_or("enabled-region report missing")?;
    if lines.next().is_some() {
        return Err("enabled-region report repeated".into());
    }
    value
        .split(',')
        .filter(|region| !region.is_empty())
        .try_fold(BTreeSet::new(), |mut regions, region| {
            inventory_core::inventory::RegionId::parse(region)
                .map_err(|_| text(format!("invalid enabled region: {region}")))?;
            if !regions.insert(region.to_owned()) {
                return Err(text(format!("repeated enabled region: {region}")));
            }
            Ok(regions)
        })
}

fn child_scope_census(output: &str) -> BenchResult<(u64, [u8; 32], [u8; 32])> {
    let mut lines = output
        .lines()
        .filter_map(|line| line.strip_prefix("child_scope_census="));
    let value = lines.next().ok_or("child scope census report missing")?;
    if lines.next().is_some() {
        return Err("child scope census report repeated".into());
    }
    let mut fields = value.split_whitespace();
    let count_text = fields.next().ok_or("child scope census report malformed")?;
    let xor_field = fields.next().ok_or("child scope census report malformed")?;
    let sum_field = fields.next().ok_or("child scope census report malformed")?;
    if fields.next().is_some() {
        return Err("child scope census report malformed".into());
    }
    let count = count_text
        .parse::<u64>()
        .map_err(|_| "invalid child scope census count")?;
    let xor_text = xor_field
        .strip_prefix("xor=")
        .ok_or("child scope census XOR missing")?;
    let sum_text = sum_field
        .strip_prefix("sum=")
        .ok_or("child scope census sum missing")?;
    let decode = |text: &str| -> BenchResult<[u8; 32]> {
        let decoded =
            base16ct::lower::decode_vec(text).map_err(|_| "invalid child scope census digest")?;
        <[u8; 32]>::try_from(decoded.as_slice())
            .map_err(|_| "invalid child scope census digest".into())
    };
    Ok((count, decode(xor_text)?, decode(sum_text)?))
}

fn endpoint_phase_lines(output: &str) -> BenchResult<Vec<EndpointPhaseLine>> {
    let headers = output
        .lines()
        .filter(|line| line.split_whitespace().next() == Some("endpoint_phase_histograms"))
        .collect::<Vec<_>>();
    if headers.is_empty() {
        return Ok(Vec::new());
    }
    if headers.len() != 1
        || headers.first().is_none_or(|header| {
            header.split_whitespace().collect::<Vec<_>>()
                != [
                    "endpoint_phase_histograms",
                    "service",
                    "region",
                    "phase",
                    "samples",
                    "p50_ns",
                    "p99_ns",
                    "max_ns",
                ]
        })
    {
        return Err("invalid endpoint phase histogram header".into());
    }
    let mut lines = output.lines();
    if !lines.any(|line| line.split_whitespace().next() == Some("endpoint_phase_histograms")) {
        return Err("invalid endpoint phase histogram header".into());
    }
    let rows = lines
        .take_while(|line| line.starts_with("  "))
        .filter(|line| !line.trim().is_empty())
        .collect::<Vec<_>>();
    let mut phases = Vec::with_capacity(rows.len());
    rows.into_iter().try_for_each(|line| {
        let mut fields = line.split_whitespace();
        let service = fields.next().ok_or("endpoint phase service missing")?;
        let region = fields.next().ok_or("endpoint phase region missing")?;
        let phase = fields.next().ok_or("endpoint phase name missing")?;
        if !matches!(phase, "dns" | "tcp" | "tls") {
            return Err(text(format!("invalid endpoint phase {phase}")));
        }
        let mut number = || -> BenchResult<u64> {
            fields
                .next()
                .ok_or_else(|| text("endpoint phase number missing"))?
                .parse::<u64>()
                .map_err(|_| text("invalid endpoint phase number"))
        };
        let samples = number()?;
        let p50_ns = number()?;
        let p99_ns = number()?;
        let max_ns = number()?;
        if fields.next().is_some() {
            return Err("extra endpoint phase field".into());
        }
        phases.push(EndpointPhaseLine {
            service: service.to_owned(),
            region: region.to_owned(),
            phase: phase.to_owned(),
            samples,
            p50_ns,
            p99_ns,
            max_ns,
        });
        Ok(())
    })?;
    Ok(phases)
}

fn writer_synchronous_commit(output: &str) -> Option<String> {
    let mut reports = output
        .lines()
        .filter_map(|line| line.strip_prefix("collector_writer_synchronous_commit="));
    let value = reports.next()?;
    if reports.next().is_some()
        || !matches!(
            value,
            "on" | "off" | "local" | "remote_write" | "remote_apply"
        )
    {
        return None;
    }
    Some(value.to_owned())
}
#[cfg(test)]
pub(super) mod tests {
    use super::*;
    pub(crate) fn valid() -> String {
        let fields = |keys: &[&str]| {
            keys.iter()
                .map(|key| format!(" {key}=1"))
                .collect::<String>()
        };
        format!(
            "resource_writes_scope=invocation{}\nmetrics{} process_metrics=available\nenabled_regions=us-east-1,us-west-2\nchild_scope_census=0 xor={} sum={}\n",
            fields(OUTCOME),
            fields(METRICS),
            "0".repeat(64),
            "0".repeat(64)
        )
    }
    #[test]
    fn parses_service_region_transport_phases_without_merging_asymmetric_samples() -> BenchResult {
        let text = format!(
            "{}endpoint_phase_histograms service region phase samples p50_ns p99_ns max_ns\n  s3 us-east-1 dns 2 5 7 8\n  s3 us-east-1 tcp 3 11 15 16\n  s3 us-east-1 tls 4 21 31 32\n",
            valid()
        );
        let parsed = parse(&text)?;
        assert_eq!(parsed.endpoint_phases.len(), 3);
        assert_eq!(parsed.endpoint_phases[0].phase, "dns");
        assert_eq!(parsed.endpoint_phases[0].samples, 2);
        assert_eq!(parsed.endpoint_phases[1].phase, "tcp");
        assert_eq!(parsed.endpoint_phases[1].samples, 3);
        assert_eq!(parsed.endpoint_phases[2].phase, "tls");
        assert_eq!(parsed.endpoint_phases[2].samples, 4);
        Ok(())
    }

    #[test]
    fn endpoint_phase_rows_stop_at_next_section() -> BenchResult {
        let header = "endpoint_phase_histograms service region phase samples p50_ns p99_ns max_ns";
        let row = "  s3 us-east-1 dns 2 5 7 8";
        assert!(endpoint_phase_lines(row)?.is_empty());
        let output = format!("{header}\n{row}\nnext_section\n  not a phase row\n");
        assert_eq!(endpoint_phase_lines(&output)?.len(), 1);
        let duplicate = format!("{header}\n{row}\n{header}\n");
        assert!(endpoint_phase_lines(&duplicate).is_err());
        assert!(endpoint_phase_lines("endpoint_phase_histograms service").is_err());
        Ok(())
    }

    #[test]
    fn parses_the_collectors_default_summary() -> BenchResult {
        let output = include_str!("../../../../tests/sweep-summary-default.txt");
        let summary = parse(output)?;
        assert!(summary.enabled_regions.is_empty());
        assert_eq!(summary.get("rows")?, 0);
        assert_eq!(summary.get("work_remaining")?, 0);
        assert_eq!(summary.get("decode_ns")?, 0);
        assert!(summary.get("requests_sent").is_err());
        assert!(!summary.process_metrics_available);
        Ok(())
    }
    #[test]
    fn every_required_key_is_checked() -> BenchResult {
        let output = valid();
        assert_eq!(parse(&output)?.get("rows")?, 1);
        assert_eq!(
            parse(&output)?.enabled_regions,
            BTreeSet::from(["us-east-1".into(), "us-west-2".into()])
        );
        OUTCOME
            .iter()
            .chain(METRICS)
            .try_for_each(|key| -> BenchResult {
                let missing = output.replace(&format!(" {key}=1"), "");
                assert_eq!(
                    parse(&missing).err().map(|error| error.to_string()),
                    Some(format!("missing key {key}"))
                );
                Ok(())
            })
    }
    #[test]
    fn malformed_or_repeated_lines_and_keys_are_rejected() {
        let text = valid();
        assert!(
            parse(&text.replace(
                "enabled_regions=us-east-1,us-west-2",
                "enabled_regions=us-east-1,us-east-1"
            ))
            .is_err()
        );
        assert!(
            parse(&text.replace(
                "enabled_regions=us-east-1,us-west-2",
                "enabled_regions=us-east-1,bad region"
            ))
            .is_err()
        );
        assert!(parse(&text.replace("enabled_regions=us-east-1,us-west-2\n", "")).is_err());
        assert!(parse(&format!("{text}{text}")).is_err());
        assert!(parse(&text.replace(" rows=1", " rows=no")).is_err());
        assert!(parse(&text.replace(" rows=1", " rows=1 rows=2")).is_err());
        assert!(parse("metrics").is_err());
    }
    #[test]
    fn unavailable_process_marker_is_preserved() -> BenchResult {
        let output = valid().replace("process_metrics=available", "process_metrics=unavailable");
        assert!(!parse(&output)?.process_metrics_available);
        assert!(
            parse(&output.replace("process_metrics=unavailable", "process_metrics=invalid"))
                .is_err()
        );
        Ok(())
    }

    #[test]
    fn writer_setting_is_accepted_only_as_a_single_valid_report() -> BenchResult {
        let output = valid();
        assert_eq!(parse(&output)?.writer_synchronous_commit, None);
        let reported = format!("{output}collector_writer_synchronous_commit=on\n");
        assert_eq!(
            parse(&reported)?.writer_synchronous_commit.as_deref(),
            Some("on")
        );
        let repeated = format!("{reported}collector_writer_synchronous_commit=off\n");
        assert_eq!(parse(&repeated)?.writer_synchronous_commit, None);
        let invalid = format!("{output}collector_writer_synchronous_commit=unknown\n");
        assert_eq!(parse(&invalid)?.writer_synchronous_commit, None);
        Ok(())
    }
}
