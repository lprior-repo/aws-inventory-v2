#![cfg(feature = "fleet")]

#[path = "fleet_e2e/catalog.rs"]
mod catalog;
#[cfg(unix)]
#[path = "fleet_e2e/e2e.rs"]
mod e2e;
#[path = "fleet_e2e/fixture.rs"]
mod fixture;
#[path = "fleet_e2e/lifecycle.rs"]
mod lifecycle;
#[path = "fleet_e2e/peer.rs"]
mod peer;
#[path = "fleet_e2e/probe.rs"]
mod probe;
#[path = "fleet_e2e/probe_timing.rs"]
mod probe_timing;
#[path = "fleet_e2e/read.rs"]
mod read;
#[path = "fleet_e2e/state.rs"]
mod state;
#[cfg(unix)]
#[path = "fleet_e2e/warm.rs"]
mod warm;
#[path = "fleet_e2e/worker.rs"]
mod worker;

use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use anyhow::{Context, Result, ensure};
use fixture::{number, outcome};
use peer::Behavior;
use serde_json::{Value, json};
use state::Session;

const REGION: &str = "us-east-1";
const DEADLINE: Duration = Duration::from_secs(90);
const FIRST: &str = "111111111111";
const SECOND: &str = "222222222222";

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn fleet_contract_profiles_pages_and_unchanged_rows_are_account_isolated() -> Result<()> {
    let accounts = vec![FIRST.to_owned(), SECOND.to_owned()];
    let session = Session::new(&accounts, 2, 3, Behavior::Complete).await?;
    let result = async {
        let first = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(first.code == Some(0), "{:#}", first.report);
        ensure!(
            first.report.get("complete") == Some(&Value::Bool(true)),
            "fleet incomplete"
        );
        ensure!(
            number(&first.report, "/totals/accounts_complete")? == 2,
            "account count"
        );
        ensure!(
            number(&first.report, "/totals/resource_writes")? == 24,
            "initial writes"
        );
        ensure!(
            number(&first.report, "/totals/pages")? == 8,
            "pagination count"
        );
        ensure!(
            number(&first.report, "/writer/committed_pages")? == 8,
            "collector did not acknowledge all pages through the group writer"
        );
        ensure!(
            number(&first.report, "/writer/payload_bytes_reserved")? == 0,
            "collector returned before its payload reservations were released"
        );
        for account in &accounts {
            ensure!(
                outcome(&first.report, account)? == "complete",
                "account incomplete"
            );
            ensure!(session.rows(account).await? == 6, "account row isolation");
            ensure!(
                session.bucket_rows(account).await? == 6,
                "bucket rows crossed or disappeared between accounts"
            );
            ensure!(
                session.manifests(account).await? == 1,
                "account manifest isolation"
            );
        }
        let first_run_request_count = session.peer.scenario.requests()?.len();

        let before = session.snapshots().await?;
        ensure!(
            before.iter().all(|row| row.1 == REGION),
            "regional EC2 root lost its regional identity"
        );
        let second = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(second.code == Some(0), "{:#}", second.report);
        ensure!(
            number(&second.report, "/totals/resource_writes")? == 0,
            "unchanged resources rewritten"
        );
        ensure!(
            number(&second.report, "/totals/rows")? == 24,
            "unchanged resources omitted"
        );
        ensure!(
            session.snapshots().await? == before,
            "unchanged resource hashes or timestamps changed"
        );
        let pending: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.projection_outbox")
            .fetch_one(&session.pool)
            .await?;
        ensure!(
            number(&second.report, "/global_projection/pending")? == u64::try_from(pending)?,
            "fleet-wide projection snapshot does not match PostgreSQL"
        );
        let requests = session.peer.scenario.requests()?;
        let expected_region_discoveries = accounts
            .len()
            .checked_mul(2)
            .context("region discovery count overflow")?;
        ensure!(
            requests
                .iter()
                .filter(|request| request.operation == "DescribeRegions")
                .count()
                == expected_region_discoveries,
            "regional discovery was not repeated once per account and run"
        );
        for account in &accounts {
            ensure!(
                requests
                    .iter()
                    .filter(|request| &request.account == account
                        && request.service == "sts"
                        && request.operation == "GetCallerIdentity")
                    .count()
                    == 2,
                "identity not verified once per run"
            );
            let mut pages = requests
                .iter()
                .filter(|request| {
                    &request.account == account
                        && request.service == "ec2"
                        && request.operation == "DescribeInstances"
                })
                .filter_map(|request| request.page)
                .collect::<Vec<_>>();
            pages.sort_unstable();
            ensure!(
                pages == [0, 0, 1, 1],
                "account pagination crossed or repeated"
            );
            let mut bucket_pages = requests
                .iter()
                .filter(|request| {
                    &request.account == account
                        && request.service == "s3"
                        && request.operation == "ListBuckets"
                })
                .filter_map(|request| request.page)
                .collect::<Vec<_>>();
            bucket_pages.sort_unstable();
            ensure!(
                bucket_pages == [0, 0, 1, 1],
                "account bucket pagination crossed or repeated"
            );
        }
        let warm_requests = requests.iter().skip(first_run_request_count);
        let request_count = warm_requests.clone().count();
        let distinct_connections = warm_requests
            .map(|request| request.connection_id)
            .collect::<BTreeSet<_>>()
            .len();
        ensure!(
            request_count > 0 && distinct_connections < request_count,
            "warm run did not reuse peer connections"
        );
        ensure!(
            number(&second.report, "/transport/requests_sent")? > 0
                && number(&second.report, "/transport/bytes_read")? > 0
                && number(&second.report, "/transport/request_errors")? == 0,
            "standalone transport counters"
        );
        session.no_live_leases().await
    }
    .await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn fleet_contract_failed_region_discovery_publishes_no_manifest() -> Result<()> {
    let session = Session::new(&[FIRST.to_owned()], 2, 2, Behavior::Complete).await?;
    let result = async {
        session.fixture.request_region("us-west-2")?;
        for _ in 0..2 {
            let collected = session
                .fixture
                .collect(&session.peer, session.database.url())
                .await?;
            ensure!(
                outcome(&collected.report, FIRST)? == "failed",
                "{:#}",
                collected.report
            );
        }
        ensure!(
            session.manifests(FIRST).await? == 0,
            "a failed discovery stranded a sweep manifest"
        );
        Ok(())
    }
    .await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn fleet_contract_identity_mismatch_creates_no_resources_or_manifest() -> Result<()> {
    let accounts = vec![FIRST.to_owned(), SECOND.to_owned()];
    let session = Session::new(
        &accounts,
        2,
        2,
        Behavior::IdentityMismatch(FIRST.to_owned()),
    )
    .await?;
    let result = async {
        let collected = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(
            collected.code == Some(2),
            "identity mismatch must make the fleet incomplete"
        );
        ensure!(
            outcome(&collected.report, FIRST)? == "failed",
            "mismatch account accepted"
        );
        ensure!(
            outcome(&collected.report, SECOND)? == "complete",
            "sibling did not complete"
        );
        ensure!(
            session.rows(FIRST).await? == 0 && session.manifests(FIRST).await? == 0,
            "mismatch wrote target state"
        );
        ensure!(
            session.rows("999999999999").await? == 0
                && session.manifests("999999999999").await? == 0,
            "mismatch wrote observed-account state"
        );
        ensure!(
            session.bucket_rows(FIRST).await? == 0 && session.bucket_rows(SECOND).await? == 4,
            "identity mismatch crossed S3 account ownership"
        );
        ensure!(session.rows(SECOND).await? == 4, "sibling rows missing");
        let requests = session.peer.scenario.requests()?;
        ensure!(
                requests
                    .iter()
                    .filter(|request| request.account == FIRST)
                    .all(|request| request.service == "sts"
                        && request.operation == "GetCallerIdentity"),
                "enumeration started before identity validation"
            );
        ensure!(
            requests
                .iter()
                .filter(
                    |request| request.account == SECOND && request.operation == "DescribeRegions"
                )
                .count()
                == 1,
            "valid sibling account did not discover its target region"
        );
        session.no_live_leases().await
    }
    .await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
async fn fleet_contract_partial_account_preserves_commits_and_finishes_sibling() -> Result<()> {
    let accounts = vec![FIRST.to_owned(), SECOND.to_owned()];
    let session = Session::new(
        &accounts,
        2,
        2,
        Behavior::DenyAfterFirstPage(FIRST.to_owned()),
    )
    .await?;
    let result = async {
        let collected = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(
            collected.code == Some(2),
            "partial account reported success"
        );
        ensure!(
            outcome(&collected.report, FIRST)? == "partial",
            "denied continuation not partial: {}",
            collected.report
        );
        ensure!(
            outcome(&collected.report, SECOND)? == "complete",
            "partial account stopped sibling"
        );
        ensure!(
            session.rows(FIRST).await? == 2,
            "committed first page was lost"
        );
        ensure!(
            session.rows(SECOND).await? == 4,
            "healthy sibling rows missing"
        );
        ensure!(
            session.bucket_rows(FIRST).await? == 2 && session.bucket_rows(SECOND).await? == 4,
            "partial bucket pages crossed account ownership"
        );
        ensure!(
            number(&collected.report, "/totals/accounts_partial")? == 1,
            "partial count"
        );
        ensure!(
            number(&collected.report, "/totals/accounts_complete")? == 1,
            "complete count"
        );
        ensure!(
            number(&collected.report, "/totals/resource_writes")? == 12,
            "committed row accounting"
        );
        let requests = session.peer.scenario.requests()?;
        ensure!(
            requests
                .iter()
                .filter(|request| request.operation == "DescribeRegions")
                .count()
                == accounts.len(),
            "regional discovery was not performed once per account"
        );
        for account in &accounts {
            ensure!(
                requests
                    .iter()
                    .filter(|request| &request.account == account
                        && request.service == "ec2"
                        && request.operation == "DescribeInstances")
                    .count()
                    == 2,
                "account did not consume both pages"
            );
            ensure!(
                requests
                    .iter()
                    .filter(|request| &request.account == account
                        && request.service == "s3"
                        && request.operation == "ListBuckets")
                    .count()
                    == 2,
                "account bucket listing did not consume both pages"
            );
        }
        session.no_live_leases().await
    }
    .await;
    session.finish(result).await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "manual local TLS/PostgreSQL throughput probe; requires INVENTORY_POSTGRES_URL"]
async fn fleet_throughput_probe() -> Result<()> {
    let count = setting("INVENTORY_FLEET_PROBE_ACCOUNTS", 32, 1..=128)?;
    let pages = setting("INVENTORY_FLEET_PROBE_PAGES", 4, 2..=16)?;
    let rows = setting("INVENTORY_FLEET_PROBE_ROWS", 64, 1..=256)?;
    let options = probe::Options::read()?;
    let accounts = (0..u64::from(count))
        .map(|index| {
            Ok(format!(
                "{}",
                100_000_000_000_u64
                    .checked_add(index)
                    .context("account overflow")?
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut session = Session::new_probe(
        &accounts,
        pages,
        rows,
        Behavior::Complete,
        options.roots,
        options.delay_ms,
        options.payload_bytes,
    )
    .await?;
    let requested_plan = session.fixture.configure_probe(
        options.roots,
        &options.budget,
        options.binary.clone(),
        &options.writer,
    )?;
    let workload = catalog::probe_plan(options.roots)?;
    let input = ProbeInput {
        accounts: &accounts,
        count,
        pages,
        rows,
        options: &options,
        workload: &workload,
    };
    let result = async {
        let measured = run_probe(&session, &input).await?;
        print_probe_summary(&session, &input, &requested_plan, measured)
    }
    .await;
    session.finish(result).await
}

struct ProbeInput<'a> {
    accounts: &'a [String],
    count: u16,
    pages: u16,
    rows: u16,
    options: &'a probe::Options,
    workload: &'a catalog::ProbePlan,
}

struct ProbeRows {
    per_account: u64,
    instances: u64,
    volumes: u64,
    buckets: u64,
    total: u64,
}

impl ProbeRows {
    fn calculate(input: &ProbeInput<'_>) -> Result<Self> {
        let rows_per_root = u64::from(input.pages)
            .checked_mul(u64::from(input.rows))
            .context("probe root size overflow")?;
        let instances = rows_per_root
            .checked_mul(u64::from(input.workload.instance_roots))
            .context("instance probe size overflow")?;
        let volumes = rows_per_root
            .checked_mul(u64::from(input.workload.volume_roots))
            .context("volume probe size overflow")?;
        let buckets = rows_per_root
            .checked_mul(u64::from(input.workload.bucket_roots))
            .context("bucket probe size overflow")?;
        let per_account = instances
            .checked_add(volumes)
            .and_then(|value| value.checked_add(buckets))
            .context("probe account size overflow")?;
        let total = u64::from(input.count)
            .checked_mul(per_account)
            .context("probe size overflow")?;
        Ok(Self {
            per_account,
            instances,
            volumes,
            buckets,
            total,
        })
    }
}

struct ProbeResult {
    first: ProbeRun,
    unchanged: ProbeRun,
    visible: Duration,
    rows: u64,
}

struct ProbeRun {
    collected: fixture::Collected,
    sql: state::SqlResourceCounts,
    timing: probe_timing::Timeline,
    identity: SqlVerification,
    requests: usize,
}

struct SqlVerification {
    cardinality: Duration,
    identity: Duration,
    exact_us: u128,
}

async fn run_probe(session: &Session, input: &ProbeInput<'_>) -> Result<ProbeResult> {
    let rows = ProbeRows::calculate(input)?;
    let started = Instant::now();
    let (first, visible) = tokio::try_join!(
        collect_probe(session, input, &rows, 0, started),
        session.first_visible_resource(started),
    )?;
    let unchanged = collect_probe(session, input, &rows, first.requests, Instant::now()).await?;
    verify_transport(&first.collected, &unchanged.collected, input)?;
    session.no_live_leases().await?;
    Ok(ProbeResult {
        first,
        unchanged,
        visible,
        rows: rows.total,
    })
}

async fn collect_probe(
    session: &Session,
    input: &ProbeInput<'_>,
    rows: &ProbeRows,
    request_offset: usize,
    started: Instant,
) -> Result<ProbeRun> {
    let collected = session
        .fixture
        .collect_started(&session.peer, session.database.url(), started)
        .await?;
    ensure!(
        collected.code == Some(0),
        "probe incomplete: {}",
        collected.report
    );
    let sql = session
        .resource_counts(
            input.accounts,
            rows.per_account,
            rows.instances,
            rows.volumes,
            rows.buckets,
        )
        .await?;
    let cardinality = started.elapsed();
    let items_per_root = u32::from(input.pages)
        .checked_mul(u32::from(input.rows))
        .context("items per root overflow")?;
    let exact_us = session
        .exact_resource_ids(input.accounts, input.workload, items_per_root)
        .await?;
    let identity_duration = started.elapsed();
    let sql_verified = identity_duration;
    let (phase, writes) = if request_offset == 0 {
        ("initial", rows.total)
    } else {
        ("unchanged", 0)
    };
    let requests = session.peer.scenario.requests_from(request_offset)?;
    let timing = probe_timeline(started, &collected, &requests, sql_verified)?;
    let identity = SqlVerification {
        cardinality,
        identity: identity_duration,
        exact_us,
    };
    println!(
        "{}",
        probe_observation(
            phase,
            &collected,
            &requests,
            input.options.roots,
            input.pages
        )?
    );
    verify_report_rows(&collected, rows.total, writes)?;
    assert_probe_requests(&requests, input.accounts, input.workload, input.pages)?;
    Ok(ProbeRun {
        collected,
        sql,
        timing,
        identity,
        requests: requests.len(),
    })
}
fn probe_timeline(
    started: Instant,
    collected: &fixture::Collected,
    requests: &[peer::Request],
    sql_verified: Duration,
) -> Result<probe_timing::Timeline> {
    let first_received = requests
        .iter()
        .map(|request| request.received)
        .min()
        .context("no fixture requests")?;
    let last_reply_ready = requests
        .iter()
        .filter_map(|request| request.reply_ready)
        .max()
        .context("no fixture responses")?;
    probe_timing::Timeline::new(
        first_received
            .checked_duration_since(started)
            .context("request predates CLI")?,
        last_reply_ready
            .checked_duration_since(started)
            .context("reply predates CLI")?,
        collected.elapsed,
        sql_verified,
    )
    .context("probe wall clock checkpoints out of order")
}

fn verify_report_rows(collected: &fixture::Collected, rows: u64, writes: u64) -> Result<()> {
    ensure!(
        number(&collected.report, "/totals/resource_writes")? == writes,
        "probe resource write count differs"
    );
    ensure!(
        number(&collected.report, "/totals/rows")? == rows,
        "probe row count differs"
    );
    Ok(())
}

fn verify_transport(
    first: &fixture::Collected,
    unchanged: &fixture::Collected,
    input: &ProbeInput<'_>,
) -> Result<()> {
    let requests = u64::from(input.count)
        .checked_mul(
            u64::from(input.options.roots)
                .checked_mul(u64::from(input.pages))
                .and_then(|value| value.checked_add(2))
                .context("probe request count overflow")?,
        )
        .context("probe request count overflow")?;
    ensure!(
        number(&first.report, "/transport/requests_sent")? == requests
            && number(&first.report, "/transport/bytes_read")? > 0
            && number(&first.report, "/transport/request_errors")? == 0,
        "initial transport counters"
    );
    ensure!(
        number(&unchanged.report, "/transport/requests_sent")? == requests
            && number(&unchanged.report, "/transport/bytes_read")? > 0
            && number(&unchanged.report, "/transport/request_errors")? == 0,
        "unchanged transport counters"
    );
    Ok(())
}

fn print_probe_summary(
    session: &Session,
    input: &ProbeInput<'_>,
    requested_plan: &Value,
    result: ProbeResult,
) -> Result<()> {
    println!(
        "{}",
        json!({
            "probe":"fleet_cli_local_tls_pg","accounts":input.count,
            "pages_per_account":u64::from(input.pages).checked_mul(u64::from(input.options.roots)),
            "independent_roots_per_account":input.options.roots,
            "region_count":input.workload.regions.len(),
            "instance_roots_per_account":input.workload.instance_roots,
            "volume_roots_per_account":input.workload.volume_roots,
            "bucket_roots_per_account":input.workload.bucket_roots,
            "rows_per_page":input.rows,"rows":result.rows,
            "fixture_response_delay_ms":input.options.delay_ms,
            "extra_payload_bytes_per_resource":input.options.payload_bytes,
            "requested_plan":requested_plan,"writer_options":input.options.writer,
            "first_admission":result.first.collected.report.get("admission"),
            "unchanged_admission":result.unchanged.collected.report.get("admission"),
            "peer_peak_in_flight":session.peer.scenario.peak_active(),
            "spawn_to_first_visible_resource_commit_us":result.visible.as_micros(),
            "commit_observation_poll_ms":2,
            "first_run_us":result.first.collected.elapsed.as_micros(),
            "unchanged_run_us":result.unchanged.collected.elapsed.as_micros(),
            "first_start_to_sql_cardinality_verified_us":result.first.identity.cardinality.as_micros(),
            "first_start_to_sql_identity_verified_us":result.first.identity.identity.as_micros(),
            "first_exact_identity_verification_us":result.first.identity.exact_us,
            "unchanged_start_to_sql_cardinality_verified_us":result.unchanged.identity.cardinality.as_micros(),
            "unchanged_start_to_sql_identity_verified_us":result.unchanged.identity.identity.as_micros(),
            "unchanged_exact_identity_verification_us":result.unchanged.identity.exact_us,
            "first_wall_stages_us":probe_stages(&result.first.timing),
            "unchanged_wall_stages_us":probe_stages(&result.unchanged.timing),
            "first_sql_cardinality":result.first.sql,
            "unchanged_sql_cardinality":result.unchanged.sql,
            "sql_verification_boundary":"after each fleet run child exits; aggregate and exact identity verification excluded from collection-only timers; wall stages include exact identity verification; no volume export",
            "first_resource_writes":number(&result.first.collected.report,"/totals/resource_writes")?,
            "unchanged_resource_writes":number(&result.unchanged.collected.report,"/totals/resource_writes")?,
            "first_transport":result.first.collected.report.get("transport"),
            "unchanged_transport":result.unchanged.collected.report.get("transport"),
            "first_writer":result.first.collected.report.get("writer"),
            "unchanged_writer":result.unchanged.collected.report.get("writer"),
            "environment":"local fixture; not AWS or production target hardware"
        })
    );
    Ok(())
}

fn probe_stages(timing: &probe_timing::Timeline) -> Value {
    json!({
        "start_to_first_request_received":timing.startup.as_micros(),
        "first_request_received_to_last_reply_ready":timing.active.as_micros(),
        "last_reply_ready_to_cli_report":timing.tail.as_micros(),
        "cli_report_to_sql_verified":timing.verification.as_micros()
    })
}

fn setting(name: &str, default: u16, range: std::ops::RangeInclusive<u16>) -> Result<u16> {
    let value = match std::env::var(name) {
        Ok(value) => value.parse::<u16>()?,
        Err(std::env::VarError::NotPresent) => default,
        Err(error) => return Err(error.into()),
    };
    ensure!(
        range.contains(&value),
        "{name} exceeds the bounded probe range"
    );
    Ok(value)
}

fn probe_observation(
    phase: &str,
    collected: &fixture::Collected,
    requests: &[peer::Request],
    roots: u16,
    pages: u16,
) -> Result<Value> {
    let rows = collected.report.pointer("/totals/rows").cloned();
    Ok(json!({
        "probe_observation":{
            "phase":phase,
            "elapsed_us":collected.elapsed.as_micros(),
            "roots_per_account":roots,
            "pages_per_root":pages,
            "requests":requests.len(),
            "root_requests":requests.iter().filter(|request| request.root.is_some()).count(),
            "surplus_matching_requests":repeated_request_count(requests)?,
            "rows":rows,
            "report":&collected.report
        }
    }))
}

fn repeated_request_count(requests: &[peer::Request]) -> Result<usize> {
    let mut attempts = BTreeMap::new();
    for request in requests {
        let key = (
            request.account.clone(),
            request.region.clone(),
            request.service.clone(),
            request.operation.clone(),
            request.page,
            request.root,
        );
        let count = attempts.entry(key).or_insert(0_usize);
        *count = count
            .checked_add(1)
            .context("probe attempt count overflow")?;
    }
    attempts.values().try_fold(0_usize, |total, count| {
        total
            .checked_add(count.saturating_sub(1))
            .context("probe repeated-request count overflow")
    })
}
fn assert_probe_requests(
    requests: &[peer::Request],
    accounts: &[String],
    plan: &catalog::ProbePlan,
    pages: u16,
) -> Result<()> {
    let requests_per_account = usize::from(plan.root_count)
        .checked_mul(usize::from(pages))
        .and_then(|value| value.checked_add(2))
        .context("probe request count overflow")?;
    let expected = accounts
        .len()
        .checked_mul(requests_per_account)
        .context("probe request count overflow")?;
    ensure!(requests.len() == expected, "peer request count mismatch");
    let mut root_pages = BTreeMap::new();
    let mut bootstraps = BTreeMap::new();
    for request in requests {
        assert_probe_region(request, plan)?;
        if let Some(root) = request.root {
            ensure!(
                plan.root_index(&request.operation, &request.region) == Some(root),
                "request mapped to an unexpected root"
            );
            let page = request.page.context("root request has no page")?;
            let count = root_pages
                .entry((request.account.clone(), root, page))
                .or_insert(0_usize);
            *count = count
                .checked_add(1)
                .context("root request count overflow")?;
        } else {
            ensure!(
                matches!(
                    request.operation.as_str(),
                    "DescribeRegions" | "GetCallerIdentity"
                ),
                "non-bootstrap request has no root"
            );
            let count = bootstraps
                .entry((request.account.clone(), request.operation.clone()))
                .or_insert(0_usize);
            *count = count
                .checked_add(1)
                .context("bootstrap request count overflow")?;
        }
    }
    for account in accounts {
        for operation in ["DescribeRegions", "GetCallerIdentity"] {
            ensure!(
                bootstraps.get(&(account.clone(), operation.to_owned())) == Some(&1),
                "bootstrap request count differs"
            );
        }
        for root in 0..plan.root_count {
            for page in 0..pages {
                ensure!(
                    root_pages.get(&(account.clone(), root, page)) == Some(&1),
                    "root/page request count differs"
                );
            }
        }
    }
    Ok(())
}
fn assert_probe_region(request: &peer::Request, plan: &catalog::ProbePlan) -> Result<()> {
    if request.root.is_none() || request.operation == "ListBuckets" {
        let home_region = plan.regions.first().context("probe region missing")?;
        ensure!(
            &request.region == home_region,
            "bootstrap or global operation used a non-home region"
        );
    }
    Ok(())
}
