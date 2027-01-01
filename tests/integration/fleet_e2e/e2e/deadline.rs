use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL; independently observed parallel account deadline"]
async fn fleet_parallel_worker_deadline_releases_claims_and_preserves_resume_cursor() -> Result<()>
{
    let script = Script::new(Phase::Unchanged);
    let mut session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Scripted(Arc::clone(&script)),
    )
    .await?;
    let result = exercise(&mut session, &script).await;
    script.release();
    session.finish(result).await
}

async fn exercise(session: &mut Session, script: &Script) -> Result<()> {
    parallel_budget(session, 40)?;
    let baseline = session
        .fixture
        .collect(&session.peer, session.database.url())
        .await?;
    ensure!(baseline.code == Some(0), "deadline baseline failed");
    parallel_budget(session, 4)?;
    script.set_phase(Phase::Blocked)?;
    let directory = session.fixture.root.path().join("deadline-partial-e2e");
    let (collected, checkpoint) = tokio::join!(run(session, &directory), async {
        script.blocked().await?;
        assertions::leased_prefix(session).await
    });
    let before = checkpoint?;
    let (output, _) = collected?;
    ensure!(
        output.status.code() == Some(2),
        "deadline must make e2e report incomplete"
    );
    let report = artifacts::receipt(&directory, &output).await?;
    artifacts::status(&report, "partial", 2, false, true, true)?;
    artifacts::fleet_outcomes(&directory, &report, "timed_out", "complete")
        .await
        .with_context(|| {
            let history = script.history().unwrap_or_default();
            let tail = history.iter().rev().take(8).collect::<Vec<_>>();
            format!(
                "deadline account outcome mismatch: receipt={report}; stderr={}; script_tail={tail:?}",
                String::from_utf8_lossy(&output.stderr)
            )
        })?;
    ensure!(
        fixture::number(&report, "/phases/durable_collection_elapsed_ms")? < 8_000,
        "parallel deadline failed to cancel blocked work promptly"
    );
    assertions::sql_state_with_buckets(session, Image::Changed, 0).await?;
    artifacts::exports(session, &directory, &report, Image::Changed).await?;
    let resolved_checkpoint = assertions::checkpoint(session).await?;
    ensure!(
        resolved_checkpoint.0 == before.0
            && resolved_checkpoint.1 == before.1
            && resolved_checkpoint.2 == 0
            && resolved_checkpoint.3 > before.3
            && resolved_checkpoint.4 == 0
            && resolved_checkpoint.5 == 0,
        "deadline lost or falsely completed durable cursor"
    );
    ensure!(
        assertions::missing(session).await? == Some(0),
        "deadline authorized absence"
    );
    session.no_live_leases().await?;
    script.release();
    script.set_phase(Phase::Recovered)?;
    parallel_budget(session, 40)?;
    let next_directory = session.fixture.root.path().join("deadline-recovered-e2e");
    let (resolved_output, _) = run(session, &next_directory).await?;
    ensure!(
        resolved_output.status.code() == Some(0),
        "deadline recovery failed: {}",
        String::from_utf8_lossy(&resolved_output.stderr)
    );
    let resolved_report = artifacts::receipt(&next_directory, &resolved_output).await?;
    artifacts::status(&resolved_report, "complete", 2, true, true, true)?;
    let sweeps = assertions::settled(session, true).await?;
    ensure!(
        sweeps.first() == Some(&resolved_checkpoint.0),
        "deadline recovery restarted interrupted sweep"
    );
    assertions::exact_resume(script)?;
    artifacts::exports(session, &next_directory, &resolved_report, Image::Changed).await?;
    Ok(())
}

fn parallel_budget(session: &mut Session, timeout_seconds: u32) -> Result<()> {
    session.fixture.configure_probe(
        1,
        &json!({
            "execution_workers":8,"active_accounts":2,
            "account_execution_workers":4,"account_timeout_seconds":timeout_seconds
        }),
        None,
        &json!({}),
    )?;
    Ok(())
}
