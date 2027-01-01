use clap::Parser;

const DATABASE: &str = "postgresql://inventory@localhost:5432/inventory";

fn serve_args(extra: &[&str]) -> anyhow::Result<crate::cli::ServeArgs> {
    let mut argv = vec!["aws-inventory", "serve", "--database", DATABASE];
    argv.extend_from_slice(extra);
    let cli = crate::cli::Cli::try_parse_from(argv)?;
    match cli.command {
        crate::cli::Command::Serve(args) => Ok(args),
        _ => anyhow::bail!("expected Serve command"),
    }
}

#[test]
fn serve_cli_parses_required_args() {
    let cli = crate::cli::Cli::try_parse_from([
        "aws-inventory",
        "serve",
        "--database",
        DATABASE,
        "--profile",
        "audit",
    ]);
    assert!(cli.is_ok(), "parse failed: {:?}", cli.err());
}

#[test]
fn serve_cli_interval_value() -> anyhow::Result<()> {
    let args = serve_args(&["--profile", "audit", "--interval", "15m"])?;
    assert_eq!(args.interval, "15m");
    Ok(())
}

#[test]
fn serve_cli_default_interval() -> anyhow::Result<()> {
    let args = serve_args(&[])?;
    assert_eq!(args.interval, "15m");
    Ok(())
}

#[test]
fn serve_cli_requires_database() {
    let result = crate::cli::Cli::try_parse_from(["aws-inventory", "serve"]);
    assert!(result.is_err(), "expected parse error without --database");
}

#[test]
fn serve_cli_debug_output_redacts_the_database_url() -> anyhow::Result<()> {
    let args = serve_args(&[])?;
    assert!(args.database.as_str() == DATABASE);
    let rendered = format!("{args:?}");
    assert!(!rendered.contains(DATABASE), "Debug leaked: {rendered}");
    assert!(rendered.contains("<redacted>"));
    Ok(())
}

#[cfg(feature = "sweep")]
#[test]
fn serve_rejects_idle_timeouts_outside_the_supported_range() {
    for value in ["0", "90001"] {
        let error = serve_args(&["--idle-timeout-ms", value]).err();
        assert!(error.is_some_and(|e| e.to_string().contains("--idle-timeout-ms")));
    }
    for value in ["1", "90000"] {
        assert!(serve_args(&["--idle-timeout-ms", value]).is_ok());
    }
}

#[cfg(feature = "sweep")]
#[tokio::test]
async fn serve_rejects_an_interval_above_the_limit_before_opening_the_catalog() -> anyhow::Result<()>
{
    let args = serve_args(&["--catalog", "missing.catalog", "--interval", "181d"])?;
    let result = crate::serve_command::run(args).await;
    assert_eq!(
        result.err().map(|error| error.to_string()).as_deref(),
        Some("interval must be at most 180 days")
    );
    Ok(())
}
