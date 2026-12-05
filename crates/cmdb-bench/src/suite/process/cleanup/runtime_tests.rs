use super::{SuiteResult, connect, databases, owns};
use crate::suite::{check, process::ChildOutcome};
use inventory_harness::{HarnessError, postgres::TestDatabase};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, ConnectOptions, Connection, PgConnection, postgres::PgConnectOptions};
use std::{
    future::{pending, ready},
    path::Path,
    process::Stdio,
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::{io::AsyncWriteExt, process::Child};
use tokio_util::sync::CancellationToken;

const CHILD_ENV: &str = "INVENTORY_BENCH_CREATION_GAP_TEST_CHILD";
const GAP_TEST: &str = "suite::process::cleanup::runtime_tests::killed_between_create_and_confirmation_reports_retained_database";

#[derive(Serialize, Deserialize)]
struct Receipt {
    owned: String,
    pending: String,
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn killed_between_create_and_confirmation_reports_retained_database() -> SuiteResult {
    if let Some(root) = std::env::var_os(CHILD_ENV) {
        return gap_child(Path::new(&root)).await;
    }
    let root = tempfile::tempdir()?;
    let result = gap_parent(root.path()).await;
    if result.is_err() {
        eprintln!("creation-gap test diagnostics: {}", root.keep().display());
    }
    result
}

async fn gap_child(root: &Path) -> SuiteResult {
    let admin = inventory_harness::postgres::admin_url()?;
    let database = TestDatabase::create_registered(
        &admin,
        |name| append(root, "pending", name),
        |name| append(root, "owned", name),
    )
    .await?;
    let owned = database.name().to_owned();
    database.keep();
    let database = TestDatabase::create_registered(
        &admin,
        |name| append(root, "pending", name),
        |name| async move {
            // This independent receipt is a test oracle, deliberately not the
            // production ownership confirmation. The parent kills us only
            // after observing that CREATE succeeded and this callback parked.
            let receipt = serde_json::to_vec(&Receipt {
                owned,
                pending: name,
            })
            .map_err(|error| HarnessError::invalid(error.to_string()))?;
            let mut file = tokio::fs::OpenOptions::new()
                .create_new(true)
                .write(true)
                .open(root.join("created.tmp"))
                .await?;
            file.write_all(&receipt).await?;
            file.sync_all().await?;
            tokio::fs::rename(root.join("created.tmp"), root.join("created.json")).await?;
            pending::<Result<(), HarnessError>>().await
        },
    )
    .await?;
    database.finish().await?;
    Err("creation-gap child unexpectedly completed confirmation".into())
}

async fn append(root: &Path, state: &str, name: String) -> Result<(), HarnessError> {
    let mut file = tokio::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(root.join("db-names"))
        .await?;
    file.write_all(format!("{state}\t{name}\n").as_bytes())
        .await?;
    file.sync_all().await?;
    Ok(())
}

async fn gap_parent(root: &Path) -> SuiteResult {
    let admin = inventory_harness::postgres::admin_url()?;
    let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut child = tokio::process::Command::new(std::env::current_exe()?)
        .args(["--exact", GAP_TEST, "--ignored", "--test-threads=1"])
        .env(CHILD_ENV, root)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::inherit())
        .kill_on_drop(true)
        .spawn()?;
    let pid = child.id().ok_or("creation-gap child PID missing")?;
    let receipt = await_receipt(root, &mut child).await;
    // This is the production deadline/kill/reap path. The callback never
    // advances, so the timeout location is deterministic rather than a race.
    let stopped = crate::suite::process::wait(&mut child, 1, &CancellationToken::new()).await;
    // Preserve the production rule: no database cleanup without confirmed exit.
    let outcome = stopped?;
    let cleaned = databases(&admin, root, pid, started).await;
    let receipt = receipt?;
    check(
        owns(&receipt.owned, pid, started) && owns(&receipt.pending, pid, started),
        "creation receipt does not belong to this child",
    )?;
    let mut connection = connect(&admin).await?;
    let verified = verify_gap(&mut connection, &receipt, outcome, cleaned).await;
    // Only the independent successful-CREATE receipt gives this test authority
    // to remove the deliberately retained pending fixture after its assertion.
    let removed = remove_receipt(&mut connection, &receipt).await;
    let closed = connection.close().await;
    verified?;
    removed?;
    closed?;
    Ok(())
}

async fn await_receipt(root: &Path, child: &mut Child) -> SuiteResult<Receipt> {
    for _ in 0..300 {
        if root.join("created.json").is_file() {
            return crate::suite::report::read_json(&root.join("created.json"));
        }
        if let Some(status) = child.try_wait()? {
            return Err(format!("creation-gap child exited before its receipt: {status}").into());
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    Err("creation-gap child did not reach confirmation within 30 seconds".into())
}

async fn verify_gap(
    connection: &mut PgConnection,
    receipt: &Receipt,
    outcome: ChildOutcome,
    cleaned: SuiteResult,
) -> SuiteResult {
    check(
        matches!(outcome, ChildOutcome::TimedOut),
        "child did not time out at confirmation",
    )?;
    let error = cleaned
        .err()
        .ok_or("pending existing database was silently considered cleaned")?;
    check(
        error.to_string().contains(&receipt.pending)
            && error.to_string().contains("cleanup incomplete"),
        "cleanup did not identify its retained pending database",
    )?;
    check(
        !exists(connection, &receipt.owned).await?,
        "confirmed owned database survived cleanup",
    )?;
    check(
        exists(connection, &receipt.pending).await?,
        "unconfirmed database was destructively dropped",
    )?;
    let application = inventory_harness::postgres::creation_application_name(&receipt.pending)?;
    let sessions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_catalog.pg_stat_activity WHERE application_name=$1",
    )
    .bind(application)
    .fetch_one(connection)
    .await?;
    check(sessions == 0, "pending creator session survived cleanup")
}

async fn remove_receipt(connection: &mut PgConnection, receipt: &Receipt) -> SuiteResult {
    for name in [&receipt.owned, &receipt.pending] {
        sqlx::query(AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS \"{name}\" WITH (FORCE)"
        )))
        .execute(&mut *connection)
        .await?;
    }
    Ok(())
}

