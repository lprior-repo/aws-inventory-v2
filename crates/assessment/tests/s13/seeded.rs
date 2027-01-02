use super::{
    BINDINGS, CONTEXT, Claim, Committed, D1, D2, MAX_TOKEN_BYTES, OTHER, Outcome, Page,
    QueueLimits, QueueState, SCOPE, SWEEP, ScopeIdentity, SweepError, TestResult, claim, claimable,
    commit, identity, page, queue, snapshot, state,
};
use inventory_assessment::snapshot::s13::{
    LeaseIdentity, RestoreManifest, ScopeCheckpoint, Seed, commit_with_children, settle_complete,
    settle_partial,
};
use std::collections::BTreeSet;

const THIRD: &[u8] = b"third-scope";
const CHILD_TOKEN: &[u8] = b"child-start";

fn seed(scope: &[u8], token: Option<Vec<u8>>) -> Result<Seed, SweepError> {
    Ok(Seed {
        identity: identity(scope)?,
        token,
    })
}

fn released(repeated: bool) -> Committed {
    Committed {
        repeated,
        held_until_ms: None,
    }
}

#[test]
fn initial_token_is_bounded_and_fences_the_first_page_after_restore() -> TestResult {
    let mut queue = QueueState::new(SWEEP, 1, 0)?;
    assert_eq!(
        queue.seed_with_token(identity(SCOPE)?, Some(vec![7; MAX_TOKEN_BYTES + 1])),
        Err(SweepError::TokenBytes)
    );
    assert!(queue.scope(SCOPE).is_none());
    let max = vec![8; MAX_TOKEN_BYTES];
    queue.seed_with_token(identity(SCOPE)?, Some(max.clone()))?;
    let original_bytes = queue.logical_bytes();
    let original_digest = queue.checkpoint_digest();
    queue.seed_with_token(identity(SCOPE)?, Some(Vec::new()))?;
    assert_eq!(queue.logical_bytes(), original_bytes);
    assert_eq!(queue.checkpoint_digest(), original_digest);
    assert_eq!(state(&queue, SCOPE)?.token(), Some(max.as_slice()));
    assert_eq!(state(&queue, SCOPE)?.bindings(), BINDINGS);
    assert_eq!(state(&queue, SCOPE)?.context(), CONTEXT);
    queue.seed_with_token(
        ScopeIdentity::new(SCOPE.to_vec(), b"new".to_vec(), b"other".to_vec())?,
        Some(Vec::new()),
    )?;
    assert_eq!(queue.logical_bytes(), original_bytes);
    assert_eq!(queue.checkpoint_digest(), original_digest);
    assert_eq!(state(&queue, SCOPE)?.token(), Some(max.as_slice()));
    assert_eq!(state(&queue, SCOPE)?.bindings(), BINDINGS);
    assert_eq!(state(&queue, SCOPE)?.context(), CONTEXT);
    let scopes = super::scope_set(&[SCOPE]);
    let mut resolved_queue = super::restore_queue(queue, 1, 0, &scopes)?;
    let seeded = state(&resolved_queue, SCOPE)?;
    assert_eq!(seeded.generation(), 0);
    assert_eq!(seeded.token(), Some(max.as_slice()));
    assert_eq!(seeded.bindings(), BINDINGS);
    assert_eq!(seeded.context(), CONTEXT);
    assert!(claimable(seeded, 0));
    assert_eq!(resolved_queue.history_len(), 0);
    assert_eq!(
        claim(&mut resolved_queue, SCOPE, 0, 10)?,
        Some(Claim {
            generation: 1,
            until_ms: 10,
        })
    );
    let terminal = |cursor| page(1, cursor, 1, None, None, true, None);
    assert_eq!(
        commit(&mut resolved_queue, SCOPE, terminal(None)),
        Err(SweepError::Stale)
    );
    assert_eq!(state(&resolved_queue, SCOPE)?.token(), Some(max.as_slice()));
    assert_eq!(state(&resolved_queue, SCOPE)?.until_ms(), Some(10));
    assert_eq!(
        commit(&mut resolved_queue, SCOPE, terminal(Some(max.as_slice())))?,
        released(false)
    );
    assert_eq!(
        state(&resolved_queue, SCOPE)?.outcome(),
        Some(Outcome::Complete)
    );
    assert_eq!(state(&resolved_queue, SCOPE)?.token(), None);
    Ok(())
}

#[test]
fn empty_and_terminal_pages_admit_seeded_children() -> TestResult {
    for done in [false, true] {
        let mut queue = queue(2, 1)?;
        claim(&mut queue, SCOPE, 0, 10)?.ok_or("expected root claim")?;
        let next = (!done).then_some(b"".as_slice());
        let root = page(1, None, 1, next, (!done).then_some(D1), done, None);
        let child = seed(OTHER, Some(CHILD_TOKEN.to_vec()))?;
        assert_eq!(
            commit_with_children(&mut queue, SCOPE, root, vec![child])?,
            released(false)
        );
        let parent = state(&queue, SCOPE)?;
        assert_eq!(parent.outcome(), done.then_some(Outcome::Complete));
        assert_eq!(parent.token(), next);
        let history: &[_] = if done { &[] } else { &[D1] };
        assert_eq!(parent.history(), history);
        let resolved_child = state(&queue, OTHER)?;
        assert_eq!(
            snapshot(resolved_child),
            (0, Some(CHILD_TOKEN.to_vec()), None, 0, None)
        );
        assert_eq!(
            (resolved_child.bindings(), resolved_child.context()),
            (BINDINGS, CONTEXT)
        );
        assert_eq!(
            claim(&mut queue, OTHER, 1, 10)?.map(|grant| grant.generation),
            Some(1)
        );
        let mut terminal = page(1, Some(CHILD_TOKEN), 2, None, None, true, None);
        terminal.lease.scope = OTHER;
        assert_eq!(commit(&mut queue, OTHER, terminal)?, released(false));
        assert_eq!(state(&queue, OTHER)?.outcome(), Some(Outcome::Complete));
        assert_eq!(queue.history_len(), usize::from(!done));
    }
    Ok(())
}

