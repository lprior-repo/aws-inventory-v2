use super::*;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL; actual parallel account coordinator heartbeat"]
async fn fleet_parallel_workers_renew_coordinator_while_waiting_for_a_page() -> Result<()> {
    let script = Script::new(Phase::Unchanged);
    let mut session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Scripted(Arc::clone(&script)),
    )
    .await?;
    session.fixture.configure_probe(
        1,
        &json!({
            "execution_workers":8,"active_accounts":2,"calls_per_account":8,
            "account_execution_workers":4,"lease_seconds":30,
            "initial_rps":100,"max_rps_milli":100000
        }),
        None,
        &json!({}),
    )?;
    let result = exercise(&session, &script).await;
    script.release();
    session.finish(result).await
}

async fn exercise(session: &Session, script: &Script) -> Result<()> {
    let baseline = session
        .fixture
        .collect(&session.peer, session.database.url())
        .await?;
    ensure!(baseline.code == Some(0), "heartbeat baseline failed");
    script.set_phase(Phase::Blocked)?;
    let (collected, observed) = tokio::join!(
        session
            .fixture
            .collect(&session.peer, session.database.url()),
        observe(session, script)
    );
    let (initial, renewed) = observed?;
    let collected = collected?;
    ensure!(
        collected.code == Some(0),
        "renewed account failed to complete: {}",
        collected.report
    );
    ensure!(
        fixture::outcome(&collected.report, FIRST)? == "complete"
            && fixture::outcome(&collected.report, SECOND)? == "complete",
        "coordinator renewal damaged account outcomes"
    );
    session.no_live_leases().await?;
    assertions::sql_state(session, Image::Changed).await?;
    println!(
        "{}",
        json!({"proof":"parallel_account_live_coordinator_renewal", "initial_lease_until_ms":initial,"renewed_lease_until_ms":renewed,"complete_after_release":true})
    );
    Ok(())
}

async fn observe(session: &Session, script: &Script) -> Result<(i64, i64)> {
    let result = tokio::time::timeout(Duration::from_secs(25), async {
        script.blocked().await?;
        assertions::sibling_completed(session).await?;
        let initial = lease(session).await?;
        ensure!(initial > 0, "blocked account has no coordinator lease");
        Ok((initial, renewal(session, initial).await?))
    })
    .await;
    // Releasing this fault gate closes its response connection. Allow the
    // collector's retry of the same cursor to receive a valid response.
    let recovered = script.set_phase(Phase::Recovered);
    // Release on either outcome, then let join! collect and reap the CLI.
    script.release();
    recovered?;
    result.context("coordinator heartbeat observation deadline")?
}

async fn renewal(session: &Session, initial: i64) -> Result<i64> {
    tokio::time::timeout(Duration::from_secs(18), async {
        loop {
            let current = lease(session).await?;
            if current > initial {
                return Ok(current);
            }
            ensure!(current > 0, "coordinator released before its work settled");
            tokio::time::sleep(Duration::from_millis(25)).await;
        }
    })
    .await
    .context("parallel account heartbeat did not advance its persisted lease")?
}

async fn lease(session: &Session) -> Result<i64> {
    Ok(
        sqlx::query_scalar("SELECT lease_until FROM inventory.fleet_accounts WHERE account=$1")
            .bind(FIRST)
            .fetch_one(&session.pool)
            .await?,
    )
}
