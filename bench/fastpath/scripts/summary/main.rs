#![forbid(unsafe_code)]

mod sweep;

use serde_json::Value;
use std::{
    collections::BTreeMap,
    env,
    error::Error,
    fmt::Write as _,
    fs::File,
    io::{self, BufRead, BufReader},
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Case = (String, u64);
type E2e = BTreeMap<(bool, Case, Client), Best>;

const CPU_ORDER: [(&str, u64, &str); 8] = [
    ("ListViews", 1, "restJson1"),
    ("ListViews", 16, "restJson1"),
    ("ListResources", 1, "restJson1"),
    ("ListResources", 16, "restJson1"),
    ("ListResources", 100, "restJson1"),
    ("ListRoles", 16, "awsQuery (XML)"),
    ("ListRoles", 100, "awsQuery (XML)"),
    ("DescribeInstances", 16, "ec2Query (XML)"),
];
const E2E_ORDER: [(&str, u64); 5] = [
    ("ListViews", 16),
    ("ListResources", 16),
    ("ListResources", 100),
    ("ListRoles", 16),
    ("DescribeInstances", 16),
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Client {
    Fast,
    Sdk,
}

struct Best {
    rate: f64,
    cpu: f64,
    user: f64,
    sys: f64,
    p50: f64,
    p99: f64,
    requests: u64,
}

struct Cpu {
    ns: f64,
    gb: Option<f64>,
}

fn missing(field: &str) -> io::Error {
    io::Error::other(format!("missing or invalid field {field:?}"))
}

fn number(row: &Value, field: &str) -> Result<f64> {
    row[field]
        .as_f64()
        .filter(|value| value.is_finite())
        .ok_or_else(|| missing(field).into())
}

fn uint(row: &Value, field: &str) -> Result<u64> {
    row[field].as_u64().ok_or_else(|| missing(field).into())
}

fn string<'a>(row: &'a Value, field: &str) -> Result<&'a str> {
    row[field].as_str().ok_or_else(|| missing(field).into())
}

fn key(row: &Value) -> Result<(Case, Client)> {
    let client = match string(row, "client")? {
        "fast" => Client::Fast,
        "sdk" => Client::Sdk,
        _ => return Err(missing("client").into()),
    };
    Ok(((string(row, "op")?.into(), uint(row, "items")?), client))
}

fn rows(path: &Path, optional: bool, mut record: impl FnMut(Value) -> Result<()>) -> Result<()> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(error) if optional && error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("{}: {error}", path.display()).into()),
    };
    for (index, line) in BufReader::new(file).lines().enumerate() {
        let row = || -> Result<Value> { Ok(serde_json::from_str(&line?)?) };
        row()
            .and_then(&mut record)
            .map_err(|error| format!("{}:{}: {error}", path.display(), index + 1))?;
    }
    Ok(())
}

