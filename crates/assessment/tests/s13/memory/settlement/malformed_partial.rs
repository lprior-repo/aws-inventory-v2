use inventory_assessment::snapshot::s13::{
    Committed, LeaseIdentity, Outcome, Page, QueueState, ScopeIdentity, SweepError, claim, commit,
};
use inventory_core::inventory::page_charge::PageChargeError;
use inventory_core::inventory::{AccountId, ScopeOutcome};
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::{
    ChangeStats, CommitResult, InventoryStore, MemorySweep, MemorySweepLimits, StageLimits,
    StoreError, SweepId, SweepSummary, WorkCommit, WorkSpec,
};
use std::{error::Error, num::NonZeroUsize};
use tokio_util::sync::CancellationToken;

fn missing_partial_sweep_cursor() -> Result<Vec<u8>, Box<dyn Error>> {
    use inventory_core::record::{FieldId, Key, Record, Value};
    use std::collections::BTreeMap;

    let current = Record::from_bytes(vec![0xa0])?;
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(65_530)?), Value::Int(2)),
        (
            Key::Field(FieldId::new(65_532)?),
            Value::Bytes(current.into_bytes()),
        ),
    ])))?
    .into_bytes())
}

#[tokio::test]
async fn memory_sweep_keeps_shape_and_partial_fence_error_precedence() -> Result<(), Box<dyn Error>>
{
    let (registry, _) = super::super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-malformed-partial-order".to_owned())?;
    let queue_scopes = NonZeroUsize::new(super::QUEUE_SCOPES).ok_or("zero queue scope limit")?;
    let queue_bytes = NonZeroUsize::new(super::QUEUE_BYTES).ok_or("zero queue byte limit")?;
    let store = MemorySweep::new(
        account.clone(),
        registry,
        MemorySweepLimits {
            queue_scopes,
            queue_tokens: NonZeroUsize::new(1).ok_or("zero queue token limit")?,
            queue_bytes,
            stage: StageLimits {
                items: NonZeroUsize::new(4).ok_or("zero stage item limit")?,
                payload_bytes: queue_bytes,
            },
            seed_items: queue_scopes,
            seed_bytes: queue_bytes,
        },
        CancellationToken::new(),
    );
    let root_scope = super::super::scope(&account, "ListThings1")?;
    let root = WorkSpec::new(sweep.clone(), root_scope.clone(), None, Vec::new())?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root]).await?;
    let initial = store
        .claim(&sweep, 1_000, 5_000)
        .await?
        .ok_or("seeded root was not claimable")?;
    let cursor = super::partial_sweep_cursor()?;
    let (accepted, retained) = store
        .commit_page_keeping(
            super::super::continuation(
                initial,
                1_100,
                &cursor,
                super::super::FIRST_DIGEST,
                Some(super::super::observation(
                    &account,
                    "AWS::Example::Kind1",
                    "accepted-partial-page",
                )?),
                None,
            ),
            5_000,
        )
        .await?;
    assert_eq!(
        accepted,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(1),
            repeated_token: false,
        }
    );
    let resolved_retained = retained.ok_or("accepted page did not retain its partial cursor")?;
    let accepted_summary = SweepSummary {
        resources_observed: 1,
        work_pending: 1,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    let rejected_child = WorkSpec::new(
        sweep.clone(),
        super::super::scope(&account, "ListThings0")?,
        None,
        Vec::new(),
    )?;
    let mut malformed = super::super::continuation(
        resolved_retained.clone(),
        1_200,
        b"malformed-next",
        super::SECOND_DIGEST,
        Some(super::super::observation(
            &account,
            "AWS::Example::Kind1",
            "rejected-malformed-page",
        )?),
        Some(rejected_child),
    );
    malformed.continuation_digest = None;
    assert!(matches!(
        store.commit_page(malformed).await,
        Err(StoreError::PageAdmission(PageAdmissionError::Charge(
            PageChargeError::Continuation
        )))
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    let retry_child = WorkSpec::new(
        sweep.clone(),
        super::super::scope(&account, "ListThings0")?,
        None,
        Vec::new(),
    )?;
    assert!(matches!(
        store
            .commit_page(super::super::continuation(
                resolved_retained.clone(),
                1_300,
                b"valid-retry-next",
                super::SECOND_DIGEST,
                Some(super::super::observation(
                    &account,
                    "AWS::Example::Kind1",
                    "rejected-partial-page-progress",
                )?),
                Some(retry_child),
            ))
            .await,
        Err(StoreError::StaleLease)
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    assert!(matches!(
        store
            .commit_page(super::super::continuation(
                resolved_retained.clone(),
                1_350,
                b"repeated-digest-next",
                super::super::FIRST_DIGEST,
                Some(super::super::observation(
                    &account,
                    "AWS::Example::Kind1",
                    "rejected-repeated-partial-page",
                )?),
                None,
            ))
            .await,
        Err(StoreError::StaleLease)
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, accepted_summary);

    assert_eq!(
        store
            .finish_scope(resolved_retained, ScopeOutcome::Partial, 1_400, None)
            .await?,
        ChangeStats::default()
    );
    let expected_summary = SweepSummary {
        partial_scopes: 1,
        resources_observed: 1,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(&sweep).await?, expected_summary);
    let trace = store.freeze()?;
    assert_eq!(trace.summary(), expected_summary);
    assert_eq!(trace.seeds().len(), 1);
    let [root_seed] = trace.seeds()[0].work() else {
        return Err("rejected page admitted unexpected seed work".into());
    };
    assert_eq!(root_seed.scope(), &root_scope);
    let [WorkCommit::Page(page_accepted), WorkCommit::Finish(settled)] = trace.work() else {
        return Err("rejected pages changed the staged trace or admitted a child".into());
    };
    assert_eq!(page_accepted.page.observations.len(), 1);
    assert_eq!(
        page_accepted.page.observations[0].key().id.as_str(),
        "accepted-partial-page"
    );
    assert_eq!(
        page_accepted.page.next_token.as_deref(),
        Some(cursor.as_slice())
    );
    assert_eq!(
        page_accepted.page.continuation_digest,
        Some(super::super::FIRST_DIGEST)
    );
    assert!(!page_accepted.page.done);
    assert_eq!(settled.lease.scope(), &root_scope);
    assert_eq!(settled.lease.token(), Some(cursor.as_slice()));
    assert_eq!(settled.outcome, ScopeOutcome::Partial);
    Ok(())
}

#[test]
fn pure_queue_rejects_completion_from_wrapped_cursor_missing_partial_marker()
-> Result<(), Box<dyn Error>> {
    use inventory_assessment::snapshot::s13::{settle_complete, settle_partial};

    const SWEEP: &[u8] = b"s13-wrapped-cursor-missing-partial";
    const SCOPE: &[u8] = b"scope";
    let cursor = missing_partial_sweep_cursor()?;
    let mut queue = QueueState::new(SWEEP, 1, 1)?;
    queue.seed_scope(ScopeIdentity::new(
        SCOPE.to_vec(),
        b"bindings".to_vec(),
        b"context".to_vec(),
    )?)?;
    let first = claim(&mut queue, SCOPE, 1, 5)?.ok_or("scope was not claimable")?;
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            Page {
                lease: LeaseIdentity {
                    sweep: SWEEP,
                    scope: SCOPE,
                    bindings: b"bindings",
                    context: b"context",
                    generation: first.generation,
                    token: None,
                },
                observed_at_ms: 2,
                next_token: Some(cursor.clone()),
                continuation_digest: Some(super::FIRST_DIGEST),
                done: false,
                keep_ms: Some(2),
            },
        ),
        Ok(Committed {
            repeated: false,
            held_until_ms: Some(7),
        })
    );
    let claimed = claim(&mut queue, SCOPE, 7, 5)?.ok_or("cursor was not claimable")?;
    let lease = || LeaseIdentity {
        sweep: SWEEP,
        scope: SCOPE,
        bindings: b"bindings",
        context: b"context",
        generation: claimed.generation,
        token: Some(&cursor),
    };
    let state_before = {
        let state = queue.scope(SCOPE).ok_or("scope disappeared")?;
        (
            state.generation(),
            state.token().map(<[u8]>::to_vec),
            state.claimed_at_ms(),
            state.until_ms(),
            state.history().to_vec(),
            state.outcome(),
        )
    };
    let checkpoint_before = queue.checkpoint_digest();
    assert_eq!(
        settle_complete(&mut queue, SCOPE, lease(), 2),
        Err(SweepError::Stale)
    );
    let state_after_refusal = {
        let state = queue.scope(SCOPE).ok_or("scope disappeared")?;
        (
            state.generation(),
            state.token().map(<[u8]>::to_vec),
            state.claimed_at_ms(),
            state.until_ms(),
            state.history().to_vec(),
            state.outcome(),
        )
    };
    assert_eq!(state_after_refusal, state_before);
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);

    settle_partial(&mut queue, SCOPE, lease(), 2)?;
    let settled = queue.scope(SCOPE).ok_or("scope disappeared")?;
    assert_eq!(settled.outcome(), Some(Outcome::Partial));
    assert_eq!(settled.token(), Some(cursor.as_slice()));
    assert_eq!(settled.claimed_at_ms(), None);
    assert_eq!(settled.until_ms(), None);
    Ok(())
}

#[test]
fn pure_queue_allows_completion_from_raw_unwrapped_cursor() -> Result<(), Box<dyn Error>> {
    const SWEEP: &[u8] = b"s13-raw-cursor-completion";
    const SCOPE: &[u8] = b"scope";
    for raw in [b"raw-unwrapped-cursor".as_slice(), &[0xa0], &[0xa1, 1, 2]] {
        complete_raw(raw, SWEEP, SCOPE)?;
    }
    Ok(())
}

fn complete_raw(raw: &[u8], sweep: &[u8], scope: &[u8]) -> Result<(), Box<dyn Error>> {
    use inventory_assessment::snapshot::s13::settle_complete;
    let mut queue = QueueState::new(sweep, 1, 0)?;
    queue.seed_with_token(
        ScopeIdentity::new(scope.to_vec(), b"bindings".to_vec(), b"context".to_vec())?,
        Some(raw.to_vec()),
    )?;
    let claimed = claim(&mut queue, scope, 1, 5)?.ok_or("scope was not claimable")?;
    settle_complete(
        &mut queue,
        scope,
        LeaseIdentity {
            sweep,
            scope,
            bindings: b"bindings",
            context: b"context",
            generation: claimed.generation,
            token: Some(raw),
        },
        2,
    )?;
    assert_eq!(
        queue.scope(scope).ok_or("scope disappeared")?.outcome(),
        Some(Outcome::Complete)
    );
    Ok(())
}

#[tokio::test]
async fn memory_sweep_rejects_completion_from_wrapped_cursor_missing_partial_marker()
-> Result<(), Box<dyn Error>> {
    let (registry, _) = super::super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-wrapped-cursor-missing-partial".to_owned())?;
    let queue_scopes = NonZeroUsize::new(super::QUEUE_SCOPES).ok_or("zero queue scope limit")?;
    let queue_bytes = NonZeroUsize::new(super::QUEUE_BYTES).ok_or("zero queue byte limit")?;
    let cursor = missing_partial_sweep_cursor()?;
    let store = MemorySweep::new(
        account.clone(),
        registry,
        MemorySweepLimits {
            queue_scopes,
            queue_tokens: NonZeroUsize::new(1).ok_or("zero queue token limit")?,
            queue_bytes,
            stage: StageLimits {
                items: NonZeroUsize::new(4).ok_or("zero stage item limit")?,
                payload_bytes: queue_bytes,
            },
            seed_items: queue_scopes,
            seed_bytes: queue_bytes,
        },
        CancellationToken::new(),
    );
    let scope = super::super::scope(&account, "ListThings1")?;
    let root = WorkSpec::new(sweep.clone(), scope.clone(), None, Vec::new())?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root]).await?;
    let initial = store
        .claim(&sweep, 1_000, 5_000)
        .await?
        .ok_or("seeded root was not claimable")?;
    let (accepted, retained) = store
        .commit_page_keeping(
            super::super::continuation(
                initial,
                1_100,
                &cursor,
                super::super::FIRST_DIGEST,
                None,
                None,
            ),
            5_000,
        )
        .await?;
    assert_eq!(
        accepted,
        CommitResult {
            stats: ChangeStats::default(),
            next_generation: Some(1),
            repeated_token: false,
        }
    );
    let lease = retained.ok_or("accepted wrapped cursor was not retained")?;
    let before = SweepSummary {
        work_pending: 1,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(&sweep).await?, before);
    assert!(matches!(
        store
            .finish_scope(lease.clone(), ScopeOutcome::Complete, 1_200, None)
            .await,
        Err(StoreError::StaleLease)
    ));
    assert_eq!(store.sweep_summary(&sweep).await?, before);
    assert_eq!(
        store
            .finish_scope(lease, ScopeOutcome::Partial, 1_300, None)
            .await?,
        ChangeStats::default()
    );
    let expected = SweepSummary {
        partial_scopes: 1,
        ..SweepSummary::default()
    };
    assert_eq!(store.sweep_summary(&sweep).await?, expected);
    let trace = store.freeze()?;
    assert_eq!(trace.summary(), expected);
    let [WorkCommit::Page(page_accepted), WorkCommit::Finish(finish)] = trace.work() else {
        return Err("refused completion changed the accepted page trace".into());
    };
    assert_eq!(
        page_accepted.page.next_token.as_deref(),
        Some(cursor.as_slice())
    );
    assert_eq!(
        page_accepted.page.continuation_digest,
        Some(super::super::FIRST_DIGEST)
    );
    assert!(!page_accepted.page.done);
    assert_eq!(finish.lease.scope(), &scope);
    assert_eq!(finish.lease.token(), Some(cursor.as_slice()));
    assert_eq!(finish.outcome, ScopeOutcome::Partial);
    Ok(())
}

