//! Read-only, opt-in EC2 root-volume-task pagination comparison.
//! `cargo run -p inventory-harness --no-default-features --features ec2-benchmark`
//! `--example ec2_root_task_shards -- --live PROFILE REGION [REGION ...]`
//! Add `--sizes` after `--live` to compare unfiltered sizes 1, 25, and omitted.
//! Use `--trace` after `--live` for per-page timing of unfiltered MaxResults=50 walks.
//! Use `--replay` after `--live` to test a parallel walk: two serial walks are compared
//! token by token, then every page is requested at once with the first walk's tokens,
//! immediately and again after a hold. `parallel` means each replayed page returned the
//! rows and the continuation it returned in the serial walk.
//! Use `--probe <spec>` after `--live` (repeatable) for single-setting walks that print
//! per-page CSV: `size:<n>` with `0` meaning omitted MaxResults, `tokens` for an
//! unfiltered MaxResults=50 walk that prints full NextTokens, and
//! `filter:<name>=<v1,v2,...>` for a filtered walk. `--endpoint <url>` overrides the
//! endpoint for every client.
//! The candidate matrix is bracketed by unfiltered MaxResults=50 references.
//! Regions and their shards run independently. A match requires parity and a lower elapsed time than both references.
//! Tokens, task IDs, credentials, and row payloads are never printed.
//! A zero-row reference is inconclusive. Any rejected request or failed comparison
//! makes the process exit nonzero, after the complete requested matrix is attempted.

use aws_config::{BehaviorVersion, Region, retry::RetryConfig};
use aws_sdk_ec2::{
    Client,
    error::ProvideErrorMetadata,
    types::{Filter, ReplaceRootVolumeTask},
};
use std::{
    collections::{BTreeMap, HashSet},
    time::{Duration, Instant},
};
use tokio::task::JoinSet;

#[path = "../../../bench/fastpath/fastpath/src/ec2_partition.rs"]
mod shard;

type Check<T> = Result<T, &'static str>;
type Rows = BTreeMap<String, ReplaceRootVolumeTask>;

#[derive(Default)]
struct Walk {
    rows: Rows,
    requests: usize,
    empty_continuations: usize,
    chains: usize,
    rejection: Option<String>,
}

impl Walk {
    fn reject(&mut self, reason: impl Into<String>) {
        if self.rejection.is_none() {
            self.rejection = Some(reason.into());
        }
    }

    fn insert(&mut self, row: ReplaceRootVolumeTask) {
        let Some(id) = row
            .replace_root_volume_task_id()
            .filter(|id| !id.is_empty())
        else {
            self.reject("missing task id");
            return;
        };
        if self.rows.insert(id.to_owned(), row).is_some() {
            self.reject("duplicate task id");
        }
    }

    fn merge(&mut self, other: Self) {
        self.requests = self.requests.saturating_add(other.requests);
        self.empty_continuations = self
            .empty_continuations
            .saturating_add(other.empty_continuations);
        self.chains = self.chains.saturating_add(other.chains);
        if self.rejection.is_none() {
            self.rejection = other.rejection;
        }
        for (id, row) in other.rows {
            if self.rows.insert(id, row).is_some() {
                self.reject("duplicate task across shards");
            }
        }
    }
}

fn page_next(
    seen: &mut HashSet<String>,
    next: Option<String>,
    empty: bool,
    empty_continuations: &mut usize,
) -> Check<Option<String>> {
    let Some(token) = next else {
        return Ok(None);
    };
    if token.is_empty() {
        return Err("empty continuation token");
    }
    if !seen.insert(token.clone()) {
        return Err("repeated continuation token");
    }
    if empty {
        *empty_continuations = empty_continuations.saturating_add(1);
    }
    Ok(Some(token))
}

fn safe_error_code(code: Option<&str>) -> String {
    code.filter(|value| {
        value.len() <= 64
            && value
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
    })
    .unwrap_or("transport")
    .to_owned()
}

fn matches_filter(filter: &Filter, instance_id: Option<&str>) -> bool {
    instance_id.is_some_and(|id| {
        filter.values().iter().any(|value| {
            value
                .strip_suffix('*')
                .map_or(id == value, |prefix| id.starts_with(prefix))
        })
    })
}

