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

use std::collections::BTreeSet;

use inventory_assessment::snapshot::s13::{
    Claim, Committed, LeaseIdentity, MAX_BINDINGS_BYTES, MAX_CONTEXT_BYTES, MAX_SCOPE_BYTES,
    MAX_SWEEP_BYTES, MAX_TOKEN_BYTES, Outcome, Page, QualifiedPage, QualifiedPageProgress,
    QualifiedRestoreManifest, QueueLimits, QueueState, RestoreManifest, ScopeAddress,
    ScopeCheckpoint, ScopeIdentity, ScopeState, Seed, SweepError, claim, claim_source, claimable,
    commit, commit_with_children_qualified,
};
use inventory_assessment::snapshot::s15::{
    ChildEvidence, ChildUpdate, ExpectedChildPlan, SnapshotSession, SourcePage,
};
use inventory_core::inventory::ScopeKey;
use proptest::{prelude::*, test_runner::TestCaseError};

#[path = "../../engine/tests/postgres_support/mod.rs"]
#[allow(
    dead_code,
    reason = "shared fixture module compiled into separate test targets"
)]
mod postgres_support;

#[path = "s13/memory.rs"]
mod memory;

#[path = "s13/seeded.rs"]
mod seeded;

#[path = "s13/drained.rs"]
mod drained;
#[path = "s13/transition.rs"]
mod transition;

const D1: [u8; 32] = [1; 32];
const D2: [u8; 32] = [2; 32];
const SWEEP: &[u8] = b"s13-sweep";
const SCOPE: &[u8] = b"s13-scope";
const OTHER: &[u8] = b"other-scope";
const BINDINGS: &[u8] = b"s13-bindings";
const CONTEXT: &[u8] = b"s13-context";

fn observation_source(
    value: i64,
) -> Result<inventory_assessment::snapshot::s15::SourceObservationKey, Box<dyn std::error::Error>> {
    use inventory_core::inventory::{
        AccountId, Kind, Observation, Region, ResourceId, ResourceKey,
    };
    use inventory_core::record::{Exclusions, FieldId, Key, Record, Value};
    use std::collections::BTreeMap;

    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        Value::Int(value),
    )])))?;
    let observation = Observation::new(
        ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::S3::Bucket")?,
            id: ResourceId::parse("same-source-resource")?,
        },
        record,
        &Exclusions::none(),
        None,
    )?;
    Ok(inventory_assessment::snapshot::s15::SourceObservationKey::from_observation(&observation))
}

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn identity(scope: &[u8]) -> Result<ScopeIdentity, SweepError> {
    ScopeIdentity::new(scope.to_vec(), BINDINGS.to_vec(), CONTEXT.to_vec())
}

fn queue(max_scopes: usize, max_tokens: usize) -> Result<QueueState<'static>, SweepError> {
    let mut queue = QueueState::new(SWEEP, max_scopes, max_tokens)?;
    queue.seed_scope(identity(SCOPE)?)?;
    Ok(queue)
}

fn state<'a>(queue: &'a QueueState<'_>, scope: &[u8]) -> Result<&'a ScopeState, SweepError> {
    queue.scope(scope).ok_or(SweepError::Stale)
}

