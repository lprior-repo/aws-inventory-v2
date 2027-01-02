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

use super::support::{Fixture, TestResult};
use super::*;
use draining::admission::{MAX_PAGES_PER_CLAIM, Owned};
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{PageCommit, WorkLease};
use inventory_engine::limiter::{ApiError, RetryKind};
use std::cell::{Cell, RefCell};

struct Pager<'a> {
    fixture: &'a Fixture,
    pages: u16,
    fail_at: Option<u16>,
    calls: Cell<u16>,
    keeps: RefCell<Vec<bool>>,
    wakes: RefCell<Vec<bool>>,
    committing: Cell<bool>,
    overlap: Cell<bool>,
}

impl<'a> Pager<'a> {
    fn new(fixture: &'a Fixture, pages: u16, fail_at: Option<u16>) -> Self {
        Self {
            fixture,
            pages,
            fail_at,
            calls: Cell::new(0),
            keeps: RefCell::new(Vec::new()),
            wakes: RefCell::new(Vec::new()),
            committing: Cell::new(false),
            overlap: Cell::new(false),
        }
    }

    fn page_commit(&self, lease: WorkLease, call: u16) -> PageCommit {
        let byte = u8::try_from(call).map_or(u8::MAX, |value| value);
        let next = (call < self.pages).then(|| vec![byte]);
        PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            continuation_digest: next.as_ref().map(|_| [byte; 32]),
            done: next.is_none(),
            next_token: next,
            children: Vec::new(),
            observed_at_ms: self.fixture.now.saturating_add(i64::from(call)),
        }
    }

    fn stage(&self, lease: WorkLease, keep: bool) -> page::PageStage {
        let call = self.calls.get().saturating_add(1);
        self.calls.set(call);
        if call > 1 && self.committing.get() {
            self.overlap.set(true);
        }
        self.keeps.borrow_mut().push(keep);
        if self.fail_at == Some(call) {
            return page::PageStage::Failure {
                error: SweepError::Operation("page fault"),
                output_shape: None,
            };
        }
        page::PageStage::Commit {
            commit: Box::new(self.page_commit(lease, call)),
            keep,
            rows: 1,
            skipped: 0,
            expected_children: Vec::new(),
        }
    }

    async fn commit(
        &self,
        stage: page::PageStage,
        lease: WorkLease,
    ) -> Result<page::Paged, SweepError> {
        let (mut commit, keep, rows) = match stage {
            page::PageStage::Commit {
                commit, keep, rows, ..
            } => (commit, keep, rows),
            page::PageStage::Failure { error, .. } => return Err(error),
            page::PageStage::Finalize { .. } => {
                return Err(SweepError::Operation("unexpected finalize stage"));
            }
        };
        commit.lease = lease;
        let done = commit.done;
        let store = &self.fixture.store;
        self.committing.set(true);
        tokio::task::yield_now().await;
        let result = if keep {
            store
                .commit_page_keeping(*commit, self.fixture.lease_ms)
                .await
                .map(|(_, next)| next)
        } else {
            store.commit_page(*commit).await.map(|_| None)
        };
        self.committing.set(false);
        let next = result?;
        let summary = SweepSummary {
            resource_writes: rows,
            ..SweepSummary::default()
        };
        let paged = page::Paged::committed(summary, next, done, false);
        self.wakes.borrow_mut().push(paged.work_available);
        Ok(paged)
    }
}

async fn settle(
    owned: &Owned,
    pager: &Pager<'_>,
    may_keep: bool,
    page_slots: Option<shared::PagePermitPools>,
) -> TestResult<Result<SweepSummary, SweepError>> {
    let lease = pager.fixture.seed().await?;
    let id = owned.admit_batch(std::slice::from_ref(&lease))?.start;
    let permit = page_slots
        .as_ref()
        .and_then(shared::PagePermitPools::try_acquire_primary);
    Ok(owned
        .settle(
            draining::admission::SettleRequest {
                id,
                lease,
                heartbeat: std::time::Duration::from_secs(60),
                permit,
                page_slots,
            },
            || may_keep,
            draining::admission::PageCallbacks {
                stage_page: |item_lease, keep| async move { pager.stage(item_lease, keep) },
                commit_page: |stage, item_lease| pager.commit(stage, item_lease),
                renew: |_| std::future::ready(Ok(())),
            },
        )
        .await)
}