#[test]
fn partial_settlement_releases_a_live_fence_without_requiring_history() -> TestResult {
    let mut queue = QueueState::new(SWEEP, 1, 0)?;
    queue.seed_with_token(identity(SCOPE)?, Some(Vec::new()))?;
    let lease = || page(1, Some(b""), 0, None, None, true, None).lease;
    let mut unclaimed = lease();
    unclaimed.generation = 0;
    assert_eq!(
        settle_partial(&mut queue, SCOPE, unclaimed, 0),
        Err(SweepError::Stale)
    );
    claim(&mut queue, SCOPE, 0, 10)?.ok_or("expected seeded claim")?;
    let mut wrong_scope = lease();
    wrong_scope.scope = OTHER;
    let mut missing_token = lease();
    missing_token.token = None;
    for (at, fence, expected) in [
        (-1, lease(), SweepError::Clock),
        (10, lease(), SweepError::Stale),
        (9, wrong_scope, SweepError::Stale),
        (9, missing_token, SweepError::Stale),
    ] {
        assert_eq!(settle_partial(&mut queue, SCOPE, fence, at), Err(expected));
        assert_eq!(
            snapshot(state(&queue, SCOPE)?),
            (1, Some(Vec::new()), Some(10), 0, None)
        );
    }
    let bytes = queue.logical_bytes();
    settle_partial(&mut queue, SCOPE, lease(), 9)?;
    let scopes = super::scope_set(&[SCOPE]);
    let mut resolved_queue = super::restore_queue(queue, 1, 0, &scopes)?;
    let terminal = page(1, Some(b""), 9, None, None, true, None);
    assert_eq!(
        commit(&mut resolved_queue, SCOPE, terminal),
        Err(SweepError::Stale)
    );
    assert_eq!(
        settle_partial(&mut resolved_queue, SCOPE, lease(), 9),
        Err(SweepError::Stale)
    );
    assert_eq!(claim(&mut resolved_queue, SCOPE, 10, 10)?, None);
    assert_eq!(
        snapshot(state(&resolved_queue, SCOPE)?),
        (1, Some(Vec::new()), None, 0, Some(Outcome::Partial))
    );
    assert_eq!(resolved_queue.history_len(), 0);
    assert_eq!(resolved_queue.logical_bytes(), bytes);
    Ok(())
}

#[test]
fn child_batch_limit_rejects_one_extra_then_accepts_all_ten_thousand() -> TestResult {
    let mut queue = queue(10_002, 1)?;
    claim(&mut queue, SCOPE, 0, 10)?.ok_or("expected root claim")?;
    let root = || page(1, None, 1, Some(b"next"), Some(D1), false, None);
    let children = |count: u32| {
        (0..count)
            .map(|index| seed(&index.to_be_bytes(), None))
            .collect::<Result<Vec<_>, _>>()
    };
    let before = queue.checkpoint_digest();
    assert_eq!(
        commit_with_children(&mut queue, SCOPE, root(), children(10_001)?),
        Err(SweepError::ChildLimit)
    );
    assert_eq!(queue.checkpoint_digest(), before);
    assert_eq!(
        commit_with_children(&mut queue, SCOPE, root(), children(10_000)?)?,
        released(false)
    );
    assert_eq!(state(&queue, SCOPE)?.token(), Some(&b"next"[..]));
    for index in 0..10_000_u32 {
        assert!(claimable(state(&queue, &index.to_be_bytes())?, 1));
    }
    assert!(queue.scope(&10_000_u32.to_be_bytes()).is_none());
    Ok(())
}

#[test]
fn child_batch_rejection_keeps_parent_fence_and_releases_no_children() -> TestResult {
    let mut queue = queue(3, 1)?;
    claim(&mut queue, SCOPE, 0, 10)?.ok_or("expected root claim")?;
    let next = || page(1, None, 1, Some(b"root-next"), Some(D1), false, Some(1));
    for (children, expected) in [
        (
            vec![
                seed(OTHER, None)?,
                seed(THIRD, None)?,
                seed(b"extra", None)?,
            ],
            SweepError::ScopeLimit,
        ),
        (
            vec![
                seed(OTHER, None)?,
                seed(THIRD, Some(vec![0; MAX_TOKEN_BYTES + 1]))?,
            ],
            SweepError::TokenBytes,
        ),
    ] {
        assert_eq!(
            commit_with_children(&mut queue, SCOPE, next(), children),
            Err(expected)
        );
        assert_eq!(
            snapshot(state(&queue, SCOPE)?),
            (1, None, Some(10), 0, None)
        );
        assert_eq!(queue.history_len(), 0);
        assert!(queue.scope(OTHER).is_none());
        assert!(queue.scope(THIRD).is_none());
        assert!(queue.scope(b"extra").is_none());
    }
    let max = vec![9; MAX_TOKEN_BYTES];
    let children = vec![
        seed(THIRD, Some(max.clone()))?,
        seed(OTHER, Some(Vec::new()))?,
        seed(OTHER, Some(b"ignored-duplicate".to_vec()))?,
        seed(SCOPE, Some(b"ignored-existing".to_vec()))?,
    ];
    assert_eq!(
        commit_with_children(&mut queue, SCOPE, next(), children)?,
        Committed {
            repeated: false,
            held_until_ms: Some(11),
        }
    );
    assert_eq!(state(&queue, SCOPE)?.token(), Some(b"root-next".as_slice()));
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
    assert_eq!(queue.history_len(), 1);
    assert_eq!(state(&queue, THIRD)?.token(), Some(max.as_slice()));
    assert_eq!(state(&queue, OTHER)?.token(), Some(b"".as_slice()));
    Ok(())
}

