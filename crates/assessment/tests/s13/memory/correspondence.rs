use super::{
    CHILD_BINDINGS, FIRST_DIGEST, QUEUE_BYTES, QUEUE_SCOPES, QUEUE_TOKENS, SECOND_DIGEST,
    TestResult, continuation, memory, observation, scope,
};
use inventory_assessment::snapshot::s13::{
    Claim, Committed, LeaseIdentity, Outcome, Page, PageCommitError, QueueLimits, QueueState,
    RestoreManifest, ScopeCheckpoint, ScopeIdentity, ScopeState, Seed, SweepError, claim, commit,
    commit_charged_page, commit_with_children, settle_partial,
};
use inventory_core::inventory::page_charge::PageChargeError;
use inventory_core::inventory::{AccountId, DiscoveryContext, ScopeKey, ScopeOutcome};
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::{
    ChangeStats, CommitResult, InventoryStore, MemorySweep, MemorySweepLimits, MemoryTrace,
    PageCommit, SchemaRegistry, StageLimits, StoreError, SweepId, SweepSummary, WorkCommit,
    WorkLease, WorkSpec,
};
use std::{collections::BTreeSet, num::NonZeroUsize};
use tokio_util::sync::CancellationToken;

#[path = "correspondence/payload.rs"]
mod payload;
#[path = "correspondence/stale_charge.rs"]
mod stale_charge;

const LEASE_MS: i64 = 5_000;

struct Work {
    identity: Vec<u8>,
    scope: ScopeKey,
    token: Option<&'static [u8]>,
    bindings: &'static [u8],
    context: Vec<u8>,
}

impl Work {
    fn seed(&self) -> TestResult<Seed> {
        Ok(Seed {
            identity: ScopeIdentity::new(
                self.identity.clone(),
                self.bindings.to_vec(),
                self.context.clone(),
            )?,
            token: self.token.map(<[u8]>::to_vec),
        })
    }

    fn spec(&self, sweep: &SweepId) -> TestResult<WorkSpec> {
        let spec = WorkSpec::new(
            sweep.clone(),
            self.scope.clone(),
            self.token.map(<[u8]>::to_vec),
            self.bindings.to_vec(),
        )?;
        Ok(spec.with_context(self.context.clone())?)
    }

    fn state<'a>(&self, queue: &'a QueueState<'_>) -> TestResult<&'a ScopeState> {
        queue
            .scope(&self.identity)
            .ok_or_else(|| "missing pure scope".into())
    }

    fn fence<'a>(&'a self, lease: &'a WorkLease) -> LeaseIdentity<'a> {
        assert_eq!(lease.scope(), &self.scope);
        LeaseIdentity {
            sweep: lease.sweep().as_str().as_bytes(),
            scope: &self.identity,
            bindings: lease.bindings(),
            context: lease.context(),
            generation: lease.generation(),
            token: lease.token(),
        }
    }

    fn assert_lease(&self, queue: &QueueState<'_>, lease: &WorkLease) -> TestResult {
        let state = self.state(queue)?;
        let fence = self.fence(lease);
        assert_eq!(fence.sweep, queue.sweep());
        assert_eq!(fence.bindings, self.bindings);
        assert_eq!(fence.context, self.context.as_slice());
        assert_eq!(fence.bindings, state.bindings());
        assert_eq!(fence.context, state.context());
        assert_eq!(fence.token, state.token());
        assert_eq!(fence.generation, state.generation());
        Ok(())
    }
}

#[derive(Clone, Copy)]
enum End {
    ExplicitPartial,
    Complete,
    HistoryLimit,
}

#[tokio::test]
async fn memory_and_pure_queue_agree_on_successors_and_partial_settlement() -> TestResult {
    run_trace(End::ExplicitPartial).await
}

#[tokio::test]
async fn memory_and_pure_queue_agree_on_terminal_child_page() -> TestResult {
    run_trace(End::Complete).await
}

#[tokio::test]
async fn charged_identity_rejections_preserve_state_and_recover() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let foreign_account = AccountId::parse("210987654321")?;
    let sweep = SweepId::new("s13-charged-identity".to_owned())?;
    let root = work_for(&account, "ListThings1", None, CHILD_BINDINGS)?;
    let child = work_for(
        &account,
        "ListThings2",
        Some(b"child-start"),
        CHILD_BINDINGS,
    )?;
    let foreign_child = work_for(
        &foreign_account,
        "ListThings2",
        Some(b"foreign-start"),
        CHILD_BINDINGS,
    )?;
    let mut queue = charged_queue(&sweep, &root, *registry.digest())?;
    let store = memory_with_limits(&account, registry, QUEUE_SCOPES, 4)?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root.spec(&sweep)?]).await?;
    let lease = claim_one(&store, &mut queue, &sweep, &root, 1_000).await?;
    let digest = queue.checkpoint_digest();
    let bytes = queue.logical_bytes();
    let summary = SweepSummary {
        work_pending: 1,
        ..SweepSummary::default()
    };

    reject_foreign_observation(
        &store,
        &mut queue,
        &sweep,
        &root,
        &lease,
        &foreign_account,
        digest,
        bytes,
        summary,
    )
    .await?;
    reject_foreign_child(
        &store,
        &mut queue,
        &sweep,
        &root,
        &lease,
        &foreign_child,
        digest,
        bytes,
        summary,
    )
    .await?;
    accept_charged_page(&store, &mut queue, &sweep, &root, &child, lease).await
}

fn work_for(
    account: &AccountId,
    operation: &str,
    token: Option<&'static [u8]>,
    bindings: &'static [u8],
) -> TestResult<Work> {
    let scope = scope(account, operation)?;
    Ok(Work {
        identity: canonical_scope(&scope)?,
        scope,
        token,
        bindings,
        context: Vec::new(),
    })
}

