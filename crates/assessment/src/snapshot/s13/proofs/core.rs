use super::super::decision::CursorMarker;
use super::super::settle_complete;
use super::*;

fn symbolic_cursor_marker() -> (CursorMarker, bool) {
    match kani::any::<u8>() {
        0 => (CursorMarker::Unmarked, false),
        1 => (CursorMarker::Flag(false), false),
        2 => (CursorMarker::Flag(true), true),
        _ => (CursorMarker::Malformed, true),
    }
}

#[kani::proof]
fn continuation_shape_is_exact_truth_table() {
    let done: bool = kani::any();
    let token: bool = kani::any();
    let digest: bool = kani::any();
    let admitted = continuation_shape(done, token, digest);
    assert_eq!(admitted, done != digest && done != token);
    kani::cover!(admitted && !done);
    kani::cover!(!admitted && token && !digest);
}

#[kani::proof]
fn token_bound_admits_exactly_up_to_limit() {
    assert!(token_within_bound(0, MAX_TOKEN_BYTES));
    assert!(token_within_bound(MAX_TOKEN_BYTES, MAX_TOKEN_BYTES));
    assert!(!token_within_bound(MAX_TOKEN_BYTES + 1, MAX_TOKEN_BYTES));
    let len: usize = kani::any();
    let admitted = token_within_bound(len, MAX_TOKEN_BYTES);
    assert_eq!(admitted, len <= MAX_TOKEN_BYTES);
    kani::cover!(len == MAX_TOKEN_BYTES);
    kani::cover!(!admitted);
}

#[kani::proof]
fn clock_admits_exactly_non_negative_times() {
    let observed: i64 = kani::any();
    let admitted = clock_admissible(observed);
    assert_eq!(admitted, observed >= 0);
    kani::cover!(observed == 0);
    kani::cover!(!admitted);
}

