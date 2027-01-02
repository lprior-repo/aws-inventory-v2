mod core;
mod partial;

use super::decision::{
    Action, Input, MAX_TOKEN_BYTES, Refusal, apply_claim, apply_settlement, clock_admissible,
    continuation_shape, decide, history_has_room, later_of, plan_commit, ready_for_claim,
    settlement_of, token_within_bound,
};
use std::collections::BTreeSet;

use inventory_core::inventory::page_charge::{
    ChildCharge, LeaseCharge, PageCharge, PageChargeError,
};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};

use super::{
    Claim, Committed, LeaseIdentity, Outcome, Page, PageCommitError, QueueLimits, QueueState,
    RestoreManifest, ScopeIdentity, Seed, SweepError, claim, claimable, commit,
    commit_with_children, settle_partial,
};

const SWEEP: &[u8] = b"s";
const A: &[u8] = b"a";
const B: &[u8] = b"b";
const C: &[u8] = b"c";
const CATALOG_DIGEST: [u8; 32] = [0x31; 32];
const FOREIGN_CATALOG_DIGEST: [u8; 32] = [0x32; 32];
const PROOF_QUEUE_BYTES: usize = 1_024;
const FIRST_CLAIM: Claim = Claim {
    generation: 1,
    until_ms: 1,
};
const READY_RECEIPT: Committed = Committed {
    repeated: false,
    held_until_ms: None,
};
const REPEATED_RECEIPT: Committed = Committed {
    repeated: true,
    held_until_ms: None,
};

type ScopeView<'a> = (
    i64,
    Option<&'a [u8]>,
    Option<i64>,
    &'a [[u8; 32]],
    Option<Outcome>,
);

fn scope_view<'a>(queue: &'a QueueState<'_>, scope: &[u8]) -> Result<ScopeView<'a>, SweepError> {
    let state = queue.scope(scope).ok_or(SweepError::Stale)?;
    Ok((
        state.generation(),
        state.token(),
        state.until_ms(),
        state.history(),
        state.outcome(),
    ))
}

fn identity(scope: &[u8]) -> Result<ScopeIdentity, SweepError> {
    ScopeIdentity::new(scope.to_vec(), Vec::new(), Vec::new())
}

fn lease<'a>(scope: &'a [u8], generation: i64, token: Option<&'a [u8]>) -> LeaseIdentity<'a> {
    LeaseIdentity {
        sweep: SWEEP,
        scope,
        generation,
        token,
        ..LeaseIdentity::default()
    }
}

fn continuation<'a>(
    scope: &'a [u8],
    generation: i64,
    token: Option<&'a [u8]>,
    digest: [u8; 32],
) -> Page<'a> {
    Page {
        lease: lease(scope, generation, token),
        observed_at_ms: 0,
        next_token: Some(vec![1]),
        continuation_digest: Some(digest),
        done: false,
        keep_ms: None,
    }
}

fn terminal(lease: LeaseIdentity<'_>, observed_at_ms: i64) -> Page<'_> {
    Page {
        lease,
        observed_at_ms,
        next_token: None,
        continuation_digest: None,
        done: true,
        keep_ms: None,
    }
}

fn optional_token_len() -> Option<usize> {
    if kani::any() { Some(kani::any()) } else { None }
}

fn optional_i64() -> Option<i64> {
    if kani::any() { Some(kani::any()) } else { None }
}

fn optional_outcome() -> Option<Outcome> {
    match kani::any::<u8>() {
        0 => None,
        1 => Some(Outcome::Complete),
        _ => Some(Outcome::Partial),
    }
}

fn checked_restore<'a, 'manifest>(
    source: QueueState<'a>,
    max_scopes: usize,
    max_tokens: usize,
    scopes: &'manifest BTreeSet<&'manifest [u8]>,
) -> Result<QueueState<'a>, SweepError> {
    let manifest = RestoreManifest {
        scopes,
        history_len: source.history_len(),
        logical_bytes: source.logical_bytes(),
        digest: source.checkpoint_digest(),
    };
    let sweep = source.sweep();
    let max_bytes = source.max_bytes;
    QueueState::restore_checked(
        sweep,
        QueueLimits::new(max_scopes, max_tokens, max_bytes),
        manifest,
        source.into_scopes(),
    )
}