#[tokio::test]
#[cfg(unix)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_bucket_saturation_then_released_leases_are_reclaimable_without_scope_failure()
-> TestResult {
    let fixture = Fixture::new("page-loop-bucket-saturation").await?;
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let resources = test_transport::Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(&catalog, &fixture.store, &progress)?;
    let saturated = || page::PageStage::Failure {
        error: SweepError::Api(ApiError::BucketSaturated),
        output_shape: None,
    };
    fixture
        .store
        .create_sweep_manifest(&fixture.sweep, fixture.scope.account().as_str())
        .await?;
    let first = fixture.seed().await?;
    assert_eq!(first.generation(), 1);
    page::commit_stage(&context, saturated(), first).await?;
    let second = reclaim(&fixture).await?;
    assert_eq!(second.generation(), 3);
    page::commit_stage(&context, saturated(), second).await?;
    let third = reclaim(&fixture).await?;
    assert_eq!(third.generation(), 5);
    page::commit_stage(&context, saturated(), third).await?;
    let summary = fixture.store.sweep_summary(&fixture.sweep).await?;
    assert_eq!(summary.failed_scopes, 0);
    assert_eq!(summary.complete_scopes, 0);
    assert_eq!(summary.partial_scopes, 0);
    Ok(())
}

#[tokio::test]
#[cfg(unix)]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_retry_exhaustion_across_restart_then_terminal_failure_is_durable_and_visible_to_coverage_consumer()
-> TestResult {
    let fixture = Fixture::new("page-loop-retry-exhaustion-restart").await?;
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let resources = test_transport::Resources::new("us-east-1").await?;
    let progress = crate::control::Progress::new(None);
    let context = resources.runtime(&catalog, &fixture.store, &progress)?;
    let retry_failure = || page::PageStage::Failure {
        error: SweepError::Api(ApiError::RetryExhausted {
            kind: RetryKind::Transient,
            message: "fixture exhausted after attempt budget".into(),
        }),
        output_shape: None,
    };
    fixture
        .store
        .create_sweep_manifest(&fixture.sweep, fixture.scope.account().as_str())
        .await?;
    let first = fixture.seed().await?;
    assert_eq!(first.generation(), 1);
    page::commit_stage(&context, retry_failure(), first).await?;
    let second = reclaim(&fixture).await?;
    assert_eq!(second.generation(), 3);
    page::commit_stage(&context, retry_failure(), second).await?;
    drop(context);
    fixture.store.close().await;

    let store = crate::test_store::open(&fixture.database).await?;
    let summary = store.sweep_summary(&fixture.sweep).await?;
    assert_eq!(summary.failed_scopes, 1);
    assert_eq!(summary.complete_scopes, 0);
    assert_eq!(summary.partial_scopes, 0);
    assert_eq!(summary.work_pending, 0);
    let pool = crate::test_store::reader(&fixture.database).await?;
    let sweep_incomplete: bool = sqlx::query_scalar(
        "SELECT completed=0 AND ended_at>0 FROM inventory.sweeps WHERE sweep_id=$1 AND account=$2",
    )
    .bind(fixture.sweep.as_str())
    .bind(fixture.scope.account().as_str())
    .fetch_optional(&pool)
    .await?
    .ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::NotFound,
            format!(
                "sweep manifest missing for sweep {:?}, account {:?}",
                fixture.sweep.as_str(),
                fixture.scope.account().as_str(),
            ),
        )
    })?;
    assert!(
        sweep_incomplete,
        "failed scope unexpectedly published sweep completion for sweep {:?}, account {:?}",
        fixture.sweep.as_str(),
        fixture.scope.account().as_str(),
    );
    let outcomes: Vec<(Vec<u8>, String, Option<String>)> = sqlx::query_as(
        "SELECT scope_key,outcome,detail FROM inventory.scope_outcomes WHERE sweep_id=$1",
    )
    .bind(fixture.sweep.as_str())
    .fetch_all(&pool)
    .await?;
    let scope_outcome = outcomes.into_iter().find_map(|(key, outcome, detail)| {
        inventory_engine::inventory::decode_scope_key(&key)
            .ok()
            .filter(|scope| scope == &fixture.scope)
            .map(|scope| (scope, outcome, detail))
    }).ok_or_else(|| std::io::Error::new(
        std::io::ErrorKind::NotFound,
        format!(
            "persisted terminal outcome missing for sweep {:?}, account {:?}, region {:?}, service {:?}, operation {:?}",
            fixture.sweep.as_str(), fixture.scope.account().as_str(),
            fixture.scope.region().as_str(), fixture.scope.service().as_str(),
            fixture.scope.operation().as_str(),
        ),
    ))?;
    assert_eq!(scope_outcome.0, fixture.scope);
    assert_eq!(scope_outcome.1, "failed");
    assert_eq!(
        scope_outcome.2.as_deref(),
        Some("scope-failure:v1:transport")
    );
    let oracle_dir = tempfile::tempdir()?;
    let oracle = oracle_dir.path().join("oracle.tsv");
    let oracle_text =
        "resource\tAWS::IoTTwinMaker::Workspace\t123456789012\tus-east-1\tworkspace\n";
    std::fs::write(&oracle, oracle_text)?;
    std::fs::write(oracle_dir.path().join("seed-matrix.tsv"), "")?;
    let workspace = inventory_harness::e2e::workspace_root();
    let coverage = inventory_harness::e2e::verify::Coverage::load(
        &workspace.join("catalog/aws-api.catalog"),
        &workspace.join("crates/harness/seeds"),
        &["iottwinmaker".into()],
    )?;
    let error = coverage
        .verify_scope_coverage_for_sweep(inventory_harness::e2e::verify::SweepCoverageInput {
            database: fixture.database.url(),
            work: oracle_dir.path(),
            oracle: &oracle,
            home_region: "us-east-1",
            sweep: fixture.sweep.as_str(),
            enabled_regions: &std::collections::BTreeSet::from(["us-east-1".to_owned()]),
            reported_child_census: (0, [0; 32], [0; 32]),
        })
        .await
        .err()
        .ok_or("consumer accepted persisted failure")?;
    assert!(error.to_string().contains("planned scope is not complete"));
    let report = std::fs::read_to_string(oracle_dir.path().join("coverage-status.report"))?;
    assert!(
        report
            .lines()
            .any(|line| { line == "AWS::IoTTwinMaker::Workspace\timplemented\tfailed: transport" })
    );
    std::fs::remove_file(oracle)?;
    pool.close().await;
    store.close().await;
    fixture.database.finish().await?;
    Ok(())
}