#[test]
fn checkpoint_cannot_be_rebound_to_another_catalog() -> TestResult {
    let sweep = SweepId::new("s13-catalog-restore".to_owned())?;
    let account = AccountId::parse("123456789012")?;
    let root = work_for(&account, "ListThings1", None, CHILD_BINDINGS)?;
    let scopes = BTreeSet::from([root.identity.as_slice()]);
    let original = [0x43; 32];
    let restore = |catalog| {
        let queue = charged_queue(&sweep, &root, original)?;
        let manifest = RestoreManifest {
            scopes: &scopes,
            history_len: 0,
            logical_bytes: queue.logical_bytes(),
            digest: queue.checkpoint_digest(),
        };
        Ok::<_, Box<dyn std::error::Error>>(QueueState::restore_with_catalog(
            sweep.as_str().as_bytes(),
            QueueLimits::new(QUEUE_SCOPES, QUEUE_TOKENS, QUEUE_BYTES),
            catalog,
            manifest,
            queue.into_scopes(),
        ))
    };
    for catalog in [Some([0x44; 32]), None] {
        assert!(matches!(
            restore(catalog)?,
            Err(SweepError::CheckpointMismatch)
        ));
    }
    let restored = restore(Some(original))??;
    assert_eq!(restored.catalog_digest(), Some(&original));
    assert_eq!(root.state(&restored)?.token(), root.token);
    Ok(())
}

fn charged_queue<'a>(
    sweep: &'a SweepId,
    root: &'a Work,
    catalog: [u8; 32],
) -> TestResult<QueueState<'a>> {
    let mut queue = QueueState::new_for_catalog(
        sweep.as_str().as_bytes(),
        QueueLimits::new(QUEUE_SCOPES, QUEUE_TOKENS, QUEUE_BYTES),
        catalog,
    )?;
    let Seed { identity, token } = root.seed()?;
    queue.seed_with_token(identity, token)?;
    Ok(queue)
}

async fn reject_foreign_observation(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    sweep: &SweepId,
    root: &Work,
    lease: &WorkLease,
    foreign_account: &AccountId,
    digest: [u8; 32],
    bytes: usize,
    summary: SweepSummary,
) -> TestResult {
    let page = continuation(
        lease.clone(),
        1_001,
        b"root-next",
        FIRST_DIGEST,
        Some(observation(
            foreign_account,
            "AWS::Example::Kind1",
            "foreign-observation",
        )?),
        None,
    );
    assert!(matches!(
        store.admit_page(&page),
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::Identity
        )))
    ));
    assert!(matches!(
        store.commit_page(page).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::Identity
        )))
    ));
    assert_rejected_page_state(store, queue, sweep, root, lease, digest, bytes, summary).await
}

async fn reject_foreign_child(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    sweep: &SweepId,
    root: &Work,
    lease: &WorkLease,
    foreign_child: &Work,
    digest: [u8; 32],
    bytes: usize,
    summary: SweepSummary,
) -> TestResult {
    let page = continuation(
        lease.clone(),
        1_001,
        b"root-next",
        FIRST_DIGEST,
        None,
        Some(foreign_child.spec(sweep)?),
    );
    assert!(matches!(
        store.admit_page(&page),
        Err(StoreError::PageAdmission(PageAdmissionError::Invalid(
            "child work is not in this sweep, account, or bound catalog"
        )))
    ));
    assert!(matches!(
        store.commit_page(page).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Invalid(
            "child work is not in this sweep, account, or bound catalog"
        )))
    ));
    assert!(queue.scope(&foreign_child.identity).is_none());
    assert_rejected_page_state(store, queue, sweep, root, lease, digest, bytes, summary).await
}

async fn assert_rejected_page_state(
    store: &MemorySweep,
    queue: &QueueState<'_>,
    sweep: &SweepId,
    root: &Work,
    lease: &WorkLease,
    digest: [u8; 32],
    bytes: usize,
    summary: SweepSummary,
) -> TestResult {
    root.assert_lease(queue, lease)?;
    let state = root.state(queue)?;
    assert_eq!(state.until_ms(), Some(6_000));
    assert_eq!(state.outcome(), None);
    assert!(state.history().is_empty());
    assert_eq!(queue.checkpoint_digest(), digest);
    assert_eq!(queue.logical_bytes(), bytes);
    assert_eq!(store.sweep_summary(sweep).await?, summary);
    Ok(())
}

async fn accept_charged_page(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    sweep: &SweepId,
    root: &Work,
    child: &Work,
    lease: WorkLease,
) -> TestResult {
    let page = continuation(
        lease,
        1_001,
        b"root-next",
        FIRST_DIGEST,
        Some(observation(
            root.scope.account(),
            "AWS::Example::Kind1",
            "accepted-charged-page",
        )?),
        Some(child.spec(sweep)?),
    );
    let (foreign, _) = super::super::postgres_support::registry(4, None)?;
    let prior_digest = queue.checkpoint_digest();
    let prior_bytes = queue.logical_bytes();
    assert_eq!(
        commit_charged_page(
            queue,
            &root.identity,
            pure_page(root, &page, None),
            vec![child.seed()?],
            foreign.admit_page(&page)?,
        ),
        Err(PageCommitError::CatalogMismatch)
    );
    assert_eq!(queue.checkpoint_digest(), prior_digest);
    assert_eq!(queue.logical_bytes(), prior_bytes);
    assert!(queue.scope(&child.identity).is_none());
    let admitted = store.admit_page(&page)?;
    let expected = commit_charged_page(
        queue,
        &root.identity,
        pure_page(root, &page, None),
        vec![child.seed()?],
        admitted,
    )?;
    assert_eq!(
        expected,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    assert_eq!(root.state(queue)?.token(), Some(b"root-next".as_slice()));
    assert_eq!(root.state(queue)?.history(), &[FIRST_DIGEST]);
    assert_eq!(child.state(queue)?.token(), child.token);
    assert_eq!(
        store.commit_page(page).await?,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(1),
            repeated_token: false,
        }
    );
    assert_eq!(
        store.sweep_summary(sweep).await?,
        SweepSummary {
            resources_observed: 1,
            work_pending: 2,
            ..SweepSummary::default()
        }
    );
    recover_charged_successors(store, queue, sweep, root, child).await
}

async fn recover_charged_successors(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    sweep: &SweepId,
    root: &Work,
    child: &Work,
) -> TestResult {
    let leases = store.claim_batch(sweep, 1_002, LEASE_MS, 4).await?;
    assert_eq!(leases.len(), 2);
    let mut root_claimed = false;
    let mut child_claimed = false;
    for lease in leases {
        let work = if lease.scope() == &root.scope {
            root_claimed = true;
            root
        } else if lease.scope() == &child.scope {
            child_claimed = true;
            child
        } else {
            return Err("recovery claimed work outside the accepted page".into());
        };
        assert_eq!(
            claim(queue, &work.identity, 1_002, LEASE_MS)?,
            Some(Claim {
                generation: lease.generation(),
                until_ms: 6_002,
            })
        );
        work.assert_lease(queue, &lease)?;
    }
    assert!(root_claimed);
    assert!(child_claimed);
    Ok(())
}

