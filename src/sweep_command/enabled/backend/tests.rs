use super::*;
use anyhow::Context as _;
use clap::Parser;
use inventory_engine::inventory::{PendingProjection, ProjectionAck, ProjectionStore};
use inventory_harness::postgres::{TestDatabase, admin_url};
use std::time::Instant;

#[derive(Parser)]
struct Options {
    #[command(flatten)]
    sweep: SweepArgs,
}

fn options(database: &str) -> Result<SweepArgs> {
    Ok(Options::try_parse_from(["test", "--database", database])?.sweep)
}

#[test]
fn owned_catalog_retains_one_buffer_until_the_last_handle_is_released() -> Result<()> {
    let bytes = crate::catalog::embedded().to_vec();
    let original = bytes.as_ptr();
    let owner = Arc::new(owned_catalog::OwnedCatalog::try_new(bytes, |data| {
        CompleteCatalog::from_bytes(data)
    })?);
    let worker = Arc::clone(&owner);
    drop(owner);
    assert_eq!(worker.borrow_dependent().raw_bytes().as_ptr(), original);
    let cell = Arc::try_unwrap(worker)
        .map_err(|_| anyhow::anyhow!("catalog still shared after handoff"))?;
    let recovered = cell.into_owner();
    assert_eq!(recovered.as_ptr(), original);
    assert_eq!(recovered, crate::catalog::embedded());
    Ok(())
}

#[test]
fn rejected_catalog_returns_the_original_buffer() -> Result<()> {
    let invalid = vec![0xff];
    let original = invalid.as_ptr();
    let (recovered, _) = owned_catalog::OwnedCatalog::try_new_or_recover(invalid, |data| {
        CompleteCatalog::from_bytes(data)
    })
    .err()
    .context("invalid catalog unexpectedly accepted")?;
    assert_eq!(recovered.as_ptr(), original);
    assert_eq!(recovered, [0xff]);
    Ok(())
}

#[cfg(feature = "memory-shadow")]
#[test]
fn given_memory_shadow_without_bounds_when_parsed_then_defaults_are_valid() -> Result<()> {
    let parsed = Options::try_parse_from(["test", "--database", "unused", "--memory-shadow"])?;
    assert_eq!(parsed.sweep.memory_shadow_max_items, 50_000);
    assert!(parsed.sweep.validate().is_ok());
    Ok(())
}

#[test]
fn given_repeated_service_selectors_when_parsed_then_order_and_qualification_are_preserved()
-> Result<()> {
    let parsed = Options::try_parse_from([
        "test",
        "--database",
        "unused",
        "--service",
        "ec2:DescribeVpcs",
        "--service",
        "sts",
    ])?;
    assert_eq!(parsed.sweep.services, ["ec2:DescribeVpcs", "sts"]);
    assert!(options("unused")?.services.is_empty());
    Ok(())
}

#[test]
fn standalone_connect_timeout_accepts_milliseconds_within_the_operation_budget() -> Result<()> {
    assert_eq!(options("unused")?.connect_timeout_ms, None);
    let parse = |value: &str| {
        Options::try_parse_from([
            "test",
            "--database",
            "unused",
            "--connect-timeout-ms",
            value,
        ])
    };
    for millis in [1, 10_000, 30_000] {
        assert_eq!(
            parse(&millis.to_string())?.sweep.connect_timeout_ms,
            Some(millis)
        );
    }
    for invalid in ["0", "30001", "18446744073709551616"] {
        assert_eq!(
            parse(invalid)
                .err()
                .context("invalid deadline accepted")?
                .kind(),
            clap::error::ErrorKind::ValueValidation
        );
    }
    Ok(())
}

#[test]
fn given_transport_flags_when_parsed_then_sweep_receives_the_pool_settings() -> Result<()> {
    let parsed = Options::try_parse_from([
        "test",
        "--database",
        "unused",
        "--idle-timeout-ms",
        "10000",
        "--pool-idle-per-host",
        "32",
    ])?;
    let config = config(&parsed.sweep, 0, std::time::Instant::now());
    assert_eq!(
        config.idle_timeout,
        Some(std::time::Duration::from_secs(10))
    );
    assert_eq!(config.pool_idle_per_host, Some(32));
    Ok(())
}

