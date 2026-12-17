use super::{
    DedupOutcome, FactError, Finding, FindingLog, MAX_LOG_ENTRIES, NextAction, ObservationInput,
    ObservationKey, decision, identity_digest,
};

impl FindingLog {
    pub(super) fn reject_observation(&mut self, input: &ObservationInput<'_>) {
        let rejected = || decision::Identity {
            rule: input.rule_id,
            version: input.rule_version,
            subject: input.subject_key,
            period: input.period,
        };
        if let Some(index) = self.entries.iter().position(|entry| {
            entry.envelope.next_action() == NextAction::Assess
                && decision::finding_matches(entry.identity(), rejected())
        }) {
            self.revoke(index, input.observed_at_ms);
        } else if !self.revoked.is_empty()
            && let Ok(stable_id) =
                identity_digest(input.rule_id, input.rule_version, input.subject_key)
        {
            let rejected_key = ObservationKey {
                stable_id,
                period: input.period,
            };
            if let Some((_, through)) = self
                .revoked
                .iter_mut()
                .find(|(key, _)| *key == rejected_key)
            {
                *through = (*through).max(input.observed_at_ms);
            }
        }
    }

    pub(super) fn revoke(&mut self, index: usize, observed_at_ms: u64) {
        let entry = self.entries.remove(index);
        let through = entry
            .provenance()
            .iter()
            .fold(observed_at_ms, |latest, source| {
                latest.max(source.observation().observed_at_ms())
            });
        self.revoked.push((entry.observation_key(), through));
    }

    pub(super) fn insert_finding(&mut self, finding: &Finding) -> Result<DedupOutcome, FactError> {
        let key = finding.observation_key();
        let prior = self.revoked.iter().position(|(stored, _)| *stored == key);
        if let Some(index) = prior {
            if self
                .revoked
                .get(index)
                .is_some_and(|(_, through)| finding.envelope.observed_at_ms() <= *through)
            {
                return Err(FactError::RevokedObservation);
            }
            self.revoked.swap_remove(index);
        } else {
            if self.entries.len().saturating_add(self.revoked.len()) >= MAX_LOG_ENTRIES {
                return Err(FactError::LogFull {
                    capacity: MAX_LOG_ENTRIES,
                });
            }
            self.entries
                .try_reserve(self.revoked.len().saturating_add(1))
                .map_err(|_| FactError::AllocationFailed)?;
            self.revoked
                .try_reserve(self.entries.len().saturating_add(1))
                .map_err(|_| FactError::AllocationFailed)?;
        }
        self.entries.push(*finding);
        Ok(DedupOutcome::Added)
    }
}
