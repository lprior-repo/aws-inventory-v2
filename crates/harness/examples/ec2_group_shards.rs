//! Read-only experiment on a live account.
//! `cargo run -p inventory-harness --no-default-features --features ec2-benchmark`
//! `--example ec2_group_shards -- --live PROFILE REGION [REGION ...]`
//! Each timed sample loads a fresh SDK configuration and runs all regions in parallel.
//! Timing includes SDK setup and API calls, without database writes.
//! Compare each candidate with both enclosing unfiltered walks. A timing win
//! requires a strict improvement and at least one region exercising the requested
//! chain count. A partial matrix exits nonzero even when individual pairs win.
//! A collection error or any change in inventory invalidates the entire run.
//! Zero means an exhaustive regional walk. Positive values include group discovery.
//! No records or tokens are logged. Every round compares full modeled SDK values.
use aws_config::{BehaviorVersion, Region, retry::RetryConfig};
use aws_sdk_ec2::{
    Client,
    types::{Filter, SecurityGroupRule},
};
use std::{
    collections::{BTreeMap, HashSet},
    time::{Duration, Instant},
};
use tokio::task::JoinSet;

type Check<T> = Result<T, &'static str>;
type Rules = BTreeMap<String, SecurityGroupRule>;

#[derive(Default)]
struct Walk {
    rules: Rules,
    requests: usize,
    empty_continuations: usize,
    chains: usize,
}

impl Walk {
    fn merge(&mut self, other: Self) -> Check<()> {
        self.requests = self.requests.saturating_add(other.requests);
        self.empty_continuations = self
            .empty_continuations
            .saturating_add(other.empty_continuations);
        self.chains = self.chains.saturating_add(other.chains);
        for (id, row) in other.rules {
            if self.rules.insert(id, row).is_some() {
                return Err("rule appeared in multiple shards");
            }
        }
        Ok(())
    }

    fn page(
        &mut self,
        seen: &mut HashSet<String>,
        next: Option<String>,
        empty: bool,
    ) -> Check<Option<String>> {
        self.requests = self.requests.saturating_add(1);
        if let Some(token) = &next {
            if token.is_empty() || !seen.insert(token.clone()) {
                return Err("invalid or repeated continuation token");
            }
            if empty {
                self.empty_continuations = self.empty_continuations.saturating_add(1);
            }
        }
        Ok(next)
    }
}

async fn groups(api: &Client, walk: &mut Walk) -> Check<Vec<String>> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    let mut token = None;
    loop {
        let response = api
            .describe_security_groups()
            .max_results(1000)
            .set_next_token(token)
            .send()
            .await
            .map_err(|_| "DescribeSecurityGroups failed")?;
        let empty = response.security_groups().is_empty();
        for group in response.security_groups() {
            ids.push(
                group
                    .group_id()
                    .filter(|s| !s.is_empty())
                    .ok_or("missing group id")?
                    .to_owned(),
            );
        }
        token = walk.page(&mut seen, response.next_token, empty)?;
        if token.is_none() {
            break;
        }
    }
    ids.sort_unstable();
    if ids.is_empty() || ids.windows(2).any(|pair| pair.first() == pair.last()) {
        return Err("empty or duplicate group inventory");
    }
    Ok(ids)
}

async fn chain(api: Client, ids: Option<Vec<String>>) -> Check<Walk> {
    let mut walk = Walk {
        chains: 1,
        ..Walk::default()
    };
    let filter = ids.as_ref().map(|values| {
        vec![
            Filter::builder()
                .name("group-id")
                .set_values(Some(values.clone()))
                .build(),
        ]
    });
    let mut seen = HashSet::new();
    let mut token = None;
    loop {
        let page = api
            .describe_security_group_rules()
            .max_results(1000)
            .set_filters(filter.clone())
            .set_next_token(token)
            .send()
            .await
            .map_err(|_| "DescribeSecurityGroupRules failed")?;
        let empty = page.security_group_rules().is_empty();
        for row in page.security_group_rules.unwrap_or_default() {
            if let Some(group_ids) = &ids {
                let group = row.group_id.as_ref().ok_or("missing group on rule")?;
                if group_ids.binary_search(group).is_err() {
                    return Err("rule outside requested groups");
                }
            }
            let id = row
                .security_group_rule_id()
                .filter(|s| !s.is_empty())
                .ok_or("missing rule id")?
                .to_owned();
            if walk.rules.insert(id, row).is_some() {
                return Err("duplicate rule on chain");
            }
        }
        token = walk.page(&mut seen, page.next_token, empty)?;
        if token.is_none() {
            return Ok(walk);
        }
    }
}

fn partitions(ids: &[String], requested: usize) -> impl Iterator<Item = Vec<String>> + '_ {
    // EC2 allows up to 200 filter values per request. Increase the chain count
    // when needed, and report the actual count separately from the requested one.
    let chains = requested.max(ids.len().div_ceil(200)).min(ids.len());
    (0..chains).map(move |offset| ids.iter().skip(offset).step_by(chains).cloned().collect())
}

async fn region(api: Client, n: usize) -> Check<Walk> {
    if n == 0 {
        return chain(api, None).await;
    }
    let mut walk = Walk::default();
    let ids = groups(&api, &mut walk).await?;
    let mut tasks = JoinSet::new();
    for part in partitions(&ids, n) {
        tasks.spawn(chain(api.clone(), Some(part)));
    }
    while let Some(task) = tasks.join_next().await {
        walk.merge(task.map_err(|_| "chain task failed")??)?;
    }
    Ok(walk)
}

