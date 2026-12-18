use super::*;

#[kani::proof]
#[kani::unwind(40)]
fn terminal_commit_fences_scope_independently() {
    let wrong_scope: bool = kani::any();
    assert_eq!(terminal_scope_fence(wrong_scope), Ok(()));
    kani::cover!(wrong_scope);
    kani::cover!(!wrong_scope);
}

fn terminal_scope_fence(wrong_scope: bool) -> Result<(), SweepError> {
    let mut queue = QueueState::new(SWEEP, 2, 0)?;
    for scope in [A, B] {
        queue.seed_scope(identity(scope)?)?;
        assert_eq!(claim(&mut queue, scope, 0, 1)?, Some(FIRST_CLAIM));
    }
    let live: ScopeView<'_> = (1, None, Some(1), &[], None);
    let fence = lease(if wrong_scope { B } else { A }, 1, None);
    let result = commit(&mut queue, A, terminal(fence, 0));
    if wrong_scope {
        assert_eq!(result, Err(SweepError::Stale));
        assert_eq!(scope_view(&queue, A)?, live);
    } else {
        assert_eq!(result, Ok(READY_RECEIPT));
        assert_eq!(
            scope_view(&queue, A)?,
            (1, None, None, &[][..], Some(Outcome::Complete))
        );
    }
    assert_eq!(scope_view(&queue, B)?, live);
    assert_eq!(queue.history_len(), 0);
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn public_partial_preserves_history_and_blocks_completion_after_restore() {
    let has_history: bool = kani::any();
    let history: &[[u8; 32]] = if has_history { &[[9; 32]] } else { &[] };
    assert_eq!(partial_round_trip(history), Ok(()));
    kani::cover!(has_history);
    kani::cover!(!has_history);
}

fn leased_partial_target(
    token: &[u8],
    digest: Option<[u8; 32]>,
) -> Result<QueueState<'static>, SweepError> {
    let mut queue = QueueState::new(SWEEP, 1, 1)?;
    queue.seed_with_token(identity(A)?, Some(token.to_vec()))?;
    let start = 0;
    let lease_ms = if digest.is_some() { 2 } else { 3 };
    assert_eq!(
        claim(&mut queue, A, start, lease_ms)?,
        Some(Claim {
            generation: 1,
            until_ms: start + lease_ms,
        })
    );
    if let Some(digest) = digest {
        let mut page = continuation(A, 1, Some(token), digest);
        page.observed_at_ms = 1;
        page.next_token = Some(token.to_vec());
        page.keep_ms = Some(1);
        assert_eq!(
            commit(&mut queue, A, page),
            Ok(Committed {
                repeated: false,
                held_until_ms: Some(3),
            })
        );
    }
    let scopes = BTreeSet::from([A]);
    checked_restore(queue, 1, 1, &scopes)
}

fn partial_round_trip(history: &[[u8; 32]]) -> Result<(), SweepError> {
    let token: &[u8] = &[5];
    let mut queue = leased_partial_target(token, history.first().copied())?;
    let live: ScopeView<'_> = (1, Some(token), Some(3), history, None);
    let expected_claimed_at = if history.is_empty() { Some(0) } else { Some(1) };
    assert_eq!(
        queue.scope(A).ok_or(SweepError::Stale)?.claimed_at_ms,
        expected_claimed_at
    );
    assert_eq!(scope_view(&queue, A)?, live);
    for (scope, at, error) in [
        (A, -1, SweepError::Clock),
        (A, 3, SweepError::Stale),
        (B, 2, SweepError::Stale),
    ] {
        assert_eq!(
            settle_partial(&mut queue, A, lease(scope, 1, Some(token)), at),
            Err(error)
        );
        assert_eq!(scope_view(&queue, A)?, live);
        assert_eq!(queue.history_len(), history.len());
    }
    assert_eq!(
        queue.scope(A).ok_or(SweepError::Stale)?.claimed_at_ms,
        expected_claimed_at
    );
    let bytes = queue.logical_bytes();
    settle_partial(&mut queue, A, lease(A, 1, Some(token)), 2)?;
    let settled: ScopeView<'_> = (1, Some(token), None, history, Some(Outcome::Partial));
    assert_eq!(scope_view(&queue, A)?, settled);
    assert_eq!(queue.scope(A).ok_or(SweepError::Stale)?.claimed_at_ms, None);
    assert_eq!(queue.history_len(), history.len());
    assert_eq!(queue.logical_bytes(), bytes);
    let scopes = BTreeSet::from([A]);
    let mut queue = checked_restore(queue, 1, 1, &scopes)?;
    assert_eq!(scope_view(&queue, A)?, settled);
    assert_eq!(claim(&mut queue, A, 0, 1), Ok(None));
    assert_eq!(
        commit(&mut queue, A, terminal(lease(A, 1, Some(token)), 0)),
        Err(SweepError::Stale)
    );
    assert_eq!(scope_view(&queue, A)?, settled);
    assert_eq!(queue.history_len(), history.len());
    Ok(())
}

