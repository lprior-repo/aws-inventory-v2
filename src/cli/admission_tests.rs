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

#[test]
fn removed_rate_and_concurrency_flags_are_rejected() {
    for command in ["sweep", "serve"] {
        for option in [
            "--concurrency",
            "--max-rps",
            "--initial-rps",
            "--per-bucket-concurrency",
        ] {
            assert!(
                Cli::try_parse_from(["inventory", command, "--database", "fixture", option, "1"])
                    .is_err(),
                "{option} remained available"
            );
        }
    }
}
