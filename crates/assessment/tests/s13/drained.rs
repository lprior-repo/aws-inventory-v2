use super::{
    D1, OTHER, Outcome, SCOPE, SWEEP, SweepError, TestResult, claim, claimable, commit, identity,
    page, queue, snapshot, state,
};
use inventory_assessment::snapshot::s13::{
    QueueState, RestoreManifest, ScopeCheckpoint, Seed, commit_with_children,
};
use inventory_core::record::{FieldId, Key, Record, Value};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const NEW_SCOPE: &[u8] = b"new-scope";

fn checkpoint(outcome: Option<Outcome>) -> TestResult<ScopeCheckpoint<'static>> {
    Ok(ScopeCheckpoint {
        sweep: super::SWEEP,
        identity: identity(SCOPE)?,
        generation: 1,
        prefix_complete: false,
        token: Some(b"opaque-live-cursor".to_vec()),
        claimed_at_ms: None,
        until_ms: None,
        history: Vec::new(),
        outcome,
    })
}

fn partial_cursor() -> TestResult<Vec<u8>> {
    let current = Record::from_bytes(vec![0xa0])?;
    Ok(Record::encode(&Value::Map(BTreeMap::from([
        (Key::Field(FieldId::new(65_530)?), Value::Int(2)),
        (
            Key::Field(FieldId::new(65_532)?),
            Value::Bytes(current.into_bytes()),
        ),
        (Key::Field(FieldId::new(65_533)?), Value::Bool(true)),
    ])))?
    .into_bytes())
}

fn hash_count(hash: &mut Sha256, value: usize) {
    let mut encoded = [0; 8];
    for (out, byte) in encoded.iter_mut().zip(value.to_le_bytes()) {
        *out = byte;
    }
    hash.update(encoded);
}

fn hash_frame(hash: &mut Sha256, bytes: &[u8]) {
    hash_count(hash, bytes.len());
    hash.update(bytes);
}

fn manifest_for<'a>(
    checkpoint: &ScopeCheckpoint<'_>,
    scopes: &'a BTreeSet<&'a [u8]>,
) -> RestoreManifest<'a> {
    let mut hash = Sha256::new();
    hash.update(b"inventory-assessment/s13/checkpoint/v3\0");
    hash_frame(&mut hash, checkpoint.sweep);
    hash_count(&mut hash, 1);
    for bytes in [
        checkpoint.identity.scope(),
        checkpoint.identity.bindings(),
        checkpoint.identity.context(),
    ] {
        hash_frame(&mut hash, bytes);
    }
    hash.update(checkpoint.generation.to_le_bytes());
    if let Some(token) = checkpoint.token.as_deref() {
        hash.update([1]);
        hash_frame(&mut hash, token);
    } else {
        hash.update([0]);
    }
    for timestamp in [checkpoint.claimed_at_ms, checkpoint.until_ms] {
        if let Some(present_timestamp) = timestamp {
            hash.update([1]);
            hash.update(present_timestamp.to_le_bytes());
        } else {
            hash.update([0]);
        }
    }
    hash_count(&mut hash, checkpoint.history.len());
    for digest in &checkpoint.history {
        hash.update(digest);
    }
    hash.update([match checkpoint.outcome {
        None => 0,
        Some(Outcome::Complete) => 1,
        Some(Outcome::Partial) => 2,
    }]);
    hash.update([0, u8::from(checkpoint.prefix_complete)]);
    let logical_bytes = checkpoint.identity.scope().len()
        + checkpoint.identity.bindings().len()
        + checkpoint.identity.context().len()
        + checkpoint.token.as_ref().map_or(0, Vec::len)
        + checkpoint.history.len() * 32;
    RestoreManifest {
        scopes,
        history_len: checkpoint.history.len(),
        logical_bytes,
        digest: hash.finalize().into(),
    }
}

