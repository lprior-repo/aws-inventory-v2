//! Builds the chain list and runs it. Identity and region discovery start with
//! the global operations. Regional chains start as soon as the regions are known.
//!
//! When discovery does not finish OK, the regional operations are recorded as
//! `unknown`-region outcomes. The sweep is then partial, and each scope keeps the
//! rows from its last complete sweep.

use crate::chain::{self, Capture, ChainResult, ChainSpec, Shared, Status};
use crate::config::normalise_module;
use crate::endpoints::{self, Route};
use crate::pg::Writers;
use crate::pg::learned;
use crate::shard::Plan;
use crate::{Error, Result};
use fastpath::OpEntry;
use std::time::Duration;
use tokio::task::JoinSet;

/// Region name of outcomes whose region could not be discovered.
pub const UNKNOWN_REGION: &str = "unknown";

/// Everything `collect` learned from the sweep.
pub struct Collected {
    pub results: Vec<ChainResult>,
    pub regions: Vec<String>,
    pub account: Option<String>,
    /// Elapsed time of the identity chain. It runs within collection.
    pub identity: Duration,
    /// Elapsed time of the discovery chain. It runs within collection.
    pub discovery: Duration,
}

/// Module names in the registry as `(normalised, module)` pairs: one per module,
/// sorted by the normalised name.
pub fn known_modules() -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = fastpath::ops::ALL
        .iter()
        .map(|entry| {
            let module = module_of(entry);
            (normalise_module(&module), module)
        })
        .collect();
    out.sort();
    out.dedup_by(|a, b| a.0 == b.0);
    out
}

