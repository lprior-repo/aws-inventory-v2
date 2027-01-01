use super::{ApiError, Arc, Evicted, Instant, OwnedSemaphorePermit, QuotaBudget, Registry};

impl Registry {
    pub(in crate::limiter) fn with_budget(budget: QuotaBudget) -> Self {
        Self {
            budget: Some(budget),
            ..Self::default()
        }
    }

    pub(in crate::limiter) fn restart_job(&mut self) -> Result<(), ApiError> {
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
        self.retired.clear();
        Ok(())
    }

    pub(super) fn reserve_key(&self, key: &str) -> Result<Option<OwnedSemaphorePermit>, ApiError> {
        if self.learned.contains_key(key) {
            return Ok(None);
        }
        self.budget.as_ref().map(QuotaBudget::reserve).transpose()
    }

    pub(super) fn retain_key(&mut self, permit: Option<OwnedSemaphorePermit>) {
        let Some(present_permit) = permit else {
            return;
        };
        if let Some(retained) = &mut self.retained {
            retained.merge(present_permit);
        } else {
            self.retained = Some(present_permit);
        }
    }

    pub(super) fn release_key(&mut self) -> Result<(), ApiError> {
        let permit = self
            .retained
            .as_mut()
            .and_then(|retained| retained.split(1));
        if self.budget.is_some() && permit.is_none() {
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
    ) -> Result<(), ApiError> {
        if !learned_expired {
            return Ok(());
        }
        let keys = self
            .buckets
            .iter()
            .filter(|(_, bucket)| bucket.cooldown_elapsed(now))
            .map(|(key, _)| key.clone())
            .collect::<Vec<_>>();
        keys.iter()
            .try_fold(Evicted::default(), |evicted, key| self.remove(evicted, key))?;
        let learned = self.learned.len();
        self.learned.clear();
        if learned != 0 {
            self.release_keys(learned)?;
            self.buckets.shrink_to_fit();
            self.learned.shrink_to_fit();
        }
        self.retired.clear();
        Ok(())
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
}