fn scope_set(scopes: &[&'static [u8]]) -> BTreeSet<&'static [u8]> {
    scopes.iter().copied().collect()
}

#[test]
fn qualified_sources_with_identical_scopes_restore_and_commit_independently() -> TestResult {
    let first_source = observation_source(1)?;
    let second_source = observation_source(2)?;
    let scope = b"shared-child-scope";
    let mut queue = QueueState::new(SWEEP, 2, 4)?;
    let identity = || ScopeIdentity::new(scope.to_vec(), BINDINGS.to_vec(), CONTEXT.to_vec());
    queue.seed_scope(identity()?.for_source(first_source.clone())?)?;
    queue.seed_scope(identity()?.for_source(second_source.clone())?)?;
    queue.seed_scope(identity()?.for_source(first_source.clone())?)?;
    assert!(queue.source_scope(&first_source, scope).is_some());
    assert!(queue.source_scope(&second_source, scope).is_some());

    let addresses = BTreeSet::from([
        ScopeAddress::qualified(first_source.clone(), scope.to_vec()),
        ScopeAddress::qualified(second_source.clone(), scope.to_vec()),
    ]);
    let logical_bytes = queue.logical_bytes();
    let source_bytes = |source: &inventory_assessment::snapshot::s15::SourceObservationKey| {
        source.resource().account.as_str().len()
            + source.resource().region.as_str().len()
            + source.resource().kind.as_str().len()
            + source.resource().id.as_str().len()
            + std::mem::size_of::<[u8; 32]>()
            + 5 * std::mem::size_of::<u32>()
            + 1
    };
    let bare_bytes = scope.len() + BINDINGS.len() + CONTEXT.len();
    assert_eq!(
        logical_bytes,
        2 * bare_bytes + source_bytes(&first_source) + source_bytes(&second_source)
    );
    let history_len = queue.history_len();
    let digest = queue.checkpoint_digest();
    let one_under = logical_bytes.checked_sub(1).ok_or(SweepError::ByteLimit)?;
    assert!(matches!(
        QueueState::restore_qualified_checked(
            SWEEP,
            QueueLimits::new(2, 4, one_under),
            QualifiedRestoreManifest::new(&addresses, history_len, logical_bytes, digest),
            std::iter::empty::<ScopeCheckpoint<'_>>(),
        ),
        Err(SweepError::ByteLimit)
    ));
    let page_growth = [b"first-next".len(), b"second-next".len(), 32, 32]
        .into_iter()
        .try_fold(0usize, |total, bytes| total.checked_add(bytes))
        .ok_or(SweepError::ByteLimit)?;
    let max_bytes = logical_bytes
        .checked_add(page_growth)
        .ok_or(SweepError::ByteLimit)?;
    let manifest = QualifiedRestoreManifest::new(&addresses, history_len, logical_bytes, digest);
    let mut inner_queue = QueueState::restore_qualified_checked(
        SWEEP,
        QueueLimits::new(2, 4, max_bytes),
        manifest,
        queue.into_scopes(),
    )
    .map_err(|error| format!("qualified restore with continuation budget: {error}"))?;
    let first_claim = claim_source(&mut inner_queue, &first_source, scope, 0, 100)?
        .ok_or("first source not claimable")?;
    let second_claim = claim_source(&mut inner_queue, &second_source, scope, 0, 100)?
        .ok_or("second source not claimable")?;
    assert_eq!(
        QualifiedPage::new(
            first_claim.lease.clone(),
            &second_source,
            QualifiedPageProgress {
                observed_at_ms: 1,
                next_token: Some(b"first-next".to_vec()),
                continuation_digest: None,
                done: false,
                keep_ms: None,
            },
        )
        .err(),
        Some(SweepError::Stale)
    );
    let malformed = QualifiedPage::new(
        first_claim.lease.clone(),
        &first_source,
        QualifiedPageProgress {
            observed_at_ms: 1,
            next_token: Some(b"first-next".to_vec()),
            continuation_digest: None,
            done: false,
            keep_ms: None,
        },
    )?;
    assert_eq!(
        commit_with_children_qualified(&mut inner_queue, malformed, Vec::new()),
        Err(SweepError::Shape)
    );

    for (source_name, source, claim, next, current_digest) in [
        (
            "second",
            &second_source,
            second_claim,
            b"second-next".as_slice(),
            D2,
        ),
        (
            "first",
            &first_source,
            first_claim,
            b"first-next".as_slice(),
            D1,
        ),
    ] {
        let page = QualifiedPage::new(
            claim.lease,
            source,
            QualifiedPageProgress {
                observed_at_ms: 2,
                next_token: Some(next.to_vec()),
                continuation_digest: Some(current_digest),
                done: false,
                keep_ms: None,
            },
        )?;
        commit_with_children_qualified(&mut inner_queue, page, Vec::new())
            .map_err(|error| format!("{source_name} qualified page commit: {error}"))?;
        inner_queue
            .seed_scope(identity()?.for_source(source.clone())?)
            .map_err(|error| format!("{source_name} unchanged seed retry: {error}"))?;
    }
    assert_eq!(
        inner_queue
            .source_scope(&first_source, scope)
            .and_then(ScopeState::token),
        Some(b"first-next".as_slice())
    );
    assert_eq!(
        inner_queue
            .source_scope(&second_source, scope)
            .and_then(ScopeState::token),
        Some(b"second-next".as_slice())
    );
    assert_eq!(inner_queue.history_len(), 2);

    let next_logical_bytes = inner_queue.logical_bytes();
    let next_manifest = QualifiedRestoreManifest::new(
        &addresses,
        inner_queue.history_len(),
        next_logical_bytes,
        inner_queue.checkpoint_digest(),
    );
    let mut restored = QueueState::restore_qualified_checked(
        SWEEP,
        QueueLimits::new(2, 4, next_logical_bytes),
        next_manifest,
        inner_queue.into_scopes(),
    )?;
    assert_eq!(
        restored
            .source_scope(&first_source, scope)
            .and_then(ScopeState::token),
        Some(b"first-next".as_slice())
    );
    assert_eq!(
        restored
            .source_scope(&second_source, scope)
            .and_then(ScopeState::token),
        Some(b"second-next".as_slice())
    );
    assert_eq!(
        claim_source(&mut restored, &first_source, scope, 102, 100)?
            .ok_or("first source did not recover")?
            .claim
            .generation,
        2
    );
    assert_eq!(
        claim_source(&mut restored, &second_source, scope, 102, 100)?
            .ok_or("second source did not recover")?
            .claim
            .generation,
        2
    );
    assert_eq!(restored.scope(scope), None);
    Ok(())
}

#[test]
fn qualified_source_addresses_roundtrip_without_legacy_alias() -> TestResult {
    let parent = observation_source(23)?.resource().clone();
    let scope_for = |next_parent: &inventory_core::inventory::ResourceKey,
                     context: Option<[u8; 32]>|
     -> Result<ScopeKey, Box<dyn std::error::Error>> {
        let mut scope = ScopeKey::new(
            next_parent.account.clone(),
            next_parent.region.clone(),
            inventory_core::inventory::ServiceId::parse("s3")?,
            inventory_core::inventory::OperationId::parse("ListObjectsV2")?,
            None,
        )?
        .with_branch("same-route".to_owned())?;
        if let Some(present_context) = context {
            scope = scope.with_context(inventory_core::record::ContentHash::from_bytes(
                present_context,
            ));
        }
        Ok(scope)
    };
    let base_scope = scope_for(&parent, None)?;
    let contextual_scope = scope_for(&parent, Some([9; 32]))?;
    let parented_scope = ScopeKey::new(
        parent.account.clone(),
        parent.region.clone(),
        inventory_core::inventory::ServiceId::parse("s3")?,
        inventory_core::inventory::OperationId::parse("ListObjectsV2")?,
        Some(parent),
    )?
    .with_branch("same-route".to_owned())?;
    let source = observation_source(24)?;
    let publications = [base_scope, contextual_scope, parented_scope];
    let mut session =
        SnapshotSession::new(source.clone(), ExpectedChildPlan::Complete(&publications))?;
    let updates: Vec<_> = publications
        .iter()
        .map(|child| ChildUpdate {
            source: &source,
            child,
            evidence: ChildEvidence::Verified,
        })
        .collect();
    session.accept_page(SourcePage {
        source: &source,
        cursor: None,
        continuation_digest: None,
        next_cursor: None,
        next_continuation_digest: None,
        children: &updates,
        evidence_verified: true,
        done: true,
    })?;
    let publication = session
        .take_publication()?
        .ok_or("missing verified publication")?;
    let seeds = publications
        .iter()
        .map(|child| Seed::for_publication(&publication, child))
        .collect::<Result<Vec<_>, _>>()?;
    assert_ne!(seeds[0].identity.scope(), seeds[1].identity.scope());
    assert_ne!(seeds[0].identity.scope(), seeds[2].identity.scope());
    assert_ne!(seeds[1].identity.scope(), seeds[2].identity.scope());
    session.acknowledge_publication()?;
    let resolved_source = observation_source(21)?;
    let other = observation_source(22)?;
    let scope = b"opaque-identical-scope";
    let mut queue = QueueState::new(SWEEP, 2, 2)?;
    queue.seed_scope(identity(scope)?.for_source(resolved_source.clone())?)?;
    queue.seed_scope(identity(scope)?.for_source(other.clone())?)?;
    assert!(queue.scope(scope).is_none());
    let addresses = BTreeSet::from([
        ScopeAddress::qualified(resolved_source.clone(), scope.to_vec()),
        ScopeAddress::qualified(other.clone(), scope.to_vec()),
    ]);
    let bytes = queue.logical_bytes();
    let digest = queue.checkpoint_digest();
    let manifest = QualifiedRestoreManifest::new(&addresses, 0, bytes, digest);
    let checkpoints: Vec<_> = queue.into_scopes().collect();
    let legacy_scopes = BTreeSet::from([scope.as_slice()]);
    assert!(
        QueueState::restore_checked(
            SWEEP,
            QueueLimits::new(2, 2, bytes),
            RestoreManifest {
                scopes: &legacy_scopes,
                history_len: 0,
                logical_bytes: bytes,
                digest: manifest.digest,
            },
            checkpoints,
        )
        .is_err()
    );
    let mut restored = QueueState::restore_qualified_checked(
        SWEEP,
        QueueLimits::new(2, 2, bytes),
        manifest,
        [
            ScopeCheckpoint {
                sweep: SWEEP,
                identity: identity(scope)?.for_source(resolved_source.clone())?,
                generation: 0,
                prefix_complete: true,
                token: None,
                claimed_at_ms: None,
                until_ms: None,
                history: Vec::new(),
                outcome: None,
            },
            ScopeCheckpoint {
                sweep: SWEEP,
                identity: identity(scope)?.for_source(other.clone())?,
                generation: 0,
                prefix_complete: true,
                token: None,
                claimed_at_ms: None,
                until_ms: None,
                history: Vec::new(),
                outcome: None,
            },
        ],
    )?;
    assert!(restored.source_scope(&resolved_source, scope).is_some());
    assert!(restored.source_scope(&other, scope).is_some());
    assert_eq!(
        claim_source(&mut restored, &resolved_source, scope, 10, 100)?
            .map(|claim| claim.lease.source().clone()),
        Some(resolved_source)
    );
    assert_eq!(
        claim_source(&mut restored, &other, scope, 10, 100)?
            .map(|claim| claim.lease.source().clone()),
        Some(other)
    );
    Ok(())
}

fn restore_manifest<'a>(
    queue: &QueueState<'_>,
    scopes: &'a BTreeSet<&'a [u8]>,
) -> RestoreManifest<'a> {
    RestoreManifest {
        scopes,
        history_len: queue.history_len(),
        logical_bytes: queue.logical_bytes(),
        digest: queue.checkpoint_digest(),
    }
}