async fn chain(api: Client, filter: Option<Filter>, max_results: Option<i32>) -> Walk {
    chain_inner(api, filter, max_results, None).await
}

async fn trace_chain(
    api: Client,
    max_results: Option<i32>,
    trace: &mut (impl FnMut(usize, u128, usize, bool) + Send),
) -> Walk {
    chain_inner(api, None, max_results, Some(trace)).await
}

async fn chain_inner(
    api: Client,
    filter: Option<Filter>,
    max_results: Option<i32>,
    mut trace: Option<&mut (dyn FnMut(usize, u128, usize, bool) + Send)>,
) -> Walk {
    let mut walk = Walk {
        chains: 1,
        ..Walk::default()
    };
    let mut seen = HashSet::new();
    let mut token = None;
    loop {
        walk.requests = walk.requests.saturating_add(1);
        let page_started = trace.as_ref().map(|_| Instant::now());
        let response = match api
            .describe_replace_root_volume_tasks()
            .set_max_results(max_results)
            .set_filters(filter.clone().map(|filter| vec![filter]))
            .set_next_token(token.take())
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                walk.reject(safe_error_code(
                    error.as_service_error().and_then(|service| service.code()),
                ));
                return walk;
            }
        };
        let rows = response.replace_root_volume_tasks.unwrap_or_default();
        if let Some(trace) = trace.as_deref_mut() {
            let elapsed = page_started.map_or(0, |started| started.elapsed().as_micros());
            trace(
                walk.requests,
                elapsed,
                rows.len(),
                response.next_token.is_some(),
            );
        }
        let empty = rows.is_empty();
        for row in rows {
            if let Some(filter) = &filter
                && !matches_filter(filter, row.instance_id())
            {
                walk.reject("task outside requested instance-id shard");
            }
            walk.insert(row);
        }
        match page_next(
            &mut seen,
            response.next_token,
            empty,
            &mut walk.empty_continuations,
        ) {
            Ok(Some(next)) => token = Some(next),
            Ok(None) => return walk,
            Err(reason) => {
                walk.reject(reason);
                return walk;
            }
        }
    }
}

async fn sharded(api: &Client, requested: usize) -> Walk {
    let Some(parts) = shard::partition("i", requested) else {
        let mut walk = Walk::default();
        walk.reject("invalid shard count");
        return walk;
    };
    let mut jobs = JoinSet::new();
    for values in parts {
        let client = api.clone();
        let filter = Filter::builder()
            .name("instance-id")
            .set_values(Some(values))
            .build();
        jobs.spawn(async move { chain(client, Some(filter), Some(50)).await });
    }
    let mut result = Walk::default();
    while let Some(job) = jobs.join_next().await {
        match job {
            Ok(walk) => result.merge(walk),
            Err(_) => result.reject("shard task failed"),
        }
    }
    result
}

struct Sample {
    walk: Walk,
    micros: u128,
}

async fn measure(work: impl Future<Output = Walk>) -> Sample {
    let started = Instant::now();
    let walk = tokio::time::timeout(Duration::from_secs(120), work)
        .await
        .unwrap_or_else(|_| {
            let mut walk = Walk::default();
            walk.reject("timeout");
            walk
        });
    Sample {
        walk,
        micros: started.elapsed().as_micros(),
    }
}

fn compare_sample(before: &Walk, candidate: &Walk, after: &Walk) -> Check<()> {
    for walk in [before, candidate, after] {
        if let Some(rejection) = &walk.rejection {
            return Err(if rejection == "transport" || rejection == "timeout" {
                "request rejected or timed out"
            } else {
                "walk rejected"
            });
        }
    }
    if before.rows.is_empty() || after.rows.is_empty() {
        return Err("reference has zero task rows");
    }
    if before.rows != after.rows {
        return Err("unfiltered references changed");
    }
    if !before.rows.keys().eq(candidate.rows.keys()) {
        return Err("task identities differ");
    }
    if before.rows != candidate.rows {
        return Err("task payloads differ");
    }
    Ok(())
}

