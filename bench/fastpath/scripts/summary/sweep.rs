use super::{Result, string, uint};
use serde_json::{Map, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fmt::Write as _,
    fs,
    io::Write as _,
    path::{Path, PathBuf},
    process::Command,
};

struct Options {
    runs: u64,
    resources: u64,
    regions: u64,
    latency: i64,
    jitter: i64,
    scenario: String,
    cap: String,
    hz: u64,
    delay: String,
    partial: String,
    postgres: String,
}
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Complete,
    Partial,
}
impl Status {
    fn parse(value: &str) -> Result<Self> {
        match value {
            "complete" => Ok(Self::Complete),
            "partial" => Ok(Self::Partial),
            _ => Err(format!("unexpected JSON report status {value:?}").into()),
        }
    }
    const fn label(self) -> &'static str {
        match self {
            Self::Complete => "complete",
            Self::Partial => "partial",
        }
    }
}
struct Delta {
    connections: u64,
    admitted: u64,
    throttled: u64,
}
struct Row {
    status: Status,
    wall: u64,
    collection: u64,
    commit: u64,
    requests: u64,
    pages: u64,
    retries: u64,
    rows: u64,
    cpu: f64,
    mock_cpu: f64,
    stats: Delta,
    slowest: String,
}
fn json(dir: &Path, name: &str) -> Result<Value> {
    let path = dir.join(name);
    serde_json::from_slice(&fs::read(&path)?)
        .map_err(|error| format!("{}: {error}", path.display()).into())
}
fn object<'a>(value: &'a Value, field: &str) -> Result<&'a Map<String, Value>> {
    value[field]
        .as_object()
        .ok_or_else(|| format!("missing or invalid {field} object").into())
}
fn add(a: u64, b: u64) -> Result<u64> {
    a.checked_add(b)
        .ok_or_else(|| "counter sum overflow".into())
}
fn delta(old: u64, new: u64, label: &str) -> Result<u64> {
    new.checked_sub(old)
        .ok_or_else(|| format!("decreasing {label} counter").into())
}
fn keys<'a>(a: &'a Map<String, Value>, b: &'a Map<String, Value>) -> BTreeSet<&'a String> {
    a.keys().chain(b.keys()).collect()
}
fn counters(old: &Value, new: &Value) -> Result<Delta> {
    let connections = delta(
        uint(old, "connections")?,
        uint(new, "connections")?,
        "connections",
    )?
    .checked_sub(1)
    .ok_or("connection counter had no after-probe increment")?;
    let (old_throttle, new_throttle) = (&old["throttle"], &new["throttle"]);
    let (a, b) = (
        object(old_throttle, "throttled_by_scope")?,
        object(new_throttle, "throttled_by_scope")?,
    );
    let mut throttled = 0;
    for key in keys(a, b) {
        let old = if a.contains_key(key) {
            uint(&old_throttle["throttled_by_scope"], key)?
        } else {
            0
        };
        let new = b
            .get(key)
            .ok_or_else(|| format!("scope counter disappeared for {key:?}"))?
            .as_u64()
            .ok_or("invalid after scope counter")?;
        throttled = add(throttled, delta(old, new, key)?)?;
    }
    let (a, b) = (
        object(old_throttle, "buckets")?,
        object(new_throttle, "buckets")?,
    );
    let mut admitted = 0;
    for key in keys(a, b) {
        let new = b
            .get(key)
            .ok_or_else(|| format!("bucket counter disappeared for {key:?}"))?;
        for field in ["admitted", "throttled"] {
            let old = a.get(key).map_or(Ok(0), |value| uint(value, field))?;
            let change = delta(old, uint(new, field)?, &format!("{field} bucket {key:?}"))?;
            if field == "admitted" {
                admitted = add(admitted, change)?;
            }
        }
    }
    Ok(Delta {
        connections,
        admitted,
        throttled,
    })
}
fn tsv<const N: usize>(dir: &Path, file: &str) -> Result<Vec<(String, [i64; N])>> {
    let raw = fs::read_to_string(dir.join(file))?;
    let mut rows: Vec<(String, [i64; N])> = Vec::new();
    for (index, line) in raw.lines().enumerate() {
        let mut values = line.split('\t');
        let key = values.next().ok_or("missing TSV key")?;
        let mut fields = [0; N];
        for field in &mut fields {
            *field = values.next().ok_or("missing TSV value")?.trim().parse()?;
        }
        if values.next().is_some() {
            return Err(format!("extra TSV field in {file}:{}", index + 1).into());
        }
        if let Some((_, previous)) = rows.iter_mut().find(|(name, _)| name == key) {
            *previous = fields;
        } else {
            rows.push((key.to_owned(), fields));
        }
    }
    Ok(rows)
}
struct Inputs {
    ticks: BTreeMap<String, [i64; 2]>,
    overflows: Vec<(String, [i64; 2])>,
    exits: BTreeMap<String, [i64; 1]>,
    warm: String,
}
impl Inputs {
    fn load(dir: &Path) -> Result<Self> {
        let mock = fs::read_to_string(dir.join("mock.err"))?;
        Ok(Self {
            ticks: tsv(dir, "mock_ticks.tsv")?.into_iter().collect(),
            exits: tsv(dir, "exit_codes.tsv")?.into_iter().collect(),
            overflows: tsv(dir, "listen_overflows.tsv")?,
            warm: mock
                .lines()
                .filter_map(|line| line.strip_prefix("warm:"))
                .next_back()
                .map_or("not reported", str::trim)
                .to_owned(),
        })
    }
    fn row(&self, dir: &Path, name: &str, options: &Options) -> Result<Row> {
        let [before, after] = self.ticks.get(name).ok_or("missing mock tick row")?;
        let report = json(dir, &format!("{name}.json"))?;
        let status = Status::parse(string(&report, "status")?)?;
        let exit = self.exits.get(name).map(|row| row[0]);
        if exit.is_none_or(|code| (code == 0) != (status == Status::Complete)) {
            return Err(format!(
                "JSON status {:?} disagrees with exit code {exit:?}",
                status.label()
            )
            .into());
        }
        if status == Status::Partial && options.partial == "fail" {
            return Err("partial report under PARTIAL_POLICY=fail".into());
        }
        let stats = counters(
            &json(dir, &format!("stats_before_{name}.json"))?,
            &json(dir, &format!("stats_{name}.json"))?,
        )?;
        let total = &report["totals"];
        uint(total, "failed")?;
        let timeline = &report["timeline_ms"];
        let ops = match report.get("operations") {
            None => &[][..],
            Some(value) => value
                .as_array()
                .ok_or("invalid operations array")?
                .as_slice(),
        };
        let pages = ops.iter().try_fold(0_u64, |sum, op| {
            let count = if op.get("pages").is_some() {
                uint(op, "pages")?
            } else {
                0
            };
            add(sum, count)
        })?;
        let cpu = match report.get("cpu_ms") {
            Some(Value::Null) => 0.0,
            Some(value) => add(uint(value, "user")?, uint(value, "system")?)? as f64 / 1000.0,
            None => return Err("missing cpu_ms".into()),
        };
        let slow = report["slowest"]
            .as_array()
            .ok_or("missing or invalid slowest array")?;
        let slowest = match slow.first() {
            None => "-".into(),
            Some(slow) => format!(
                "{}.{} in {}, {} pages, {} ms",
                string(slow, "service")?,
                string(slow, "operation")?,
                string(slow, "region")?,
                uint(slow, "pages")?,
                uint(slow, "ms")?
            ),
        };
        Ok(Row {
            status,
            slowest,
            cpu,
            pages,
            stats,
            mock_cpu: after
                .checked_sub(*before)
                .ok_or("mock tick difference overflow")? as f64
                / options.hz as f64,
            wall: uint(timeline, "total")?,
            collection: uint(timeline, "collection")?,
            commit: uint(timeline, "commit")?,
            requests: uint(total, "requests")?,
            retries: uint(total, "retries")?,
            rows: uint(total, "rows")?,
        })
    }
}
fn median(group: &[&Row], field: impl Fn(&Row) -> f64) -> Result<f64> {
    let mut numbers: Vec<_> = group.iter().map(|&row| field(row)).collect();
    numbers.sort_unstable_by(f64::total_cmp);
    let mid = numbers.len() / 2;
    let upper = *numbers.get(mid).ok_or("empty median group")?;
    if numbers.len().is_multiple_of(2) {
        let lower = *numbers
            .get(mid.saturating_sub(1))
            .ok_or("empty median lower half")?;
        Ok((lower + upper) / 2.0)
    } else {
        Ok(upper)
    }
}
fn host() -> String {
    let cpu = fs::read_to_string("/proc/cpuinfo")
        .ok()
        .and_then(|raw| {
            raw.lines()
                .find(|line| line.starts_with("model name"))
                .and_then(|line| line.split_once(':'))
                .map(|(_, name)| name.trim().to_owned())
        })
        .unwrap_or_else(|| "unknown".into());
    let mem = fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|raw| {
            raw.lines()
                .find(|line| line.starts_with("MemTotal"))
                .and_then(|line| line.split_ascii_whitespace().nth(1))
                .and_then(|n| n.parse::<u64>().ok())
        })
        .map_or_else(|| "unknown".into(), |kb| format!("{} MiB", kb / 1024));
    let command = |name: &str, args: &[&str]| {
        Command::new(name)
            .args(args)
            .output()
            .ok()
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
    };
    let kernel = command("uname", &["-sr"]).unwrap_or_default();
    let cpus = command("getconf", &["_NPROCESSORS_ONLN"])
        .filter(|s| s.parse::<u64>().is_ok())
        .unwrap_or_else(|| "None".into());
    format!("{cpu}, {cpus} vCPU, {mem} RAM, {kernel}")
}
fn render(dir: &Path, options: &Options, host: &str) -> Result<String> {
    let inputs = Inputs::load(dir)?;
    let row = |name: &str| {
        inputs
            .row(dir, name, options)
            .map_err(|error| format!("{name}: {error}"))
    };
    let rows = (1..=options.runs)
        .map(|i| row(&format!("run{i}")))
        .collect::<std::result::Result<Vec<_>, _>>()?;
    let nodb = row("nodb")?;
    let mut out = String::new();
    let cap = if options.cap.is_empty() {
        String::new()
    } else {
        format!(", every page capped at {} items", options.cap)
    };
    writeln!(out, "Scenario: {}\nHost: {host}", options.scenario)?;
    writeln!(
        out,
        "Workload: {} resources over {} regions, latency {} +/- {} ms, TLS, PostgreSQL {} (unix socket){cap}",
        options.resources, options.regions, options.latency, options.jitter, options.postgres
    )?;
    writeln!(
        out,
        "Mock warm-up: {}\n\nPartial policy: {}",
        inputs.warm, options.partial
    )?;
    out.push_str("| run | status | wall ms | collection ms | commit ms | requests | connections | pages | retries | rows | throttle admitted | throttle limited | CPU s | mock CPU s | slowest chain |\n");
    out.push_str("|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n");
    for (index, r) in rows.iter().enumerate() {
        writeln!(
            out,
            "| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {:.2} | {:.2} | {} |",
            index + 1,
            r.status.label(),
            r.wall,
            r.collection,
            r.commit,
            r.requests,
            r.stats.connections,
            r.pages,
            r.retries,
            r.rows,
            r.stats.admitted,
            r.stats.throttled,
            r.cpu,
            r.mock_cpu,
            r.slowest
        )?;
    }
    for (label, status) in [
        ("full median", Status::Complete),
        ("partial median", Status::Partial),
    ] {
        let group: Vec<_> = rows.iter().filter(|r| r.status == status).collect();
        if !group.is_empty() {
            let med = |field: fn(&Row) -> f64| median(&group, field);
            writeln!(
                out,
                "{label}: wall={:.0} ms collection={:.0} ms commit={:.0} ms requests={:.0} connections={:.0} pages={:.0} retries={:.0} rows={:.0} CPU={:.2} s mock_CPU={:.2} s",
                med(|r| r.wall as f64)?,
                med(|r| r.collection as f64)?,
                med(|r| r.commit as f64)?,
                med(|r| r.requests as f64)?,
                med(|r| r.stats.connections as f64)?,
                med(|r| r.pages as f64)?,
                med(|r| r.retries as f64)?,
                med(|r| r.rows as f64)?,
                med(|r| r.cpu)?,
                med(|r| r.mock_cpu)?
            )?;
        }
    }
    writeln!(
        out,
        "\nAccept delay: {} ms per new connection",
        options.delay
    )?;
    out.push_str("ListenOverflows per sweep: ");
    for (i, (name, [before, after])) in inputs.overflows.iter().enumerate() {
        if i > 0 {
            out.push_str(", ");
        }
        write!(
            out,
            "{name} {}",
            after
                .checked_sub(*before)
                .ok_or("listen overflow difference overflow")?
        )?;
    }
    writeln!(
        out,
        "\n--no-db run: status {}, wall {} ms, collection {} ms, requests {}, connections {}, pages {}, rows {}, CPU {:.2} s, mock CPU {:.2} s, slowest {}",
        nodb.status.label(),
        nodb.wall,
        nodb.collection,
        nodb.requests,
        nodb.stats.connections,
        nodb.pages,
        nodb.rows,
        nodb.cpu,
        nodb.mock_cpu,
        nodb.slowest
    )?;
    Ok(out)
}
pub(super) fn entry(args: impl Iterator<Item = OsString>) -> Result<()> {
    let args: Vec<_> = args.collect();
    let [
        dir,
        runs,
        resources,
        regions,
        latency,
        jitter,
        scenario,
        cap,
        hz,
        delay,
        partial,
        postgres,
    ] = args.as_slice()
    else {
        return Err("usage: fastpath-summary sweep OUT RUNS RESOURCES REGIONS LATENCY JITTER SCENARIO PAGE_CAP CLK_TCK ACCEPT_DELAY PARTIAL_POLICY PG_VERSION".into());
    };
    let text = |value: &OsString| {
        value
            .clone()
            .into_string()
            .map_err(|_| "expected UTF-8 sweep argument")
    };
    let options = Options {
        runs: text(runs)?.parse()?,
        resources: text(resources)?.parse()?,
        regions: text(regions)?.parse()?,
        latency: text(latency)?.parse()?,
        jitter: text(jitter)?.parse()?,
        scenario: text(scenario)?,
        cap: text(cap)?,
        hz: text(hz)?.parse()?,
        delay: text(delay)?,
        partial: text(partial)?,
        postgres: text(postgres)?,
    };
    if options.hz == 0 || !matches!(options.partial.as_str(), "allow" | "fail") {
        return Err("invalid CLK_TCK or partial policy".into());
    }
    std::io::stdout()
        .lock()
        .write_all(render(&PathBuf::from(dir), &options, &host())?.as_bytes())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn report_exact_bytes_and_policy_guards() -> Result<()> {
        struct Temp(PathBuf);
        impl Drop for Temp {
            fn drop(&mut self) {
                let _ = fs::remove_dir_all(&self.0);
            }
        }
        let temp = Temp(std::env::temp_dir().join(format!(
            "sweep-summary-{}-{}",
            std::process::id(),
            std::time::UNIX_EPOCH.elapsed()?.as_nanos()
        )));
        fs::create_dir(&temp.0)?;
        let write = |name: &str, text: &str| fs::write(temp.0.join(name), text);
        write(
            "mock_ticks.tsv",
            "run1\t100\t115\nrun2\t200\t225\nrun3\t40\t50\nnodb\t50\t55\n",
        )?;
        write("exit_codes.tsv", "run1\t0\nrun2\t3\nrun3\t0\nnodb\t0\n")?;
        write(
            "listen_overflows.tsv",
            "run2\t1\t3\nrun1\t4\t4\nrun3\t4\t5\nnodb\t5\t5\n",
        )?;
        write("mock.err", "warm: stale\nunused\nwarm: ready\n")?;
        let old = json!({"connections":10,"throttle":{"throttled_by_scope":{"a":5},"buckets":{"a":{"admitted":12,"throttled":4}}}});
        let new = json!({"connections":16,"throttle":{"throttled_by_scope":{"a":7,"b":1},"buckets":{"a":{"admitted":19,"throttled":8},"b":{"admitted":1,"throttled":1}}}});
        for (name, status, wall, cpu) in [
            ("run1", "complete", 501, json!({"user":1000,"system":250})),
            ("run2", "partial", 800, Value::Null),
            ("run3", "complete", 504, json!({"user":1100,"system":250})),
            ("nodb", "complete", 400, Value::Null),
        ] {
            write(&format!("stats_before_{name}.json"), &old.to_string())?;
            write(&format!("stats_{name}.json"), &new.to_string())?;
            let slow = if name == "nodb" {
                json!([])
            } else {
                json!([{"service":"ec2","operation":"DescribeInstances","region":"us-east-1","pages":2,"ms":300}])
            };
            let report = json!({"status":status,"timeline_ms":{"total":wall,"collection":300,"commit":10},
                "totals":{"requests":9,"retries":1,"rows":8,"failed":0},"operations":[{"pages":2},{},{"pages":1}],
                "slowest":slow,"cpu_ms":cpu});
            write(&format!("{name}.json"), &report.to_string())?;
        }
        let mut options = Options {
            runs: 3,
            resources: 25,
            regions: 2,
            latency: 50,
            jitter: 20,
            scenario: "deep".into(),
            cap: "2".into(),
            hz: 100,
            delay: "1".into(),
            partial: "allow".into(),
            postgres: "16.11".into(),
        };
        let host = "fixture, 4 vCPU, 1024 MiB RAM, Linux fixture";
        assert_eq!(
            render(&temp.0, &options, host)?,
            concat!(
                "Scenario: deep\nHost: fixture, 4 vCPU, 1024 MiB RAM, Linux fixture\n",
                "Workload: 25 resources over 2 regions, latency 50 +/- 20 ms, TLS, PostgreSQL 16.11 (unix socket), every page capped at 2 items\n",
                "Mock warm-up: ready\n\nPartial policy: allow\n",
                "| run | status | wall ms | collection ms | commit ms | requests | connections | pages | retries | rows | throttle admitted | throttle limited | CPU s | mock CPU s | slowest chain |\n",
                "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|\n",
                "| 1 | complete | 501 | 300 | 10 | 9 | 5 | 3 | 1 | 8 | 8 | 3 | 1.25 | 0.15 | ec2.DescribeInstances in us-east-1, 2 pages, 300 ms |\n",
                "| 2 | partial | 800 | 300 | 10 | 9 | 5 | 3 | 1 | 8 | 8 | 3 | 0.00 | 0.25 | ec2.DescribeInstances in us-east-1, 2 pages, 300 ms |\n",
                "| 3 | complete | 504 | 300 | 10 | 9 | 5 | 3 | 1 | 8 | 8 | 3 | 1.35 | 0.10 | ec2.DescribeInstances in us-east-1, 2 pages, 300 ms |\n",
                "full median: wall=502 ms collection=300 ms commit=10 ms requests=9 connections=5 pages=3 retries=1 rows=8 CPU=1.30 s mock_CPU=0.12 s\n",
                "partial median: wall=800 ms collection=300 ms commit=10 ms requests=9 connections=5 pages=3 retries=1 rows=8 CPU=0.00 s mock_CPU=0.25 s\n",
                "\nAccept delay: 1 ms per new connection\nListenOverflows per sweep: run2 2, run1 0, run3 1, nodb 0\n",
                "--no-db run: status complete, wall 400 ms, collection 300 ms, requests 9, connections 5, pages 3, rows 8, CPU 0.00 s, mock CPU 0.05 s, slowest -\n",
            )
        );
        options.partial = "fail".into();
        assert!(
            render(&temp.0, &options, host)
                .is_err_and(|err| err.to_string().contains("run2: partial report"))
        );
        options.partial = "allow".into();
        write("exit_codes.tsv", "run1\t0\nrun2\t0\nrun3\t0\nnodb\t0\n")?;
        assert!(
            render(&temp.0, &options, host).is_err_and(|err| err.to_string().contains("disagrees"))
        );
        Ok(())
    }

    #[test]
    fn missing_decreasing_and_malformed_throttle_counters_fail() {
        let old = json!({"connections":10,"throttle":{"throttled_by_scope":{"a":5},"buckets":{"a":{"admitted":12,"throttled":4}}}});
        let new = json!({"connections":16,"throttle":{"throttled_by_scope":{},"buckets":{"a":{"admitted":19,"throttled":8}}}});
        assert!(counters(&old, &new).is_err_and(|err| err.to_string().contains("disappeared")));
        let new = json!({"connections":16,"throttle":{"throttled_by_scope":{"a":7},"buckets":{"a":{"admitted":19,"throttled":3}}}});
        assert!(counters(&old, &new).is_err_and(|err| err.to_string().contains("decreasing")));
        let new =
            json!({"connections":16,"throttle":{"throttled_by_scope":{"a":true},"buckets":{}}});
        assert!(
            counters(&old, &new).is_err_and(|err| err.to_string().contains("invalid after scope"))
        );
        let new = json!({"connections":10,"throttle":{"throttled_by_scope":{"a":5},"buckets":{}}});
        assert!(
            counters(&old, &new)
                .is_err_and(|err| err.to_string().contains("no after-probe increment"))
        );
    }
}
