#![cfg(feature = "sweep")]

#[path = "sweep_pagination_contract/catalog.rs"]
mod catalog;
#[path = "sweep_pagination_contract/peer.rs"]
mod peer;
#[path = "sweep_pagination_contract/state.rs"]
mod state;
#[path = "sweep_pagination_contract/stdout.rs"]
mod stdout;
use catalog::Fixture;
use peer::{Gate, Pages, Peer};
use state::{
    Summary, assert_nested_resources, assert_queue, assert_resources, assert_summary, expire_leases,
};

use anyhow::{Context, Result, ensure};
use catalog_tool::{endpoints, kind_map, names, overlay, runtime_catalog, smithy};
use inventory_core::{
    catalog::runtime::{PlanPurpose, RuntimeCatalog},
    record::{FieldId, ValueRef},
};
#[cfg(feature = "memory-shadow")]
use inventory_engine::inventory::{PgStore, PgWriteConfig, SchemaRegistry};
use inventory_harness::postgres::{TestDatabase, admin_url};
use rcgen::{BasicConstraints, CertificateParams, IsCa, KeyPair};
use rustls_pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use serde_json::json;
#[cfg(feature = "memory-shadow")]
use sqlx::{Connection, PgConnection};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    process::{Output, Stdio},
    sync::Arc,
    time::Duration,
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    process::{Child, Command},
    sync::oneshot,
    task::JoinHandle,
};
use tokio_rustls::TlsAcceptor;