fn restore_queue_with_sweep(
    sweep: &'static [u8],
    source: QueueState<'static>,
    max_scopes: usize,
    max_tokens: usize,
    max_bytes: usize,
    scopes: &BTreeSet<&'static [u8]>,
) -> Result<QueueState<'static>, SweepError> {
    let manifest = restore_manifest(&source, scopes);
    QueueState::restore_checked(
        sweep,
        QueueLimits::new(max_scopes, max_tokens, max_bytes),
        manifest,
        source.into_scopes(),
    )
}

fn restore_queue(
    source: QueueState<'static>,
    max_scopes: usize,
    max_tokens: usize,
    scopes: &BTreeSet<&'static [u8]>,
) -> Result<QueueState<'static>, SweepError> {
    let sweep = source.sweep();
    let max_bytes = source.logical_bytes();
    restore_queue_with_sweep(sweep, source, max_scopes, max_tokens, max_bytes, scopes)
}

fn restore_mapped<F>(
    sweep: &'static [u8],
    source: QueueState<'static>,
    max_scopes: usize,
    max_tokens: usize,
    max_bytes: usize,
    scopes: &BTreeSet<&'static [u8]>,
    map: F,
) -> Result<QueueState<'static>, SweepError>
where
    F: FnMut(ScopeCheckpoint<'static>) -> ScopeCheckpoint<'static>,
{
    let manifest = restore_manifest(&source, scopes);
    QueueState::restore_checked(
        sweep,
        QueueLimits::new(max_scopes, max_tokens, max_bytes),
        manifest,
        source.into_scopes().map(map),
    )
}

fn page<'a>(
    generation: i64,
    lease_token: Option<&'a [u8]>,
    observed_at_ms: i64,
    next_token: Option<&[u8]>,
    digest: Option<[u8; 32]>,
    done: bool,
    keep_ms: Option<i64>,
) -> Page<'a> {
    Page {
        lease: LeaseIdentity {
            sweep: SWEEP,
            scope: SCOPE,
            bindings: BINDINGS,
            context: CONTEXT,
            generation,
            token: lease_token,
        },
        observed_at_ms,
        next_token: next_token.map(<[u8]>::to_vec),
        continuation_digest: digest,
        done,
        keep_ms,
    }
}

fn snapshot(state: &ScopeState) -> (i64, Option<Vec<u8>>, Option<i64>, usize, Option<Outcome>) {
    (
        state.generation(),
        state.token().map(<[u8]>::to_vec),
        state.until_ms(),
        state.history_len(),
        state.outcome(),
    )
}

#[test]
fn accepted_queue_page_stores_successor_and_exact_hold() -> TestResult {
    let mut queue = queue(1, 16)?;
    assert!(claimable(state(&queue, SCOPE)?, 1_000));
    assert!(!claimable(state(&queue, SCOPE)?, -1));
    assert_eq!(
        claim(&mut queue, SCOPE, 1_000, 5_000)?,
        Some(Claim {
            generation: 1,
            until_ms: 6_000,
        })
    );
    assert!(!claimable(state(&queue, SCOPE)?, 1_000));
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(1_000));

    let receipt = commit(
        &mut queue,
        SCOPE,
        page(1, None, 1_500, Some(b"tok-1"), Some(D1), false, Some(2_000)),
    )?;
    assert_eq!(
        receipt,
        Committed {
            repeated: false,
            held_until_ms: Some(6_001),
        }
    );
    let scope = state(&queue, SCOPE)?;
    assert_eq!(scope.token(), Some(b"tok-1".as_slice()));
    assert_eq!(scope.until_ms(), Some(6_001));
    assert_eq!(scope.claimed_at_ms(), Some(1_500));
    assert_eq!(scope.outcome(), None);
    assert_eq!(scope.history(), &[D1]);
    assert_eq!(queue.history_len(), 1);
    assert!(!claimable(scope, 6_000));
    assert_eq!(claim(&mut queue, SCOPE, 6_000, 5_000)?, None);
    assert!(claimable(state(&queue, SCOPE)?, 6_001));
    assert_eq!(
        claim(&mut queue, SCOPE, 6_001, 5_000)?,
        Some(Claim {
            generation: 2,
            until_ms: 11_001,
        })
    );
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(6_001));
    Ok(())
}

