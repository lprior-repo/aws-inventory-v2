#![cfg(feature = "fleet")]

#[path = "fleet_e2e/catalog.rs"]
mod catalog;
#[cfg(unix)]
#[path = "fleet_e2e/e2e.rs"]
mod e2e;
#[path = "fleet_e2e/fixture.rs"]
mod fixture;
#[cfg(unix)]
#[path = "fleet_e2e/lifecycle.rs"]
mod lifecycle;
#[path = "fleet_e2e/peer.rs"]
mod peer;
#[path = "fleet_e2e/probe.rs"]
mod probe;
#[path = "fleet_e2e/read.rs"]
mod read;
#[path = "fleet_e2e/state.rs"]
mod state;
#[cfg(unix)]
#[path = "fleet_e2e/warm.rs"]
mod warm;
#[cfg(unix)]
#[path = "fleet_e2e/worker.rs"]
mod worker;

use std::time::{Duration, Instant};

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
            number(&first.report, "/totals/resource_writes")? == 12,
            "initial writes"
        );
        ensure!(
            number(&first.report, "/totals/pages")? == 4,
            "pagination count"
        );
        ensure!(
            number(&first.report, "/writer/committed_pages")? == 4,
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
                session.manifests(account).await? == 1,
                "account manifest isolation"
            );
        }
        let before = session.snapshots().await?;
        ensure!(
            before.iter().all(|row| row.1 == "global"),
            "global root gained a regional identity"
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
            number(&second.report, "/totals/rows")? == 12,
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
        ensure!(
            requests.iter().all(|request| request.path != "/regions"),
            "global-only fleet discovered regions"
        );
        for account in &accounts {
            ensure!(
                requests
                    .iter()
                    .filter(|request| &request.account == account && request.path == "/identity")
                    .count()
                    == 2,
                "identity not verified once per run"
            );
            let mut pages = requests
                .iter()
                .filter(|request| &request.account == account && request.path == "/items")
                .filter_map(|request| request.page)
                .collect::<Vec<_>>();
            pages.sort_unstable();
            ensure!(
                pages == [0, 0, 1, 1],
                "account pagination crossed or repeated"
            );
        }
        ensure!(
            number(&second.report, "/transport/requests_reused")? > 0,
            "shared pool did not reuse TLS connections"
        );
        session.no_live_leases().await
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
        ensure!(session.rows(SECOND).await? == 4, "sibling rows missing");
        let requests = session.peer.scenario.requests()?;
        ensure!(
            requests
                .iter()
                .filter(|request| request.account == FIRST)
                .all(|request| request.path == "/identity"),
            "enumeration started before identity validation"
        );
        ensure!(
            requests.iter().all(|request| request.path != "/regions"),
            "global-only fleet discovered regions"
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
            number(&collected.report, "/totals/accounts_partial")? == 1,
            "partial count"
        );
        ensure!(
            number(&collected.report, "/totals/accounts_complete")? == 1,
            "complete count"
        );
        ensure!(
            number(&collected.report, "/totals/resource_writes")? == 6,
            "committed row accounting"
        );
        let requests = session.peer.scenario.requests()?;
        ensure!(
            requests.iter().all(|request| request.path != "/regions"),
            "global-only fleet discovered regions"
        );
        for account in &accounts {
            ensure!(
                requests
                    .iter()
                    .filter(|request| &request.account == account && request.path == "/items")
                    .count()
                    == 2,
                "account did not consume both pages"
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
    let plan = session.fixture.configure_probe(
        options.roots,
        &options.budget,
        options.binary,
        &options.writer,
    )?;
    let result = async {
        let started = Instant::now();
        let (first, visible) = tokio::try_join!(
            session
                .fixture
                .collect_started(&session.peer, session.database.url(), started),
            session.first_visible_resource(started),
        )?;
        ensure!(
            first.code == Some(0),
            "initial probe incomplete: {}",
            first.report
        );
        let per_account = u64::from(pages)
            .checked_mul(u64::from(rows))
            .and_then(|value| value.checked_mul(u64::from(options.roots)))
            .context("probe account size overflow")?;
        let expected = u64::from(count)
            .checked_mul(per_account)
            .context("probe size overflow")?;
        ensure!(
            number(&first.report, "/totals/resource_writes")? == expected,
            "probe writes mismatch"
        );
        ensure!(
            number(&first.report, "/totals/rows")? == expected,
            "probe rows mismatch"
        );
        let items_per_root = u32::from(pages).checked_mul(u32::from(rows))
            .context("items per root overflow")?;
        let first_sql = session.resource_counts(&accounts, per_account).await?;
        let first_cardinality_verified = started.elapsed();
        let first_exact_us = session.exact_resource_ids(&accounts, options.roots, items_per_root).await?;
        let first_sql_verified = started.elapsed();
        let unchanged_started = Instant::now();
        let unchanged = session
            .fixture
            .collect(&session.peer, session.database.url())
            .await?;
        ensure!(
            unchanged.code == Some(0),
            "unchanged probe incomplete: {}",
            unchanged.report
        );
        ensure!(
            number(&unchanged.report, "/totals/resource_writes")? == 0,
            "unchanged probe rewrote resources"
        );
        ensure!(
            number(&unchanged.report, "/totals/rows")? == expected,
            "unchanged probe row count"
        );
        let unchanged_sql = session.resource_counts(&accounts, per_account).await?;
        let unchanged_cardinality_verified = unchanged_started.elapsed();
        let unchanged_exact_us = session.exact_resource_ids(&accounts, options.roots, items_per_root).await?;
        let unchanged_sql_verified = unchanged_started.elapsed();
        let requests = session.peer.scenario.requests()?;
        ensure!(
            requests.iter().all(|request| request.path != "/regions"),
            "probe discovered regions"
        );
        let expected_requests = u64::from(count).checked_mul(u64::from(options.roots))
            .and_then(|value| value.checked_mul(u64::from(pages)))
            .and_then(|value| value.checked_add(u64::from(count))).context("request count overflow")?;
        ensure!(number(&first.report, "/transport/requests_sent")? == expected_requests, "initial request count");
        ensure!(number(&unchanged.report, "/transport/requests_sent")? == expected_requests, "unchanged request count");
        ensure!(u64::try_from(requests.len())? == expected_requests.checked_mul(2).context("request count overflow")?, "peer request count");
        session.no_live_leases().await?;
        println!(
            "{}",
            json!({
                "probe":"fleet_cli_local_tls_pg","accounts":count,"pages_per_account":u64::from(pages).checked_mul(u64::from(options.roots)),
                "roots_per_account":options.roots,"pages_per_root":pages,
                "rows_per_page":rows,"rows":expected,
                "fixture_response_delay_ms":options.delay_ms,
                "extra_payload_bytes_per_resource":options.payload_bytes,
                "requested_plan":plan,"writer_options":options.writer,
                "first_admission":first.report.get("admission"),
                "unchanged_admission":unchanged.report.get("admission"),
                "peer_peak_in_flight":session.peer.scenario.peak_active(),
                "spawn_to_first_visible_resource_commit_us":visible.as_micros(),
                "commit_observation_poll_ms":2,
                "first_run_us":first.elapsed.as_micros(),
                "unchanged_run_us":unchanged.elapsed.as_micros(),
                "first_start_to_sql_cardinality_verified_us":first_cardinality_verified.as_micros(),
                "first_start_to_sql_identity_verified_us":first_sql_verified.as_micros(),
                "first_exact_identity_verification_us":first_exact_us,
                "unchanged_start_to_sql_cardinality_verified_us":unchanged_cardinality_verified.as_micros(),
                "unchanged_start_to_sql_identity_verified_us":unchanged_sql_verified.as_micros(),
                "unchanged_exact_identity_verification_us":unchanged_exact_us,
                "first_sql_cardinality":first_sql,
                "unchanged_sql_cardinality":unchanged_sql,
                "sql_verification_boundary":"after each fleet run child exits; aggregate verification excluded from collection-only timers; no volume export",
                "first_resource_writes":number(&first.report,"/totals/resource_writes")?,
                "unchanged_resource_writes":number(&unchanged.report,"/totals/resource_writes")?,
                "first_transport":first.report.get("transport"),
                "unchanged_transport":unchanged.report.get("transport"),
                "first_writer":first.report.get("writer"),
                "unchanged_writer":unchanged.report.get("writer"),
                "environment":"local fixture; not AWS or production target hardware"
            })
        );
        Ok(())
    }
    .await;
    session.finish(result).await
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