#[test]
fn public_restore_rejects_completed_partial_or_malformed_cursor() -> TestResult {
    let scopes = BTreeSet::from([SCOPE]);
    for token in [partial_cursor()?, vec![0xa1]] {
        let mut checkpoint = checkpoint(Some(Outcome::Complete))?;
        checkpoint.token = Some(token);
        let manifest = manifest_for(&checkpoint, &scopes);
        assert!(matches!(
            QueueState::restore_checked(
                SWEEP,
                1,
                0,
                manifest.logical_bytes,
                manifest,
                [checkpoint],
            ),
            Err(SweepError::InvalidCheckpoint)
        ));
    }
    Ok(())
}

#[test]
fn public_restore_accepts_partial_and_unmarked_live_cursor_controls() -> TestResult {
    let scopes = BTreeSet::from([SCOPE]);
    for (token, outcome) in [
        (partial_cursor()?, Some(Outcome::Partial)),
        (b"opaque-live-cursor".to_vec(), None),
    ] {
        let mut checkpoint = checkpoint(outcome)?;
        checkpoint.token = Some(token.clone());
        let manifest = manifest_for(&checkpoint, &scopes);
        let restored = QueueState::restore_checked(
            SWEEP,
            1,
            0,
            manifest.logical_bytes,
            manifest,
            [checkpoint],
        )?;
        let state = restored.scope(SCOPE).ok_or(SweepError::Stale)?;
        assert_eq!(state.token(), Some(token.as_slice()));
        assert_eq!(state.outcome(), outcome);
    }
    Ok(())
}

#[test]
fn complete_queue_rejects_distinct_seed_but_accepts_unchanged_retry() -> TestResult {
    let mut queue = queue(3, 1)?;
    claim(&mut queue, SCOPE, 0, 100)?.ok_or("expected claim")?;
    commit(&mut queue, SCOPE, page(1, None, 1, None, None, true, None))?;

    let completed = snapshot(state(&queue, SCOPE)?);
    let digest = queue.checkpoint_digest();
    let bytes = queue.logical_bytes();
    assert_eq!(state(&queue, SCOPE)?.outcome(), Some(Outcome::Complete));
    assert_eq!(
        queue.seed_scope(identity(NEW_SCOPE)?),
        Err(SweepError::Drained)
    );
    assert_eq!(queue.checkpoint_digest(), digest);

    queue.seed_with_token(
        super::ScopeIdentity::new(
            SCOPE.to_vec(),
            b"replacement-bindings".to_vec(),
            b"replacement-context".to_vec(),
        )?,
        Some(b"ignored-retry-token".to_vec()),
    )?;
    assert_eq!(queue.checkpoint_digest(), digest);
    assert_eq!(queue.logical_bytes(), bytes);
    assert_eq!(queue.history_len(), 0);
    assert_eq!(snapshot(state(&queue, SCOPE)?), completed);
    assert_eq!(state(&queue, SCOPE)?.bindings(), super::BINDINGS);
    assert_eq!(state(&queue, SCOPE)?.context(), super::CONTEXT);
    assert!(queue.scope(NEW_SCOPE).is_none());

    let mut available = QueueState::new(SWEEP, 3, 1)?;
    available.seed_scope(identity(SCOPE)?)?;
    claim(&mut available, SCOPE, 0, 100)?.ok_or("expected claim")?;
    commit(
        &mut available,
        SCOPE,
        page(1, None, 1, None, None, true, None),
    )?;
    let before_retry = available.checkpoint_digest();
    let next_bytes = available.logical_bytes();
    available.seed(
        Seed {
            identity: identity(SCOPE)?,
            token: Some(b"retry-token".to_vec()),
        }
        .unavailable(),
    )?;
    assert_eq!(available.checkpoint_digest(), before_retry);
    assert_eq!(available.logical_bytes(), next_bytes);
    assert!(!state(&available, SCOPE)?.is_unavailable());
    assert_eq!(state(&available, SCOPE)?.outcome(), Some(Outcome::Complete));

    let mut unavailable = QueueState::new(SWEEP, 1, 0)?;
    unavailable.seed(
        Seed {
            identity: identity(SCOPE)?,
            token: None,
        }
        .unavailable(),
    )?;
    let next_before_retry = unavailable.checkpoint_digest();
    let pending_bytes = unavailable.logical_bytes();
    unavailable.seed_with_token(identity(SCOPE)?, Some(b"retry-token".to_vec()))?;
    assert_eq!(unavailable.checkpoint_digest(), next_before_retry);
    assert_eq!(unavailable.logical_bytes(), pending_bytes);
    assert!(state(&unavailable, SCOPE)?.is_unavailable());
    assert!(state(&unavailable, SCOPE)?.outcome().is_none());
    assert_eq!(
        unavailable.seed_scope(identity(NEW_SCOPE)?),
        Err(SweepError::Drained)
    );
    assert!(unavailable.scope(NEW_SCOPE).is_none());
    Ok(())
}