#[test]
fn matching_live_generation_accepts_nonnegative_observation_before_claim() -> TestResult {
    let mut queue = queue(1, 4)?;
    claim(&mut queue, SCOPE, 100, 100)?.ok_or("expected claim")?;
    assert_eq!(state(&queue, SCOPE)?.claimed_at_ms(), Some(100));
    let receipt = commit(
        &mut queue,
        SCOPE,
        page(1, None, 99, Some(b"next"), Some(D1), false, None),
    )?;
    assert_eq!(
        receipt,
        Committed {
            repeated: false,
            held_until_ms: None
        }
    );
    assert_eq!(state(&queue, SCOPE)?.token(), Some(b"next".as_slice()));
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
    Ok(())
}

#[test]
fn queue_commit_preserves_empty_continuation_token() -> TestResult {
    let mut queue = queue(1, 16)?;
    claim(&mut queue, SCOPE, 0, 100)?;
    let receipt = commit(
        &mut queue,
        SCOPE,
        page(1, None, 10, Some(b""), Some(D1), false, None),
    )?;
    assert_eq!(
        receipt,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    let scope = state(&queue, SCOPE)?;
    assert_eq!(scope.token(), Some(b"".as_slice()));
    assert_eq!(scope.until_ms(), None);
    assert_eq!(scope.outcome(), None);
    assert_eq!(
        claim(&mut queue, SCOPE, 10, 5_000)?,
        Some(Claim {
            generation: 2,
            until_ms: 5_010,
        })
    );
    Ok(())
}

#[test]
fn stale_identity_and_failed_page_leave_committed_queue_state_unchanged() -> TestResult {
    let mut queue = queue(2, 2)?;
    queue.seed_scope(identity(OTHER)?)?;
    for (scope, digest) in [(SCOPE, D1), (OTHER, D2)] {
        claim(&mut queue, scope, 0, 100)?;
        let mut request = page(1, None, 1, Some(b"next"), Some(digest), false, None);
        request.lease.scope = scope;
        commit(&mut queue, scope, request)?;
        claim(&mut queue, scope, 100, 100)?;
    }
    let before = snapshot(state(&queue, SCOPE)?);
    let valid = || page(2, Some(b"next"), 101, Some(b"bad"), Some(D2), false, None);
    let mut wrong_bindings = valid();
    wrong_bindings.lease.bindings = b"other-bindings";
    let mut wrong_context = valid();
    wrong_context.lease.context = b"other-context";
    let mut wrong_sweep = valid();
    wrong_sweep.lease.sweep = b"other-sweep";
    let mut wrong_scope = valid();
    wrong_scope.lease.scope = OTHER;
    let mut old_generation = valid();
    old_generation.lease.generation = 1;
    let mut wrong_token = valid();
    wrong_token.lease.token = Some(b"wrong-token");
    let mut expired = valid();
    expired.observed_at_ms = 200;
    for request in [
        wrong_bindings,
        wrong_context,
        wrong_sweep,
        wrong_scope,
        old_generation,
        wrong_token,
        expired,
    ] {
        assert_eq!(commit(&mut queue, SCOPE, request), Err(SweepError::Stale));
    }
    assert_eq!(
        commit(&mut queue, SCOPE, valid()),
        Err(SweepError::HistoryLimit)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
    assert_eq!(
        snapshot(state(&queue, OTHER)?),
        (2, Some(b"next".to_vec()), Some(200), 1, None)
    );
    assert_eq!(state(&queue, OTHER)?.history(), &[D2]);
    assert_eq!(queue.history_len(), 2);
    Ok(())
}

fn two_scope_history() -> Result<QueueState<'static>, SweepError> {
    let mut queue = queue(2, 2)?;
    queue.seed_scope(identity(OTHER)?)?;
    for (scope, token, digest) in [
        (SCOPE, b"first".as_slice(), D1),
        (OTHER, b"second".as_slice(), D2),
    ] {
        claim(&mut queue, scope, 0, 100)?;
        let mut request = page(1, None, 1, Some(token), Some(digest), false, None);
        request.lease.scope = scope;
        commit(&mut queue, scope, request)?;
        claim(&mut queue, scope, 1, 100)?;
    }
    Ok(queue)
}

#[test]
fn restore_retains_aggregate_history_and_scope_local_replay() -> TestResult {
    let initial = two_scope_history()?;
    let first = snapshot(state(&initial, SCOPE)?);
    let second = snapshot(state(&initial, OTHER)?);
    let scopes = scope_set(&[SCOPE, OTHER]);
    let mut restored = restore_queue(initial, 2, 2, &scopes)?;
    assert_eq!(state(&restored, SCOPE)?.claimed_at_ms(), Some(1));
    assert_eq!(state(&restored, OTHER)?.claimed_at_ms(), Some(1));
    let before_claim = page(2, Some(b"first"), 0, Some(b"early"), Some(D2), false, None);
    assert_eq!(
        commit(&mut restored, SCOPE, before_claim),
        Err(SweepError::HistoryLimit)
    );
    assert_eq!(snapshot(state(&restored, SCOPE)?), first);
    assert_eq!(state(&restored, SCOPE)?.claimed_at_ms(), Some(1));
    assert_eq!(restored.history_len(), 2);
    assert_eq!(snapshot(state(&restored, OTHER)?), second);
    let before_reseed = restored.checkpoint_digest();
    restored.seed_scope(ScopeIdentity::new(
        OTHER.to_vec(),
        b"replacement".to_vec(),
        b"new-context".to_vec(),
    )?)?;
    assert_eq!(restored.checkpoint_digest(), before_reseed);
    assert_eq!(state(&restored, OTHER)?.bindings(), BINDINGS);
    assert_eq!(state(&restored, OTHER)?.context(), CONTEXT);
    assert_eq!(snapshot(state(&restored, OTHER)?), second);
    for (generation, token) in [(1, b"second".as_slice()), (2, b"first".as_slice())] {
        let mut stale = page(generation, Some(token), 2, None, None, true, None);
        stale.lease.scope = OTHER;
        assert_eq!(commit(&mut restored, OTHER, stale), Err(SweepError::Stale));
        assert_eq!(snapshot(state(&restored, OTHER)?), second);
        assert_eq!(state(&restored, OTHER)?.history(), &[D2]);
        assert_eq!(snapshot(state(&restored, SCOPE)?), first);
    }
    let old = page(1, None, 2, Some(b"first"), Some(D1), false, None);
    assert_eq!(commit(&mut restored, SCOPE, old), Err(SweepError::Stale));
    let third = page(2, Some(b"first"), 2, Some(b"third"), Some(D2), false, None);
    assert_eq!(
        commit(&mut restored, SCOPE, third),
        Err(SweepError::HistoryLimit)
    );
    assert_eq!(snapshot(state(&restored, SCOPE)?), first);
    let repeat = page(
        2,
        Some(b"first"),
        2,
        Some(b"ignored"),
        Some(D1),
        false,
        None,
    );
    assert_eq!(
        commit(&mut restored, SCOPE, repeat),
        Ok(Committed {
            repeated: true,
            held_until_ms: None,
        })
    );
    assert_eq!(
        snapshot(state(&restored, SCOPE)?),
        (2, None, None, 1, Some(Outcome::Partial))
    );
    assert_eq!(snapshot(state(&restored, OTHER)?), second);
    let restored_scopes = scope_set(&[SCOPE, OTHER]);
    let mut resolved_restored = restore_queue(restored, 2, 2, &restored_scopes)?;
    assert_eq!(resolved_restored.history_len(), 2);
    assert_eq!(state(&resolved_restored, SCOPE)?.history(), &[D1]);
    assert_eq!(claim(&mut resolved_restored, SCOPE, 2, 100)?, None);
    let terminal = page(2, None, 2, None, None, true, None);
    assert_eq!(
        commit(&mut resolved_restored, SCOPE, terminal),
        Err(SweepError::Stale)
    );
    assert_eq!(
        state(&resolved_restored, SCOPE)?.outcome(),
        Some(Outcome::Partial)
    );
    Ok(())
}

#[test]
fn restore_admits_last_slot_and_complete_does_not_release_history() -> TestResult {
    let scopes = scope_set(&[SCOPE, OTHER]);
    let source = two_scope_history()?;
    let byte_limit = source
        .logical_bytes()
        .checked_add(D2.len())
        .ok_or(SweepError::ByteLimit)?;
    let mut restored = restore_queue_with_sweep(SWEEP, source, 2, 3, byte_limit, &scopes)?;
    assert_eq!(restored.history_len(), 2);
    let third = page(2, Some(b"first"), 2, Some(b"third"), Some(D2), false, None);
    let receipt = commit(&mut restored, SCOPE, third)?;
    assert_eq!(
        receipt,
        Committed {
            repeated: false,
            held_until_ms: None,
        }
    );
    assert_eq!(state(&restored, SCOPE)?.history(), &[D1, D2]);
    assert_eq!(restored.history_len(), 3);
    assert_eq!(
        claim(&mut restored, SCOPE, 2, 100)?,
        Some(Claim {
            generation: 3,
            until_ms: 102,
        })
    );
    let terminal = page(3, Some(b"third"), 3, None, None, true, None);
    commit(&mut restored, SCOPE, terminal)?;
    assert_eq!(state(&restored, SCOPE)?.outcome(), Some(Outcome::Complete));
    let next_scopes = scope_set(&[SCOPE, OTHER]);
    let mut resolved_restored =
        restore_queue_with_sweep(SWEEP, restored, 2, 3, byte_limit, &next_scopes)?;
    let mut request = page(
        2,
        Some(b"second"),
        3,
        Some(b"fourth"),
        Some(D1),
        false,
        None,
    );
    request.lease.scope = OTHER;
    assert_eq!(
        commit(&mut resolved_restored, OTHER, request),
        Err(SweepError::HistoryLimit)
    );
    assert_eq!(resolved_restored.history_len(), 3);
    assert_eq!(state(&resolved_restored, SCOPE)?.history(), &[D1, D2]);
    Ok(())
}

#[test]
fn restore_rejects_over_budget_shuffled_or_foreign_checkpoints() -> TestResult {
    let scopes = scope_set(&[SCOPE, OTHER]);
    assert!(matches!(
        restore_queue(two_scope_history()?, 2, 1, &scopes),
        Err(SweepError::HistoryLimit)
    ));
    assert!(matches!(
        restore_queue(two_scope_history()?, 1, 2, &scopes),
        Err(SweepError::ScopeLimit)
    ));
    let foreign = two_scope_history()?;
    let foreign_bytes = foreign.logical_bytes();
    assert!(matches!(
        restore_queue_with_sweep(b"other-sweep", foreign, 2, 2, foreign_bytes, &scopes,),
        Err(SweepError::Stale)
    ));
    let reorder = |mut checkpoint: ScopeCheckpoint<'static>| {
        checkpoint.history = vec![D2, D1];
        checkpoint
    };
    assert!(matches!(
        restore_mapped(
            SWEEP,
            two_scope_history()?,
            2,
            2,
            usize::MAX,
            &scopes,
            reorder,
        ),
        Err(SweepError::InvalidCheckpoint)
    ));
    let duplicate_history = |mut checkpoint: ScopeCheckpoint<'static>| {
        checkpoint.history = vec![D1, D1];
        checkpoint
    };
    assert!(matches!(
        restore_mapped(
            SWEEP,
            two_scope_history()?,
            2,
            2,
            usize::MAX,
            &scopes,
            duplicate_history,
        ),
        Err(SweepError::InvalidCheckpoint)
    ));
    let duplicate_scope = |mut checkpoint: ScopeCheckpoint<'static>| {
        if checkpoint.identity.scope() == OTHER {
            checkpoint.identity =
                ScopeIdentity::new(SCOPE.to_vec(), BINDINGS.to_vec(), CONTEXT.to_vec())
                    .expect("valid fixture identity");
        }
        checkpoint
    };
    assert!(matches!(
        restore_mapped(
            SWEEP,
            two_scope_history()?,
            2,
            2,
            usize::MAX,
            &scopes,
            duplicate_scope,
        ),
        Err(SweepError::DuplicateScope)
    ));
    let missing_claim_time = |mut checkpoint: ScopeCheckpoint<'static>| {
        if checkpoint.identity.scope() == SCOPE {
            checkpoint.claimed_at_ms = None;
        }
        checkpoint
    };
    assert!(matches!(
        restore_mapped(
            SWEEP,
            two_scope_history()?,
            2,
            2,
            usize::MAX,
            &scopes,
            missing_claim_time,
        ),
        Err(SweepError::InvalidCheckpoint)
    ));
    let missing_deadline = |mut checkpoint: ScopeCheckpoint<'static>| {
        if checkpoint.identity.scope() == SCOPE {
            checkpoint.until_ms = None;
        }
        checkpoint
    };
    assert!(matches!(
        restore_mapped(
            SWEEP,
            two_scope_history()?,
            2,
            2,
            usize::MAX,
            &scopes,
            missing_deadline,
        ),
        Err(SweepError::InvalidCheckpoint)
    ));
    let invalid_outcome = |mut checkpoint: ScopeCheckpoint<'static>| {
        if checkpoint.identity.scope() == SCOPE {
            checkpoint.outcome = Some(Outcome::Partial);
        }
        checkpoint
    };
    assert!(matches!(
        restore_mapped(
            SWEEP,
            two_scope_history()?,
            2,
            2,
            usize::MAX,
            &scopes,
            invalid_outcome,
        ),
        Err(SweepError::InvalidCheckpoint)
    ));
    let mut empty = QueueState::new(SWEEP, 2, 2)?;
    assert_eq!(claim(&mut empty, SCOPE, 0, 100), Err(SweepError::Stale));
    assert_eq!(
        commit(
            &mut empty,
            SCOPE,
            page(1, None, 1, Some(b"next"), Some(D1), false, None),
        ),
        Err(SweepError::Stale)
    );
    Ok(())
}