async fn exists(connection: &mut PgConnection, name: &str) -> SuiteResult<bool> {
    Ok(
        sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM pg_catalog.pg_database WHERE datname=$1)")
            .bind(name)
            .fetch_one(connection)
            .await?,
    )
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn confirmation_failure_finishes_database_removal_before_returning() -> SuiteResult {
    let admin = inventory_harness::postgres::admin_url()?;
    let mut created = None;
    let result = TestDatabase::create_registered(
        &admin,
        |_| ready(Ok(())),
        |name| {
            created = Some(name);
            ready(Err(HarnessError::invalid("injected confirmation failure")))
        },
    )
    .await;
    let error = match result {
        Ok(database) => {
            database.finish().await?;
            return Err("confirmation failure was accepted".into());
        }
        Err(error) => error,
    };
    let name = created.ok_or("CREATE never reached the confirmation callback")?;
    let mut connection = connect(&admin).await?;
    let remaining = exists(&mut connection, &name).await;
    // The callback itself proves this fixture was created by this test.
    let removed = remove_receipt(
        &mut connection,
        &Receipt {
            owned: name.clone(),
            pending: name,
        },
    )
    .await;
    let closed = connection.close().await;
    check(
        error.to_string().contains("injected confirmation failure"),
        "confirmation error was lost",
    )?;
    check(
        !remaining?,
        "confirmation failure returned before owned database removal",
    )?;
    removed?;
    closed?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn pending_without_database_stops_only_its_exact_creation_session() -> SuiteResult {
    let admin = inventory_harness::postgres::admin_url()?;
    let root = tempfile::tempdir()?;
    let started = SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs();
    let mut registered = None;
    let result = TestDatabase::create_registered(
        &admin,
        |name| {
            registered = Some(name);
            ready(Err(HarnessError::invalid("stop before CREATE")))
        },
        |_| ready(Ok(())),
    )
    .await;
    check(result.is_err(), "registration failure started creation")?;
    let name = registered.ok_or("registration callback was not reached")?;
    append(root.path(), "pending", name.clone()).await?;
    let application = inventory_harness::postgres::creation_application_name(&name)?;
    let options = admin
        .parse::<PgConnectOptions>()?
        .disable_statement_logging()
        .application_name(&application);
    let creator = tokio::time::timeout(Duration::from_secs(15), options.connect()).await??;
    let mut unrelated = connect(&admin).await?;
    let cleaned = databases(&admin, root.path(), std::process::id(), started).await;
    let sessions: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM pg_catalog.pg_stat_activity WHERE application_name=$1",
    )
    .bind(application)
    .fetch_one(&mut unrelated)
    .await?;
    drop(creator);
    let closed = unrelated.close().await;
    cleaned?;
    closed?;
    check(sessions == 0, "pending creation backend was not terminated")
}
