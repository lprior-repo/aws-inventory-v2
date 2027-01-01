use super::guard::Environment;
use anyhow::{Context, Result, ensure};
use std::io::{Read, Seek, SeekFrom};
use std::process::{Child, Command, Stdio};
use std::time::Duration;

const POLL_ATTEMPTS: usize = 600;
const POLL_INTERVAL: Duration = Duration::from_millis(100);

struct ChildOwner(Child);

pub(super) struct RunningCli {
    child: ChildOwner,
    stdout: std::fs::File,
    stderr: std::fs::File,
    started: std::time::Instant,
}

impl Drop for ChildOwner {
    fn drop(&mut self) {
        let exited = match self.0.try_wait() {
            Ok(status) => status.is_some(),
            Err(error) => {
                eprintln!("failed to poll E2E CLI child during cleanup: {error}");
                false
            }
        };
        if exited {
            return;
        }
        if let Err(error) = self.0.kill() {
            eprintln!("failed to kill E2E CLI child during cleanup: {error}");
        }
        if let Err(error) = self.0.wait() {
            eprintln!("failed to reap E2E CLI child during cleanup: {error}");
        }
    }
}

pub(super) async fn run_cli(environment: &Environment, arguments: &[String]) -> Result<String> {
    run_cli_with_status(environment, arguments, 0).await
}

pub(super) async fn run_cli_degraded(
    environment: &Environment,
    arguments: &[String],
) -> Result<String> {
    run_cli_with_status(environment, arguments, 2).await
}

pub(super) async fn run_cli_graph_pending(
    environment: &Environment,
    arguments: &[String],
) -> Result<String> {
    run_cli_with_status(environment, arguments, 5).await
}

async fn run_cli_with_status(
    environment: &Environment,
    arguments: &[String],
    expected_code: i32,
) -> Result<String> {
    let environment_copy = environment.clone();
    let inner_arguments = arguments.to_vec();
    tokio::task::spawn_blocking(move || {
        let mut process = spawn_cli_sync(&environment_copy, &inner_arguments)?;
        wait_cli_sync(&mut process, expected_code)
    })
    .await
    .context("joining bounded sweep CLI runner")?
}

pub(super) async fn spawn_cli(
    environment: &Environment,
    arguments: &[String],
) -> Result<RunningCli> {
    let environment_copy = environment.clone();
    let inner_arguments = arguments.to_vec();
    tokio::task::spawn_blocking(move || spawn_cli_sync(&environment_copy, &inner_arguments))
        .await
        .context("spawning bounded sweep CLI runner")?
}

pub(super) async fn cancel_cli(process: RunningCli) -> Result<()> {
    tokio::task::spawn_blocking(move || cancel_cli_sync(process))
        .await
        .context("reaping cancelled sweep CLI process")?
}

pub(super) async fn finish_cli(process: RunningCli) -> Result<String> {
    tokio::task::spawn_blocking(move || {
        let mut inner_process = process;
        wait_cli_sync(&mut inner_process, 0)
    })
    .await
    .context("joining durable-completion sweep CLI")?
}

impl RunningCli {
    pub(super) fn is_running(&mut self) -> Result<bool> {
        Ok(self.child.0.try_wait()?.is_none())
    }

    pub(super) fn stdout_is_empty(&self) -> Result<bool> {
        Ok(self.stdout.metadata()?.len() == 0)
    }

    pub(super) fn diagnostic(&mut self) -> Result<String> {
        let status = self.child.0.try_wait()?;
        let stdout = read_output_snapshot(&self.stdout)?;
        let stderr = read_output_snapshot(&self.stderr)?;
        Ok(format!(
            "CLI status={status:?}, stdout={stdout:?}, stderr={stderr:?}"
        ))
    }
}

pub(super) async fn crash_cli(mut process: RunningCli) -> Result<()> {
    tokio::task::spawn_blocking(move || {
        ensure!(
            process.child.0.try_wait()?.is_none(),
            "CLI exited before SIGKILL"
        );
        process.child.0.kill().context("crashing owned sweep CLI")?;
        let status = process
            .child
            .0
            .wait()
            .context("reaping crashed sweep CLI")?;
        ensure!(
            status.code().is_none(),
            "SIGKILL did not terminate CLI: {status:?}"
        );
        Ok(())
    })
    .await
    .context("joining crashed sweep CLI runner")?
}

pub(super) async fn run_cli_lease_blocked(
    environment: &Environment,
    arguments: &[String],
) -> Result<()> {
    let environment_copy = environment.clone();
    let inner_arguments = arguments.to_vec();
    tokio::task::spawn_blocking(move || {
        let mut process = spawn_cli_sync(&environment_copy, &inner_arguments)?;
        wait_cli_sync(&mut process, 1)?;
        let diagnostic = read_output(&mut process.stderr)?;
        ensure!(
            diagnostic.contains("sweep has live leases"),
            "crash resume failed for an unexpected reason: {diagnostic}"
        );
        Ok(())
    })
    .await
    .context("joining live-lease resume rejection")?
}

