use super::*;
use inventory_engine::inventory::{
    CompleteCatalog, DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry,
};

// Use a local provider with an observable side effect. Its output has no
// expiration, so the whole sweep should make exactly one provider call.
fn counting_provider(fixture: &Fixture, fail: bool) -> Result<PathBuf> {
    let script = fixture.root.path().join("provide");
    let output = if fail {
        "exit 1"
    } else {
        r#"echo '{"Version":1,"AccessKeyId":"AKIACTRLCTESTONLY","SecretAccessKey":"fixture-only"}'"#
    };
    std::fs::write(
        &script,
        format!("echo called >> \"$HOME/calls\"\n{output}\n"),
    )?;
    std::fs::write(&fixture.credentials, "")?;
    std::fs::write(
        &fixture.config,
        format!(
            "[profile ctrlc]\nregion=us-east-1\ncredential_process=/bin/sh \"{}\"\n",
            script.display()
        ),
    )?;
    Ok(fixture.root.path().join("calls"))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn bootstrap_reaches_the_wire_while_readiness_is_blocked_then_collects_once() -> Result<()> {
    let modes: &[&[&str]] = &[
        &[],
        &["--direct-page-commits"],
        #[cfg(feature = "memory-shadow")]
        &["--memory-shadow"],
    ];
    for args in modes {
        let fixture = Fixture::create().await?;
        let result = blocked_readiness(&fixture, args).await;
        fixture.database.finish().await?;
        result.with_context(|| format!("startup with {args:?}"))?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn connect_timeout_override_covers_discovery_and_both_regional_handshakes() -> Result<()> {
    let fixture = Fixture::create().await?;
    let (events, mut arrivals) = mpsc::channel(8);
    let peer = Peer::start(fixture.root.path(), events, PeerBehavior::SlowHandshake).await?;
    let child = fixture.spawn_with(&peer, &["--connect-timeout-ms", "10000"])?;
    let output = tokio::time::timeout(Duration::from_secs(40), child.wait_with_output()).await??;
    let served = peer.stop().await;
    fixture.database.finish().await?;
    ensure!(
        output.status.success() && served.is_ok(),
        "delayed TLS sweep exited with {}. Peer {served:?}. stderr {}. stdout {}",
        output.status,
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    ensure_fresh_order(&mut arrivals).await?;
    let stdout = String::from_utf8(output.stdout)?;
    for metric in [
        "api_attempts=4",
        "api_retries=0",
        "tls_deadlines=0",
        "complete=2",
        "work_remaining=0",
    ] {
        ensure!(
            stdout.split_whitespace().any(|field| field == metric),
            "missing {metric} in {stdout}"
        );
    }
    Ok(())
}

async fn create_store(fixture: &Fixture) -> Result<PgStore> {
    let bytes = std::fs::read(&fixture.catalog)?;
    let catalog = CompleteCatalog::from_bytes(&bytes)?;
    Ok(PgStore::create(
        &DatabaseUrl::parse(fixture.database.url())?,
        SchemaRegistry::from_complete(&catalog)?,
        PgWriteConfig::default(),
    )
    .await?)
}

async fn blocked_readiness(fixture: &Fixture, args: &[&str]) -> Result<()> {
    let calls = counting_provider(fixture, false)?;
    create_store(fixture).await?.close().await;
    let url = fixture.database.url();
    // Block the initial schema_version query itself. Locking kind_schemas
    // would only exercise the later store-open step, after readiness.
    let pool = PgPoolOptions::new().max_connections(1).connect(url).await?;
    let mut gate = pool.begin().await?;
    sqlx::query("LOCK TABLE inventory.metadata IN ACCESS EXCLUSIVE MODE")
        .execute(&mut *gate)
        .await?;
    let (events, mut arrivals) = mpsc::channel(8);
    let peer = Peer::start(fixture.root.path(), events, PeerBehavior::BlockedReadiness).await?;
    let child = fixture.spawn_with(&peer, args)?;
    let first = tokio::time::timeout(DEADLINE, arrivals.recv())
        .await?
        .context("no first fresh readiness request")?;
    let second = tokio::time::timeout(DEADLINE, arrivals.recv())
        .await?
        .context("second fresh readiness request did not arrive")?;
    ensure_discovery_pair(&first, &second)?;
    tokio::time::timeout(DEADLINE, async {
        loop {
            let blocked: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM pg_locks WHERE relation='inventory.metadata'::regclass
                 AND database=(SELECT oid FROM pg_database WHERE datname=current_database())
                 AND NOT granted AND pg_backend_pid()=ANY(pg_blocking_pids(pid)))",
            )
            .fetch_one(&mut *gate)
            .await?;
            if blocked {
                return Ok::<_, sqlx::Error>(());
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .context("probe did not reach the readiness lock")??;
    let manifests: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventory.sweeps")
        .fetch_one(&mut *gate)
        .await?;
    ensure!(manifests == 0, "expected no manifests, got {manifests}");
    ensure!(
        arrivals.try_recv().is_err(),
        "unexpected third AWS request while readiness responses were held"
    );
    peer.release_readiness()?;
    ensure!(
        tokio::time::timeout(Duration::from_millis(100), arrivals.recv())
            .await
            .is_err(),
        "regional collection began while PostgreSQL readiness remained blocked"
    );
    gate.rollback().await?;
    let output = tokio::time::timeout(DEADLINE, child.wait_with_output()).await??;
    peer.stop().await?;
    ensure!(
        output.status.success(),
        "sweep failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    ensure_instance_collection(&mut arrivals).await?;
    ensure!(
        std::fs::read_to_string(calls)? == "called\n",
        "credential provider call count changed"
    );
    let stdout = String::from_utf8(output.stdout)?;
    for metric in [
        "api_attempts=4",
        "requests_sent=4",
        "complete=2",
        "work_remaining=0",
    ] {
        ensure!(
            stdout.split_whitespace().any(|field| field == metric),
            "missing {metric} in {stdout}"
        );
    }
    let phases = stdout
        .lines()
        .find(|line| line.starts_with("phase_wall_ms "))
        .context("no phase timing")?;
    ensure!(
        !phases.contains("unavailable"),
        "missing bootstrap or commit timing in {phases}"
    );
    let completed: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory.sweeps WHERE account=$1 AND completed<>0",
    )
    .bind(ACCOUNT)
    .fetch_one(&pool)
    .await?;
    ensure!(
        completed == 1,
        "expected one completed collection, got {completed}"
    );
    pool.close().await;
    Ok(())
}

fn ensure_discovery_pair(first: &str, second: &str) -> Result<()> {
    ensure!(
        (first == "GetCallerIdentity" && second == "DescribeRegions")
            || (first == "DescribeRegions" && second == "GetCallerIdentity"),
        "fresh identity and region discovery must each arrive once before either reply: {first}, {second}"
    );
    Ok(())
}

async fn next_action(arrivals: &mut mpsc::Receiver<String>) -> Result<String> {
    Ok(tokio::time::timeout(DEADLINE, arrivals.recv())
        .await?
        .context("peer stopped before expected AWS action")?)
}

async fn ensure_instance_collection(arrivals: &mut mpsc::Receiver<String>) -> Result<()> {
    let first = next_action(arrivals).await?;
    let second = next_action(arrivals).await?;
    ensure!(
        first == "DescribeInstances" && second == "DescribeInstances",
        "collection must start after identity and region discovery: {first}, {second}"
    );
    ensure!(
        arrivals.try_recv().is_err(),
        "unexpected extra AWS action after collection"
    );
    Ok(())
}

async fn ensure_fresh_order(arrivals: &mut mpsc::Receiver<String>) -> Result<()> {
    let first = next_action(arrivals).await?;
    let second = next_action(arrivals).await?;
    ensure_discovery_pair(&first, &second)?;
    ensure_instance_collection(arrivals).await
}

pub(super) async fn ensure_resume_order(
    arrivals: &mut mpsc::Receiver<String>,
) -> Result<()> {
    ensure!(
        next_action(arrivals).await? == "GetCallerIdentity",
        "resume must call identity before region discovery"
    );
    ensure!(
        next_action(arrivals).await? == "DescribeRegions",
        "resume must discover regions after identity"
    );
    ensure_instance_collection(arrivals).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn invalid_selector_or_missing_resume_schema_never_starts_aws_or_initializes_postgres()
-> Result<()> {
    let fixture = Fixture::create().await?;
    let calls = counting_provider(&fixture, true)?;
    let (events, mut arrivals) = mpsc::channel(8);
    let peer = Peer::start(fixture.root.path(), events, PeerBehavior::Observe).await?;
    let cases: &[(&[&str], i32, &str)] = &[
        (&["--service", "unknown-service"], 2, "invalid --service"),
        (&["--resume"], 1, "cannot resume a missing inventory schema"),
    ];
    for &(args, code, message) in cases {
        let child = fixture.spawn_with(&peer, args)?;
        let output = tokio::time::timeout(DEADLINE, child.wait_with_output()).await??;
        let diagnostic = String::from_utf8_lossy(&output.stderr);
        ensure!(
            output.status.code() == Some(code) && diagnostic.contains(message),
            "unexpected failure for {args:?}: {diagnostic}"
        );
        ensure!(
            !calls.exists(),
            "invalid selector unexpectedly invoked credential provider"
        );
    }
    let child = fixture.spawn(&peer, false)?;
    let output = tokio::time::timeout(DEADLINE, child.wait_with_output()).await??;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.code() == Some(1) && diagnostic.contains("AWS credential provider failed"),
        "unexpected credential failure: {diagnostic}"
    );
    ensure!(
        std::fs::read_to_string(calls)? == "called\n",
        "credential provider call count changed"
    );
    peer.stop().await?;
    ensure!(arrivals.recv().await.is_none(), "unexpected AWS action");
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(fixture.database.url())
        .await?;
    let created: bool = sqlx::query_scalar("SELECT to_regnamespace('inventory') IS NOT NULL")
        .fetch_one(&pool)
        .await?;
    ensure!(
        !created,
        "missing resume schema was unexpectedly initialized"
    );
    pool.close().await;
    fixture.database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB; signed local TLS endpoint"]
async fn resume_cannot_adopt_another_accounts_pending_work() -> Result<()> {
    use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
    use inventory_engine::inventory::{SweepId, WorkSpec};

    let fixture = Fixture::create().await?;
    let store = create_store(&fixture).await?;
    let owner = AccountId::parse("999999999999")?;
    let sweep = SweepId::new("another-account".to_owned())?;
    let scope = ScopeKey::new(
        owner.clone(),
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?;
    store.create_sweep_manifest(&sweep, owner.as_str()).await?;
    store
        .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, Vec::new())?])
        .await?;

    let (events, mut arrivals) = mpsc::channel(8);
    let peer = Peer::start(fixture.root.path(), events, PeerBehavior::Observe).await?;
    let child = fixture.spawn(&peer, true)?;
    let output = tokio::time::timeout(DEADLINE, child.wait_with_output()).await??;
    peer.stop().await?;
    let diagnostic = String::from_utf8_lossy(&output.stderr);
    ensure!(
        output.status.code() == Some(1) && diagnostic.contains("no pending sweep to resume"),
        "unexpected resume result for {ACCOUNT}: {diagnostic}"
    );
    ensure!(
        arrivals.recv().await.as_deref() == Some("GetCallerIdentity"),
        "identity discovery did not run first"
    );
    ensure!(
        arrivals.recv().await.as_deref() == Some("DescribeRegions"),
        "region discovery did not run second"
    );
    ensure!(arrivals.recv().await.is_none(), "unexpected AWS action");
    ensure!(
        store.discover_active_sweep_for(&owner).await? == Some(sweep),
        "resume selected a different sweep"
    );
    ensure!(
        fixture.pending_work_and_instance_records().await? == (1, 0, 0),
        "foreign account work or instances changed"
    );
    store.close().await;
    fixture.database.finish().await?;
    Ok(())
}