#[test]
fn given_child_transport_environment_when_parsed_then_sweep_receives_the_pool_settings()
-> Result<()> {
    const TEST_NAME: &str =
        "given_child_transport_environment_when_parsed_then_sweep_receives_the_pool_settings";
    const MARKER: &str = "INVENTORY_TEST_TRANSPORT_ENV";
    if std::env::var_os(MARKER).is_some() {
        let parsed = options("unused")?;
        let config = config(&parsed, 0, std::time::Instant::now());
        assert_eq!(
            config.idle_timeout,
            Some(std::time::Duration::from_secs(10))
        );
        assert_eq!(config.pool_idle_per_host, Some(32));
        return Ok(());
    }
    let output = std::process::Command::new(std::env::current_exe()?)
        .arg(TEST_NAME)
        .env(MARKER, "1")
        .env("INVENTORY_SWEEP_IDLE_TIMEOUT_MS", "10000")
        .env("INVENTORY_SWEEP_POOL_IDLE_PER_HOST", "32")
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    Ok(())
}

#[tokio::test]
async fn given_unknown_service_selector_when_sweep_runs_then_exit_two_precedes_database_creation()
-> Result<()> {
    assert_unknown_selector("unknown-service").await?;
    assert_unknown_selector("ec2:NoSuchOperation").await
}

async fn assert_unknown_selector(selector: &str) -> Result<()> {
    let root = tempfile::tempdir()?;
    let database = root.path().join("inventory.bin");
    let options = Options::try_parse_from([
        "test",
        "--database",
        database
            .to_str()
            .context("test database path must be UTF-8")?,
        "--service",
        selector,
    ])?
    .sweep;
    assert_eq!(run(&options).await?, std::process::ExitCode::from(2));
    assert!(!database.exists());
    assert_eq!(std::fs::read_dir(root.path())?.count(), 0);
    Ok(())
}

#[test]
fn given_database_password_when_debugged_or_clap_rejects_another_value_then_secret_is_hidden()
-> Result<()> {
    let database = "postgres://user:super-secret@localhost/inventory";
    let options = options(database)?;
    assert!(!format!("{options:?}").contains("super-secret"));
    let error = Options::try_parse_from([
        "test",
        "--database",
        database,
        "--account-execution-workers",
        "invalid",
    ])
    .err()
    .context("invalid account worker count was accepted")?;
    assert!(!error.to_string().contains("super-secret"));
    Ok(())
}

#[test]
fn given_child_database_environment_when_parsed_then_database_argument_is_optional() -> Result<()> {
    const MARKER: &str = "INVENTORY_TEST_DATABASE_ENV";
    const DATABASE: &str = "postgres://user:private-password@localhost/inventory";
    if std::env::var_os(MARKER).is_some() {
        let parsed = Options::try_parse_from(["test"])?;
        assert!(parsed.sweep.database.as_str() == DATABASE);
        assert!(!format!("{:?}", parsed.sweep).contains("private-password"));
        return Ok(());
    }
    let output = std::process::Command::new(std::env::current_exe()?)
        .arg("given_child_database_environment_when_parsed_then_database_argument_is_optional")
        .env(MARKER, "1")
        .env("INVENTORY_SWEEP_DATABASE", DATABASE)
        .output()?;
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stdout)
    );
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL and the locally generated catalog"]
async fn given_full_catalog_when_native_cli_store_is_created_and_resumed_then_schema_and_rebuild_round_trip()
-> Result<()> {
    let database = TestDatabase::create(&admin_url()?).await?;
    let result = native_contract(database.url()).await;
    database.finish().await?;
    result
}