fn inflated_capacity<T>(values: Vec<T>) -> Vec<T> {
    let mut inflated = Vec::with_capacity(256);
    inflated.extend(values);
    inflated
}

fn empty_page_input(token_len: usize, keep_ms: Option<i64>) -> Input {
    Input {
        done: false,
        token_len: Some(token_len),
        digest_present: true,
        observed_at_ms: 0,
        claimed_at_ms: Some(0),
        lease_until_ms: Some(1),
        identity_matches: true,
        keep_ms,
        repeated: false,
        history_len: 0,
        max_tokens: 4,
    }
}

struct ProofChargeChild<'a>(&'a ScopeKey);

impl inventory_core::inventory::page_charge::ChargeChild for ProofChargeChild<'_> {
    fn work_charge(&self) -> ChildCharge<'_> {
        ChildCharge {
            sweep: "s",
            scope: self.0,
            bindings: &[],
            context: &[],
            token: None,
            scope_member: None,
            region_unavailable: false,
        }
    }
}

fn catalog_checkpoint() -> Result<QueueState<'static>, SweepError> {
    let mut queue = QueueState::new_for_catalog(
        SWEEP,
        QueueLimits::new(1, 1, PROOF_QUEUE_BYTES),
        CATALOG_DIGEST,
    )?;
    queue.seed_scope(identity(A)?)?;
    assert_eq!(claim(&mut queue, A, 0, 1)?, Some(FIRST_CLAIM));
    assert_eq!(
        commit(&mut queue, A, continuation(A, 1, None, [9; 32]))?,
        READY_RECEIPT
    );
    Ok(queue)
}

fn restore_catalog_checkpoint(catalog: [u8; 32]) -> Result<QueueState<'static>, SweepError> {
    let source = catalog_checkpoint()?;
    let scopes = BTreeSet::from([A]);
    let manifest = RestoreManifest {
        scopes: &scopes,
        history_len: source.history_len(),
        logical_bytes: source.logical_bytes(),
        digest: source.checkpoint_digest(),
    };
    let sweep = source.sweep();
    let max_bytes = source.max_bytes;
    QueueState::restore_with_catalog(
        sweep,
        QueueLimits::new(1, 1, max_bytes),
        Some(catalog),
        manifest,
        source.into_scopes(),
    )
}