const DEADLINE: Duration = Duration::from_secs(20);
const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const GLOBAL_REGION: &str = "global";
const KIND: &str = "AWS::Route53::TrafficPolicyInstance";
const EC2_KIND: &str = "AWS::EC2::Instance";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn sweep_persists_every_traffic_policy_instance_when_the_full_marker_tuple_advances_and_optional_token_disappears()
-> Result<()> {
    let fixture = Fixture::create().await?;
    let peer = Peer::start(fixture.root.path(), Pages::Advancing, None).await?;
    let output = fixture.collect(&peer, false).await?;
    assert_summary(
        &output,
        &Summary {
            code: 0,
            writes: 6,
            rows: 6,
            complete: 1,
            partial: 0,
            failed: 0,
            pending: 6,
            requests: 6,
            pages: 4,
            claims: 1,
            never_throttled: 3,
        },
    )?;
    assert_resources(
        &fixture.database,
        &[
            ("tpi-alpha", "alpha.example.", "A"),
            ("tpi-beta", "beta.example.", "A"),
            ("tpi-same-a", "same.example.", "A"),
            ("tpi-same-aaaa", "same.example.", "AAAA"),
            ("tpi-same-mx", "same.example.", "MX"),
            ("tpi-zeta", "zeta.example.", "A"),
        ],
    )
    .await?;
    assert_queue(&fixture.database, 0, &[("complete", 1)], 3).await?;
    state::assert_published_effect_counts(&fixture.database).await?;
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn sweep_flattens_ec2_reservations_keeps_owner_tags_and_continues() -> Result<()> {
    // Given: DescribeInstances returns multiple reservations, a foreign owner, and an empty reservation.
    let fixture = Fixture::create_ec2().await?;
    let peer = Peer::start(fixture.root.path(), Pages::Ec2, None).await?;

    // When: the public sweep CLI traverses both DescribeInstances pages.
    let output = fixture.collect(&peer, false).await?;

    // Then: only owned instances are stored, each with its reservation owner and tags.
    assert_summary(
        &output,
        &Summary {
            code: 0,
            writes: 3,
            rows: 3,
            complete: 1,
            partial: 0,
            failed: 0,
            pending: 3,
            requests: 4,
            pages: 2,
            claims: 1,
            never_throttled: 3,
        },
    )?;
    assert_nested_resources(&fixture.database, fixture.owner_field()?).await?;
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn sweep_reports_partial_and_stops_when_the_entire_traffic_policy_marker_tuple_repeats()
-> Result<()> {
    let fixture = Fixture::create().await?;
    let peer = Peer::start(fixture.root.path(), Pages::Repeated, None).await?;
    let output = fixture.collect(&peer, false).await?;
    let peer_requests = peer.request_tally()?;
    let observed_attempts = peer::assert_repeated_request_sequence(&peer_requests)?;
    assert_summary(
        &output,
        &Summary {
            code: 2,
            writes: 3,
            rows: 3,
            complete: 0,
            partial: 1,
            failed: 0,
            pending: 3,
            requests: observed_attempts,
            pages: 2,
            claims: 1,
            never_throttled: 3,
        },
    )?;
    assert_resources(
        &fixture.database,
        &[
            ("tpi-alpha", "alpha.example.", "A"),
            ("tpi-beta", "beta.example.", "A"),
            ("tpi-same-a", "same.example.", "A"),
        ],
    )
    .await?;
    assert_queue(&fixture.database, 0, &[("partial", 1)], 1).await?;
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn sweep_rejects_a_truncated_page_missing_a_required_tuple_component_atomically() -> Result<()>
{
    let fixture = Fixture::create().await?;
    let peer = Peer::start(fixture.root.path(), Pages::MissingRequired, None).await?;
    let output = fixture.collect(&peer, false).await?;
    assert_summary(
        &output,
        &Summary {
            code: 2,
            writes: 0,
            rows: 0,
            complete: 0,
            partial: 0,
            failed: 1,
            pending: 0,
            requests: 3,
            pages: 0,
            claims: 1,
            never_throttled: 3,
        },
    )?;
    assert_resources(&fixture.database, &[]).await?;
    assert_queue(&fixture.database, 0, &[("failed", 1)], 0).await?;
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn sweep_resumes_the_durable_full_marker_tuple_without_replaying_committed_policy_instances()
-> Result<()> {
    let fixture = Fixture::create().await?;
    let (arrived_tx, arrived_rx) = oneshot::channel();
    let (release_tx, release_rx) = oneshot::channel();
    let gate = Gate {
        arrived: arrived_tx,
        release: release_rx,
    };
    let peer = Peer::start(fixture.root.path(), Pages::Advancing, Some(gate)).await?;
    let mut interrupted = fixture.spawn(&peer, false)?;
    tokio::time::timeout(DEADLINE, arrived_rx).await??;
    state::wait_for_resource_total(&fixture.database, 3).await?;
    interrupted.kill().await?;
    let interrupted_output =
        tokio::time::timeout(DEADLINE, interrupted.wait_with_output()).await??;
    anyhow::ensure!(!interrupted_output.status.success());
    assert_resources(
        &fixture.database,
        &[
            ("tpi-alpha", "alpha.example.", "A"),
            ("tpi-beta", "beta.example.", "A"),
            ("tpi-same-a", "same.example.", "A"),
        ],
    )
    .await?;
    assert_queue(&fixture.database, 1, &[], 2).await?;
    let original_sweep_ids = state::sweep_ids(&fixture.database).await?;
    check_eq!(original_sweep_ids.len(), 1);
    release_tx
        .send(())
        .map_err(|_| anyhow::anyhow!("checkpoint gate stopped before release"))?;
    let refused = fixture.collect(&peer, true).await?;
    anyhow::ensure!(!refused.status.success());
    anyhow::ensure!(String::from_utf8_lossy(&refused.stderr).contains("sweep has live leases"));
    assert_queue(&fixture.database, 1, &[], 2).await?;
    expire_leases(&fixture.database).await?;
    let output = fixture.collect(&peer, true).await?;
    assert_summary(
        &output,
        &Summary {
            code: 0,
            writes: 3,
            rows: 6,
            complete: 1,
            partial: 0,
            failed: 0,
            pending: 6,
            requests: 4,
            pages: 2,
            never_throttled: 3,
            claims: 1,
        },
    )?;
    assert_resources(
        &fixture.database,
        &[
            ("tpi-alpha", "alpha.example.", "A"),
            ("tpi-beta", "beta.example.", "A"),
            ("tpi-same-a", "same.example.", "A"),
            ("tpi-same-aaaa", "same.example.", "AAAA"),
            ("tpi-same-mx", "same.example.", "MX"),
            ("tpi-zeta", "zeta.example.", "A"),
        ],
    )
    .await?;
    assert_queue(&fixture.database, 0, &[("complete", 1)], 3).await?;
    check_eq!(
        state::sweep_ids(&fixture.database).await?,
        original_sweep_ids
    );
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

#[cfg(feature = "memory-shadow")]
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn memory_shadow_publishes_complete_generated_sdk_inventory_and_reports_commit_time()
-> Result<()> {
    let durable_fixture = Fixture::create().await?;
    let durable_peer = Peer::start(durable_fixture.root.path(), Pages::Advancing, None).await?;
    let durable_output = durable_fixture.collect(&durable_peer, false).await?;
    check_eq!(
        durable_output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&durable_output.stderr)
    );
    let durable_effects = state::effect_snapshot(&durable_fixture.database, ACCOUNT).await?;
    durable_peer.stop().await?;
    durable_fixture.database.finish().await?;

    let fixture = Fixture::create().await?;
    let peer = Peer::start(fixture.root.path(), Pages::Advancing, None).await?;
    let output = fixture.collect_mode(&peer, false, true).await?;
    assert_summary(
        &output,
        &Summary {
            code: 0,
            writes: 6,
            rows: 6,
            complete: 1,
            partial: 0,
            failed: 0,
            pending: 6,
            requests: 6,
            pages: 4,
            claims: 1,
            never_throttled: 3,
        },
    )?;
    let stderr = String::from_utf8_lossy(&output.stderr);
    let publication = stderr
        .lines()
        .find(|line| line.starts_with("memory_shadow_publication=durable_complete publish_ms="))
        .context("durable publication did not report its elapsed time")?;
    eprintln!("{publication}");
    anyhow::ensure!(
        String::from_utf8_lossy(&output.stdout)
            .lines()
            .any(|line| line == "collector_writer_synchronous_commit=on")
    );
    assert_resources(
        &fixture.database,
        &[
            ("tpi-alpha", "alpha.example.", "A"),
            ("tpi-beta", "beta.example.", "A"),
            ("tpi-same-a", "same.example.", "A"),
            ("tpi-same-aaaa", "same.example.", "AAAA"),
            ("tpi-same-mx", "same.example.", "MX"),
            ("tpi-zeta", "zeta.example.", "A"),
        ],
    )
    .await?;
    assert_queue(&fixture.database, 0, &[("complete", 1)], 3).await?;
    state::assert_published_effect_counts(&fixture.database).await?;
    check_eq!(
        state::effect_snapshot(&fixture.database, ACCOUNT).await?,
        durable_effects,
        "memory publication differed from the default durable writer",
    );
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

#[cfg(feature = "memory-shadow")]
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn memory_shadow_keeps_interrupted_scan_volatile_then_durable_sweep_publishes_exact_rows()
-> Result<()> {
    let fixture = Fixture::create().await?;
    let (arrived_tx, arrived_rx) = oneshot::channel();
    let (release_tx, release_rx) = oneshot::channel();
    let gate = Gate {
        arrived: arrived_tx,
        release: release_rx,
    };
    let peer = Peer::start(fixture.root.path(), Pages::Advancing, Some(gate)).await?;
    let mut interrupted = fixture.spawn_mode(&peer, false, true)?;
    tokio::time::timeout(DEADLINE, arrived_rx).await??;

    // The memory run has fetched its first continuation but must have no
    // durable inventory, cursor, outcome, or outbox effects before publication.
    state::assert_no_publication(&fixture.database).await?;

    interrupted.kill().await?;
    let interrupted_output =
        tokio::time::timeout(DEADLINE, interrupted.wait_with_output()).await??;
    anyhow::ensure!(!interrupted_output.status.success());
    state::assert_no_publication(&fixture.database).await?;
    release_tx
        .send(())
        .map_err(|_| anyhow::anyhow!("checkpoint gate stopped before release"))?;

    // Normal durable recovery remains the default and is able to complete the
    // same endpoint traversal after the volatile process is gone.
    let peer = Peer::start(fixture.root.path(), Pages::Advancing, None).await?;
    let output = fixture.collect(&peer, false).await?;
    check_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    assert_resources(
        &fixture.database,
        &[
            ("tpi-alpha", "alpha.example.", "A"),
            ("tpi-beta", "beta.example.", "A"),
            ("tpi-same-a", "same.example.", "A"),
            ("tpi-same-aaaa", "same.example.", "AAAA"),
            ("tpi-same-mx", "same.example.", "MX"),
            ("tpi-zeta", "zeta.example.", "A"),
        ],
    )
    .await?;
    assert_queue(&fixture.database, 0, &[("complete", 1)], 3).await?;
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}

#[cfg(feature = "memory-shadow")]
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn ctrl_c_during_blocked_memory_publication_aborts_before_commit_and_cleans_up() -> Result<()>
{
    let fixture = Fixture::create().await?;
    fixture.initialize_schema().await?;
    let peer = Peer::start(fixture.root.path(), Pages::Advancing, None).await?;
    let mut blocker = PgConnection::connect(fixture.database.url()).await?;
    sqlx::query(
        "CREATE FUNCTION inventory.wait_for_shadow_cli_test() RETURNS trigger
         LANGUAGE plpgsql AS $$ BEGIN
           PERFORM pg_advisory_xact_lock(935173, 432292);
           RETURN NEW;
         END $$",
    )
    .execute(&mut blocker)
    .await?;
    sqlx::query(
        "CREATE TRIGGER wait_for_shadow_cli_test BEFORE INSERT ON inventory.sweeps
         FOR EACH ROW EXECUTE FUNCTION inventory.wait_for_shadow_cli_test()",
    )
    .execute(&mut blocker)
    .await?;
    sqlx::query("SELECT pg_advisory_lock(935173, 432292)")
        .execute(&mut blocker)
        .await?;
    let blocker_pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut blocker)
        .await?;

    let mut child = fixture.spawn_mode(&peer, false, true)?;
    let blocked = tokio::time::timeout(DEADLINE, async {
        loop {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_stat_activity
                 WHERE datname=current_database() AND wait_event_type='Lock'
                   AND wait_event='advisory' AND $1 = ANY(pg_blocking_pids(pid))
                   AND query ILIKE '%INSERT INTO inventory.sweeps%')",
            )
            .bind(blocker_pid)
            .fetch_one(&mut blocker)
            .await?;
            if blocked {
                return Ok::<_, sqlx::Error>(());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    });
    tokio::select! {
        reached = blocked => reached.context("publication never reached the held advisory lock")??,
        status = child.wait() => {
            status.context("waiting for memory shadow to reach publication")?;
            let output = child.wait_with_output().await?;
            anyhow::bail!(
                "memory shadow exited before the lock: {}",
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }

    let pid = child
        .id()
        .ok_or_else(|| anyhow::anyhow!("memory shadow process exited before publication"))?;
    let signal = Command::new("kill")
        .args(["-INT", &pid.to_string()])
        .status()
        .await?;
    ensure!(signal.success(), "sending SIGINT to memory shadow failed");
    let output = tokio::time::timeout(DEADLINE, child.wait_with_output())
        .await
        .context("memory shadow did not exit after SIGINT while publication was blocked")??;
    ensure!(
        !output.status.success(),
        "cancelled memory shadow reported success"
    );
    ensure!(
        !String::from_utf8_lossy(&output.stderr)
            .contains("memory_shadow_publication=durable_complete"),
        "cancelled publication was acknowledged as durable"
    );

    let unlocked: bool = sqlx::query_scalar("SELECT pg_advisory_unlock(935173, 432292)")
        .fetch_one(&mut blocker)
        .await?;
    anyhow::ensure!(unlocked);
    blocker.close().await?;
    state::assert_no_publication(&fixture.database).await?;
    peer.stop().await?;
    fixture.database.finish().await.map_err(Into::into)
}