async fn open_test_store(options: &SweepArgs, catalog: &CompleteCatalog<'_>) -> Result<PgStore> {
    let probe = probe_postgres(options, std::time::Instant::now())?.await??;
    open_postgres(probe, catalog).await
}

async fn native_contract(url: &str) -> Result<()> {
    let mut options = options(url)?;
    let bytes = read_catalog(&options.catalog)?;
    let catalog = CompleteCatalog::from_bytes(&bytes)?;
    options.resume = true;
    let error = open_test_store(&options, &catalog)
        .await
        .err()
        .context("missing schema resumed")?;
    assert_eq!(
        error.to_string(),
        "cannot resume a missing inventory schema"
    );
    options.resume = false;
    create_native(&options, &catalog).await?;
    options.resume = true;
    reopen_native(&options, &catalog).await
}

async fn create_native(options: &SweepArgs, catalog: &CompleteCatalog<'_>) -> Result<()> {
    let started = Instant::now();
    let store = open_test_store(options, catalog).await?;
    eprintln!(
        "P11 committed_catalog kinds={} create_ms={}",
        store.registry().schemas().len(),
        started.elapsed().as_millis()
    );
    let result = rebuild_contract(&store).await;
    store.close().await;
    result
}

async fn reopen_native(options: &SweepArgs, catalog: &CompleteCatalog<'_>) -> Result<()> {
    let started = Instant::now();
    let store = open_test_store(options, catalog).await?;
    assert_eq!(store.registry().schemas().len(), catalog.schemas().len());
    assert!(
        store
            .registry()
            .schemas()
            .iter()
            .all(|schema| schema.table().as_str().len() <= 63)
    );
    eprintln!(
        "P11 committed_catalog kinds={} reopen_ms={}",
        store.registry().schemas().len(),
        started.elapsed().as_millis()
    );
    store.close().await;
    Ok(())
}

async fn marker(store: &PgStore) -> Result<PendingProjection> {
    store.request_graph_rebuild().await?;
    let mut rows = store.drain_projection(1).await?;
    assert_eq!(rows.len(), 1);
    let marker = rows.pop().context("rebuild marker is missing")?;
    assert!(marker.full_rebuild && marker.key.is_none());
    Ok(marker)
}

async fn rebuild_contract(store: &PgStore) -> Result<()> {
    let old = marker(store).await?;
    let current = marker(store).await?;
    assert!(current.revision > old.revision);
    verify_acknowledgments(store, old, current).await
}

async fn verify_acknowledgments(
    store: &PgStore,
    old: PendingProjection,
    current: PendingProjection,
) -> Result<()> {
    assert_eq!(acknowledge(store, old).await?, 0);
    assert_eq!(acknowledge(store, current).await?, 1);
    let state = store.projection_state().await?;
    assert_eq!(state.pending, 0);
    assert!(!state.rebuild_required);
    Ok(())
}

