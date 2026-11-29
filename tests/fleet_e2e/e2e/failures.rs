use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; startup lock deadline and recovery"]
async fn fleet_e2e_metadata_lock_times_out_before_aws_and_preserves_a_failed_receipt() -> Result<()>
{
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Complete,
    )
    .await?;
    let result = async {
        let baseline = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(baseline.code == Some(0), "startup fault baseline failed");
        let requests = session.peer.scenario.requests()?.len();
        let before = session.snapshots().await?;
        let mut held = session.pool.begin().await?;
        sqlx::query("LOCK TABLE inventory.metadata IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *held)
            .await?;
        let fault = failed_initialization(&session, requests).await;
        let released = held.rollback().await;
        fault?;
        released?;
        let recovery = session.fixture.root.path().join("metadata-recovered");
        let (output, _) = run(&session, &recovery).await?;
        ensure!(
            output.status.code() == Some(0),
            "metadata fault recovery failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let report = artifacts::receipt(&recovery, &output).await?;
        artifacts::status(&report, "complete", 2, true, true, true)?;
        let _sweeps = assertions::settled(&session, true).await?;
        ensure!(
            session.snapshots().await? == before,
            "startup failure or unchanged recovery mutated resource contents/timestamps"
        );
        artifacts::exports(&session, &recovery, &report, Image::Original).await?;
        Ok(())
    }
    .await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; actual export budget failure"]
async fn fleet_e2e_export_budget_failure_preserves_durable_collection() -> Result<()> {
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Complete,
    )
    .await?;
    let result = async {
        let root = session.fixture.root.path();
        let directory = root.join("export-budget-failure");
        let (output, _) = run_options(&session, &directory, &["--export-max-rows", "1"]).await?;
        ensure!(
            output.status.code() == Some(1),
            "export budget exit {}; stderr={}",
            output.status,
            String::from_utf8_lossy(&output.stderr)
        );
        ensure!(
            String::from_utf8_lossy(&output.stderr).contains("export exceeded its row budget"),
            "fleet failed for a reason other than the requested row budget"
        );
        let report = artifacts::receipt(&directory, &output).await?;
        artifacts::status(&report, "failed", 2, true, true, false)?;
        artifacts::fleet_outcomes(&directory, &report, "complete", "complete").await?;
        ensure!(
            report.get("failed_phase").and_then(Value::as_str) == Some("export"),
            "export budget failure was attributed to a different phase: {report}"
        );
        ensure!(
            report
                .get("exports")
                .and_then(Value::as_array)
                .is_some_and(Vec::is_empty),
            "a budget-exceeded export was reported as published"
        );
        let mut entries = tokio::fs::read_dir(directory.join("exports")).await?;
        while let Some(entry) = entries.next_entry().await? {
            ensure!(
                entry
                    .path()
                    .extension()
                    .is_some_and(|extension| extension == "lock"),
                "failed export left artifact {}",
                entry.path().display()
            );
        }
        let _sweeps = assertions::settled(&session, true).await?;
        assertions::sql_state(&session, Image::Original).await?;
        Ok(())
    }
    .await;
    session.finish(result).await
}

async fn failed_initialization(session: &Session, requests: usize) -> Result<()> {
    let directory = session.fixture.root.path().join("metadata-locked");
    let (output, started) = run_options(
        session,
        &directory,
        &["--database-startup-timeout-ms", "100"],
    )
    .await?;
    ensure!(
        started.elapsed() < Duration::from_secs(5),
        "100ms startup deadline did not bound actual CLI exit"
    );
    ensure!(
        output.status.code() == Some(1),
        "metadata lock exit {}; stderr={}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    ensure!(
        String::from_utf8_lossy(&output.stderr)
            .contains("database initialization exceeded startup deadline"),
        "metadata fault did not exercise the initialization deadline"
    );
    let report = artifacts::receipt(&directory, &output).await?;
    ensure!(
        report.get("status").and_then(Value::as_str) == Some("failed")
            && report.get("failed_phase").and_then(Value::as_str) == Some("collection"),
        "initialization failure receipt: {report}"
    );
    for field in ["collection_complete", "sql_ready", "export_complete"] {
        ensure!(
            report.get(field) == Some(&Value::Bool(false)),
            "startup failure claimed {field}"
        );
    }
    ensure!(
        report
            .get("account_checks")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty),
        "failed startup probed inventory as ready"
    );
    ensure!(
        session.peer.scenario.requests()?.len() == requests,
        "startup failure made AWS protocol requests"
    );
    Ok(())
}
