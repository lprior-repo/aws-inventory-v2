use anyhow::{Context, Result, ensure};
use inventory_core::catalog::runtime::{ExecutionIndex, PlanScope, RuntimeCatalog};
use inventory_fleet_core::{FleetPlan, Host, Shard};
use serde_json::Value;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct RootScopeCounts {
    pub(super) account: u64,
    pub(super) home_region: u64,
    pub(super) regional: u64,
}

pub(super) fn parse_plan(bytes: &[u8], host: &Host) -> Result<FleetPlan> {
    Ok(FleetPlan::from_toml(bytes, host)?)
}

pub(super) fn serialize_plan(plan: &FleetPlan) -> Result<String> {
    serialize_plan_within(plan, inventory_fleet_core::MAX_PLAN_BYTES)
}

fn serialize_plan_within(plan: &FleetPlan, max_bytes: usize) -> Result<String> {
    let serialized = toml::to_string(&plan.spec())?;
    ensure!(
        serialized.len() <= max_bytes,
        "generated fleet plan exceeds the {max_bytes}-byte limit"
    );
    Ok(serialized)
}

pub(super) fn check_execution_index(index: &ExecutionIndex<'_, '_>) -> Result<()> {
    ensure!(
        index.bootstrap().account_identity.is_some(),
        "fleet catalog requires an account identity bootstrap"
    );
    ensure!(
        !index.roots().is_empty(),
        "fleet catalog selection has no collection roots"
    );
    ensure!(
        !index.requires_region_discovery() || index.bootstrap().region_discovery.is_some(),
        "regional fleet roots require an enabled-region bootstrap"
    );
    Ok(())
}

pub(super) fn count_root_scopes(index: &ExecutionIndex<'_, '_>) -> Result<RootScopeCounts> {
    let mut account = 0_u64;
    let mut home_region = 0_u64;
    let mut regional = 0_u64;
    for id in index.roots() {
        let scope = index
            .stage(*id)
            .context("prepared root stage missing")?
            .scope();
        let count = match scope {
            PlanScope::Account => &mut account,
            PlanScope::HomeRegion => &mut home_region,
            PlanScope::Region => &mut regional,
        };
        *count = count.checked_add(1).context("root scope count overflow")?;
    }
    Ok(RootScopeCounts {
        account,
        home_region,
        regional,
    })
}

pub(super) fn build_validation_report(
    plan: &FleetPlan,
    shard: Shard,
    catalog_bytes_len: usize,
    index: &ExecutionIndex<'_, '_>,
    root_scopes: &RootScopeCounts,
) -> Value {
    let stats = index.stats();
    let budget = plan.budget();
    serde_json::json!({
        "version": 1,
        "valid": true,
        "plan_fingerprint": plan.fingerprint_hex(),
        "target_accounts": plan.targets().len(),
        "selected_accounts": plan.selected_count(shard),
        "shard": shard,
        "catalog_bytes": catalog_bytes_len,
        "services": plan.services(),
        "execution": {
            "plans": stats.plans,
            "stages": stats.stages,
            "root_stages": stats.roots,
            "dependency_edges": stats.dependency_edges,
            "consumer_links": stats.consumer_links,
            "wildcard_consumers": stats.wildcard_consumers,
            "root_scope_counts": {
                "account": root_scopes.account,
                "home_region": root_scopes.home_region,
                "regional": root_scopes.regional
            },
            "root_scope_formula": "account + home_region + regional * enabled_region_count; excludes pagination, bootstrap and parent-derived work",
            "region_discovery_needed": index.requires_region_discovery()
        },
        "admission": {
            "execution_workers": budget.spec().execution_workers,
            "requested_account_execution_workers": budget.spec().account_execution_workers,
            "effective_account_execution_workers": budget.effective_account_execution_workers(),
            "active_accounts": budget.spec().active_accounts,
            "effective_page_slots": budget.effective_page_slots(),
            "reserved_bytes_per_page": budget.page_reservation_bytes(),
            "reservation_budget_bytes": budget.page_memory().bytes(),
            "reservation_budget_source": budget.page_memory(),
            "response_body_limit_bytes": budget.spec().response_bytes,
            "memory_model": "response limit times working factor plus 64KiB; excludes catalog, driver, root work and PostgreSQL memory"
        }
    })
}