#[tokio::test]
async fn rejected_seed_batch_retries_duplicate_without_replacing_first_seed() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-duplicate-seed".to_owned())?;
    let scope_key = scope(&account, "ListThings1")?;
    let first = Work {
        identity: canonical_scope(&scope_key)?,
        scope: scope_key.clone(),
        token: Some(b"first-token"),
        bindings: &[0xa0],
        context: Vec::new(),
    };
    let duplicate = Work {
        identity: first.identity.clone(),
        scope: scope_key,
        token: Some(b"different-token"),
        bindings: &[0xb0],
        context: Vec::new(),
    };
    let rejected_scope = scope(&account, "ListThings2")?;
    let rejected = Work {
        identity: canonical_scope(&rejected_scope)?,
        scope: rejected_scope,
        token: Some(b"rejected-token"),
        bindings: &[0xc0],
        context: Vec::new(),
    };
    let mut pure = QueueState::new_with_byte_limit(
        sweep.as_str().as_bytes(),
        QueueLimits::new(1, 0, QUEUE_BYTES),
    )?;
    for work in [&first, &duplicate] {
        let Seed { identity, token } = work.seed()?;
        pure.seed_with_token(identity, token)?;
    }
    let pure_state = first.state(&pure)?;
    assert_eq!(pure_state.token(), first.token);
    assert_eq!(pure_state.bindings(), first.bindings);
    assert_eq!(
        claim(&mut pure, &first.identity, 1_000, LEASE_MS)?,
        Some(Claim {
            generation: 1,
            until_ms: 6_000,
        })
    );

    let store = memory_with_limits(&account, registry, 1, 4)?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[first.spec(&sweep)?]).await?;
    assert!(matches!(
        store
            .seed_works(&[duplicate.spec(&sweep)?, rejected.spec(&sweep)?])
            .await,
        Err(StoreError::Invalid("memory queue work limit exceeded"))
    ));
    assert!(matches!(
        store.seed_works(&[rejected.spec(&sweep)?]).await,
        Err(StoreError::Invalid("memory queue work limit exceeded"))
    ));
    store.seed_works(&[duplicate.spec(&sweep)?]).await?;
    let [lease]: [WorkLease; 1] = store
        .claim_batch(&sweep, 1_000, LEASE_MS, 4)
        .await?
        .try_into()
        .map_err(|_| "rejected seed batch changed the queued scope set")?;
    assert_eq!(lease.scope(), &first.scope);
    assert_eq!(lease.token(), first.token);
    assert_eq!(lease.bindings(), first.bindings);
    store
        .finish_scope(lease, ScopeOutcome::Partial, 1_001, None)
        .await?;
    assert_eq!(
        store.sweep_summary(&sweep).await?,
        SweepSummary {
            partial_scopes: 1,
            ..SweepSummary::default()
        }
    );
    let trace = store.freeze()?;
    let [WorkCommit::Finish(finish)] = trace.work() else {
        return Err("expected one settlement for the first admitted seed".into());
    };
    assert_eq!(finish.lease.token(), first.token);
    assert_eq!(finish.lease.bindings(), first.bindings);
    let [first_seed, retry_seed] = trace.seeds() else {
        return Err("expected the rejected seed batch to leave no trace event".into());
    };
    let [first_work] = first_seed.work() else {
        return Err("expected the original seed as the first trace event".into());
    };
    let [retry_work] = retry_seed.work() else {
        return Err("expected only the duplicate seed in the successful retry".into());
    };
    for (work, expected) in [(first_work, &first), (retry_work, &duplicate)] {
        let (resolved_registry, _) = super::super::postgres_support::registry(3, None)?;
        let replay = memory_with_limits(&account, resolved_registry, 1, 4)?;
        replay.create_sweep_manifest(&sweep, &account).await?;
        replay.seed_works(std::slice::from_ref(work)).await?;
        let [next_lease]: [WorkLease; 1] = replay
            .claim_batch(&sweep, 1_000, LEASE_MS, 1)
            .await?
            .try_into()
            .map_err(|_| "each committed seed must replay as exactly one claim")?;
        assert_eq!(next_lease.scope(), &expected.scope);
        assert_eq!(next_lease.token(), expected.token);
        assert_eq!(next_lease.bindings(), expected.bindings);
    }
    assert!(trace.seeds().iter().all(|seed| {
        seed.work()
            .iter()
            .all(|work| work.scope().operation().as_str() != "ListThings2")
    }));
    assert_duplicate_restore_rejected(&first, &duplicate, &sweep)?;
    Ok(())
}

#[tokio::test]
async fn completed_memory_sweep_rejects_mixed_retry_and_new_seed_atomically() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-completed-seed-fence".to_owned())?;
    assert_completed_sweep_seed_fence(&account, registry, &sweep, false).await
}

#[tokio::test]
async fn unavailable_only_memory_sweep_rejects_mixed_retry_and_new_seed_atomically() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789013")?;
    let sweep = SweepId::new("s13-unavailable-seed-fence".to_owned())?;
    assert_completed_sweep_seed_fence(&account, registry, &sweep, true).await
}

struct CompletedSeedFence {
    store: MemorySweep,
    first: Work,
    retry: Work,
    distinct: Work,
    summary: SweepSummary,
}

async fn assert_completed_sweep_seed_fence(
    account: &AccountId,
    registry: SchemaRegistry,
    sweep: &SweepId,
    unavailable_only: bool,
) -> TestResult {
    let fence = completed_seed_fence(account, registry, sweep, unavailable_only).await?;
    assert_completed_seed_rejection(fence, sweep, unavailable_only).await
}

