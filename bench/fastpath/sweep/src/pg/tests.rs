//! PostgreSQL behaviour of the sink. The tests marked `ignored` need a scratch
//! database; they drop its `fastsweep` schema first. Run them one at a time:
//!
//! ```text
//! FASTSWEEP_TEST_DATABASE_URL='postgres://u@localhost/scratch?sslmode=disable' \
//!   cargo test -p sweep -- --ignored --test-threads=1 pg::
//! ```

use super::*;
use crate::chain::{Batch, ChainResult, Status, Stop};
use bytes::Buf;
use fastpath::copy::{CopyBuf, HEADER, row_prefix};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;

const TABLE: &str = "ecr_describe_repositories";
const ACCOUNT: &str = "123456789012";
const OTHER_ACCOUNT: &str = "210987654321";

const ECR_PAGE: &str = r#"{"repositories":[{"repositoryArn":"arn:a","createdAt":1700000000.5,"repositoryName":"a"},{"repositoryName":"b\"q","createdAt":1700000001},{"repositoryName":"c"}]}"#;

fn ecr() -> &'static OpEntry {
    fastpath::ops::ALL
        .iter()
        .copied()
        .find(|e| {
            e.meta.operation == "DescribeRepositories"
                && e.meta.service_endpoint_prefix == "api.ecr"
        })
        .expect("ecr DescribeRepositories")
}

fn tables() -> Vec<&'static str> {
    fastpath::ops::ALL.iter().map(|e| e.meta.table).collect()
}

/// Decodes `page` with the generated decoder, as a chain does.
fn batch_for(sweep_id: i64, region: &str, page: &str) -> Batch {
    let entry = ecr();
    let mut buf = CopyBuf::with_capacity(1024);
    let mut token = Vec::new();
    let prefix = row_prefix(sweep_id, region);
    (entry.decode_page)(page.as_bytes(), &mut buf, &mut token, &prefix).expect("decode page");
    Batch {
        entry,
        bytes: buf.buf,
        rows: buf.rows,
        budget: None,
    }
}

fn outcome(region: &str, status: Status) -> ChainResult {
    ChainResult {
        kind: None,
        shard: None,
        entry: ecr(),
        region: region.to_owned(),
        record: true,
        status,
        error_code: (!status.scope_complete()).then(|| "AccessDenied".to_owned()),
        requests: 1,
        pages: 1,
        rows: if status == Status::Unavailable { 0 } else { 3 },
        bytes: 100,
        retries: 0,
        throttles: 0,
        start: Duration::ZERO,
        end: Duration::from_millis(7),
        captured: Vec::new(),
    }
}

/// Where the tests connect, and how.
struct Target {
    config: tokio_postgres::Config,
    choice: SslChoice,
    tls: Option<Arc<rustls::ClientConfig>>,
}

impl Target {
    async fn new(url: &str) -> Self {
        let (config, choice) = parse_url(url).expect("url");
        let tls = tls_for(choice, None).await.expect("tls");
        Self {
            config,
            choice,
            tls,
        }
    }

    /// A plain client, for reading.
    async fn reader(&self) -> Client {
        connect(&self.config, self.choice, self.tls.clone())
            .await
            .expect("reader")
    }

    async fn control(&self) -> Client {
        open_control(&self.config, self.choice, self.tls.clone())
            .await
            .expect("control (takes the sweep lock)")
    }

    fn writers(&self) -> Writers {
        Writers {
            config: self.config.clone(),
            choice: self.choice,
            tls: self.tls.clone(),
            count: 2,
        }
    }

    /// Drops the schema so each test starts empty.
    async fn reset(&self) {
        let reset = self.reader().await;
        reset
            .batch_execute("DROP SCHEMA IF EXISTS fastsweep CASCADE")
            .await
            .expect("reset");
    }

    /// Writes `batches` through the writers, as a sweep does, and returns when the queue is drained.
    async fn write(&self, batches: Vec<Batch>) -> Result<u64> {
        let reader = self.reader().await;
        let sweep_id: i64 = reader
            .query_one(
                "SELECT id FROM fastsweep.sweeps WHERE status = 'running' ORDER BY id DESC LIMIT 1",
                &[],
            )
            .await
            .expect("running sweep")
            .get(0);
        let (ready_tx, ready_rx) = watch::channel(Setup::Ready);
        let pool = Arc::new(crate::chain::BufferPool::default());
        let stored = writer::write_all(&self.writers(), sweep_id, batches, ready_rx, pool).await;
        drop(ready_tx);
        stored
    }
}

/// One complete sweep for `account`: reserve, prepare, write, finalize, prune. Returns its id.
async fn sweep_with(target: &Target, account: &str, keep: i64, plan: &[(&str, Status)]) -> i64 {
    sweep_throttled(target, account, keep, plan, 0).await
}

/// [`sweep_with`] whose every chain was rate-limited `throttles` times.
async fn sweep_throttled(
    target: &Target,
    account: &str,
    keep: i64,
    plan: &[(&str, Status)],
    throttles: u32,
) -> i64 {
    let per_region = vec![throttles; plan.len()];
    sweep_plan(target, account, keep, plan, &per_region).await
}

