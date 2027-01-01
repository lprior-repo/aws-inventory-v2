use super::read_support::{TestResult, catalog};
use anyhow::Context;
use std::{fs, path::Path, process::Stdio, time::Duration};
use tokio::{net::TcpListener, process::Command, time::timeout};

const DATABASE_ENV: &str = "INVENTORY_SILENT_DATABASE_URL";
const DEADLINE: Duration = Duration::from_secs(20);

#[tokio::test]
async fn a_shutdown_signal_ends_a_command_that_waits_for_its_database() -> TestResult {
    let files = tempfile::tempdir()?;
    let (_, catalog_bytes) = catalog::registry(2, None)?;
    let catalog = files.path().join("aws-api.catalog");
    fs::write(&catalog, catalog_bytes)?;
    let resolved_catalog = text(&catalog)?;
    let history = files.path().join("history");
    fs::create_dir(&history)?;
    let output = files.path().join("report.json");
    for signal in ["-TERM", "-INT"] {
        for arguments in [
            &[
                "snapshot",
                "--catalog",
                resolved_catalog,
                "--history-dir",
                text(&history)?,
            ][..],
            &["map", "--account", "111111111111"],
            &[
                "report",
                "--format",
                "json",
                "--output",
                text(&output)?,
                "--catalog",
                resolved_catalog,
            ],
        ] {
            interrupt(signal, arguments).await?;
        }
    }
    check!(!output.exists(), "an interrupted report was published");
    check!(
        fs::read_dir(&history)?.next().is_none(),
        "an interrupted snapshot was published"
    );
    Ok(())
}

#[tokio::test]
async fn a_shutdown_signal_ends_a_fleet_request_that_waits_for_its_controller() -> TestResult {
    let files = tempfile::tempdir()?;
    let token = files.path().join("token");
    let created = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .args(["fleet", "token", "--output", text(&token)?])
        .output()
        .await?;
    check!(created.status.success(), "could not create a token file");
    for signal in ["-TERM", "-INT"] {
        let controller = TcpListener::bind("127.0.0.1:0").await?;
        let address = controller.local_addr()?.to_string();
        let mut command = Command::new(env!("CARGO_BIN_EXE_aws-inventory"));
        command.args([
            "fleet",
            "status",
            "--address",
            &address,
            "--token-file",
            text(&token)?,
            "--request-timeout-ms",
            "3600000",
        ]);
        stop_waiting(signal, command, &controller, "control operation cancelled").await?;
    }
    Ok(())
}

fn text(path: &Path) -> anyhow::Result<&str> {
    path.to_str().context("fixture path is not UTF-8")
}

async fn interrupt(signal: &str, arguments: &[&str]) -> TestResult {
    let database = TcpListener::bind("127.0.0.1:0").await?;
    let port = database.local_addr()?.port();
    let mut command = Command::new(env!("CARGO_BIN_EXE_aws-inventory"));
    command
        .args(arguments)
        .args(["--database-env", DATABASE_ENV])
        .env_clear()
        .env(
            DATABASE_ENV,
            format!("postgres://nobody@127.0.0.1:{port}/none?sslmode=disable"),
        );
    stop_waiting(
        signal,
        command,
        &database,
        "interrupted by a shutdown signal",
    )
    .await
}

async fn stop_waiting(
    signal: &str,
    mut command: Command,
    peer: &TcpListener,
    expected: &str,
) -> TestResult {
    let child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()?;
    let pid = child.id().context("command has no process id")?;
    let connection = timeout(DEADLINE, peer.accept())
        .await
        .with_context(|| format!("{command:?} never reached its peer"))??;
    let sent = Command::new("kill")
        .args([signal, "--", &pid.to_string()])
        .status()
        .await?;
    check!(sent.success(), "could not signal {command:?}");
    let output = timeout(DEADLINE, child.wait_with_output())
        .await
        .with_context(|| format!("{signal} did not stop {command:?}"))??;
    drop(connection);
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    check_eq!(output.status.code(), Some(1), "{command:?}: {diagnostic}");
    check!(
        diagnostic.contains(expected),
        "{signal} {command:?}: {diagnostic}"
    );
    Ok(())
}
