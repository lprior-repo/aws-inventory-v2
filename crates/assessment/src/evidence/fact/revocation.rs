use super::{
    AmountBasis, CoverageClass, DOMAIN_TAG, DedupOutcome, Eligibility, EvidenceContext, FactError,
    Field, Finding, FindingLog, MAX_LOG_ENTRIES, MAX_PROVENANCE_SOURCES, ObservationInput,
    ObservationKey, ReasonCode, ResourceScope, STABLE_ID_BYTES, amount_basis_code,
    coverage_discriminant, hash_field, identity_digest, reason_discriminant,
};
use sha2::{Digest, Sha256};

fn observation_requires_revocation(input: &ObservationInput<'_>) -> bool {
    input.context.eligibility() != Eligibility::Eligible
        || matches!(input.context.scope(), ResourceScope::Unknown)
        || input.coverage_class != CoverageClass::Fresh
        || input.reason_code != ReasonCode::None
        || !matches!(
            input.amount_basis,
            AmountBasis::Gross { .. } | AmountBasis::KnownZero
        )
}

fn observation_fingerprint(
    input: &ObservationInput<'_>,
) -> Result<[u8; STABLE_ID_BYTES], FactError> {
    let mut hasher = Sha256::new();
    hasher.update([DOMAIN_TAG, 0x52]);
    hash_field(&mut hasher, input.evidence_source, Field::EvidenceSource)?;
    hasher.update(input.evidence_reference.as_bytes());
    hasher.update(input.period.to_le_bytes());
    hasher.update([match input.context.eligibility {
        Eligibility::Eligible => 0,
        Eligibility::DefaultResource => 1,
        Eligibility::Unknown => 2,
    }]);
    match input.context.scope {
        ResourceScope::Known(scope) => {
            hasher.update([0]);
            hasher.update(scope.len.to_le_bytes());
            hasher.update(scope.as_bytes());
        }
        ResourceScope::Unknown => hasher.update([1]),
    }
    hasher.update([coverage_discriminant(input.coverage_class)]);
    hasher.update([reason_discriminant(input.reason_code)]);
    hasher.update(input.observed_at_ms.to_le_bytes());
    hasher.update(input.confidence_permille.to_le_bytes());
    hasher.update([amount_basis_code(input.amount_basis)]);
    hasher.update(super::decision::micros(input.amount_basis).to_le_bytes());
    Ok(hasher.finalize().into())
}

pub(super) fn merge_context(
    existing: EvidenceContext,
    incoming: EvidenceContext,
) -> EvidenceContext {
    let eligibility = if existing.eligibility == Eligibility::DefaultResource
        || incoming.eligibility == Eligibility::DefaultResource
    {
        Eligibility::DefaultResource
    } else if existing.eligibility == incoming.eligibility {
        existing.eligibility
    } else {
        Eligibility::Unknown
    };
    let scope = match (existing.scope, incoming.scope) {
        (ResourceScope::Known(left), ResourceScope::Known(right)) if left == right => {
            ResourceScope::Known(left)
        }
        _ => ResourceScope::Unknown,
    };
    EvidenceContext { eligibility, scope }
}

impl Finding {
    pub(super) fn has_assessment_basis(&self) -> bool {
        self.envelope.context().eligibility() == Eligibility::Eligible
            && self.envelope.coverage_class() == CoverageClass::Fresh
            && self.envelope.reason_code() == ReasonCode::None
            && matches!(
                self.envelope.amount_basis(),
                AmountBasis::Gross { .. } | AmountBasis::KnownZero
            )
    }

    pub(super) fn require_newer_than(&self, through: u64) -> Result<(), FactError> {
        if self
            .provenance()
            .iter()
            .any(|source| source.observation().observed_at_ms() <= through)
        {
            return Err(FactError::RevokedObservation);
        }
        Ok(())
    }
}