#[test]
fn partial_only_queue_rejects_distinct_seed_as_drained() -> TestResult {
    let mut queue = queue(2, 1)?;
    claim(&mut queue, SCOPE, 0, 100)?.ok_or("expected first claim")?;
    commit(
        &mut queue,
        SCOPE,
        page(1, None, 1, Some(b"next"), Some(D1), false, None),
    )?;
    claim(&mut queue, SCOPE, 1, 100)?.ok_or("expected continuation claim")?;
    commit(
        &mut queue,
        SCOPE,
        page(2, Some(b"next"), 2, Some(b"ignored"), Some(D1), false, None),
    )?;

    let digest = queue.checkpoint_digest();
    assert_eq!(state(&queue, SCOPE)?.outcome(), Some(Outcome::Partial));
    assert_eq!(
        queue.seed_scope(identity(NEW_SCOPE)?),
        Err(SweepError::Drained)
    );
    assert_eq!(queue.checkpoint_digest(), digest);
    assert!(queue.scope(NEW_SCOPE).is_none());
    Ok(())
}

#[test]
fn unavailable_only_queue_rejects_distinct_seed_as_drained() -> TestResult {
    let mut queue = queue(3, 0)?;
    claim(&mut queue, SCOPE, 0, 100)?.ok_or("expected claim")?;
    let unavailable = Seed {
        identity: identity(OTHER)?,
        token: None,
    }
    .unavailable();
    commit_with_children(
        &mut queue,
        SCOPE,
        page(1, None, 1, None, None, true, None),
        vec![unavailable],
    )?;

    let digest = queue.checkpoint_digest();
    assert_eq!(state(&queue, SCOPE)?.outcome(), Some(Outcome::Complete));
    assert!(state(&queue, OTHER)?.is_unavailable());
    assert!(!claimable(state(&queue, OTHER)?, 1));
    assert_eq!(
        queue.seed_scope(identity(NEW_SCOPE)?),
        Err(SweepError::Drained)
    );
    assert_eq!(queue.checkpoint_digest(), digest);
    assert!(queue.scope(NEW_SCOPE).is_none());
    Ok(())
}

#[test]
fn continued_work_keeps_new_seed_admission_open() -> TestResult {
    let mut queue = queue(3, 1)?;
    queue.seed_scope(identity(OTHER)?)?;
    claim(&mut queue, SCOPE, 0, 100)?.ok_or("expected claim")?;
    commit(&mut queue, SCOPE, page(1, None, 1, None, None, true, None))?;

    queue.seed_scope(identity(NEW_SCOPE)?)?;
    assert_eq!(state(&queue, SCOPE)?.outcome(), Some(Outcome::Complete));
    assert!(claimable(state(&queue, OTHER)?, 0));
    assert!(queue.scope(NEW_SCOPE).is_some());
    Ok(())
}