pub(super) fn validate_plan(
    plan_bytes: &[u8],
    catalog_bytes: &[u8],
    shard_index: u16,
    shard_count: u16,
    host: &Host,
) -> Result<Value> {
    let plan = parse_plan(plan_bytes, host)?;
    let shard = Shard::new(shard_index, shard_count)?;
    let catalog = RuntimeCatalog::from_bytes(catalog_bytes)?.select_services(plan.services())?;
    let index = ExecutionIndex::build(&catalog)?;
    check_execution_index(&index)?;
    let root_scopes = count_root_scopes(&index)?;
    Ok(build_validation_report(
        &plan,
        shard,
        catalog_bytes.len(),
        &index,
        &root_scopes,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_fleet_core::{HostMemory, MemoryReadings, Parallelism};
    use std::num::NonZeroUsize;

    fn test_host() -> Result<Host> {
        let cpus = NonZeroUsize::new(4).context("non-zero parallelism")?;
        Ok(Host {
            memory: HostMemory::from_readings(MemoryReadings {
                meminfo: Some("MemAvailable: 1048576 kB\n"),
                cgroup_max: None,
                cgroup_current: None,
            }),
            parallelism: Parallelism::Measured(cpus),
        })
    }

    fn plan_toml(services: &str) -> String {
        format!(
            "version = 1\nservices = [{services}]\n\n[[targets]]\naccount = \"222222222222\"\nhome_region = \"us-east-1\"\n\n[[targets]]\naccount = \"111111111111\"\nhome_region = \"us-east-1\"\n"
        )
    }

    fn report_u64(report: &Value, pointer: &str) -> Result<u64> {
        report
            .pointer(pointer)
            .and_then(Value::as_u64)
            .with_context(|| format!("missing numeric field {pointer}"))
    }

    #[test]
    fn parse_plan_canonicalizes_targets_and_resolves_host_budget() -> Result<()> {
        let host = test_host()?;
        let toml = plan_toml("\"ec2:DescribeInstances\"");
        let plan = parse_plan(toml.as_bytes(), &host)?;
        ensure!(plan.targets().len() == 2);
        ensure!(plan.targets().first().map(|target| target.account()) == Some("111111111111"));
        ensure!(plan.targets().get(1).map(|target| target.account()) == Some("222222222222"));
        ensure!(plan.budget().effective_account_execution_workers() == 4);
        ensure!(plan.budget().page_memory().bytes() == host.memory.bytes);
        Ok(())
    }

    #[test]
    fn parse_plan_rejects_invalid_utf8_syntax_version_and_duplicates() -> Result<()> {
        let host = test_host()?;
        ensure!(parse_plan(&[0xff, 0xfe], &host).is_err());
        ensure!(parse_plan(b"not = [valid toml", &host).is_err());
        ensure!(
            parse_plan(
                b"version = 2\n[[targets]]\naccount = \"111111111111\"\nhome_region = \"us-east-1\"\n",
                &host,
            )
            .is_err()
        );
        ensure!(
            parse_plan(
                b"version = 1\n[[targets]]\naccount = \"111111111111\"\nhome_region = \"us-east-1\"\n[[targets]]\naccount = \"111111111111\"\nhome_region = \"us-east-1\"\n",
                &host,
            )
            .is_err()
        );
        Ok(())
    }

    #[test]
    fn serialize_plan_round_trips_and_enforces_byte_limit() -> Result<()> {
        let host = test_host()?;
        let toml = plan_toml("\"ec2:DescribeInstances\"");
        let plan = parse_plan(toml.as_bytes(), &host)?;
        let serialized = serialize_plan(&plan)?;
        let reparsed = parse_plan(serialized.as_bytes(), &host)?;
        ensure!(reparsed.fingerprint() == plan.fingerprint());
        ensure!(reparsed.services() == plan.services());
        ensure!(reparsed.targets().len() == plan.targets().len());
        let exact = serialize_plan_within(&plan, serialized.len())?;
        ensure!(exact == serialized);
        let too_small = serialized.len().saturating_sub(1);
        let error = serialize_plan_within(&plan, too_small)
            .err()
            .context("expected size limit error")?;
        ensure!(
            error
                .to_string()
                .contains(&format!("{too_small}-byte limit")),
            "{error}"
        );
        Ok(())
    }

    #[test]
    fn validate_plan_builds_report_for_regional_selection_and_shard() -> Result<()> {
        let host = test_host()?;
        let toml = plan_toml("\"ec2:DescribeInstances\"");
        let plan = parse_plan(toml.as_bytes(), &host)?;
        let catalog_bytes = crate::catalog::embedded();
        let report = validate_plan(toml.as_bytes(), catalog_bytes, 1, 2, &host)?;
        ensure!(report.get("version") == Some(&Value::from(1)));
        ensure!(report.get("valid") == Some(&Value::Bool(true)));
        ensure!(
            report.get("plan_fingerprint").and_then(Value::as_str)
                == Some(plan.fingerprint_hex().as_str())
        );
        ensure!(report_u64(&report, "/target_accounts")? == 2);
        ensure!(report_u64(&report, "/selected_accounts")? == 1);
        ensure!(report_u64(&report, "/shard/index")? == 1);
        ensure!(report_u64(&report, "/shard/count")? == 2);
        ensure!(report_u64(&report, "/catalog_bytes")? == u64::try_from(catalog_bytes.len())?);
        ensure!(report.pointer("/execution/region_discovery_needed") == Some(&Value::Bool(true)));
        let root_stages = report_u64(&report, "/execution/root_stages")?;
        let account_roots = report_u64(&report, "/execution/root_scope_counts/account")?;
        let home_region_roots = report_u64(&report, "/execution/root_scope_counts/home_region")?;
        let regional_roots = report_u64(&report, "/execution/root_scope_counts/regional")?;
        ensure!(regional_roots >= 1);
        ensure!(
            account_roots
                .checked_add(home_region_roots)
                .and_then(|total| total.checked_add(regional_roots))
                == Some(root_stages)
        );
        ensure!(report_u64(&report, "/admission/effective_account_execution_workers")? == 4);
        ensure!(report_u64(&report, "/admission/reservation_budget_bytes")? == host.memory.bytes);
        Ok(())
    }

    #[test]
    fn validate_plan_reports_non_regional_selection_without_region_discovery() -> Result<()> {
        let host = test_host()?;
        let toml = plan_toml("\"s3:ListBuckets\"");
        let report = validate_plan(toml.as_bytes(), crate::catalog::embedded(), 0, 1, &host)?;
        ensure!(report_u64(&report, "/selected_accounts")? == 2);
        ensure!(report.pointer("/execution/region_discovery_needed") == Some(&Value::Bool(false)));
        let root_stages = report_u64(&report, "/execution/root_stages")?;
        let account_roots = report_u64(&report, "/execution/root_scope_counts/account")?;
        let home_region_roots = report_u64(&report, "/execution/root_scope_counts/home_region")?;
        let regional_roots = report_u64(&report, "/execution/root_scope_counts/regional")?;
        ensure!(regional_roots == 0);
        ensure!(root_stages >= 1);
        ensure!(account_roots.checked_add(home_region_roots) == Some(root_stages));
        Ok(())
    }

    #[test]
    fn validate_plan_rejects_bootstrap_only_selection_with_no_roots() -> Result<()> {
        let host = test_host()?;
        let toml = plan_toml("\"sts:GetCallerIdentity\"");
        let error = validate_plan(toml.as_bytes(), crate::catalog::embedded(), 0, 1, &host)
            .err()
            .context("expected no collection roots error")?;
        ensure!(error.to_string().contains("no collection roots"), "{error}");
        Ok(())
    }

    #[test]
    fn validate_plan_rejects_invalid_shard_catalog_and_unknown_service() -> Result<()> {
        let host = test_host()?;
        let toml = plan_toml("\"ec2:DescribeInstances\"");
        let catalog_bytes = crate::catalog::embedded();
        ensure!(validate_plan(toml.as_bytes(), catalog_bytes, 2, 2, &host).is_err());
        ensure!(validate_plan(toml.as_bytes(), catalog_bytes, 0, 0, &host).is_err());
        ensure!(validate_plan(toml.as_bytes(), b"not-a-catalog", 0, 1, &host).is_err());
        let unknown_service = plan_toml("\"no-such-service:ListNothing\"");
        ensure!(validate_plan(unknown_service.as_bytes(), catalog_bytes, 0, 1, &host).is_err());
        Ok(())
    }

    #[test]
    fn count_root_scopes_matches_total_root_stages_on_embedded_catalog() -> Result<()> {
        let catalog = RuntimeCatalog::from_bytes(crate::catalog::embedded())?;
        let index = ExecutionIndex::build(&catalog)?;
        check_execution_index(&index)?;
        let counts = count_root_scopes(&index)?;
        let sum = counts
            .account
            .checked_add(counts.home_region)
            .and_then(|total| total.checked_add(counts.regional));
        ensure!(sum == Some(u64::try_from(index.roots().len())?));
        ensure!(!index.roots().is_empty());
        Ok(())
    }
}