#[kani::proof]
fn explicit_settlement_requires_a_matching_live_lease() {
    let requested = if kani::any() {
        Outcome::Partial
    } else {
        Outcome::Complete
    };
    let identity_matches: bool = kani::any();
    let observed: i64 = kani::any();
    let start = optional_i64();
    let until = optional_i64();
    let outcome = optional_outcome();
    kani::assume(match (start, until, outcome) {
        (None, None, _) => true,
        (Some(start), Some(until), None) => start >= 0 && start < until,
        _ => false,
    });
    let (mut next_start, mut next_until, mut next_outcome) = (start, until, outcome);
    let result = apply_settlement(
        requested,
        identity_matches,
        observed,
        &mut next_start,
        &mut next_until,
        &mut next_outcome,
    );
    let expected = match (start, until) {
        _ if observed < 0 => Err(Refusal::Clock),
        (Some(_), Some(until)) if identity_matches && observed < until => Ok(()),
        _ => Err(Refusal::Stale),
    };
    assert_eq!(result, expected);
    let expected_state = if expected.is_ok() {
        (None, None, Some(requested))
    } else {
        (start, until, outcome)
    };
    assert_eq!((next_start, next_until, next_outcome), expected_state);
    kani::cover!(result.is_ok() && requested == Outcome::Complete);
    kani::cover!(result.is_ok() && requested == Outcome::Partial);
    kani::cover!(result.is_ok() && start == Some(observed));
    kani::cover!(result.is_ok() && start.is_some_and(|at| observed < at));
    kani::cover!(result == Err(Refusal::Clock));
    kani::cover!(identity_matches && observed >= 0 && start.is_some() && until == Some(observed));
    kani::cover!(
        identity_matches
            && observed >= 0
            && start.is_none()
            && until.is_none()
            && outcome.is_none()
    );
    kani::cover!(
        identity_matches
            && observed >= 0
            && start.is_none()
            && until.is_none()
            && outcome.is_some()
    );
    kani::cover!(
        !identity_matches
            && observed >= 0
            && start.is_some()
            && until.is_some_and(|at| observed < at)
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn public_explicit_settlement_requires_the_current_live_fence() {
    let fault: u8 = kani::any();
    let complete: bool = kani::any();
    let requested = if complete {
        Outcome::Complete
    } else {
        Outcome::Partial
    };
    let marker: u8 = kani::any();
    let (token, partial) = cursor_fixture(marker);
    assert_eq!(
        explicit_settlement_fence(fault, requested, token, partial),
        Ok(())
    );
    kani::cover!(fault == 0 && complete && marker == 0);
    kani::cover!(fault == 0 && complete && marker == 1);
    kani::cover!(fault == 0 && complete && partial);
    kani::cover!(fault == 0 && !complete && !partial);
    kani::cover!(fault == 0 && !complete && partial);
    kani::cover!(fault == 1);
    kani::cover!(fault == 2);
    kani::cover!(fault == 3);
    kani::cover!(fault == 4);
    kani::cover!(fault == 5);
    kani::cover!(fault == 6);
    kani::cover!(fault == 7);
    kani::cover!(fault == 8);
    kani::cover!(fault == 9);
}

fn explicit_settlement_fence(
    fault: u8,
    requested: Outcome,
    token: &[u8],
    partial: bool,
) -> Result<(), SweepError> {
    let mut queue = QueueState::new(SWEEP, 1, 0)?;
    queue.seed_with_token(
        ScopeIdentity::new(A.to_vec(), vec![7], vec![8])?,
        Some(token.to_vec()),
    )?;
    assert_eq!(claim(&mut queue, A, 0, 1)?, Some(FIRST_CLAIM));
    assert_eq!(
        claim(&mut queue, A, 1, 1)?,
        Some(Claim {
            generation: 2,
            until_ms: 2,
        })
    );
    let mut fence = lease(A, 2, Some(token));
    fence.bindings = &[7];
    fence.context = &[8];
    match fault {
        1 => fence.generation = 1,
        2 => fence.token = None,
        3 => fence.token = Some(&[0]),
        4 => fence.scope = B,
        5 => fence.sweep = B,
        6 => fence.bindings = &[],
        7 => fence.context = &[],
        _ => {}
    }
    let (observed, expected) = match fault {
        1..=7 => (1, Err(SweepError::Stale)),
        8 => (2, Err(SweepError::Stale)),
        9 => (-1, Err(SweepError::Clock)),
        _ if partial && requested == Outcome::Complete => (1, Err(SweepError::Stale)),
        _ => (1, Ok(())),
    };
    let result = match requested {
        Outcome::Complete => settle_complete(&mut queue, A, fence, observed),
        Outcome::Partial => settle_partial(&mut queue, A, fence, observed),
    };
    assert_eq!(result, expected);
    let active = expected.is_err();
    assert_eq!(
        scope_view(&queue, A)?,
        (
            2,
            Some(token),
            active.then_some(2),
            &[][..],
            (!active).then_some(requested),
        )
    );
    let state = queue.scope(A).ok_or(SweepError::Stale)?;
    assert_eq!(state.claimed_at_ms(), active.then_some(1));
    assert_eq!((state.bindings(), state.context()), (&[7][..], &[8][..]));
    assert!(!state.prefix_complete());
    assert_eq!(claimable(state, 2), active);
    assert_eq!(queue.history_len(), 0);
    assert_eq!(queue.logical_bytes(), 3 + token.len());
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn public_explicit_completion_restores_the_cursor_and_prefix() {
    let seeded: bool = kani::any();
    if seeded {
        assert_eq!(explicit_completion_round_trip(Some(&[5])), Ok(()));
    } else {
        assert_eq!(explicit_completion_round_trip(None), Ok(()));
    }
    kani::cover!(seeded);
    kani::cover!(!seeded);
}

fn explicit_completion_round_trip(initial: Option<&[u8]>) -> Result<(), SweepError> {
    let mut queue = QueueState::new(SWEEP, 1, 1)?;
    queue.seed_with_token(identity(A)?, initial.map(<[u8]>::to_vec))?;
    assert_eq!(claim(&mut queue, A, 0, 1)?, Some(FIRST_CLAIM));
    let digest = [9; 32];
    let history = [digest];
    let next = Some(&[1][..]);
    let mut page = continuation(A, 1, initial, digest);
    page.keep_ms = Some(1);
    assert_eq!(
        commit(&mut queue, A, page),
        Ok(Committed {
            repeated: false,
            held_until_ms: Some(2),
        })
    );
    assert_eq!(
        settle_complete(&mut queue, A, lease(A, 1, initial), 1),
        Err(SweepError::Stale)
    );
    assert_eq!(
        scope_view(&queue, A)?,
        (1, next, Some(2), history.as_slice(), None)
    );
    assert_eq!(settle_complete(&mut queue, A, lease(A, 1, next), 1), Ok(()));
    let settled = (1, next, None, history.as_slice(), Some(Outcome::Complete));
    assert_eq!(scope_view(&queue, A)?, settled);
    assert_eq!(
        queue.scope(A).ok_or(SweepError::Stale)?.prefix_complete(),
        initial.is_none()
    );

    let scopes = BTreeSet::from([A]);
    let mut queue = checked_restore(queue, 1, 1, &scopes)?;
    assert_eq!(scope_view(&queue, A)?, settled);
    assert_eq!(
        settle_partial(&mut queue, A, lease(A, 1, next), 1),
        Err(SweepError::Stale)
    );
    assert_eq!(claim(&mut queue, A, 2, 1), Ok(None));
    assert_eq!(scope_view(&queue, A)?, settled);
    let state = queue.scope(A).ok_or(SweepError::Stale)?;
    assert_eq!(state.claimed_at_ms(), None);
    assert_eq!(state.prefix_complete(), initial.is_none());
    assert_eq!(queue.history_len(), 1);
    assert_eq!(queue.logical_bytes(), 34);
    Ok(())
}

#[kani::proof]
fn later_of_is_exact_maximum() {
    let fresh: i64 = kani::any();
    let past: i64 = kani::any();
    let later = later_of(fresh, past);
    assert!(later >= fresh && later >= past);
    assert!(later == fresh || later == past);
    assert_eq!(later, if fresh > past { fresh } else { past });
    kani::cover!(fresh > past);
    kani::cover!(past >= fresh);
}

#[kani::proof]
fn decide_enforces_page_lease_and_bound_contract() {
    let input = Input {
        done: kani::any(),
        token_len: optional_token_len(),
        digest_present: kani::any(),
        observed_at_ms: kani::any(),
        claimed_at_ms: optional_i64(),
        lease_until_ms: optional_i64(),
        identity_matches: kani::any(),
        keep_ms: optional_i64(),
        repeated: kani::any(),
        history_len: kani::any(),
        max_tokens: kani::any(),
    };
    let shape = input.done == input.token_len.is_none() && input.done != input.digest_present;
    let token_fits = input.token_len.is_none_or(|len| len <= MAX_TOKEN_BYTES);
    let terminal = input.done || input.repeated;
    let record = !terminal;
    let unexpired = input.identity_matches
        && input.claimed_at_ms.is_some()
        && input
            .lease_until_ms
            .is_some_and(|until| input.observed_at_ms < until);
    let before_claim = input
        .claimed_at_ms
        .is_some_and(|at| input.observed_at_ms < at);
    kani::assume(input.history_len <= input.max_tokens);
    kani::assume(match (input.claimed_at_ms, input.lease_until_ms) {
        (None, None) => true,
        (Some(claimed), Some(until)) => claimed >= 0 && claimed < until,
        _ => false,
    });
    kani::assume(!input.repeated || (input.digest_present && input.history_len > 0));
    let (marker, fenced) = symbolic_cursor_marker();
    let result = decide(input, marker);
    kani::cover!(input.history_len == input.max_tokens);
    kani::cover!(input.history_len < input.max_tokens);
    kani::cover!(
        result == Err(Refusal::HistoryLimit) && input.history_len == input.max_tokens && !terminal
    );
    kani::cover!(input.claimed_at_ms.is_none() && input.lease_until_ms.is_none());
    kani::cover!(input.claimed_at_ms.is_some());
    kani::cover!(input.repeated && input.digest_present && input.history_len > 0);
    kani::cover!(!input.repeated && input.digest_present && input.history_len == 0);
    let live = input.observed_at_ms >= 0 && unexpired;
    let interval_valid = input.keep_ms.is_none_or(|keep| keep >= 1);
    let deadline_fits = terminal
        || input.keep_ms.is_none_or(|keep| {
            input.observed_at_ms.checked_add(keep).is_some()
                && input.lease_until_ms != Some(i64::MAX)
        });
    let history_fits = !record || input.history_len < input.max_tokens;
    kani::cover!(result.is_ok() && before_claim && input.done);
    kani::cover!(result.is_ok() && before_claim && input.repeated && !input.done);
    kani::cover!(result.is_ok() && !before_claim && input.done);
    kani::cover!(result.is_ok() && !before_claim && input.repeated && !input.done);
    let refusal = match () {
        _ if !shape => Some(Refusal::Shape),
        _ if !token_fits => Some(Refusal::TokenBytes),
        _ if input.observed_at_ms < 0 => Some(Refusal::Clock),
        _ if !unexpired || fenced => Some(Refusal::Stale),
        _ if !interval_valid => Some(Refusal::Interval),
        _ if !deadline_fits => Some(Refusal::Deadline),
        _ if !history_fits => Some(Refusal::HistoryLimit),
        _ => None,
    };
    assert_eq!(result.as_ref().err().copied(), refusal);
    kani::cover!(result == Err(Refusal::Shape) && input.claimed_at_ms.is_none());
    kani::cover!(result == Err(Refusal::Shape) && live && fenced);
    kani::cover!(result == Err(Refusal::TokenBytes) && !unexpired);
    kani::cover!(result == Err(Refusal::Clock) && fenced);
    kani::cover!(result == Err(Refusal::Stale) && !unexpired);
    kani::cover!(
        result == Err(Refusal::Stale) && live && matches!(marker, CursorMarker::Flag(true))
    );
    kani::cover!(
        result == Err(Refusal::Stale) && live && matches!(marker, CursorMarker::Malformed)
    );
    kani::cover!(result == Err(Refusal::Stale) && live && fenced && !interval_valid);
    kani::cover!(result == Err(Refusal::Deadline) && input.lease_until_ms == Some(i64::MAX));
    kani::cover!(result.is_ok() && matches!(marker, CursorMarker::Unmarked));
    kani::cover!(result.is_ok() && matches!(marker, CursorMarker::Flag(false)));
    if let Ok(decision) = result {
        assert_eq!(decision.record_digest, record);
        assert_eq!(decision.repeated, input.repeated);
        assert_admitted_action(input, decision.action);
    }
}

fn assert_admitted_action(input: Input, action: Action) {
    match action {
        Action::Finish(settlement) => {
            assert!(input.done || input.repeated);
            assert_eq!(settlement == Outcome::Partial, input.repeated);
            kani::cover!(settlement == Outcome::Partial && !input.done);
            kani::cover!(settlement == Outcome::Complete && input.done);
        }
        Action::Hold(held) => {
            assert!(!input.done && !input.repeated && input.keep_ms.is_some());
            let current = input.lease_until_ms.unwrap_or(0);
            let keep = input.keep_ms.unwrap_or(0);
            let fresh = i128::from(input.observed_at_ms) + i128::from(keep);
            let past_old = i128::from(current) + 1;
            assert_eq!(i128::from(held), fresh.max(past_old));
            kani::cover!(fresh > past_old);
            kani::cover!(past_old >= fresh);
        }
        Action::Ready => {
            assert!(!input.done && !input.repeated && input.keep_ms.is_none());
            kani::cover!(input.keep_ms.is_none() && !input.done && !input.repeated);
        }
    }
}

#[kani::proof]
#[kani::unwind(40)]
fn public_empty_page_commit_stores_the_actual_successor() {
    let len: usize = kani::any();
    kani::assume(len <= 2);
    let byte: u8 = kani::any();
    let spare: bool = kani::any();
    assert_eq!(public_empty_page(len, byte, spare), Ok(()));
    kani::cover!(len == 0 && spare);
    kani::cover!(len == 2 && spare);
    kani::cover!(len == 2 && !spare);
}

fn public_empty_page(len: usize, byte: u8, spare: bool) -> Result<(), SweepError> {
    let mut queue = QueueState::new(SWEEP, 1, 4)?;
    queue.seed_scope(identity(A)?)?;
    assert_eq!(
        claim(&mut queue, A, 0, 1)?,
        Some(Claim {
            generation: 1,
            until_ms: 1,
        })
    );
    let mut token = Vec::with_capacity(if spare { 8 } else { len });
    token.resize(len, byte);
    let page = Page {
        lease: lease(A, 1, None),
        observed_at_ms: 0,
        next_token: Some(token),
        continuation_digest: Some([9; 32]),
        done: false,
        keep_ms: None,
    };
    let result = commit(&mut queue, A, page);
    assert_eq!(
        result,
        Ok(Committed {
            repeated: false,
            held_until_ms: None,
        })
    );
    let state = queue.scope(A).ok_or(SweepError::Stale)?;
    assert_eq!(state.token(), [byte; 2].get(..len));
    assert!(
        state
            .token
            .as_ref()
            .is_some_and(|token| token.capacity() <= 2 * len)
    );
    assert_eq!(state.claimed_at_ms, None);
    assert_eq!(state.outcome(), None);
    assert_eq!(state.history(), &[[9; 32]]);
    assert_eq!(state.until_ms(), None);
    assert_eq!(queue.history_len(), 1);
    assert!(claimable(state, 0));
    assert_eq!(
        claim(&mut queue, A, 0, 1)?,
        Some(Claim {
            generation: 2,
            until_ms: 1,
        })
    );
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn actual_commit_fences_partial_cursor_before_full_history_rejection() {
    let marker: u8 = kani::any();
    let (cursor, partial) = cursor_fixture(marker);
    let missing_scope: bool = kani::any();
    let scope = if missing_scope { C } else { A };
    let has_next: bool = kani::any();
    let has_digest: bool = kani::any();
    let well_shaped = has_next && has_digest;
    let error = if !well_shaped {
        SweepError::Shape
    } else if missing_scope || partial {
        SweepError::Stale
    } else {
        SweepError::HistoryLimit
    };
    assert_eq!(
        full_history_cursor_rejection(cursor, scope, has_next, has_digest, error),
        Ok(())
    );
    kani::cover!(missing_scope && !has_next && !has_digest);
    kani::cover!(missing_scope && well_shaped);
    kani::cover!(!missing_scope && partial && !has_next && !has_digest);
    kani::cover!(!missing_scope && partial && !has_next && has_digest);
    kani::cover!(!missing_scope && partial && has_next && !has_digest);
    kani::cover!(!missing_scope && partial && well_shaped);
    kani::cover!(!missing_scope && marker == 0 && well_shaped);
    kani::cover!(!missing_scope && marker == 1 && well_shaped);
    kani::cover!(!missing_scope && marker == 3 && well_shaped);
}

fn cursor_fixture(marker: u8) -> (&'static [u8], bool) {
    match marker {
        0 => (&[0xa0], false),
        1 => (
            &[
                0xa3, 0x19, 0xff, 0xfa, 1, 0x19, 0xff, 0xfc, 0x41, 0xa0, 0x19, 0xff, 0xfd, 0xf4,
            ],
            false,
        ),
        2 => (
            &[
                0xa3, 0x19, 0xff, 0xfa, 1, 0x19, 0xff, 0xfc, 0x41, 0xa0, 0x19, 0xff, 0xfd, 0xf5,
            ],
            true,
        ),
        3 => (&[0xa1, 0x19, 0xff, 0xfd, 0xf4], true),
        _ => (&[], false),
    }
}

fn full_history_cursor_rejection(
    cursor: &[u8],
    scope: &[u8],
    has_next: bool,
    has_digest: bool,
    error: SweepError,
) -> Result<(), SweepError> {
    let digest = [9; 32];
    let mut queue = queue_with_full_history(cursor, digest)?;
    let before = queue.checkpoint_digest();
    let page = Page {
        lease: lease(scope, 2, Some(cursor)),
        observed_at_ms: 0,
        next_token: has_next.then(|| vec![2]),
        continuation_digest: has_digest.then_some([10; 32]),
        done: false,
        keep_ms: None,
    };
    let child = Seed {
        identity: identity(B)?,
        token: Some(vec![7]),
    };
    assert_eq!(
        commit_with_children(&mut queue, scope, page, vec![child]),
        Err(error)
    );
    assert_eq!(queue.checkpoint_digest(), before);
    assert!(queue.scope(B).is_none());
    assert!(queue.scope(C).is_none());
    assert_eq!(queue.history_len(), 1);
    assert_eq!(queue.logical_bytes(), A.len() + cursor.len() + digest.len());
    assert_eq!(
        scope_view(&queue, A)?,
        (2, Some(cursor), Some(1), &[digest][..], None)
    );
    assert_eq!(
        queue.scope(A).ok_or(SweepError::Stale)?.claimed_at_ms(),
        Some(0)
    );
    Ok(())
}

fn queue_with_full_history(
    cursor: &[u8],
    digest: [u8; 32],
) -> Result<QueueState<'static>, SweepError> {
    let mut queue = QueueState::new(SWEEP, 2, 1)?;
    queue.seed_scope(identity(A)?)?;
    assert_eq!(claim(&mut queue, A, 0, 1)?, Some(FIRST_CLAIM));
    let page = Page {
        lease: lease(A, 1, None),
        observed_at_ms: 0,
        next_token: Some(cursor.to_vec()),
        continuation_digest: Some(digest),
        done: false,
        keep_ms: None,
    };
    assert_eq!(commit(&mut queue, A, page), Ok(READY_RECEIPT));
    assert_eq!(queue.history_len(), 1);
    assert_eq!(
        claim(&mut queue, A, 0, 1)?.map(|grant| grant.generation),
        Some(2)
    );
    Ok(queue)
}

#[kani::proof]
#[kani::unwind(40)]
fn public_empty_page_admits_exact_token_bound_and_rejects_one_past() {
    let oversized: bool = kani::any();
    assert_eq!(public_empty_page_at_bound(oversized), Ok(()));
    kani::cover!(!oversized);
    kani::cover!(oversized);
}

fn public_empty_page_at_bound(oversized: bool) -> Result<(), SweepError> {
    const LAST: usize = MAX_TOKEN_BYTES - 1;

    let mut queue = QueueState::new(SWEEP, 1, 1)?;
    queue.seed_scope(identity(A)?)?;
    assert_eq!(claim(&mut queue, A, 0, 1)?, Some(FIRST_CLAIM));
    let last_byte: u8 = kani::any();
    let next = if oversized {
        vec![0_u8; MAX_TOKEN_BYTES + 1]
    } else {
        let mut next = vec![0_u8; MAX_TOKEN_BYTES];
        *next.last_mut().ok_or(SweepError::TokenBytes)? = last_byte;
        next
    };
    let digest = [9; 32];
    let result = commit(
        &mut queue,
        A,
        Page {
            lease: lease(A, 1, None),
            observed_at_ms: 0,
            next_token: Some(next),
            continuation_digest: Some(digest),
            done: false,
            keep_ms: None,
        },
    );
    let state = queue.scope(A).ok_or(SweepError::Stale)?;
    assert_eq!(state.outcome(), None);
    assert_eq!(state.generation(), 1);
    if oversized {
        assert_eq!(result, Err(SweepError::TokenBytes));
        assert!(state.token().is_none());
        assert!(state.history().is_empty());
        assert_eq!(state.until_ms(), Some(1));
        assert_eq!(queue.history_len(), 0);
    } else {
        assert_eq!(result, Ok(READY_RECEIPT));
        let token = state.token().ok_or(SweepError::Stale)?;
        assert_eq!(token.len(), MAX_TOKEN_BYTES);
        let index: usize = kani::any();
        kani::assume(index < MAX_TOKEN_BYTES);
        let expected = if index == LAST { last_byte } else { 0 };
        assert_eq!(token.get(index).copied(), Some(expected));
        assert_eq!(state.history(), &[digest]);
        assert_eq!(state.until_ms(), None);
        assert_eq!(queue.history_len(), 1);
        kani::cover!(index == 0);
        kani::cover!(index == LAST && last_byte != 0);
    }
    Ok(())
}

#[kani::proof]
#[kani::unwind(4)]
fn empty_page_schedules_next_token_within_bound() {
    let len: usize = kani::any();
    kani::assume(len <= 2);
    let keep = optional_i64();
    let (marker, fenced) = symbolic_cursor_marker();
    let input = empty_page_input(len, keep);
    let result = decide(input, marker).map(|decision| decision.action);
    let effects = plan_commit(input, Some(vec![7_u8; len]), marker);
    let expected = match keep {
        _ if fenced => Err(Refusal::Stale),
        None => Ok(Action::Ready),
        Some(value) if value < 1 => Err(Refusal::Interval),
        Some(value) => Ok(Action::Hold(value.max(2))),
    };
    assert_eq!(result, expected);
    assert_eq!(effects.as_ref().err().copied(), expected.err());
    if let Ok(effects) = effects {
        assert_eq!(effects.next.as_deref(), [7_u8; 2].get(..len));
        assert_eq!(effects.outcome, None);
        assert!(!effects.receipt.repeated);
        assert_eq!(
            effects.receipt.held_until_ms,
            keep.map(|value| value.max(2))
        );
        assert_eq!(effects.claimed_at_ms, keep.map(|_| 0));
    }
    kani::cover!(
        result == Ok(Action::Ready) && len == 0 && matches!(marker, CursorMarker::Unmarked)
    );
    kani::cover!(
        matches!(result, Ok(Action::Hold(_)))
            && len == 2
            && matches!(marker, CursorMarker::Flag(false))
    );
    kani::cover!(result == Err(Refusal::Interval));
    kani::cover!(result == Err(Refusal::Stale) && keep.is_none());
}

#[kani::proof]
fn empty_page_admits_exact_token_bound_and_rejects_one_past() {
    let adjacent: bool = kani::any();
    let len = if adjacent {
        MAX_TOKEN_BYTES + 1
    } else {
        MAX_TOKEN_BYTES
    };
    if adjacent {
        let input = empty_page_input(len, optional_i64());
        assert_eq!(
            decide(input, CursorMarker::Unmarked),
            Err(Refusal::TokenBytes)
        );
    } else {
        let accepted = decide(empty_page_input(len, None), CursorMarker::Unmarked);
        assert_eq!(
            accepted.map(|decision| (decision.action, decision.record_digest)),
            Ok((Action::Ready, true))
        );
    }
    kani::cover!(adjacent);
    kani::cover!(!adjacent);
}

#[kani::proof]
fn claim_grants_next_generation_only_when_claimable() {
    let before: i64 = kani::any();
    let start = optional_i64();
    let until = optional_i64();
    let outcome = optional_outcome();
    let now: i64 = kani::any();
    let lease: i64 = kani::any();
    kani::assume(before >= 0);
    kani::assume(match (start, until, outcome) {
        (None, None, None) => true,
        (Some(start), Some(until), None) => before > 0 && start >= 0 && start < until,
        (None, None, Some(_)) => before > 0,
        _ => false,
    });
    kani::cover!(before == 0 && start.is_none() && until.is_none() && outcome.is_none());
    kani::cover!(before > 0 && start.is_none() && until.is_none() && outcome.is_none());
    kani::cover!(before > 0 && start.is_some() && until.is_some() && outcome.is_none());
    kani::cover!(before > 0 && start.is_none() && until.is_none() && outcome.is_some());
    let ready = outcome.is_none() && until.is_none_or(|end| now >= end);
    assert_eq!(ready_for_claim(outcome, until, now), now >= 0 && ready);
    let deadline = i128::from(now) + i128::from(lease);
    let (mut claimed_at, mut expires_at, mut generation) = (start, until, before);
    let result = apply_claim(
        outcome,
        &mut claimed_at,
        &mut expires_at,
        &mut generation,
        now,
        lease,
    );
    let expected = if now < 0 {
        Err(Refusal::Clock)
    } else if lease < 1 {
        Err(Refusal::Interval)
    } else if deadline > i128::from(i64::MAX) {
        Err(Refusal::Deadline)
    } else if !ready {
        Ok(None)
    } else if before == i64::MAX {
        Err(Refusal::Generation)
    } else {
        Ok(Some(Claim {
            generation: before + 1,
            until_ms: i64::try_from(deadline).expect("bounded deadline"),
        }))
    };
    assert_eq!(result, expected);
    let state = if let Ok(Some(grant)) = expected {
        (Some(now), Some(grant.until_ms), grant.generation)
    } else {
        (start, until, before)
    };
    assert_eq!((claimed_at, expires_at, generation), state);
    kani::cover!(matches!(result, Ok(Some(_))) && before == 0);
    kani::cover!(matches!(result, Ok(Some(_))) && before == i64::MAX - 1);
    kani::cover!(
        result == Err(Refusal::Generation)
            && before == i64::MAX
            && ready
            && lease >= 1
            && deadline <= i128::from(i64::MAX)
    );
    kani::cover!(result == Ok(None) && outcome.is_some());
    kani::cover!(
        result == Ok(None) && outcome.is_none() && until.is_some_and(|end| now >= 0 && now < end)
    );
    kani::cover!(
        result == Err(Refusal::Deadline) && outcome.is_some() && now == i64::MAX && lease == 1
    );
    kani::cover!(
        result == Err(Refusal::Deadline)
            && outcome.is_none()
            && start.is_some()
            && until == Some(i64::MAX)
            && now == i64::MAX - 1
            && lease == 2
    );
}

#[kani::proof]
#[kani::unwind(40)]
fn repeated_continuation_finishes_partial_and_blocks_claim() {
    let digest: [u8; 32] = kani::any();
    let observed: i64 = kani::any();
    let keep = optional_i64();
    assert_eq!(repeated_continuation(digest, observed, keep), Ok(()));
    kani::cover!(observed < 0);
    kani::cover!(observed == 0);
    kani::cover!(observed == 1);
    kani::cover!(observed == 2);
    kani::cover!(observed == 3);
    kani::cover!(observed == 4);
    kani::cover!(observed > 4);
    kani::cover!(keep.is_some_and(|value| value < 1));
    kani::cover!(keep.is_some_and(|value| value >= 1));
    kani::cover!(keep.is_none());
}

fn repeated_continuation(
    digest: [u8; 32],
    observed: i64,
    keep: Option<i64>,
) -> Result<(), SweepError> {
    let mut source = QueueState::new(SWEEP, 1, 1)?;
    source.seed_scope(identity(A)?)?;
    assert_eq!(
        claim(&mut source, A, 2, 2)?,
        Some(Claim {
            generation: 1,
            until_ms: 4,
        })
    );
    let mut first = continuation(A, 1, None, digest);
    first.observed_at_ms = 2;
    first.keep_ms = Some(1);
    assert_eq!(commit(&mut source, A, first)?.held_until_ms, Some(5));
    let scopes = BTreeSet::from([&A[..]]);
    let mut queue = checked_restore(source, 1, 1, &scopes)?;
    let state = queue.scope(A).ok_or(SweepError::Stale)?;
    assert_eq!(state.claimed_at_ms(), Some(2));
    assert_eq!(state.until_ms(), Some(5));
    assert_eq!(state.token(), Some(&[1][..]));
    assert_eq!(state.history(), &[digest]);

    let mut repeated = continuation(A, 1, Some(&[1]), digest);
    repeated.observed_at_ms = observed;
    repeated.keep_ms = keep;
    let result = commit(&mut queue, A, repeated);
    match (observed, result) {
        (at, Err(SweepError::Clock)) if at < 0 => {
            assert_eq!(
                scope_view(&queue, A)?,
                (1, Some(&[1][..]), Some(5), &[digest], None)
            );
        }
        (at, Err(SweepError::Stale)) if at >= 5 => {
            assert_eq!(
                scope_view(&queue, A)?,
                (1, Some(&[1][..]), Some(5), &[digest], None)
            );
        }
        (0..5, Err(SweepError::Interval)) if keep.is_some_and(|value| value < 1) => {
            assert_eq!(
                scope_view(&queue, A)?,
                (1, Some(&[1][..]), Some(5), &[digest], None)
            );
        }
        (0..5, Ok(receipt)) if keep.is_none_or(|value| value >= 1) => {
            assert_eq!(receipt, REPEATED_RECEIPT);
            assert_eq!(
                scope_view(&queue, A)?,
                (1, None, None, &[digest][..], Some(Outcome::Partial))
            );
            assert_eq!(claim(&mut queue, A, observed, 1), Ok(None));
            assert_eq!(
                commit(&mut queue, A, terminal(lease(A, 1, None), observed)),
                Err(SweepError::Stale)
            );
            assert_eq!(
                queue.scope(A).ok_or(SweepError::Stale)?.outcome(),
                Some(Outcome::Partial)
            );
        }
        _ => assert!(false),
    }
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn terminal_page_settles_complete_and_releases_lease() {
    let observed: i64 = kani::any();
    kani::assume(observed >= 0 && observed < i64::MAX);
    assert_eq!(terminal_page(observed), Ok(()));
    kani::cover!(observed == 0);
    kani::cover!(observed == i64::MAX - 1);
}

fn terminal_page(observed: i64) -> Result<(), SweepError> {
    let mut queue = QueueState::new(SWEEP, 1, 0)?;
    queue.seed_scope(identity(A)?)?;
    assert_eq!(
        claim(&mut queue, A, observed, i64::MAX - observed)?,
        Some(Claim {
            generation: 1,
            until_ms: i64::MAX,
        })
    );
    let result = commit(&mut queue, A, terminal(lease(A, 1, None), observed));
    assert_eq!(result, Ok(READY_RECEIPT));
    assert_eq!(claim(&mut queue, A, i64::MAX, 1), Err(SweepError::Deadline));
    let state = queue.scope(A).ok_or(SweepError::Stale)?;
    assert_eq!(state.outcome(), Some(Outcome::Complete));
    assert!(state.token().is_none());
    assert!(state.claimed_at_ms.is_none());
    assert!(state.until_ms().is_none());
    assert!(!claimable(state, observed));
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn checked_restore_compacts_inflated_checkpoint_capacities() {
    let mut source = match QueueState::new(SWEEP, 1, 1) {
        Ok(queue) => queue,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let identity = match ScopeIdentity::new(A.to_vec(), vec![7], vec![8]) {
        Ok(identity) => identity,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert_eq!(source.seed_scope(identity), Ok(()));
    assert_eq!(claim(&mut source, A, 0, 1), Ok(Some(FIRST_CLAIM)));
    let mut page = continuation(A, 1, None, [9; 32]);
    page.lease.bindings = &[7];
    page.lease.context = &[8];
    assert_eq!(commit(&mut source, A, page), Ok(READY_RECEIPT));
    let scopes = BTreeSet::from([&A[..]]);
    let manifest = RestoreManifest {
        scopes: &scopes,
        history_len: source.history_len(),
        logical_bytes: source.logical_bytes(),
        digest: source.checkpoint_digest(),
    };
    let checkpoints = source.into_scopes().map(|mut checkpoint| {
        checkpoint.identity.scope = inflated_capacity(checkpoint.identity.scope);
        checkpoint.identity.bindings = inflated_capacity(checkpoint.identity.bindings);
        checkpoint.identity.context = inflated_capacity(checkpoint.identity.context);
        checkpoint.token = checkpoint.token.map(inflated_capacity);
        checkpoint.history = inflated_capacity(checkpoint.history);
        checkpoint
    });
    let restored = QueueState::restore_checked(
        SWEEP,
        QueueLimits::new(1, 1, manifest.logical_bytes),
        manifest,
        checkpoints,
    );
    assert!(restored.is_ok());
    let restored = match restored {
        Ok(queue) => queue,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mut checkpoints = restored.into_scopes();
    let Some(checkpoint) = checkpoints.next() else {
        assert!(false);
        return;
    };
    for (bytes, expected) in [
        (&checkpoint.identity.scope, &A[..]),
        (&checkpoint.identity.bindings, &[7][..]),
        (&checkpoint.identity.context, &[8][..]),
    ] {
        assert_eq!(bytes.as_slice(), expected);
        assert!(bytes.capacity() <= 2 * bytes.len());
    }
    let Some(token) = checkpoint.token else {
        assert!(false);
        return;
    };
    assert_eq!(token.as_slice(), &[1]);
    assert!(token.capacity() <= 2 * token.len());
    assert_eq!(checkpoint.history.as_slice(), &[[9; 32]]);
    assert!(checkpoint.history.capacity() <= 2 * checkpoint.history.len());
    assert!(checkpoints.next().is_none());
}

#[kani::proof]
#[kani::unwind(40)]
fn restored_two_scope_history_checks_capacity_and_replay() {
    let a: u8 = kani::any();
    let b: u8 = kani::any();
    let candidate: u8 = kani::any();
    let fits: bool = kani::any();
    assert_eq!(restore_and_replay(a, b, candidate, fits), Ok(()));
    kani::cover!(!fits);
    kani::cover!(fits && a == b && candidate == b);
    kani::cover!(fits && a != b && candidate == a);
}

fn restore_and_replay(a: u8, b: u8, candidate: u8, fits: bool) -> Result<(), SweepError> {
    let mut initial = QueueState::new(SWEEP, 2, 2)?;
    for (scope, digest) in [(A, a), (B, b)] {
        initial.seed_scope(identity(scope)?)?;
        assert_eq!(
            claim(&mut initial, scope, 0, 1)?.map(|claim| claim.generation),
            Some(1)
        );
        let receipt = commit(
            &mut initial,
            scope,
            continuation(scope, 1, None, [digest; 32]),
        )?;
        assert!(!receipt.repeated);
    }
    let limit = if fits { 2 } else { 1 };
    let scopes = BTreeSet::from([&A[..], &B[..]]);
    let restored = checked_restore(initial, 2, limit, &scopes);
    if !fits {
        assert!(matches!(restored, Err(SweepError::HistoryLimit)));
        return Ok(());
    }
    let mut queue = restored?;
    assert_eq!(queue.history_len(), 2);
    assert_eq!(
        claim(&mut queue, B, 0, 3)?.map(|claim| claim.generation),
        Some(2)
    );
    let mut stale_fence = continuation(B, 1, None, [b; 32]);
    stale_fence.observed_at_ms = 1;
    assert_eq!(commit(&mut queue, B, stale_fence), Err(SweepError::Stale));
    let live: ScopeView<'_> = (2, Some(&[1][..]), Some(3), &[[b; 32]], None);
    assert_eq!(scope_view(&queue, B)?, live);
    let mut expired = continuation(B, 2, Some(&[1]), [candidate; 32]);
    expired.observed_at_ms = 3;
    assert_eq!(commit(&mut queue, B, expired), Err(SweepError::Stale));
    assert_eq!(scope_view(&queue, B)?, live);
    let mut page = continuation(B, 2, Some(&[1]), [candidate; 32]);
    page.observed_at_ms = 2;
    let result = commit(&mut queue, B, page);
    if candidate == b {
        assert_eq!(
            result,
            Ok(Committed {
                repeated: true,
                held_until_ms: None,
            })
        );
    } else {
        assert_eq!(result, Err(SweepError::HistoryLimit));
        let state = queue.scope(B).ok_or(SweepError::Stale)?;
        assert_eq!(state.outcome(), None);
        assert_eq!(state.token(), Some(&[1][..]));
        assert_eq!(state.until_ms(), Some(3));
        let mut retry = continuation(B, 2, Some(&[1]), [b; 32]);
        retry.observed_at_ms = 2;
        let retry = commit(&mut queue, B, retry)?;
        assert!(retry.repeated);
    }
    assert_eq!(queue.history_len(), 2);
    assert_eq!(
        queue.scope(A).ok_or(SweepError::Stale)?.history(),
        &[[a; 32]]
    );
    let state = queue.scope(B).ok_or(SweepError::Stale)?;
    assert_eq!(state.history(), &[[b; 32]]);
    assert_eq!(state.outcome(), Some(Outcome::Partial));
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn restored_seed_token_fences_first_commit_and_replay() {
    let empty: bool = kani::any();
    let malformed: bool = kani::any();
    let token: &[u8] = if malformed {
        &[0xa1]
    } else if empty {
        &[]
    } else {
        &[1]
    };
    assert_eq!(seed_token_replay(token, malformed), Ok(()));
    kani::cover!(malformed);
    kani::cover!(!malformed && empty);
    kani::cover!(!malformed && !empty);
}

fn seed_token_replay(token: &[u8], malformed: bool) -> Result<(), SweepError> {
    let mut queue = QueueState::new(SWEEP, 2, 1)?;
    queue.seed_with_token(identity(A)?, Some(token.to_vec()))?;
    let scopes = BTreeSet::from([A]);
    let mut queue = checked_restore(queue, 2, 1, &scopes)?;
    assert_eq!(
        scope_view(&queue, A)?,
        (0, Some(token), None, &[][..], None)
    );
    assert_eq!(queue.history_len(), 0);
    assert_eq!(claim(&mut queue, A, 0, 1)?, Some(FIRST_CLAIM));
    let digest = [9; 32];
    assert_eq!(
        commit(&mut queue, A, continuation(A, 1, None, digest)),
        Err(SweepError::Stale)
    );
    assert_eq!(
        scope_view(&queue, A)?,
        (1, Some(token), Some(1), &[][..], None)
    );
    assert_eq!(queue.history_len(), 0);
    let next: &[u8] = &[1, 2];
    let page = Page {
        lease: lease(A, 1, Some(token)),
        observed_at_ms: 0,
        next_token: Some(next.to_vec()),
        continuation_digest: Some(digest),
        done: false,
        keep_ms: None,
    };
    let result = commit(&mut queue, A, page);
    if malformed {
        assert_eq!(result, Err(SweepError::Stale));
        assert_eq!(
            scope_view(&queue, A)?,
            (1, Some(token), Some(1), &[][..], None)
        );
        assert_eq!(queue.history_len(), 0);
        return Ok(());
    }
    assert_eq!(result, Ok(READY_RECEIPT));
    assert_eq!(
        claim(&mut queue, A, 0, 1)?.map(|grant| grant.generation),
        Some(2)
    );
    assert_eq!(
        commit(&mut queue, A, continuation(A, 2, Some(token), digest)),
        Err(SweepError::Stale)
    );
    assert_eq!(
        scope_view(&queue, A)?,
        (2, Some(next), Some(1), &[digest][..], None)
    );
    assert_eq!(queue.history_len(), 1);
    let child = || -> Result<Seed, SweepError> {
        Ok(Seed {
            identity: identity(B)?,
            token: Some(vec![7]),
        })
    };
    assert_eq!(
        commit_with_children(
            &mut queue,
            A,
            continuation(A, 2, Some(next), [8; 32]),
            vec![child()?],
        ),
        Err(SweepError::HistoryLimit)
    );
    assert!(queue.scope(B).is_none());
    assert_eq!(
        scope_view(&queue, A)?,
        (2, Some(next), Some(1), &[digest][..], None)
    );
    assert_eq!(
        commit_with_children(
            &mut queue,
            A,
            continuation(A, 2, Some(next), digest),
            vec![child()?],
        ),
        Ok(REPEATED_RECEIPT)
    );
    assert_eq!(
        scope_view(&queue, A)?,
        (2, None, None, &[digest][..], Some(Outcome::Partial))
    );
    assert_eq!(
        scope_view(&queue, B)?,
        (0, Some(&[7][..]), None, &[][..], None)
    );
    assert_eq!(queue.history_len(), 1);
    Ok(())
}
