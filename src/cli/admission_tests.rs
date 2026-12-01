use super::{Cli, Command};
use clap::Parser;

#[test]
fn sweep_and_serve_accept_explicit_admission_and_worker_options()
-> Result<(), Box<dyn std::error::Error>> {
    for command in ["sweep", "serve"] {
        let parsed = Cli::try_parse_from([
            "inventory",
            command,
            "--database",
            "fixture",
            "--concurrency",
            "64",
            "--initial-rps",
            "50",
            "--max-rps",
            "100",
            "--per-bucket-concurrency",
            "32",
            "--account-execution-workers",
            "4",
        ])?;
        let (initial, bucket, workers) = match parsed.command {
            Command::Sweep(options) => (
                options.initial_rps,
                options.per_bucket_concurrency,
                options.account_execution_workers,
            ),
            Command::Serve(options) => (
                options.initial_rps,
                options.per_bucket_concurrency,
                options.account_execution_workers,
            ),
            _ => return Err("unexpected command".into()),
        };
        assert_eq!((initial, bucket, workers), (Some(50), Some(32), 4));
    }
    Ok(())
}

#[test]
fn sweep_and_serve_defaults_have_no_rate_or_bucket_ceiling()
-> Result<(), Box<dyn std::error::Error>> {
    // Given: sweep and serve are parsed without admission overrides.
    // When: their defaults are inspected.
    // Then: each uses a resource-bounded concurrency window and no rate/bucket cap.
    for command in ["sweep", "serve"] {
        let parsed = Cli::try_parse_from(["inventory", command, "--database", "fixture"])?;
        let (concurrency, max_rps, initial_rps, bucket) = match parsed.command {
            Command::Sweep(options) => (
                options.concurrency,
                options.max_rps_milli,
                options.initial_rps,
                options.per_bucket_concurrency,
            ),
            Command::Serve(options) => (
                options.concurrency,
                options.max_rps_milli,
                options.initial_rps,
                options.per_bucket_concurrency,
            ),
            _ => return Err("unexpected command".into()),
        };
        assert_eq!(concurrency, 512);
        assert_eq!((max_rps, initial_rps, bucket), (None, None, None));
    }
    Ok(())
}

#[test]
fn cli_rejects_out_of_range_admission_options() {
    for command in ["sweep", "serve"] {
        for (option, value) in [
            ("--initial-rps", "0"),
            ("--initial-rps", "100001"),
            ("--per-bucket-concurrency", "0"),
            ("--per-bucket-concurrency", "4097"),
            ("--account-execution-workers", "0"),
            ("--account-execution-workers", "65"),
        ] {
            assert!(
                Cli::try_parse_from(
                    ["inventory", command, "--database", "fixture", option, value,]
                )
                .is_err()
            );
        }
    }
}