impl FindingLog {
    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires super::decision::unique_finding_keys(old(self).entries@),
        ensures super::decision::unique_finding_keys(final(self).entries@),
    ))]
    pub(super) fn reject_observation(
        &mut self,
        input: &ObservationInput<'_>,
        error: FactError,
    ) -> Result<(), FactError> {
        let Ok(stable_id) = identity_digest(input.rule_id, input.rule_version, input.subject_key)
        else {
            return Ok(());
        };
        let key = ObservationKey {
            stable_id,
            period: input.period,
        };
        let active = self
            .entries
            .iter()
            .position(|entry| entry.observation_key() == key);
        let revoked = self.revoked.iter().position(|entry| entry.key == key);
        let Some(context) = active
            .and_then(|index| self.entries.get(index))
            .map(|stored| stored.envelope.context())
            .or_else(|| {
                revoked
                    .and_then(|index| self.revoked.get(index))
                    .map(|entry| entry.context)
            })
        else {
            return Ok(());
        };
        if !observation_requires_revocation(input) && context == input.context {
            return Ok(());
        }
        let timestamp =
            (error != FactError::InvalidObservationTime).then_some(input.observed_at_ms);
        let tracking = if timestamp.is_none() {
            self.remember_invalid_clock(key, input)
        } else {
            Ok(true)
        };
        if tracking == Ok(false) {
            return Ok(());
        }
        if let Some(index) = active
            && let Some(entry) = self.entries.get(index)
            && entry.has_assessment_basis()
            && !entry
                .revoked_through
                .zip(timestamp)
                .is_some_and(|(cutoff, at)| at <= cutoff)
        {
            self.revoke(index, timestamp);
        } else if let Some(at) = timestamp {
            if let Some(entry) = revoked.and_then(|index| self.revoked.get_mut(index)) {
                entry.through = entry.through.max(at);
            } else if let Some(cutoff) = active
                .and_then(|index| self.entries.get_mut(index))
                .and_then(|entry| entry.revoked_through.as_mut())
            {
                *cutoff = (*cutoff).max(at);
            }
        }
        tracking.map(|_| ())
    }

    fn stored_count(&self) -> usize {
        self.entries.len().saturating_add(self.revoked.len())
    }

    fn remember_invalid_clock(
        &mut self,
        key: ObservationKey,
        input: &ObservationInput<'_>,
    ) -> Result<bool, FactError> {
        let fingerprint = observation_fingerprint(input)?;
        let mut count = 0_usize;
        for (prior_key, prior) in &self.invalid_replays {
            if *prior_key == key {
                if *prior == fingerprint {
                    return Ok(false);
                }
                count = count.saturating_add(1);
            }
        }
        if count >= MAX_PROVENANCE_SOURCES {
            return Err(FactError::ProvenanceFull {
                capacity: MAX_PROVENANCE_SOURCES,
            });
        }
        if self.invalid_replays.len() >= super::MAX_INVALID_REPLAYS {
            return Err(FactError::InvalidReplayFull {
                capacity: super::MAX_INVALID_REPLAYS,
            });
        }
        self.invalid_replays
            .try_reserve(1)
            .map_err(|_| FactError::AllocationFailed)?;
        self.invalid_replays.push((key, fingerprint));
        Ok(true)
    }

    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires
            super::decision::unique_finding_keys(old(self).entries@),
            index < old(self).entries@.len(),
        ensures
            final(self).entries@ == old(self).entries@.remove(index as int),
            final(self).revoked@.len() == old(self).revoked@.len() + 1,
            final(self).revoked@[old(self).revoked@.len()].key
                == old(self).entries@[index as int].observation_key_model(),
            super::decision::unique_finding_keys(final(self).entries@),
    ))]
    pub(super) fn revoke(&mut self, index: usize, observed_at_ms: Option<u64>) {
        let removed = super::decision::remove_entry(&mut self.entries, index);
        let key = removed.observation_key();
        #[cfg(inventory_verus)]
        proof! {
            assert(key == old(self).entries@[index as int].observation_key_model());
            assert(super::decision::unique_finding_keys(self.entries@));
        }
        let context = removed.envelope.context();
        let through = removed
            .provenance()
            .iter()
            .map(|source| source.observation().observed_at_ms())
            .chain(observed_at_ms)
            .fold(removed.envelope.observed_at_ms(), u64::max);
        self.revoked.push(super::RevokedObservation {
            key,
            context,
            through,
        });
    }

    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires
            super::decision::unique_finding_keys(old(self).entries@),
            forall|i: int| 0 <= i < old(self).entries@.len() ==>
                #[trigger] super::decision::finding_key(old(self).entries@[i])
                    != super::decision::finding_key(*finding),
        ensures
            result is Ok ==> final(self).entries@.len() == old(self).entries@.len() + 1,
            result is Ok ==> super::decision::finding_key(
                final(self).entries@[old(self).entries@.len()]
            ) == super::decision::finding_key(*finding),
            result is Err ==> final(self).entries@ == old(self).entries@,
            super::decision::unique_finding_keys(final(self).entries@),
    ))]
    pub(super) fn insert_finding(&mut self, finding: &Finding) -> Result<DedupOutcome, FactError> {
        let key = finding.observation_key();
        let prior = self
            .revoked
            .iter()
            .enumerate()
            .find(|(_, revoked)| revoked.key == key);
        #[cfg(inventory_verus)]
        proof! {
            assert(self.revoked@.len() == old(self).revoked@.len());
            assert(self.entries@ == old(self).entries@);
        }
        if let Some((index, revoked)) = prior {
            let through = revoked.through;
            if finding.envelope.observed_at_ms() != through
                || finding.envelope.amount_basis() != super::AmountBasis::Absent
            {
                finding.require_newer_than(through)?;
            }
            self.revoked.swap_remove(index);
            let recovered = Finding {
                revoked_through: Some(through),
                ..*finding
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(super::decision::finding_key(recovered)
                    == super::decision::finding_key(*finding));
                assert forall|i: int| 0 <= i < self.entries@.len()
                    implies super::decision::finding_key(self.entries@[i])
                        != super::decision::finding_key(recovered) by {
                    assert(super::decision::finding_key(self.entries@[i])
                        != super::decision::finding_key(*finding));
                }
                assert(super::decision::unique_finding_keys(self.entries@));
            }
            super::decision::append_distinct(&mut self.entries, recovered);
        } else {
            if self.stored_count() >= MAX_LOG_ENTRIES {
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
            #[cfg(inventory_verus)]
            proof! {
                assert forall|i: int| 0 <= i < self.entries@.len()
                    implies super::decision::finding_key(self.entries@[i])
                        != super::decision::finding_key(*finding) by {
                    assert(super::decision::finding_key(self.entries@[i])
                        != super::decision::finding_key(*finding));
                }
                assert(super::decision::unique_finding_keys(self.entries@));
            }
            super::decision::append_distinct(&mut self.entries, *finding);
        }
        Ok(DedupOutcome::Added)
    }

    /// Retract only the finding with the incoming rule/version/subject/period
    /// identity, then select the incoming observation as its replacement.
    ///
    /// Unlike `record`, this explicit operation always selects the incoming
    /// observation rather than applying canonical disposition preferences. It
    /// retains every prior distinct provenance when capacity permits. Every
    /// distinct replacement must be strictly newer than all retained
    /// observations and the prior revocation cutoff. The replacement stores
    /// that newer timestamp as its own cutoff so stale replays cannot restore
    /// an earlier claim. Exact selected-provenance replays are deduplicated
    /// without mutation. Other subjects and periods are untouched.
    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires
            super::decision::unique_finding_keys(old(self).entries@),
        ensures
            super::decision::unique_finding_keys(final(self).entries@),
    ))]
    pub fn retract_subject(&mut self, finding: &Finding) -> Result<DedupOutcome, FactError> {
        if finding.provenance_len != 1 || finding.revoked_through.is_some() {
            return Err(FactError::AggregateObservation);
        }
        let identity = super::decision::finding_identity(finding);
        #[cfg(inventory_verus)]
        proof! {
            assert(identity.key_view() == super::decision::finding_key(*finding));
        }
        let position = super::decision::finding_position(&self.entries, identity);
        if let Some(index) = position {
            let stored = *self
                .entries
                .get(index)
                .ok_or(FactError::AggregateObservation)?;
            if stored.selected_provenance() == finding.selected_provenance() {
                return Ok(DedupOutcome::Duplicate {
                    observation_key: stored.observation_key(),
                });
            }
            match super::decision::cutoff_decision(&stored, finding) {
                super::decision::CutoffDecision::Proceed => {}
                super::decision::CutoffDecision::Duplicate(snapshot) => {
                    return Ok(DedupOutcome::Duplicate {
                        observation_key: snapshot.observation_key(),
                    });
                }
                super::decision::CutoffDecision::Reject => {
                    return Err(FactError::RevokedObservation);
                }
            }
            let observed_through = stored
                .provenance()
                .iter()
                .map(|source| source.observation().observed_at_ms())
                .fold(stored.envelope.observed_at_ms(), u64::max);
            let stored_through = stored
                .revoked_through
                .map_or(observed_through, |cutoff| cutoff.max(observed_through));
            let through = finding.envelope.observed_at_ms();
            if through <= stored_through {
                return Err(FactError::RevokedObservation);
            }

            if stored.provenance().len() >= MAX_PROVENANCE_SOURCES {
                if stored.has_assessment_basis()
                    && (finding.envelope().next_action() != super::NextAction::Assess
                        || stored.envelope().context() != finding.envelope().context())
                {
                    self.revoked
                        .try_reserve(1)
                        .map_err(|_| FactError::AllocationFailed)?;
                    self.revoke(index, Some(through));
                }
                return Err(FactError::ProvenanceFull {
                    capacity: MAX_PROVENANCE_SOURCES,
                });
            }
            let retained = stored.provenance();
            let retained_len = retained.len();
            let mut recovered = Finding {
                revoked_through: Some(through),
                ..*finding
            };
            let mut source_index = 0usize;
            #[cfg_attr(inventory_verus, verus_spec(
                invariant source_index <= retained_len,
                retained_len == retained@.len(),
                decreases retained_len - source_index,
            ))]
            while source_index < retained_len {
                let Some(source) = retained.get(source_index) else {
                    return Err(FactError::ProvenanceFull {
                        capacity: MAX_PROVENANCE_SOURCES,
                    });
                };
                let Some(slot) = recovered.provenance.get_mut(source_index.saturating_add(1))
                else {
                    return Err(FactError::ProvenanceFull {
                        capacity: MAX_PROVENANCE_SOURCES,
                    });
                };
                *slot = *source;
                source_index = source_index.saturating_add(1);
            }
            recovered.provenance_len = stored.provenance_len.saturating_add(1);
            if recovered.provenance_len > 2
                && let Some(sources) = recovered
                    .provenance
                    .get_mut(1..usize::from(recovered.provenance_len))
            {
                sources.sort_unstable_by(super::EvidenceProvenance::secondary_order);
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(super::decision::finding_key(recovered) == identity.key_view());
                assert(identity.key_view() == super::decision::finding_key(*finding));
            }
            super::decision::replace_entry(&mut self.entries, index, recovered);
            return Ok(DedupOutcome::Replaced {
                observation_key: finding.observation_key(),
            });
        }

        #[cfg(inventory_verus)]
        proof! {
            assert(position.is_none());
            assert forall|i: int| 0 <= i < self.entries@.len()
                implies #[trigger] super::decision::finding_key(self.entries@[i])
                    != super::decision::finding_key(*finding) by {
                assert(super::decision::finding_key(self.entries@[i]) != identity.key_view());
                assert(identity.key_view() == super::decision::finding_key(*finding));
            }
        }
        let key = finding.observation_key();
        if let Some((index, revoked)) = self
            .revoked
            .iter()
            .enumerate()
            .find(|(_, revoked)| revoked.key == key)
        {
            let through = finding.envelope.observed_at_ms();
            if through <= revoked.through {
                return Err(FactError::RevokedObservation);
            }
            self.entries
                .try_reserve(1)
                .map_err(|_| FactError::AllocationFailed)?;
            self.revoked.swap_remove(index);
            let recovered = Finding {
                revoked_through: Some(through),
                ..*finding
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(super::decision::finding_key(recovered)
                    == super::decision::finding_key(*finding));
            }
            super::decision::append_distinct(&mut self.entries, recovered);
            return Ok(DedupOutcome::Added);
        }

        if self.stored_count() >= MAX_LOG_ENTRIES {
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
        let recovered = Finding {
            revoked_through: Some(finding.envelope.observed_at_ms()),
            ..*finding
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(super::decision::finding_key(recovered)
                == super::decision::finding_key(*finding));
        }
        super::decision::append_distinct(&mut self.entries, recovered);
        Ok(DedupOutcome::Added)
    }
}