fn spawn_cli_sync(environment: &Environment, arguments: &[String]) -> Result<RunningCli> {
    let stdout = tempfile::tempfile()?;
    let stderr = tempfile::tempfile()?;
    let started = std::time::Instant::now();
    let child = spawn(environment, arguments, &stdout, &stderr)?;
    Ok(RunningCli {
        child,
        stdout,
        stderr,
        started,
    })
}

fn wait_cli_sync(process: &mut RunningCli, expected_code: i32) -> Result<String> {
    let started = process.started;
    let status = wait_bounded(&mut process.child);
    let output = read_output(&mut process.stdout)?;
    let diagnostic = read_output(&mut process.stderr)?;
    if std::env::var_os("INVENTORY_E2E_TRACE").is_some() {
        eprintln!(
            "cli_elapsed_ms={}\n{output}{diagnostic}",
            started.elapsed().as_millis()
        );
    }
    let resolved_status = status.with_context(|| format!("sweep stderr: {diagnostic}"))?;
    ensure!(
        resolved_status.code() == Some(expected_code),
        "sweep CLI exited with {:?}, expected {expected_code}: {diagnostic}",
        resolved_status.code()
    );
    Ok(output)
}

fn cancel_cli_sync(mut process: RunningCli) -> Result<()> {
    ensure!(
        process.child.0.try_wait()?.is_none(),
        "checkpoint CLI finished before Ctrl-C cancellation"
    );
    let signal = Command::new("kill")
        .args(["-INT", "--", &process.child.0.id().to_string()])
        .status()
        .context("sending Ctrl-C to owned sweep CLI")?;
    ensure!(signal.success(), "could not interrupt owned sweep CLI");
    let status = wait_bounded(&mut process.child)?;
    let diagnostic = read_output(&mut process.stderr)?;
    ensure!(
        status.code() == Some(1) && diagnostic.contains("API execution cancelled"),
        "Ctrl-C did not cancel sweep collection: {status:?}: {diagnostic}"
    );
    Ok(())
}

fn spawn(
    environment: &Environment,
    arguments: &[String],
    stdout: &std::fs::File,
    stderr: &std::fs::File,
) -> Result<ChildOwner> {
    let child = Command::new(env!("CARGO_BIN_EXE_aws-inventory"))
        .env_clear()
        .envs(std::env::var_os("SystemRoot").map(|value| ("SystemRoot", value)))
        .env("AWS_CONFIG_FILE", &environment.aws_config)
        .env("AWS_SHARED_CREDENTIALS_FILE", &environment.aws_credentials)
        .env("AWS_EC2_METADATA_DISABLED", "true")
        .env("RUST_LOG", log_filter())
        .args(arguments)
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout.try_clone()?))
        .stderr(Stdio::from(stderr.try_clone()?))
        .spawn()
        .context("spawning production aws-inventory sweep")?;
    Ok(ChildOwner(child))
}

fn wait_bounded(child: &mut ChildOwner) -> Result<std::process::ExitStatus> {
    for _ in 0..POLL_ATTEMPTS {
        if let Some(status) = child.0.try_wait()? {
            return Ok(status);
        }
        std::thread::sleep(POLL_INTERVAL);
    }
    timeout_child(child)
}

fn timeout_child(child: &mut ChildOwner) -> Result<std::process::ExitStatus> {
    child.0.kill().context("killing timed-out sweep CLI")?;
    child.0.wait().context("reaping timed-out sweep CLI")?;
    anyhow::bail!("sweep CLI exceeded its 60-second deadline")
}

fn read_output(file: &mut std::fs::File) -> Result<String> {
    file.seek(SeekFrom::Start(0))?;
    let mut output = String::new();
    file.take(1_048_576).read_to_string(&mut output)?;
    Ok(output)
}

fn read_output_snapshot(file: &std::fs::File) -> Result<String> {
    use std::os::unix::fs::FileExt;
    let length = usize::try_from(file.metadata()?.len().min(1_048_576))?;
    let mut bytes = vec![0; length];
    let mut read = 0;
    while read < length {
        let offset = u64::try_from(read)?;
        let count = file.read_at(&mut bytes[read..], offset)?;
        if count == 0 {
            break;
        }
        read += count;
    }
    bytes.truncate(read);
    Ok(String::from_utf8(bytes)?)
}

fn log_filter() -> &'static str {
    if std::env::var_os("INVENTORY_E2E_TRACE").is_some() {
        "inventory_sweep=debug"
    } else {
        "warn"
    }
}