#[test]
fn repeat_requires_valid_admission_and_consumes_no_more_history() -> TestResult {
    let mut queue = queue(3, 1)?;
    claim(&mut queue, SCOPE, 0, 10)?.ok_or("expected root claim")?;
    commit(
        &mut queue,
        SCOPE,
        page(1, None, 1, Some(b"root-next"), Some(D1), false, None),
    )?;
    assert_eq!(
        claim(&mut queue, SCOPE, 1, 10)?.map(|grant| grant.generation),
        Some(2)
    );
    let retry = |at, digest, len| Page {
        next_token: Some(vec![6; len]),
        ..page(2, Some(b"root-next"), at, None, Some(digest), false, None)
    };
    for (at, digest, len, child_len, expected) in [
        (11, D1, 0, 0, SweepError::Stale),
        (2, D2, MAX_TOKEN_BYTES, 0, SweepError::HistoryLimit),
        (2, D1, MAX_TOKEN_BYTES + 1, 0, SweepError::TokenBytes),
        (
            2,
            D1,
            MAX_TOKEN_BYTES,
            MAX_TOKEN_BYTES + 1,
            SweepError::TokenBytes,
        ),
    ] {
        let children = vec![seed(OTHER, None)?, seed(THIRD, Some(vec![5; child_len]))?];
        assert_eq!(
            commit_with_children(&mut queue, SCOPE, retry(at, digest, len), children),
            Err(expected)
        );
        assert_eq!(
            snapshot(state(&queue, SCOPE)?),
            (2, Some(b"root-next".to_vec()), Some(11), 1, None)
        );
        assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
        assert_eq!(queue.history_len(), 1);
        assert!(queue.scope(OTHER).is_none());
        assert!(queue.scope(THIRD).is_none());
    }
    let children = vec![
        seed(OTHER, None)?,
        seed(THIRD, Some(vec![5; MAX_TOKEN_BYTES]))?,
    ];
    assert_eq!(
        commit_with_children(&mut queue, SCOPE, retry(2, D1, MAX_TOKEN_BYTES), children)?,
        released(true)
    );
    let parent = state(&queue, SCOPE)?;
    assert_eq!(snapshot(parent), (2, None, None, 1, Some(Outcome::Partial)));
    assert_eq!(parent.history(), &[D1]);
    assert_eq!(queue.history_len(), 1);
    assert!(claimable(state(&queue, OTHER)?, 2));
    assert!(claimable(state(&queue, THIRD)?, 2));
    assert_eq!(
        state(&queue, THIRD)?.token().map(<[u8]>::len),
        Some(MAX_TOKEN_BYTES)
    );
    Ok(())
}

#[test]
fn expired_uncommitted_continuation_retries_fresh_then_detects_duplicate() -> TestResult {
    let mut queue = queue(1, 1)?;
    assert_eq!(
        claim(&mut queue, SCOPE, 0, 10)?,
        Some(Claim {
            generation: 1,
            until_ms: 10,
        })
    );
    assert_eq!(claim(&mut queue, SCOPE, 9, 10)?, None);
    assert!(state(&queue, SCOPE)?.history().is_empty());
    assert_eq!(queue.history_len(), 0);

    assert_eq!(
        claim(&mut queue, SCOPE, 10, 10)?,
        Some(Claim {
            generation: 2,
            until_ms: 20,
        })
    );
    assert!(state(&queue, SCOPE)?.history().is_empty());
    assert_eq!(queue.history_len(), 0);

    let before = snapshot(state(&queue, SCOPE)?);
    let digest = queue.checkpoint_digest();
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(1, None, 10, Some(b"first-next"), Some(D1), false, None),
        ),
        Err(SweepError::Stale)
    );
    assert_eq!(snapshot(state(&queue, SCOPE)?), before);
    assert_eq!(queue.history_len(), 0);
    assert_eq!(queue.checkpoint_digest(), digest);

    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(2, None, 10, Some(b"first-next"), Some(D1), false, None),
        )?,
        released(false)
    );
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
    assert_eq!(queue.history_len(), 1);

    assert_eq!(
        claim(&mut queue, SCOPE, 11, 10)?,
        Some(Claim {
            generation: 3,
            until_ms: 21,
        })
    );
    assert_eq!(
        commit(
            &mut queue,
            SCOPE,
            page(
                3,
                Some(b"first-next"),
                12,
                Some(b"ignored"),
                Some(D1),
                false,
                None
            ),
        )?,
        released(true)
    );
    let settled = state(&queue, SCOPE)?;
    assert_eq!(settled.outcome(), Some(Outcome::Partial));
    assert_eq!(settled.history(), &[D1]);
    assert_eq!(queue.history_len(), 1);
    Ok(())
}

fn identity_bytes(scope: &[u8]) -> usize {
    [scope.len(), BINDINGS.len(), CONTEXT.len()]
        .into_iter()
        .sum()
}

