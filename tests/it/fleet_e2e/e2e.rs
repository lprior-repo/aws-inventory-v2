#[path = "e2e/artifacts.rs"]
mod artifacts;
#[path = "e2e/cancellation.rs"]
mod cancellation;
#[path = "e2e/deadline.rs"]
mod deadline;
#[path = "e2e/failures.rs"]
mod failures;
#[path = "e2e/renewal.rs"]
mod renewal;

use std::{
    path::Path,
    process::Output,
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use serde_json::{Value, json};

use crate::fleet_e2e::{
    FIRST, SECOND, fixture,
    lifecycle::assertions::{self, Image},
    peer::{Behavior, Phase, Script},
    state::Session,
};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; actual fleet e2e CLI"]
async fn fleet_e2e_command_publishes_verified_account_exports_after_durable_completion()
-> Result<()> {
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Complete,
    )
    .await?;
    let result = async {
        let directory = session.fixture.root.path().join("complete-e2e");
        let (output, started) = run(&session, &directory).await?;
        let elapsed = started.elapsed();
        ensure!(output.status.code() == Some(0), "complete e2e failed: {}", String::from_utf8_lossy(&output.stderr));
        let report = artifacts::receipt(&directory, &output).await?;
        artifacts::status(&report, "complete", 2, true, true, true)?;
        artifacts::fleet_outcomes(&directory, &report, "complete", "complete").await?;
        let _sweeps = assertions::settled(&session, true).await?;
        assertions::sql_state(&session, Image::Original).await?;
        artifacts::exports(&session, &directory, &report, Image::Original).await?;
        artifacts::timings(&report, elapsed)?;
        println!("{}", json!({"proof":"actual_fleet_e2e_command","environment":"local TLS AWS protocol fixture and real PostgreSQL; not live AWS", "spawn_to_receipt_and_process_exit_us":elapsed.as_micros(), "spawn_to_independently_verified_sql_and_export_us":started.elapsed().as_micros(), "report":report}));
        Ok(())
    }.await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; actual fleet e2e CLI"]
async fn fleet_e2e_uses_cached_aws_login_without_static_credentials() -> Result<()> {
    let session = Session::new(&[FIRST.to_owned()], 2, 2, Behavior::Complete).await?;
    let result = async {
        session.fixture.use_cached_login(FIRST)?;
        let directory = session.fixture.root.path().join("login-e2e");
        let (output, _) = run(&session, &directory).await?;
        ensure!(
            output.status.success(),
            "AWS Login fleet failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = artifacts::receipt(&directory, &output).await?;
        artifacts::status(&report, "complete", 1, true, true, true)?;
        ensure!(session.rows(FIRST).await? == 4, "AWS Login rows missing");
        Ok(())
    }
    .await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; partial fleet e2e receipt"]
async fn fleet_e2e_partial_receipt_exports_preserved_state_without_claiming_complete_collection()
-> Result<()> {
    let script = Script::new(Phase::Unchanged);
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Scripted(Arc::clone(&script)),
    )
    .await?;
    let result = async {
        let baseline = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(baseline.code == Some(0), "partial fixture baseline failed");
        script.set_phase(Phase::DeniedMissing)?;
        let directory = session.fixture.root.path().join("partial-e2e");
        let (output, started) = run(&session, &directory).await?;
        let elapsed = started.elapsed();
        ensure!(
            output.status.code() == Some(2),
            "partial e2e exit: {}; {}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        let report = artifacts::receipt(&directory, &output).await?;
        artifacts::status(&report, "partial", 2, false, true, true)?;
        artifacts::fleet_outcomes(&directory, &report, "partial", "complete").await?;
        let _sweeps = assertions::settled(&session, false).await?;
        assertions::sql_state(&session, Image::Changed).await?;
        ensure!(
            assertions::missing(&session).await? == Some(0),
            "partial e2e scan advanced absence"
        );
        artifacts::exports(&session, &directory, &report, Image::Changed).await?;
        artifacts::timings(&report, elapsed)?;
        Ok(())
    }
    .await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; e2e preflight ordering"]
async fn fleet_e2e_existing_output_is_rejected_before_aws_requests_or_inventory_schema()
-> Result<()> {
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Complete,
    )
    .await?;
    let result = async {
        let directory = session.fixture.root.path().join("already-present");
        tokio::fs::create_dir(&directory).await?;
        let marker = directory.join("keep.txt");
        tokio::fs::write(&marker, b"existing output belongs to the caller").await?;
        let (output, _) = run(&session, &directory).await?;
        ensure!(
            !output.status.success(),
            "existing e2e destination was accepted"
        );
        ensure!(
            session.peer.scenario.requests()?.is_empty(),
            "AWS protocol requests preceded output preflight"
        );
        let exists: bool =
            sqlx::query_scalar("SELECT to_regclass('inventory.resources') IS NOT NULL")
                .fetch_one(&session.pool)
                .await?;
        ensure!(
            !exists,
            "inventory schema was created before destination rejection"
        );
        ensure!(
            tokio::fs::read(marker).await? == b"existing output belongs to the caller",
            "existing artifact changed"
        );
        ensure!(
            !directory.join("e2e.json").exists(),
            "rejected destination acquired a success receipt"
        );
        Ok(())
    }
    .await;
    session.finish(result).await
}

async fn run(session: &Session, directory: &Path) -> Result<(Output, Instant)> {
    run_options(session, directory, &[]).await
}

async fn run_options(
    session: &Session,
    directory: &Path,
    args: &[&str],
) -> Result<(Output, Instant)> {
    let mut command = session
        .fixture
        .e2e_command(&session.peer, session.database.url(), directory);
    command.args(args);
    let started = Instant::now();
    let output = fixture::collect_child(command.spawn()?).await?;
    Ok((output, started))
}