/// One complete sweep whose chain of `plan[i]` was rate-limited `throttles[i]` times.
async fn sweep_plan(
    target: &Target,
    account: &str,
    keep: i64,
    plan: &[(&str, Status)],
    throttles: &[u32],
) -> i64 {
    let control = target.control().await;
    let sweep_id = reserve(&control).await.expect("reserve");
    prepare(&control, fastpath::ops::ALL, sweep_id)
        .await
        .expect("prepare");
    let batches: Vec<Batch> = plan
        .iter()
        .filter(|(_, st)| *st != Status::Unavailable)
        .map(|(r, _)| batch_for(sweep_id, r, ECR_PAGE))
        .collect();
    target.write(batches).await.expect("write");
    finish(&control, sweep_id, account, keep, plan, throttles).await;
    sweep_id
}

async fn finish(
    control: &Client,
    sweep_id: i64,
    account: &str,
    keep: i64,
    plan: &[(&str, Status)],
    throttles: &[u32],
) {
    let regions: Vec<String> = plan
        .iter()
        .filter(|(_, st)| st.scope_complete())
        .map(|(r, _)| (*r).to_owned())
        .collect();
    let outcomes: Vec<ChainResult> = plan
        .iter()
        .zip(throttles)
        .map(|((r, st), &throttles)| ChainResult {
            throttles,
            ..outcome(r, *st)
        })
        .collect();
    let status = if plan.iter().all(|(_, st)| st.scope_complete()) {
        "complete"
    } else {
        "partial"
    };
    let finish = Finish {
        sweep_id,
        status,
        account,
        regions: &regions,
        resources: 0,
        requests: 1,
        retries: 0,
        wall_ms: 5,
        report: serde_json::json!({ "sweep": sweep_id }),
        outcomes: &outcomes,
    };
    finalize(control, &finish).await.expect("finalize");
    prune(control, &tables(), sweep_id, keep, None)
        .await
        .expect("prune");
}

async fn count(client: &Client, sql: &str) -> i64 {
    client.query_one(sql, &[]).await.expect("count").get(0)
}

