use super::{
    ApiError, Arc, Budget, Instant, LEARNED_IDLE, MAX_RETAINED_ACCOUNTS, OwnedSemaphorePermit,
    State, Weak,
};

impl Budget {
    pub(super) fn register(&self, state: &Arc<State>) -> Result<(), ApiError> {
        let mut accounts = self
            .accounts
            .lock()
            .map_err(|_| ApiError::Permanent("retained quota accounts poisoned".into()))?;
        if accounts.states.len() == MAX_RETAINED_ACCOUNTS {
            accounts
                .states
                .retain(|item_state| item_state.strong_count() != 0);
            accounts.next = 0;
        }
        if accounts.states.len() == MAX_RETAINED_ACCOUNTS {
            return Err(ApiError::Exhausted(
                "retained quota account capacity reached".into(),
            ));
        }
        accounts
            .states
            .try_reserve(1)
            .map_err(|_| ApiError::Exhausted("retained quota account allocation failed".into()))?;
        accounts.states.push(Arc::downgrade(state));
        Ok(())
    }

    pub(super) fn reserve_after_expiry(
        &self,
    ) -> Result<OwnedSemaphorePermit, tokio::sync::TryAcquireError> {
        let Ok(mut accounts) = self.accounts.lock() else {
            return Arc::clone(&self.slots).try_acquire_owned();
        };
        let now = Instant::now();
        let count = accounts.states.len();
        for _ in 0..count {
            let state = accounts.states.get(accounts.next).and_then(Weak::upgrade);
            accounts.next = next_account(accounts.next, count);
            if let Some(present_state) = state {
                present_state.expire_quiescent(now);
            }
            if let Ok(permit) = Arc::clone(&self.slots).try_acquire_owned() {
                return Ok(permit);
            }
        }
        Arc::clone(&self.slots).try_acquire_owned()
    }
}

impl State {
    fn expire_quiescent(&self, now: Instant) {
        let Ok(mut slot) = self.slot.try_lock() else {
            return;
        };
        if slot.failed {
            return;
        }
        let learned_expired = learned_expired(slot.idle_since, now);
        let Some(registry) = &mut slot.registry else {
            return;
        };
        if let Err(error) = registry.expire_quiescent(now, learned_expired) {
            slot.failed = true;
            tracing::error!(%error, "retained quota expiry failed");
        }
    }
}

fn next_account(current: usize, count: usize) -> usize {
    if current.saturating_add(1) < count {
        current.saturating_add(1)
    } else {
        0
    }
}

fn learned_expired(idle_since: Option<Instant>, now: Instant) -> bool {
    idle_since
        .and_then(|since| since.checked_add(LEARNED_IDLE))
        .is_some_and(|expiry| expiry <= now)
}

#[cfg(test)]
mod quota_core {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn expiry_requires_idle_slot_and_includes_deadline() {
        let now = Instant::now();
        assert!(!learned_expired(None, now));
        assert!(!learned_expired(Some(now), now));
        assert!(learned_expired(
            Some(now),
            now.checked_add(LEARNED_IDLE).unwrap_or(now)
        ));
    }

    proptest! {
        #[test]
        fn pressure_scan_visits_each_account_once(count in 1..128usize, seed in 0..128usize) {
            let start = seed.checked_rem(count).unwrap_or_default();
            let mut cursor = start;
            let mut seen = std::collections::BTreeSet::new();
            for _ in 0..count {
                prop_assert!(cursor < count);
                prop_assert!(seen.insert(cursor));
                cursor = next_account(cursor, count);
            }
            prop_assert_eq!(cursor, start);
        }
    }
}