fn terminal_queue(token: Option<&'static [u8]>) -> Result<QueueState<'static>, SweepError> {
    let mut queue = QueueState::new(SWEEP, 1, 0)?;
    queue.seed_with_token(identity(SCOPE)?, token.map(<[u8]>::to_vec))?;
    claim(&mut queue, SCOPE, 0, 10)?.ok_or(SweepError::Stale)?;
    commit(&mut queue, SCOPE, page(1, token, 1, None, None, true, None))?;
    Ok(queue)
}

fn seeded_continuation_queue() -> Result<QueueState<'static>, SweepError> {
    let mut queue = QueueState::new(SWEEP, 2, 1)?;
    queue.seed_scope(identity(SCOPE)?)?;
    claim(&mut queue, SCOPE, 0, 10)?.ok_or(SweepError::Stale)?;
    commit_with_children(
        &mut queue,
        SCOPE,
        page(1, None, 1, Some(b"root-next"), Some(D1), false, None),
        vec![seed(OTHER, Some(CHILD_TOKEN.to_vec()))?],
    )?;
    claim(&mut queue, SCOPE, 1, 10)?.ok_or(SweepError::Stale)?;
    claim(&mut queue, OTHER, 1, 10)?.ok_or(SweepError::Stale)?;
    Ok(queue)
}

#[test]
fn explicit_completion_restores_seeded_child_and_fresh_continuation() -> TestResult {
    let stale = seeded_continuation_queue()?;
    let stale_history_len = stale.history_len();
    let stale_logical_bytes = stale.logical_bytes();
    let stale_checkpoints: Vec<ScopeCheckpoint<'static>> = stale.into_scopes().collect();

    let mut latest = seeded_continuation_queue()?;
    for (scope, generation, token) in [
        (SCOPE, 2, Some(b"root-next".as_slice())),
        (OTHER, 1, Some(CHILD_TOKEN)),
    ] {
        let mut lease = page(generation, token, 2, None, None, false, None).lease;
        lease.scope = scope;
        settle_complete(&mut latest, scope, lease, 2)?;
    }
    let root = state(&latest, SCOPE)?;
    assert_eq!(root.outcome(), Some(Outcome::Complete));
    assert_eq!(root.token(), Some(b"root-next".as_slice()));
    assert_eq!(root.history(), &[D1]);
    assert!(root.prefix_complete());
    assert_eq!(root.until_ms(), None);
    let child = state(&latest, OTHER)?;
    assert_eq!(child.outcome(), Some(Outcome::Complete));
    assert_eq!(child.token(), Some(CHILD_TOKEN));
    assert!(child.history().is_empty());
    assert!(!child.prefix_complete());
    assert_eq!(child.until_ms(), None);

    let scopes = super::scope_set(&[SCOPE, OTHER]);
    assert_eq!(latest.history_len(), stale_history_len);
    assert_eq!(latest.logical_bytes(), stale_logical_bytes);
    let history_len = latest.history_len();
    let logical_bytes = latest.logical_bytes();
    let digest = latest.checkpoint_digest();
    let latest_manifest = || RestoreManifest {
        scopes: &scopes,
        history_len,
        logical_bytes,
        digest,
    };
    let latest_checkpoints: Vec<_> = latest.into_scopes().collect();
    let restored = QueueState::restore_checked(
        SWEEP,
        QueueLimits::new(2, 1, logical_bytes),
        latest_manifest(),
        latest_checkpoints,
    )?;
    assert_eq!(restored.checkpoint_digest(), digest);
    assert_eq!(
        state(&restored, SCOPE)?.token(),
        Some(b"root-next".as_slice())
    );
    assert_eq!(state(&restored, SCOPE)?.history(), &[D1]);
    assert_eq!(state(&restored, SCOPE)?.outcome(), Some(Outcome::Complete));
    assert!(state(&restored, SCOPE)?.prefix_complete());
    assert_eq!(state(&restored, OTHER)?.token(), Some(CHILD_TOKEN));
    assert_eq!(state(&restored, OTHER)?.outcome(), Some(Outcome::Complete));
    assert!(!state(&restored, OTHER)?.prefix_complete());
    assert!(matches!(
        QueueState::restore_checked(
            SWEEP,
            QueueLimits::new(2, 1, logical_bytes),
            latest_manifest(),
            stale_checkpoints,
        ),
        Err(SweepError::CheckpointMismatch)
    ));

    let terminal = terminal_queue(Some(b"terminal-start"))?;
    assert_eq!(state(&terminal, SCOPE)?.outcome(), Some(Outcome::Complete));
    assert_eq!(state(&terminal, SCOPE)?.token(), None);
    Ok(())
}

#[test]
fn checkpoint_digest_binds_seed_prefix_authority_across_terminal_restore() -> TestResult {
    let fresh = terminal_queue(None)?;
    let token_seeded = terminal_queue(Some(b"seed-start"))?;
    assert_eq!(
        snapshot(state(&fresh, SCOPE)?),
        snapshot(state(&token_seeded, SCOPE)?)
    );
    assert_eq!(state(&fresh, SCOPE)?.outcome(), Some(Outcome::Complete));
    assert_eq!(
        state(&token_seeded, SCOPE)?.outcome(),
        Some(Outcome::Complete)
    );
    assert!(state(&fresh, SCOPE)?.prefix_complete());
    assert!(!state(&token_seeded, SCOPE)?.prefix_complete());
    let fresh_digest = fresh.checkpoint_digest();
    let token_digest = token_seeded.checkpoint_digest();
    assert_ne!(fresh_digest, token_digest);
    let scopes = super::scope_set(&[SCOPE]);
    let resolved_fresh = super::restore_queue(fresh, 1, 0, &scopes)?;
    let resolved_token_seeded = super::restore_queue(token_seeded, 1, 0, &scopes)?;
    assert_eq!(resolved_fresh.checkpoint_digest(), fresh_digest);
    assert_eq!(resolved_token_seeded.checkpoint_digest(), token_digest);
    assert!(state(&resolved_fresh, SCOPE)?.prefix_complete());
    assert!(!state(&resolved_token_seeded, SCOPE)?.prefix_complete());

    let bytes = resolved_token_seeded.logical_bytes();
    let tampered = super::restore_mapped(
        SWEEP,
        terminal_queue(Some(b"seed-start"))?,
        1,
        0,
        bytes,
        &scopes,
        |mut checkpoint| {
            checkpoint.prefix_complete = true;
            checkpoint
        },
    );
    assert!(matches!(tampered, Err(SweepError::CheckpointMismatch)));
    Ok(())
}