fn env_url() -> String {
    std::env::var("FASTSWEEP_TEST_DATABASE_URL").expect("set FASTSWEEP_TEST_DATABASE_URL")
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn scope_currency_follows_each_region_and_never_keeps_incomplete_rows() {
    let target = Target::new(&env_url()).await;
    target.reset().await;

    // A run that reserved its id and died: the next reserve marks it abandoned.
    let stale = {
        let held = target.control().await;
        reserve(&held).await.expect("reserve")
    };

    let s1 = sweep_with(
        &target,
        ACCOUNT,
        2,
        &[("us-east-1", Status::Ok), ("eu-west-1", Status::Ok)],
    )
    .await;
    let check = target.reader().await;
    // Abandoned by the next reserve, then pruned as unreferenced by the sweep's retention.
    assert_eq!(
        count(
            &check,
            &format!(
                "SELECT count(*) FROM fastsweep.sweeps WHERE id = {stale} AND status = 'running'"
            )
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &check,
            &format!("SELECT count(*) FROM fastsweep.{TABLE}_current")
        )
        .await,
        6
    );

    // Sweep 2: us-east-1 is denied after writing its rows; eu-west-1 completes.
    let s2 = sweep_with(
        &target,
        ACCOUNT,
        2,
        &[("us-east-1", Status::Error), ("eu-west-1", Status::Ok)],
    )
    .await;
    assert_eq!(
        count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE region = 'us-east-1' AND sweep_id = {s2}")).await,
        0,
        "the failed chain's rows are deleted before the commit"
    );
    assert_eq!(
        count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'us-east-1' AND sweep_id = {s1}")).await,
        3,
        "us-east-1 keeps sweep 1"
    );
    assert_eq!(
        count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'eu-west-1' AND sweep_id = {s2}")).await,
        3
    );
    assert_eq!(
        count(&check, "SELECT reconcile_count FROM fastsweep.scope_state WHERE account = '123456789012' AND table_name = 'ecr_describe_repositories' AND region = 'eu-west-1'").await,
        2,
        "a whole scope advances even in a globally partial sweep"
    );
    assert_eq!(
        count(&check, "SELECT reconcile_count FROM fastsweep.scope_state WHERE account = '123456789012' AND table_name = 'ecr_describe_repositories' AND region = 'us-east-1'").await,
        1,
        "the failed scope does not advance"
    );

    // Sweep 3 with --keep 1 completes us-east-1 only. Retention drops sweep 1 for both scopes.
    let s3 = sweep_with(&target, ACCOUNT, 1, &[("us-east-1", Status::Ok)]).await;
    assert_eq!(
        count(
            &check,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {s1}")
        )
        .await,
        0,
        "sweep 1 rows are older than the last kept sweep of both scopes"
    );
    assert_eq!(
        count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'eu-west-1' AND sweep_id = {s2}")).await,
        3
    );
    assert_eq!(
        count(&check, "SELECT reconcile_count FROM fastsweep.scope_state WHERE account = '123456789012' AND table_name = 'ecr_describe_repositories' AND region = 'eu-west-1'").await,
        2,
        "an omitted filtered scope keeps its prior observation cadence"
    );

    // A failed sweep leaves nothing visible: its rows are deleted and it is marked failed.
    let control = target.control().await;
    let failing = reserve(&control).await.expect("reserve");
    prepare(&control, fastpath::ops::ALL, failing)
        .await
        .expect("prepare");
    let mut bad = batch_for(failing, "us-east-1", ECR_PAGE);
    bad.rows = 99;
    let err = target
        .write(vec![bad])
        .await
        .expect_err("row count mismatch");
    assert!(err.to_string().contains("expected 99"), "{err}");
    mark_failed(&control, failing, &err.to_string())
        .await
        .expect("mark failed");
    delete_sweep_rows(&control, fastpath::ops::ALL, failing)
        .await
        .expect("cleanup");
    assert_eq!(
        count(
            &check,
            &format!(
                "SELECT count(*) FROM fastsweep.sweeps WHERE id = {failing} AND status = 'failed'"
            )
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &check,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {failing}")
        )
        .await,
        0
    );
    assert_eq!(
        count(&check, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE region = 'us-east-1' AND sweep_id = {s3}")).await,
        3
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_failing_copy_leaves_no_visible_rows_and_the_failure_cleans_up() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let good = sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;

    let control = target.control().await;
    let sweep_id = reserve(&control).await.expect("reserve");
    prepare(&control, fastpath::ops::ALL, sweep_id)
        .await
        .expect("prepare");
    // A tuple with one field where the table has many: the server rejects the COPY.
    let mut bad = Vec::from(HEADER);
    bad.extend_from_slice(&1_i16.to_be_bytes());
    bad.extend_from_slice(&(-1_i32).to_be_bytes());
    let page = batch_for(sweep_id, "us-east-1", ECR_PAGE);
    let broken = Batch {
        entry: ecr(),
        bytes: bad,
        rows: 1,
        budget: None,
    };
    let err = target
        .write(vec![page, broken])
        .await
        .expect_err("the bad COPY must fail");
    mark_failed(&control, sweep_id, &err.to_string())
        .await
        .expect("mark");
    delete_sweep_rows(&control, fastpath::ops::ALL, sweep_id)
        .await
        .expect("cleanup");

    let check = target.reader().await;
    assert_eq!(
        count(
            &check,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {sweep_id}")
        )
        .await,
        0,
        "rows written before the bad COPY are cleaned up too"
    );
    assert_eq!(
        count(
            &check,
            &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id = {good}")
        )
        .await,
        3,
        "the previous sweep is still what readers see"
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn blocked_copy_cancelled_before_commit_cannot_write_after_cleanup() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let control = target.control().await;
    let sweep_id = reserve(&control).await.expect("reserve");
    prepare(&control, fastpath::ops::ALL, sweep_id)
        .await
        .expect("prepare");

    // Hold the table lock so the writer reaches COPY and waits in PostgreSQL.
    let blocker = target.reader().await;
    blocker
        .batch_execute(&format!(
            "BEGIN; LOCK TABLE fastsweep.{} IN ACCESS EXCLUSIVE MODE",
            TABLE
        ))
        .await
        .expect("blocker lock");
    let (tx, rx) = async_channel::bounded(1);
    tx.send(batch_for(sweep_id, "us-east-1", ECR_PAGE))
        .await
        .expect("queue batch");
    drop(tx);
    let (ready_tx, ready_rx) = watch::channel(Setup::Ready);
    let pool = Arc::new(crate::chain::BufferPool::default());
    let (stop, _) = watch::channel(Stop::Run);
    let mut tasks = writer::spawn(&target.writers(), sweep_id, rx, ready_rx, pool, stop);
    let blocked = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let waiting: i64 = blocker
                .query_one(
                    &format!(
                        "SELECT count(*) FROM pg_locks l JOIN pg_class c ON c.oid = l.relation \
                         WHERE c.oid = 'fastsweep.{}'::regclass AND NOT l.granted",
                        TABLE
                    ),
                    &[],
                )
                .await
                .expect("lock probe")
                .get(0);
            if waiting > 0 {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    assert!(blocked.is_ok(), "writer never reached blocked COPY");

    // Cancellation drops the client while COPY is blocked; releasing the blocker
    // afterwards must not allow a late COPY commit or resurrected orphan rows.
    for task in &tasks {
        task.abort();
    }
    blocker.batch_execute("ROLLBACK").await.expect("unblock");
    for task in tasks.drain(..) {
        let _ = task.await;
    }
    drop(ready_tx);
    mark_failed(&control, sweep_id, "cancelled blocked COPY")
        .await
        .expect("mark failed");
    delete_sweep_rows(&control, fastpath::ops::ALL, sweep_id)
        .await
        .expect("delete");
    let check = target.reader().await;
    assert_eq!(
        count(
            &check,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {sweep_id}")
        )
        .await,
        0
    );
    // The advisory sweep lock is reusable only after all writer cleanup is done.
    drop(control);
    let next = tokio::time::timeout(Duration::from_secs(5), target.control())
        .await
        .expect("advisory lock reusable");
    let next_id = reserve(&next).await.expect("next reserve");
    assert!(next_id > sweep_id);
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn readers_see_the_previous_sweep_until_the_commit() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let before = sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;

    let control = target.control().await;
    let during = reserve(&control).await.expect("reserve");
    prepare(&control, fastpath::ops::ALL, during)
        .await
        .expect("prepare");
    // Rows are written by autocommit COPYs, while the sweep is still running.
    target
        .write(vec![
            batch_for(during, "us-east-1", ECR_PAGE),
            batch_for(during, "eu-west-1", ECR_PAGE),
        ])
        .await
        .expect("write");

    let reader = target.reader().await;
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {during}")
        )
        .await,
        6,
        "the rows are stored"
    );
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id = {during}")
        )
        .await,
        0,
        "but no reader sees them before the commit"
    );
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id = {before}")
        )
        .await,
        3
    );

    finish(
        &control,
        during,
        ACCOUNT,
        2,
        &[("us-east-1", Status::Ok), ("eu-west-1", Status::Ok)],
        &[0, 0],
    )
    .await;
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id = {during}")
        )
        .await,
        6,
        "the commit makes the whole sweep current at once"
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn orphans_of_an_interrupted_sweep_are_deleted_at_the_next_setup() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let kept = sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;

    // A sweep writes rows, then dies without marking anything.
    let orphan = {
        let control = target.control().await;
        let id = reserve(&control).await.expect("reserve");
        prepare(&control, fastpath::ops::ALL, id)
            .await
            .expect("prepare");
        target
            .write(vec![batch_for(id, "eu-west-1", ECR_PAGE)])
            .await
            .expect("write");
        id
    };
    let reader = target.reader().await;
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {orphan}")
        )
        .await,
        3
    );

    // The next sweep's setup abandons the dead run and deletes its rows.
    let control = target.control().await;
    let next = reserve(&control).await.expect("reserve");
    prepare(&control, fastpath::ops::ALL, next)
        .await
        .expect("prepare");
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {orphan}")
        )
        .await,
        0
    );
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id = {kept}")
        )
        .await,
        3,
        "current rows of complete sweeps are not orphans"
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn two_accounts_in_one_database_never_touch_each_others_current_rows() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let a1 = sweep_with(&target, ACCOUNT, 1, &[("us-east-1", Status::Ok)]).await;
    let b1 = sweep_with(
        &target,
        OTHER_ACCOUNT,
        1,
        &[("us-east-1", Status::Ok), ("eu-west-1", Status::Ok)],
    )
    .await;
    let reader = target.reader().await;
    assert_eq!(
        count(&reader, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id IN (SELECT id FROM fastsweep.sweeps WHERE account = '{ACCOUNT}') AND sweep_id = {a1}")).await,
        3
    );
    assert_eq!(
        count(
            &reader,
            &format!(
                "SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id IN (SELECT id FROM fastsweep.sweeps WHERE account = '{OTHER_ACCOUNT}')"
            )
        )
        .await,
        6,
        "the view lists every account's current rows"
    );

    // Account A sweeps again with --keep 1: its old sweep goes, B's rows stay untouched.
    let a2 = sweep_with(&target, ACCOUNT, 1, &[("us-east-1", Status::Error)]).await;
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id IN (SELECT id FROM fastsweep.sweeps WHERE account = '{ACCOUNT}')")
        )
        .await,
        3,
        "a failed chain of A keeps A's previous rows"
    );
    assert_eq!(
        count(&reader, &format!("SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id IN (SELECT id FROM fastsweep.sweeps WHERE account = '{OTHER_ACCOUNT}') AND sweep_id = {b1}")).await,
        6
    );
    assert_eq!(
        count(
            &reader,
            &format!(
                "SELECT count(*) FROM fastsweep.sweeps WHERE id = {a2} AND account = '{ACCOUNT}'"
            )
        )
        .await,
        1
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn an_unavailable_region_keeps_its_previous_rows_current() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let first = sweep_with(
        &target,
        ACCOUNT,
        2,
        &[("us-east-1", Status::Ok), ("sa-east-2", Status::Ok)],
    )
    .await;
    // The service is not offered in sa-east-2 this time: NXDOMAIN. The sweep is still
    // complete, but the scope keeps the rows and the pointer of the last OK sweep.
    let second = sweep_with(
        &target,
        ACCOUNT,
        2,
        &[
            ("us-east-1", Status::Ok),
            ("sa-east-2", Status::Unavailable),
        ],
    )
    .await;
    let reader = target.reader().await;
    assert_eq!(
        count(
            &reader,
            &format!(
                "SELECT count(*) FROM fastsweep.sweeps WHERE id = {second} AND status = 'complete'"
            )
        )
        .await,
        1,
        "unavailable does not make the sweep partial"
    );
    assert_eq!(
        count(&reader, &format!("SELECT count(*) FROM fastsweep.outcomes WHERE sweep_id = {second} AND status = 'unavailable'")).await,
        1
    );
    assert_eq!(
        count(&reader, &format!("SELECT count(*) FROM fastsweep.scope_state WHERE account = '{ACCOUNT}' AND region = 'sa-east-2' AND sweep_id = {first}")).await,
        1,
        "the scope still points at the last OK sweep"
    );
    let view = format!("fastsweep.{}_current", ecr().meta.table);
    assert!(
        count(
            &reader,
            &format!(
                "SELECT count(*) FROM {view} WHERE region = 'sa-east-2' AND sweep_id = {first}"
            )
        )
        .await
            > 0,
        "the previous rows stay current"
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_failure_racing_a_commit_never_deletes_a_committed_sweep() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let control = target.control().await;
    let sweep_id = reserve(&control).await.expect("reserve");
    prepare(&control, fastpath::ops::ALL, sweep_id)
        .await
        .expect("prepare");
    target
        .write(vec![batch_for(sweep_id, "us-east-1", ECR_PAGE)])
        .await
        .expect("write");
    let written = count(
        &control,
        &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {sweep_id}"),
    )
    .await;
    assert!(written > 0);
    // Another session holds the sweep row, as a commit in flight does.
    let holder = target.reader().await;
    holder.batch_execute("BEGIN").await.expect("begin");
    holder
        .query_one(
            "SELECT id FROM fastsweep.sweeps WHERE id = $1 FOR UPDATE",
            &[&sweep_id],
        )
        .await
        .expect("lock the sweep row");
    // The final transaction queues for the row first.
    let committing = tokio::spawn(async move {
        let regions = vec!["us-east-1".to_owned()];
        let outcomes = vec![outcome("us-east-1", Status::Ok)];
        let finish = Finish {
            sweep_id,
            status: "complete",
            account: ACCOUNT,
            regions: &regions,
            resources: 1,
            requests: 1,
            retries: 0,
            wall_ms: 5,
            report: serde_json::json!({ "sweep": sweep_id }),
            outcomes: &outcomes,
        };
        finalize(&control, &finish).await
    });
    tokio::time::sleep(std::time::Duration::from_millis(300)).await;
    // The grace-period failure path, on a fresh connection, queues behind the commit.
    let failing = target.reader().await;
    let failure = tokio::spawn(async move {
        let marked = mark_failed(&failing, sweep_id, "grace period")
            .await
            .expect("mark failed");
        if marked {
            delete_sweep_rows(&failing, fastpath::ops::ALL, sweep_id)
                .await
                .expect("cleanup");
        }
        marked
    });
    tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    holder
        .batch_execute("COMMIT")
        .await
        .expect("release the row");
    committing
        .await
        .expect("join")
        .expect("the final transaction commits");
    assert!(
        !failure.await.expect("join"),
        "the failure path must see the committed sweep and change nothing"
    );
    let reader = target.reader().await;
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.sweeps WHERE id = {sweep_id} AND status = 'complete'")
        )
        .await,
        1
    );
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.{TABLE} WHERE sweep_id = {sweep_id}")
        )
        .await,
        written,
        "the committed rows are intact"
    );
    assert_eq!(
        count(
            &reader,
            &format!("SELECT count(*) FROM fastsweep.scope_state WHERE sweep_id = {sweep_id}")
        )
        .await,
        1,
        "the scope points at the committed sweep"
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn an_old_layout_database_is_upgraded_in_place() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let control = target.control().await;
    // The sweeps table comes from setup; the rest is the old layout: no account in the
    // scope tables, and an operation table with only its first three columns.
    let fresh = reserve(&control).await.expect("reserve");
    let entry = ecr();
    let cols = entry.columns;
    let old_cols: Vec<String> = cols[..3]
        .iter()
        .map(|(name, ty)| format!("{} {}", qident(name), ty))
        .collect();
    let legacy_sweep: i64 = control
        .query_one("INSERT INTO fastsweep.sweeps (account, status) VALUES ('111122223333', 'complete') RETURNING id", &[])
        .await
        .expect("legacy sweep")
        .get(0);
    control
        .batch_execute(&format!(
            "CREATE TABLE fastsweep.scope_state (table_name text NOT NULL, region text NOT NULL, \
               sweep_id int8 NOT NULL, finished_at timestamptz NOT NULL, rows int8 NOT NULL, \
               PRIMARY KEY (table_name, region)); \
             CREATE TABLE fastsweep.scope_history (table_name text NOT NULL, region text NOT NULL, \
               sweep_id int8 NOT NULL, PRIMARY KEY (table_name, region, sweep_id)); \
             CREATE TABLE fastsweep.{TABLE} ({}); \
             CREATE VIEW fastsweep.{TABLE}_current AS SELECT t.*, s.finished_at AS scope_finished_at \
               FROM fastsweep.{TABLE} t JOIN fastsweep.scope_state s ON s.table_name = '{TABLE}' \
               AND s.region = t.region AND s.sweep_id = t.sweep_id; \
             INSERT INTO fastsweep.scope_state VALUES ('{TABLE}', 'us-east-1', {legacy_sweep}, now(), 1); \
             INSERT INTO fastsweep.scope_history VALUES ('{TABLE}', 'us-east-1', {legacy_sweep}); \
             INSERT INTO fastsweep.{TABLE} (sweep_id, region, {}) VALUES ({legacy_sweep}, 'us-east-1', 'legacy')",
            old_cols.join(", "),
            qident(cols[2].0)
        ))
        .await
        .expect("old layout");

    prepare(&control, fastpath::ops::ALL, fresh)
        .await
        .expect("upgrade");

    let reader = target.reader().await;
    let have: Vec<String> = reader
        .query("SELECT column_name FROM information_schema.columns WHERE table_schema = 'fastsweep' AND table_name = $1 ORDER BY ordinal_position", &[&TABLE])
        .await
        .expect("columns")
        .iter()
        .map(|r| r.get(0))
        .collect();
    for (name, _) in cols {
        assert!(
            have.iter().any(|h| h == name),
            "column {name} was added: {have:?}"
        );
    }
    assert_eq!(
        count(
            &reader,
            "SELECT count(*) FROM fastsweep.scope_state WHERE account = '111122223333'"
        )
        .await,
        1,
        "scope rows gained the account of their sweep"
    );
    let names: Vec<String> = reader
        .query("SELECT column_name FROM information_schema.columns WHERE table_schema = 'fastsweep' AND table_name = $1 ORDER BY ordinal_position", &[&format!("{TABLE}_current")])
        .await
        .expect("view columns")
        .iter()
        .map(|r| r.get(0))
        .collect();
    // The old columns keep their place, scope_finished_at follows them, and the table's
    // new columns are appended after it: no drop, so CREATE OR REPLACE applied.
    assert_eq!(
        names.iter().position(|n| n == "scope_finished_at"),
        Some(old_cols.len()),
        "{names:?}"
    );
    assert_eq!(
        names.last().map(String::as_str),
        Some(cols[cols.len() - 1].0),
        "{names:?}"
    );
    assert!(!names.iter().any(|n| n == "account"), "{names:?}");
    assert_eq!(
        count(
            &reader,
            &format!(
                "SELECT count(*) FROM fastsweep.{TABLE}_current WHERE sweep_id IN (SELECT id FROM fastsweep.sweeps WHERE account = '111122223333')"
            )
        )
        .await,
        1,
        "the legacy rows are still current after the upgrade"
    );
    // The upgraded database takes a normal sweep. The server releases the lock only when
    // it sees the dropped connection go, so wait for that before the next sweep takes it.
    drop(control);
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_column_of_another_type_is_a_clear_error_with_a_fix() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let control = target.control().await;
    let id = reserve(&control).await.expect("reserve");
    let entry = ecr();
    let cols: Vec<String> = entry
        .columns
        .iter()
        .enumerate()
        .map(|(i, (name, ty))| {
            let ty = if i == 2 { "bytea" } else { ty };
            format!("{} {}", qident(name), ty)
        })
        .collect();
    control
        .batch_execute(&format!(
            "CREATE TABLE fastsweep.{TABLE} ({})",
            cols.join(", ")
        ))
        .await
        .expect("conflicting table");
    let err = prepare(&control, fastpath::ops::ALL, id)
        .await
        .expect_err("the type conflict must stop setup");
    let text = err.to_string();
    assert!(text.contains(&format!("fastsweep.{TABLE}")), "{text}");
    assert!(text.contains(entry.columns[2].0), "{text}");
    assert!(text.contains("RENAME COLUMN"), "{text}");
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn scopes_not_ok_for_the_forget_window_are_deleted_with_their_rows() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
    let control = target.control().await;
    control
        .batch_execute("UPDATE fastsweep.scope_state SET finished_at = now() - interval '40 days'")
        .await
        .expect("age the scope");
    prune(&control, &tables(), 0, 2, Some(30))
        .await
        .expect("prune");
    let reader = target.reader().await;
    assert_eq!(
        count(&reader, "SELECT count(*) FROM fastsweep.scope_state").await,
        0
    );
    assert_eq!(
        count(&reader, "SELECT count(*) FROM fastsweep.scope_history").await,
        0
    );
    assert_eq!(
        count(&reader, &format!("SELECT count(*) FROM fastsweep.{TABLE}")).await,
        0
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn retention_skips_history_of_tables_outside_the_registry() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    sweep_with(&target, ACCOUNT, 1, &[("us-east-1", Status::Ok)]).await;
    let control = target.control().await;
    control
        .batch_execute(
            "INSERT INTO fastsweep.sweeps (account, status) VALUES ('111122223333', 'complete'); \
             INSERT INTO fastsweep.scope_history (account, table_name, region, sweep_id) \
             SELECT '111122223333', 'retired_table', 'us-east-1', id FROM fastsweep.sweeps WHERE account = '111122223333'; \
             INSERT INTO fastsweep.scope_history (account, table_name, region, sweep_id) \
             SELECT '111122223333', 'retired_table', 'us-east-1', id + 100000 FROM fastsweep.sweeps WHERE account = '111122223333'",
        )
        .await
        .expect("history of a retired table");
    prune(&control, &tables(), 0, 1, None).await.expect("prune");
    let reader = target.reader().await;
    assert_eq!(
        count(
            &reader,
            "SELECT count(*) FROM fastsweep.scope_history WHERE table_name = 'retired_table'"
        )
        .await,
        2,
        "the retired table is not known, so its history is left alone"
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_stored_schema_marker_matches_and_setup_is_repeatable() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
    let reader = target.reader().await;
    let stored: String = reader
        .query_one(
            "SELECT marker FROM fastsweep.schema_marker WHERE id = 1",
            &[],
        )
        .await
        .expect("marker")
        .get(0);
    assert_eq!(stored, schema_marker(fastpath::ops::ALL));
    // A second setup with the marker in place runs no DDL and still works.
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
}

#[test]
fn identifiers_and_literals_are_quoted() {
    assert_eq!(qident("a\"b"), "\"a\"\"b\"");
    assert_eq!(literal("it's"), "'it''s'");
    assert_eq!(
        qualified("iam_list_users"),
        "\"fastsweep\".\"iam_list_users\""
    );
}

#[test]
fn shared_buf_yields_its_bytes_once() {
    let mut buf = writer::SharedBuf::for_test(vec![1, 2, 3, 4]);
    assert_eq!(buf.remaining(), 4);
    assert_eq!(buf.chunk(), &[1, 2, 3, 4]);
    buf.advance(3);
    assert_eq!(buf.chunk(), &[4]);
    buf.advance(10);
    assert_eq!(buf.remaining(), 0);
}

#[test]
fn a_merged_copy_is_one_header_then_tuples_then_one_trailer() {
    // Two batches of one table, joined as the writer sends them: the second batch
    // without its header, then the trailer. The result is one valid PGCOPY stream.
    let first = batch_for(7, "us-east-1", ECR_PAGE);
    let second = batch_for(7, "eu-west-1", ECR_PAGE);
    assert!(first.bytes.starts_with(HEADER));
    let mut merged = first.bytes.clone();
    merged.extend_from_slice(&second.bytes[HEADER.len()..]);
    merged.extend_from_slice(&(-1_i16).to_be_bytes());
    assert!(merged.starts_with(HEADER));
    assert_eq!(
        merged.len(),
        first.bytes.len() + second.bytes.len() - HEADER.len() + 2
    );
    let tuples = first.bytes.len() - HEADER.len() + second.bytes.len() - HEADER.len();
    assert_eq!(tuples + HEADER.len() + 2, merged.len());
    assert_eq!(first.rows + second.rows, 6);
}

#[test]
fn identifiers_in_generated_sql_are_quoted_once() {
    let names: Vec<String> = ecr().columns.iter().map(|(n, _)| (*n).to_owned()).collect();
    let sql = super::schema::current_view_sql(ecr(), &names);
    assert!(
        sql.contains("\"fastsweep\".\"ecr_describe_repositories\""),
        "{sql}"
    );
    assert!(
        sql.contains("s.table_name = 'ecr_describe_repositories'"),
        "{sql}"
    );
    assert!(!sql.contains("\"\"fastsweep"), "{sql}");
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn the_account_sweep_count_reaches_the_reconcile_interval_under_default_keep() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    // Twelve complete sweeps with the default --keep 2. Prune trims the sweep rows, so the
    // reconcile decision must read the account's ordinal instead of counting them.
    for _ in 0..12 {
        sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
    }
    let learned = learned_of(&target).await;
    assert!(
        learned.sweeps() >= 12,
        "12 sweeps ran but the account counts {}, so sweeps()+1 never reaches a multiple of 10",
        learned.sweeps()
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_sweep_at_the_reconcile_interval_takes_the_unsharded_name_lane() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    for _ in 0..9 {
        sweep_with(&target, ACCOUNT, 2, &[("us-west-1", Status::Ok)]).await;
        sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
    }
    // Alternate the selected region under retention. The account is at 18 sweeps, but the
    // next west-region observation is its tenth.
    let mut learned = learned::load(
        &target.config,
        target.choice,
        target.tls.clone(),
        ACCOUNT,
        1,
        &[learned::NameScope {
            service: "ecr".to_owned(),
            operation: "DescribeRepositories".to_owned(),
            table: TABLE.to_owned(),
            column: "repository_name".to_owned(),
        }],
    )
    .await
    .expect("read persisted observations");
    assert_eq!(learned.sweeps(), 18);
    let west_observations = learned.observations("ecr", "DescribeRepositories", "us-west-1");
    assert_eq!(west_observations, 9);
    assert_eq!(
        learned.observations("ecr", "DescribeRepositories", "us-east-1"),
        9
    );
    // Drive the Logs shard planner with the observation count read through the real loader.
    learned.insert_observations(
        "cloudwatch_logs",
        "DescribeLogGroups",
        "us-west-1",
        west_observations,
    );
    learned.insert("cloudwatch_logs", "DescribeLogGroups", "us-west-1", 60);
    let mut heads = std::collections::BTreeMap::new();
    for i in 0..400 {
        let name = format!("/aws/lambda/fn-{i:05}");
        let head: String = name.chars().take(fastpath::shard::NAME_DEPTH).collect();
        *heads.entry(head).or_insert(0_u64) += 1;
    }
    learned.insert_heads(
        "cloudwatch_logs",
        "DescribeLogGroups",
        "us-west-1",
        heads.into_iter().collect(),
    );
    let plan = crate::shard::Plan::new_with_adaptive(4, 16, 256, 10, false, learned);
    let entry = fastpath::ops::ALL
        .iter()
        .copied()
        .find(|e| e.meta.operation == "DescribeLogGroups")
        .expect("DescribeLogGroups");
    let route = crate::endpoints::Route {
        region: "us-west-1".to_owned(),
        host: "logs.us-west-1.amazonaws.com".to_owned(),
        signing_region: "us-west-1".to_owned(),
    };
    let specs = plan.specs(entry, route, true);
    assert_eq!(specs.len(), 1, "one unsharded chain");
    assert!(specs[0].reconcile && specs[0].shard.is_none());
}

const ECR_SCOPE: (&str, &str, &str) = ("ecr", "DescribeRepositories", "us-east-1");

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn throttles_recorded_in_a_sweep_become_the_learned_throttled_set_of_the_next_load() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    assert!(
        !learned_of(&target)
            .await
            .throttled(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2)
    );
    sweep_throttled(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)], 2).await;
    let learned = learned_of(&target).await;
    assert!(learned.throttled(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2));
    assert_eq!(
        learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        3
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_throttled_scope_stays_whole_for_three_clean_sweeps_and_a_new_throttle_restarts_the_hold()
{
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let ok = [("us-east-1", Status::Ok)];
    sweep_throttled(&target, ACCOUNT, 2, &ok, 1).await;
    // Loads before the sweeps that follow: the hold is 3, then 2, then 1, and planning stays
    // whole for each of them. At 0 the scope splits again.
    let mut seen = Vec::new();
    for _ in 0..3 {
        let learned = learned_of(&target).await;
        seen.push((
            learned.throttled(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
            learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        ));
        sweep_with(&target, ACCOUNT, 2, &ok).await;
    }
    assert_eq!(seen, vec![(true, 3), (true, 2), (true, 1)]);
    let learned = learned_of(&target).await;
    assert!(
        !learned.throttled(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        "hold ran out"
    );
    assert_eq!(
        learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        0
    );

    // A throttle during the hold restarts it at 3.
    sweep_throttled(&target, ACCOUNT, 2, &ok, 1).await;
    sweep_with(&target, ACCOUNT, 2, &ok).await;
    let learned = learned_of(&target).await;
    assert_eq!(
        learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        2
    );
    sweep_throttled(&target, ACCOUNT, 2, &ok, 1).await;
    let learned = learned_of(&target).await;
    assert_eq!(
        learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        3
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_layout_4_database_without_throttle_columns_loads_its_learned_plan() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
    // Layout 4 predates the throttles column and the hold counter.
    target
        .reader()
        .await
        .batch_execute(
            "ALTER TABLE fastsweep.outcomes DROP COLUMN throttles; \
             ALTER TABLE fastsweep.scope_state DROP COLUMN throttle_hold",
        )
        .await
        .expect("drop layout 5 columns");
    let learned = learned::load(
        &target.config,
        target.choice,
        target.tls.clone(),
        ACCOUNT,
        1,
        &[],
    )
    .await
    .expect("a layout 4 database loads without error");
    assert_eq!(learned.sweeps(), 2);
    assert_eq!(learned.pages(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2), 1);
    assert!(!learned.throttled(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2));
}

/// The learned state the next sweep of [`ACCOUNT`] would read.
async fn learned_of(target: &Target) -> learned::Learned {
    learned::load(
        &target.config,
        target.choice,
        target.tls.clone(),
        ACCOUNT,
        1,
        &[],
    )
    .await
    .expect("learned")
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_scope_that_failed_while_throttled_arms_its_hold() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Ok)]).await;
    // The scope now fails with a rate limit on its chain. It is not whole, so it is not current,
    // but its hold must still be armed for the planner's next load.
    sweep_throttled(&target, ACCOUNT, 2, &[("us-east-1", Status::Timeout)], 4).await;
    let learned = learned_of(&target).await;
    assert_eq!(
        learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        3,
        "a failed throttled scope arms the hold"
    );
    assert!(learned.throttled(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2));
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn a_failed_or_unavailable_scope_without_throttles_leaves_its_hold_alone() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let ok = [("us-east-1", Status::Ok)];
    sweep_throttled(&target, ACCOUNT, 2, &ok, 1).await;
    assert_eq!(
        learned_of(&target)
            .await
            .throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        3
    );
    // Neither a failure nor an unavailable result is a clean whole sweep: no count-down.
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Error)]).await;
    assert_eq!(
        learned_of(&target)
            .await
            .throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        3,
        "a failed scope does not count the hold down"
    );
    sweep_with(&target, ACCOUNT, 2, &[("us-east-1", Status::Unavailable)]).await;
    assert_eq!(
        learned_of(&target)
            .await
            .throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, ECR_SCOPE.2),
        3,
        "an unavailable scope does not count the hold down"
    );
}

#[tokio::test]
#[ignore = "needs FASTSWEEP_TEST_DATABASE_URL pointing at a scratch database"]
async fn throttles_on_one_scope_do_not_arm_the_hold_of_another() {
    let target = Target::new(&env_url()).await;
    target.reset().await;
    let both = [("us-east-1", Status::Ok), ("eu-west-1", Status::Ok)];
    sweep_with(&target, ACCOUNT, 2, &both).await;
    sweep_plan(
        &target,
        ACCOUNT,
        2,
        &[("us-east-1", Status::Error), ("eu-west-1", Status::Ok)],
        &[5, 0],
    )
    .await;
    let learned = learned_of(&target).await;
    assert_eq!(
        learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, "us-east-1"),
        3
    );
    assert_eq!(
        learned.throttle_hold_of(ECR_SCOPE.0, ECR_SCOPE.1, "eu-west-1"),
        0,
        "the unthrottled scope never armed a hold"
    );
    assert!(!learned.throttled(ECR_SCOPE.0, ECR_SCOPE.1, "eu-west-1"));
}
