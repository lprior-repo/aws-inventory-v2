#[cfg(unix)]
mod control;
#[cfg(feature = "fleet")]
mod enabled;
mod planning;
#[cfg(test)]
mod tests;
mod validate;

use crate::catalog::{read_bounded, read_catalog};
use crate::cli::{FleetCommand, FleetValidateArgs};
use anyhow::Result;
use inventory_fleet_core::Host;
use std::{io::Write, process::ExitCode};

pub(super) async fn run(command: FleetCommand) -> Result<ExitCode> {
    match command {
        FleetCommand::Plan(options) => {
            let plan = planning::build(options, &Host::probe())?;
            let serialized = validate::serialize_plan(&plan)?;
            let mut stdout = std::io::stdout().lock();
            stdout.write_all(serialized.as_bytes())?;
            stdout.write_all(&[10])?;
            Ok(ExitCode::SUCCESS)
        }
        FleetCommand::Validate(options) => run_validate(options),
        FleetCommand::Run(options) => {
            #[cfg(feature = "fleet")]
            {
                Box::pin(enabled::run(options)).await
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
        FleetCommand::Submit(_)
        | FleetCommand::Status(_)
        | FleetCommand::Jobs(_)
        | FleetCommand::Cancel(_)
        | FleetCommand::Events(_)
        | FleetCommand::Report(_)
        | FleetCommand::Drain(_)
        | FleetCommand::Prune(_)
        | FleetCommand::Token { .. } => {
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

fn run_validate(options: FleetValidateArgs) -> Result<ExitCode> {
    let plan_bytes = read_bounded(&options.plan, inventory_fleet_core::MAX_PLAN_BYTES)?;
    let catalog_bytes = read_catalog(&options.catalog)?;
    let report = validate::validate_plan(
        &plan_bytes,
        &catalog_bytes,
        options.shard_index,
        options.shard_count,
        &Host::probe(),
    )?;
    crate::command_output::write_report(&report)?;
    Ok(ExitCode::SUCCESS)
}

#[cfg(feature = "fleet")]
fn read_plan(path: &std::path::Path, host: &Host) -> Result<inventory_fleet_core::FleetPlan> {
    let bytes = read_bounded(path, inventory_fleet_core::MAX_PLAN_BYTES)?;
    validate::parse_plan(&bytes, host)
}
