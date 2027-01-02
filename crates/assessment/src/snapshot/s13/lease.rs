use super::decision::{clock_admissible, later_of, next_generation};
use super::{LeaseIdentity, QueueState, ScopeState, SweepError};

pub fn renew(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    lease: LeaseIdentity<'_>,
    now_ms: i64,
    lease_until_ms: i64,
) -> Result<(), SweepError> {
    if !clock_admissible(now_ms) {
        return Err(SweepError::Clock);
    }
    if lease_until_ms <= now_ms {
        return Err(SweepError::Interval);
    }
    let (state, until_ms) = leased_scope(queue, scope, &lease)?;
    if now_ms >= until_ms {
        return Err(SweepError::Stale);
    }
    state.until_ms = Some(later_of(lease_until_ms, until_ms));
    Ok(())
}

pub fn renew_source(
    queue: &mut QueueState<'_>,
    lease: &super::QualifiedLeaseIdentity,
    now_ms: i64,
    lease_until_ms: i64,
) -> Result<(), SweepError> {
    let lease_identity = lease.lease();
    let (state, until_ms) =
        leased_scope_from(queue, Some(lease.source()), lease.scope(), &lease_identity)?;
    if now_ms >= until_ms {
        return Err(SweepError::Stale);
    }
    state.until_ms = Some(later_of(lease_until_ms, until_ms));
    Ok(())
}

pub fn release_source(
    queue: &mut QueueState<'_>,
    lease: &super::QualifiedLeaseIdentity,
    _now_ms: i64,
) -> Result<(), SweepError> {
    let lease_identity = lease.lease();
    let generation = next_generation(lease_identity.generation).ok_or(SweepError::Generation)?;
    let (state, _) =
        leased_scope_from(queue, Some(lease.source()), lease.scope(), &lease_identity)?;
    state.generation = generation;
    state.claimed_at_ms = None;
    state.until_ms = None;
    Ok(())
}

pub fn release(
    queue: &mut QueueState<'_>,
    scope: &[u8],
    lease: LeaseIdentity<'_>,
    _now_ms: i64,
) -> Result<(), SweepError> {
    let generation = next_generation(lease.generation).ok_or(SweepError::Generation)?;
    let (state, _) = leased_scope(queue, scope, &lease)?;
    state.generation = generation;
    state.claimed_at_ms = None;
    state.until_ms = None;
    Ok(())
}

fn leased_scope<'a>(
    queue: &'a mut QueueState<'_>,
    scope: &[u8],
    lease: &LeaseIdentity<'_>,
) -> Result<(&'a mut ScopeState, i64), SweepError> {
    leased_scope_from(queue, None, scope, lease)
}

