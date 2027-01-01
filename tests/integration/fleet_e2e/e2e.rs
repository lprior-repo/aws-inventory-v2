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
async fn fleet_e2e_fresh_reader_observes_new_completed_generation() -> Result<()> {
    let script = Script::new(Phase::Unchanged);
    let mut session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Scripted(Arc::clone(&script)),
    )
    .await?;
    let result = async {
        session.fixture.configure_probe(
            1,
            &json!({"execution_workers":1,"active_accounts":1,"account_execution_workers":1}),
            None,
            &json!({}),
        )?;
        let baseline = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(baseline.code == Some(0), "fresh-reader baseline failed");
        let previous = assertions::settled(&session, true).await?;
        let resolved_previous = previous.first().context("missing baseline FIRST sweep")?;
        let original = "t3.micro";
        fresh_reader_generation(&session, resolved_previous, original).await?;

        script.set_phase(Phase::Recovered)?;
        let directory = session.fixture.root.path().join("fresh-reader-e2e");
        let (output, started) = run_options(&session, &directory, &["--skip-export"]).await?;
        let process_elapsed = started.elapsed();
        ensure!(
            output.status.code() == Some(0),
            "fresh-reader e2e failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        let current = assertions::settled(&session, true).await?;
        let resolved_current = current.first().context("missing current FIRST sweep")?;
        ensure!(
            resolved_current != resolved_previous,
            "refresh reused the baseline sweep"
        );
        let changed = "t3.small";
        ensure!(changed != original, "fixture sentinel did not change");
        fresh_reader_generation(&session, resolved_current, changed).await?;
        let verified_elapsed = started.elapsed();

        let report = artifacts::receipt(&directory, &output).await?;
        artifacts::status(&report, "complete", 2, true, true, false)?;
        artifacts::fleet_outcomes(&directory, &report, "complete", "complete").await?;
        artifacts::timings(&report, process_elapsed)?;
        println!(
            "{}",
            json!({
                "proof": "fresh_reader_completed_generation",
                "spawn_to_sql_verified_us": verified_elapsed.as_micros(),
            })
        );
        Ok(())
    }
    .await;
    session.finish(result).await
}

async fn fresh_reader_generation(
    session: &Session,
    expected_sweep: &str,
    expected_value: &str,
) -> Result<()> {
    use inventory_core::{
        inventory::{AccountId, Kind, Region, ResourceId, ResourceKey},
        record::{MapRef, ValueRef},
    };
    use inventory_read::{QuerySpec, Reader, ReaderOptions};
    use sqlx::Connection;
    use tokio_util::sync::CancellationToken;

    let url = session.database.url();
    let mut observer = sqlx::PgConnection::connect(url).await?;
    let completed: String = sqlx::query_scalar(
        "SELECT sweep_id FROM inventory.sweeps WHERE account=$1 AND completed=1 \
         ORDER BY ended_at DESC,sweep_id DESC LIMIT 1",
    )
    .bind(FIRST)
    .fetch_one(&mut observer)
    .await?;
    ensure!(
        completed == expected_sweep,
        "unexpected completed FIRST sweep"
    );

    let kind = crate::fleet_e2e::catalog::KIND;
    let key = ResourceKey {
        account: AccountId::parse(FIRST)?,
        region: Region::parse(super::REGION)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(super::lifecycle::CHANGED_INSTANCE_ID)?,
    };
    let observed: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM inventory.resource_scopes
         WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4 AND observed_sweep=$5)",
    )
    .bind(key.account.as_str())
    .bind(key.region.as_str())
    .bind(key.kind.as_str())
    .bind(key.id.as_str())
    .bind(expected_sweep)
    .fetch_one(&mut observer)
    .await?;
    ensure!(observed, "sentinel was not observed in the completed sweep");

    let reader = Reader::open(url, ReaderOptions::default()).await?;
    let query = reader.prepare(QuerySpec {
        account: Some(FIRST.to_owned()),
        ..QuerySpec::default()
    })?;
    let detail = reader
        .detail(&query, &key, 65_536, &CancellationToken::new())
        .await?
        .context("fresh reader did not find the sentinel")?;
    ensure!(detail.key == key, "fresh reader returned a different key");
    let record = MapRef::from_bytes(detail.record.as_bytes())?;
    let id = crate::fleet_e2e::catalog::field("InstanceId")?;
    let value = crate::fleet_e2e::catalog::field("InstanceType")?;
    ensure!(
        matches!(record.get_field(id)?, Some(ValueRef::Text(found)) if found == key.id.as_str()),
        "fresh reader returned a different record identity"
    );
    ensure!(
        matches!(record.get_field(value)?, Some(ValueRef::Text(found)) if found == expected_value),
        "fresh reader returned the wrong revision"
    );
    Ok(())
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
            !directory.join("e2e.cbor").exists(),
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
