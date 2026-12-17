use sha2::{Digest, Sha256};

use super::{
    DIGEST_BYTES, MAX_SCOPE_BYTES, Outcome, RestoreManifest, ScopeState, Scopes, SweepError,
};

pub(super) fn validate_restore_limits(
    manifest: &RestoreManifest<'_>,
    max_scopes: usize,
    max_tokens: usize,
    max_bytes: usize,
) -> Result<(), SweepError> {
    if manifest.scopes.len() > max_scopes {
        return Err(SweepError::ScopeLimit);
    }
    if manifest.history_len > max_tokens {
        return Err(SweepError::HistoryLimit);
    }
    if manifest.logical_bytes > max_bytes {
        return Err(SweepError::ByteLimit);
    }
    let scope_bytes = manifest
        .scopes
        .iter()
        .try_fold(0usize, |total, scope| {
            if scope.is_empty() || scope.len() > MAX_SCOPE_BYTES {
                return None;
            }
            total.checked_add(scope.len())
        })
        .ok_or(SweepError::CheckpointMismatch)?;
    let history_bytes = manifest
        .history_len
        .checked_mul(DIGEST_BYTES)
        .ok_or(SweepError::CheckpointMismatch)?;
    if scope_bytes
        .checked_add(history_bytes)
        .is_none_or(|minimum| minimum > manifest.logical_bytes)
    {
        return Err(SweepError::CheckpointMismatch);
    }
    Ok(())
}

pub(super) fn checkpoint_digest(
    sweep: &[u8],
    catalog: Option<&[u8; 32]>,
    scopes: &Scopes,
) -> [u8; 32] {
    let mut hash = Sha256::new();
    if let Some(digest) = catalog {
        hash.update(b"inventory-assessment/s13/checkpoint/catalog/v1\0");
        hash.update(digest);
    } else {
        hash.update(b"inventory-assessment/s13/checkpoint/v3\0");
    }
    frame(&mut hash, sweep);
    count(&mut hash, scopes.len());
    for (scope, state) in scopes {
        hash_scope(&mut hash, scope, state);
    }
    hash.finalize().into()
}

fn hash_scope(hash: &mut Sha256, scope: &[u8], state: &ScopeState) {
    for bytes in [scope, state.bindings(), state.context()] {
        frame(hash, bytes);
    }
    hash.update(state.generation().to_le_bytes());
    if let Some(token) = state.token() {
        hash.update([1]);
        frame(hash, token);
    } else {
        hash.update([0]);
    }
    timestamp(hash, state.claimed_at_ms());
    timestamp(hash, state.until_ms());
    count(hash, state.history_len());
    hash.update(state.history().as_flattened());
    hash.update([match state.outcome() {
        None => 0,
        Some(Outcome::Complete) => 1,
        Some(Outcome::Partial) => 2,
    }]);
    hash.update([
        u8::from(state.is_unavailable()),
        u8::from(state.prefix_complete()),
    ]);
}

fn timestamp(hash: &mut Sha256, value: Option<i64>) {
    if let Some(value) = value {
        hash.update([1]);
        hash.update(value.to_le_bytes());
    } else {
        hash.update([0]);
    }
}

fn frame(hash: &mut Sha256, bytes: &[u8]) {
    count(hash, bytes.len());
    hash.update(bytes);
}

fn count(hash: &mut Sha256, value: usize) {
    let mut encoded = [0; 8];
    for (out, byte) in encoded.iter_mut().zip(value.to_le_bytes()) {
        *out = byte;
    }
    hash.update(encoded);
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::{
        Outcome, QueueState, RestoreManifest, ScopeCheckpoint, ScopeIdentity, SweepError,
    };

    const SWEEP: &[u8] = b"sweep";
    const LIVE: &[u8] = b"live";
    const SETTLED: &[u8] = b"settled";

    fn checkpoints() -> Result<[ScopeCheckpoint<'static>; 2], SweepError> {
        Ok([
            ScopeCheckpoint {
                sweep: SWEEP,
                identity: ScopeIdentity::new(LIVE.to_vec(), Vec::new(), Vec::new())?,
                generation: 1,
                prefix_complete: true,
                token: Some(Vec::new()),
                claimed_at_ms: Some(100),
                until_ms: Some(120),
                history: vec![[1; 32]],
                outcome: None,
            },
            ScopeCheckpoint {
                sweep: SWEEP,
                identity: ScopeIdentity::new(SETTLED.to_vec(), Vec::new(), Vec::new())?,
                generation: 1,
                prefix_complete: false,
                token: None,
                claimed_at_ms: None,
                until_ms: None,
                history: Vec::new(),
                outcome: Some(Outcome::Partial),
            },
        ])
    }

    #[test]
    fn checked_restore_binds_content_independent_of_scope_order() -> Result<(), SweepError> {
        let original = checkpoints()?;
        let mut source = QueueState::new(SWEEP, 2, 1)?;
        for checkpoint in original {
            source.restore_scope(checkpoint)?;
        }
        let scopes = BTreeSet::from([LIVE, SETTLED]);
        let history_len = source.history_len();
        let logical_bytes = source.logical_bytes();
        let digest = source.checkpoint_digest();
        let restore = |checkpoints| {
            QueueState::restore_checked(
                SWEEP,
                2,
                1,
                logical_bytes,
                RestoreManifest {
                    scopes: &scopes,
                    history_len,
                    logical_bytes,
                    digest,
                },
                checkpoints,
            )
        };
        let [live, settled] = checkpoints()?;
        restore([settled, live])?;

        let [mut live, settled] = checkpoints()?;
        live.history = vec![[2; 32]];
        assert!(matches!(
            restore([live, settled]),
            Err(SweepError::CheckpointMismatch)
        ));

        let [mut live, settled] = checkpoints()?;
        live.claimed_at_ms = Some(101);
        assert!(matches!(
            restore([live, settled]),
            Err(SweepError::CheckpointMismatch)
        ));

        let [live, mut settled] = checkpoints()?;
        settled.outcome = Some(Outcome::Complete);
        assert!(matches!(
            restore([live, settled]),
            Err(SweepError::CheckpointMismatch)
        ));

        let [live, mut settled] = checkpoints()?;
        settled.prefix_complete = true;
        settled.token = Some(Vec::new());
        assert!(matches!(
            restore([live, settled]),
            Err(SweepError::InvalidCheckpoint)
        ));

        let [live, mut settled] = checkpoints()?;
        settled.token = Some(Vec::new());
        assert!(matches!(
            restore([live, settled]),
            Err(SweepError::CheckpointMismatch)
        ));
        Ok(())
    }
}
