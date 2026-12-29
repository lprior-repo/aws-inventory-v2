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

use std::path::PathBuf;
use std::process::ExitCode;

#[cfg(unix)]
use inventory_harness::install;
use inventory_harness::{HarnessError, catalog, seed};

mod cli;
#[path = "cli/command.rs"]
mod cli_command;

use cli_command::Command;

use cli::parse;

fn workspace_root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn has_failed_check(receipt: &serde_json::Value) -> bool {
    receipt.as_array().is_some_and(|checks| {
        checks
            .iter()
            .any(|check| check.get("passed").and_then(serde_json::Value::as_bool) == Some(false))
    })
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    if let Some(status) = routed_command(&arguments).await {
        return status;
    }
    match execute(&arguments).await {
        Ok(receipt) => print_receipt(&receipt),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn routed_command(arguments: &[String]) -> Option<ExitCode> {
    let status = match arguments {
        #[cfg(unix)]
        [command, rest @ ..] if command == "postgres" => {
            inventory_harness::postgres::command::run(rest).await
        }
        #[cfg(unix)]
        [verify, command, rest @ ..] if verify == "verify" && command == "cloud-control" => {
            run_cloud_control(rest).await
        }
        #[cfg(unix)]
        [command, rest @ ..] if command == "e2e" => {
            inventory_harness::e2e::command::run(rest).await
        }
        [command, rest @ ..] if command == "probe" => inventory_harness::probe::command(rest).await,
        #[cfg(unix)]
        [seed, draft, rest @ ..] if seed == "seed" && draft == "draft" => seed_draft(rest),
        #[cfg(unix)]
        [seed, run, rest @ ..] if seed == "seed" && matches!(run.as_str(), "run" | "validate") => {
            inventory_harness::inventory_seed::command::dispatch(run, rest).await
        }
        _ => return None,
    };
    Some(status)
}

async fn run_cloud_control(arguments: &[String]) -> ExitCode {
    let result = match cli::parse_verify_cloud_control(arguments) {
        Ok(args) => inventory_harness::verify::cloud_control::run(&args).await,
        Err(error) => Err(error),
    };
    match result {
        Ok(report) => {
            print!("{}", report.text);
            if report.passed() {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn seed_draft(arguments: &[String]) -> ExitCode {
    let result = cli::parse_seed_draft(arguments).and_then(|(service, catalog, output)| {
        inventory_harness::inventory_seed::draft::run(&service, &catalog, output.as_deref())
            .map_err(|error| HarnessError::invalid(error.to_string()))
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn print_receipt(receipt: &serde_json::Value) -> ExitCode {
    match serde_json::to_string_pretty(receipt) {
        Ok(text) => {
            println!("{text}");
            if has_failed_check(receipt) {
                ExitCode::FAILURE
            } else {
                ExitCode::SUCCESS
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn dispatch(command: Command) -> Result<serde_json::Value, HarnessError> {
    match command {
        #[cfg(unix)]
        Command::HeadToHead(args) => {
            inventory_harness::head_to_head::execute(
                args,
                &inventory_harness::postgres::admin_url()?,
            )
            .await
        }
        #[cfg(unix)]
        Command::Install { destination, root } => install::install(&root, &destination),
        #[cfg(unix)]
        Command::InstallGraph { destination, jobs } => install::graph::install(&destination, jobs),
        Command::CatalogBootstrap { root } => {
            tokio::task::spawn_blocking(move || inventory_harness::catalog::bootstrap(&root))
                .await
                .map_err(|error| HarnessError::invalid(format!("catalog bootstrap: {error}")))??;
            Ok(serde_json::Value::Null)
        }
        Command::CatalogUniversal { root, check } => universal(root, check),
        Command::SeedS3 { bucket } => seed::s3_bucket(&bucket).await,
        Command::SeedCloudControl { prefix, count } => {
            seed::cloud_control_topics(&prefix, count).await
        }
        #[cfg(not(unix))]
        _ => Err(HarnessError::invalid(
            "This command is not available on Windows",
        )),
    }
}

fn universal(root: PathBuf, check: bool) -> Result<serde_json::Value, HarnessError> {
    catalog::universal::run(&root, check)?.to_serde()
}

async fn execute(arguments: &[String]) -> Result<serde_json::Value, HarnessError> {
    dispatch(parse(arguments)?).await
}