#[tokio::test]
async fn memory_sweep_allows_completion_from_raw_unwrapped_cursor() -> Result<(), Box<dyn Error>> {
    let (registry, _) = super::super::super::postgres_support::registry(3, None)?;
    let account = AccountId::parse("123456789012")?;
    let sweep = SweepId::new("s13-memory-raw-cursor-completion".to_owned())?;
    let queue_scopes = NonZeroUsize::new(super::QUEUE_SCOPES).ok_or("zero queue scope limit")?;
    let queue_bytes = NonZeroUsize::new(super::QUEUE_BYTES).ok_or("zero queue byte limit")?;
    let store = MemorySweep::new(
        account.clone(),
        registry,
        MemorySweepLimits {
            queue_scopes,
            queue_tokens: NonZeroUsize::new(1).ok_or("zero queue token limit")?,
            queue_bytes,
            stage: StageLimits {
                items: NonZeroUsize::new(4).ok_or("zero stage item limit")?,
                payload_bytes: queue_bytes,
            },
            seed_items: queue_scopes,
            seed_bytes: queue_bytes,
        },
        CancellationToken::new(),
    );
    let scope = super::super::scope(&account, "ListThings1")?;
    let raw = b"raw-unwrapped-cursor".to_vec();
    let root = WorkSpec::new(sweep.clone(), scope, Some(raw.clone()), Vec::new())?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store.seed_works(&[root]).await?;
    let lease = store
        .claim(&sweep, 1_000, 5_000)
        .await?
        .ok_or("raw cursor scope was not claimable")?;
    assert_eq!(lease.token(), Some(raw.as_slice()));
    assert_eq!(
        store
            .finish_scope(lease, ScopeOutcome::Complete, 1_100, None)
            .await?,
        ChangeStats::default()
    );
    assert_eq!(
        store.sweep_summary(&sweep).await?,
        SweepSummary {
            complete_scopes: 1,
            ..SweepSummary::default()
        }
    );
    Ok(())
}

