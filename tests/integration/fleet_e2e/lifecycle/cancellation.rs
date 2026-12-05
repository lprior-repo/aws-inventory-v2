use super::*;

use assertions::{Checkpoint, checkpoint, sibling_completed};

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; controlled actual warm CLI cancellation"]
async fn cancelled_warm_job_preserves_committed_cursor_and_recovers_in_the_same_daemon()
-> Result<()> {
    let script = Script::new(Phase::Unchanged);
    let mut session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Scripted(Arc::clone(&script)),
    )
    .await?;
    let result = async {
        session.fixture.configure_probe(1, &json!({}), None, &json!({}))?;
        let worker = Worker::launch(&session).await?;
        let exercised = tokio::time::timeout(DEADLINE, exercise(&session, &worker, &script)).await;
        let exercised = match exercised { Ok(result) => result, Err(error) => Err(error.into()) };
        script.release();
        let (evidence, summary) = worker.finish(exercised).await?;
        ensure!(number(&summary, "/jobs_complete")? == 2 && number(&summary, "/jobs_cancelled")? == 1, "cancellation summary: {summary}");
        no_owner(&session).await?;
        println!("{}", json!({
            "proof":"actual_cli_warm_cancel_and_resume", "environment":"local TLS AWS protocol fixture with real PostgreSQL; not live AWS",
            "schedule":"continuation request gated after durable first page; sibling completed; cancellation published; gate closed; same daemon resumed exact persisted cursor",
            "evidence":evidence,"summary":summary
        }));
        Ok(())
    }.await;
    session.finish(result).await
}

async fn exercise(session: &Session, worker: &Worker, script: &Script) -> Result<Value> {
    let baseline = worker
        .run("cancellation_baseline", session.fixture.root.path())
        .await?;
    check_job(&baseline, JobState::Complete, 12, 12)
        .with_context(|| format!("cancellation baseline report: {}", baseline.report))?;
    let _sweeps = assertions::settled(session, true).await?;
    script.set_phase(Phase::Blocked)?;
    session.fixture.remove_cold_inputs()?;
    let submitted = worker.submit("cancel_committed_prefix").await?;
    script.blocked().await?;
    sibling_completed(session).await?;
    let before = checkpoint(session).await?;
    ensure!(
        before.1.is_some() && before.2 == 1 && before.4 > 0 && before.5 == 0,
        "continuation gate did not follow a durable leased prefix"
    );
    assertions::sql_state_with_buckets(session, Image::Changed, 0).await?;
    ensure!(
        assertions::missing(session).await? == Some(0),
        "in-flight prefix already authorized absence"
    );
    worker.cancel_job(&submitted.job.id).await?;
    let cancelled = worker.wait(submitted, session.fixture.root.path()).await?;
    verify_cancelled(session, &cancelled, &before).await?;
    script.release();
    script.set_phase(Phase::Recovered)?;
    let recovered = worker
        .run(Phase::Recovered.label(), session.fixture.root.path())
        .await?;
    check_job(&recovered, JobState::Complete, 12, 0)
        .with_context(|| format!("cancellation recovery report: {}", recovered.report))?;
    let sweeps = assertions::settled(session, true).await?;
    ensure!(
        sweeps.first() == Some(&before.0),
        "recovery discarded the interrupted account sweep"
    );
    assertions::sql_state_with_buckets(session, Image::Changed, 0).await?;
    ensure!(
        assertions::missing(session).await? == Some(0),
        "recovered present resource gained an absence miss"
    );
    let ready = recovered.started.elapsed();
    assertions::native_exports(session, Image::Changed, "recovered").await?;
    assertions::exact_resume(script)?;
    Ok(json!({
        "cancelled_job":cancelled.job.id,"cancelled_prefix_preserved":true,
        "resumed_sweep":before.0,"resume":timing(&recovered,"recovered",ready,Some(recovered.started.elapsed()))
    }))
}

async fn verify_cancelled(session: &Session, job: &Completed, before: &Checkpoint) -> Result<()> {
    ensure!(
        job.job.state == JobState::Cancelled && job.job.cancellation_requested,
        "active cancellation was not durable: {:?}",
        job.job
    );
    ensure!(
        job.report.pointer("/fleet/complete") == Some(&Value::Bool(false)),
        "cancelled fleet claimed complete"
    );
    ensure!(
        number(
            &job.report,
            "/writer_cumulative_after/payload_bytes_reserved"
        )? == 0,
        "cancelled report preceded writer settlement"
    );
    let after = checkpoint(session).await?;
    ensure!(
        after.0 == before.0 && after.1 == before.1,
        "cancellation lost the durable cursor or sweep identity"
    );
    ensure!(
        after.2 == 0 && after.3 > before.3 && after.4 == 0 && after.5 == 0,
        "cancellation did not release and fence unfinished work: before={before:?} after={after:?} report={}",
        job.report
    );
    ensure!(
        assertions::missing(session).await? == Some(0),
        "cancelled scan authorized absence"
    );
    let completed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.scope_outcomes WHERE sweep_id=$1 AND outcome='complete'",
    )
    .bind(&before.0)
    .fetch_one(&session.pool)
    .await?;
    ensure!(
        completed == 0,
        "cancelled continuation acquired complete authority: completed={completed} sweep={} report={}",
        before.0,
        job.report
    );
    session.no_live_leases().await
}