type Inventory = BTreeMap<String, Walk>;
async fn collect(profile: &str, regions: &[String], n: usize) -> Check<Inventory> {
    let cfg = aws_config::defaults(BehaviorVersion::latest())
        .profile_name(profile)
        .region(Region::new(
            regions.first().ok_or("missing regions")?.clone(),
        ))
        .retry_config(RetryConfig::standard().with_max_attempts(1))
        .load()
        .await;
    let mut tasks = JoinSet::new();
    for name in regions {
        let client = Client::from_conf(
            aws_sdk_ec2::config::Builder::from(&cfg)
                .region(Region::new(name.clone()))
                .build(),
        );
        let key = name.clone();
        tasks.spawn(async move { (key, region(client, n).await) });
    }
    let mut results = Inventory::new();
    while let Some(job) = tasks.join_next().await {
        let (name, walk) = job.map_err(|_| "region task failed")?;
        results.insert(name, walk?);
    }
    Ok(results)
}

fn verify(baseline: &Inventory, candidate: &Inventory) -> Check<()> {
    if !baseline.keys().eq(candidate.keys()) {
        return Err("region set changed");
    }
    for (name, reference) in baseline {
        let walk = candidate.get(name).ok_or("missing region")?;
        if !reference.rules.keys().eq(walk.rules.keys()) {
            return Err("rule identities changed");
        }
        if reference.rules != walk.rules {
            return Err("rule payloads changed");
        }
    }
    Ok(())
}

struct Sample {
    requested: usize,
    micros: u128,
    rule_chains: usize,
    regions_at_target: usize,
    requests: usize,
    empty_continuations: usize,
    rows: usize,
}

impl Sample {
    fn summarize(requested: usize, micros: u128, inventory: &Inventory) -> Check<Self> {
        let total = |f: fn(&Walk) -> usize| {
            inventory
                .values()
                .map(f)
                .fold(0usize, usize::saturating_add)
        };
        let rows = total(|w| w.rules.len());
        if rows == 0 {
            return Err("empty reference cannot demonstrate coverage");
        }
        Ok(Self {
            requested,
            micros,
            rule_chains: total(|w| w.chains),
            regions_at_target: inventory.values().filter(|w| w.chains == requested).count(),
            requests: total(|w| w.requests),
            empty_continuations: total(|w| w.empty_continuations),
            rows,
        })
    }

    // Called only after all regional identities and payloads in this round
    // (including its trailing reference) have matched the initial baseline.
    fn verdict(&self, before: u128, after: u128) -> Check<&'static str> {
        if self.requested == 0 {
            return Ok("reference");
        }
        if self.regions_at_target == 0 {
            return Err("requested fanout not exercised");
        }
        if self.micros >= before.min(after) {
            return Err("did not beat both references");
        }
        Ok("faster")
    }
}

fn report(round: usize, samples: &[Sample]) -> Check<bool> {
    let Some((first, rest)) = samples.split_first() else {
        return Err("missing leading reference");
    };
    let Some((last, candidates)) = rest.split_last() else {
        return Err("missing trailing reference");
    };
    if first.requested != 0 || last.requested != 0 || candidates.is_empty() {
        return Err("unbracketed comparison");
    }
    let mut passed = true;
    for sample in samples {
        let verdict = sample.verdict(first.micros, last.micros);
        passed &= verdict.is_ok();
        println!(
            "{round},{},{},{},{},{},{},{},{}",
            sample.requested,
            sample.rule_chains,
            sample.regions_at_target,
            sample.micros,
            sample.requests,
            sample.empty_continuations,
            sample.rows,
            verdict.unwrap_or_else(|reason| reason),
        );
    }
    Ok(passed)
}

#[tokio::main]
async fn main() -> Check<()> {
    let mut args = std::env::args().skip(1);
    if args.next().as_deref() != Some("--live") {
        return Err("usage: --live PROFILE REGION [REGION ...]");
    }
    let profile = args
        .next()
        .filter(|s| !s.is_empty())
        .ok_or("missing profile")?;
    let regions: Vec<_> = args.collect();
    if regions.is_empty()
        || regions.iter().any(String::is_empty)
        || regions.iter().collect::<HashSet<_>>().len() != regions.len()
    {
        return Err("supply distinct regions");
    }
    println!(
        "round,requested_partitions,rule_chains,regions_at_target,microseconds,requests,empty_continuations,rows,comparison"
    );
    let mut reference = None;
    let mut passed = true;
    for (round, order) in [
        [0, 1, 2, 4, 8, 16, 0],
        [0, 16, 8, 4, 2, 1, 0],
        [0, 4, 2, 16, 1, 8, 0],
    ]
    .into_iter()
    .enumerate()
    {
        let mut samples = Vec::with_capacity(order.len());
        for n in order {
            let start = Instant::now();
            let sample =
                tokio::time::timeout(Duration::from_secs(120), collect(&profile, &regions, n))
                    .await
                    .map_err(|_| "regional comparison timed out")??;
            let elapsed = start.elapsed().as_micros();
            if let Some(first) = &reference {
                verify(first, &sample)?;
            }
            samples.push(Sample::summarize(n, elapsed, &sample)?);
            reference.get_or_insert(sample);
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
        passed &= report(round, &samples)?;
    }
    if !passed {
        return Err("one or more comparisons were slower or inconclusive");
    }
    Ok(())
}

#[cfg(test)]
#[path = "ec2_group_shards/tests.rs"]
mod tests;
