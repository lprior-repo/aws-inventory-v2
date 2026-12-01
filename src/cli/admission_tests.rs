use super::{Cli, Command};
use clap::Parser;

#[test]
fn sweep_and_serve_accept_account_worker_overrides() -> Result<(), Box<dyn std::error::Error>> {
    for command in ["sweep", "serve"] {
        let parsed = Cli::try_parse_from([
            "inventory",
            command,
            "--database",
            "fixture",
            "--account-execution-workers",
            "4",
        ])?;
        let workers = match parsed.command {
            Command::Sweep(options) => options.account_execution_workers,
            Command::Serve(options) => options.account_execution_workers,
            _ => return Err("unexpected command".into()),
        };
        assert_eq!(workers, Some(4));
    }
    Ok(())
}