#[test]
fn restore_compacts_oversized_token_and_history_capacities() -> TestResult {
    let oversized = || {
        let mut bytes = Vec::with_capacity(256);
        bytes.push(7);
        bytes
    };
    let mut source = QueueState::new(SWEEP, 1, 1)?;
    source.seed_scope(ScopeIdentity::new(vec![7], vec![8], vec![9])?)?;
    claim(&mut source, &[7], 100, 20)?.ok_or("expected fixture lease")?;
    commit(
        &mut source,
        &[7],
        Page {
            lease: LeaseIdentity {
                sweep: SWEEP,
                scope: &[7],
                bindings: &[8],
                context: &[9],
                generation: 1,
                token: None,
            },
            observed_at_ms: 100,
            next_token: Some(vec![7]),
            continuation_digest: Some(D1),
            done: false,
            keep_ms: None,
        },
    )?;
    let fixture_scopes = scope_set(&[b"\x07"]);
    let manifest = restore_manifest(&source, &fixture_scopes);
    let inflated = source.into_scopes().map(|mut checkpoint| {
        checkpoint.token = Some(oversized());
        checkpoint.history = vec![D1; 1];
        checkpoint.history.reserve_exact(255);
        checkpoint
    });
    let restored = QueueState::restore_checked(
        SWEEP,
        QueueLimits::new(1, 1, manifest.logical_bytes),
        manifest,
        inflated,
    )?;
    let mut checkpoints = restored.into_scopes();
    let checkpoint = checkpoints.next().ok_or(SweepError::InvalidCheckpoint)?;
    assert_eq!(checkpoint.identity.scope(), &[7]);
    assert_eq!(checkpoint.identity.bindings(), &[8]);
    assert_eq!(checkpoint.identity.context(), &[9]);
    let token = checkpoint.token.ok_or(SweepError::InvalidCheckpoint)?;
    assert_eq!(token.as_slice(), &[7]);
    assert!(token.capacity() <= 2);
    assert_eq!(checkpoint.history.as_slice(), &[D1]);
    assert!(checkpoint.history.capacity() <= 2);
    Ok(())
}