async fn completed_seed_fence(
    account: &AccountId,
    registry: SchemaRegistry,
    sweep: &SweepId,
    unavailable_only: bool,
) -> TestResult<CompletedSeedFence> {
    let first_scope = scope(account, "ListThings0")?;
    let first = Work {
        identity: canonical_scope(&first_scope)?,
        scope: first_scope.clone(),
        token: Some(b"first-token"),
        bindings: &[0xa0],
        context: Vec::new(),
    };
    let retry = Work {
        identity: first.identity.clone(),
        scope: first_scope,
        token: Some(b"retry-token"),
        bindings: &[0xb0],
        context: Vec::new(),
    };
    let distinct_scope = scope(account, "ListThings1")?;
    let distinct = Work {
        identity: canonical_scope(&distinct_scope)?,
        scope: distinct_scope,
        token: Some(b"new-token"),
        bindings: &[0xc0],
        context: Vec::new(),
    };
    let store = memory_with_limits(account, registry, QUEUE_SCOPES, 4)?;
    store.create_sweep_manifest(sweep, account).await?;
    let mut first_seed = first.spec(sweep)?;
    if unavailable_only {
        first_seed.mark_region_unavailable();
    }
    store.seed_works(&[first_seed]).await?;
    if !unavailable_only {
        let lease = store
            .claim(sweep, 1_000, LEASE_MS)
            .await?
            .ok_or("expected claim for terminal successful sweep")?;
        store.commit_page(terminal(lease, 1_001)).await?;
    }
    let summary = if unavailable_only {
        SweepSummary::default()
    } else {
        SweepSummary {
            complete_scopes: 1,
            ..SweepSummary::default()
        }
    };
    assert_eq!(store.sweep_summary(sweep).await?, summary);
    Ok(CompletedSeedFence {
        store,
        first,
        retry,
        distinct,
        summary,
    })
}

async fn assert_completed_seed_rejection(
    fence: CompletedSeedFence,
    sweep: &SweepId,
    unavailable_only: bool,
) -> TestResult {
    let CompletedSeedFence {
        store,
        first,
        retry,
        distinct,
        summary,
    } = fence;
    assert!(matches!(
        store
            .seed_works(&[distinct.spec(sweep)?, retry.spec(sweep)?])
            .await,
        Err(StoreError::Invalid("completed sweep cannot admit new work"))
    ));
    assert_eq!(store.sweep_summary(sweep).await?, summary);
    assert!(
        store
            .claim_batch(sweep, 1_002, LEASE_MS, 4)
            .await?
            .is_empty()
    );
    store.seed_works(&[retry.spec(sweep)?]).await?;
    assert_eq!(store.sweep_summary(sweep).await?, summary);
    assert!(
        store
            .claim_batch(sweep, 1_003, LEASE_MS, 4)
            .await?
            .is_empty()
    );
    let trace = store.freeze()?;
    assert_completed_seed_trace(&trace, &first, &retry, &distinct, summary, unavailable_only)
}

fn assert_completed_seed_trace(
    trace: &MemoryTrace,
    first: &Work,
    retry: &Work,
    distinct: &Work,
    summary: SweepSummary,
    unavailable_only: bool,
) -> TestResult {
    assert_eq!(trace.summary(), summary);
    let [initial, accepted_retry] = trace.seeds() else {
        return Err("expected only the initial seed and successful same-key retry".into());
    };
    let ([initial_work], [retry_work]) = (initial.work(), accepted_retry.work()) else {
        return Err("expected one work item in each committed seed batch".into());
    };
    for (work, expected) in [(initial_work, first), (retry_work, retry)] {
        assert_eq!(work.scope(), &expected.scope);
        assert_eq!(work.token(), expected.token);
        assert_eq!(work.bindings(), expected.bindings);
    }
    assert_eq!(initial_work.is_region_unavailable(), unavailable_only);
    assert!(!retry_work.is_region_unavailable());
    assert!(trace.seeds().iter().all(|seed| {
        seed.work()
            .iter()
            .all(|work| work.scope() != &distinct.scope)
    }));
    if unavailable_only {
        assert!(trace.work().is_empty());
    } else {
        let [WorkCommit::Page(completion)] = trace.work() else {
            return Err("expected only the terminal page for the completed sweep".into());
        };
        assert_eq!(completion.page.lease.scope(), &first.scope);
        assert_eq!(completion.page.lease.token(), first.token);
        assert_eq!(completion.page.lease.bindings(), first.bindings);
        assert!(completion.page.done);
    }
    Ok(())
}