#[test]
fn checked_restore_rejects_equal_size_outcome_and_digest_tampering() -> TestResult {
    let partial_state = || -> Result<_, SweepError> {
        let mut queue = queue(1, 1)?;
        claim(&mut queue, SCOPE, 0, 10)?;
        commit(
            &mut queue,
            SCOPE,
            page(1, None, 1, Some(b"next"), Some(D1), false, None),
        )?;
        claim(&mut queue, SCOPE, 1, 10)?;
        commit(
            &mut queue,
            SCOPE,
            page(2, Some(b"next"), 2, Some(b"ignored"), Some(D1), false, None),
        )?;
        Ok(queue)
    };
    let partial = partial_state()?;
    assert_eq!(state(&partial, SCOPE)?.outcome(), Some(Outcome::Partial));
    assert!(state(&partial, SCOPE)?.prefix_complete());
    let partial_scopes = BTreeSet::from([SCOPE]);
    let history_len = partial.history_len();
    let logical_bytes = partial.logical_bytes();
    let digest = partial.checkpoint_digest();
    let partial_manifest = || RestoreManifest {
        scopes: &partial_scopes,
        history_len,
        logical_bytes,
        digest,
    };
    let restored_partial = QueueState::restore_checked(
        SWEEP,
        QueueLimits::new(1, 1, 1_024),
        partial_manifest(),
        partial.into_scopes(),
    )?;
    assert_eq!(
        state(&restored_partial, SCOPE)?.outcome(),
        Some(Outcome::Partial)
    );
    assert!(state(&restored_partial, SCOPE)?.prefix_complete());
    let altered_outcome = partial_state()?.into_scopes().map(|mut checkpoint| {
        checkpoint.outcome = Some(Outcome::Complete);
        checkpoint
    });
    assert!(matches!(
        QueueState::restore_checked(
            SWEEP,
            QueueLimits::new(1, 1, 1_024),
            partial_manifest(),
            altered_outcome,
        ),
        Err(SweepError::CheckpointMismatch)
    ));

    let history = super::two_scope_history()?;
    let scopes = BTreeSet::from([SCOPE, OTHER]);
    let manifest = RestoreManifest {
        scopes: &scopes,
        history_len: history.history_len(),
        logical_bytes: history.logical_bytes(),
        digest: history.checkpoint_digest(),
    };
    let tampered = history.into_scopes().map(|mut checkpoint| {
        if checkpoint.identity.scope() == SCOPE {
            if let Some(present_digest) = checkpoint.history.first_mut() {
                *present_digest = [9; 32];
            }
        }
        checkpoint
    });
    assert!(matches!(
        QueueState::restore_checked(SWEEP, QueueLimits::new(2, 2, 1_024), manifest, tampered,),
        Err(SweepError::CheckpointMismatch)
    ));
    Ok(())
}

#[test]
fn checked_restore_rejects_truncation_and_incorrect_totals() -> TestResult {
    let expected = BTreeSet::from([SCOPE, OTHER]);
    let history = 2;
    let other_bytes = [identity_bytes(OTHER), 32, b"second".len()]
        .into_iter()
        .sum();
    let bytes = [identity_bytes(SCOPE), 32, b"first".len(), other_bytes]
        .into_iter()
        .sum::<usize>();
    let digest = super::two_scope_history()?.checkpoint_digest();
    let manifest = |scopes, history_len, logical_bytes| RestoreManifest {
        scopes,
        history_len,
        logical_bytes,
        digest,
    };
    let restore = |next_manifest| {
        QueueState::restore_checked(
            SWEEP,
            QueueLimits::new(2, history, bytes),
            next_manifest,
            super::two_scope_history()?.into_scopes(),
        )
    };
    let restored = restore(manifest(&expected, history, bytes))?;
    assert_eq!(restored.logical_bytes(), bytes);
    for wrong in [
        manifest(&expected, 1, bytes),
        manifest(&expected, history, other_bytes),
    ] {
        assert!(matches!(
            restore(wrong),
            Err(SweepError::CheckpointMismatch)
        ));
    }
    assert!(matches!(
        QueueState::restore_checked(
            SWEEP,
            QueueLimits::new(2, history, bytes),
            manifest(&expected, 1, other_bytes),
            super::two_scope_history()?
                .into_scopes()
                .filter(|checkpoint| checkpoint.identity.scope() == OTHER),
        ),
        Err(SweepError::CheckpointMismatch)
    ));
    Ok(())
}

