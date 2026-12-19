#[cfg(unix)]
mod control;
#[cfg(feature = "fleet")]
mod enabled;
mod planning;
#[cfg(test)]
mod tests;

use crate::catalog::{read_bounded, read_catalog};
use crate::cli::{FleetCommand, FleetValidateArgs};
use anyhow::{Context, Result, ensure};
use inventory_core::catalog::runtime::{ExecutionIndex, PlanScope, RuntimeCatalog};
use inventory_fleet_core::{FleetPlan, Host, Shard};
use std::{io::Write, path::Path, process::ExitCode};

pub(super) async fn run(command: FleetCommand) -> Result<ExitCode> {
    match command {
        FleetCommand::Plan(options) => {
            let plan = planning::build(options, &Host::probe())?;
            let serialized = toml::to_string(&plan.spec())?;
            ensure!(
                serialized.len() <= inventory_fleet_core::MAX_PLAN_BYTES,
                "generated fleet plan exceeds the {}-byte limit",
                inventory_fleet_core::MAX_PLAN_BYTES
            );
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(serialized.as_bytes())?;
            stdout.write_all(&[10])?;
            Ok(ExitCode::SUCCESS)
        }
        FleetCommand::Validate(options) => validate(options),
        FleetCommand::Run(options) => {
            #[cfg(feature = "fleet")]
            {
                enabled::run(options).await
            }
            #[cfg(not(feature = "fleet"))]
            {
                let _options = options;
                anyhow::bail!("fleet run requires a build with --features fleet")
            }
        }
        FleetCommand::E2e(options) => {
            #[cfg(feature = "fleet")]
            {
                enabled::e2e(options).await
            }
            #[cfg(not(feature = "fleet"))]
            {
                let _options = options;
                anyhow::bail!("fleet e2e requires a build with --features fleet")
            }
        }
        FleetCommand::Daemon(options) => {
            #[cfg(all(feature = "fleet", unix))]
            {
                enabled::daemon(options).await
            }
            #[cfg(not(all(feature = "fleet", unix)))]
            {
                let _options = options;
                anyhow::bail!("fleet daemon requires Unix and --features fleet")
            }
        }
        command => {
            #[cfg(unix)]
            {
                control::run(command).await
            }
            #[cfg(not(unix))]
            {
                let _command = command;
                anyhow::bail!("fleet local control requires Unix")
            }
        }
    }
}

fn validate(options: FleetValidateArgs) -> Result<ExitCode> {
    let plan = read_plan(&options.plan, &Host::probe())?;
    let shard = Shard::new(options.shard_index, options.shard_count)?;
    let bytes = read_catalog(&options.catalog)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?.select_services(plan.services())?;
    let index = ExecutionIndex::build(&catalog)?;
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
    let stats = index.stats();
    let mut root_scopes = [0_u64; 3];
    for id in index.roots() {
        let scope = index
            .stage(*id)
            .context("prepared root stage missing")?
            .scope();
        let position = match scope {
            PlanScope::Account => 0,
            PlanScope::HomeRegion => 1,
            PlanScope::Region => 2,
        };
        let count = root_scopes
            .get_mut(position)
            .context("root scope count slot")?;
        *count = count.checked_add(1).context("root scope count overflow")?;
    }
    let [account_roots, home_region_roots, regional_roots] = root_scopes;
    let budget = plan.budget();
    crate::command_output::write_report(&serde_json::json!({
        "version": 1, "valid": true, "plan_fingerprint": plan.fingerprint_hex(),
        "target_accounts": plan.targets().len(), "selected_accounts": plan.selected_count(shard),
        "shard": shard, "catalog_bytes": bytes.len(), "services": plan.services(),
        "execution": { "plans": stats.plans, "stages": stats.stages, "root_stages": stats.roots,
            "dependency_edges": stats.dependency_edges, "consumer_links": stats.consumer_links,
            "wildcard_consumers": stats.wildcard_consumers,
            "root_scope_counts": {"account": account_roots, "home_region": home_region_roots, "regional": regional_roots},
            "root_scope_formula": "account + home_region + regional * enabled_region_count; excludes pagination, bootstrap and parent-derived work",
            "region_discovery_needed": index.requires_region_discovery() },
        "admission": { "execution_workers": budget.spec().execution_workers,
            "requested_account_execution_workers": budget.spec().account_execution_workers,
            "effective_account_execution_workers": budget.effective_account_execution_workers(),
            "active_accounts": budget.spec().active_accounts, "effective_page_slots": budget.effective_page_slots(),
            "reserved_bytes_per_page": budget.page_reservation_bytes(),
            "reservation_budget_bytes": budget.page_memory().bytes(),
            "reservation_budget_source": budget.page_memory(),
            "response_body_limit_bytes": budget.spec().response_bytes,
            "memory_model": "response limit times working factor plus 64KiB; excludes catalog, driver, root work and PostgreSQL memory" }
    }))?;
    Ok(ExitCode::SUCCESS)
}

fn read_plan(path: &Path, host: &Host) -> Result<FleetPlan> {
    Ok(FleetPlan::from_toml(
        &read_bounded(path, inventory_fleet_core::MAX_PLAN_BYTES)?,
        host,
    )?)
}
