use super::*;

impl Budget {
    pub(super) fn register(&self, state: &Arc<State>) -> Result<(), ApiError> {
        let mut accounts = self
            .accounts
            .lock()
            .map_err(|_| ApiError::Permanent("retained quota accounts poisoned".into()))?;
        if accounts.states.len() == MAX_RETAINED_ACCOUNTS {
            accounts.states.retain(|state| state.strong_count() != 0);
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
            accounts.next = if accounts.next.saturating_add(1) < count {
                accounts.next.saturating_add(1)
            } else {
                0
            };
            if let Some(state) = state {
                state.expire_quiescent(now);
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
        // A borrower owns its registry outside this slot. Try-lock prevents
        // pressure on one account from blocking another account's admission.
        let Ok(mut slot) = self.slot.try_lock() else {
            return;
        };
        if slot.failed {
            return;
        }
        let learned_expired = slot
            .idle_since
            .and_then(|since| since.checked_add(LEARNED_IDLE))
            .is_some_and(|expiry| expiry <= now);
        let Some(registry) = &mut slot.registry else {
            return;
        };
        if let Err(error) =
            registry.expire_quiescent(now, learned_expired, self.default_limits, &self.policies)
        {
            slot.failed = true;
            tracing::error!(%error, "retained quota expiry failed");
        }
    }
}