#[test]
fn byte_budget_reserves_children_after_replacing_cursor_and_recording_digest() -> TestResult {
    let root_seed = b"long-root-start";
    let child_seed = b"child-start";
    let limit = [
        identity_bytes(SCOPE),
        32,
        identity_bytes(OTHER),
        child_seed.len(),
    ]
    .into_iter()
    .sum();
    let mut queue = QueueState::new_with_byte_limit(SWEEP, QueueLimits::new(3, 1, limit))?;
    assert_eq!(
        queue.seed_with_token(identity(SCOPE)?, Some(vec![7; limit])),
        Err(SweepError::ByteLimit)
    );
    assert!(queue.scope(SCOPE).is_none());
    assert_eq!(queue.logical_bytes(), 0);
    queue.seed_with_token(identity(SCOPE)?, Some(root_seed.to_vec()))?;
    claim(&mut queue, SCOPE, 0, 10)?.ok_or("expected root claim")?;
    let first_page = || page(1, Some(root_seed), 1, Some(b""), Some(D1), false, None);
    let mid = [identity_bytes(SCOPE), root_seed.len()]
        .into_iter()
        .sum::<usize>();
    let child = || seed(OTHER, Some(child_seed.to_vec()));
    assert_eq!(
        commit_with_children(
            &mut queue,
            SCOPE,
            first_page(),
            vec![child()?, seed(THIRD, None)?],
        ),
        Err(SweepError::ByteLimit)
    );
    assert_eq!(queue.logical_bytes(), mid);
    assert_eq!(
        snapshot(state(&queue, SCOPE)?),
        (1, Some(root_seed.to_vec()), Some(10), 0, None)
    );
    assert_eq!(queue.history_len(), 0);
    assert!(queue.scope(OTHER).is_none());
    assert!(queue.scope(THIRD).is_none());
    assert_eq!(
        commit_with_children(&mut queue, SCOPE, first_page(), vec![child()?])?,
        released(false)
    );
    assert_eq!(queue.logical_bytes(), limit);
    assert_eq!(state(&queue, SCOPE)?.history(), &[D1]);
    assert_eq!(state(&queue, OTHER)?.token(), Some(child_seed.as_slice()));
    let short_limit = limit.checked_sub(1).ok_or("nonzero byte budget")?;
    let digest = queue.checkpoint_digest();
    assert!(matches!(
        QueueState::restore_checked(
            SWEEP,
            QueueLimits::new(3, 1, short_limit),
            RestoreManifest {
                scopes: &BTreeSet::from([SCOPE, OTHER]),
                history_len: 1,
                logical_bytes: limit,
                digest,
            },
            queue.into_scopes(),
        ),
        Err(SweepError::ByteLimit)
    ));
    Ok(())
}

mod memory_parity {
    use super::{
        CHILD_TOKEN, Committed, D1, LeaseIdentity, Outcome, Page, QueueLimits, QueueState,
        RestoreManifest, ScopeIdentity, Seed, SweepError, TestResult, claim, commit_with_children,
        released, settle_partial, snapshot, state,
    };
    use inventory_core::inventory::{
        AccountId, OperationId, Region, ScopeKey, ScopeOutcome, ServiceId,
    };
    use inventory_engine::inventory::{
        ChangeStats, CommitResult, InventoryStore, MemorySweep, MemorySweepLimits, PageCommit,
        StageLimits, StoreError, SweepId, SweepSummary, WorkLease, WorkSpec,
    };
    use std::{collections::BTreeSet, num::NonZeroUsize};
    use tokio_util::sync::CancellationToken;

    const ROOT: &str = "ListThings0";
    const CHILD: &str = "ListThings1";
    const FOLLOWUP: &str = "ListThings2";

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
    const NEXT: &[u8] = b"root-next";
    const FOLLOWUP_TOKEN: &[u8] = b"after-repeat";

    fn work(
        sweep: &SweepId,
        account: &AccountId,
        operation: &str,
        cursor: Option<&[u8]>,
    ) -> TestResult<(WorkSpec, Seed)> {
        let scope = ScopeKey::new(
            account.clone(),
            Region::Global,
            ServiceId::parse("example")?,
            OperationId::parse(operation)?,
            None,
        )?;
        let identity = canonical_scope(&scope)?;
        let work = WorkSpec::new(sweep.clone(), scope, cursor.map(<[u8]>::to_vec), Vec::new())?;
        let seed = Seed {
            identity: ScopeIdentity::new(identity, work.bindings().to_vec(), Vec::new())?,
            token: cursor.map(<[u8]>::to_vec),
        };
        Ok((work, seed))
    }

    #[test]
    fn canonical_scope_identity_distinguishes_scope_dimensions() -> TestResult {
        let account = AccountId::parse("123456789012")?;
        let global = ScopeKey::new(
            account.clone(),
            Region::Global,
            ServiceId::parse("example")?,
            OperationId::parse("ListThings0")?,
            None,
        )?;
        let regional = ScopeKey::new(
            account.clone(),
            Region::parse("us-east-1")?,
            ServiceId::parse("example")?,
            OperationId::parse("ListThings0")?,
            None,
        )?;
        let other_operation = ScopeKey::new(
            account,
            Region::Global,
            ServiceId::parse("example")?,
            OperationId::parse("ListThings1")?,
            None,
        )?;
        let identities = [
            canonical_scope(&global)?,
            canonical_scope(&regional)?,
            canonical_scope(&other_operation)?,
        ];
        assert_ne!(identities[0], identities[1]);
        assert_ne!(identities[0], identities[2]);
        assert_ne!(identities[1], identities[2]);
        let mut queue = QueueState::new(b"canonical-scopes", identities.len(), 1)?;
        for identity in &identities {
            queue.seed_with_token(
                ScopeIdentity::new(identity.clone(), Vec::new(), Vec::new())?,
                None,
            )?;
        }
        for identity in &identities {
            assert!(queue.scope(identity).is_some());
        }
        assert!(queue.scope(b"ListThings0").is_none());
        assert!(queue.scope(b"ListThings1").is_none());
        Ok(())
    }

    fn fence<'a>(lease: &'a WorkLease, scope: &'a [u8]) -> LeaseIdentity<'a> {
        LeaseIdentity {
            sweep: lease.sweep().as_str().as_bytes(),
            scope,
            bindings: lease.bindings(),
            context: lease.context(),
            generation: lease.generation(),
            token: lease.token(),
        }
    }

