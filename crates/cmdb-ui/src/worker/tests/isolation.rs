#![allow(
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
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::real::fixtures::TestResult;
use std::{
    fs::OpenOptions,
    io::{Read, Seek, SeekFrom, Write},
    path::Path,
    process::{Child, Command, ExitStatus},
    time::{Duration, Instant},
};

const CHILD_CASE: &str = "CMDB_UI_CHILD_TEST_CASE";
const GRAPH_LEDGER: &str = "CMDB_UI_CHILD_GRAPH_LEDGER";

struct ChildOwner(Child);

impl Drop for ChildOwner {
    fn drop(&mut self) {
        match self.0.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => {}
            Err(error) => cmdb_ui::output::stderr(format_args!(
                "failed to inspect owned UI test child: {error}\n"
            )),
        }
        if let Err(error) = self.0.kill() {
            cmdb_ui::output::stderr(format_args!(
                "failed to terminate owned UI test child: {error}\n"
            ));
        }
        if let Err(error) = self.0.wait() {
            cmdb_ui::output::stderr(format_args!(
                "failed to reap owned UI test child: {error}\n"
            ));
        }
    }
}

fn await_child(child: &mut ChildOwner) -> TestResult<ExitStatus> {
    let deadline = Instant::now()
        .checked_add(Duration::from_secs(45))
        .ok_or("deadline overflow")?;
    while Instant::now() < deadline {
        if let Some(status) = child.0.try_wait()? {
            return Ok(status);
        }
        std::thread::yield_now();
    }
    child.0.kill()?;
    child.0.wait()?;
    Err("App case exceeded its 45-second process deadline; child terminated and reaped".into())
}

fn stdout_tail(mut file: std::fs::File) -> std::io::Result<String> {
    const LIMIT: u64 = 4096;
    let start = file.metadata()?.len().saturating_sub(LIMIT);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(LIMIT).read_to_end(&mut bytes)?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

pub(crate) fn postgres_supervised(job: impl FnOnce() -> TestResult) -> TestResult {
    with_postgres(|| supervised(job))
}

pub(crate) fn postgres_supervised_async<F: Future<Output = TestResult>>(
    job: impl FnOnce() -> F,
) -> TestResult {
    with_postgres(|| supervised_async(job))
}

fn with_postgres(job: impl FnOnce() -> TestResult) -> TestResult {
    #[cfg(unix)]
    if std::env::var_os("INVENTORY_POSTGRES_URL").is_none() {
        return postgres_child();
    }
    job()
}

#[cfg(unix)]
fn postgres_child() -> TestResult {
    const OWNED: &str = "CMDB_UI_OWNED_FIXTURE";
    if std::env::var_os(OWNED).is_some() {
        return Err("owned PostgreSQL fixture did not provide a database URL".into());
    }
    let current = std::thread::current();
    let name = current.name().ok_or("missing database test name")?;
    let stdout = tempfile::tempfile()?;
    let mut child = tokio::process::Command::new(std::env::current_exe()?);
    child
        .args(["--exact", name, "--nocapture", "--test-threads=1"])
        .env(OWNED, "1")
        .stdout(stdout.try_clone()?);
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?;
    let code = runtime.block_on(inventory_harness::postgres::run_fixture_command(child))?;
    let summary = stdout_tail(stdout)?;
    if code != std::process::ExitCode::SUCCESS
        || !summary.contains("test result: ok. 1 passed; 0 failed;")
    {
        return Err(format!("database test {name} exited with {code:?}: {summary:?}").into());
    }
    Ok(())
}

pub(crate) fn supervised(job: impl FnOnce() -> TestResult) -> TestResult {
    let current = std::thread::current();
    let name = current
        .name()
        .ok_or("UI test requires a named harness thread")?;
    if std::env::var(CHILD_CASE).is_ok_and(|child| child == name) {
        return job();
    }
    let directory = tempfile::tempdir()?;
    let ledger = directory.path().join("owned-graphs");
    let stdout = tempfile::tempfile()?;
    let mut child = ChildOwner(
        Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                name,
                "--include-ignored",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(CHILD_CASE, name)
            .env(GRAPH_LEDGER, &ledger)
            .stdout(stdout.try_clone()?)
            .spawn()?,
    );
    let result = await_child(&mut child).and_then(|status| -> TestResult {
        if status.success() {
            Ok(())
        } else {
            Err(format!("isolated UI test {name} exited with {status}").into())
        }
    });
    drop(child);
    let cleanup = cleanup_ledger(&ledger);
    let error = match (result, cleanup) {
        (Ok(()), Ok(())) => return Ok(()),
        (Err(error), Ok(())) | (Ok(()), Err(error)) => error,
        (Err(error), Err(failed_cleanup)) => {
            format!("{error}; owned graph cleanup also failed: {failed_cleanup}").into()
        }
    };
    match stdout_tail(stdout) {
        Ok(tail) if !tail.is_empty() => Err(format!("{error}; child stdout tail: {tail:?}").into()),
        _ => Err(error),
    }
}

pub(crate) fn supervised_async<F: Future<Output = TestResult>>(
    job: impl FnOnce() -> F,
) -> TestResult {
    supervised(|| {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(job())
    })
}

pub(crate) fn register_graph(name: &str) -> TestResult {
    let Some(path) = std::env::var_os(GRAPH_LEDGER) else {
        return Ok(());
    };
    let mut file = OpenOptions::new().create(true).append(true).open(path)?;
    writeln!(file, "{name}")?;
    Ok(())
}

fn cleanup_ledger(path: &Path) -> TestResult {
    let names = match std::fs::read_to_string(path) {
        Ok(names) => names,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error.into()),
    };
    if names.len() > 65_536 || names.lines().count() > 64 {
        return Err("owned native graph ledger exceeded its bound".into());
    }
    for name in names.lines() {
        if !name.starts_with("ui_worker_")
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return Err("owned native graph ledger contains an invalid graph name".into());
        }
        delete_graph(name)?;
    }
    Ok(())
}

pub(crate) fn delete_graph(name: &str) -> TestResult {
    let endpoint = std::env::var("CMDB_VIEW_FALKOR_ENDPOINT")
        .unwrap_or_else(|_| "redis://127.0.0.1:6379".to_owned());
    let client = redis::Client::open(endpoint)?;
    let limit = Duration::from_secs(2);
    let mut connection = client.get_connection_with_timeout(limit)?;
    connection.set_read_timeout(Some(limit))?;
    connection.set_write_timeout(Some(limit))?;
    let exists: bool = redis::cmd("EXISTS").arg(name).query(&mut connection)?;
    if exists {
        redis::cmd("GRAPH.DELETE")
            .arg(name)
            .query::<redis::Value>(&mut connection)?;
    }
    Ok(())
}