/// Snake case of an operation name, matching the generated module names:
/// `DescribeDBInstances` gives `describe_db_instances`.
pub fn snake_case(name: &str) -> String {
    let chars: Vec<char> = name.chars().collect();
    let mut out = String::with_capacity(name.len() + 4);
    for (i, &c) in chars.iter().enumerate() {
        if c.is_ascii_uppercase() {
            let prev = i.checked_sub(1).map(|p| chars[p]);
            let next = chars.get(i + 1).copied();
            let starts_word = matches!(prev, Some(p) if p.is_ascii_lowercase() || p.is_ascii_digit())
                || matches!((prev, next), (Some(p), Some(n)) if p.is_ascii_uppercase() && n.is_ascii_lowercase());
            if i > 0 && starts_word {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// The module an operation belongs to, as in the `--services` filter. The
/// default table name is `<module>_<op_snake>`.
pub fn module_of(entry: &OpEntry) -> String {
    let snake = snake_case(entry.meta.operation);
    entry
        .meta
        .table
        .strip_suffix(snake.as_str())
        .and_then(|t| t.strip_suffix('_'))
        .unwrap_or(entry.meta.table)
        .to_owned()
}

/// Which operations a sweep runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Selection {
    /// Normalised module names, or `None` for every module.
    pub services: Option<Vec<String>>,
    /// Whether the opt-in operations join the default set.
    pub include_list_resources: bool,
}

impl Selection {
    /// Whether `entry` runs. Opt-in operations run when their module is named explicitly,
    /// or when `--include` adds them to the module selection.
    pub fn selects(&self, entry: &OpEntry) -> bool {
        match &self.services {
            None => self.include_list_resources || !is_opt_in(entry),
            Some(services) => services.contains(&normalise_module(&module_of(entry))),
        }
    }
}

/// Operations left out of the default set: resource-explorer-2 ListResources returns
/// every resource of every view and is slow and costly on large accounts.
pub fn is_opt_in(entry: &OpEntry) -> bool {
    entry.meta.service_endpoint_prefix == "resource-explorer-2"
        && entry.meta.operation == "ListResources"
}

fn is_discovery(entry: &OpEntry) -> bool {
    entry.meta.service_endpoint_prefix == "ec2" && entry.meta.operation == "DescribeRegions"
}

fn is_identity(entry: &OpEntry) -> bool {
    entry.meta.service_endpoint_prefix == "sts" && entry.meta.operation == "GetCallerIdentity"
}

fn selected_plain_operations<'a>(
    ops: &'a [&'static OpEntry],
    selection: &'a Selection,
) -> impl Iterator<Item = &'static OpEntry> + 'a {
    ops.iter()
        .copied()
        .filter(|e| !is_discovery(e) && !is_identity(e) && selection.selects(e))
}

/// Aborts the listed tasks when dropped. Used on every exit path of `collect`,
/// so a failed sweep never leaves a task holding a writer sender.
struct AbortOnDrop(Vec<tokio::task::AbortHandle>);

impl Drop for AbortOnDrop {
    fn drop(&mut self) {
        for handle in &self.0 {
            handle.abort();
        }
    }
}

/// How regional scopes are split into shard chains. The learned pages come from the
/// previous sweep of the account, read from `learn` once the account is known.
pub struct Sharding {
    pub shard_pages: u32,
    pub shards: usize,
    pub name_shards: usize,
    /// Every this many sweeps of the account runs its name scopes unsharded. Zero never does.
    pub reconcile_every: u32,
    pub adaptive_name_shards: bool,
    /// The database to learn from. `None` without a database, so nothing is sharded.
    pub learn: Option<Writers>,
}

/// Runs every selected chain. Identity always runs; automatic region discovery runs
/// only when regions were not supplied explicitly (explicit regions also suppress the
/// discovery operation). Global chains start at once. The regional chains start once the
/// account is known (identity answers), so they can be split by the account's learned
/// shard plan; the other regions start when discovery answers.
pub async fn collect(
    shared: Shared,
    ops: &[&'static OpEntry],
    selection: &Selection,
    explicit_regions: Option<Vec<String>>,
    home_region: &str,
    sharding: Sharding,
) -> Result<Collected> {
    let find = |pred: fn(&OpEntry) -> bool| -> Result<&'static OpEntry> {
        ops.iter().copied().find(|e| pred(e)).ok_or_else(|| {
            Error::Sweep("operation registry lacks a discovery or identity operation".into())
        })
    };
    let identity_entry = find(is_identity)?;
    let identity = ChainSpec {
        entry: identity_entry,
        route: endpoints::identity_route(&identity_entry.meta),
        capture: Capture::Account,
        record: selection.selects(identity_entry),
        shard: None,
        reconcile: false,
        verify: None,
    };
    // Explicit regions are already authoritative, so do not construct or
    // start DescribeRegions. This keeps a broad/default explicit-region sweep
    // from making an unnecessary call (and from becoming partial if it fails).
    let discovery_task = if explicit_regions.is_none() {
        Some({
            let discovery_entry = find(is_discovery)?;
            let home_route = endpoints::routes(&discovery_entry.meta, &[home_region.to_owned()])
                .into_iter()
                .next()
                .ok_or_else(|| Error::Sweep("no route for region discovery".into()))?;
            let discovery = ChainSpec {
                entry: discovery_entry,
                route: home_route,
                capture: Capture::RegionNames,
                record: selection.selects(discovery_entry),
                shard: None,
                reconcile: false,
                verify: None,
            };
            tokio::spawn(chain::run(shared.clone(), discovery))
        })
    } else {
        None
    };
    let mut identity_task = tokio::spawn(chain::run(shared.clone(), identity));
    let mut set = JoinSet::new();
    let mut handles = vec![identity_task.abort_handle()];
    if let Some(task) = &discovery_task {
        handles.push(task.abort_handle());
    }
    let _guard = AbortOnDrop(handles);

    let plain: Vec<&'static OpEntry> = selected_plain_operations(ops, selection).collect();
    let no_shards = Plan::default();
    for entry in plain
        .iter()
        .filter(|e| endpoints::global_host(&e.meta).is_some())
    {
        spawn_all(
            &mut set,
            &shared,
            entry,
            &endpoints::routes(&entry.meta, &[]),
            &no_shards,
        );
    }

    let identity_result = (&mut identity_task).await.map_err(join_error)?;
    let account = identity_result
        .captured
        .first()
        .cloned()
        .filter(|a| a.len() == 12);
    if let Some(account) = &account {
        shared
            .identity
            .set(account.clone())
            .map_err(|_| Error::Sweep("the sweep account identity was already bound".into()))?;
    }
    let identity_time = identity_result.elapsed();
    let learning_needed = plain.iter().any(|entry| entry.meta.shard.is_some());
    let plan = plan_for(&sharding, account.as_deref(), &plain, learning_needed)
        .await
        .with_verifier_budget(shared.verifier_budget.clone());

    let home = vec![home_region.to_owned()];
    let started_now = explicit_regions.clone().unwrap_or_else(|| home.clone());
    spawn_regional(&mut set, &shared, &plain, &started_now, &plan);

    let mut results = Vec::new();
    let (regions, discovery_time) = match (explicit_regions, discovery_task) {
        (Some(list), None) => (list, Duration::ZERO),
        (None, Some(discovery_task)) => {
            let found = discovery_task.await.map_err(join_error)?;
            let discovery_time = found.elapsed();
            let names = if found.status == Status::Ok {
                region_names(&found.captured)
            } else {
                Vec::new()
            };
            let regions = if names.is_empty() {
                let (status, code) = if found.status == Status::Ok {
                    (Status::Error, Some("NoRegions".to_owned()))
                } else {
                    (found.status, found.error_code.clone())
                };
                results.extend(unknown_regions(&plain, status, code, found.end));
                home
            } else {
                let mut names = names;
                names.retain(|r| r != home_region);
                spawn_regional(&mut set, &shared, &plain, &names, &plan);
                let mut all = names;
                all.push(home_region.to_owned());
                all.sort();
                all.dedup();
                all
            };
            results.push(found);
            (regions, discovery_time)
        }
        _ => unreachable!("discovery task must match explicit region selection"),
    };
    results.push(identity_result);

    while let Some(joined) = set.join_next().await {
        results.push(joined.map_err(join_error)?);
    }
    Ok(Collected {
        results,
        regions,
        account,
        identity: identity_time,
        discovery: discovery_time,
    })
}

/// Sorted, unique region names from a DescribeRegions response.
fn region_names(captured: &[String]) -> Vec<String> {
    let mut names = captured.to_vec();
    names.sort();
    names.dedup();
    names
}

/// One outcome per regional operation, with the region unknown.
fn unknown_regions(
    plain: &[&'static OpEntry],
    status: Status,
    code: Option<String>,
    at: Duration,
) -> Vec<ChainResult> {
    plain
        .iter()
        .filter(|e| endpoints::global_host(&e.meta).is_none())
        .map(|entry| ChainResult {
            shard: None,
            kind: None,
            entry,
            region: UNKNOWN_REGION.to_owned(),
            record: true,
            status,
            error_code: code.clone(),
            requests: 0,
            pages: 0,
            rows: 0,
            bytes: 0,
            retries: 0,
            throttles: 0,
            start: at,
            end: at,
            captured: Vec::new(),
        })
        .collect()
}

/// The shard plan of this sweep: the learned pages of the account, when there is a database
/// to read them from. Without one, or when reading fails, nothing is sharded.
async fn plan_for(
    sharding: &Sharding,
    account: Option<&str>,
    ops: &[&'static OpEntry],
    learning_needed: bool,
) -> Plan {
    if !learning_needed || sharding.shard_pages == 0 {
        return Plan::default();
    }
    let (Some(writers), Some(account)) = (&sharding.learn, account) else {
        return Plan::default();
    };
    const LEARNING_TIMEOUT: Duration = Duration::from_secs(5);
    let names: Vec<learned::NameScope> = ops
        .iter()
        .filter_map(|e| {
            let column = match e.meta.shard? {
                fastpath::shard::Shard::Prefix { column, .. }
                | fastpath::shard::Shard::BeginsWith { column, .. } => column,
                fastpath::shard::Shard::Filter { .. } => return None,
            };
            Some(learned::NameScope {
                service: module_of(e),
                operation: e.meta.operation.to_owned(),
                table: e.meta.table.to_owned(),
                column: column.to_owned(),
            })
        })
        .collect();
    match tokio::time::timeout(
        LEARNING_TIMEOUT,
        learned::load(
            &writers.config,
            writers.choice,
            writers.tls.clone(),
            account,
            u64::from(sharding.shard_pages),
            &names,
        ),
    )
    .await
    {
        Ok(Ok(learned)) => Plan::new_with_adaptive(
            sharding.shard_pages,
            sharding.shards,
            sharding.name_shards,
            sharding.reconcile_every,
            sharding.adaptive_name_shards,
            learned,
        ),
        Ok(Err(e)) => {
            eprintln!(
                "fastsweep: warning: no sharding this sweep, the previous sweep could not be read: {e}"
            );
            Plan::default()
        }
        Err(_) => {
            eprintln!(
                "fastsweep: warning: no sharding this sweep, reading the previous sweep timed out"
            );
            Plan::default()
        }
    }
}

fn spawn_regional(
    set: &mut JoinSet<ChainResult>,
    shared: &Shared,
    plain: &[&'static OpEntry],
    regions: &[String],
    plan: &Plan,
) {
    for entry in plain
        .iter()
        .filter(|e| endpoints::global_host(&e.meta).is_none())
    {
        spawn_all(
            set,
            shared,
            entry,
            &endpoints::routes(&entry.meta, regions),
            plan,
        );
    }
}

fn spawn_all(
    set: &mut JoinSet<ChainResult>,
    shared: &Shared,
    entry: &'static OpEntry,
    routes: &[Route],
    plan: &Plan,
) {
    for route in routes {
        for spec in plan.specs(entry, route.clone(), true) {
            set.spawn(chain::run(shared.clone(), spec));
        }
    }
}

fn join_error(e: tokio::task::JoinError) -> Error {
    Error::Sweep(format!(
        "chain task failed: {}",
        if e.is_panic() { "panic" } else { "cancelled" }
    ))
}

#[cfg(kani)]
mod kani_proofs {
    use super::*;

    #[kani::proof]
    #[kani::unwind(64)]
    fn default_operations_are_exactly_the_ordinary_registry_entries() {
        let index: usize = kani::any();
        let Some(&entry) = fastpath::ops::ALL.get(index) else {
            kani::cover!(index == fastpath::ops::ALL.len());
            return;
        };
        let key = (entry.meta.service_endpoint_prefix, entry.meta.operation);
        let ordinary = !matches!(
            key,
            ("sts", "GetCallerIdentity")
                | ("ec2", "DescribeRegions")
                | ("resource-explorer-2", "ListResources")
        );
        let selection = Selection::default();
        let entries = [entry];
        let mut selected = selected_plain_operations(&entries, &selection);
        let first = selected.next();
        assert_eq!(first.is_some(), ordinary);
        if let Some(operation) = first {
            assert!(std::ptr::eq(operation, entry));
        }
        assert!(selected.next().is_none());
        kani::cover!(ordinary);
        kani::cover!(key == ("resource-explorer-2", "ListResources"));
        kani::cover!(key == ("sts", "GetCallerIdentity"));
        kani::cover!(key == ("ec2", "DescribeRegions"));
    }

    #[kani::proof]
    #[kani::unwind(128)]
    fn adjacent_service_selection_requires_an_exact_match() {
        let adjacent: bool = kani::any();
        let name = if adjacent {
            "resourceexplorer2x"
        } else {
            "resourceexplorer2"
        };
        let selection = Selection {
            services: Some(vec![name.to_owned()]),
            include_list_resources: adjacent,
        };
        let index: usize = kani::any();
        let Some(&entry) = fastpath::ops::ALL.get(index) else {
            return;
        };
        if entry.meta.service_endpoint_prefix != "resource-explorer-2" {
            return;
        }
        let selected = selected_plain_operations(&[entry], &selection)
            .next()
            .is_some();
        assert_eq!(selected, !adjacent);
        kani::cover!(adjacent && !selected);
        kani::cover!(selected && entry.meta.operation == "ListViews");
        kani::cover!(selected && entry.meta.operation == "ListResources");
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::{BufferPool, DnsCache, Stop};
    use crate::endpoints::Override;
    use crate::pool::ConnPool;
    use std::sync::Arc;
    use tokio::net::TcpListener;
    use tokio::sync::{Semaphore, watch};

    #[test]
    fn snake_case_matches_the_generated_module_names() {
        assert_eq!(snake_case("DescribeDBInstances"), "describe_db_instances");
        assert_eq!(snake_case("GetRestApis"), "get_rest_apis");
        assert_eq!(snake_case("ListViews"), "list_views");
        assert_eq!(snake_case("DescribeVpcs"), "describe_vpcs");
    }

    #[test]
    fn every_operation_has_a_module_that_prefixes_its_table() {
        for entry in fastpath::ops::ALL {
            let module = module_of(entry);
            let snake = snake_case(entry.meta.operation);
            assert_eq!(
                entry.meta.table,
                format!("{module}_{snake}"),
                "{}",
                entry.meta.operation
            );
            assert!(!module.is_empty());
        }
    }

    #[test]
    fn known_modules_lists_each_module_once_by_normal_name() {
        let modules = known_modules();
        assert!(
            modules
                .iter()
                .any(|(key, module)| key == "ec2" && module == "ec2")
        );
        assert!(
            modules
                .iter()
                .any(|(key, _)| key == "elasticloadbalancingv2")
        );
        let mut keys: Vec<&String> = modules.iter().map(|(key, _)| key).collect();
        let before = keys.len();
        keys.dedup();
        assert_eq!(before, keys.len());
    }

    fn op(operation: &str) -> &'static OpEntry {
        fastpath::ops::ALL
            .iter()
            .find(|e| e.meta.operation == operation)
            .expect("registry operation")
    }

    #[test]
    fn default_requests_keep_registry_order_and_exclude_only_special_operations() {
        let selection = Selection::default();
        let key =
            |entry: &'static OpEntry| (entry.meta.service_endpoint_prefix, entry.meta.operation);
        let expected = fastpath::ops::ALL.iter().copied().map(key).filter(|pair| {
            !matches!(
                pair,
                &("sts", "GetCallerIdentity")
                    | &("ec2", "DescribeRegions")
                    | &("resource-explorer-2", "ListResources")
            )
        });
        assert!(
            selected_plain_operations(fastpath::ops::ALL, &selection)
                .map(key)
                .eq(expected)
        );
        let adjacent = Selection {
            services: Some(vec!["resourceexplorer2x".to_owned()]),
            include_list_resources: true,
        };
        assert!(
            selected_plain_operations(fastpath::ops::ALL, &adjacent)
                .next()
                .is_none()
        );
    }

    #[test]
    fn service_filter_selects_by_normalised_module() {
        let ec2 = op("DescribeInstances");
        let only_ec2 = Selection {
            services: Some(vec!["ec2".to_owned()]),
            include_list_resources: false,
        };
        assert!(only_ec2.selects(ec2));
        let only_iam = Selection {
            services: Some(vec!["iam".to_owned()]),
            include_list_resources: false,
        };
        assert!(!only_iam.selects(ec2));
        assert!(Selection::default().selects(ec2));
        let elb = op("DescribeLoadBalancers");
        assert_eq!(module_of(elb), "elastic_load_balancing_v2");
        let named = Selection {
            services: Some(vec!["elasticloadbalancingv2".to_owned()]),
            include_list_resources: false,
        };
        assert!(named.selects(elb));
    }

    #[test]
    fn list_resources_is_left_out_unless_opted_in() {
        let list = op("ListResources");
        let views = op("ListViews");
        assert!(is_opt_in(list));
        assert!(!is_opt_in(views));
        assert!(
            !Selection::default().selects(list),
            "default set excludes it"
        );
        assert!(Selection::default().selects(views));
        let include = Selection {
            services: None,
            include_list_resources: true,
        };
        assert!(include.selects(list));
        let module_only = Selection {
            services: Some(vec!["resourceexplorer2".to_owned()]),
            include_list_resources: false,
        };
        assert!(module_only.selects(list), "naming the module opts in");
        assert!(module_only.selects(views));
        let other_module = Selection {
            services: Some(vec!["ec2".to_owned()]),
            include_list_resources: true,
        };
        assert!(
            !other_module.selects(list),
            "--include does not override --services"
        );
    }

    #[test]
    fn the_registry_has_the_discovery_and_identity_operations() {
        assert_eq!(
            fastpath::ops::ALL
                .iter()
                .filter(|e| is_discovery(e))
                .count(),
            1
        );
        assert_eq!(
            fastpath::ops::ALL.iter().filter(|e| is_identity(e)).count(),
            1
        );
    }

    #[test]
    fn an_unusable_discovery_outcome_is_a_partial_sweep_not_an_error() {
        let plain: Vec<&'static OpEntry> = fastpath::ops::ALL
            .iter()
            .filter(|e| endpoints::global_host(&e.meta).is_none())
            .take(3)
            .copied()
            .collect();
        let outcomes = unknown_regions(&plain, Status::Timeout, None, Duration::from_millis(7));
        assert_eq!(outcomes.len(), 3);
        assert!(
            outcomes
                .iter()
                .all(|o| o.region == UNKNOWN_REGION && o.status == Status::Timeout)
        );
    }

    /// Discovery against a server that accepts and never answers. The stop signal
    /// stands in for the deadline, so the sweep ends partial with no regions.
    #[tokio::test]
    async fn a_silent_discovery_endpoint_makes_the_sweep_partial() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((socket, _)) = listener.accept().await {
                held.push(socket);
            }
        });
        let (stop_tx, stop_rx) = watch::channel(Stop::Run);
        let stopper = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(300)).await;
            let _ = stop_tx.send(Stop::Deadline);
        });
        let shared = Shared {
            lanes: Arc::new(crate::lane::Lanes::default()),
            sweep_id: 1,
            identity: Arc::new(std::sync::OnceLock::new()),
            t0: std::time::Instant::now(),
            creds: Arc::new(crate::chain::Fixed(Arc::new(
                fastpath::sigv4::Credentials {
                    access_key_id: "AKIDEXAMPLE".into(),
                    secret_access_key: "secret".into(),
                    session_token: None,
                },
            ))),
            tls: None,
            over: Some(Override {
                tls: false,
                authority: addr.to_string(),
            }),
            request_timeout: Duration::from_secs(5),
            chain_budget: Duration::from_secs(60),
            permits: Arc::new(Semaphore::new(64)),
            stop: stop_rx,
            sink: None,
            budget: Arc::new(Semaphore::new(1024)),
            budget_units: 1024,
            verifier_budget: None,
            pool: Arc::new(BufferPool::default()),
            conns: Arc::new(ConnPool::default()),
            dns: Arc::new(DnsCache::default()),
        };
        let collected = collect(
            shared,
            fastpath::ops::ALL,
            &Selection::default(),
            None,
            "us-east-1",
            Sharding {
                shard_pages: 0,
                shards: 0,
                name_shards: 0,
                reconcile_every: 0,
                adaptive_name_shards: false,
                learn: None,
            },
        )
        .await
        .expect("a silent discovery is partial, not an error");
        stopper.await.expect("stopper");
        assert_eq!(
            collected.regions,
            ["us-east-1"],
            "the home region still ran"
        );
        assert!(collected.results.iter().all(|r| r.status != Status::Ok));
        assert!(collected.results.iter().any(|r| r.region == UNKNOWN_REGION));
        assert!(
            collected
                .results
                .iter()
                .any(|r| r.entry.meta.operation == "DescribeRegions" && r.status == Status::Timeout)
        );
    }
}
