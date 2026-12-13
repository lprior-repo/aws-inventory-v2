//! Reproducible, process-isolated benchmarks of production inventory code.
//! A scenario is a workload, not a repetition or an assertion count.

mod args;
mod budget;
mod comparison;
mod cpu;
mod database;
mod manifest;
mod network;
mod postgres_settings;
mod process;
mod report;
mod stats;
#[cfg(test)]
mod tests;

use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, error::Error, path::PathBuf, process::ExitCode};

pub(crate) use args::{Command, parse};
pub(crate) type SuiteResult<T = ()> = Result<T, Box<dyn Error + Send + Sync>>;

#[cfg(test)]
fn check(condition: bool, message: &str) -> SuiteResult {
    if condition {
        Ok(())
    } else {
        Err(message.to_owned().into())
    }
}

pub(crate) const SCHEMA_VERSION: u32 = 1;
pub(crate) const MAX_SCENARIOS: usize = 50_000;
pub(crate) const MAX_REQUEST_LATENCIES: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Profile {
    Smoke,
    Standard,
    Full,
    Soak,
}

/// Credentials are passed only in the process environment and never serialized.
pub(crate) struct RunContext {
    pub seed: u64,
    pub catalog: PathBuf,
    pub postgres_admin: Option<String>,
    pub scratch: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CaseMetadata {
    pub id: String,
    pub family: String,
    pub description: String,
    pub timing_boundary: String,
    pub unit: String,
}

/// One complete measurement. Request latency observations are not batch averages.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Observation {
    pub elapsed_ns: u64,
    pub operations: u64,
    pub bytes: u64,
    pub checks: u64,
    pub latencies_ns: Vec<u64>,
    pub counters: BTreeMap<String, u64>,
}

impl Observation {
    fn validate(&self) -> SuiteResult {
        if self.elapsed_ns == 0 || self.operations == 0 || self.checks == 0 {
            return Err("measurement must contain positive elapsed time, completed work and correctness checks".into());
        }
        if self.latencies_ns.len() > MAX_REQUEST_LATENCIES {
            return Err("too many request latency observations".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "family",
    content = "parameters",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub(crate) enum Workload {
    Cpu(cpu::Case),
    Network(network::Case),
    Database(database::Case),
}

impl Workload {
    fn metadata(&self) -> CaseMetadata {
        match self {
            Self::Cpu(case) => case.metadata(),
            Self::Network(case) => case.metadata(),
            Self::Database(case) => case.metadata(),
        }
    }

    fn family(&self) -> &'static str {
        match self {
            Self::Cpu(_) => "cpu",
            Self::Network(_) => "network",
            Self::Database(_) => "database",
        }
    }

    fn needs_database(&self) -> bool {
        matches!(self, Self::Database(_))
    }
}

pub(crate) async fn run(command: Command) -> SuiteResult<ExitCode> {
    match command {
        Command::Help => {
            println!("{}", args::USAGE);
            Ok(ExitCode::SUCCESS)
        }
        Command::List(options) => manifest::list(&options),
        Command::Run(options) => process::run(options).await,
        Command::Worker(options) => process::worker(options).await,
        Command::PostgresSettings => postgres_settings::run().await,
        Command::PostgresFixture(arguments) => postgres_fixture(arguments).await,
        Command::Compare(options) => match comparison::run(&options) {
            Ok(code) => Ok(code),
            Err(error) => {
                eprintln!("comparison refused: {error}");
                Ok(ExitCode::from(2))
            }
        },
    }
}

#[cfg(unix)]
async fn postgres_fixture(arguments: Vec<String>) -> SuiteResult<ExitCode> {
    let arguments: Vec<_> = std::iter::once("fixture".to_owned())
        .chain(arguments)
        .collect();
    Ok(inventory_harness::postgres::command::run(&arguments).await)
}

#[cfg(not(unix))]
async fn postgres_fixture(_arguments: Vec<String>) -> SuiteResult<ExitCode> {
    Err("native PostgreSQL fixture is available on Unix; use INVENTORY_POSTGRES_URL on other platforms".into())
}
