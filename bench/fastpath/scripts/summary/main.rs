#![forbid(unsafe_code)]

mod mock_startup;
mod sweep;

use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet},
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

fn render_ci(dir: &Path, ci: bool) -> Result<String> {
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

#[derive(Clone)]
struct BenchPair<T> {
    order: String,
    sequence: Vec<Client>,
    arms: BTreeMap<Client, T>,
}

struct CpuRun {
    iters: u64,
    rows: u64,
    ns: f64,
}

struct E2eRun {
    requests: u64,
    rows: u64,
    rate: f64,
    cpu: f64,
    user: f64,
    sys: f64,
    p50: f64,
    p99: f64,
}

struct PairedRun<'a, T> {
    work: u64,
    fast: &'a T,
    sdk: &'a T,
}

fn pair_order(row: &Value) -> Result<&str> {
    match string(row, "pair_order")? {
        "fast_first" => Ok("fast_first"),
        "sdk_first" => Ok("sdk_first"),
        _ => Err(missing("pair_order").into()),
    }
}

fn add_arm<T>(
    groups: &mut BTreeMap<(String, u64), BenchPair<T>>,
    pair: &str,
    round: u64,
    order: &str,
    client: Client,
    sample: T,
) -> Result<()> {
    let group = groups
        .entry((pair.to_owned(), round))
        .or_insert_with(|| BenchPair {
            order: order.to_owned(),
            sequence: Vec::with_capacity(2),
            arms: BTreeMap::new(),
        });
    if group.order != order {
        return Err(format!("pair {pair:?} round {round} has conflicting order metadata").into());
    }
    if group.arms.insert(client, sample).is_some() {
        return Err(format!("pair {pair:?} round {round} repeats a client arm").into());
    }
    group.sequence.push(client);
    Ok(())
}

fn validate_pairs<'a, T>(
    groups: &'a BTreeMap<(String, u64), BenchPair<T>>,
    expected: &[(String, usize)],
    counts: impl Fn(&T) -> (u64, u64),
) -> Result<BTreeMap<String, Vec<PairedRun<'a, T>>>> {
    let rounds: BTreeSet<_> = groups.keys().map(|(_, round)| *round).collect();
    let Some(last_round) = rounds.last().copied() else {
        return Err("benchmark input contains no paired rounds".into());
    };
    if rounds.first() != Some(&1) || usize::try_from(last_round)? != rounds.len() {
        return Err("benchmark rounds must be contiguous and start at 1".into());
    }
    if groups.len() != expected.len() * rounds.len() {
        return Err(format!(
            "expected {} case pairs across {} rounds, found {} pair records",
            expected.len(),
            rounds.len(),
            groups.len()
        )
        .into());
    }
    let expected_ids: BTreeSet<_> = expected.iter().map(|(pair, _)| pair.as_str()).collect();
    if let Some((pair, _)) = groups
        .keys()
        .find(|(pair, _)| !expected_ids.contains(pair.as_str()))
    {
        return Err(format!("unexpected benchmark pair {pair:?}").into());
    }

    let mut validated = BTreeMap::new();
    for (pair, index) in expected {
        let mut samples = Vec::with_capacity(rounds.len());
        let mut expected_work = None;
        let mut expected_rows = None;
        for round in 1..=last_round {
            let group = groups
                .get(&(pair.clone(), round))
                .ok_or_else(|| format!("missing pair {pair:?} round {round}"))?;
            let expected_order = if (round + *index as u64).is_multiple_of(2) {
                "fast_first"
            } else {
                "sdk_first"
            };
            if group.order != expected_order {
                return Err(format!(
                    "pair {pair:?} round {round} order {:?}, expected {expected_order:?}",
                    group.order
                )
                .into());
            }
            let expected_sequence = if expected_order == "fast_first" {
                [Client::Fast, Client::Sdk]
            } else {
                [Client::Sdk, Client::Fast]
            };
            if group.sequence.as_slice() != expected_sequence.as_slice() {
                return Err(format!(
                    "pair {pair:?} round {round} does not contain exactly one arm in declared order"
                )
                .into());
            }
            let fast = group
                .arms
                .get(&Client::Fast)
                .ok_or_else(|| format!("missing generated arm for {pair:?} round {round}"))?;
            let sdk = group
                .arms
                .get(&Client::Sdk)
                .ok_or_else(|| format!("missing SDK arm for {pair:?} round {round}"))?;
            let (fast_work, fast_rows) = counts(fast);
            let (sdk_work, sdk_rows) = counts(sdk);
            if fast_work == 0 || fast_rows == 0 {
                return Err(format!("pair {pair:?} round {round} completed no work").into());
            }
            if fast_work != sdk_work || fast_rows != sdk_rows {
                return Err(format!(
                    "pair {pair:?} round {round} completed work differs: generated={fast_work} requests/{fast_rows} rows, SDK={sdk_work} requests/{sdk_rows} rows"
                )
                .into());
            }
            if expected_work.is_some_and(|work| work != fast_work)
                || expected_rows.is_some_and(|rows| rows != fast_rows)
            {
                return Err(format!("pair {pair:?} changes work or output across rounds").into());
            }
            expected_work = Some(fast_work);
            expected_rows = Some(fast_rows);
            samples.push(PairedRun {
                work: fast_work,
                fast,
                sdk,
            });
        }
        validated.insert(pair.clone(), samples);
    }
    Ok(validated)
}