// A paired win is only a screening result. Repeat on representative data
// before changing any production collection behavior.
fn verdict(before: &Sample, candidate: &Sample, after: &Sample) -> Check<()> {
    compare_sample(&before.walk, &candidate.walk, &after.walk)?;
    if candidate.micros >= before.micros.min(after.micros) {
        return Err("did not beat both references");
    }
    Ok(())
}

/// One page of an unfiltered walk and the token that requested it.
struct Page {
    request: Option<String>,
    ids: Vec<String>,
    next: Option<String>,
    micros: u128,
}

const REPLAY_PAGE_BUDGET: usize = 64;
const REPLAY_HOLD: Duration = Duration::from_secs(60);

async fn page(api: &Client, token: Option<String>) -> Result<Page, String> {
    let started = Instant::now();
    let response = api
        .describe_replace_root_volume_tasks()
        .set_max_results(Some(50))
        .set_next_token(token.clone())
        .send()
        .await
        .map_err(|error| {
            safe_error_code(error.as_service_error().and_then(|service| service.code()))
        })?;
    let mut ids: Vec<String> = response
        .replace_root_volume_tasks
        .unwrap_or_default()
        .iter()
        .map(|row| {
            row.replace_root_volume_task_id()
                .unwrap_or_default()
                .to_owned()
        })
        .collect();
    ids.sort_unstable();
    Ok(Page {
        request: token,
        ids,
        next: response.next_token.filter(|next| !next.is_empty()),
        micros: started.elapsed().as_micros(),
    })
}

async fn token_walk(api: &Client) -> Result<Vec<Page>, String> {
    let mut pages = Vec::new();
    let mut seen = HashSet::new();
    let mut token = None;
    while pages.len() < REPLAY_PAGE_BUDGET {
        let fetched = page(api, token.take()).await?;
        let next = fetched.next.clone();
        pages.push(fetched);
        let Some(next) = next else {
            return Ok(pages);
        };
        if !seen.insert(next.clone()) {
            return Err("repeated continuation token".to_owned());
        }
        token = Some(next);
    }
    Err("page budget exceeded".to_owned())
}

struct Replay {
    micros: u128,
    slowest: u128,
    same: bool,
    rejection: Option<String>,
}

/// Request every page of a finished walk at once with the tokens it used.
async fn replay(api: &Client, reference: &[Page]) -> Replay {
    let started = Instant::now();
    let mut jobs = JoinSet::new();
    for (index, known) in reference.iter().enumerate() {
        let client = api.clone();
        let token = known.request.clone();
        jobs.spawn(async move { (index, page(&client, token).await) });
    }
    let mut result = Replay {
        micros: 0,
        slowest: 0,
        same: true,
        rejection: None,
    };
    while let Some(job) = jobs.join_next().await {
        match job {
            Ok((index, Ok(fetched))) => {
                result.slowest = result.slowest.max(fetched.micros);
                result.same &= reference
                    .get(index)
                    .is_some_and(|known| known.ids == fetched.ids && known.next == fetched.next);
            }
            Ok((_, Err(code))) => {
                result.rejection.get_or_insert(code);
            }
            Err(_) => {
                result
                    .rejection
                    .get_or_insert_with(|| "replay task failed".to_owned());
            }
        }
    }
    result.same &= result.rejection.is_none();
    result.micros = started.elapsed().as_micros();
    result
}

// A parallel walk is exhaustive only when each replayed page returns the
// continuation that requested its successor. Tokens that differ between two
// serial walks cannot be checked that way, even if AWS still accepts them.
fn replay_verdict(first: &[Page], second: &[Page], now: &Replay, held: &Replay) -> Check<()> {
    if first.len() < 2 {
        return Err("single page");
    }
    if !first
        .iter()
        .map(|page| &page.next)
        .eq(second.iter().map(|page| &page.next))
    {
        return Err("tokens differ between walks");
    }
    if !first
        .iter()
        .map(|page| &page.ids)
        .eq(second.iter().map(|page| &page.ids))
    {
        return Err("rows changed between walks");
    }
    if !now.same {
        return Err("replayed pages differ");
    }
    if !held.same {
        return Err("tokens stopped matching after the hold");
    }
    Ok(())
}