async fn acknowledge(store: &PgStore, marker: PendingProjection) -> Result<u64> {
    Ok(store
        .ack_projection(ProjectionAck {
            key: None,
            revision: marker.revision,
        })
        .await?)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn transport_profile_and_probe_progress_while_the_calling_thread_decodes_the_catalog()
-> Result<()> {
    let (started, arrivals) = std::sync::mpsc::sync_channel(3);
    let release = CancellationToken::new();
    let input = |name: &'static str| {
        let started_copy = started.clone();
        let release_copy = release.clone();
        async move {
            started_copy.send(name)?;
            release_copy.cancelled().await;
            Ok(name)
        }
    };
    let probe = start_input(input("postgres"));
    let profile = start_input(input("profile"));
    let transport = start_input(input("transport"));
    let mut observed = [
        arrivals.recv_timeout(Duration::from_secs(5))?,
        arrivals.recv_timeout(Duration::from_secs(5))?,
        arrivals.recv_timeout(Duration::from_secs(5))?,
    ];
    observed.sort();
    assert_eq!(observed, ["postgres", "profile", "transport"]);
    release.cancel();
    let ((credentials, client), readiness) =
        await_inputs(probe, profile, false, transport, async |p| Ok(p)).await?;
    assert_eq!(client, "transport");
    assert_eq!((readiness.await?, credentials), ("postgres", "profile"));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn fresh_profile_can_bootstrap_before_probe_returns_but_resume_waits() -> Result<()> {
    for resume in [false, true] {
        let (release, gate) = tokio::sync::oneshot::channel();
        let probe = start_input(async move { Ok(gate.await?) });
        let profile = start_input(async { Ok("validated") });
        let resolved = CancellationToken::new();
        let inputs = await_inputs(
            probe,
            profile,
            resume,
            start_input(async { Ok(()) }),
            async |p| {
                resolved.cancel();
                Ok(p)
            },
        );
        tokio::pin!(inputs);
        let before_release = tokio::time::timeout(Duration::from_secs(1), &mut inputs).await;
        assert_eq!(before_release.is_err(), resume);
        assert_eq!(resolved.is_cancelled(), !resume);
        assert!(release.send("ready").is_ok());
        let ((credentials, ()), readiness) = match before_release {
            Ok(result) => result?,
            Err(_) => inputs.await?,
        };
        assert_eq!(credentials, "validated");
        assert_eq!(readiness.await?, "ready");
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn resume_resolves_no_credentials_until_the_store_has_started() -> Result<()> {
    for ready in [false, true] {
        let (open, opened) = tokio::sync::oneshot::channel::<Result<&str>>();
        let resolved = CancellationToken::new();
        let inputs = await_inputs_starting_store(
            start_input(async { Ok("probe") }),
            start_input(async { Ok("profile") }),
            true,
            start_input(async { Ok(()) }),
            |_| start_input(async move { opened.await? }),
            async |profile| {
                resolved.cancel();
                Ok(profile)
            },
        );
        tokio::pin!(inputs);
        assert!(
            tokio::time::timeout(Duration::from_secs(1), &mut inputs)
                .await
                .is_err()
        );
        assert!(!resolved.is_cancelled());
        let outcome = if ready {
            Ok("store")
        } else {
            Err(anyhow::anyhow!("schema is not current"))
        };
        assert!(open.send(outcome).is_ok());
        match inputs.await {
            Ok(((credentials, ()), store)) => {
                assert_eq!((credentials, store.await??), ("profile", "store"));
            }
            Err(error) => assert_eq!(error.to_string(), "schema is not current"),
        }
        assert_eq!(resolved.is_cancelled(), ready);
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn failed_readiness_cancels_a_stalled_profile() -> Result<()> {
    let probe = start_input(async { Err::<(), _>(anyhow::anyhow!("probe failed")) });
    let (guard, dropped) = tokio::sync::oneshot::channel::<()>();
    let profile = start_input(async move {
        let _guard = guard;
        std::future::pending::<Result<()>>().await
    });
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        await_inputs(
            probe,
            profile,
            false,
            start_input(async { Ok(()) }),
            async |p| Ok(p),
        ),
    )
    .await?;
    assert_eq!(
        result.err().context("unexpected success")?.to_string(),
        "probe failed"
    );
    assert!(dropped.await.is_err());
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn invalid_profile_drops_a_pending_read_only_probe() -> Result<()> {
    let (started, waiting) = tokio::sync::oneshot::channel();
    let (guard, dropped) = tokio::sync::oneshot::channel::<()>();
    let probe = start_input(async move {
        let _probe = guard;
        assert!(started.send(()).is_ok());
        std::future::pending::<Result<()>>().await
    });
    let profile = start_input(async move {
        waiting.await?;
        Err::<(), _>(anyhow::anyhow!("invalid profile"))
    });
    let result = tokio::time::timeout(
        Duration::from_secs(1),
        await_inputs(
            probe,
            profile,
            false,
            start_input(async { Ok(()) }),
            async |p| Ok(p),
        ),
    )
    .await?;
    assert_eq!(
        result.err().context("expected failure")?.to_string(),
        "invalid profile"
    );
    assert!(dropped.await.is_err());
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn startup_waits_for_both_branches_and_stops_on_either_failure() -> Result<()> {
    use tokio::time::{sleep, timeout};
    let branch = |name: &'static str, seconds, fail: bool| async move {
        sleep(Duration::from_secs(seconds)).await;
        ensure!(!fail, "{name}");
        Ok(name)
    };
    for (aws, store, failed) in [
        (3, 5, None),
        (1, 20, Some("aws")),
        (20, 1, Some("store")),
        (1, 3, Some("store")),
    ] {
        let cancel = CancellationToken::new();
        let result = timeout(
            Duration::from_secs(6),
            startup(
                &cancel,
                branch("aws", aws, failed == Some("aws")),
                branch("store", store, failed == Some("store")),
            ),
        )
        .await?;
        assert_eq!(cancel.is_cancelled(), failed.is_some());
        match failed {
            Some(name) => assert_eq!(result.err().context("expected failure")?.to_string(), name),
            None => assert_eq!(result?, ("aws", "store")),
        }
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancellation_after_discovery_does_not_enter_collection() -> Result<()> {
    let cancel = CancellationToken::new();
    let aws = async {
        cancel.cancel();
        Ok(())
    };
    let (guard, dropped) = tokio::sync::oneshot::channel::<()>();
    let probe = start_input(async move {
        let _guard = guard;
        std::future::pending::<Result<()>>().await
    });
    let profile = start_input(async { Ok(()) });
    let (((), ()), readiness) = await_inputs(
        probe,
        profile,
        false,
        start_input(async { Ok(()) }),
        async |p| Ok(p),
    )
    .await?;
    let result =
        tokio::time::timeout(Duration::from_secs(1), startup(&cancel, aws, readiness)).await?;
    assert!(result.is_err());
    assert!(
        tokio::time::timeout(Duration::from_secs(1), dropped)
            .await?
            .is_err()
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn fresh_probe_starts_store_while_credentials_are_resolving() -> Result<()> {
    let (started, store_started) = tokio::sync::oneshot::channel();
    let (release, credentials_gate) = tokio::sync::oneshot::channel();
    let input = start_input(await_inputs_starting_store(
        start_input(async { Ok(()) }),
        start_input(async { Ok(()) }),
        false,
        start_input(async { Ok(()) }),
        move |_| {
            start_input(async move {
                started
                    .send(())
                    .map_err(|_| anyhow::anyhow!("store-start observer was dropped"))?;
                Ok(())
            })
        },
        async move |()| {
            credentials_gate.await?;
            Ok(())
        },
    ));
    tokio::time::timeout(Duration::from_secs(1), store_started).await??;
    ensure!(release.send(()).is_ok(), "credential resolver was dropped");
    let (((), ()), store) = input.await??;
    store.await??;
    Ok(())
}
#[tokio::test(start_paused = true)]
async fn credentials_transport_and_store_stages_overlap() -> Result<()> {
    use tokio::time::{Instant, sleep};

    let started = Instant::now();
    let (((), ()), store) = await_inputs_starting_store(
        start_input(async { Ok(()) }),
        start_input(async {
            sleep(Duration::from_secs(5)).await;
            Ok(())
        }),
        false,
        start_input(async {
            sleep(Duration::from_secs(4)).await;
            Ok(())
        }),
        |_| {
            start_input(async {
                sleep(Duration::from_secs(7)).await;
                Ok(())
            })
        },
        async |()| Ok(()),
    )
    .await?;
    store.await??;
    assert_eq!(started.elapsed(), Duration::from_secs(7));
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn simultaneous_probe_and_credentials_failures_preserve_probe_precedence() -> Result<()> {
    let result = await_inputs_starting_store(
        start_input(async { Err::<(), _>(anyhow::anyhow!("probe failed")) }),
        start_input(async { Err::<(), _>(anyhow::anyhow!("profile failed")) }),
        false,
        start_input(async { Ok(()) }),
        |_| start_input(async { Ok(()) }),
        async |()| Err(anyhow::anyhow!("credentials failed")),
    )
    .await;
    assert_eq!(
        result
            .err()
            .context("expected startup failure")?
            .to_string(),
        "probe failed"
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn simultaneous_transport_and_credentials_failures_preserve_transport_precedence()
-> Result<()> {
    let result = await_inputs_starting_store(
        start_input(async { Ok(()) }),
        start_input(async { Ok(()) }),
        false,
        start_input(async { Err::<(), _>(anyhow::anyhow!("transport failed")) }),
        |_| start_input(async { Ok(()) }),
        async |()| Err(anyhow::anyhow!("credentials failed")),
    )
    .await;
    assert_eq!(
        result
            .err()
            .context("expected startup failure")?
            .to_string(),
        "transport failed"
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn credentials_resolve_while_transport_and_fresh_probe_are_pending() -> Result<()> {
    let (resolved, resolving) = tokio::sync::oneshot::channel();
    let transport = start_input(async move {
        resolving.await?;
        Ok("client")
    });
    let profile = start_input(async { Ok("profile") });
    let (release, gate) = tokio::sync::oneshot::channel();
    let probe = start_input(async move { Ok(gate.await?) });
    let inputs = await_inputs(
        probe,
        profile,
        false,
        transport,
        async move |completed_profile| {
            assert_eq!(completed_profile, "profile");
            assert!(resolved.send(()).is_ok());
            Ok("cached")
        },
    );
    let (pair, readiness) = tokio::time::timeout(Duration::from_secs(1), inputs).await??;
    assert_eq!(pair, ("cached", "client"));
    assert!(release.send("ready").is_ok());
    assert_eq!(readiness.await?, "ready");
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn failed_transport_drops_pending_resolution_and_read_only_probe() -> Result<()> {
    let (started, resolving) = tokio::sync::oneshot::channel();
    let (guard, dropped) = tokio::sync::oneshot::channel::<()>();
    let (probe_guard, probe_dropped) = tokio::sync::oneshot::channel::<()>();
    let probe = start_input(async move {
        let _guard = probe_guard;
        std::future::pending::<Result<()>>().await
    });
    let transport = start_input(async move {
        resolving.await?;
        Err::<(), _>(anyhow::anyhow!("bad CA bundle"))
    });
    let profile = start_input(async { Ok(()) });
    let inputs = await_inputs(probe, profile, false, transport, async move |()| {
        let _guard = guard;
        assert!(started.send(()).is_ok());
        std::future::pending().await
    });
    let result = tokio::time::timeout(Duration::from_secs(1), inputs).await?;
    assert_eq!(
        result.err().context("unexpected success")?.to_string(),
        "bad CA bundle"
    );
    assert!(dropped.await.is_err());
    assert!(probe_dropped.await.is_err());
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 1)]
async fn synchronous_store_work_cannot_block_the_next_aws_poll() -> Result<()> {
    let (building, started) = tokio::sync::oneshot::channel();
    let (release, gate) = std::sync::mpsc::sync_channel(1);
    let store = async move {
        assert!(building.send(()).is_ok());
        gate.recv_timeout(Duration::from_secs(5))?;
        Ok("store")
    };
    let aws = async move {
        started.await?;
        release.send(())?;
        Ok("discovery")
    };
    let result = startup(&CancellationToken::new(), aws, store).await?;
    assert_eq!(result, ("discovery", "store"));
    Ok(())
}

#[test]
fn retained_store_preserves_shutdown_error() -> Result<()> {
    let store = Arc::new(());
    let cause = std::io::Error::other("drain expired");
    let error = release_store(Arc::clone(&store), Err::<(), _>(cause.into()))
        .err()
        .context("retained store")?;
    assert!(error.downcast_ref::<std::io::Error>().is_some());
    assert!(release_store(Arc::clone(&store), Ok(())).is_err());
    assert!(release_store(store, Ok(())).is_ok());
    Ok(())
}