#[test]
fn pure_queue_checks_outgoing_shape_before_missing_scope_lookup() -> Result<(), Box<dyn Error>> {
    const SWEEP: &[u8] = b"s13-missing-scope-shape";
    const SCOPE: &[u8] = b"missing-scope";
    let mut queue = QueueState::new(SWEEP, 1, 1)?;
    let before = queue.checkpoint_digest();
    let malformed = Page {
        lease: LeaseIdentity {
            sweep: SWEEP,
            scope: SCOPE,
            bindings: b"bindings",
            context: b"context",
            generation: 1,
            token: None,
        },
        observed_at_ms: 1,
        next_token: None,
        continuation_digest: None,
        done: false,
        keep_ms: None,
    };
    assert_eq!(commit(&mut queue, SCOPE, malformed), Err(SweepError::Shape));
    assert_eq!(queue.checkpoint_digest(), before);

    let valid = Page {
        lease: LeaseIdentity {
            sweep: SWEEP,
            scope: SCOPE,
            bindings: b"bindings",
            context: b"context",
            generation: 1,
            token: None,
        },
        observed_at_ms: 1,
        next_token: Some(b"next".to_vec()),
        continuation_digest: Some(super::FIRST_DIGEST),
        done: false,
        keep_ms: None,
    };
    assert_eq!(commit(&mut queue, SCOPE, valid), Err(SweepError::Stale));
    assert_eq!(queue.checkpoint_digest(), before);
    assert_eq!(queue.history_len(), 0);

    let mut flagged = QueueState::new(SWEEP, 1, 1)?;
    flagged.seed_scope(ScopeIdentity::new(
        SCOPE.to_vec(),
        b"bindings".to_vec(),
        b"context".to_vec(),
    )?)?;
    let claimed = claim(&mut flagged, SCOPE, 1, 5)?.ok_or("scope was not claimable")?;
    let cursor = super::partial_sweep_cursor()?;
    assert_eq!(
        commit(
            &mut flagged,
            SCOPE,
            Page {
                lease: LeaseIdentity {
                    sweep: SWEEP,
                    scope: SCOPE,
                    bindings: b"bindings",
                    context: b"context",
                    generation: claimed.generation,
                    token: None,
                },
                observed_at_ms: 2,
                next_token: Some(cursor.clone()),
                continuation_digest: Some(super::super::FIRST_DIGEST),
                done: false,
                keep_ms: Some(2),
            },
        ),
        Ok(Committed {
            repeated: false,
            held_until_ms: Some(7),
        })
    );
    let next_before = flagged.checkpoint_digest();
    let retained_lease = || LeaseIdentity {
        sweep: SWEEP,
        scope: SCOPE,
        bindings: b"bindings",
        context: b"context",
        generation: claimed.generation,
        token: Some(&cursor),
    };
    assert_eq!(
        commit(
            &mut flagged,
            SCOPE,
            Page {
                lease: retained_lease(),
                observed_at_ms: 3,
                next_token: None,
                continuation_digest: None,
                done: false,
                keep_ms: None,
            },
        ),
        Err(SweepError::Shape)
    );
    assert_eq!(flagged.checkpoint_digest(), next_before);
    assert_eq!(flagged.history_len(), 1);
    assert_eq!(
        commit(
            &mut flagged,
            SCOPE,
            Page {
                lease: retained_lease(),
                observed_at_ms: 3,
                next_token: Some(b"valid-retry-next".to_vec()),
                continuation_digest: Some(super::SECOND_DIGEST),
                done: false,
                keep_ms: None,
            },
        ),
        Err(SweepError::Stale)
    );
    assert_eq!(flagged.checkpoint_digest(), next_before);
    assert_eq!(flagged.history_len(), 1);
    Ok(())
}