fn replay_row(region: &str, step: &str, micros: u128, pages: &[Page], slowest: u128, note: &str) {
    let rows: usize = pages.iter().map(|page| page.ids.len()).sum();
    println!(
        "{region},{step},{micros},{},{rows},{slowest},{note}",
        pages.len()
    );
}

async fn replay_region(name: &str, api: &Client, hold: Duration) -> bool {
    let limit = Duration::from_secs(120);
    let mut walks = Vec::new();
    for step in ["walk_1", "walk_2"] {
        let started = Instant::now();
        let pages = match tokio::time::timeout(limit, token_walk(api)).await {
            Ok(Ok(pages)) => pages,
            Ok(Err(reason)) => {
                println!("{name},{step},,,,,{reason}");
                return false;
            }
            Err(_) => {
                println!("{name},{step},,,,,timeout");
                return false;
            }
        };
        let slowest = pages.iter().map(|page| page.micros).max().unwrap_or(0);
        replay_row(
            name,
            step,
            started.elapsed().as_micros(),
            &pages,
            slowest,
            "",
        );
        walks.push(pages);
    }
    let (Some(first), Some(second)) = (walks.first(), walks.get(1)) else {
        return false;
    };
    let mut replays = Vec::new();
    for (step, wait) in [("replay_now", Duration::ZERO), ("replay_held", hold)] {
        tokio::time::sleep(wait).await;
        let Ok(sample) = tokio::time::timeout(limit, replay(api, first)).await else {
            println!("{name},{step},,,,,timeout");
            return false;
        };
        let note =
            sample
                .rejection
                .as_deref()
                .unwrap_or(if sample.same { "matched" } else { "differs" });
        replay_row(name, step, sample.micros, first, sample.slowest, note);
        replays.push(sample);
    }
    let (Some(now), Some(held)) = (replays.first(), replays.get(1)) else {
        return false;
    };
    let verdict = replay_verdict(first, second, now, held);
    println!("{name},verdict,,,,,{}", verdict.err().unwrap_or("parallel"));
    verdict.is_ok()
}

#[derive(Clone, Copy)]
enum Mode {
    Shards,
    Sizes,
    Trace,
    Replay,
    Probe,
}

#[derive(Clone)]
struct Probe {
    label: String,
    max_results: Option<i32>,
    filter: Option<Filter>,
    print_tokens: bool,
}

fn probe_count(value: &str) -> Result<Option<i32>, String> {
    let count: i32 = value
        .parse()
        .map_err(|_| format!("bad probe size {value}"))?;
    if count > 50 {
        return Err(format!("probe size out of range {value}"));
    }
    if count == 0 {
        return Ok(None);
    }
    Ok(Some(count))
}

fn parse_probe(spec: &str) -> Result<Probe, String> {
    if let Some(value) = spec.strip_prefix("size:") {
        let max_results = probe_count(value)?;
        return Ok(Probe {
            label: spec.to_owned(),
            max_results,
            filter: None,
            print_tokens: false,
        });
    }
    if spec == "tokens" {
        return Ok(Probe {
            label: spec.to_owned(),
            max_results: Some(50),
            filter: None,
            print_tokens: true,
        });
    }
    if let Some(value) = spec.strip_prefix("filter:") {
        let Some((name, values)) = value.split_once('=') else {
            return Err("filter spec needs name=values".to_owned());
        };
        if name.is_empty() {
            return Err("empty filter name".to_owned());
        }
        let list: Vec<String> = values
            .split(',')
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .collect();
        let filter = Filter::builder()
            .name(name.to_owned())
            .set_values(Some(list))
            .build();
        return Ok(Probe {
            label: spec.to_owned(),
            max_results: Some(50),
            filter: Some(filter),
            print_tokens: false,
        });
    }
    Err(format!("unknown probe spec {spec}"))
}

