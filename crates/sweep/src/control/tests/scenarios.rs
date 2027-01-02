#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
use crate::{PreparedSweep, SweepConfig, credentials::TestCredentials};
use aws_credential_types::{
    Credentials,
    provider::{ProvideCredentials, SharedCredentialsProvider, future},
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{
    DatabaseUrl, PgStore, PgWriteConfig, SchemaRegistry, SweepId, SweepPartition, SweepPlan,
    SweepSelection, SweepSelectionMode, WorkSpec,
};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sha2::{Digest, Sha256};
use std::time::Duration;

const RUN_TIMEOUT: Duration = Duration::from_secs(20);

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn complete_unfiltered_sweeps_retire_vanished_resources_but_filtered_sweeps_do_not()
-> TestResult {
    let vanished = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let environment = Environment::new(peer::Mode::Vanishing(vanished.clone())).await?;
    let (store, database) = environment.store().await?;
    environment.run_unfiltered(&store).await?;
    let before = crate::test_store::projection_resources(&store, None, 32).await?;
    assert!(
        before
            .iter()
            .any(|resource| resource.key.id.as_str().ends_with("queue-one"))
    );
    vanished.store(true, std::sync::atomic::Ordering::Release);
    for still_listed in [true, false] {
        let summary = environment.run_unfiltered(&store).await?;
        assert_eq!(summary.work_remaining, 0);
        let after = crate::test_store::projection_resources(&store, None, 32).await?;
        assert_eq!(
            after
                .iter()
                .any(|resource| resource.key.id.as_str().ends_with("queue-one")),
            still_listed
        );
    }
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await?;

    let next_vanished = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let environment_copy = Environment::new(peer::Mode::Vanishing(next_vanished.clone())).await?;
    let (resolved_store, resolved_database) = environment_copy.store().await?;
    environment_copy
        .run(&resolved_store, false, SweepControl::default())
        .await?;
    next_vanished.store(true, std::sync::atomic::Ordering::Release);
    for _ in 0..2 {
        let filtered = environment_copy
            .run(&resolved_store, false, SweepControl::default())
            .await?;
        assert_eq!(filtered.work_remaining, 0);
    }
    let after = crate::test_store::projection_resources(&resolved_store, None, 32).await?;
    assert!(
        after
            .iter()
            .any(|resource| resource.key.id.as_str().ends_with("queue-one"))
    );
    resolved_store.close().await;
    resolved_database.finish().await?;
    environment_copy.peer.stop().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn a_sweep_abandoned_before_seeding_does_not_block_later_retirement() -> TestResult {
    let vanished = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let environment = Environment::new(peer::Mode::Vanishing(vanished.clone())).await?;
    let (store, database) = environment.store().await?;
    environment.run_unfiltered(&store).await?;

    let account = AccountId::parse("123456789012")?;
    let selection = SweepSelection::from_dimensions(
        SweepSelectionMode::Full,
        account.clone(),
        SweepPartition::Aws,
        Vec::new(),
        &[],
    )?;
    let root = ScopeKey::new(
        account.clone(),
        Region::parse("us-east-1")?,
        ServiceId::parse("sqs")?,
        OperationId::parse("ListQueues")?,
        None,
    )?;
    let digest = *inventory_engine::inventory::InventoryStore::registry(&store).digest();
    let plan = SweepPlan::new(selection, digest, [&root])?;
    let abandoned = SweepId::new("abandoned-before-seeding".to_owned())?;
    store
        .create_sweep_manifest_with_plan(&abandoned, &account, &plan)
        .await?;

    vanished.store(true, std::sync::atomic::Ordering::Release);
    for still_listed in [true, false] {
        let summary = environment.run_unfiltered(&store).await?;
        assert_eq!(summary.work_remaining, 0);
        let after = crate::test_store::projection_resources(&store, None, 32).await?;
        assert_eq!(
            after
                .iter()
                .any(|resource| resource.key.id.as_str().ends_with("queue-one")),
            still_listed
        );
    }
    let late = WorkSpec::new(abandoned, root, None, Vec::new())?;
    assert!(store.seed_works(&[late]).await.is_err());
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

struct Environment {
    root: tempfile::TempDir,
    catalog: Vec<u8>,
    peer: peer::Peer,
}

impl Environment {
    async fn new(mode: peer::Mode) -> TestResult<Self> {
        let root = tempfile::tempdir()?;
        let catalog = fixture::catalog(root.path(), false)?;
        let peer = peer::Peer::start(root.path(), mode).await?;
        Ok(Self {
            root,
            catalog,
            peer,
        })
    }

    async fn store(&self) -> TestResult<(PgStore, TestDatabase)> {
        let catalog = RuntimeCatalog::from_bytes(&self.catalog)?;
        let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
        let admin = admin_url()?;
        let database = TestDatabase::create(&admin).await?;
        let store = PgStore::create(
            &DatabaseUrl::parse(database.url())?,
            registry,
            PgWriteConfig::default(),
        )
        .await?;
        Ok((store, database))
    }

    async fn run(
        &self,
        store: &PgStore,
        resume: bool,
        control: SweepControl,
    ) -> TestResult<SweepSummary> {
        self.run_workers(store, resume, control, 1).await
    }

    async fn run_workers(
        &self,
        store: &PgStore,
        resume: bool,
        control: SweepControl,
        workers: usize,
    ) -> TestResult<SweepSummary> {
        let catalog = RuntimeCatalog::from_bytes(&self.catalog)?;
        let mut config = self.config(resume);
        config.account_execution_workers = workers;
        Ok(crate::run(
            &catalog,
            store,
            config,
            &TestCredentials::new("us-east-1"),
            control,
        )
        .await?)
    }

    async fn run_unfiltered(&self, store: &PgStore) -> TestResult<SweepSummary> {
        let catalog = RuntimeCatalog::from_bytes(&self.catalog)?;
        let mut config = self.config(false);
        config.region = None;
        let credentials = TestCredentials::new("us-east-1");
        let prepared =
            PreparedSweep::prepare(&catalog, config, &credentials, SweepControl::default()).await?;
        Ok(prepared.run(store).await?)
    }

    fn config(&self, resume: bool) -> SweepConfig {
        SweepConfig {
            region: Some("us-east-1".to_owned()),
            max_pages: 10,
            account_execution_workers: 1,
            resume,
            endpoint: Some(self.peer.endpoint.clone()),
            ca_bundle: Some(self.peer.ca.clone()),
            regional_emulators: None,
            idle_timeout: None,
            pool_idle_per_host: None,
            slice_timeout_secs: None,
            max_page_size: None,
            catalog_loaded_ms: 0,
            phase_origin: None,
        }
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn scoped_account_workers_rejoin_one_parent_to_run_four_blocked_children() -> TestResult {
    let state = std::sync::Arc::new(peer::Fanout::default());
    let mut environment = Environment::new(peer::Mode::Fanout(state.clone())).await?;
    environment.catalog = fixture::fanout_catalog(environment.root.path())?;
    let (store, database) = environment.store().await?;
    let control = SweepControl {
        shutdown_grace: Some(Duration::from_secs(1)),
        ..Default::default()
    };
    let cancel = control.cancel.clone();
    let observer = tokio::spawn(async move {
        let result = tokio::time::timeout(Duration::from_secs(5), state.all_children()).await;
        if !matches!(result, Ok(Ok(()))) {
            cancel.cancel();
        }
        state.release.cancel();
        result?
    });
    let result = environment.run_workers(&store, false, control, 4).await;
    let observed = observer.await?;
    observed?;
    let summary = result?;
    assert_eq!(summary.rows, 4);
    assert_eq!(summary.outcomes.complete, 5);
    assert_eq!(summary.work_remaining, 0);
    assert_eq!(
        crate::test_store::projection_resources(&store, None, 16)
            .await?
            .len(),
        4
    );
    assert!(store.discover_active_sweep().await?.is_none());
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn scoped_account_cancellation_joins_workers_and_resumes_the_durable_cursor() -> TestResult {
    let pause = std::sync::Arc::new(peer::ContinuationPause::default());
    let environment = Environment::new(peer::Mode::PauseFirstContinuation(pause.clone())).await?;
    let (store, database) = environment.store().await?;
    let control = SweepControl {
        shutdown_grace: Some(Duration::from_secs(1)),
        ..Default::default()
    };
    let cancel = control.cancel.clone();
    let signal = pause.clone();
    let observer = tokio::spawn(async move {
        let ready = tokio::time::timeout(Duration::from_secs(5), signal.requested.notified()).await;
        cancel.cancel();
        signal.release.cancel();
        ready
    });
    let result = environment.run_workers(&store, false, control, 4).await;
    observer.await??;
    assert_cancelled(result)?;
    let sweep = store
        .discover_active_sweep()
        .await?
        .ok_or("pending sweep absent")?;
    let pending = store.sweep_summary(&sweep).await?;
    assert_eq!(pending.work_pending, 2);
    assert_eq!(pending.resources_observed, 0);
    assert_eq!(
        pause.take_item_queries().await,
        [None, Some("marker=next".to_owned())]
    );
    let resumed = environment
        .run_workers(&store, true, SweepControl::default(), 4)
        .await?;
    assert_eq!(resumed.rows, 2);
    assert_eq!(resumed.outcomes.complete, 3);
    assert_eq!(
        pause.take_item_queries().await,
        [Some("marker=next".to_owned())]
    );
    let (baseline_store, baseline_db) = environment.store().await?;
    environment
        .run(&baseline_store, false, SweepControl::default())
        .await?;
    assert_eq!(digest(&store).await?, digest(&baseline_store).await?);
    store.close().await;
    database.finish().await?;
    baseline_store.close().await;
    baseline_db.finish().await?;
    environment.peer.stop().await
}

struct PanickingCredentials {
    calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
}

#[derive(Clone, Debug)]
struct PanickingProvider {
    calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    credentials: Credentials,
}

impl crate::CredentialSource for PanickingCredentials {
    fn region(&self) -> &str {
        "us-east-1"
    }

    fn credentials_provider(&self) -> SharedCredentialsProvider {
        SharedCredentialsProvider::new(PanickingProvider {
            calls: self.calls.clone(),
            credentials: Credentials::new(
                "FIXTUREKEY",
                "fixture-secret",
                None,
                None,
                "inventory-sweep-test",
            ),
        })
    }
}

impl ProvideCredentials for PanickingProvider {
    fn provide_credentials<'a>(&'a self) -> future::ProvideCredentials<'a>
    where
        Self: 'a,
    {
        let call = self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if call == 2 {
            future::ProvideCredentials::new(async {
                std::panic::resume_unwind(Box::new(
                    "injected credential panic after account and region bootstrap",
                ))
            })
        } else {
            future::ProvideCredentials::ready(Ok(self.credentials.clone()))
        }
    }

    fn fallback_on_interrupt(&self) -> Option<Credentials> {
        Some(self.credentials.clone())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn scoped_worker_panic_cancels_siblings_and_releases_unfinished_leases() -> TestResult {
    let environment = Environment::new(peer::Mode::Normal).await?;
    let (store, database) = environment.store().await?;
    let catalog = RuntimeCatalog::from_bytes(&environment.catalog)?;
    let mut config = environment.config(false);
    config.account_execution_workers = 4;
    let credentials = PanickingCredentials {
        calls: Default::default(),
    };
    let error = crate::run(
        &catalog,
        &store,
        config,
        &credentials,
        SweepControl::default(),
    )
    .await
    .err()
    .ok_or("worker panic was not surfaced")?;
    assert!(
        matches!(error, crate::SweepError::WorkerPanicked),
        "{error}"
    );
    let sweep = store
        .discover_active_sweep()
        .await?
        .ok_or("pending sweep absent")?;
    assert_eq!(store.sweep_summary(&sweep).await?.work_pending, 1);
    let resumed = environment
        .run_workers(&store, true, SweepControl::default(), 4)
        .await?;
    assert_eq!(resumed.rows, 2);
    assert_eq!(resumed.outcomes.complete, 3);
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn control_started_precedes_claims_and_finished_follows_committed_scopes() -> TestResult {
    let environment = Environment::new(peer::Mode::Normal).await?;
    let (store, database) = environment.store().await?;
    let (sender, mut receiver) = tokio::sync::mpsc::channel(32);
    let summary = environment.run(&store, false, listener(sender)).await?;
    let events = (0..32)
        .map_while(|_| receiver.try_recv().ok())
        .collect::<Vec<_>>();
    assert_eq!(summary.rows, 2);
    assert_eq!(summary.outcomes.complete, 3);
    assert_eq!(summary.metrics.progress_dropped, 0);
    started(events.first().ok_or("Started absent")?);
    ordered_tail(events.get(1..).ok_or("events absent")?, summary)?;
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

fn started(event: &ProgressEvent) {
    assert!(matches!(event, ProgressEvent::Started {
        account, regions: 1, root_scopes: 1, ..
    } if account == "123456789012"));
}

fn ordered_tail(events: &[ProgressEvent], summary: SweepSummary) -> TestResult {
    let (finished, progress) = events.split_last().ok_or("Finished absent")?;
    assert_eq!(
        finished,
        &ProgressEvent::Finished {
            summary: Box::new(summary)
        }
    );
    assert_eq!(progress.first(), Some(&queue()));
    let complete = || ProgressEvent::Scope {
        outcome: ScopeOutcome::Complete,
    };
    let committed = committed_events(progress);
    assert_eq!(
        committed,
        [
            discovery_page(),
            discovery_page(),
            complete(),
            page(),
            complete(),
            page(),
            complete(),
        ]
    );
    let (mut pages, scopes) = page_events(progress)?;
    assert_eq!(pages.first(), Some(&0));
    pages.sort_unstable();
    assert_eq!(pages, [0, 0, 1, 1]);
    assert_eq!(scopes, 3);
    Ok(())
}

fn committed_events(progress: &[ProgressEvent]) -> Vec<ProgressEvent> {
    let mut committed = Vec::new();
    let mut children_admitted = false;
    for event in progress {
        if matches!(event, ProgressEvent::Queue { .. }) {
            check_queue_event(event, &committed, &mut children_admitted);
        } else {
            push_scope_event(event, &mut committed, children_admitted);
        }
    }
    committed
}

fn check_queue_event(
    event: &ProgressEvent,
    committed: &[ProgressEvent],
    children_admitted: &mut bool,
) {
    if committed.len() == 3 {
        assert_eq!(event, &queue_children());
        *children_admitted = true;
    } else {
        assert!(matches!(committed.len(), 0 | 1 | 5));
        assert_eq!(event, &queue());
    }
}

fn push_scope_event(
    event: &ProgressEvent,
    output: &mut Vec<ProgressEvent>,
    children_admitted: bool,
) {
    if output.len() == 3 {
        assert!(children_admitted);
    }
    output.push(event.clone());
}

fn page_events(progress: &[ProgressEvent]) -> TestResult<(Vec<u64>, usize)> {
    let mut pages = Vec::new();
    let mut scopes = 0;
    for event in progress {
        match event {
            ProgressEvent::Queue { pending, in_flight } => {
                assert_eq!(*pending, 0);
                assert!((1..=2).contains(in_flight));
            }
            ProgressEvent::Page {
                rows,
                resource_writes,
            } => {
                assert_eq!(rows, resource_writes);
                pages.push(*rows);
            }
            ProgressEvent::Scope {
                outcome: ScopeOutcome::Complete,
            } => {
                scopes += 1;
                assert!(
                    pages.len() > scopes,
                    "scope completed before its terminal page"
                );
            }
            unexpected => return Err(format!("unexpected progress event {unexpected:?}").into()),
        }
    }
    Ok((pages, scopes))
}

fn queue() -> ProgressEvent {
    ProgressEvent::Queue {
        pending: 0,
        in_flight: 1,
    }
}

fn page() -> ProgressEvent {
    ProgressEvent::Page {
        rows: 1,
        resource_writes: 1,
    }
}
fn queue_children() -> ProgressEvent {
    ProgressEvent::Queue {
        pending: 0,
        in_flight: 2,
    }
}

fn discovery_page() -> ProgressEvent {
    ProgressEvent::Page {
        rows: 0,
        resource_writes: 0,
    }
}

fn listener(sender: tokio::sync::mpsc::Sender<ProgressEvent>) -> SweepControl {
    SweepControl {
        progress: Some(sender),
        ..SweepControl::default()
    }
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn control_unread_capacity_one_never_blocks_collection() -> TestResult {
    let environment = Environment::new(peer::Mode::Normal).await?;
    let (store, database) = environment.store().await?;
    let (sender, mut receiver) = tokio::sync::mpsc::channel(1);
    let summary = tokio::time::timeout(
        RUN_TIMEOUT,
        environment.run(&store, false, listener(sender)),
    )
    .await??;
    assert_eq!(summary.rows, 2);
    assert_eq!(summary.outcomes.complete, 3);
    let metrics = &summary.metrics;
    if (metrics.pages, metrics.store_commits, metrics.claims) != (4, 4, 3) {
        return Err("expected four durable pages across one parent and two children".into());
    }
    let batches = metrics
        .claim_calls
        .checked_sub(metrics.claim_empty)
        .filter(|count| matches!(count, 2 | 3))
        .ok_or("invalid admission count for one parent and two children")?;
    let mandatory = (4_u64 + 3 + 1).saturating_add(batches);
    let possible = mandatory.saturating_add(metrics.claim_empty);
    if !(mandatory..=possible).contains(&metrics.progress_dropped) {
        return Err("dropped progress count does not match admitted batches".into());
    }
    started(&receiver.try_recv()?);
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn control_cancellation_preserves_pending_cursor_and_resume_matches_uninterrupted_digest()
-> TestResult {
    let pause = std::sync::Arc::new(peer::ContinuationPause::default());
    let environment = Environment::new(peer::Mode::PauseFirstContinuation(pause.clone())).await?;
    let (store, database) = environment.store().await?;
    cancel_after_first_page(&environment, &store, &pause).await?;
    let sweep = store
        .discover_active_sweep()
        .await?
        .ok_or("cancelled sweep disappeared")?;
    let pending = store.sweep_summary(&sweep).await?;
    assert_eq!(pending.work_pending, 2);
    assert_eq!(pending.resources_observed, 0);
    assert_eq!(pending.partial_scopes, 0);
    resume_matches_uninterrupted(&environment, &store, &pause).await?;
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

async fn resume_matches_uninterrupted(
    environment: &Environment,
    store: &PgStore,
    pause: &peer::ContinuationPause,
) -> TestResult {
    let resumed = tokio::time::timeout(
        RUN_TIMEOUT,
        environment.run(store, true, SweepControl::default()),
    )
    .await??;
    assert_eq!(
        pause.take_item_queries().await,
        [Some(String::from("marker=next"))],
        "resume must fetch the persisted continuation without replaying the first page",
    );
    let (baseline, baseline_db) = environment.store().await?;
    let uninterrupted = tokio::time::timeout(
        RUN_TIMEOUT,
        environment.run(&baseline, false, SweepControl::default()),
    )
    .await??;
    assert_eq!(resumed.rows, uninterrupted.rows);
    assert_eq!(resumed.outcomes, uninterrupted.outcomes);
    assert_eq!(digest(store).await?, digest(&baseline).await?);
    baseline.close().await;
    baseline_db.finish().await?;
    Ok(())
}

async fn cancel_after_first_page(
    environment: &Environment,
    store: &PgStore,
    pause: &peer::ContinuationPause,
) -> TestResult {
    let (sender, receiver) = tokio::sync::mpsc::channel(32);
    let control = listener(sender);
    let observer = cancel_on_page(receiver, control.cancel.clone(), pause);
    let run = tokio::time::timeout(RUN_TIMEOUT, environment.run(store, false, control));
    let (result, observed) = tokio::join!(run, observer);
    pause.release.cancel();
    observed?;
    assert_cancelled(result?)?;
    assert_eq!(
        pause.take_item_queries().await,
        [None, Some(String::from("marker=next"))],
        "cancellation must interrupt the continuation request",
    );
    Ok(())
}

async fn cancel_on_page(
    mut receiver: tokio::sync::mpsc::Receiver<ProgressEvent>,
    cancel: CancellationToken,
    pause: &peer::ContinuationPause,
) -> TestResult {
    for _ in 0..16 {
        let event = receiver.recv().await.ok_or("progress ended before page")?;
        if matches!(event, ProgressEvent::Page { .. }) {
            tokio::time::timeout(
                std::time::Duration::from_secs(10),
                pause.requested.notified(),
            )
            .await?;
            cancel.cancel();
            return Ok(());
        }
    }
    Err("page event exceeded fixed event budget".into())
}

async fn digest(store: &PgStore) -> TestResult<[u8; 32]> {
    let resources = crate::test_store::projection_resources(store, None, 16).await?;
    assert_eq!(resources.len(), 2);
    let hash = resources.iter().fold(Sha256::new(), |mut hash, resource| {
        hash.update(resource.key.digest().as_bytes());
        hash.update(resource.content_hash);
        hash
    });
    Ok(hash.finalize().into())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn control_pre_cancelled_bootstrap_does_not_create_a_sweep() -> TestResult {
    let environment = Environment::new(peer::Mode::Normal).await?;
    let (store, database) = environment.store().await?;
    let control = SweepControl::default();
    control.cancel.cancel();
    assert_cancelled(environment.run(&store, false, control).await)?;
    assert!(store.discover_active_sweep().await?.is_none());
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

fn assert_cancelled(result: TestResult<SweepSummary>) -> TestResult {
    let error = result.err().ok_or("cancellation ignored")?;
    let inner_error = error
        .downcast_ref::<crate::SweepError>()
        .ok_or("cancellation error type lost")?;
    assert!(matches!(
        inner_error,
        crate::SweepError::Api(inventory_engine::limiter::ApiError::Cancelled)
    ));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn metrics_report_real_decode_claim_commit_executor_and_transport_activity() -> TestResult {
    let environment = Environment::new(peer::Mode::Normal).await?;
    let (store, database) = environment.store().await?;
    let summary = environment
        .run(&store, false, SweepControl::default())
        .await?;
    let metrics = summary.metrics;
    assert_eq!((metrics.api_attempts, metrics.requests_sent), (6, Some(6)));
    assert_eq!(
        (metrics.pages, metrics.store_commits, metrics.claims),
        (4, 4, 3)
    );
    assert_eq!((metrics.api_retries, metrics.api_throttles), (0, 0));
    assert!(metrics.bytes_read.is_some_and(|bytes| bytes > 0));
    assert!(metrics.decode_ns > 0 && metrics.store_commit_ns > 0);
    if metrics.process_metrics_available {
        assert!(metrics.peak_rss_kb > 0);
    }
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_sweep_when_requests_are_sent_then_attempted_actions_are_in_generated_policy()
-> TestResult {
    let mut environment = Environment::new(peer::Mode::Normal).await?;
    environment.catalog = fixture::catalog(environment.root.path(), true)?;
    let catalog = RuntimeCatalog::from_bytes(&environment.catalog)?;
    assert_eq!(catalog.plans().len(), 4);
    let attempts = std::sync::Arc::new(crate::AttemptedOperations::new(&catalog));
    assert_eq!(attempts.iter().count(), 0);
    let reference = "# Source: fixture\n# Retrieved: 2026-11-24\nec2\tDescribeRegions\tread\nsqs\tGetQueueAttributes\tread\nsqs\tGetQueueUrl\tread\nsqs\tListQueues\tread\nsts\tGetCallerIdentity\tread\n";
    let account: catalog_tool::iam_policy::AccountId = "123456789012".parse()?;
    let policy = catalog_tool::iam_policy::render_scoped(
        &catalog_tool::iam_policy::operations(&catalog)?,
        "",
        reference,
        "",
        catalog_tool::iam_policy::Partition::Aws,
        &account,
    )?;
    let (store, database) = environment.store().await?;
    let summary = environment
        .run(
            &store,
            false,
            SweepControl {
                attempts: Some(attempts.clone()),
                ..SweepControl::default()
            },
        )
        .await?;
    assert_eq!(
        attempts.iter().collect::<Vec<_>>(),
        vec![
            ("ec2", "DescribeRegions"),
            ("sqs", "GetQueueAttributes"),
            ("sqs", "ListQueues"),
            ("sts", "GetCallerIdentity"),
        ]
    );
    assert_eq!(summary.rows, 2);
    assert_eq!(summary.metrics.api_attempts, 6);
    assert!(
        !attempts
            .iter()
            .any(|(_, operation)| operation == "GetQueueUrl")
    );
    assert_attempt_coverage(
        &attempts,
        &policy,
        std::collections::BTreeSet::from([
            "ec2:DescribeRegions".to_owned(),
            "sqs:GetQueueAttributes".to_owned(),
            "sqs:ListQueues".to_owned(),
            "sts:GetCallerIdentity".to_owned(),
        ]),
    )?;
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

fn assert_attempt_coverage(
    attempts: &crate::AttemptedOperations,
    policy: &catalog_tool::iam_policy::Rendered,
    expected: std::collections::BTreeSet<String>,
) -> TestResult {
    let required = attempts
        .iter()
        .map(|(service, operation)| {
            policy
                .operation_actions
                .get(&format!("{service}/{operation}"))
                .cloned()
                .ok_or("attempted action absent")
        })
        .collect::<Result<std::collections::BTreeSet<_>, _>>()?;
    assert_eq!(required, expected);
    assert!(required.is_subset(&policy.actions));
    assert!(policy.unconfirmed.is_empty());
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_wrong_attempt_table_when_sweep_signs_then_unknown_operation_is_an_error()
-> TestResult {
    let environment = Environment::new(peer::Mode::Normal).await?;
    let unrelated =
        crate::record::policy_dfgk_tests::fixture::catalog().map_err(|error| error.to_string())?;
    let attempts = std::sync::Arc::new(crate::AttemptedOperations::new(&unrelated));
    let (store, database) = environment.store().await?;
    let error = environment
        .run(
            &store,
            false,
            SweepControl {
                attempts: Some(attempts.clone()),
                ..SweepControl::default()
            },
        )
        .await
        .err()
        .ok_or("unknown attempt silently discarded")?;
    assert!(
        error
            .to_string()
            .contains("attempted operation absent from receipt table")
    );
    assert_eq!(attempts.iter().count(), 0);
    store.close().await;
    database.finish().await?;
    environment.peer.stop().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_rejected_and_retried_calls_when_responses_are_blocked_then_attempts_are_already_recorded()
-> TestResult {
    let failures = std::sync::Arc::new(peer::Rejections::default());
    let environment = Environment::new(peer::Mode::Reject(failures.clone())).await?;
    let catalog = RuntimeCatalog::from_bytes(&environment.catalog)?;
    let attempts = std::sync::Arc::new(crate::AttemptedOperations::new(&catalog));
    let account: catalog_tool::iam_policy::AccountId = "123456789012".parse()?;
    let policy = catalog_tool::iam_policy::render_scoped(
        &catalog_tool::iam_policy::operations(&catalog)?,
        "",
        "# Retrieved: 2026-11-24\nec2\tDescribeRegions\tread\nsqs\tGetQueueAttributes\tread\nsqs\tListQueues\tread\nsts\tGetCallerIdentity\tread\n",
        "",
        catalog_tool::iam_policy::Partition::Aws,
        &account,
    )?;
    let (store, database) = environment.store().await?;
    let receipt = attempts.clone();
    let worker = tokio::spawn(async move {
        let summary = environment
            .run(
                &store,
                false,
                SweepControl {
                    attempts: Some(receipt),
                    ..SweepControl::default()
                },
            )
            .await?;
        store.close().await;
        environment.peer.stop().await?;
        Ok::<_, Box<dyn std::error::Error + Send + Sync>>(summary)
    });
    tokio::time::timeout(
        std::time::Duration::from_secs(10),
        failures.requested.notified(),
    )
    .await?;
    let recorded_before_response = attempts.iter().collect::<Vec<_>>();
    failures.release.notify_one();
    let summary = worker.await??;
    assert_eq!(summary.rows, 0);
    assert_eq!(summary.outcomes.inaccessible, 1);
    assert_eq!(summary.metrics.api_attempts, 4);
    let retried = failures
        .retry_requests
        .load(std::sync::atomic::Ordering::Relaxed);
    assert_eq!(retried, 2);
    let expected = vec![
        ("ec2", "DescribeRegions"),
        ("sqs", "ListQueues"),
        ("sts", "GetCallerIdentity"),
    ];
    assert_eq!(recorded_before_response, expected);
    assert_eq!(attempts.iter().collect::<Vec<_>>(), expected);
    assert_attempt_coverage(
        &attempts,
        &policy,
        std::collections::BTreeSet::from([
            "ec2:DescribeRegions".to_owned(),
            "sqs:ListQueues".to_owned(),
            "sts:GetCallerIdentity".to_owned(),
        ]),
    )?;
    database.finish().await?;
    Ok(())
}