#[test]
fn queue_history_budget_is_shared_across_scope_states() -> TestResult {
    let mut queue = queue(2, 1)?;
    queue.seed_scope(identity(OTHER)?)?;
    claim(&mut queue, SCOPE, 0, 100)?;
    commit(
        &mut queue,
        SCOPE,
        page(1, None, 1, Some(b"first"), Some(D1), false, None),
    )?;
    claim(&mut queue, OTHER, 0, 100)?;
    let mut second = page(1, None, 1, Some(b"second"), Some(D1), false, None);
    second.lease.scope = OTHER;
    assert_eq!(
        commit(&mut queue, OTHER, second),
        Err(SweepError::HistoryLimit)
    );
    assert_eq!(queue.history_len(), 1);
    assert_eq!(
        snapshot(state(&queue, OTHER)?),
        (1, None, Some(100), 0, None)
    );
    Ok(())
}

#[test]
fn fresh_hold_deadline_wins_when_later_than_current_lease() -> TestResult {
    let mut queue = queue(1, 4)?;
    claim(&mut queue, SCOPE, 0, 100)?;
    let receipt = commit(
        &mut queue,
        SCOPE,
        page(1, None, 1, Some(b"next"), Some(D1), false, Some(500)),
    )?;
    assert_eq!(
        receipt,
        Committed {
            repeated: false,
            held_until_ms: Some(501),
        }
    );
    assert_eq!(state(&queue, SCOPE)?.token(), Some(b"next".as_slice()));
    assert_eq!(state(&queue, SCOPE)?.until_ms(), Some(501));
    Ok(())
}

#[test]
fn settled_claim_checks_deadline_overflow_before_claimability() -> TestResult {
    let mut queue = queue(1, 1)?;
    claim(&mut queue, SCOPE, 0, 10)?.ok_or("expected claim")?;
    commit(&mut queue, SCOPE, page(1, None, 1, None, None, true, None))?;
    let settled = snapshot(state(&queue, SCOPE)?);
    assert_eq!(state(&queue, SCOPE)?.outcome(), Some(Outcome::Complete));
    assert_eq!(
        claim(&mut queue, SCOPE, i64::MAX, 1),
        Err(SweepError::Deadline)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), settled);
    Ok(())
}