async fn probe_chain(api: &Client, probe: &Probe, name: &str) -> bool {
    let mut seen = HashSet::new();
    let mut token: Option<String> = None;
    let mut page = 0usize;
    loop {
        let started = Instant::now();
        let mut request = api
            .describe_replace_root_volume_tasks()
            .set_max_results(probe.max_results);
        if let Some(filter) = &probe.filter {
            request = request.set_filters(Some(vec![filter.clone()]));
        }
        let response = match request.set_next_token(token.take()).send().await {
            Ok(response) => response,
            Err(error) => {
                let code =
                    safe_error_code(error.as_service_error().and_then(|service| service.code()));
                println!("{},{},{},error,{code},,", name, probe.label, page);
                return false;
            }
        };
        let elapsed = started.elapsed().as_micros();
        let rows = response.replace_root_volume_tasks.unwrap_or_default().len();
        let next = response.next_token.filter(|next| !next.is_empty());
        let token_len = next.as_ref().map_or(0, |next| next.len());
        let shown = if probe.print_tokens {
            next.clone().unwrap_or_default()
        } else {
            String::new()
        };
        println!(
            "{},{},{},{},{},{},{},{}",
            name,
            probe.label,
            page,
            elapsed,
            rows,
            next.is_some(),
            token_len,
            shown
        );
        page += 1;
        let Some(next) = next else {
            return true;
        };
        if page >= 128 {
            println!("{},{},,,,,,page-budget", name, probe.label);
            return false;
        }
        if !seen.insert(next.clone()) {
            println!("{},{},,,,,,repeated-token", name, probe.label);
            return false;
        }
        token = Some(next);
    }
}

async fn probe_region(name: &str, api: &Client, probes: &[Probe]) -> bool {
    let mut accepted = true;
    for probe in probes {
        accepted &= probe_chain(api, probe, name).await;
    }
    accepted
}

fn report(region: &str, label: &str, sample: &Sample, comparison: Check<()>) {
    let walk = &sample.walk;
    let status = if walk.rejection.is_some() {
        "rejected"
    } else if label == "reference" {
        "reference"
    } else if comparison.is_err() {
        "rejected"
    } else {
        "matched"
    };
    let reason = walk
        .rejection
        .as_deref()
        .or_else(|| comparison.err())
        .unwrap_or("");
    println!(
        "{region},{label},{},{},{},{},{},{status},{reason}",
        sample.micros,
        walk.requests,
        walk.chains,
        walk.empty_continuations,
        walk.rows.len()
    );
}

// Hold one pair of references around the complete matrix. Printing their times is
// essential: a quick rejection must never look like a sharding speedup.
async fn region(name: String, api: Client, mode: Mode, probes: Vec<Probe>) -> bool {
    if matches!(mode, Mode::Probe) {
        return probe_region(&name, &api, &probes).await;
    }
    if matches!(mode, Mode::Replay) {
        return replay_region(&name, &api, REPLAY_HOLD).await;
    }
    if matches!(mode, Mode::Trace) {
        let mut trace = |page, elapsed_us, rows, has_next| {
            println!("{name},{page},{elapsed_us},{rows},{has_next}");
        };
        let sample = measure(trace_chain(api, Some(50), &mut trace)).await;
        if let Some(reason) = sample.walk.rejection {
            eprintln!("trace rejected for {name}: {reason}");
            return false;
        }
        return true;
    }
    let before = measure(chain(api.clone(), None, Some(50))).await;
    report(&name, "reference", &before, Ok(()));
    let mut samples = Vec::new();
    match mode {
        Mode::Shards => {
            for n in [2, 4, 8, 16] {
                samples.push((format!("shards_{n}"), measure(sharded(&api, n)).await));
            }
        }
        Mode::Sizes => {
            for (label, size) in [
                ("size_1", Some(1)),
                ("size_25", Some(25)),
                ("size_omitted", None),
            ] {
                samples.push((
                    label.to_owned(),
                    measure(chain(api.clone(), None, size)).await,
                ));
            }
        }
        Mode::Trace | Mode::Replay | Mode::Probe => return true,
    }
    let after = measure(chain(api, None, Some(50))).await;
    let mut accepted = true;
    for (label, candidate) in samples {
        let verdict = verdict(&before, &candidate, &after);
        report(&name, &label, &candidate, verdict);
        accepted &= verdict.is_ok();
    }
    report(&name, "reference", &after, Ok(()));
    accepted
}

