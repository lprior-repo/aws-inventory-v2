//! Read-only experiment on a live account.
//! `cargo run -p inventory-harness --no-default-features --features ec2-benchmark`
//! `--example ec2_group_shards -- --live PROFILE REGION [REGION ...]`
//! Each timed sample loads a fresh SDK configuration and runs all regions in parallel.
//! Timing includes SDK setup and API calls, without database writes.
//! Discard the whole run if any comparison fails.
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
    if regions.is_empty() || regions.iter().collect::<HashSet<_>>().len() != regions.len() {
        return Err("supply distinct regions");
    }
    println!("round,exact_partitions,active_chains,microseconds,requests,empty_continuations,rows");
    let mut reference = None;
    for (round, order) in [
        [0, 1, 2, 4, 8, 16, 0],
        [0, 16, 8, 4, 2, 1, 0],
        [0, 4, 2, 16, 1, 8, 0],
    ]
    .into_iter()
    .enumerate()
    {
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
            let total =
                |f: fn(&Walk) -> usize| sample.values().map(f).fold(0usize, usize::saturating_add);
            let rows = total(|w| w.rules.len());
            if rows == 0 {
                return Err("empty reference cannot demonstrate coverage");
            }
            println!(
                "{round},{n},{},{elapsed},{},{},{rows}",
                total(|w| w.chains),
                total(|w| w.requests),
                total(|w| w.empty_continuations)
            );
            reference.get_or_insert(sample);
            tokio::time::sleep(Duration::from_millis(350)).await;
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "ec2_group_shards/tests.rs"]
mod tests;
