//! The sweep report: aggregates per operation, failures, slowest chains, the
//! wall time split and CPU time. Rendered for people on stdout, and as JSON for
//! `--json-report` and the `sweeps.report` column.

use crate::chain::{ChainResult, Status};
use crate::lane::LaneLine;
use crate::schedule::module_of;
use serde_json::json;
use std::collections::BTreeMap;
use std::fmt::Write;
use std::time::Duration;

const SLOWEST: usize = 10;
const MAX_FAILURE_LINES: usize = 50;

/// Wall time of each phase. Identity and discovery run alongside collection.
#[derive(Clone, Debug, Default)]
pub struct Timeline {
    pub credentials: Duration,
    pub setup: Duration,
    pub identity: Duration,
    pub discovery: Duration,
    pub collection: Duration,
    pub commit: Duration,
    pub total: Duration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationLine {
    pub service: String,
    pub operation: String,
    pub chains: u64,
    pub rows: u64,
    pub pages: u64,
    pub requests: u64,
    pub retries: u64,
    pub bytes: u64,
    pub failed: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailureLine {
    pub service: String,
    pub operation: String,
    pub region: String,
    pub status: &'static str,
    pub code: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlowLine {
    pub service: String,
    pub operation: String,
    pub region: String,
    /// Offset from the sweep's start when the chain started.
    pub start_ms: u64,
    /// Offset from the sweep's start when the chain ended.
    pub end_ms: u64,
    pub ms: u64,
    pub pages: u32,
    pub status: &'static str,
}

#[derive(Clone, Debug)]
pub struct Report {
    /// `complete`, `partial`, `no-db`, or `failed`.
    pub status: &'static str,
    pub sweep_id: Option<i64>,
    pub account: Option<String>,
    pub credentials_source: String,
    pub regions: Vec<String>,
    pub timeline: Timeline,
    pub chains: u64,
    pub requests: u64,
    pub retries: u64,
    pub bytes: u64,
    pub rows: u64,
    pub timed_out: u64,
    /// Chains whose service is not offered in their region. Not counted as failed, and
    /// their scopes keep the rows they already had.
    pub unavailable: u64,
    /// `unavailable` per service, from every chain (recorded or not).
    pub unavailable_by_service: BTreeMap<String, u64>,
    /// Scopes of this account whose last completed sweep is older than the third most
    /// recent one. Set after the commit; zero when there is no database.
    pub stale_scopes: u64,
    pub failed: u64,
    pub operations: Vec<OperationLine>,
    pub failures: Vec<FailureLine>,
    pub slowest: Vec<SlowLine>,
    /// Chains ordered by end offset, latest first. The last one to finish ends the collection.
    pub critical_path: Vec<SlowLine>,
    /// (user, system) CPU time of this process.
    pub cpu: Option<(Duration, Duration)>,
    pub error: Option<String>,
    /// Throttled responses across all lanes.
    pub throttles: u64,
    /// Per-lane counters: requests, throttles, time waited, final rate.
    pub lanes: Vec<LaneLine>,
}

/// Inputs that are not chain results.
pub struct Header {
    pub status: &'static str,
    pub sweep_id: Option<i64>,
    pub account: Option<String>,
    pub credentials_source: String,
    pub regions: Vec<String>,
    pub timeline: Timeline,
    pub cpu: Option<(Duration, Duration)>,
    pub error: Option<String>,
    /// Counters of every rate-limit lane, see [`crate::lane`].
    pub lanes: Vec<LaneLine>,
}

impl Report {
    /// Aggregates chain results. Rows, pages and failures come only from chains
    /// recorded in the database; request, retry and byte totals count every chain.
    pub fn build(header: Header, results: &[ChainResult]) -> Self {
        let mut ops: BTreeMap<(String, &'static str), OperationLine> = BTreeMap::new();
        let mut failures = Vec::new();
        let mut timed: Vec<SlowLine> = Vec::new();
        let (mut requests, mut retries, mut bytes, mut rows) = (0_u64, 0_u64, 0_u64, 0_u64);
        let (mut timed_out, mut unavailable, mut failed, mut chains) = (0_u64, 0_u64, 0_u64, 0_u64);
        let mut unavailable_by_service: BTreeMap<String, u64> = BTreeMap::new();
        for r in results {
            requests += u64::from(r.requests);
            retries += u64::from(r.retries);
            bytes += r.bytes;
            if r.status == Status::Timeout {
                timed_out += 1;
            }
            if r.status == Status::Unavailable {
                unavailable += 1;
                *unavailable_by_service
                    .entry(module_of(r.entry))
                    .or_default() += 1;
            }
            if !r.record {
                continue;
            }
            chains += 1;
            let service = module_of(r.entry);
            let operation = r.entry.meta.operation;
            let line = ops
                .entry((service.clone(), operation))
                .or_insert_with(|| OperationLine {
                    service: service.clone(),
                    operation: operation.to_owned(),
                    chains: 0,
                    rows: 0,
                    pages: 0,
                    requests: 0,
                    retries: 0,
                    bytes: 0,
                    failed: 0,
                });
            line.chains += 1;
            line.rows += r.rows;
            line.pages += u64::from(r.pages);
            line.requests += u64::from(r.requests);
            line.retries += u64::from(r.retries);
            line.bytes += r.bytes;
            rows += r.rows;
            if !r.status.scope_complete() {
                failed += 1;
                line.failed += 1;
                failures.push(FailureLine {
                    service: service.clone(),
                    operation: operation.to_owned(),
                    region: r.region.clone(),
                    status: r.status.as_str(),
                    code: r
                        .error_code
                        .clone()
                        .unwrap_or_else(|| r.status.as_str().to_owned()),
                });
            }
            timed.push(SlowLine {
                service,
                operation: operation.to_owned(),
                region: r.region.clone(),
                start_ms: ms(r.start),
                end_ms: ms(r.end),
                ms: ms(r.elapsed()),
                pages: r.pages,
                status: r.status.as_str(),
            });
        }
        let mut slowest = timed.clone();
        slowest.sort_by(|a, b| b.ms.cmp(&a.ms).then_with(|| a.operation.cmp(&b.operation)));
        slowest.truncate(SLOWEST);
        let throttles = header.lanes.iter().map(|l| l.throttles).sum();
        let mut critical_path = timed;
        critical_path.sort_by(|a, b| {
            b.end_ms
                .cmp(&a.end_ms)
                .then_with(|| a.operation.cmp(&b.operation))
        });
        critical_path.truncate(SLOWEST);
        Self {
            status: header.status,
            sweep_id: header.sweep_id,
            account: header.account,
            credentials_source: header.credentials_source,
            regions: header.regions,
            timeline: header.timeline,
            chains,
            requests,
            retries,
            bytes,
            rows,
            timed_out,
            unavailable,
            unavailable_by_service,
            stale_scopes: 0,
            failed,
            operations: ops.into_values().collect(),
            failures,
            slowest,
            critical_path,
            cpu: header.cpu,
            error: header.error,
            throttles,
            lanes: header.lanes,
        }
    }

    /// Human-readable report for stdout.
    pub fn render(&self) -> String {
        let mut out = String::new();
        let t = &self.timeline;
        let _ = writeln!(
            out,
            "fastsweep: {}{}",
            self.status,
            self.sweep_id
                .map_or(String::new(), |id| format!(" (sweep {id})"))
        );
        if let Some(error) = &self.error {
            let _ = writeln!(out, "error: {error}");
        }
        let _ = writeln!(
            out,
            "account {}  credentials {}",
            self.account.as_deref().unwrap_or("unknown"),
            self.credentials_source
        );
        let _ = writeln!(
            out,
            "regions {}: {}",
            self.regions.len(),
            self.regions.join(", ")
        );
        let _ = writeln!(
            out,
            "wall {} ms = credentials {} + setup {} + collection {} + commit {}",
            ms(t.total),
            ms(t.credentials),
            ms(t.setup),
            ms(t.collection),
            ms(t.commit)
        );
        let _ = writeln!(
            out,
            "  identity {} ms and discovery {} ms (within collection)",
            ms(t.identity),
            ms(t.discovery)
        );
        let _ = writeln!(
            out,
            "requests {}  retries {}  bytes {}  rows {}  chains {}  failed {}  timed out {}",
            self.requests,
            self.retries,
            human_bytes(self.bytes),
            self.rows,
            self.chains,
            self.failed,
            self.timed_out
        );
        if self.throttles > 0 {
            let _ = writeln!(
                out,
                "throttled {} times in rate-limit lanes:",
                self.throttles
            );
            for l in self.lanes.iter().filter(|l| l.throttles > 0) {
                let _ = writeln!(
                    out,
                    "  {} {} {}: {} throttles, {} requests, waited {} ms, rate {}",
                    l.service,
                    l.region,
                    l.bucket,
                    l.throttles,
                    l.requests,
                    l.waited_ms,
                    l.rate
                        .map_or("unlimited".to_owned(), |r| format!("{r:.1}/s"))
                );
            }
        }
        match self.cpu {
            Some((user, system)) => {
                let _ = writeln!(out, "cpu user {} ms, system {} ms", ms(user), ms(system));
            }
            None => {
                let _ = writeln!(out, "cpu n/a (no /proc/self/stat)");
            }
        }
        if !self.operations.is_empty() {
            let _ = writeln!(
                out,
                "\nper operation (rows, pages, requests, retries, bytes, failed chains):"
            );
            for op in &self.operations {
                let _ = writeln!(
                    out,
                    "  {:<20} {:<34} {:>9} {:>7} {:>8} {:>7} {:>10} {:>4}",
                    op.service,
                    op.operation,
                    op.rows,
                    op.pages,
                    op.requests,
                    op.retries,
                    human_bytes(op.bytes),
                    op.failed
                );
            }
        }
        if !self.failures.is_empty() {
            let _ = writeln!(out, "\nfailed chains:");
            for f in self.failures.iter().take(MAX_FAILURE_LINES) {
                let _ = writeln!(
                    out,
                    "  {}.{} in {}: {} ({})",
                    f.service, f.operation, f.region, f.code, f.status
                );
            }
            if self.failures.len() > MAX_FAILURE_LINES {
                let _ = writeln!(
                    out,
                    "  ... {} more (see --json-report)",
                    self.failures.len() - MAX_FAILURE_LINES
                );
            }
        }
        if !self.critical_path.is_empty() {
            let _ = writeln!(
                out,
                "\ncritical path (last chains to end: start-end, pages):"
            );
            for s in &self.critical_path {
                let _ = writeln!(
                    out,
                    "  {:>7}-{:<7} ms  {:>5} pages  {}.{} in {} ({})",
                    s.start_ms, s.end_ms, s.pages, s.service, s.operation, s.region, s.status
                );
            }
        }
        if !self.slowest.is_empty() {
            let _ = writeln!(out, "\nslowest chains:");
            for s in &self.slowest {
                let _ = writeln!(
                    out,
                    "  {:>7} ms  {}.{} in {} ({})",
                    s.ms, s.service, s.operation, s.region, s.status
                );
            }
        }
        out
    }

    /// The same content as JSON, for `--json-report` and the `sweeps.report` column.
    pub fn to_json(&self) -> serde_json::Value {
        let t = &self.timeline;
        json!({
            "status": self.status,
            "sweep_id": self.sweep_id,
            "account": self.account,
            "credentials_source": self.credentials_source,
            "regions": self.regions,
            "error": self.error,
            "timeline_ms": {
                "credentials": ms(t.credentials), "setup": ms(t.setup), "identity": ms(t.identity),
                "discovery": ms(t.discovery), "collection": ms(t.collection), "commit": ms(t.commit),
                "total": ms(t.total),
            },
            "totals": {
                "chains": self.chains, "requests": self.requests, "retries": self.retries,
                "bytes": self.bytes, "rows": self.rows, "failed": self.failed, "timed_out": self.timed_out,
                "unavailable": self.unavailable,
                "stale_scopes": self.stale_scopes,
                "throttles": self.throttles,
            },
            "lanes": self.lanes.iter().map(|l| json!({
                "service": l.service, "region": l.region, "bucket": l.bucket, "requests": l.requests,
                "throttles": l.throttles, "waited_ms": l.waited_ms, "rate": l.rate,
            })).collect::<Vec<_>>(),
            "unavailable_by_service": self.unavailable_by_service,
            "cpu_ms": self.cpu.map(|(u, s)| json!({ "user": ms(u), "system": ms(s) })),
            "operations": self.operations.iter().map(|op| json!({
                "service": op.service, "operation": op.operation, "chains": op.chains, "rows": op.rows,
                "pages": op.pages, "requests": op.requests, "retries": op.retries, "bytes": op.bytes,
                "failed": op.failed,
            })).collect::<Vec<_>>(),
            "failures": self.failures.iter().map(|f| json!({
                "service": f.service, "operation": f.operation, "region": f.region,
                "status": f.status, "code": f.code,
            })).collect::<Vec<_>>(),
            "critical_path": self.critical_path.iter().map(line_json).collect::<Vec<_>>(),
            "slowest": self.slowest.iter().map(line_json).collect::<Vec<_>>(),
        })
    }
}

fn line_json(s: &SlowLine) -> serde_json::Value {
    json!({
        "service": s.service, "operation": s.operation, "region": s.region,
        "start_ms": s.start_ms, "end_ms": s.end_ms, "pages": s.pages,
        "ms": s.ms, "status": s.status,
    })
}

fn ms(d: Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// `1536` becomes `1.5 KiB`.
pub fn human_bytes(n: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];
    let mut value = n as f64;
    let mut unit = 0;
    while value >= 1024.0 && unit + 1 < UNITS.len() {
        value /= 1024.0;
        unit += 1;
    }
    if unit == 0 {
        format!("{n} B")
    } else {
        format!("{value:.1} {}", UNITS[unit])
    }
}

/// User and system CPU time of this process, from `/proc/self/stat`. The
/// kernel reports these in clock ticks; USER_HZ is 100 on Linux.
pub fn cpu_time() -> Option<(Duration, Duration)> {
    const USER_HZ: u64 = 100;
    let stat = std::fs::read_to_string("/proc/self/stat").ok()?;
    // The command name is in parentheses and may contain spaces; fields follow the last ')'.
    let after = stat.rsplit_once(')')?.1;
    let fields: Vec<&str> = after.split_whitespace().collect();
    // `fields[0]` is field 3 (state), so utime (14) is index 11 and stime (15) is index 12.
    let ticks = |i: usize| fields.get(i)?.parse::<u64>().ok();
    let user = ticks(11)?;
    let system = ticks(12)?;
    Some((
        Duration::from_millis(user.saturating_mul(1000) / USER_HZ),
        Duration::from_millis(system.saturating_mul(1000) / USER_HZ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::Status;

    fn result(
        op: &'static str,
        region: &str,
        status: Status,
        rows: u64,
        ms: u64,
        record: bool,
    ) -> ChainResult {
        let entry = fastpath::ops::ALL
            .iter()
            .copied()
            .find(|e| e.meta.operation == op)
            .expect("op");
        ChainResult {
            kind: None,
            shard: None,
            entry,
            region: region.to_owned(),
            record,
            status,
            error_code: (status != Status::Ok).then(|| "AccessDenied".to_owned()),
            requests: 3,
            pages: 2,
            rows,
            bytes: 1536,
            retries: 1,
            throttles: 0,
            start: Duration::from_millis(10),
            end: Duration::from_millis(10 + ms),
            captured: Vec::new(),
        }
    }

    fn header() -> Header {
        Header {
            lanes: Vec::new(),
            status: "complete",
            sweep_id: Some(7),
            account: Some("123456789012".into()),
            credentials_source: "profile dev".into(),
            regions: vec!["eu-west-1".into(), "us-east-1".into()],
            timeline: Timeline {
                total: Duration::from_millis(1000),
                collection: Duration::from_millis(900),
                ..Timeline::default()
            },
            cpu: Some((Duration::from_millis(40), Duration::from_millis(5))),
            error: None,
        }
    }

    #[test]
    fn totals_and_operation_lines_add_up_over_recorded_chains() {
        let results = vec![
            result("ListUsers", "global", Status::Ok, 10, 50, true),
            result("ListUsers", "global", Status::Error, 0, 5, true),
            result("GetCallerIdentity", "us-east-1", Status::Ok, 1, 20, false),
        ];
        let report = Report::build(header(), &results);
        assert_eq!(report.chains, 2);
        assert_eq!(report.rows, 10);
        assert_eq!(report.requests, 9);
        assert_eq!(report.retries, 3);
        assert_eq!(report.failed, 1);
        assert_eq!(report.operations.len(), 1);
        assert_eq!(report.operations[0].failed, 1);
        assert_eq!(report.failures[0].code, "AccessDenied");
    }

    #[test]
    fn slowest_chains_are_the_ten_longest_by_elapsed_time() {
        let results: Vec<ChainResult> = (0..15)
            .map(|i| result("ListUsers", &format!("r{i}"), Status::Ok, 1, i * 10, true))
            .collect();
        let report = Report::build(header(), &results);
        assert_eq!(report.slowest.len(), SLOWEST);
        assert_eq!(report.slowest[0].ms, 140);
        assert!(report.slowest.windows(2).all(|w| w[0].ms >= w[1].ms));
    }

    #[test]
    fn human_report_shows_phases_operations_and_failures() {
        let results = vec![
            result("ListUsers", "global", Status::Ok, 10, 50, true),
            result("ListUsers", "eu-west-1", Status::Timeout, 0, 5, true),
        ];
        let text = Report::build(header(), &results).render();
        assert!(text.contains("fastsweep: complete (sweep 7)"), "{text}");
        assert!(text.contains("account 123456789012"), "{text}");
        assert!(text.contains("collection 900"), "{text}");
        assert!(text.contains("iam") && text.contains("ListUsers"), "{text}");
        assert!(text.contains("failed chains:"), "{text}");
        assert!(text.contains("in eu-west-1"), "{text}");
        assert!(text.contains("3.0 KiB"), "{text}");
    }

    #[test]
    fn json_report_has_the_same_numbers() {
        let results = vec![result("ListUsers", "global", Status::Ok, 10, 50, true)];
        let json = Report::build(header(), &results).to_json();
        assert_eq!(json["totals"]["rows"], 10);
        assert_eq!(json["sweep_id"], 7);
        assert_eq!(json["cpu_ms"]["user"], 40);
        assert_eq!(json["operations"][0]["operation"], "ListUsers");
    }

    #[test]
    fn bytes_are_shown_in_binary_units() {
        assert_eq!(human_bytes(0), "0 B");
        assert_eq!(human_bytes(1536), "1.5 KiB");
        assert_eq!(human_bytes(3 * 1024 * 1024), "3.0 MiB");
    }

    #[test]
    fn cpu_time_reads_this_process_when_proc_is_present() {
        if std::path::Path::new("/proc/self/stat").exists() {
            assert!(cpu_time().is_some());
        }
    }
}
