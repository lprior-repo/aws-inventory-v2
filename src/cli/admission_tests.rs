use super::{Cli, Command};
use clap::{Parser, error::ErrorKind};

#[test]
fn credential_urls_mask_their_password_in_debug_and_display()
-> Result<(), Box<dyn std::error::Error>> {
    let secret = "postgres://reader:top-secret@db.example/inventory";
    let parsed = Cli::try_parse_from(["inventory", "sql", "--database", secret])?;
    let Command::Sql(options) = parsed.command else {
        return Err("expected sql command".into());
    };
    let url = options.database.as_ref().ok_or("database is not set")?;
    assert_eq!(url.as_str(), secret);
    assert!(!format!("{url:?}").contains("top-secret"));
    assert!(!format!("{url}").contains("top-secret"));
    assert!(!format!("{options:?}").contains("top-secret"));

    let graph = Cli::try_parse_from([
        "inventory",
        "rebuild-graph",
        "--database",
        "postgres://writer:db-pass@db.example/inventory",
        "--graph-url",
        "redis://:graph-pass@graph.example:6379",
        "--graph-name",
        "aws_inventory",
    ])?;
    let Command::RebuildGraph {
        database,
        graph_url,
        ..
    } = graph.command
    else {
        return Err("expected rebuild-graph command".into());
    };
    assert_eq!(
        database.as_str(),
        "postgres://writer:db-pass@db.example/inventory"
    );
    assert_eq!(graph_url.as_str(), "redis://:graph-pass@graph.example:6379");
    assert!(!format!("{database:?}").contains("db-pass"));
    assert!(!format!("{graph_url:?}").contains("graph-pass"));
    Ok(())
}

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

#[test]
fn standalone_page_limit_is_optional_and_nonzero() -> Result<(), Box<dyn std::error::Error>> {
    let args = ["inventory", "sweep", "--database", "fixture"];
    assert!(
        matches!(Cli::try_parse_from(args)?.command, Command::Sweep(o) if o.max_in_flight_pages.is_none())
    );
    let parse =
        |limit| Cli::try_parse_from(args.into_iter().chain(["--max-in-flight-pages", limit]));
    assert!(
        matches!(parse("2")?.command, Command::Sweep(o) if o.max_in_flight_pages.map(std::num::NonZeroU16::get) == Some(2))
    );
    assert!(parse("0").is_err());
    assert!(parse("65536").is_err());
    Ok(())
}

#[test]
fn stored_tag_source_check_needs_the_catalog_and_a_reader() -> Result<(), Box<dyn std::error::Error>>
{
    let parsed = Cli::try_parse_from([
        "inventory",
        "catalog",
        "--tag-sources",
        "--stored",
        "--database-env",
        "READER_URL",
    ])?;
    let Command::Catalog {
        tag_sources,
        stored,
        database_env,
        ..
    } = parsed.command
    else {
        return Err("expected catalog command".into());
    };
    assert!(tag_sources && stored);
    assert_eq!(database_env.as_deref(), Some("READER_URL"));
    assert!(Cli::try_parse_from(["inventory", "catalog", "--stored"]).is_err());
    assert!(
        Cli::try_parse_from([
            "inventory",
            "catalog",
            "--tag-sources",
            "--stored",
            "--database-env",
            "A",
            "--database",
            "postgres://u:**redacted**@localhost/db",
        ])
        .is_err()
    );
    Ok(())
}