    async fn compare_page(
        queue: &mut QueueState<'_>,
        store: &MemorySweep,
        lease: WorkLease,
        now: i64,
        next: &[u8],
        child: (WorkSpec, Seed),
    ) -> TestResult<(Committed, CommitResult)> {
        let (work, seed) = child;
        let parent_scope = canonical_scope(lease.scope())?;
        let lease_id = fence(&lease, &parent_scope);
        let result = commit_with_children(
            queue,
            lease_id.scope,
            Page {
                lease: lease_id,
                observed_at_ms: now,
                next_token: Some(next.to_vec()),
                continuation_digest: Some(D1),
                done: false,
                keep_ms: None,
            },
            vec![seed],
        )?;
        let memory = store
            .commit_page(PageCommit {
                lease,
                observed_at_ms: now,
                next_token: Some(next.to_vec()),
                continuation_digest: Some(D1),
                children: vec![work],
                observations: Vec::new(),
                edges: Vec::new(),
                unresolved: Vec::new(),
                tags: Vec::new(),
                done: false,
            })
            .await?;
        Ok((result, memory))
    }

    fn compare_claim(queue: &mut QueueState<'_>, lease: &WorkLease, now: i64) -> TestResult {
        let scope = canonical_scope(lease.scope())?;
        let id = fence(lease, &scope);
        let grant = claim(queue, id.scope, now, 10)?.ok_or("expected matching pure lease")?;
        let state = state(queue, id.scope)?;
        assert_eq!(
            (
                grant.generation,
                state.token(),
                state.bindings(),
                state.context(),
            ),
            (id.generation, id.token, id.bindings, id.context)
        );
        Ok(())
    }

    fn fixture(account: &AccountId) -> TestResult<MemorySweep> {
        let (registry, _) = super::super::postgres_support::registry(3, None)?;
        let three = NonZeroUsize::new(3).ok_or("scope budget")?;
        let one = NonZeroUsize::MIN;
        let bytes = NonZeroUsize::new(1_048_576).ok_or("byte budget")?;
        Ok(MemorySweep::new(
            account.clone(),
            registry,
            MemorySweepLimits {
                queue_scopes: three,
                queue_tokens: one,
                queue_bytes: bytes,
                stage: StageLimits {
                    items: three,
                    payload_bytes: bytes,
                },
                seed_items: one,
                seed_bytes: bytes,
            },
            CancellationToken::new(),
        ))
    }

    async fn partial(
        queue: &mut QueueState<'_>,
        store: &MemorySweep,
        stale_root: WorkLease,
        child: WorkLease,
    ) -> TestResult {
        let stale_scope = canonical_scope(stale_root.scope())?;
        let child_scope = canonical_scope(child.scope())?;
        assert_eq!(
            settle_partial(queue, &stale_scope, fence(&stale_root, &stale_scope), 2),
            Err(SweepError::Stale)
        );
        assert!(matches!(
            store
                .finish_scope(stale_root, ScopeOutcome::Partial, 2, None)
                .await,
            Err(StoreError::StaleLease)
        ));
        settle_partial(queue, &child_scope, fence(&child, &child_scope), 2)?;
        assert_eq!(
            store
                .finish_scope(child, ScopeOutcome::Partial, 2, None)
                .await?,
            ChangeStats::default()
        );
        Ok(())
    }

    #[tokio::test]
    async fn empty_page_seeded_child_repeat_and_explicit_partial_match_memory_sweep() -> TestResult
    {
        let account = AccountId::parse("123456789012")?;
        let sweep = SweepId::new("s13-seeded-parity".to_owned())?;
        let store = fixture(&account)?;
        store.create_sweep_manifest(&sweep, &account).await?;
        let mut queue = QueueState::new(sweep.as_str().as_bytes(), 3, 1)?;
        let (root, seed) = work(&sweep, &account, ROOT, None)?;
        queue.seed_with_token(seed.identity, seed.token)?;
        store.seed_works(&[root]).await?;
        let first = store
            .claim(&sweep, 0, 10)
            .await?
            .ok_or("expected memory root claim")?;
        compare_claim(&mut queue, &first, 0)?;
        let stale_root = first.clone();
        let child = work(&sweep, &account, CHILD, Some(CHILD_TOKEN))?;
        assert_eq!(
            compare_page(&mut queue, &store, first, 1, NEXT, child).await?,
            (
                released(false),
                CommitResult {
                    stats: ChangeStats::default(),
                    next_generation: Some(1),
                    repeated_token: false,
                },
            )
        );
        let [next_root, next_child]: [WorkLease; 2] = store
            .claim_batch(&sweep, 1, 10, 3)
            .await?
            .try_into()
            .map_err(|_| "expected the root continuation and seeded child")?;
        compare_claim(&mut queue, &next_root, 1)?;
        compare_claim(&mut queue, &next_child, 1)?;
        assert_eq!(next_root.token(), Some(NEXT));
        assert_eq!(next_child.token(), Some(CHILD_TOKEN));
        let root_scope = canonical_scope(next_root.scope())?;
        let child_scope = canonical_scope(next_child.scope())?;
        partial(&mut queue, &store, stale_root, next_child).await?;
        let followup = work(&sweep, &account, FOLLOWUP, Some(FOLLOWUP_TOKEN))?;
        assert_eq!(
            compare_page(&mut queue, &store, next_root, 2, b"ignored", followup).await?,
            (
                released(true),
                CommitResult {
                    stats: ChangeStats::default(),
                    next_generation: None,
                    repeated_token: true,
                },
            )
        );
        assert_eq!(
            store.sweep_summary(&sweep).await?,
            SweepSummary {
                partial_scopes: 2,
                work_pending: 1,
                ..SweepSummary::default()
            }
        );
        assert_eq!(state(&queue, &root_scope)?.history(), &[D1]);
        assert!(state(&queue, &child_scope)?.history().is_empty());
        for settled in [&root_scope, &child_scope] {
            assert_eq!(state(&queue, settled)?.outcome(), Some(Outcome::Partial));
            assert_eq!(claim(&mut queue, settled, 12, 10)?, None);
        }
        let [next_followup]: [WorkLease; 1] = store
            .claim_batch(&sweep, 12, 10, 3)
            .await?
            .try_into()
            .map_err(|_| "expected only the follow-up after settlement")?;
        assert_eq!(next_followup.scope().operation().as_str(), FOLLOWUP);
        assert_eq!(next_followup.token(), Some(FOLLOWUP_TOKEN));
        compare_claim(&mut queue, &next_followup, 12)
    }