#[test]
fn digest_history_orderings_replay_at_capacity_without_losing_raw_token()
-> Result<(), Box<dyn Error>> {
    assert_digest_history_order(b"s13-digest-ascending", [[1; 32], [2; 32], [3; 32]])?;
    assert_digest_history_order(b"s13-digest-descending", [[3; 32], [2; 32], [1; 32]])
}

#[test]
fn malformed_cursor_precedes_full_history_and_allows_partial_settlement()
-> Result<(), Box<dyn Error>> {
    const SWEEP: &[u8] = b"s13-malformed-cursor-at-capacity";
    const SCOPE: &[u8] = b"digest-order-scope";
    const HISTORY_CAPACITY: usize = 3;
    let malformed_token = b"\xa0malformed-cursor-at-capacity";
    let (mut queue, claim_at_ms) =
        seed_digest_history(SWEEP, [[1; 32], [2; 32], [3; 32]], malformed_token)?;
    let grant = claim(&mut queue, SCOPE, claim_at_ms, 10)?
        .ok_or("malformed full-history continuation was not claimable")?;
    let lease = || LeaseIdentity {
        sweep: SWEEP,
        scope: SCOPE,
        bindings: b"bindings",
        context: b"context",
        generation: grant.generation,
        token: Some(malformed_token),
    };
    let checkpoint_before = queue.checkpoint_digest();
    let bytes_before = queue.logical_bytes();
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            Page {
                lease: lease(),
                observed_at_ms: claim_at_ms + 1,
                next_token: Some(b"denied-malformed-successor".to_vec()),
                continuation_digest: Some([4; 32]),
                done: false,
                keep_ms: Some(2),
            },
        ),
        Err(SweepError::Stale)
    );
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);
    assert_eq!(queue.logical_bytes(), bytes_before);
    assert_eq!(queue.history_len(), HISTORY_CAPACITY);
    let state = queue.scope(SCOPE).ok_or("digest scope disappeared")?;
    assert_eq!(state.generation(), grant.generation);
    assert_eq!(state.token(), Some(malformed_token.as_slice()));
    assert_eq!(state.history(), &[[1; 32], [2; 32], [3; 32]]);
    assert_eq!(state.claimed_at_ms(), Some(claim_at_ms));
    assert_eq!(state.until_ms(), Some(claim_at_ms + 10));
    assert_eq!(state.outcome(), None);

    inventory_assessment::snapshot::s13::settle_partial(
        &mut queue,
        SCOPE,
        lease(),
        claim_at_ms + 2,
    )?;
    let resolved_state = queue.scope(SCOPE).ok_or("digest scope disappeared")?;
    assert_eq!(resolved_state.token(), Some(malformed_token.as_slice()));
    assert_eq!(resolved_state.history(), &[[1; 32], [2; 32], [3; 32]]);
    assert_eq!(resolved_state.claimed_at_ms(), None);
    assert_eq!(resolved_state.until_ms(), None);
    assert_eq!(resolved_state.outcome(), Some(Outcome::Partial));
    Ok(())
}