fn grouped(digits: &str) -> String {
    let (sign, digits) = digits
        .strip_prefix('-')
        .map_or(("", digits), |rest| ("-", rest));
    let mut out = sign.to_owned();
    for (position, c) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

fn render(dir: &Path, ci: bool) -> Result<String> {
    let mut out = String::new();
    if ci {
        let mut seen = false;
        let mut encoding = String::new();
        rows(&dir.join("platform.jsonl"), true, |row| {
            if !seen {
                out.push_str("\n**Decode, same machine: SIMD backend vs portable scanner** (µs per page, best of 7)\n\n| operation | page | SIMD backend | SIMD | portable | SIMD speedup | SIMD GB/s |\n|---|---|---|---|---|---|---|\n");
                seen = true;
            }
            if row.get("simd_us").is_some() {
                writeln!(
                    out,
                    "| {} ×{} | {:.0} KB | {} | {:.1} | {:.1} | **{:.2}×** | {:.2} |",
                    string(&row, "op")?,
                    uint(&row, "items")?,
                    number(&row, "page_bytes")? / 1024.0,
                    string(&row, "simd")?,
                    number(&row, "simd_us")?,
                    number(&row, "portable_us")?,
                    number(&row, "simd_speedup")?,
                    number(&row, "simd_gbps")?
                )?;
            }
            if row["op"].as_str() == Some("encode+sign+frame") {
                writeln!(
                    encoding,
                    "\nRequest encode + SigV4 + framing: **{:.2} µs**",
                    number(&row, "ns")? / 1000.0
                )?;
            }
            Ok(())
        })?;
        out.push_str(&encoding);
    }

    let mut cpu = BTreeMap::<(Case, Client), Cpu>::new();
    rows(&dir.join("cpu.jsonl"), ci, |row| {
        let key = key(&row)?;
        let ns = number(&row, "ns_per_req")?;
        if ns <= 0.0 {
            return Err(missing("ns_per_req").into());
        }
        if cpu.get(&key).is_none_or(|old| ns < old.ns) {
            let gb = if !ci && row.get("gb_per_s").is_some() {
                Some(number(&row, "gb_per_s")?)
            } else {
                None
            };
            cpu.insert(key, Cpu { ns, gb });
        }
        Ok(())
    })?;
    let pair = |case: &Case| -> Result<(&Cpu, &Cpu)> {
        let f = cpu.get(&(case.clone(), Client::Fast));
        let s = cpu.get(&(case.clone(), Client::Sdk));
        f.zip(s).ok_or_else(|| {
            format!("missing generated/SDK CPU pair for {} ×{}", case.0, case.1).into()
        })
    };
    if ci && !cpu.is_empty() {
        out.push_str("\n**Client CPU per request, in-process, generated vs official SDK** (best of 3)\n\n| case | generated | SDK | speedup |\n|---|---|---|---|\n");
        let cases: std::collections::BTreeSet<_> = cpu.keys().map(|(c, _)| c).collect();
        for case in cases {
            let (f, s) = pair(case)?;
            writeln!(
                out,
                "| {} ×{} | {:.2} µs | {:.1} µs | **{:.0}×** |",
                case.0,
                case.1,
                f.ns / 1000.0,
                s.ns / 1000.0,
                s.ns / f.ns
            )?;
        }
    } else if !ci {
        out.push_str("### Client CPU per request, in-process (no network), best of rounds\n\n| case | protocol | generated | official SDK | speedup | generated throughput |\n|---|---|---|---|---|---|\n");
        for (op, n, proto) in CPU_ORDER {
            let (f, s) = pair(&(op.into(), n))?;
            let gb =
                f.gb.map_or_else(String::new, |gb| format!(" ({gb:.1} GB/s)"));
            writeln!(
                out,
                "| {op} ×{n} | {proto} | {:.2} µs | {:.1} µs | **{:.0}×** | {} req/s/core{gb} |",
                f.ns / 1000.0,
                s.ns / 1000.0,
                s.ns / f.ns,
                grouped(&format!("{:.0}", 1e9 / f.ns))
            )?;
        }
    }

    let mut e2e = E2e::new();
    rows(&dir.join("e2e.jsonl"), ci, |row| {
        let (case, client) = key(&row)?;
        let tls = row["tls"].as_bool().ok_or_else(|| missing("tls"))?;
        let rate = number(&row, "req_per_s")?;
        let entry = e2e.entry((tls, case, client));
        let requests = if ci { 0 } else { uint(&row, "requests")? };
        let best = |requests| -> Result<Best> {
            Ok(Best {
                rate,
                requests,
                cpu: number(&row, "cpu_us_per_req")?,
                user: number(&row, "user_us_per_req")?,
                sys: number(&row, "sys_us_per_req")?,
                p50: number(&row, "p50_us")?,
                p99: number(&row, "p99_us")?,
            })
        };
        match entry {
            std::collections::btree_map::Entry::Vacant(entry) => {
                entry.insert(best(requests)?);
            }
            std::collections::btree_map::Entry::Occupied(mut entry) => {
                let total = entry
                    .get()
                    .requests
                    .checked_add(requests)
                    .ok_or("request count overflow")?;
                if rate > entry.get().rate {
                    entry.insert(best(total)?);
                } else {
                    entry.get_mut().requests = total;
                }
            }
        }
        Ok(())
    })?;

    let metrics = |b: &Best| {
        format!(
            "{} | {:.1} ({:.1}+{:.1}) | {:.0} µs | {:.0} µs",
            grouped(&format!("{:.0}", b.rate)),
            b.cpu,
            b.user,
            b.sys,
            b.p50,
            b.p99
        )
    };
    if ci {
        if !e2e.is_empty() {
            out.push_str("\n**End-to-end loopback, 16 connections, client + mock server on this machine** (best of 3)\n\n| transport | case | client | req/s | client CPU µs/req (user+sys) | p50 | p99 |\n|---|---|---|---|---|---|---|\n");
            for ((tls, (op, n), client), best) in &e2e {
                let proto = if *tls { "HTTPS" } else { "HTTP" };
                let client = if *client == Client::Fast {
                    "generated"
                } else {
                    "SDK"
                };
                writeln!(
                    out,
                    "| {proto} | {op} ×{n} | {client} | {} |",
                    metrics(best)
                )?;
            }
        }
        if out.is_empty() {
            out.push('\n');
        }
    } else {
        for (tls, proto) in [(false, "HTTP"), (true, "HTTPS (rustls/aws-lc-rs)")] {
            writeln!(
                out,
                "\n### End-to-end loopback {proto}, concurrency 16, one client core (best of rounds)\n\n| case | client | req/s | CPU µs/req (user+sys) | p50 | p99 | timed requests |\n|---|---|---|---|---|---|---|"
            )?;
            for (op, n) in E2E_ORDER {
                for (client, label) in [(Client::Fast, "generated, tokio"), (Client::Sdk, "SDK")] {
                    if let Some(best) = e2e.get(&(tls, (op.into(), n), client)) {
                        writeln!(
                            out,
                            "| {op} ×{n} | {label} | {} | {} |",
                            metrics(best),
                            grouped(&best.requests.to_string())
                        )?;
                    }
                }
            }
        }
    }
    Ok(out)
}

fn entry() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args.next();
    if mode.as_deref().is_some_and(|mode| mode == "sweep") {
        return sweep::entry(args);
    }
    let cis = match mode.as_deref().and_then(std::ffi::OsStr::to_str) {
        None | Some("ci") => true,
        Some("bench") => false,
        _ => return Err("usage: fastpath-summary [ci|bench] [results directory]".into()),
    };
    let dir = args
        .next()
        .map_or_else(|| PathBuf::from("."), PathBuf::from);
    if args.next().is_some() {
        return Err("too many arguments".into());
    }
    print!("{}", render(&dir, cis)?);
    Ok(())
}

