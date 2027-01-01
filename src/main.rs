#![cfg_attr(
    test,
    allow(
        warnings,
        clippy::all,
        clippy::panic_in_result_fn,
        clippy::indexing_slicing,
        clippy::unwrap_used,
        clippy::expect_used,
        clippy::arithmetic_side_effects,
        clippy::as_conversions,
        clippy::string_slice,
        clippy::panic,
        clippy::todo,
        clippy::unimplemented,
        clippy::dbg_macro,
        reason = "tests are checked for behavior separately from production lint policy"
    )
)]
#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod asof_sql_command;
mod cli;
mod command_output;
use command_output::{CommandOutput, execute, output};
mod fleet_command;
mod graph_rebuild;
mod iac_command;
mod map_command;
mod mcp_command;
mod postgres_store_config;
mod query_command;
mod read_command;
mod report_command;
mod serve_command;
#[cfg(test)]
mod serve_tests;
mod signal_watcher;
mod snapshot_command;
mod sql_command;
mod sweep_command;

use anyhow::Result;
use aws_inventory::{catalog, cost_command, deployed_command};
use clap::Parser;
use cli::Command;
use std::process::ExitCode;

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    match dispatch(cli::Cli::parse().command).map(output) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("aws-inventory: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn dispatch(command: Command) -> Result<CommandOutput> {
    match command {
        Command::Sql(options) if asof_sql_command::requested(&options) => execute(async move {
            asof_sql_command::execute(options)
                .await
                .map(|(text, code)| CommandOutput::TextWithExitCode(text, code))
        }),
        Command::Sql(options) => {
            execute(async move { sql_command::execute(options).await.map(CommandOutput::Text) })
        }
        Command::Query {
            command: matched_command,
        } => execute(async move {
            query_command::execute(matched_command)
                .await
                .map(|(text, code)| CommandOutput::TextWithExitCode(text, code))
        }),
        Command::Sweep(options) => native(sweep_command::run(options)),
        Command::Fleet {
            command: matched_command,
        } => native(fleet_command::run(matched_command)),
        Command::Read {
            command: matched_command,
        } => native(read_command::run(matched_command)),
        Command::Mcp(options) => native(mcp_command::run(options)),
        Command::Deployed { input, catalog } => {
            let counts = deployed_command::run(&input, &catalog, std::io::stdout().lock())?;
            eprint!("{}", toml::to_string(&counts)?);
            Ok(CommandOutput::Native(ExitCode::SUCCESS))
        }
        Command::Serve(options) => native(serve_command::run(options)),
        Command::Map(options) => {
            execute(async move { map_command::run(options).await.map(CommandOutput::Text) })
        }
        Command::Iac {
            command: matched_command,
        } => iac_command::run(&matched_command).map(CommandOutput::Text),
        Command::Cost(options) => execute(async move {
            let request = cost_command::Request {
                cur_dir: options.cur_dir,
                period: options.period,
                database_env: options.database_env,
                format: match options.format {
                    cli::CostFormat::Json => cost_command::Format::Json,
                    cli::CostFormat::Csv => cost_command::Format::Csv,
                },
            };
            Ok(CommandOutput::Text(cost_command::run(&request).await?))
        }),
        Command::Snapshot(options) => execute(async move {
            snapshot_command::run(options)
                .await
                .map(|(text, code)| CommandOutput::TextWithExitCode(text, code))
        }),
        Command::Report(options) => execute(async move {
            report_command::run(options)
                .await
                .map(|(text, code)| CommandOutput::TextWithExitCode(text, code))
        }),
        #[cfg(feature = "sweep")]
        Command::Catalog {
            cold_costs: true,
            trace,
            ..
        } => catalog::costs::report(trace.as_deref()).map(CommandOutput::Report),
        Command::Catalog {
            tag_sources: true, ..
        } => catalog::tag_source_report().map(CommandOutput::Report),
        Command::Catalog { .. } => catalog::render_models().map(CommandOutput::Text),
        Command::RebuildGraph {
            database,
            catalog,
            graph_url,
            graph_name,
        } => execute(async move {
            graph_rebuild::run(database.as_str(), &catalog, graph_url.as_str(), &graph_name)
                .await
                .map(CommandOutput::Report)
        }),
    }
}

fn native(command: impl Future<Output = Result<ExitCode>>) -> Result<CommandOutput> {
    execute(async { command.await.map(CommandOutput::Native) })
}