fn assert_digest_history_order(sweep: &[u8], digests: [[u8; 32]; 3]) -> Result<(), Box<dyn Error>> {
    const SCOPE: &[u8] = b"digest-order-scope";
    const RAW_TOKEN: &[u8] = b"opaque-raw-token-at-capacity";
    let (mut queue, claim_at_ms) = seed_digest_history(sweep, digests, RAW_TOKEN)?;

    let grant = claim(&mut queue, SCOPE, claim_at_ms, 10)?
        .ok_or("full-history continuation was not claimable")?;
    assert_capacity_refusal(
        &mut queue,
        sweep,
        grant.generation,
        RAW_TOKEN,
        claim_at_ms + 1,
    )?;
    assert_capacity_replay(
        &mut queue,
        sweep,
        grant.generation,
        RAW_TOKEN,
        claim_at_ms + 2,
    )
}

fn seed_digest_history<'a>(
    sweep: &'a [u8],
    digests: [[u8; 32]; 3],
    final_token: &[u8],
) -> Result<(QueueState<'a>, i64), Box<dyn Error>> {
    const SCOPE: &[u8] = b"digest-order-scope";
    const HISTORY_CAPACITY: usize = 3;
    let mut queue = QueueState::new(sweep, 1, HISTORY_CAPACITY)?;
    queue.seed_scope(ScopeIdentity::new(
        SCOPE.to_vec(),
        b"bindings".to_vec(),
        b"context".to_vec(),
    )?)?;

    let mut token = None;
    let mut claim_at_ms = 1;
    for (index, digest) in digests.into_iter().enumerate() {
        let grant = claim(&mut queue, SCOPE, claim_at_ms, 10)?
            .ok_or("digest continuation was not claimable")?;
        let next_token = match index {
            0 => b"first-raw-token".to_vec(),
            1 => b"second-raw-token".to_vec(),
            _ => final_token.to_vec(),
        };
        let held_until_ms = claim_at_ms + 11;
        let receipt = commit(
            &mut queue,
            SCOPE,
            Page {
                lease: LeaseIdentity {
                    sweep,
                    scope: SCOPE,
                    bindings: b"bindings",
                    context: b"context",
                    generation: grant.generation,
                    token: token.as_deref(),
                },
                observed_at_ms: claim_at_ms + 1,
                next_token: Some(next_token.clone()),
                continuation_digest: Some(digest),
                done: false,
                keep_ms: Some(2),
            },
        )?;
        assert_eq!(receipt.held_until_ms, Some(held_until_ms));
        token = Some(next_token);
        claim_at_ms = held_until_ms;
    }
    Ok((queue, claim_at_ms))
}