#[kani::proof]
#[kani::unwind(40)]
fn children_and_parent_page_commit_atomically() {
    let case: u8 = kani::any();
    let (max_scopes, max_tokens, second, generation, error) = match case {
        0 => (3, 1, A, 1, None),
        1 => (2, 1, A, 1, Some(SweepError::ScopeLimit)),
        2 => (2, 1, B, 1, None),
        3 => (2, 1, C, 1, None),
        4 => (3, 0, A, 1, Some(SweepError::HistoryLimit)),
        _ => (3, 1, A, 0, Some(SweepError::Stale)),
    };
    assert_eq!(
        atomic_children(max_scopes, max_tokens, second, generation, error),
        Ok(())
    );
    kani::cover!(case == 0);
    kani::cover!(case == 1);
    kani::cover!(case == 2);
    kani::cover!(case == 3);
    kani::cover!(case == 4);
    kani::cover!(case > 4);
}

fn atomic_children(
    max_scopes: usize,
    max_tokens: usize,
    second: &[u8],
    generation: i64,
    error: Option<SweepError>,
) -> Result<(), SweepError> {
    let mut queue = QueueState::new(SWEEP, max_scopes, max_tokens)?;
    queue.seed_scope(identity(C)?)?;
    assert_eq!(claim(&mut queue, C, 0, 1)?, Some(FIRST_CLAIM));
    let mut cursor = Vec::with_capacity(8);
    cursor.push(2);
    let children = vec![
        Seed {
            identity: ScopeIdentity::new(B.to_vec(), vec![3], vec![4])?,
            token: Some(cursor),
        },
        Seed {
            identity: identity(second)?,
            token: Some(Vec::new()),
        },
    ];
    let digest = [9; 32];
    let page = continuation(C, generation, None, digest);
    let result = commit_with_children(&mut queue, C, page, children);
    if let Some(error) = error {
        assert_eq!(result, Err(error));
        assert!(queue.scope(A).is_none());
        assert!(queue.scope(B).is_none());
        assert_eq!(scope_view(&queue, C)?, (1, None, Some(1), &[][..], None));
        assert_eq!(queue.history_len(), 0);
        return Ok(());
    }
    assert_eq!(result, Ok(READY_RECEIPT));
    assert_eq!(
        scope_view(&queue, C)?,
        (1, Some(&[1][..]), None, &[digest][..], None)
    );
    if second == A {
        assert_eq!(
            scope_view(&queue, A)?,
            (0, Some(&[][..]), None, &[][..], None)
        );
    } else {
        assert!(queue.scope(A).is_none());
    }
    assert_eq!(
        scope_view(&queue, B)?,
        (0, Some(&[2][..]), None, &[][..], None)
    );
    let child = queue.scope(B).ok_or(SweepError::Stale)?;
    assert!(
        child
            .token
            .as_ref()
            .is_some_and(|bytes| bytes.capacity() <= 2)
    );
    assert_eq!(child.claimed_at_ms, None);
    assert_eq!(child.bindings(), &[3]);
    assert_eq!(child.context(), &[4]);
    assert_eq!(queue.history_len(), 1);
    assert_eq!(claim(&mut queue, B, 0, 1)?, Some(FIRST_CLAIM));
    Ok(())
}

#[kani::proof]
fn settlement_exactly_tracks_repeated() {
    let repeated: bool = kani::any();
    let outcome = settlement_of(repeated);
    assert_eq!(outcome == Outcome::Partial, repeated);
    assert_eq!(outcome == Outcome::Complete, !repeated);
    kani::cover!(outcome == Outcome::Partial);
    kani::cover!(outcome == Outcome::Complete);
}

#[kani::proof]
fn history_admits_exactly_below_limit() {
    let len: usize = kani::any();
    let max: usize = kani::any();
    let admitted = history_has_room(len, max);
    assert_eq!(admitted, len < max);
    kani::cover!(admitted);
    kani::cover!(!admitted);
}
