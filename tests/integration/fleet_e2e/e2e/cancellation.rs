use super::*;

type Terminated = (assertions::Checkpoint, Instant);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB and POSIX kill; actual fleet e2e SIGTERM"]
async fn fleet_e2e_sigterm_after_committed_prefix_publishes_cancelled_receipt_and_recovers()
-> Result<()> {
    cancellation_case(1).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL; parallel account worker cancellation and recovery"]
async fn fleet_e2e_parallel_workers_sigterm_preserves_committed_cursor_and_recovers() -> Result<()>
{
    cancellation_case(4).await
}

async fn cancellation_case(workers: u16) -> Result<()> {
    let script = Script::new(Phase::Unchanged);
    let mut session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Scripted(Arc::clone(&script)),
    )
    .await?;
    if workers > 1 {
        session.fixture.configure_probe(
            1,
            &json!({
                "execution_workers":8,"active_accounts":2,
                "account_execution_workers":workers
            }),
            None,
            &json!({}),
        )?;
    }
    let expected_buckets = if workers > 1 { 0 } else { 6 };
    let result = exercise(&session, &script, expected_buckets).await;
    script.release();
    session.finish(result).await
}

async fn exercise(session: &Session, script: &Script, expected_buckets: i64) -> Result<()> {
    let baseline = session
        .fixture
        .collect(&session.peer, session.database.url())
        .await?;
    ensure!(baseline.code == Some(0), "SIGTERM fixture baseline failed");
    script.set_phase(Phase::Blocked)?;
    let directory = session.fixture.root.path().join("terminated-e2e");
    let mut command =
        session
            .fixture
            .e2e_command(&session.peer, session.database.url(), &directory);
    let started = Instant::now();
    let child = command.spawn()?;
    let pid = child.id().context("owned e2e child PID")?;
    let (output, schedule) = tokio::join!(
        fixture::collect_child(child),
        terminate_at_checkpoint(session, script, pid)
    );
    let (resolved_output, (before, signalled)) = joined(output, schedule)?;
    let elapsed = started.elapsed();
    let cancellation_elapsed = signalled.elapsed();
    ensure!(
        cancellation_elapsed < Duration::from_secs(10),
        "SIGTERM waited for the 40-second account deadline: {cancellation_elapsed:?}"
    );
    ensure!(
        resolved_output.status.code() == Some(130),
        "SIGTERM e2e exit {}; stderr={}",
        resolved_output.status,
        String::from_utf8_lossy(&resolved_output.stderr)
    );
    let report = artifacts::receipt(&directory, &resolved_output).await?;
    artifacts::status(&report, "cancelled", 2, false, false, false)?;
    ensure!(
        report
            .get("exports")
            .and_then(Value::as_array)
            .is_some_and(Vec::is_empty),
        "cancelled collection published exports as complete"
    );
    let after = assertions::checkpoint(session).await?;
    ensure!(
        after.0 == before.0
            && after.1 == before.1
            && after.2 == 0
            && after.3 > before.3
            && after.4 == 0
            && after.5 == 0,
        "SIGTERM lost or falsely completed durable continuation"
    );
    assertions::sql_state_with_buckets(session, Image::Changed, expected_buckets).await?;
    ensure!(
        assertions::missing(session).await? == Some(0),
        "SIGTERM authorized absence"
    );
    session.no_live_leases().await?;
    script.release();
    script.set_phase(Phase::Recovered)?;
    let recovery = session.fixture.root.path().join("recovered-e2e");
    let (resolved_output, _) = run(session, &recovery).await?;
    ensure!(
        resolved_output.status.code() == Some(0),
        "e2e recovery failed: {}",
        String::from_utf8_lossy(&resolved_output.stderr)
    );
    let recovered = artifacts::receipt(&recovery, &resolved_output).await?;
    artifacts::status(&recovered, "complete", 2, true, true, true)?;
    let sweeps = assertions::settled(session, true).await?;
    ensure!(
        sweeps.first() == Some(&before.0),
        "e2e recovery restarted the interrupted account sweep"
    );
    artifacts::exports(session, &recovery, &recovered, Image::Changed).await?;
    assertions::exact_resume(script)?;
    println!(
        "{}",
        json!({"proof":"actual_fleet_e2e_sigterm","fixture":true,"spawn_to_cancelled_receipt_and_exit_us":elapsed.as_micros(),"signal_to_cancelled_receipt_and_exit_us":cancellation_elapsed.as_micros(),"committed_cursor_preserved":true,"recovery_complete":true})
    );
    Ok(())
}

async fn terminate_at_checkpoint(
    session: &Session,
    script: &Script,
    pid: u32,
) -> Result<Terminated> {
    script.blocked().await?;
    assertions::sibling_completed(session).await?;
    let before = assertions::leased_prefix(session).await?;
    let signalled = Instant::now();
    send_term(pid).await?;
    Ok((before, signalled))
}

async fn send_term(pid: u32) -> Result<()> {
    let mut command = tokio::process::Command::new("kill");
    command
        .arg("-TERM")
        .arg(pid.to_string())
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .kill_on_drop(true);
    let mut signal = command
        .spawn()
        .context("launching POSIX kill for the owned child")?;
    match tokio::time::timeout(Duration::from_secs(5), signal.wait()).await {
        Ok(status) => {
            ensure!(
                status?.success(),
                "SIGTERM delivery failed for the owned child"
            );
            Ok(())
        }
        Err(error) => {
            signal.kill().await?;
            Err(error.into())
        }
    }
}

fn joined(output: Result<Output>, checkpoint: Result<Terminated>) -> Result<(Output, Terminated)> {
    match (output, checkpoint) {
        (Ok(resolved_output), Ok(resolved_checkpoint)) => {
            Ok((resolved_output, resolved_checkpoint))
        }
        (Err(failed_output), Err(schedule)) => {
            Err(failed_output.context(format!("cancellation schedule also failed: {schedule:#}")))
        }
        (Err(error), Ok(_)) | (Ok(_), Err(error)) => Err(error),
    }
}