fn assert_capacity_refusal(
    queue: &mut QueueState<'_>,
    sweep: &[u8],
    generation: i64,
    raw_token: &[u8],
    observed_at_ms: i64,
) -> Result<(), Box<dyn Error>> {
    const SCOPE: &[u8] = b"digest-order-scope";
    const HISTORY_CAPACITY: usize = 3;
    let checkpoint_before = queue.checkpoint_digest();
    let bytes_before = queue.logical_bytes();
    let state = queue.scope(SCOPE).ok_or("digest scope disappeared")?;
    assert_eq!(state.generation(), generation);
    assert_eq!(state.token(), Some(raw_token));
    assert_eq!(state.history(), &[[1; 32], [2; 32], [3; 32]]);
    assert_eq!(state.claimed_at_ms(), Some(observed_at_ms - 1));
    assert_eq!(state.until_ms(), Some(observed_at_ms + 9));
    assert_eq!(state.outcome(), None);
    assert_eq!(
        commit(
            queue,
            SCOPE,
            Page {
                lease: LeaseIdentity {
                    sweep,
                    scope: SCOPE,
                    bindings: b"bindings",
                    context: b"context",
                    generation,
                    token: Some(raw_token),
                },
                observed_at_ms,
                next_token: Some(b"denied-successor".to_vec()),
                continuation_digest: Some([4; 32]),
                done: false,
                keep_ms: Some(2),
            },
        ),
        Err(SweepError::HistoryLimit)
    );
    assert_eq!(queue.checkpoint_digest(), checkpoint_before);
    assert_eq!(queue.logical_bytes(), bytes_before);
    assert_eq!(queue.history_len(), HISTORY_CAPACITY);
    let resolved_state = queue.scope(SCOPE).ok_or("digest scope disappeared")?;
    assert_eq!(resolved_state.generation(), generation);
    assert_eq!(resolved_state.token(), Some(raw_token));
    assert_eq!(resolved_state.history(), &[[1; 32], [2; 32], [3; 32]]);
    assert_eq!(resolved_state.claimed_at_ms(), Some(observed_at_ms - 1));
    assert_eq!(resolved_state.until_ms(), Some(observed_at_ms + 9));
    assert_eq!(resolved_state.outcome(), None);
    Ok(())
}

