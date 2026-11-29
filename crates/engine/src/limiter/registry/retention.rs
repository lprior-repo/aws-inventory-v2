use super::*;

impl Registry {
    pub(in crate::limiter) fn with_budget(budget: QuotaBudget) -> Self {
        Self {
            budget: Some(budget),
            ..Self::default()
        }
    }

    pub(in crate::limiter) fn restart_job(&mut self) -> Result<(), ApiError> {
        // Borrowed execution futures keep their executor alive. No public API
        // exposes buckets, so a returned registry must own every bucket alone.
        for bucket in self.buckets.values() {
            if Arc::strong_count(bucket) != 1 || bucket.state.is_poisoned() {
                return Err(ApiError::Permanent(
                    "retained quota bucket is still borrowed or poisoned".into(),
                ));
            }
        }
        for bucket in self.buckets.values_mut() {
            Arc::get_mut(bucket)
                .ok_or_else(|| ApiError::Permanent("retained quota bucket is borrowed".into()))?
                .restart_job()?;
        }
        Ok(())
    }

    pub(super) fn reserve_key(&self, key: &str) -> Result<Option<OwnedSemaphorePermit>, ApiError> {
        if self.learned.contains_key(key) {
            return Ok(None);
        }
        self.budget.as_ref().map(QuotaBudget::reserve).transpose()
    }

    pub(super) fn retain_key(&mut self, permit: Option<OwnedSemaphorePermit>) {
        let Some(permit) = permit else {
            return;
        };
        if let Some(retained) = &mut self.retained {
            // Every permit comes from this registry's immutable shared budget.
            retained.merge(permit);
        } else {
            self.retained = Some(permit);
        }
    }

    pub(super) fn release_key(&mut self) -> Result<(), ApiError> {
        self.release_keys(1)
    }

    fn release_keys(&mut self, count: usize) -> Result<(), ApiError> {
        if self.budget.is_none() {
            return Ok(());
        }
        let permit = self
            .retained
            .as_mut()
            .and_then(|retained| retained.split(count));
        if permit.is_none() {
            return Err(ApiError::Permanent(
                "retained quota accounting underflow".into(),
            ));
        }
        drop(permit);
        Ok(())
    }

    pub(in crate::limiter) fn expire_quiescent(
        &mut self,
        now: Instant,
        learned_expired: bool,
        default: ValidatedLimits,
        policies: &BTreeMap<String, ValidatedLimits>,
    ) -> Result<(), ApiError> {
        let before = self.buckets.len().saturating_add(self.learned.len());
        self.buckets.retain(|key, bucket| {
            let initial = policies.get(key).copied().unwrap_or(default).rate;
            !bucket.can_expire(initial, now, learned_expired)
        });
        self.learned.retain(|key, rate| {
            let initial = policies.get(key).copied().unwrap_or(default).rate;
            !learned_expired && rate.protects_learning(initial)
        });
        let after = self.buckets.len().saturating_add(self.learned.len());
        let removed = before.saturating_sub(after);
        if removed != 0 {
            self.release_keys(removed)?;
            // Release sparse tables too: an entry bound must not leave one
            // account's former peak allocation attached to every idle account.
            self.buckets.shrink_to_fit();
            self.learned.shrink_to_fit();
        }
        Ok(())
    }
}