#[tokio::test]
async fn unavailable_child_matches_memory_and_survives_checked_restore() -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-unavailable-child".to_owned())?;
    let root_scope = scope(&account, "ListThings1")?;
    let root = Work {
        identity: canonical_scope(&root_scope)?,
        scope: root_scope,
        token: None,
        bindings: &[0xa0],
        context: Vec::new(),
    };
    let child_scope = scope(&account, "ListThings0")?;
    let child = Work {
        identity: canonical_scope(&child_scope)?,
        scope: child_scope,
        token: Some(b"child-token"),
        bindings: CHILD_BINDINGS,
        context: Vec::new(),
    };
    let mut pure = QueueState::new_with_byte_limit(
        sweep.as_str().as_bytes(),
        QueueLimits::new(2, 1, QUEUE_BYTES),
    )?;
    let Seed { identity, token } = root.seed()?;
    pure.seed_with_token(identity, token)?;
    let pure_claim =
        claim(&mut pure, &root.identity, 1_000, LEASE_MS)?.ok_or("expected pure root claim")?;
    let unavailable_page = Page {
        lease: LeaseIdentity {
            sweep: sweep.as_str().as_bytes(),
            scope: &root.identity,
            bindings: root.bindings,
            context: &root.context,
            generation: pure_claim.generation,
            token: root.token,
        },
        observed_at_ms: 1_001,
        next_token: None,
        continuation_digest: None,
        done: true,
        keep_ms: None,
    };
    commit_with_children(
        &mut pure,
        &root.identity,
        unavailable_page,
        vec![child.seed()?.unavailable()],
    )?;
    assert!(child.state(&pure)?.is_unavailable());
    assert_eq!(claim(&mut pure, &child.identity, 1_001, LEASE_MS)?, None);

    let store = memory_with_limits(&account, registry, 2, 2)?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root.spec(&sweep)?]).await?;
    let lease = store
        .claim(&sweep, 1_000, LEASE_MS)
        .await?
        .ok_or("expected memory root claim")?;
    let mut unavailable_work = child.spec(&sweep)?;
    unavailable_work.mark_region_unavailable();
    let mut page = terminal(lease, 1_001);
    page.children.push(unavailable_work);
    store.commit_page(page).await?;
    assert!(store.claim(&sweep, 1_001, LEASE_MS).await?.is_none());
    assert_eq!(
        store.sweep_summary(&sweep).await?,
        SweepSummary {
            complete_scopes: 1,
            ..SweepSummary::default()
        }
    );
    let trace = store.freeze()?;
    let [WorkCommit::Page(root_commit)] = trace.work() else {
        return Err("expected the terminal root page carrying the unavailable child".into());
    };
    let [unavailable] = root_commit.page.children.as_slice() else {
        return Err("expected exactly one downstream child".into());
    };
    assert!(unavailable.is_region_unavailable());

    let scopes = BTreeSet::from([root.identity.as_slice(), child.identity.as_slice()]);
    let manifest = RestoreManifest {
        scopes: &scopes,
        history_len: pure.history_len(),
        logical_bytes: pure.logical_bytes(),
        digest: pure.checkpoint_digest(),
    };
    let digest = manifest.digest;
    let logical_bytes = manifest.logical_bytes;
    let checkpoints = pure.into_scopes().collect::<Vec<_>>();
    let mut restored = QueueState::restore_checked(
        sweep.as_str().as_bytes(),
        QueueLimits::new(2, 1, QUEUE_BYTES),
        manifest,
        checkpoints,
    )?;
    assert!(child.state(&restored)?.is_unavailable());
    assert_eq!(child.state(&restored)?.outcome(), None);
    assert_eq!(
        claim(&mut restored, &child.identity, 1_001, LEASE_MS)?,
        None
    );
    assert_eq!(root.state(&restored)?.outcome(), Some(Outcome::Complete));
    let altered = restored
        .into_scopes()
        .map(|mut checkpoint| {
            if checkpoint.identity.scope() == child.identity.as_slice() {
                checkpoint.identity = ScopeIdentity::new(
                    checkpoint.identity.scope().to_vec(),
                    checkpoint.identity.bindings().to_vec(),
                    checkpoint.identity.context().to_vec(),
                )?;
            }
            Ok(checkpoint)
        })
        .collect::<TestResult<Vec<_>>>()?;
    assert!(matches!(
        QueueState::restore_checked(
            sweep.as_str().as_bytes(),
            QueueLimits::new(2, 1, QUEUE_BYTES),
            RestoreManifest {
                scopes: &scopes,
                history_len: 0,
                logical_bytes,
                digest,
            },
            altered,
        ),
        Err(SweepError::CheckpointMismatch)
    ));
    Ok(())
}

#[tokio::test]
async fn memory_and_pure_queue_agree_on_rejected_child_page_and_retry() -> TestResult {
    run_trace(End::HistoryLimit).await
}

async fn run_trace(end: End) -> TestResult {
    let (registry, _) = super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-correspondence".to_owned())?;
    let catalog = *registry.digest();
    let store = memory(&account, registry)?;
    let mut queue = QueueState::new_for_catalog(
        sweep.as_str().as_bytes(),
        QueueLimits::new(QUEUE_SCOPES, QUEUE_TOKENS, QUEUE_BYTES),
        catalog,
    )?;
    let root_scope = scope(&account, "ListThings1")?;
    let root = Work {
        identity: canonical_scope(&root_scope)?,
        scope: root_scope,
        token: Some(b"root-start"),
        bindings: &[0xa0],
        context: Vec::new(),
    };
    let (context, discriminator) = DiscoveryContext::empty().encode_with_discriminator()?;
    let child_scope = scope(&account, "ListThings0")?.with_context(discriminator);
    let child = Work {
        identity: canonical_scope(&child_scope)?,
        scope: child_scope,
        token: Some(b"child-start"),
        bindings: CHILD_BINDINGS,
        context,
    };
    let Seed { identity, token } = root.seed()?;
    queue.seed_with_token(identity, token)?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root.spec(&sweep)?]).await?;

    let initial = claim_one(&store, &mut queue, &sweep, &root, 1_000).await?;
    assert_eq!(initial.token(), root.token);
    assert_eq!(initial.generation(), 1);
    let kept = first_page(&store, &mut queue, initial, &root, &child).await?;
    let downstream = claim_one(&store, &mut queue, &sweep, &child, 1_200).await?;
    assert_eq!(downstream.token(), child.token);
    assert_eq!(downstream.generation(), 1);
    let scopes = BTreeSet::from([root.identity.as_slice(), child.identity.as_slice()]);
    let manifest = RestoreManifest {
        scopes: &scopes,
        history_len: 1,
        logical_bytes: root.identity.len()
            + root.bindings.len()
            + root.context.len()
            + b"root-next".len()
            + FIRST_DIGEST.len()
            + child.identity.len()
            + child.bindings.len()
            + child.context.len()
            + child.token.map_or(0, <[u8]>::len),
        digest: queue.checkpoint_digest(),
    };
    let checkpoints = queue.into_scopes().collect::<Vec<_>>();
    let mut next_queue = QueueState::restore_with_catalog(
        sweep.as_str().as_bytes(),
        QueueLimits::new(QUEUE_SCOPES, QUEUE_TOKENS, QUEUE_BYTES),
        Some(catalog),
        manifest,
        checkpoints.into_iter(),
    )?;
    root.assert_lease(&next_queue, &kept)?;
    child.assert_lease(&next_queue, &downstream)?;
    assert_eq!(root.state(&next_queue)?.until_ms(), Some(6_001));
    let successor = empty_page(&store, &mut next_queue, kept, &root).await?;
    repeat_page(&store, &mut next_queue, successor, &root, &child).await?;
    assert_eq!(store.sweep_summary(&sweep).await?, summary(0, 1, 1));
    match end {
        End::ExplicitPartial => settle_child(store, next_queue, downstream, &root, &child).await,
        End::Complete => complete_child(store, &mut next_queue, downstream, &root, &child).await,
        End::HistoryLimit => reject_child(store, &mut next_queue, downstream, &child).await,
    }
}

