use super::{Cli, Command};
use clap::{Parser, error::ErrorKind};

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
fn sweep_rejects_one_database_connection_when_graph_delivery_is_enabled()
-> Result<(), Box<dyn std::error::Error>> {
    let without_graph = Cli::try_parse_from([
        "inventory",
        "sweep",
        "--database",
        "fixture",
        "--database-max-connections",
        "1",
    ])?;
    let with_one_connection = Cli::try_parse_from([
        "inventory",
        "sweep",
        "--database",
        "fixture",
        "--database-max-connections",
        "1",
        "--graph-url",
        "http://graph",
    ])?;
    let with_two_connections = Cli::try_parse_from([
        "inventory",
        "sweep",
        "--database",
        "fixture",
        "--database-max-connections",
        "2",
        "--graph-url",
        "http://graph",
    ])?;
    assert!(matches!(
        without_graph.command,
        Command::Sweep(options) if options.validate().is_ok()
    ));
    assert!(matches!(
        with_one_connection.command,
        Command::Sweep(options) if options.validate().is_err()
    ));
    assert!(matches!(
        with_two_connections.command,
        Command::Sweep(options) if options.validate().is_ok()
    ));
    Ok(())
}

#[test]
fn removed_rate_and_concurrency_flags_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
    for command in ["sweep", "serve"] {
        for option in [
            "--concurrency",
            "--max-rps",
            "--initial-rps",
            "--per-bucket-concurrency",
        ] {
            let error = match Cli::try_parse_from([
                "inventory",
                command,
                "--database",
                "fixture",
                option,
                "1",
            ]) {
                Ok(_) => return Err(format!("{option} remained available").into()),
                Err(error) => error,
            };
            assert_eq!(error.kind(), ErrorKind::UnknownArgument, "{option}");
        }
    }
    Ok(())
}
