//! Builds the chain list and runs it. Identity and region discovery start with
//! the global operations. Regional chains start as soon as the regions are known.
//!
//! When discovery does not finish OK, the regional operations are recorded as
//! `unknown`-region outcomes. The sweep is then partial, and each scope keeps the
//! rows from its last complete sweep.

use crate::chain::{self, Capture, ChainResult, ChainSpec, Shared, Status};
use crate::config::normalise_module;
use crate::endpoints::{self, Route};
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

fn selected(entry: &OpEntry, services: Option<&[String]>) -> bool {
    services.is_none_or(|list| list.contains(&normalise_module(&module_of(entry))))
}

fn is_discovery(entry: &OpEntry) -> bool {
    entry.meta.service_endpoint_prefix == "ec2" && entry.meta.operation == "DescribeRegions"
}

fn is_identity(entry: &OpEntry) -> bool {
    entry.meta.service_endpoint_prefix == "sts" && entry.meta.operation == "GetCallerIdentity"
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

/// Runs every selected chain. Discovery and identity always run; their rows are
/// recorded only when their operation is selected.
pub async fn collect(
    shared: Shared,
    ops: &[&'static OpEntry],
    services: Option<&[String]>,
    explicit_regions: Option<Vec<String>>,
    home_region: &str,
) -> Result<Collected> {
    let find = |pred: fn(&OpEntry) -> bool| -> Result<&'static OpEntry> {
        ops.iter().copied().find(|e| pred(e)).ok_or_else(|| {
            Error::Sweep("operation registry lacks a discovery or identity operation".into())
        })
    };
    let discovery_entry = find(is_discovery)?;
    let identity_entry = find(is_identity)?;
    let home_route = endpoints::routes(&discovery_entry.meta, &[home_region.to_owned()])
        .into_iter()
        .next()
        .ok_or_else(|| Error::Sweep("no route for region discovery".into()))?;
    let discovery = ChainSpec {
        entry: discovery_entry,
        route: home_route,
        capture: Capture::RegionNames,
        record: selected(discovery_entry, services),
    };
    let identity = ChainSpec {
        entry: identity_entry,
        route: endpoints::identity_route(&identity_entry.meta),
        capture: Capture::Account,
        record: selected(identity_entry, services),
    };
    let mut discovery_task = tokio::spawn(chain::run(shared.clone(), discovery));
    let mut identity_task = tokio::spawn(chain::run(shared.clone(), identity));
    let mut set = JoinSet::new();
    let _guard = AbortOnDrop(vec![
        discovery_task.abort_handle(),
        identity_task.abort_handle(),
    ]);

    let plain: Vec<&'static OpEntry> = ops
        .iter()
        .copied()
        .filter(|e| !is_discovery(e) && !is_identity(e) && selected(e, services))
        .collect();
    for entry in plain
        .iter()
        .filter(|e| endpoints::global_host(&e.meta).is_some())
    {
        spawn_all(
            &mut set,
            &shared,
            entry,
            &endpoints::routes(&entry.meta, &[]),
        );
    }

    let mut results = Vec::new();
    if let Some(list) = &explicit_regions {
        spawn_regional(&mut set, &shared, &plain, list);
    }
    let found = (&mut discovery_task).await.map_err(join_error)?;
    let discovery_time = found.elapsed();
    let regions = match explicit_regions {
        Some(list) => list,
        None => {
            let names = if found.status == Status::Ok {
                region_names(&found.captured)
            } else {
                Vec::new()
            };
            if names.is_empty() {
                let (status, code) = if found.status == Status::Ok {
                    (Status::Error, Some("NoRegions".to_owned()))
                } else {
                    (found.status, found.error_code.clone())
                };
                results.extend(unknown_regions(&plain, status, code, found.end));
            } else {
                spawn_regional(&mut set, &shared, &plain, &names);
            }
            names
        }
    };
    results.push(found);

    let identity_result = (&mut identity_task).await.map_err(join_error)?;
    let account = identity_result
        .captured
        .first()
        .cloned()
        .filter(|a| a.len() == 12);
    let identity_time = identity_result.elapsed();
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
            start: at,
            end: at,
            captured: Vec::new(),
        })
        .collect()
}

fn spawn_regional(
    set: &mut JoinSet<ChainResult>,
    shared: &Shared,
    plain: &[&'static OpEntry],
    regions: &[String],
) {
    for entry in plain
        .iter()
        .filter(|e| endpoints::global_host(&e.meta).is_none())
    {
        spawn_all(set, shared, entry, &endpoints::routes(&entry.meta, regions));
    }
}

fn spawn_all(
    set: &mut JoinSet<ChainResult>,
    shared: &Shared,
    entry: &'static OpEntry,
    routes: &[Route],
) {
    for route in routes {
        let spec = ChainSpec {
            entry,
            route: route.clone(),
            capture: Capture::Nothing,
            record: true,
        };
        set.spawn(chain::run(shared.clone(), spec));
    }
}

fn join_error(e: tokio::task::JoinError) -> Error {
    Error::Sweep(format!(
        "chain task failed: {}",
        if e.is_panic() { "panic" } else { "cancelled" }
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::{BufferPool, DnsCache, Stop};
    use crate::endpoints::Override;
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

    #[test]
    fn service_filter_selects_by_normalised_module() {
        let ec2 = fastpath::ops::ALL
            .iter()
            .find(|e| e.meta.operation == "DescribeInstances")
            .expect("ec2 op");
        let names = vec!["ec2".to_owned()];
        assert!(selected(ec2, Some(&names)));
        let other = vec!["iam".to_owned()];
        assert!(!selected(ec2, Some(&other)));
        assert!(selected(ec2, None));
        let elb = fastpath::ops::ALL
            .iter()
            .find(|e| e.meta.operation == "DescribeLoadBalancers")
            .expect("elb op");
        assert_eq!(module_of(elb), "elastic_load_balancing_v2");
        assert!(selected(elb, Some(&["elasticloadbalancingv2".to_owned()])));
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
            sweep_id: 1,
            t0: std::time::Instant::now(),
            credentials: Arc::new(fastpath::sigv4::Credentials {
                access_key_id: "AKIDEXAMPLE".into(),
                secret_access_key: "secret".into(),
                session_token: None,
            }),
            tls: None,
            over: Some(Override {
                tls: false,
                authority: addr.to_string(),
            }),
            request_timeout: Duration::from_secs(5),
            permits: Arc::new(Semaphore::new(64)),
            stop: stop_rx,
            sink: None,
            budget: Arc::new(Semaphore::new(1024)),
            budget_units: 1024,
            pool: Arc::new(BufferPool::default()),
            dns: Arc::new(DnsCache::default()),
        };
        let collected = collect(shared, fastpath::ops::ALL, None, None, "us-east-1")
            .await
            .expect("a silent discovery is partial, not an error");
        stopper.await.expect("stopper");
        assert!(collected.regions.is_empty());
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