#[tokio::main]
async fn main() -> Result<(), String> {
    let mut raw_args = std::env::args().skip(1);
    if raw_args.next().as_deref() != Some("--live") {
        return Err(
            "usage: --live [--sizes|--trace|--replay|--probe <spec>|--endpoint <url>] PROFILE REGION [REGION ...]"
                .to_owned(),
        );
    }
    let mut remaining: Vec<_> = raw_args.collect();
    let mut probes: Vec<Probe> = Vec::new();
    let mut endpoint: Option<String> = None;
    let mut mode = Mode::Shards;
    let mut cursor = 0;
    while let Some(token) = remaining.get(cursor).cloned() {
        match token.as_str() {
            "--sizes" => {
                mode = Mode::Sizes;
                remaining.remove(cursor);
            }
            "--trace" => {
                mode = Mode::Trace;
                remaining.remove(cursor);
            }
            "--replay" => {
                mode = Mode::Replay;
                remaining.remove(cursor);
            }
            "--probe" => {
                let spec = remaining
                    .get(cursor + 1)
                    .cloned()
                    .ok_or_else(|| "missing probe spec".to_owned())?;
                probes.push(parse_probe(&spec)?);
                remaining.remove(cursor + 1);
                remaining.remove(cursor);
            }
            "--endpoint" => {
                endpoint = Some(
                    remaining
                        .get(cursor + 1)
                        .cloned()
                        .ok_or_else(|| "missing endpoint".to_owned())?,
                );
                remaining.remove(cursor + 1);
                remaining.remove(cursor);
            }
            _ => cursor += 1,
        }
    }
    if !probes.is_empty() {
        mode = Mode::Probe;
    }
    let mut args = remaining.into_iter();
    let profile = args
        .next()
        .filter(|value| !value.is_empty())
        .ok_or_else(|| "missing profile".to_owned())?;
    let regions: Vec<_> = args.collect();
    if regions.is_empty()
        || regions.iter().any(|name| {
            name.is_empty()
                || !name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
        })
        || regions.iter().collect::<HashSet<_>>().len() != regions.len()
    {
        return Err("supply distinct regions".to_owned());
    }
    let config = aws_config::defaults(BehaviorVersion::latest())
        .profile_name(profile)
        .region(Region::new(
            regions.first().ok_or("missing region")?.clone(),
        ))
        .retry_config(RetryConfig::standard().with_max_attempts(1))
        .load()
        .await;
    if matches!(mode, Mode::Trace) {
        println!("region,page,elapsed_us,rows,has_next");
    } else if matches!(mode, Mode::Probe) {
        println!("region,spec,page,elapsed_us,rows,has_next,token_len,next_token");
    } else if matches!(mode, Mode::Replay) {
        println!("region,step,microseconds,pages,rows,slowest_page_us,result");
    } else {
        println!(
            "region,setting,microseconds,requests,chains,empty_continuations,rows,comparison,rejection"
        );
    }
    let mut jobs = JoinSet::new();
    for name in regions {
        let mut builder =
            aws_sdk_ec2::config::Builder::from(&config).region(Region::new(name.clone()));
        if let Some(url) = &endpoint {
            builder = builder.endpoint_url(url.clone());
        }
        let client = Client::from_conf(builder.build());
        jobs.spawn(region(name, client, mode, probes.clone()));
    }
    let mut failed = false;
    while let Some(job) = jobs.join_next().await {
        failed |= !matches!(job, Ok(true));
    }
    if failed {
        Err(if matches!(mode, Mode::Trace) {
            "one or more trace walks failed".to_owned()
        } else if matches!(mode, Mode::Replay) {
            "one or more regions must keep the serial walk".to_owned()
        } else if matches!(mode, Mode::Probe) {
            "one or more probe walks failed".to_owned()
        } else {
            "one or more comparisons were rejected".to_owned()
        })
    } else {
        Ok(())
    }
}

#[cfg(test)]
#[path = "ec2_root_task_shards/tests.rs"]
mod tests;