async fn reclaim(fixture: &Fixture) -> TestResult<WorkLease> {
    Ok(fixture
        .store
        .claim(&fixture.sweep, now_ms()?, fixture.lease_ms)
        .await?
        .ok_or("the scope did not return to the queue")?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_three_pages_when_one_claim_is_settled_then_all_three_are_fetched_and_the_scope_completes()
-> TestResult {
    let fixture = Fixture::new("page-loop-three").await?;
    let pager = Pager::new(&fixture, 3, None);
    let owned = Owned::default();
    let total = settle(&owned, &pager, true, None).await??;
    assert_eq!(pager.calls.get(), 3);
    assert_eq!(total.resource_writes, 3);
    assert_eq!(pager.wakes.take(), vec![false, false, false]);
    assert!(owned.take().is_empty());
    fixture.outcome(ScopeOutcome::Complete).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_an_endless_scope_when_one_claim_is_settled_then_it_stops_at_the_page_bound_and_requeues()
-> TestResult {
    let fixture = Fixture::new("page-loop-bound").await?;
    let pager = Pager::new(&fixture, u16::MAX, None);
    let owned = Owned::default();
    let total = settle(&owned, &pager, true, None).await??;
    assert_eq!(pager.calls.get(), MAX_PAGES_PER_CLAIM);
    assert_eq!(total.resource_writes, u64::from(MAX_PAGES_PER_CLAIM));
    let keeps = pager.keeps.take();
    assert_eq!(keeps.last(), Some(&false));
    assert_eq!(keeps.iter().filter(|keep| **keep).count(), 63);
    let wakes = pager.wakes.take();
    assert_eq!(wakes.last(), Some(&true));
    assert_eq!(wakes.iter().filter(|wake| **wake).count(), 1);
    assert!(owned.take().is_empty());
    let resumed = reclaim(&fixture).await?;
    assert_eq!(resumed.token(), Some([64_u8].as_slice()));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_the_drain_may_not_claim_when_a_page_has_a_successor_then_the_lease_is_not_kept()
-> TestResult {
    let fixture = Fixture::new("page-loop-refused").await?;
    let pager = Pager::new(&fixture, 3, None);
    let owned = Owned::default();
    settle(&owned, &pager, false, None).await??;
    assert_eq!(*pager.keeps.borrow(), vec![false]);
    assert_eq!(pager.wakes.take(), vec![true]);
    assert!(owned.take().is_empty());
    let resumed = reclaim(&fixture).await?;
    assert_eq!(resumed.token(), Some([1_u8].as_slice()));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_a_kept_lease_when_the_next_page_fails_then_the_kept_lease_is_the_one_still_owned()
-> TestResult {
    let fixture = Fixture::new("page-loop-fault").await?;
    let pager = Pager::new(&fixture, 3, Some(2));
    let owned = Owned::default();
    let result = settle(&owned, &pager, true, None).await?;
    assert!(matches!(result, Err(SweepError::Operation("page fault"))));
    let mut left = owned.take();
    assert_eq!(left.len(), 1);
    let kept = left.pop().ok_or("no lease left owned")?;
    assert_eq!(kept.token(), Some([1_u8].as_slice()));
    fixture.store.release_lease(kept).await?;
    let resumed = reclaim(&fixture).await?;
    assert_eq!(resumed.token(), Some([1_u8].as_slice()));
    fixture.finish().await
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_one_page_slot_when_a_successor_is_staged_then_staging_waits_for_commit() -> TestResult
{
    let fixture = Fixture::new("page-loop-one-slot").await?;
    let pager = Pager::new(&fixture, 2, None);
    let owned = Owned::default();
    let slots = shared::PageSlots::from_plan(shared::CapacityPlan::partition(1, 1));

    settle(&owned, &pager, true, Some(slots.permit_pools())).await??;

    assert!(!pager.overlap.get());
    assert_eq!(slots.available_permits(), 1);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_page_slots_when_a_successor_is_staged_then_staging_overlaps_commit() -> TestResult
{
    let fixture = Fixture::new("page-loop-two-slots").await?;
    let pager = Pager::new(&fixture, 2, None);
    let owned = Owned::default();
    let slots = shared::PageSlots::from_plan(shared::CapacityPlan::partition(2, 1));

    settle(&owned, &pager, true, Some(slots.permit_pools())).await??;

    assert!(pager.overlap.get());
    assert_eq!(slots.available_permits(), 2);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_zero_versions_first_page_no_next_then_alias_is_skipped() -> TestResult {
    let fixture = Fixture::new("page-loop-zero-versions").await?;
    let pager = Pager::new(&fixture, 1, None);
    let lease = pager.fixture.seed().await?;
    let evidence = crate::execution::evidence::Evidence::test_machines();
    let stage = pager.stage(lease.clone(), true);
    let pending = evidence.pending(&lease, &stage);
    assert!(pending.is_some());
    let signal = pending.unwrap();
    let mut rx = signal.subscribe();
    let mut context = crate::execution::test_transport::Resources::new("us-east-1").await?;
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let context = context.runtime(&catalog, &fixture.store, &crate::control::Progress::new(None))?;
    crate::execution::page::commit_stage(&context, stage, lease).await?;
    assert_eq!(rx.wait_for(Option::is_some).await.unwrap(), Ok(Some(true)));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_failed_versions_listing_then_alias_signal_is_false() -> TestResult {
    let fixture = Fixture::new("page-loop-failed-versions").await?;
    let pager = Pager::new(&fixture, 1, Some(1));
    let lease = pager.fixture.seed().await?;
    let evidence = crate::execution::evidence::Evidence::test_machines();
    let stage = pager.stage(lease.clone(), true);
    let pending = evidence.pending(&lease, &stage);
    assert!(pending.is_none());
    let signal = evidence.signal(lease.scope()).unwrap();
    let mut rx = signal.subscribe();
    assert_eq!(rx.wait_for(Option::is_some).await.unwrap(), Ok(Some(false)));
    Ok(())
}

fn versions_scope(fixture: &Fixture) -> TestResult<inventory_core::inventory::ScopeKey> {
    let parent = inventory_core::inventory::ResourceKey {
        account: fixture.scope.account().clone(),
        region: fixture.scope.region().clone(),
        kind: inventory_core::inventory::Kind::parse("AWS::StepFunctions::StateMachine")?,
        id: inventory_core::inventory::ResourceId::parse("state-machine-1")?,
    };
    Ok(inventory_core::inventory::ScopeKey::new(
        fixture.scope.account().clone(),
        fixture.scope.region().clone(),
        inventory_core::inventory::ServiceId::parse("sfn")?,
        inventory_core::inventory::OperationId::parse("ListStateMachineVersions")?,
        Some(parent),
    )?)
}

async fn seed_versions_lease(fixture: &Fixture) -> TestResult<WorkLease> {
    fixture
        .store
        .seed_works(&[inventory_engine::inventory::WorkSpec::new(
            fixture.sweep.clone(),
            versions_scope(fixture)?,
            None,
            Vec::new(),
        )?])
        .await?;
    Ok(fixture
        .store
        .claim(&fixture.sweep, fixture.now, fixture.lease_ms)
        .await?
        .ok_or("versions work absent")?)
}

async fn wait_signal(
    rx: &mut tokio::sync::watch::Receiver<Option<bool>>,
) -> TestResult<Option<bool>> {
    let value = tokio::time::timeout(std::time::Duration::from_secs(5), rx.wait_for(Option::is_some))
        .await
        .map_err(|_| "signal wait timed out")?;
    Ok(*value.borrow())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_empty_versions_first_page_no_next_then_alias_signal_is_true() -> TestResult {
    let fixture = Fixture::new("page-loop-versions-empty-done").await?;
    let lease = seed_versions_lease(&fixture).await?;
    let mut resources = crate::execution::test_transport::Resources::new("us-east-1").await?;
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let evidence = crate::execution::evidence::Evidence::test_machines();
    let context = resources.runtime_with_evidence(&catalog, &fixture.store, &crate::control::Progress::new(None), evidence)?;
    let pager = Pager::new(&fixture, 1, None);
    let stage = pager.stage(lease.clone(), true);
    let mut rx = context.evidence.pending(&lease, &stage).ok_or("pending signal absent")?.subscribe();
    crate::execution::page::commit_stage(&context, stage, lease).await?;
    assert_eq!(wait_signal(&mut rx).await?, Some(true));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_empty_versions_page_with_next_then_alias_signal_is_false() -> TestResult {
    let fixture = Fixture::new("page-loop-versions-empty-next").await?;
    let lease = seed_versions_lease(&fixture).await?;
    let mut resources = crate::execution::test_transport::Resources::new("us-east-1").await?;
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let evidence = crate::execution::evidence::Evidence::test_machines();
    let context = resources.runtime_with_evidence(&catalog, &fixture.store, &crate::control::Progress::new(None), evidence)?;
    let pager = Pager::new(&fixture, 2, None);
    let stage = pager.stage(lease.clone(), true);
    let mut rx = context.evidence.pending(&lease, &stage).ok_or("pending signal absent")?.subscribe();
    assert_eq!(wait_signal(&mut rx).await?, Some(false));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_versions_page_with_version_then_alias_signal_is_false() -> TestResult {
    let fixture = Fixture::new("page-loop-versions-with-version").await?;
    let lease = seed_versions_lease(&fixture).await?;
    let mut resources = crate::execution::test_transport::Resources::new("us-east-1").await?;
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let evidence = crate::execution::evidence::Evidence::test_machines();
    let context = resources.runtime_with_evidence(&catalog, &fixture.store, &crate::control::Progress::new(None), evidence)?;
    let pager = Pager::new(&fixture, 1, None);
    let stage = pager.stage(lease.clone(), true);
    let mut rx = context.evidence.pending(&lease, &stage).ok_or("pending signal absent")?.subscribe();
    assert_eq!(wait_signal(&mut rx).await?, Some(false));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_failed_versions_listing_then_alias_signal_is_false() -> TestResult {
    let fixture = Fixture::new("page-loop-versions-failed").await?;
    let lease = seed_versions_lease(&fixture).await?;
    let mut resources = crate::execution::test_transport::Resources::new("us-east-1").await?;
    let catalog = crate::record::policy_dfgk_tests::fixture::catalog()?;
    let evidence = crate::execution::evidence::Evidence::test_machines();
    let context = resources.runtime_with_evidence(&catalog, &fixture.store, &crate::control::Progress::new(None), evidence)?;
    let pager = Pager::new(&fixture, 1, Some(1));
    let stage = pager.stage(lease.clone(), true);
    let mut rx = context.evidence.pending(&lease, &stage).ok_or("pending signal absent")?.subscribe();
    crate::execution::page::commit_stage(&context, stage, lease).await?;
    assert_eq!(wait_signal(&mut rx).await?, Some(false));
    fixture.finish().await
}