fn median(values: impl IntoIterator<Item = f64>) -> Result<f64> {
    let mut values: Vec<_> = values.into_iter().collect();
    values.sort_unstable_by(f64::total_cmp);
    let upper = *values.get(values.len() / 2).ok_or("empty median group")?;
    if values.len().is_multiple_of(2) {
        let lower = *values
            .get(values.len() / 2 - 1)
            .ok_or("empty median lower half")?;
        Ok((lower + upper) / 2.0)
    } else {
        Ok(upper)
    }
}

fn median_spread(values: impl IntoIterator<Item = f64>) -> Result<(f64, f64, f64)> {
    let values: Vec<_> = values.into_iter().collect();
    let median = median(values.iter().copied())?;
    let low = values
        .iter()
        .copied()
        .min_by(f64::total_cmp)
        .ok_or("empty spread")?;
    let high = values
        .iter()
        .copied()
        .max_by(f64::total_cmp)
        .ok_or("empty spread")?;
    Ok((median, low, high))
}

fn render_bench(dir: &Path) -> Result<String> {
    let mut cpu_groups = BTreeMap::new();
    rows(&dir.join("cpu.jsonl"), false, |row| {
        if string(&row, "mode")? != "cpu" {
            return Err(missing("mode=cpu").into());
        }
        let (case, client) = key(&row)?;
        let pair = format!("cpu:{}:{}", case.0, case.1);
        let logged_pair = string(&row, "pair")?;
        if logged_pair != pair.as_str() {
            return Err(
                format!("unexpected CPU pair label {logged_pair:?}; expected {pair:?}").into(),
            );
        }
        let ns = number(&row, "ns_per_req")?;
        if ns <= 0.0 {
            return Err(missing("ns_per_req").into());
        }
        add_arm(
            &mut cpu_groups,
            logged_pair,
            uint(&row, "round")?,
            pair_order(&row)?,
            client,
            CpuRun {
                iters: uint(&row, "iters")?,
                rows: uint(&row, "rows")?,
                ns,
            },
        )
    })?;
    let cpu_expected: Vec<_> = CPU_ORDER
        .iter()
        .enumerate()
        .map(|(index, (op, items, _))| (format!("cpu:{op}:{items}"), index))
        .collect();
    let cpu = validate_pairs(&cpu_groups, &cpu_expected, |run| (run.iters, run.rows))?;
    let round_count = cpu.values().next().ok_or("empty CPU coverage")?.len();

    let mut e2e_groups = BTreeMap::new();
    rows(&dir.join("e2e.jsonl"), false, |row| {
        let (case, client) = key(&row)?;
        let tls = row["tls"].as_bool().ok_or_else(|| missing("tls"))?;
        let transport = if tls { "https" } else { "http" };
        if uint(&row, "concurrency")? != 16 {
            return Err("end-to-end runs require concurrency 16".into());
        }
        let pair = format!("{transport}:{}:{}", case.0, case.1);
        let logged_pair = string(&row, "pair")?;
        if logged_pair != pair.as_str() {
            return Err(format!(
                "unexpected end-to-end pair label {logged_pair:?}; expected {pair:?}"
            )
            .into());
        }
        let rate = number(&row, "req_per_s")?;
        if rate <= 0.0 {
            return Err(missing("req_per_s").into());
        }
        add_arm(
            &mut e2e_groups,
            logged_pair,
            uint(&row, "round")?,
            pair_order(&row)?,
            client,
            E2eRun {
                requests: uint(&row, "requests")?,
                rows: uint(&row, "rows")?,
                rate,
                cpu: number(&row, "cpu_us_per_req")?,
                user: number(&row, "user_us_per_req")?,
                sys: number(&row, "sys_us_per_req")?,
                p50: number(&row, "p50_us")?,
                p99: number(&row, "p99_us")?,
            },
        )
    })?;
    let e2e_expected: Vec<_> = [(false, "http"), (true, "https")]
        .into_iter()
        .enumerate()
        .flat_map(|(transport_index, (_, transport))| {
            E2E_ORDER
                .iter()
                .enumerate()
                .map(move |(case_index, (op, items))| {
                    (
                        format!("{transport}:{op}:{items}"),
                        transport_index * E2E_ORDER.len() + case_index,
                    )
                })
        })
        .collect();
    let e2e = validate_pairs(&e2e_groups, &e2e_expected, |run| (run.requests, run.rows))?;
    if e2e
        .values()
        .next()
        .ok_or("empty end-to-end coverage")?
        .len()
        != round_count
    {
        return Err("CPU and end-to-end inputs have different round counts".into());
    }

    let mut out = String::from(
        "For ListRoles and DescribeInstances, the XML SDK baseline writes only scalar fields. The generated decoder also writes nested data. Matching page and row counts do not establish equivalent outputs for those cases.\n\n",
    );
    writeln!(
        out,
        "### Client CPU per request, in-process (paired median across {round_count} rounds; speedup spread is min–max)\n\n| case | protocol | iterations / round | generated median | SDK median | paired speedup median [min–max] |"
    )?;
    out.push_str("|---|---|---:|---:|---:|---:|\n");
    for (op, items, protocol) in CPU_ORDER {
        let pair = format!("cpu:{op}:{items}");
        let runs = &cpu[&pair];
        let generated = median(runs.iter().map(|run| run.fast.ns / 1000.0))?;
        let sdk = median(runs.iter().map(|run| run.sdk.ns / 1000.0))?;
        let (speedup, low, high) = median_spread(runs.iter().map(|run| run.sdk.ns / run.fast.ns))?;
        writeln!(
            out,
            "| {op} ×{items} | {protocol} | {} | {:.2} µs | {:.2} µs | {:.2}× [{low:.2}–{high:.2}] |",
            grouped(&runs[0].work.to_string()),
            generated,
            sdk,
            speedup
        )?;
    }

    for (tls, transport) in [(false, "HTTP"), (true, "HTTPS")] {
        writeln!(
            out,
            "\n### End-to-end loopback {transport}, concurrency 16, one client core (paired medians across {round_count} rounds; speedup spread is min–max)\n\n| case | client | req/s median | CPU µs/req (user+sys) median | p50 median | p99 median | requests / round | paired generated/SDK speedup median [min–max] |"
        )?;
        out.push_str("|---|---|---:|---:|---:|---:|---:|---:|\n");
        for (op, items) in E2E_ORDER {
            let scheme = if tls { "https" } else { "http" };
            let pair = format!("{scheme}:{op}:{items}");
            let runs = &e2e[&pair];
            let (speedup, low, high) =
                median_spread(runs.iter().map(|run| run.fast.rate / run.sdk.rate))?;
            for (client, label) in [(Client::Fast, "generated, tokio"), (Client::Sdk, "SDK")] {
                let samples: Vec<&E2eRun> = runs
                    .iter()
                    .map(|run| match client {
                        Client::Fast => run.fast,
                        Client::Sdk => run.sdk,
                    })
                    .collect();
                let rate = median(samples.iter().map(|run| run.rate))?;
                let cpu = median(samples.iter().map(|run| run.cpu))?;
                let user = median(samples.iter().map(|run| run.user))?;
                let sys = median(samples.iter().map(|run| run.sys))?;
                let p50 = median(samples.iter().map(|run| run.p50))?;
                let p99 = median(samples.iter().map(|run| run.p99))?;
                writeln!(
                    out,
                    "| {op} ×{items} | {label} | {} | {cpu:.1} ({user:.1}+{sys:.1}) | {p50:.1} µs | {p99:.1} µs | {} | {speedup:.2}× [{low:.2}–{high:.2}] |",
                    grouped(&format!("{rate:.0}")),
                    grouped(&runs[0].work.to_string())
                )?;
            }
        }
    }
    Ok(out)
}

