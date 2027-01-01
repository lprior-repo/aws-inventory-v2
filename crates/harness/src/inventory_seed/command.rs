mod args;
pub(crate) mod directory;
mod validate;

use super::SeedError;
pub use args::SeedRunArgs;
use aws_credential_types::Credentials;
use inventory_core::catalog::runtime::RuntimeCatalog;
use std::process::ExitCode;

pub async fn dispatch(command: &str, arguments: &[String]) -> ExitCode {
    if command == "validate" {
        return validate::run(arguments);
    }
    run(arguments).await
}

pub async fn run(arguments: &[String]) -> ExitCode {
    match execute(arguments).await {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

async fn execute(arguments: &[String]) -> Result<(), SeedError> {
    let args = SeedRunArgs::parse(arguments)?;
    execute_with(&args, &credentials()?).await
}

pub async fn execute_with(args: &SeedRunArgs, credentials: &Credentials) -> Result<(), SeedError> {
    args::validate_paths(args)?;
    let config = super::SeedConfig::new(&args.endpoint, &args.ca_bundle, &args.region)?;
    let bytes = directory::read_bounded(&args.catalog, 67_108_864)?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (oracle_rows, matrix_rows) = directory::run(args, &catalog, &config, credentials).await?;
    let oracle = directory::stage_rows(&args.oracle, oracle_rows)?;
    let matrix = directory::stage_rows(&args.matrix, matrix_rows)?;
    args::validate_paths(args)?;
    oracle.persist(&args.oracle).map_err(|e| e.error)?;
    matrix.persist(&args.matrix).map_err(|e| e.error)?;
    Ok(())
}

fn credentials() -> Result<Credentials, SeedError> {
    let key = std::env::var("AWS_ACCESS_KEY_ID")
        .map_err(|_| SeedError::Invalid("seed run requires AWS_ACCESS_KEY_ID"))?;
    let secret = std::env::var("AWS_SECRET_ACCESS_KEY")
        .map_err(|_| SeedError::Invalid("seed run requires AWS_SECRET_ACCESS_KEY"))?;
    let token = match std::env::var("AWS_SESSION_TOKEN") {
        Ok(token) => Some(token),
        Err(std::env::VarError::NotPresent) => None,
        Err(_) => return Err(SeedError::Invalid("AWS_SESSION_TOKEN must be UTF-8")),
    };
    Ok(Credentials::new(key, secret, token, None, "harness-seed"))
}