#[test]
fn repeated_page_settles_partial_and_cannot_be_claimed_again() -> TestResult {
    let mut queue = queue(1, 4)?;
    let first = claim(&mut queue, SCOPE, 0, 100)?.ok_or("initial lease must be claimable")?;
    commit(
        &mut queue,
        SCOPE,
        page(
            first.generation,
            None,
            1,
            Some(b"next"),
            Some(D1),
            false,
            None,
        ),
    )?;
    let second = claim(&mut queue, SCOPE, 1, 100)?.ok_or("continuation must be claimable")?;
    let receipt = commit(
        &mut queue,
        SCOPE,
        page(
            second.generation,
            Some(b"next"),
            2,
            Some(b"ignored"),
            Some(D1),
            false,
            None,
        ),
    )?;
    assert_eq!(
        receipt,
        Committed {
            repeated: true,
            held_until_ms: None,
        }
    );
    let scope = state(&queue, SCOPE)?;
    assert_eq!(scope.outcome(), Some(Outcome::Partial));
    assert_eq!(scope.token(), None);
    assert_eq!(scope.until_ms(), None);
    assert_eq!(queue.history_len(), 1);
    assert!(!claimable(scope, 1_000));
    assert_eq!(claim(&mut queue, SCOPE, 1_000, 100)?, None);
    Ok(())
}

#[test]
fn token_and_continuation_shape_limits_reject_without_mutation() -> TestResult {
    let mut queue = queue(1, 16)?;
    claim(&mut queue, SCOPE, 1_000, 5_000)?;
    let before = snapshot(state(&queue, SCOPE)?);
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(1, None, 1_500, Some(b"t"), None, false, None),
        ),
        Err(SweepError::Shape)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);

    let max = vec![7_u8; MAX_TOKEN_BYTES];
    commit(
        &mut queue,
        SCOPE,
        page(1, None, 1_500, Some(&max), Some(D1), false, None),
    )?;
    assert_eq!(state(&queue, SCOPE)?.token(), Some(max.as_slice()));
    claim(&mut queue, SCOPE, 1_500, 5_000)?;
    let oversized = vec![8_u8; MAX_TOKEN_BYTES + 1];
    let resolved_before = snapshot(state(&queue, SCOPE)?);
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(
                2,
                Some(&max),
                1_500,
                Some(&oversized),
                Some(D2),
                false,
                None
            ),
        ),
        Err(SweepError::TokenBytes)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), resolved_before);
    assert_eq!(queue.history_len(), 1);
    Ok(())
}

#[test]
fn identity_bounds_apply_before_scope_admission() -> TestResult {
    let largest_sweep = vec![1; MAX_SWEEP_BYTES];
    let mut queue = QueueState::new(&largest_sweep, 1, 0)?;
    let largest_scope = [1; MAX_SCOPE_BYTES];
    queue.seed_scope(ScopeIdentity::new(
        largest_scope.to_vec(),
        vec![2; MAX_BINDINGS_BYTES],
        vec![3; MAX_CONTEXT_BYTES],
    )?)?;
    let scope = state(&queue, &largest_scope)?;
    assert_eq!(scope.bindings().len(), MAX_BINDINGS_BYTES);
    assert_eq!(scope.context().len(), MAX_CONTEXT_BYTES);
    assert_eq!(
        queue.seed_scope(identity(SCOPE)?),
        Err(SweepError::ScopeLimit)
    );
    assert!(matches!(
        QueueState::new(&[1; MAX_SWEEP_BYTES + 1], 1, 0),
        Err(SweepError::IdentityBytes)
    ));
    for (current_scope, bindings, context) in [
        (MAX_SCOPE_BYTES + 1, 0, 0),
        (1, MAX_BINDINGS_BYTES + 1, 0),
        (1, 0, MAX_CONTEXT_BYTES + 1),
    ] {
        assert_eq!(
            ScopeIdentity::new(vec![1; current_scope], vec![0; bindings], vec![0; context]),
            Err(SweepError::IdentityBytes)
        );
    }
    Ok(())
}

