//! Builds the chain list and runs it. Identity and region discovery start with
//! the global operations. Regional chains start as soon as the regions are known.

use crate::chain::{self, Capture, ChainResult, ChainSpec, Shared};
use crate::config::normalise_module;
use crate::endpoints::{self, Route};
use crate::{Error, Result};
use fastpath::OpEntry;
use std::time::Duration;
use tokio::task::JoinSet;

/// Everything `collect` learned from the sweep.
pub struct Collected {
    pub results: Vec<ChainResult>,
    pub regions: Vec<String>,
    pub account: Option<String>,
    /// Elapsed time of the identity and discovery chains.
    pub identity: Duration,
    pub discovery: Duration,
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
    let identity_task = tokio::spawn(chain::run(shared.clone(), identity));

    let plain: Vec<&'static OpEntry> = ops
        .iter()
        .copied()
        .filter(|e| !is_discovery(e) && !is_identity(e) && selected(e, services))
        .collect();
    let mut set = JoinSet::new();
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

    let mut discovered: Option<ChainResult> = None;
    let regions = match explicit_regions {
        Some(list) => {
            spawn_regional(&mut set, &shared, &plain, &list);
            list
        }
        None => {
            let found = (&mut discovery_task).await.map_err(join_error)?;
            if found.status != chain::Status::Ok {
                set.abort_all();
                let code = found
                    .error_code
                    .clone()
                    .unwrap_or_else(|| found.status.as_str().to_owned());
                return Err(Error::Sweep(format!("region discovery failed: {code}")));
            }
            let mut names = found.captured.clone();
            names.sort();
            names.dedup();
            if names.is_empty() {
                set.abort_all();
                return Err(Error::Sweep("region discovery returned no regions".into()));
            }
            spawn_regional(&mut set, &shared, &plain, &names);
            discovered = Some(found);
            names
        }
    };

    let mut results = Vec::new();
    let found = match discovered {
        Some(found) => found,
        None => (&mut discovery_task).await.map_err(join_error)?,
    };
    let discovery_elapsed = found.elapsed;
    results.push(found);
    let identity_result = identity_task.await.map_err(join_error)?;
    let identity_elapsed = identity_result.elapsed;
    let account = identity_result
        .captured
        .first()
        .cloned()
        .filter(|a| a.len() == 12);
    results.push(identity_result);

    while let Some(joined) = set.join_next().await {
        results.push(joined.map_err(join_error)?);
    }
    Ok(Collected {
        results,
        regions,
        account,
        identity: identity_elapsed,
        discovery: discovery_elapsed,
    })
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
}
