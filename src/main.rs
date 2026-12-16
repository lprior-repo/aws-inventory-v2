#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod catalog;
mod cli;
mod command_output;
use command_output::{CommandOutput, execute, output};
mod deployed_command;
mod fleet_command;
mod graph_rebuild;
mod postgres_store_config;
mod read_command;
mod serve_command;
#[cfg(test)]
mod serve_tests;
mod signal_watcher;
mod sql_command;
mod sweep_command;

use anyhow::Result;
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
        Command::Sql(options) => {
            execute(async move { sql_command::execute(options).await.map(CommandOutput::Text) })
        }
        Command::Sweep(options) => native(sweep_command::run(options)),
        Command::Fleet { command } => native(fleet_command::run(command)),
        Command::Read { command } => native(read_command::run(command)),
        Command::Deployed { input, catalog } => {
            let counts = deployed_command::run(&input, &catalog)?;
            eprintln!("{}", serde_json::to_string(&counts)?);
            Ok(CommandOutput::Native(ExitCode::SUCCESS))
        }
        Command::Serve(options) => native(serve_command::run(options)),
        #[cfg(feature = "sweep")]
        Command::Catalog {
            cold_costs: true,
            trace,
            ..
        } => catalog::costs::report(trace.as_deref()).map(CommandOutput::Json),
        Command::Catalog {
            tag_sources: true, ..
        } => catalog::tag_source_report().map(CommandOutput::Json),
        Command::Catalog { .. } => catalog::render_models().map(CommandOutput::Text),
        Command::RebuildGraph {
            database,
            catalog,
            graph_url,
            graph_name,
        } => execute(async move {
            graph_rebuild::run(&database, &catalog, &graph_url, &graph_name)
                .await
                .map(CommandOutput::Json)
        }),
    }
}

fn native(command: impl Future<Output = Result<ExitCode>>) -> Result<CommandOutput> {
    execute(async { command.await.map(CommandOutput::Native) })
}