fn assert_capacity_replay(
    queue: &mut QueueState<'_>,
    sweep: &[u8],
    generation: i64,
    raw_token: &[u8],
    observed_at_ms: i64,
) -> Result<(), Box<dyn Error>> {
    const SCOPE: &[u8] = b"digest-order-scope";
    const HISTORY_CAPACITY: usize = 3;
    assert_eq!(
        commit(
            queue,
            SCOPE,
            Page {
                lease: LeaseIdentity {
                    sweep,
                    scope: SCOPE,
                    bindings: b"bindings",
                    context: b"context",
                    generation,
                    token: Some(raw_token),
                },
                observed_at_ms,
                next_token: Some(b"ignored-replay-successor".to_vec()),
                continuation_digest: Some([1; 32]),
                done: false,
                keep_ms: Some(2),
            },
        )?,
        Committed {
            repeated: true,
            held_until_ms: None,
        }
    );
    let state = queue.scope(SCOPE).ok_or("digest scope disappeared")?;
    assert_eq!(state.history(), &[[1; 32], [2; 32], [3; 32]]);
    assert_eq!(state.history_len(), HISTORY_CAPACITY);
    assert_eq!(state.token(), None);
    assert_eq!(state.claimed_at_ms(), None);
    assert_eq!(state.until_ms(), None);
    assert_eq!(state.outcome(), Some(Outcome::Partial));
    Ok(())
}