fn render(dir: &Path, ci: bool) -> Result<String> {
    if ci {
        render_ci(dir, true)
    } else {
        render_bench(dir)
    }
}

fn entry() -> Result<()> {
    let mut args = env::args_os().skip(1);
    let mode = args.next();
    if let Some(mode @ ("mock-cache-counts" | "mock-setup-row")) =
        mode.as_deref().and_then(std::ffi::OsStr::to_str)
    {
        return mock_startup::entry(mode, args);
    }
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
    fn benchmark_view_uses_paired_medians_and_preserves_spread() -> Result<()> {
        let fixture = Fixture::new()?;
        write_bench_fixture(&fixture, false, false)?;
        let output = render(&fixture.0, false)?;
        assert!(output.contains("paired median across 2 rounds"));
        assert!(output.contains(
            "| ListViews ×1 | restJson1 | 500 | 1.50 µs | 5.50 µs | 4.00× [3.00–5.00] |"
        ));
        assert!(output.contains("| ListViews ×16 | generated, tokio | 15,000 |"));
        assert!(output.contains("1.50× [1.00–2.00]"));
        assert!(!output.contains("best of"));
        Ok(())
    }

    fn write_bench_fixture(fixture: &Fixture, bad_work: bool, missing_arm: bool) -> Result<()> {
        let mut cpu = String::new();
        for round in 1..=2_u64 {
            for (index, (op, items, _)) in CPU_ORDER.iter().enumerate() {
                let pair = format!("cpu:{op}:{items}");
                let order = if (round + index as u64).is_multiple_of(2) {
                    "fast_first"
                } else {
                    "sdk_first"
                };
                let clients = if order == "fast_first" {
                    ["fast", "sdk"]
                } else {
                    ["sdk", "fast"]
                };
                for client in clients {
                    let ns = match (round, client) {
                        (1, "fast") => 1000,
                        (2, "fast") => 2000,
                        (1, "sdk") => 5000,
                        _ => 6000,
                    };
                    writeln!(
                        cpu,
                        "{}",
                        serde_json::json!({"mode":"cpu","op":op,"items":items,"client":client,
                        "iters":500,"rows":1200,"ns_per_req":ns,"round":round,"pair":pair,"pair_order":order})
                    )?;
                }
            }
        }
        fixture.write("cpu.jsonl", cpu)?;

        let mut e2e = String::new();
        let mut pair_index = 0;
        for (tls, transport) in [(false, "http"), (true, "https")] {
            for (op, items) in E2E_ORDER {
                let pair = format!("{transport}:{op}:{items}");
                let index = pair_index;
                pair_index += 1;
                for round in 1..=2_u64 {
                    let order = if (round + index as u64).is_multiple_of(2) {
                        "fast_first"
                    } else {
                        "sdk_first"
                    };
                    let clients = if order == "fast_first" {
                        ["fast", "sdk"]
                    } else {
                        ["sdk", "fast"]
                    };
                    for client in clients {
                        if missing_arm
                            && round == 1
                            && pair == "http:ListViews:16"
                            && client == "sdk"
                        {
                            continue;
                        }
                        let rate = match (round, client) {
                            (1, "fast") => 20_000,
                            (2, "fast") | (_, "sdk") => 10_000,
                            _ => unreachable!(),
                        };
                        let requests = if bad_work && pair == "http:ListViews:16" && client == "sdk"
                        {
                            4_999
                        } else {
                            5_000
                        };
                        writeln!(
                            e2e,
                            "{}",
                            serde_json::json!({"tls":tls,"op":op,"items":items,"client":client,
                            "req_per_s":rate,"requests":requests,"rows":700,"concurrency":16,"cpu_us_per_req":4.0,
                            "user_us_per_req":3.0,"sys_us_per_req":1.0,"p50_us":5.0,"p99_us":9.0,
                            "round":round,"pair":pair,"pair_order":order})
                        )?;
                    }
                }
            }
        }
        fixture.write("e2e.jsonl", e2e)?;
        Ok(())
    }

    #[test]
    fn benchmark_view_rejects_missing_arms_and_unequal_completed_work() -> Result<()> {
        let missing = Fixture::new()?;
        write_bench_fixture(&missing, false, true)?;
        assert!(
            render(&missing.0, false)
                .is_err_and(|error| error.to_string().contains("exactly one arm"))
        );

        let unequal = Fixture::new()?;
        write_bench_fixture(&unequal, true, false)?;
        assert!(
            render(&unequal.0, false)
                .is_err_and(|error| error.to_string().contains("completed work differs"))
        );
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