    #[tokio::test]
    async fn unavailable_seeded_child_matches_memory_and_checked_restore() -> TestResult {
        let account = AccountId::parse("123456789012")?;
        let sweep = SweepId::new("s13-unavailable-parity".to_owned())?;
        let store = fixture(&account)?;
        store.create_sweep_manifest(&sweep, &account).await?;
        let mut queue = QueueState::new(sweep.as_str().as_bytes(), 3, 1)?;
        let (root, root_seed) = work(&sweep, &account, ROOT, None)?;
        queue.seed_with_token(root_seed.identity, root_seed.token)?;
        store.seed_works(&[root]).await?;
        let root_lease = store
            .claim(&sweep, 0, 10)
            .await?
            .ok_or("expected memory root claim")?;
        compare_claim(&mut queue, &root_lease, 0)?;

        let (mut child, child_seed) = work(&sweep, &account, CHILD, Some(CHILD_TOKEN))?;
        child.mark_region_unavailable();
        let child_scope = child_seed.identity.scope().to_vec();
        let available_child_identity = ScopeIdentity::new(
            child_seed.identity.scope().to_vec(),
            child_seed.identity.bindings().to_vec(),
            child_seed.identity.context().to_vec(),
        )?;
        let root_scope = canonical_scope(root_lease.scope())?;
        let receipt = commit_with_children(
            &mut queue,
            &root_scope,
            Page {
                lease: fence(&root_lease, &root_scope),
                observed_at_ms: 1,
                next_token: Some(NEXT.to_vec()),
                continuation_digest: Some(D1),
                done: false,
                keep_ms: None,
            },
            vec![child_seed.unavailable()],
        )?;
        assert_eq!(receipt, super::released(false));
        assert_eq!(
            store
                .commit_page(PageCommit {
                    lease: root_lease,
                    observed_at_ms: 1,
                    next_token: Some(NEXT.to_vec()),
                    continuation_digest: Some(D1),
                    children: vec![child],
                    observations: Vec::new(),
                    edges: Vec::new(),
                    unresolved: Vec::new(),
                    tags: Vec::new(),
                    done: false,
                })
                .await?,
            CommitResult {
                stats: ChangeStats::default(),
                next_generation: Some(1),
                repeated_token: false,
            }
        );

        let digest = queue.checkpoint_digest();
        let history_len = queue.history_len();
        let logical_bytes = queue.logical_bytes();
        let scopes = BTreeSet::from([root_scope.as_slice(), child_scope.as_slice()]);
        let mut inner_queue = QueueState::restore_checked(
            sweep.as_str().as_bytes(),
            QueueLimits::new(3, 1, logical_bytes),
            RestoreManifest {
                scopes: &scopes,
                history_len,
                logical_bytes,
                digest,
            },
            queue.into_scopes(),
        )?;
        assert_eq!(inner_queue.checkpoint_digest(), digest);
        assert_eq!(inner_queue.history_len(), history_len);
        assert_eq!(inner_queue.logical_bytes(), logical_bytes);
        assert_eq!(
            snapshot(state(&inner_queue, &root_scope)?),
            (1, Some(NEXT.to_vec()), None, 1, None)
        );
        let unavailable = state(&inner_queue, &child_scope)?;
        assert_eq!(
            snapshot(unavailable),
            (0, Some(CHILD_TOKEN.to_vec()), None, 0, None)
        );
        assert!(unavailable.is_unavailable());
        assert_eq!(claim(&mut inner_queue, &child_scope, 1, 10)?, None);
        assert_eq!(inner_queue.checkpoint_digest(), digest);
        assert_eq!(
            snapshot(state(&inner_queue, &child_scope)?),
            (0, Some(CHILD_TOKEN.to_vec()), None, 0, None)
        );

        assert_eq!(
            store.sweep_summary(&sweep).await?,
            SweepSummary {
                work_pending: 1,
                ..SweepSummary::default()
            }
        );
        let [memory_root]: [WorkLease; 1] =
            store
                .claim_batch(&sweep, 1, 10, 3)
                .await?
                .try_into()
                .map_err(|_| "expected only the root continuation to be claimable")?;
        assert_eq!(memory_root.scope().operation().as_str(), ROOT);
        assert_eq!(memory_root.token(), Some(NEXT));
        compare_claim(&mut inner_queue, &memory_root, 1)?;
        assert_eq!(
            store.sweep_summary(&sweep).await?,
            SweepSummary {
                work_pending: 1,
                ..SweepSummary::default()
            }
        );

        let next_digest = inner_queue.checkpoint_digest();
        let next_history_len = inner_queue.history_len();
        let next_logical_bytes = inner_queue.logical_bytes();
        let mut available_identity = Some(available_child_identity);
        let tampered = inner_queue.into_scopes().map(|mut checkpoint| {
            if checkpoint.identity.scope() == child_scope.as_slice() {
                if let Some(identity) = available_identity.take() {
                    checkpoint.identity = identity;
                }
            }
            checkpoint
        });
        assert!(matches!(
            QueueState::restore_checked(
                sweep.as_str().as_bytes(),
                QueueLimits::new(3, 1, next_logical_bytes),
                RestoreManifest {
                    scopes: &scopes,
                    history_len: next_history_len,
                    logical_bytes: next_logical_bytes,
                    digest: next_digest,
                },
                tampered,
            ),
            Err(SweepError::CheckpointMismatch)
        ));
        assert!(available_identity.is_none());
        Ok(())
    }
}