fn memory_with_limits(
    account: &AccountId,
    registry: SchemaRegistry,
    queue_scopes: usize,
    seed_items: usize,
) -> TestResult<MemorySweep> {
    let scope_limit = NonZeroUsize::new(queue_scopes).ok_or("zero work limit")?;
    let token_limit = NonZeroUsize::new(QUEUE_TOKENS).ok_or("zero token limit")?;
    let byte_limit = NonZeroUsize::new(QUEUE_BYTES).ok_or("zero byte limit")?;
    let seed_limit = NonZeroUsize::new(seed_items).ok_or("zero seed item limit")?;
    Ok(MemorySweep::new(
        account.clone(),
        registry,
        MemorySweepLimits {
            queue_scopes: scope_limit,
            queue_tokens: token_limit,
            queue_bytes: byte_limit,
            stage: StageLimits {
                items: NonZeroUsize::new(4).ok_or("zero stage item limit")?,
                payload_bytes: byte_limit,
            },
            seed_items: seed_limit,
            seed_bytes: byte_limit,
        },
        CancellationToken::new(),
    ))
}

fn assert_duplicate_restore_rejected(
    first: &Work,
    duplicate: &Work,
    sweep: &SweepId,
) -> TestResult {
    let scopes = BTreeSet::from([first.identity.as_slice()]);
    let logical_bytes =
        first.identity.len() + first.bindings.len() + first.token.map_or(0, <[u8]>::len);
    let checkpoint = |work: &Work| -> TestResult<ScopeCheckpoint<'_>> {
        Ok(ScopeCheckpoint {
            sweep: sweep.as_str().as_bytes(),
            identity: ScopeIdentity::new(
                work.identity.clone(),
                work.bindings.to_vec(),
                work.context.clone(),
            )?,
            generation: 0,
            prefix_complete: work.token.is_none(),
            token: work.token.map(<[u8]>::to_vec),
            claimed_at_ms: None,
            until_ms: None,
            history: Vec::new(),
            outcome: None,
        })
    };
    let first_checkpoint = checkpoint(first)?;
    let duplicate_checkpoint = checkpoint(duplicate)?;
    assert!(matches!(
        QueueState::restore_checked(
            sweep.as_str().as_bytes(),
            QueueLimits::new(1, 0, QUEUE_BYTES),
            RestoreManifest {
                scopes: &scopes,
                history_len: 0,
                logical_bytes,
                digest: [0; 32],
            },
            [first_checkpoint, duplicate_checkpoint],
        ),
        Err(SweepError::DuplicateScope)
    ));
    Ok(())
}

fn canonical_scope(scope: &ScopeKey) -> TestResult<Vec<u8>> {
    let mut bytes = Vec::new();
    for field in [
        scope.account().as_str(),
        scope.region().as_str(),
        scope.service().as_str(),
        scope.operation().as_str(),
    ] {
        put_scope_text(&mut bytes, field)?;
    }
    match scope.parent() {
        Some(parent) => {
            bytes.push(1);
            for field in [
                parent.account.as_str(),
                parent.region.as_str(),
                parent.kind.as_str(),
                parent.id.as_str(),
            ] {
                put_scope_text(&mut bytes, field)?;
            }
        }
        None => bytes.push(0),
    }
    let context = scope.context();
    if scope.branch().is_some() || context.is_some() {
        bytes.push(1);
        put_scope_text(&mut bytes, scope.branch().unwrap_or_default())?;
        match context {
            Some(present_context) => {
                bytes.push(1);
                bytes.extend_from_slice(present_context.as_bytes());
            }
            None => bytes.push(0),
        }
    }
    Ok(bytes)
}

fn put_scope_text(bytes: &mut Vec<u8>, text: &str) -> TestResult {
    bytes.extend_from_slice(&u32::try_from(text.len())?.to_be_bytes());
    bytes.extend_from_slice(text.as_bytes());
    Ok(())
}
async fn claim_one(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    sweep: &SweepId,
    work: &Work,
    now: i64,
) -> TestResult<WorkLease> {
    let [lease]: [WorkLease; 1] = store
        .claim_batch(sweep, now, LEASE_MS, 4)
        .await?
        .try_into()
        .map_err(|_| "expected exactly one claimable scope")?;
    assert_eq!(
        claim(queue, &work.identity, now, LEASE_MS)?,
        Some(Claim {
            generation: lease.generation(),
            until_ms: now.checked_add(LEASE_MS).ok_or("deadline overflow")?,
        })
    );
    work.assert_lease(queue, &lease)?;
    Ok(lease)
}

async fn first_page(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    initial: WorkLease,
    root: &Work,
    child: &Work,
) -> TestResult<WorkLease> {
    let old = initial.clone();
    let page = continuation(
        initial,
        999,
        b"root-next",
        FIRST_DIGEST,
        Some(observation(
            root.scope.account(),
            "AWS::Example::Kind1",
            "accepted-page",
        )?),
        Some(child.spec(old.sweep())?),
    );
    let admitted = store.admit_page(&page)?;
    let expected = commit_charged_page(
        queue,
        root.identity.as_slice(),
        pure_page(root, &page, Some(1_000)),
        vec![child.seed()?],
        admitted,
    )?;
    let (result, kept) = store.commit_page_keeping(page, 1_000).await?;
    assert_eq!(expected.held_until_ms, Some(6_001));
    assert!(!expected.repeated);
    assert_receipt(&expected, result, Some(1));
    let resolved_kept = kept.ok_or("accepted page did not return its successor")?;
    root.assert_lease(queue, &resolved_kept)?;
    assert_eq!(resolved_kept.generation(), old.generation());
    assert_eq!(resolved_kept.token(), Some(b"root-next".as_slice()));
    assert_stale(store, queue, root, terminal(old, 1_101)).await?;
    assert_eq!(
        store.sweep_summary(resolved_kept.sweep()).await?,
        summary(0, 0, 2)
    );
    Ok(resolved_kept)
}

