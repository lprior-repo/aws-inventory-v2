#[path = "lifecycle/assertions.rs"]
pub(crate) mod assertions;
#[path = "lifecycle/cancellation.rs"]
mod cancellation;

use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result, ensure};
use inventory_control::JobState;
use serde_json::{Value, json};

use crate::fleet_e2e::{
    DEADLINE, FIRST, SECOND,
    fixture::number,
    peer::{Behavior, Phase, Script},
    state::{Session, Snapshot},
    worker::{Completed, Worker},
};
use assertions::Image;
pub(super) const CHANGED_INSTANCE_ID: &str = "i-00000000";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; actual CLI with local TLS AWS protocol fixture"]
async fn warm_lifecycle_retries_changes_and_deletes_only_after_two_complete_scans() -> Result<()> {
    warm_lifecycle(false).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; actual CLI with local TLS AWS protocol fixture"]
async fn multiplexed_worker_completes_durable_warm_lifecycle() -> Result<()> {
    warm_lifecycle(true).await
}

async fn warm_lifecycle(multiplexed: bool) -> Result<()> {
    let script = Script::new(Phase::InitialRetry);
    let session = Session::new(
        &[FIRST.to_owned(), SECOND.to_owned()],
        2,
        3,
        Behavior::Scripted(Arc::clone(&script)),
    )
    .await?;
    let result = async {
        if multiplexed {
            session.fixture.multiplex_pages()?;
        }
        session.fixture.request_every_region()?;
        let worker = Worker::launch(&session).await?;
        let exercised = tokio::time::timeout(DEADLINE, exercise(&session, &worker, &script)).await;
        let inner_exercised = match exercised { Ok(result) => result, Err(error) => Err(error.into()) };
        let (evidence, summary) = worker.finish(inner_exercised).await?;
        ensure!(number(&summary, "/jobs_complete")? == 4 && number(&summary, "/jobs_partial")? == 1, "lifecycle job summary: {summary}");
        no_owner(&session).await?;
        println!("{}", json!({
            "proof":"actual_cli_warm_lifecycle", "environment":"local TLS AWS protocol fixture with real PostgreSQL; not live AWS or target-host throughput",
            "cold_boundary":"immediately before daemon process spawn through terminal report plus exact durable SQL verification",
            "warm_boundary":"immediately before authenticated job submission through terminal report plus exact durable SQL verification",
            "export_boundary":"subsequent actual native-reader CLI pagination and checked snapshot record export",
            "control_poll_interval_ms":10, "accounts":2, "pages_per_account":2,
            "phases":evidence, "summary":summary
        }));
        Ok(())
    }.await;
    session.finish(result).await
}

async fn exercise(session: &Session, worker: &Worker, script: &Script) -> Result<Vec<Value>> {
    let mut evidence = Vec::new();
    let first = worker
        .run(Phase::InitialRetry.label(), session.fixture.root.path())
        .await?;
    check_job(&first, JobState::Complete, 24, 24)?;
    ensure!(
        number(&first.report, "/fleet/totals/api_retries")? == 2,
        "fixture retries missing from report"
    );
    ensure!(
        number(&first.report, "/fleet/totals/api_throttles")? == 1,
        "fixture throttle missing from report"
    );
    let _sweeps = assertions::settled(session, true).await?;
    assertions::sql_state(session, Image::Original).await?;
    let cold_ready = worker.started.elapsed();
    assertions::native_exports(session, Image::Original, "cold").await?;
    evidence.push(timing(
        &first,
        "initial_retry",
        cold_ready,
        Some(worker.started.elapsed()),
    ));
    exact_listing_requests(script, Phase::InitialRetry)?;
    let before = session.snapshots().await?;
    session.fixture.remove_cold_inputs()?;
    unchanged(session, worker, script, &before, &mut evidence).await?;
    changed_and_denied(session, worker, script, &before, &mut evidence).await?;
    final_absence(session, worker, script, &mut evidence).await?;
    Ok(evidence)
}

async fn unchanged(
    session: &Session,
    worker: &Worker,
    script: &Script,
    before: &[Snapshot],
    evidence: &mut Vec<Value>,
) -> Result<()> {
    script.set_phase(Phase::Unchanged)?;
    let job = worker
        .run(Phase::Unchanged.label(), session.fixture.root.path())
        .await?;
    check_job(&job, JobState::Complete, 24, 0)?;
    exact_listing_requests(script, Phase::Unchanged)?;
    let _sweeps = assertions::settled(session, true).await?;
    assertions::sql_state(session, Image::Original).await?;
    let ready = job.started.elapsed();
    ensure!(
        session.snapshots().await? == before,
        "unchanged warm scan mutated native hash or timestamps"
    );
    assertions::native_exports(session, Image::Original, "unchanged").await?;
    evidence.push(timing(
        &job,
        "unchanged",
        ready,
        Some(job.started.elapsed()),
    ));
    Ok(())
}

async fn changed_and_denied(
    session: &Session,
    worker: &Worker,
    script: &Script,
    before: &[Snapshot],
    evidence: &mut Vec<Value>,
) -> Result<()> {
    script.set_phase(Phase::ChangedMissing)?;
    let changed = worker
        .run(Phase::ChangedMissing.label(), session.fixture.root.path())
        .await?;
    check_job(&changed, JobState::Complete, 23, 1)?;
    let _sweeps = assertions::settled(session, true).await?;
    assertions::sql_state(session, Image::Changed).await?;
    ensure!(
        assertions::missing(session).await? == Some(1),
        "first completed absence did not retain exactly one miss"
    );
    one_change(before, &session.snapshots().await?)?;
    evidence.push(timing(
        &changed,
        "changed_missing",
        changed.started.elapsed(),
        None,
    ));
    script.set_phase(Phase::DeniedMissing)?;
    let denied = worker
        .run(Phase::DeniedMissing.label(), session.fixture.root.path())
        .await?;
    check_job(&denied, JobState::Partial, 21, 0)?;
    let _completed_sweeps = assertions::settled(session, false).await?;
    assertions::sql_state(session, Image::Changed).await?;
    ensure!(
        assertions::missing(session).await? == Some(1),
        "denied continuation advanced absence or deleted a prior resource"
    );
    ensure!(
        crate::fleet_e2e::fixture::outcome(
            denied.report.get("fleet").context("fleet report")?,
            SECOND
        )? == "complete",
        "denied account blocked its sibling"
    );
    evidence.push(json!({"phase":"denied_missing","terminal_partial_state_verified_us":denied.started.elapsed().as_micros(),"missing_complete":1,"complete":false}));
    Ok(())
}

async fn final_absence(
    session: &Session,
    worker: &Worker,
    script: &Script,
    evidence: &mut Vec<Value>,
) -> Result<()> {
    script.set_phase(Phase::SecondMiss)?;
    let job = worker
        .run(Phase::SecondMiss.label(), session.fixture.root.path())
        .await?;
    check_job(&job, JobState::Complete, 23, 1)?;
    let _sweeps = assertions::settled(session, true).await?;
    assertions::sql_state(session, Image::Removed).await?;
    ensure!(
        assertions::missing(session).await?.is_none(),
        "second complete miss did not retire its resource ownership"
    );
    let ready = job.started.elapsed();
    assertions::native_exports(session, Image::Removed, "removed").await?;
    evidence.push(timing(
        &job,
        "second_miss",
        ready,
        Some(job.started.elapsed()),
    ));
    Ok(())
}

fn check_job(job: &Completed, state: JobState, rows: u64, writes: u64) -> Result<()> {
    ensure!(
        job.job.state == state,
        "job state differs: {:?}; {}",
        job.job,
        job.report
    );
    ensure!(
        number(&job.report, "/fleet/totals/rows")? == rows,
        "job row accounting expected {rows}: {}",
        job.report
    );
    ensure!(
        number(&job.report, "/fleet/totals/resource_writes")? == writes,
        "job resource changes: {}",
        job.report
    );
    ensure!(
        number(
            &job.report,
            "/writer_cumulative_after/payload_bytes_reserved"
        )? == 0,
        "job report preceded writer byte settlement"
    );
    Ok(())
}

fn timing(job: &Completed, phase: &str, sql_ready: Duration, exported: Option<Duration>) -> Value {
    json!({"phase":phase,"job_id":job.job.id,"complete":true,
        "submit_to_terminal_report_us":job.terminal_elapsed.as_micros(),
        "start_to_durably_queryable_us":sql_ready.as_micros(),
        "start_to_verified_native_export_us":exported.map(|elapsed| elapsed.as_micros()),
        "native_export_verified":exported.is_some()})
}

fn exact_listing_requests(script: &Script, phase: Phase) -> Result<()> {
    let history = script.history()?;
    let mut listing = std::collections::BTreeMap::<_, Vec<_>>::new();
    for attempt in history.iter().filter(|attempt| attempt.phase == phase) {
        listing
            .entry((
                attempt.account.as_str(),
                attempt.operation.as_str(),
                attempt.page,
            ))
            .or_default()
            .push(attempt);
    }

    for account in [FIRST, SECOND] {
        for operation in ["GetCallerIdentity", "DescribeRegions"] {
            let key = (account, operation, None);
            let attempts = listing
                .remove(&key)
                .context("missing required bootstrap request")?;
            ensure!(
                matches!(attempts.as_slice(), [attempt] if attempt.status == 200),
                "{phase:?} {key:?}: expected one successful bootstrap request, got {attempts:?}"
            );
        }
        for operation in ["DescribeInstances", "ListBuckets"] {
            for page in [0, 1] {
                let key = (account, operation, Some(page));
                let attempts = listing
                    .remove(&key)
                    .context("missing required listing request")?;
                let expected: &[u16] = match (phase, account, operation, page) {
                    (Phase::InitialRetry, FIRST, "DescribeInstances", 1) => &[429, 200],
                    (Phase::InitialRetry, SECOND, "DescribeInstances", 0) => &[503, 200],
                    _ => &[200],
                };
                ensure!(
                    attempts
                        .iter()
                        .map(|attempt| attempt.status)
                        .eq(expected.iter().copied()),
                    "{phase:?} {key:?}: expected HTTP statuses {expected:?}, got {attempts:?}"
                );
                if let [first, second] = attempts.as_slice() {
                    ensure!(
                        first.status != 429
                            || second.at.duration_since(first.at) >= Duration::from_secs(1),
                        "Retry-After admission horizon was not respected"
                    );
                }
            }
        }
    }
    ensure!(listing.is_empty(), "unexpected AWS requests: {listing:?}");
    Ok(())
}

fn one_change(before: &[Snapshot], after: &[Snapshot]) -> Result<()> {
    ensure!(before.len() == after.len(), "first absence removed a row");
    for old in before {
        let new = after
            .iter()
            .find(|row| row.0 == old.0 && row.1 == old.1 && row.2 == old.2)
            .context("native resource disappeared")?;
        if old.0 == FIRST && old.2 == CHANGED_INSTANCE_ID {
            ensure!(
                new.3 != old.3 && new.4 == old.4 && new.5 > old.5,
                "changed value did not retain first_seen and advance hash/last_changed"
            );
        } else {
            ensure!(
                new == old,
                "unrelated resource changed across accounts or identities"
            );
        }
    }
    Ok(())
}

async fn no_owner(session: &Session) -> Result<()> {
    session.no_live_leases().await?;
    let owners: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM inventory.fleet_control_services WHERE owner IS NOT NULL",
    )
    .fetch_one(&session.pool)
    .await?;
    ensure!(
        owners == 0,
        "warm daemon retained a control owner after drain"
    );
    Ok(())
}