#[kani::proof]
#[kani::unwind(40)]
fn catalog_mismatch_rejection_and_successor_retry_preserve_recoverable_state() {
    let wrong_catalog: bool = kani::any();
    let rejected_successor: bool = kani::any();
    let attempted_catalog = if wrong_catalog {
        FOREIGN_CATALOG_DIGEST
    } else {
        CATALOG_DIGEST
    };
    let expected_digest = match catalog_checkpoint() {
        Ok(queue) => queue.checkpoint_digest(),
        Err(_) => {
            assert!(false);
            [0; 32]
        }
    };
    let attempted = restore_catalog_checkpoint(attempted_catalog);
    let accepted = match attempted {
        Ok(queue) => {
            assert_eq!(queue.checkpoint_digest(), expected_digest);
            true
        }
        Err(error) => {
            assert!(wrong_catalog);
            assert_eq!(error, SweepError::CheckpointMismatch);
            false
        }
    };
    assert_eq!(accepted, !wrong_catalog);
    kani::cover!(wrong_catalog && !accepted);
    kani::cover!(!wrong_catalog && accepted);

    let mut queue = match restore_catalog_checkpoint(CATALOG_DIGEST) {
        Ok(queue) => queue,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(queue.checkpoint_digest(), expected_digest);
    assert_eq!(queue.catalog_digest(), Some(&CATALOG_DIGEST));
    assert_eq!(
        scope_view(&queue, A),
        Ok((1, Some(&[1][..]), None, &[[9; 32]][..], None))
    );
    assert_eq!(
        claim(&mut queue, A, 0, 1),
        Ok(Some(Claim {
            generation: 2,
            until_ms: 1
        }))
    );

    let live: ScopeView<'_> = (2, Some(&[1][..]), Some(1), &[[9; 32]], None);
    let before_digest = queue.checkpoint_digest();
    let before_bytes = queue.logical_bytes();
    let candidate = if rejected_successor { [8; 32] } else { [9; 32] };
    assert_ne!(candidate == [9; 32], rejected_successor);
    let mut page = continuation(A, 2, Some(&[1]), candidate);
    let first_result = commit(&mut queue, A, page);
    if rejected_successor {
        assert_eq!(first_result, Err(SweepError::HistoryLimit));
        assert_eq!(queue.checkpoint_digest(), before_digest);
        assert_eq!(queue.logical_bytes(), before_bytes);
        assert_eq!(queue.history_len(), 1);
        assert_eq!(scope_view(&queue, A), Ok(live));
        page = continuation(A, 2, Some(&[1]), [9; 32]);
        assert_eq!(commit(&mut queue, A, page), Ok(REPEATED_RECEIPT));
    } else {
        assert_eq!(first_result, Ok(REPEATED_RECEIPT));
    }
    assert_eq!(
        scope_view(&queue, A),
        Ok((2, None, None, &[[9; 32]][..], Some(Outcome::Partial)))
    );
    assert_eq!(queue.history_len(), 1);
    kani::cover!(wrong_catalog && rejected_successor);
    kani::cover!(wrong_catalog && !rejected_successor);
    kani::cover!(!wrong_catalog && rejected_successor);
    kani::cover!(!wrong_catalog && !rejected_successor);
}

#[kani::proof]
#[kani::unwind(40)]
fn keep_live_deadline_yields_to_bounded_payload_fault_without_mutation() {
    assert_eq!(keep_live_deadline_payload_fault(), Ok(()));
}

fn keep_live_deadline_payload_fault() -> Result<(), SweepError> {
    const ROOT: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x07example\0\0\0\x08ListRoot\0";

    let mut queue = QueueState::new(SWEEP, 1, 1)?;
    queue.seed_scope(identity(ROOT)?)?;
    assert_eq!(
        claim(&mut queue, ROOT, i64::MAX - 1, 1)?,
        Some(Claim {
            generation: 1,
            until_ms: i64::MAX,
        })
    );
    let before_digest = queue.checkpoint_digest();
    let before_bytes = queue.logical_bytes();
    let mut page = continuation(ROOT, 1, None, [9; 32]);
    page.observed_at_ms = i64::MAX - 1;
    page.keep_ms = Some(1);

    let account = AccountId::parse("123456789012").map_err(|_| SweepError::IdentityBytes)?;
    let scope = ScopeKey::new(
        account,
        Region::Global,
        ServiceId::parse("example").map_err(|_| SweepError::IdentityBytes)?,
        OperationId::parse("ListRoot").map_err(|_| SweepError::IdentityBytes)?,
        None,
    )
    .map_err(|_| SweepError::IdentityBytes)?;
    let children: [ProofChargeChild<'_>; 0] = [];
    let next_token = [1_u8];
    let charge = PageCharge {
        lease: LeaseCharge {
            sweep: "s",
            scope: &scope,
            bindings: &[],
            context: &[],
            generation: 1,
            token: None,
        },
        observations: &[],
        edges: &[],
        unresolved: &[],
        tags: &[],
        children: &children,
        next_token: Some(&next_token),
        continuation_digest: Some([9; 32]),
        done: false,
        observed_at_ms: i64::MAX - 1,
    };

    assert!(matches!(
        super::transition::commit_admitted_page(&mut queue, ROOT, page, Vec::new(), |_| charge
            .payload_bytes_with_limit(1)
            .map(|_| ())
            .map_err(PageCommitError::from),),
        Err(PageCommitError::Admission(PageChargeError::PayloadLimit))
    ));
    assert_eq!(queue.checkpoint_digest(), before_digest);
    assert_eq!(queue.logical_bytes(), before_bytes);
    assert_eq!(queue.history_len(), 0);
    let state = queue.scope(ROOT).ok_or(SweepError::Stale)?;
    assert_eq!(state.generation(), 1);
    assert_eq!(state.token(), None);
    assert_eq!(state.claimed_at_ms(), Some(i64::MAX - 1));
    assert_eq!(state.until_ms(), Some(i64::MAX));
    assert!(state.history().is_empty());
    assert_eq!(state.outcome(), None);
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn stale_dispatch_skips_charge_and_allows_public_retry() {
    let stale_fence: bool = kani::any();
    assert_eq!(stale_dispatch_retry(stale_fence), Ok(()));
    kani::cover!(stale_fence);
    kani::cover!(!stale_fence);
}

fn stale_dispatch_retry(stale_fence: bool) -> Result<(), SweepError> {
    const ROOT: &[u8] =
        b"\0\0\0\x0c123456789012\0\0\0\x06global\0\0\0\x07example\0\0\0\x08ListRoot\0";

    let scope = ScopeKey::new(
        AccountId::parse("123456789012").map_err(|_| SweepError::IdentityBytes)?,
        Region::Global,
        ServiceId::parse("example").map_err(|_| SweepError::IdentityBytes)?,
        OperationId::parse("ListRoot").map_err(|_| SweepError::IdentityBytes)?,
        None,
    )
    .map_err(|_| SweepError::IdentityBytes)?;
    let mut queue = QueueState::new_for_catalog(
        SWEEP,
        QueueLimits::new(1, 2, PROOF_QUEUE_BYTES),
        CATALOG_DIGEST,
    )?;
    queue.seed_scope(identity(ROOT)?)?;
    assert_eq!(claim(&mut queue, ROOT, 0, 1)?, Some(FIRST_CLAIM));
    assert_eq!(
        commit(&mut queue, ROOT, continuation(ROOT, 1, None, [9; 32]))?,
        READY_RECEIPT
    );
    assert_eq!(
        claim(&mut queue, ROOT, 1, 1)?,
        Some(Claim {
            generation: 2,
            until_ms: 2
        })
    );

    let attempted_generation = if stale_fence { 1 } else { 2 };
    let attempted_token = if stale_fence { Some(&[1][..]) } else { None };
    let page = Page {
        lease: lease(ROOT, attempted_generation, attempted_token),
        observed_at_ms: 1,
        next_token: Some(vec![2]),
        continuation_digest: Some([10; 32]),
        done: false,
        keep_ms: None,
    };
    let next_token = [2_u8];
    let children: [ProofChargeChild<'_>; 0] = [];
    let charge = PageCharge {
        lease: LeaseCharge {
            sweep: "s",
            scope: &scope,
            bindings: &[],
            context: &[],
            generation: 2,
            token: Some(&[1]),
        },
        observations: &[],
        edges: &[],
        unresolved: &[],
        tags: &[],
        children: &children,
        next_token: Some(&next_token),
        continuation_digest: Some([10; 32]),
        done: false,
        observed_at_ms: 1,
    };
    assert_eq!(
        charge.payload_bytes_with_limit(1),
        Err(PageChargeError::PayloadLimit)
    );

    let before_digest = queue.checkpoint_digest();
    let before_bytes = queue.logical_bytes();
    let mut payload_checked = false;
    let result =
        super::transition::commit_admitted_page(&mut queue, ROOT, page, Vec::new(), |_| {
            payload_checked = true;
            charge
                .payload_bytes_with_limit(1)
                .map(|_| ())
                .map_err(PageCommitError::from)
        });
    assert_eq!(result, Err(PageCommitError::Queue(SweepError::Stale)));
    assert!(!payload_checked);
    assert_eq!(queue.checkpoint_digest(), before_digest);
    assert_eq!(queue.logical_bytes(), before_bytes);
    assert_eq!(queue.history_len(), 1);
    let live: ScopeView<'_> = (2, Some(&[1][..]), Some(1), &[[9; 32]], None);
    assert_eq!(scope_view(&queue, ROOT), Ok(live));

    assert_eq!(
        claim(&mut queue, ROOT, 2, 1)?,
        Some(Claim {
            generation: 3,
            until_ms: 3
        })
    );
    let mut retry = continuation(ROOT, 3, Some(&[1]), [10; 32]);
    retry.next_token = Some(vec![2]);
    retry.observed_at_ms = 2;
    assert_eq!(commit(&mut queue, ROOT, retry), Ok(READY_RECEIPT));
    assert_eq!(
        scope_view(&queue, ROOT),
        Ok((3, Some(&[2][..]), None, &[[9; 32], [10; 32]][..], None))
    );
    assert_eq!(queue.history_len(), 2);
    Ok(())
}