async fn empty_page(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    kept: WorkLease,
    root: &Work,
) -> TestResult<WorkLease> {
    let sweep = kept.sweep().clone();
    assert_eq!(
        claim(queue, root.identity.as_slice(), 6_000, LEASE_MS)?,
        None
    );
    assert!(store.claim(&sweep, 6_000, LEASE_MS).await?.is_none());
    let expired = continuation(kept.clone(), 6_001, b"", SECOND_DIGEST, None, None);
    assert_stale(store, queue, root, expired).await?;
    let page = continuation(kept, 6_000, b"", SECOND_DIGEST, None, None);
    let expected = commit(
        queue,
        root.identity.as_slice(),
        pure_page(root, &page, None),
    )?;
    assert_eq!(
        expected,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    assert_receipt(&expected, store.commit_page(page).await?, Some(1));
    let successor = claim_one(store, queue, &sweep, root, 6_000).await?;
    assert_eq!(successor.generation(), 2);
    assert_eq!(successor.token(), Some(b"".as_slice()));
    Ok(successor)
}

async fn repeat_page(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    lease: WorkLease,
    root: &Work,
    child: &Work,
) -> TestResult {
    let replay = terminal(lease.clone(), 6_002);
    let page = continuation(lease, 6_001, b"ignored", FIRST_DIGEST, None, None);
    let mut wrong_scope = pure_page(root, &page, Some(LEASE_MS));
    wrong_scope.lease.scope = child.identity.as_slice();
    assert_eq!(
        commit(queue, root.identity.as_slice(), wrong_scope),
        Err(SweepError::Stale)
    );
    let expected = commit(
        queue,
        root.identity.as_slice(),
        pure_page(root, &page, Some(LEASE_MS)),
    )?;
    assert_eq!(
        expected,
        Committed {
            repeated: true,
            held_until_ms: None,
        }
    );
    let (actual, kept) = store.commit_page_keeping(page, LEASE_MS).await?;
    assert_receipt(&expected, actual, None);
    assert!(kept.is_none());
    assert_settled(
        queue,
        root,
        Outcome::Partial,
        None,
        &[FIRST_DIGEST, SECOND_DIGEST],
    )?;
    assert_stale(store, queue, root, replay).await
}

async fn settle_child(
    store: MemorySweep,
    mut queue: QueueState<'_>,
    lease: WorkLease,
    root: &Work,
    child: &Work,
) -> TestResult {
    let sweep = lease.sweep().clone();
    let replay = terminal(lease.clone(), 6_101);
    let wrong_cursor = lease.provisional_continuation(b"uncommitted".to_vec());
    assert_eq!(
        settle_partial(
            &mut queue,
            child.identity.as_slice(),
            child.fence(&wrong_cursor),
            6_099
        ),
        Err(SweepError::Stale)
    );
    assert!(matches!(
        store
            .finish_scope(wrong_cursor, ScopeOutcome::Partial, 6_099, None)
            .await,
        Err(StoreError::StaleLease)
    ));
    settle_partial(
        &mut queue,
        child.identity.as_slice(),
        child.fence(&lease),
        6_100,
    )?;
    assert_eq!(
        store
            .finish_scope(lease, ScopeOutcome::Partial, 6_100, None)
            .await?,
        ChangeStats::default()
    );
    assert_settled(&queue, child, Outcome::Partial, child.token, &[])?;
    let mut resolved_queue = restore_partial_pair(queue, root, child)?;
    assert_settled(
        &resolved_queue,
        root,
        Outcome::Partial,
        None,
        &[FIRST_DIGEST, SECOND_DIGEST],
    )?;
    assert_settled(&resolved_queue, child, Outcome::Partial, child.token, &[])?;
    assert_stale(&store, &mut resolved_queue, child, replay).await?;
    assert_drained(
        &store,
        &mut resolved_queue,
        &sweep,
        [root, child],
        summary(0, 2, 0),
    )
    .await?;
    let trace = store.freeze()?;
    assert_eq!(trace.summary(), summary(0, 2, 0));
    let WorkCommit::Finish(finish) = assert_prefix(&trace, root, child)? else {
        return Err("expected explicit partial settlement after the accepted pages".into());
    };
    assert_eq!(finish.lease.scope(), &child.scope);
    assert_eq!(finish.lease.bindings(), child.bindings);
    assert_eq!(finish.lease.context(), child.context.as_slice());
    assert_eq!(finish.lease.token(), child.token);
    assert_eq!(finish.lease.generation(), 1);
    assert_eq!(finish.outcome, ScopeOutcome::Partial);
    Ok(())
}

fn restore_partial_pair<'a>(
    queue: QueueState<'a>,
    root: &Work,
    child: &Work,
) -> TestResult<QueueState<'a>> {
    let scopes = BTreeSet::from([root.identity.as_slice(), child.identity.as_slice()]);
    let logical_bytes = [
        root.identity.as_slice().len(),
        root.bindings.len(),
        root.context.len(),
        child.identity.as_slice().len(),
        child.bindings.len(),
        child.context.len(),
        child.token.map_or(0, <[u8]>::len),
        FIRST_DIGEST.len(),
        SECOND_DIGEST.len(),
    ]
    .into_iter()
    .sum();
    let digest = queue.checkpoint_digest();
    Ok(QueueState::restore_with_catalog(
        queue.sweep(),
        QueueLimits::new(QUEUE_SCOPES, QUEUE_TOKENS, QUEUE_BYTES),
        queue.catalog_digest().copied(),
        RestoreManifest {
            scopes: &scopes,
            history_len: 2,
            logical_bytes,
            digest,
        },
        queue.into_scopes(),
    )?)
}