fn property<T>(result: Result<T, SweepError>) -> Result<T, TestCaseError> {
    result.map_err(|error| TestCaseError::fail(error.to_string()))
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(7313),
        ..ProptestConfig::default()
    })]

    #[test]
    fn restore_preserves_capacity_and_retry_for_two_generated_histories(
        a in 1_u8..=4,
        b in 1_u8..=4,
        token in prop::collection::vec(any::<u8>(), 0..8)
            .prop_filter("opaque token does not begin with a CBOR map", |bytes| {
                bytes.first().map_or(true, |byte| (*byte >> 5) != 5)
            }),
    ) {
        let capacity = property(usize::from(a).checked_add(usize::from(b)).ok_or(SweepError::HistoryLimit))?;
        let mut queue = property(queue(2, capacity))?;
        property(queue.seed_scope(property(identity(OTHER))?))?;
        for (scope, count) in [(SCOPE, a), (OTHER, b)] {
            let mut previous = None;
            for byte in (1..=count).rev() {
                let lease = property(claim(&mut queue, scope, 1, 100))?
                    .ok_or_else(|| TestCaseError::fail("expected live claim"))?;
                let mut request = page(
                    lease.generation, previous, 1, Some(&token), Some([byte; 32]), false, None,
                );
                request.lease.scope = scope;
                prop_assert_eq!(
                    property(commit(&mut queue, scope, request))?,
                    Committed { repeated: false, held_until_ms: None }
                );
                previous = Some(token.as_slice());
            }
        }
        let scopes = scope_set(&[SCOPE, OTHER]);
        let mut restored = property(restore_queue(queue, 2, capacity, &scopes))?;
        prop_assert_eq!(restored.history_len(), capacity);
        let lease = property(claim(&mut restored, SCOPE, 1, 100))?
            .ok_or_else(|| TestCaseError::fail("expected restored claim"))?;
        prop_assert_eq!(lease.generation.checked_sub(1), Some(i64::from(a)));
        let rejected = page(
            lease.generation, Some(&token), 1, Some(b"rejected"), Some([u8::MAX; 32]), false, None,
        );
        prop_assert_eq!(commit(&mut restored, SCOPE, rejected), Err(SweepError::HistoryLimit));
        let after = property(state(&restored, SCOPE))?;
        prop_assert_eq!(after.token(), Some(token.as_slice()));
        prop_assert_eq!(after.until_ms(), Some(101));
        prop_assert_eq!(after.outcome(), None);
        let retry = page(
            lease.generation, Some(&token), 1, Some(b"ignored"), Some([1; 32]), false, None,
        );
        prop_assert_eq!(
            property(commit(&mut restored, SCOPE, retry))?,
            Committed { repeated: true, held_until_ms: None }
        );
        prop_assert_eq!(property(state(&restored, SCOPE))?.outcome(), Some(Outcome::Partial));
        prop_assert_eq!(property(state(&restored, OTHER))?.history_len(), usize::from(b));
        prop_assert_eq!(property(state(&restored, OTHER))?.outcome(), None);
        prop_assert_eq!(restored.history_len(), capacity);
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn memory_queue_returns_real_successor_with_child_and_rejects_replay()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_core::inventory::{
        AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
    };
    use inventory_engine::inventory::{
        CommitResult, InventoryStore, MemorySweep, MemorySweepLimits, PageCommit, StageLimits,
        StoreError, SweepId, WorkLease, WorkSpec,
    };
    use std::num::NonZeroUsize;
    use tokio_util::sync::CancellationToken;

    let (registry, _) = postgres_support::registry(3, None)?;
    let scopes = NonZeroUsize::new(4).ok_or("scope limit")?;
    let tokens = NonZeroUsize::new(1).ok_or("token limit")?;
    let items = NonZeroUsize::new(16).ok_or("item limit")?;
    let bytes = NonZeroUsize::new(1_048_576).ok_or("byte limit")?;
    let limits = MemorySweepLimits {
        queue_scopes: scopes,
        queue_tokens: tokens,
        queue_bytes: bytes,
        stage: StageLimits {
            items,
            payload_bytes: bytes,
        },
        seed_items: items,
        seed_bytes: bytes,
    };
    let account = AccountId::parse("123456789012")?;
    let store = MemorySweep::new(account.clone(), registry, limits, CancellationToken::new());
    let sweep = SweepId::new("s13-boundary".to_owned())?;
    let scope = |operation: &str| -> Result<ScopeKey, Box<dyn std::error::Error>> {
        Ok(ScopeKey::new(
            account.clone(),
            Region::Global,
            ServiceId::parse("example")?,
            OperationId::parse(operation)?,
            None,
        )?)
    };
    let root = scope("ListThings0")?;
    let child_scope = scope("ListThings1")?;
    let second_child_scope = scope("ListThings2")?;
    store.create_sweep_manifest(&sweep, &account).await?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            root.clone(),
            None,
            Vec::new(),
        )?])
        .await?;

    let lease = store
        .claim(&sweep, 1_000, 5_000)
        .await?
        .ok_or("root must be claimable")?;
    let stale = lease.clone();
    let generation = lease.generation();
    let child = WorkSpec::new(
        sweep.clone(),
        child_scope.clone(),
        Some(b"child-token".to_vec()),
        b"child-bindings".to_vec(),
    )?;
    let receipt = store
        .commit_page(PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: Some(b"root-next".to_vec()),
            continuation_digest: Some(D1),
            children: vec![child],
            done: false,
            observed_at_ms: 1_500,
        })
        .await?;
    assert_eq!(
        receipt,
        CommitResult {
            stats: Default::default(),
            next_generation: Some(generation),
            repeated_token: false,
        }
    );

    let [root_lease, child_lease]: [WorkLease; 2] = store
        .claim_batch(&sweep, 2_000, 5_000, 8)
        .await?
        .try_into()
        .map_err(|_| "expected root continuation and child work")?;
    assert_eq!(root_lease.scope(), &root);
    assert_eq!(root_lease.generation().checked_sub(1), Some(generation));
    assert_eq!(root_lease.token(), Some(&b"root-next"[..]));
    assert_eq!(root_lease.bindings(), &[0xa0]);
    assert_eq!(child_lease.scope(), &child_scope);
    assert_eq!(child_lease.generation(), 1);
    assert_eq!(child_lease.token(), Some(&b"child-token"[..]));
    assert_eq!(child_lease.bindings(), b"child-bindings");

    store
        .finish_scope(root_lease, ScopeOutcome::Partial, 2_100, None)
        .await?;
    let stale_result = store
        .commit_page(PageCommit {
            lease: stale,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: Some(b"stale".to_vec()),
            continuation_digest: Some(D2),
            children: Vec::new(),
            done: false,
            observed_at_ms: 2_200,
        })
        .await;
    assert!(matches!(stale_result, Err(StoreError::StaleLease)));
    let summary = store.sweep_summary(&sweep).await?;
    assert_eq!(summary.partial_scopes, 1);
    assert_eq!(summary.complete_scopes, 0);
    assert_eq!(summary.work_pending, 1);

    let child_generation = child_lease.generation();
    let rejected = store
        .commit_page(PageCommit {
            lease: child_lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            next_token: Some(b"child-next".to_vec()),
            continuation_digest: Some(D2),
            children: vec![WorkSpec::new(
                sweep.clone(),
                second_child_scope.clone(),
                None,
                Vec::new(),
            )?],
            done: false,
            observed_at_ms: 2_300,
        })
        .await;
    assert!(matches!(
        rejected,
        Err(StoreError::Invalid(
            "memory queue token history limit exceeded"
        ))
    ));
    assert!(matches!(
        store.sweep_summary(&sweep).await,
        Err(StoreError::Invalid("memory sweep stage was discarded"))
    ));
    let retry = store.claim_batch(&sweep, 12_001, 5_000, 8).await?;
    assert_eq!(retry.len(), 1);
    let retried_child = retry
        .first()
        .ok_or("rejected child page must remain queued")?;
    assert_eq!(retried_child.scope(), &child_scope);
    assert_eq!(
        retried_child.generation().checked_sub(1),
        Some(child_generation)
    );
    assert_eq!(retried_child.token(), Some(&b"child-token"[..]));
    assert_eq!(retried_child.bindings(), b"child-bindings");
    assert!(retry.iter().all(|item| item.scope() != &second_child_scope));
    Ok(())
}
