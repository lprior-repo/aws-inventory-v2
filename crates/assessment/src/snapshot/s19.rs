use inventory_core::inventory::miss_authority::RETIREMENT_THRESHOLD;
use inventory_core::inventory::{ResourceKey, ScopeKey};
mod decision;

pub use decision::{MissState, ResourceObservation, SweepRelation};

use std::collections::HashSet;

pub const MAX_COMPLETED_SWEEPS: usize = 16_384;
pub const MAX_SWEEP_ID_BYTES: usize = 128;
pub const MAX_AUTHORITY_PREFIXES: usize = 64;
pub const MAX_AUTHORITY_PREFIX_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum AuthorityError {
    #[error("authority generations are incomplete or inconsistent")]
    Generation,
    #[error("authority has no selected prefixes or too many selected prefixes")]
    PrefixCount,
    #[error("authority prefix is empty, too long, or contains a control character")]
    Prefix,
    #[error("authority prefixes contain duplicates")]
    DuplicatePrefix,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum MissError {
    #[error("completed sweep identity is invalid")]
    SweepIdentity,
    #[error("completed sweep sequence must be positive")]
    SweepSequence,
    #[error("resource and authority scope have different account or region")]
    IdentityMismatch,
    #[error("miss state requires comparable authority provenance")]
    AuthorityProvenance,
    #[error("completed sweep history exceeds the bound")]
    SweepLimit,
    #[error("snapshot state allocation failed")]
    Allocation,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComparableAuthority {
    scope: ScopeKey,
    prefixes: Vec<String>,
    generation: u64,
}

impl ComparableAuthority {
    pub fn new(
        scope: ScopeKey,
        mut selected_prefixes: Vec<String>,
        generation: u64,
        authority_generation: u64,
    ) -> Result<Self, AuthorityError> {
        if generation == 0 || generation != authority_generation {
            return Err(AuthorityError::Generation);
        }
        if selected_prefixes.is_empty() || selected_prefixes.len() > MAX_AUTHORITY_PREFIXES {
            return Err(AuthorityError::PrefixCount);
        }
        if selected_prefixes.iter().any(|prefix| {
            prefix.is_empty()
                || prefix.len() > MAX_AUTHORITY_PREFIX_BYTES
                || prefix.chars().any(char::is_control)
        }) {
            return Err(AuthorityError::Prefix);
        }
        selected_prefixes.sort_unstable();
        if selected_prefixes
            .iter()
            .zip(selected_prefixes.iter().skip(1))
            .any(|(previous, next)| previous == next)
        {
            return Err(AuthorityError::DuplicatePrefix);
        }
        Ok(Self {
            scope,
            prefixes: selected_prefixes,
            generation,
        })
    }

    #[must_use]
    pub fn scope(&self) -> &ScopeKey {
        &self.scope
    }

    #[must_use]
    pub fn selected_prefixes(&self) -> &[String] {
        &self.prefixes
    }

    #[must_use]
    pub fn generation(&self) -> u64 {
        self.generation
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompletedSweepEvidence<'a> {
    Authoritative {
        sweep_id: &'a str,
        sequence: u64,
        authority: &'a ComparableAuthority,
        observation: ResourceObservation,
    },
    Failed {
        sweep_id: &'a str,
        sequence: u64,
    },
    Incomplete {
        sweep_id: &'a str,
        sequence: u64,
    },
    NonComparable {
        sweep_id: &'a str,
        sequence: u64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MissTransition {
    Ignored,
    Replayed,
    Sighted,
    Recovered,
    FirstMiss,
    ThresholdReached,
    AlreadyRetired,
    RebasedSighted,
    RebasedFirstMiss,
}

record! {
    #[derive(Debug)]
    pub struct MissTracker {
        resource: ResourceKey => borrow &ResourceKey,
        scope: ScopeKey => borrow &ScopeKey,
        authority: Option<ComparableAuthority>,
        last_sequence: Option<u64>,
        completed_sweeps: HashSet<String>,
        state: MissState => value,
    }
}

impl MissTracker {
    pub fn restore(
        resource: ResourceKey,
        scope: ScopeKey,
        state: MissState,
        authority: Option<ComparableAuthority>,
        last_sequence: Option<u64>,
        completed_sweep_ids: Vec<String>,
    ) -> Result<Self, MissError> {
        if resource.account != *scope.account() || resource.region != *scope.region() {
            return Err(MissError::IdentityMismatch);
        }
        if matches!(state, MissState::First | MissState::Retired) && authority.is_none() {
            return Err(MissError::AuthorityProvenance);
        }
        if authority
            .as_ref()
            .is_some_and(|value| value.scope() != &scope)
        {
            return Err(MissError::IdentityMismatch);
        }
        if last_sequence.is_some_and(|sequence| sequence == 0) {
            return Err(MissError::SweepSequence);
        }
        if last_sequence.is_some() != !completed_sweep_ids.is_empty()
            || (authority.is_some() && last_sequence.is_none())
        {
            return Err(MissError::AuthorityProvenance);
        }
        if completed_sweep_ids.len() > MAX_COMPLETED_SWEEPS {
            return Err(MissError::SweepLimit);
        }
        if matches!(state, MissState::First | MissState::Retired)
            && (completed_sweep_ids.is_empty() || last_sequence.is_none())
        {
            return Err(MissError::AuthorityProvenance);
        }
        let retirement_threshold =
            usize::try_from(RETIREMENT_THRESHOLD).map_err(|_| MissError::AuthorityProvenance)?;
        if state == MissState::Retired && completed_sweep_ids.len() < retirement_threshold {
            return Err(MissError::AuthorityProvenance);
        }
        let mut completed_sweeps = HashSet::new();
        completed_sweeps
            .try_reserve(completed_sweep_ids.len())
            .map_err(|_| MissError::Allocation)?;
        for sweep_id in completed_sweep_ids {
            if !valid_sweep_id(&sweep_id) || !completed_sweeps.insert(sweep_id) {
                return Err(MissError::SweepIdentity);
            }
        }
        Ok(Self {
            resource,
            scope,
            authority,
            last_sequence,
            completed_sweeps,
            state,
        })
    }

    #[must_use]
    pub fn authority(&self) -> Option<&ComparableAuthority> {
        self.authority.as_ref()
    }

    #[must_use]
    pub fn completed_sweep_ids(&self) -> &HashSet<String> {
        &self.completed_sweeps
    }

    pub fn new(resource: ResourceKey, scope: ScopeKey) -> Result<Self, MissError> {
        if resource.account != *scope.account() || resource.region != *scope.region() {
            return Err(MissError::IdentityMismatch);
        }
        Ok(Self {
            resource,
            scope,
            authority: None,
            last_sequence: None,
            completed_sweeps: HashSet::new(),
            state: MissState::Clear,
        })
    }

    #[must_use]
    pub fn completed_sweeps(&self) -> usize {
        self.completed_sweeps.len()
    }

    #[must_use]
    pub fn last_sequence(&self) -> Option<u64> {
        self.last_sequence
    }

    pub fn observe(
        &mut self,
        evidence: CompletedSweepEvidence<'_>,
    ) -> Result<MissTransition, MissError> {
        let (sweep_id, sequence, authoritative) = match evidence {
            CompletedSweepEvidence::Authoritative {
                sweep_id,
                sequence,
                authority,
                observation,
            } => (sweep_id, sequence, Some((authority, observation))),
            CompletedSweepEvidence::Failed { sweep_id, sequence }
            | CompletedSweepEvidence::Incomplete { sweep_id, sequence }
            | CompletedSweepEvidence::NonComparable { sweep_id, sequence } => {
                (sweep_id, sequence, None)
            }
        };
        if !valid_sweep_id(sweep_id) {
            return Err(MissError::SweepIdentity);
        }
        if sequence == 0 {
            return Err(MissError::SweepSequence);
        }
        if self.is_replay(sweep_id, sequence) {
            return Ok(MissTransition::Replayed);
        }
        self.ensure_capacity()?;
        let Some((authority, observation)) = authoritative else {
            return self.record_unusable_completion(sweep_id, sequence);
        };
        if authority.scope() != &self.scope {
            return self.record_unusable_completion(sweep_id, sequence);
        }
        self.record_completion(sweep_id, sequence)?;
        Ok(self.apply_authoritative(authority, observation))
    }

    fn is_replay(&self, sweep_id: &str, sequence: u64) -> bool {
        self.completed_sweeps.contains(sweep_id)
            || match self.last_sequence {
                Some(last) => !decision::completion_is_new(true, last, sequence),
                None => !decision::completion_is_new(false, 0, sequence),
            }
    }

    fn ensure_capacity(&self) -> Result<(), MissError> {
        if self.completed_sweeps.len() >= MAX_COMPLETED_SWEEPS {
            Err(MissError::SweepLimit)
        } else {
            Ok(())
        }
    }
    fn record_unusable_completion(
        &mut self,
        sweep_id: &str,
        sequence: u64,
    ) -> Result<MissTransition, MissError> {
        self.record_completion(sweep_id, sequence)?;
        Ok(MissTransition::Ignored)
    }

    fn record_completion(&mut self, sweep_id: &str, sequence: u64) -> Result<(), MissError> {
        self.completed_sweeps
            .try_reserve(1)
            .map_err(|_| MissError::Allocation)?;
        let mut owned_sweep_id = String::new();
        owned_sweep_id
            .try_reserve_exact(sweep_id.len())
            .map_err(|_| MissError::Allocation)?;
        owned_sweep_id.push_str(sweep_id);
        self.completed_sweeps.insert(owned_sweep_id);
        self.last_sequence = Some(sequence);
        Ok(())
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    fn apply_authoritative(
        &mut self,
        authority: &ComparableAuthority,
        observation: ResourceObservation,
    ) -> MissTransition {
        let previous = self.state;
        let relation = self.relation_to(authority);
        self.update_authority(authority, relation);
        self.state = decision::completed_evidence_state(previous, Some((relation, observation)));
        Self::transition_for(relation, observation, previous)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    fn relation_to(&self, authority: &ComparableAuthority) -> SweepRelation {
        match self.authority.as_ref() {
            None => SweepRelation::Initial,
            Some(previous)
                if decision::authority_is_comparable(
                    previous.generation,
                    authority.generation,
                    previous.prefixes == authority.prefixes,
                ) =>
            {
                SweepRelation::Comparable
            }
            Some(_) => SweepRelation::Changed,
        }
    }

    fn update_authority(&mut self, authority: &ComparableAuthority, relation: SweepRelation) {
        if relation != SweepRelation::Comparable {
            self.authority = Some(authority.clone());
        }
    }

    fn transition_for(
        relation: SweepRelation,
        observation: ResourceObservation,
        previous: MissState,
    ) -> MissTransition {
        match (relation, observation, previous) {
            (
                SweepRelation::Initial | SweepRelation::Comparable,
                ResourceObservation::Present,
                MissState::Retired,
            ) => MissTransition::Recovered,
            (SweepRelation::Changed, ResourceObservation::Present, _) => {
                MissTransition::RebasedSighted
            }
            (
                SweepRelation::Initial | SweepRelation::Comparable,
                ResourceObservation::Present,
                _,
            ) => MissTransition::Sighted,
            (SweepRelation::Initial, ResourceObservation::Missing, _) => MissTransition::FirstMiss,
            (SweepRelation::Changed, ResourceObservation::Missing, _) => {
                MissTransition::RebasedFirstMiss
            }
            (SweepRelation::Comparable, ResourceObservation::Missing, MissState::Clear) => {
                MissTransition::FirstMiss
            }
            (SweepRelation::Comparable, ResourceObservation::Missing, MissState::First) => {
                MissTransition::ThresholdReached
            }
            (SweepRelation::Comparable, ResourceObservation::Missing, MissState::Retired) => {
                MissTransition::AlreadyRetired
            }
        }
    }
}

fn valid_sweep_id(sweep_id: &str) -> bool {
    !sweep_id.is_empty()
        && sweep_id.len() <= MAX_SWEEP_ID_BYTES
        && !sweep_id.chars().any(char::is_control)
}