async fn complete_child(
    store: MemorySweep,
    queue: &mut QueueState<'_>,
    lease: WorkLease,
    root: &Work,
    child: &Work,
) -> TestResult {
    let sweep = lease.sweep().clone();
    let page = terminal(lease, 6_100);
    let expected = commit(
        queue,
        child.identity.as_slice(),
        pure_page(child, &page, Some(LEASE_MS)),
    )?;
    assert_eq!(
        expected,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    let (actual, kept) = store.commit_page_keeping(page, LEASE_MS).await?;
    assert_receipt(&expected, actual, None);
    assert!(kept.is_none());
    assert_settled(queue, child, Outcome::Complete, None, &[])?;
    assert_drained(&store, queue, &sweep, [root, child], summary(1, 1, 0)).await?;
    let trace = store.freeze()?;
    assert_eq!(trace.summary(), summary(1, 1, 0));
    let WorkCommit::Page(last) = assert_prefix(&trace, root, child)? else {
        return Err("expected the terminal child page after the accepted pages".into());
    };
    assert_eq!(last.page.lease.scope(), &child.scope);
    assert_eq!(last.page.lease.token(), child.token);
    assert!(last.page.done);
    Ok(())
}

fn assert_prefix<'a>(
    trace: &'a MemoryTrace,
    root: &Work,
    child: &Work,
) -> TestResult<&'a WorkCommit> {
    let [
        WorkCommit::Page(first),
        WorkCommit::Page(empty),
        WorkCommit::Page(repeat),
        last,
    ] = trace.work()
    else {
        return Err("expected three accepted root pages and one child settlement".into());
    };
    assert_eq!(
        [first, empty, repeat].map(|item| (
            item.page.lease.scope(),
            item.page.lease.generation(),
            item.page.lease.token(),
        )),
        [
            (&root.scope, 1, root.token),
            (&root.scope, 1, Some(b"root-next".as_slice())),
            (&root.scope, 2, Some(b"".as_slice())),
        ]
    );
    let ([accepted], [seeded]) = (
        first.page.observations.as_slice(),
        first.page.children.as_slice(),
    ) else {
        return Err("expected the first page's observation and child seed".into());
    };
    assert_eq!(accepted.key().id.as_str(), "accepted-page");
    assert_eq!(seeded.scope(), &child.scope);
    assert_eq!(seeded.bindings(), child.bindings);
    assert!(empty.page.observations.is_empty());
    assert_eq!(empty.page.next_token.as_deref(), Some(b"".as_slice()));
    assert_eq!(repeat.page.continuation_digest, Some(FIRST_DIGEST));
    Ok(last)
}

async fn reject_child(
    store: MemorySweep,
    queue: &mut QueueState<'_>,
    lease: WorkLease,
    child: &Work,
) -> TestResult {
    let sweep = lease.sweep().clone();
    let account = child.scope.account();
    let rejected_scope = scope(account, "ListThings2")?;
    let rejected = Work {
        identity: canonical_scope(&rejected_scope)?,
        scope: rejected_scope,
        token: None,
        bindings: &[0xa0],
        context: Vec::new(),
    };
    let page = continuation(
        lease,
        6_100,
        b"child-next",
        FIRST_DIGEST,
        Some(observation(
            account,
            "AWS::Example::Kind0",
            "rejected-page",
        )?),
        Some(rejected.spec(&sweep)?),
    );
    let bytes = queue.logical_bytes();
    assert_eq!(
        commit_with_children(
            queue,
            child.identity.as_slice(),
            pure_page(child, &page, None),
            vec![rejected.seed()?],
        ),
        Err(SweepError::HistoryLimit)
    );
    child.assert_lease(queue, &page.lease)?;
    let state = child.state(queue)?;
    assert_eq!(state.until_ms(), Some(6_200));
    assert_eq!(state.outcome(), None);
    assert!(state.history().is_empty());
    assert_eq!(queue.history_len(), QUEUE_TOKENS);
    assert_eq!(queue.logical_bytes(), bytes);
    assert!(queue.scope(&rejected.identity).is_none());
    assert!(matches!(
        store.commit_page(page).await,
        Err(StoreError::Invalid(
            "memory queue token history limit exceeded"
        ))
    ));
    assert!(matches!(
        store.sweep_summary(&sweep).await,
        Err(StoreError::Invalid("memory sweep stage was discarded"))
    ));
    assert_eq!(
        claim(queue, child.identity.as_slice(), 6_199, LEASE_MS)?,
        None
    );
    assert!(
        store
            .claim_batch(&sweep, 6_199, LEASE_MS, 4)
            .await?
            .is_empty()
    );
    let retry = claim_one(&store, queue, &sweep, child, 6_200).await?;
    assert_eq!(retry.generation(), 2);
    assert_eq!(retry.token(), child.token);
    assert!(matches!(
        store.freeze(),
        Err(StoreError::Invalid("memory sweep stage was discarded"))
    ));
    Ok(())
}

async fn assert_drained(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    sweep: &SweepId,
    work: [&Work; 2],
    expected: SweepSummary,
) -> TestResult {
    for scope in work {
        assert_eq!(claim(queue, &scope.identity, 12_000, LEASE_MS)?, None);
    }
    assert!(
        store
            .claim_batch(sweep, 12_000, LEASE_MS, 4)
            .await?
            .is_empty()
    );
    assert_eq!(store.sweep_summary(sweep).await?, expected);
    Ok(())
}

fn summary(complete_scopes: u64, partial_scopes: u64, work_pending: u64) -> SweepSummary {
    SweepSummary {
        complete_scopes,
        partial_scopes,
        resources_observed: 1,
        work_pending,
        ..SweepSummary::default()
    }
}

fn assert_receipt(pure: &Committed, real: CommitResult, next_generation: Option<i64>) {
    assert_eq!(
        real,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation,
            repeated_token: pure.repeated,
        }
    );
}

fn assert_settled(
    queue: &QueueState<'_>,
    work: &Work,
    outcome: Outcome,
    cursor: Option<&[u8]>,
    history: &[[u8; 32]],
) -> TestResult {
    let state = work.state(queue)?;
    assert_eq!(state.outcome(), Some(outcome));
    assert_eq!(state.until_ms(), None);
    assert_eq!(state.token(), cursor);
    assert_eq!(state.history(), history);
    Ok(())
}

async fn assert_stale(
    store: &MemorySweep,
    queue: &mut QueueState<'_>,
    work: &Work,
    page: PageCommit,
) -> TestResult {
    store.admit_page(&page)?;
    assert_eq!(
        commit(queue, &work.identity, pure_page(work, &page, None)),
        Err(SweepError::Stale)
    );
    assert!(matches!(
        store.commit_page(page).await,
        Err(StoreError::StaleLease)
    ));
    Ok(())
}

fn pure_page<'a>(work: &'a Work, page: &'a PageCommit, keep_ms: Option<i64>) -> Page<'a> {
    Page {
        lease: work.fence(&page.lease),
        observed_at_ms: page.observed_at_ms,
        next_token: page.next_token.clone(),
        continuation_digest: page.continuation_digest,
        done: page.done,
        keep_ms,
    }
}

fn terminal(lease: WorkLease, observed_at_ms: i64) -> PageCommit {
    PageCommit {
        lease,
        observations: Vec::new(),
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        next_token: None,
        continuation_digest: None,
        children: Vec::new(),
        done: true,
        observed_at_ms,
    }
}