fn leased_scope_from<'a>(
    queue: &'a mut QueueState<'_>,
    source: Option<&super::super::s15::SourceObservationKey>,
    scope: &[u8],
    lease: &LeaseIdentity<'_>,
) -> Result<(&'a mut ScopeState, i64), SweepError> {
    if lease.sweep != queue.sweep {
        return Err(SweepError::Stale);
    }
    let state = queue
        .scope_state_mut(source, scope)
        .ok_or(SweepError::Stale)?;
    let until_ms = state.until_ms.ok_or(SweepError::Stale)?;
    if lease.scope != scope
        || lease.generation != state.generation
        || lease.token != state.token()
        || lease.bindings != state.bindings()
        || lease.context != state.context()
    {
        return Err(SweepError::Stale);
    }
    Ok((state, until_ms))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::super::{
        LeaseIdentity, Outcome, Page, QueueLimits, QueueState, RestoreManifest, ScopeAddress,
        ScopeIdentity, SweepError, claim, claimable, commit, release, renew,
    };

    const SWEEP: &[u8] = b"sweep";
    const SCOPE: &[u8] = b"scope";
    const TOKEN: &[u8] = b"cursor";
    const DIGEST: [u8; 32] = [1; 32];

    fn lease(generation: i64, token: Option<&'static [u8]>) -> LeaseIdentity<'static> {
        LeaseIdentity {
            sweep: SWEEP,
            scope: SCOPE,
            bindings: b"bindings",
            context: b"context",
            generation,
            token,
        }
    }

    fn retained() -> Result<QueueState<'static>, SweepError> {
        let mut queue = QueueState::new(SWEEP, 1, 1)?;
        queue.seed_scope(ScopeIdentity::new(
            SCOPE.to_vec(),
            b"bindings".to_vec(),
            b"context".to_vec(),
        )?)?;
        let grant = claim(&mut queue, SCOPE, 10, 10)?.ok_or(SweepError::Stale)?;
        let receipt = commit(
            &mut queue,
            SCOPE,
            Page {
                lease: lease(grant.generation, None),
                observed_at_ms: 12,
                next_token: Some(TOKEN.to_vec()),
                continuation_digest: Some(DIGEST),
                done: false,
                keep_ms: Some(1),
            },
        )?;
        assert_eq!(receipt.held_until_ms, Some(21));
        Ok(queue)
    }

    fn restore(queue: QueueState<'static>) -> Result<QueueState<'static>, SweepError> {
        let scopes = BTreeSet::from([SCOPE]);
        let bytes = queue.logical_bytes();
        let manifest = RestoreManifest {
            scopes: &scopes,
            history_len: queue.history_len(),
            logical_bytes: bytes,
            digest: queue.checkpoint_digest(),
        };
        QueueState::restore_checked(
            SWEEP,
            QueueLimits::new(1, 1, bytes),
            manifest,
            queue.into_scopes(),
        )
    }

    #[test]
    fn renewal_keeps_the_exact_deadline_and_cursor_across_restore() -> Result<(), SweepError> {
        let mut queue = retained()?;
        let before = queue.checkpoint_digest();
        assert_eq!(
            renew(&mut queue, SCOPE, lease(1, None), 13, 30),
            Err(SweepError::Stale)
        );
        renew(&mut queue, SCOPE, lease(1, Some(TOKEN)), 13, 16)?;
        assert_eq!(queue.checkpoint_digest(), before);
        renew(&mut queue, SCOPE, lease(1, Some(TOKEN)), 13, 30)?;
        let mut resolved_queue = restore(queue)?;
        let state = resolved_queue.scope(SCOPE).ok_or(SweepError::Stale)?;
        assert_eq!(state.generation(), 1);
        assert_eq!(state.claimed_at_ms(), Some(12));
        assert_eq!(state.until_ms(), Some(30));
        assert_eq!(state.token(), Some(TOKEN));
        assert!(!claimable(state, 29));
        assert!(claimable(state, 30));
        let next_before = resolved_queue.checkpoint_digest();
        assert_eq!(
            renew(&mut resolved_queue, SCOPE, lease(1, Some(TOKEN)), 30, 40),
            Err(SweepError::Stale)
        );
        assert_eq!(resolved_queue.checkpoint_digest(), next_before);
        let receipt = commit(
            &mut resolved_queue,
            SCOPE,
            Page {
                lease: lease(1, Some(TOKEN)),
                observed_at_ms: 29,
                next_token: None,
                continuation_digest: None,
                done: true,
                keep_ms: None,
            },
        )?;
        assert!(!receipt.repeated);
        assert_eq!(receipt.held_until_ms, None);
        assert_eq!(
            resolved_queue
                .scope(SCOPE)
                .ok_or(SweepError::Stale)?
                .outcome(),
            Some(Outcome::Complete)
        );
        Ok(())
    }

    #[test]
    fn expired_release_fences_reclaim_across_restore() -> Result<(), SweepError> {
        let mut queue = retained()?;
        let before = queue.checkpoint_digest();
        let bytes = queue.logical_bytes();
        assert_eq!(
            release(&mut queue, SCOPE, lease(1, None), 21),
            Err(SweepError::Stale)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        release(&mut queue, SCOPE, lease(1, Some(TOKEN)), 21)?;
        let mut resolved_queue = restore(queue)?;
        let state = resolved_queue.scope(SCOPE).ok_or(SweepError::Stale)?;
        assert_eq!(state.generation(), 2);
        assert_eq!(state.claimed_at_ms(), None);
        assert_eq!(state.until_ms(), None);
        assert_eq!(state.token(), Some(TOKEN));
        assert_eq!(state.history(), &[DIGEST]);
        assert_eq!(resolved_queue.history_len(), 1);
        assert_eq!(resolved_queue.logical_bytes(), bytes);
        let grant = claim(&mut resolved_queue, SCOPE, 21, 10)?.ok_or(SweepError::Stale)?;
        assert_eq!(grant.generation, 3);
        let next_before = resolved_queue.checkpoint_digest();
        assert_eq!(
            release(&mut resolved_queue, SCOPE, lease(1, Some(TOKEN)), 21),
            Err(SweepError::Stale)
        );
        assert_eq!(resolved_queue.checkpoint_digest(), next_before);
        Ok(())
    }

    #[test]
    fn invalid_renewal_and_release_overflow_leave_the_lease_unchanged() -> Result<(), SweepError> {
        let mut queue = retained()?;
        queue
            .scopes
            .get_mut(&ScopeAddress::legacy(SCOPE.to_vec()))
            .ok_or(SweepError::Stale)?
            .generation = i64::MAX;
        let before = queue.checkpoint_digest();
        assert_eq!(
            renew(&mut queue, SCOPE, lease(i64::MAX, Some(TOKEN)), -1, 30),
            Err(SweepError::Clock)
        );
        assert_eq!(
            renew(&mut queue, SCOPE, lease(i64::MAX, Some(TOKEN)), 13, 13),
            Err(SweepError::Interval)
        );
        assert_eq!(
            release(&mut queue, SCOPE, lease(i64::MAX, Some(TOKEN)), 13),
            Err(SweepError::Generation)
        );
        assert_eq!(queue.checkpoint_digest(), before);
        Ok(())
    }
}