fn main() -> ExitCode {
    if let Err(error) = entry() {
        eprintln!("{error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, time::UNIX_EPOCH};

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Result<Self> {
            let dir = env::temp_dir().join(format!(
                "fastpath-report-{}-{}",
                std::process::id(),
                UNIX_EPOCH.elapsed()?.as_nanos()
            ));
            fs::create_dir(&dir)?;
            Ok(Self(dir))
        }
        fn write(&self, file: &str, contents: impl AsRef<[u8]>) -> Result<()> {
            Ok(fs::write(self.0.join(file), contents)?)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn ci_markdown_exact() -> Result<()> {
        let fixture = Fixture::new()?;
        fixture.write("platform.jsonl", concat!(
            r#"{"op":"encode+sign+frame","ns":8134}"#, "\n",
            r#"{"op":"ListViews","items":16,"page_bytes":2560,"simd":"test","simd_us":12.25,"portable_us":24.5,"simd_speedup":2,"simd_gbps":2.125}"#, "\n",
        ))?;
        fixture.write(
            "cpu.jsonl",
            concat!(
                r#"{"op":"ListViews","items":16,"client":"sdk","ns_per_req":4200}"#,
                "\n",
                r#"{"op":"ListViews","items":16,"client":"fast","ns_per_req":2100}"#,
                "\n",
                r#"{"op":"ListViews","items":16,"client":"fast","ns_per_req":1000}"#,
                "\n",
            ),
        )?;
        fixture.write("e2e.jsonl", concat!(
            r#"{"tls":true,"op":"ListViews","items":16,"client":"sdk","req_per_s":2300,"cpu_us_per_req":2,"user_us_per_req":1,"sys_us_per_req":1,"p50_us":8,"p99_us":9}"#, "\n",
            r#"{"tls":false,"op":"ListViews","items":16,"client":"fast","req_per_s":12345,"cpu_us_per_req":4.5,"user_us_per_req":2.2,"sys_us_per_req":2.3,"p50_us":2.5,"p99_us":4.5}"#, "\n",
            r#"{"tls":false,"op":"ListViews","items":16,"client":"fast","req_per_s":12345,"cpu_us_per_req":99,"user_us_per_req":98,"sys_us_per_req":1,"p50_us":23,"p99_us":24}"#, "\n",
        ))?;
        assert_eq!(
            render(&fixture.0, true)?,
            concat!(
                "\n**Decode, same machine: SIMD backend vs portable scanner** (µs per page, best of 7)\n\n",
                "| operation | page | SIMD backend | SIMD | portable | SIMD speedup | SIMD GB/s |\n",
                "|---|---|---|---|---|---|---|\n",
                "| ListViews ×16 | 2 KB | test | 12.2 | 24.5 | **2.00×** | 2.12 |\n",
                "\nRequest encode + SigV4 + framing: **8.13 µs**\n",
                "\n**Client CPU per request, in-process, generated vs official SDK** (best of 3)\n\n",
                "| case | generated | SDK | speedup |\n|---|---|---|---|\n",
                "| ListViews ×16 | 1.00 µs | 4.2 µs | **4×** |\n",
                "\n**End-to-end loopback, 16 connections, client + mock server on this machine** (best of 3)\n\n",
                "| transport | case | client | req/s | client CPU µs/req (user+sys) | p50 | p99 |\n",
                "|---|---|---|---|---|---|---|\n",
                "| HTTP | ListViews ×16 | generated | 12,345 | 4.5 (2.2+2.3) | 2 µs | 4 µs |\n",
                "| HTTPS | ListViews ×16 | SDK | 2,300 | 2.0 (1.0+1.0) | 8 µs | 9 µs |\n",
            )
        );
        Ok(())
    }

    #[test]
    fn benchmark_view_uses_min_cpu_max_rate_and_sums_rounds() -> Result<()> {
        let fixture = Fixture::new()?;
        let mut cpu = String::new();
        for (op, n, _) in CPU_ORDER.into_iter().rev() {
            for (client, ns) in [("fast", 800), ("sdk", 6000), ("fast", 400)] {
                writeln!(
                    cpu,
                    "{}",
                    serde_json::json!({"op": op,"items":n,"client":client,"ns_per_req":ns,"gb_per_s":2.54})
                )?;
            }
        }
        fixture.write("cpu.jsonl", cpu)?;
        let mut e2e = String::new();
        for (rate, reqs, p50) in [(12000, 1002, 10), (16000, 2000, 5), (14000, 5100, 99)] {
            writeln!(
                e2e,
                "{}",
                serde_json::json!({"op":"ListViews","items":16,"tls":false,"client":"fast",
                "req_per_s":rate,"requests":reqs,"cpu_us_per_req":4,"user_us_per_req":3,"sys_us_per_req":1,"p50_us":p50,"p99_us":8})
            )?;
        }
        fixture.write("e2e.jsonl", e2e)?;
        let output = render(&fixture.0, false)?;
        assert_eq!(
            output
                .lines()
                .filter(|line| line.contains("req/s/core"))
                .count(),
            8
        );
        let expected = "| ListViews ×1 | restJson1 | 0.40 µs | 6.0 µs | **15×** | 2,500,000 req/s/core (2.5 GB/s) |";
        assert_eq!(output.lines().nth(4), Some(expected));
        assert!(output.contains(
            "| ListViews ×16 | generated, tokio | 16,000 | 4.0 (3.0+1.0) | 5 µs | 8 µs | 8,102 |\n"
        ));
        assert!(output.contains("### End-to-end loopback HTTPS (rustls/aws-lc-rs)"));
        assert!(!output.contains("99 µs"));
        Ok(())
    }

    #[test]
    fn missing_ci_logs_are_empty_but_malformed_or_unpaired_fail() -> Result<()> {
        let fixture = Fixture::new()?;
        assert_eq!(render(&fixture.0, true)?, "\n");
        assert!(render(&fixture.0, false).is_err());
        fixture.write(
            "cpu.jsonl",
            r#"{"op":"ListViews","items":16,"client":"fast","ns_per_req":1}"#,
        )?;
        assert!(
            render(&fixture.0, true)
                .is_err_and(|e| e.to_string().contains("missing generated/SDK CPU pair"))
        );
        fixture.write("cpu.jsonl", "{broken")?;
        assert!(render(&fixture.0, true).is_err_and(|e| e.to_string().contains("cpu.jsonl:1:")));
        Ok(())
    }
}
