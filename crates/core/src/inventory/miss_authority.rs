#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! kernel_types {
    ($($item:tt)*) => { $($item)* };
}

#[cfg(inventory_verus)]
macro_rules! kernel_types {
    ($($item:tt)*) => { verus! { $($item)* } };
}

kernel_types! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(state: int))]
    pub enum MissState {
        #[cfg_attr(flux, flux::variant(MissState[0]))]
        Clear,
        #[cfg_attr(flux, flux::variant(MissState[1]))]
        First,
        #[cfg_attr(flux, flux::variant(MissState[2]))]
        Retired,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(observation: int))]
    pub enum ResourceObservation {
        #[cfg_attr(flux, flux::variant(ResourceObservation[0]))]
        Present,
        #[cfg_attr(flux, flux::variant(ResourceObservation[1]))]
        Missing,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    #[cfg_attr(flux, flux::refined_by(relation: int))]
    pub enum SweepRelation {
        #[cfg_attr(flux, flux::variant(SweepRelation[0]))]
        Initial,
        #[cfg_attr(flux, flux::variant(SweepRelation[1]))]
        Comparable,
        #[cfg_attr(flux, flux::variant(SweepRelation[2]))]
        Changed,
    }
}

#[cfg(not(inventory_verus))]
pub const RETIREMENT_THRESHOLD: i64 = 2;

#[cfg(inventory_verus)]
verus! {
    pub const RETIREMENT_THRESHOLD: i64 = 2;

    pub open spec fn miss_count_spec(state: MissState) -> int {
        match state {
            MissState::Clear => 0,
            MissState::First => 1,
            MissState::Retired => RETIREMENT_THRESHOLD as int,
        }
    }

    pub fn miss_count(state: MissState) -> (count: i64)
        ensures count as int == miss_count_spec(state)
    {
        match state {
            MissState::Clear => 0,
            MissState::First => 1,
            MissState::Retired => RETIREMENT_THRESHOLD,
        }
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn miss_count(state: MissState) -> i64 {
    match state {
        MissState::Clear => 0,
        MissState::First => 1,
        MissState::Retired => RETIREMENT_THRESHOLD,
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn completion_is_new_spec(has_last: bool, last: u64, next: u64) -> bool {
        next > 0 && (!has_last || last < next)
    }

    pub open spec fn next_state_spec(
        state: MissState,
        relation: SweepRelation,
        observation: ResourceObservation,
    ) -> MissState {
        match observation {
            ResourceObservation::Present => MissState::Clear,
            ResourceObservation::Missing => match relation {
                SweepRelation::Initial | SweepRelation::Changed => MissState::First,
                SweepRelation::Comparable => match state {
                    MissState::Clear => MissState::First,
                    MissState::First => MissState::Retired,
                    MissState::Retired => MissState::Retired,
                },
            },
        }
    }

    pub open spec fn completed_evidence_state_spec(
        state: MissState,
        evidence: Option<(SweepRelation, ResourceObservation)>,
    ) -> MissState {
        match evidence {
            None => state,
            Some((relation, observation)) => next_state_spec(state, relation, observation),
        }
    }

    pub open spec fn transition_monotone_spec(previous: MissState, next: MissState) -> bool {
        miss_count_spec(next) >= miss_count_spec(previous)
    }
}

#[cfg_attr(flux, flux::sig(fn(has_last: bool, last: u64, next: u64) -> bool[next > 0 && (!has_last || last < next)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == completion_is_new_spec(has_last, last, next),
))]
#[must_use]
pub const fn completion_is_new(has_last: bool, last: u64, next: u64) -> bool {
    next > 0 && (!has_last || last < next)
}

#[cfg_attr(flux, flux::sig(fn(state: MissState[@s], relation: SweepRelation[@r], observation: ResourceObservation[@o]) -> MissState[if o == 0 { 0 } else if r == 0 || r == 2 { 1 } else if s == 0 { 1 } else if s == 1 { 2 } else { 2 }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next == next_state_spec(state, relation, observation),
))]
#[must_use]
pub const fn next_state(
    state: MissState,
    relation: SweepRelation,
    observation: ResourceObservation,
) -> MissState {
    match observation {
        ResourceObservation::Present => MissState::Clear,
        ResourceObservation::Missing => match relation {
            SweepRelation::Initial | SweepRelation::Changed => MissState::First,
            SweepRelation::Comparable => match state {
                MissState::Clear => MissState::First,
                MissState::First => MissState::Retired,
                MissState::Retired => MissState::Retired,
            },
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == completed_evidence_state_spec(state, evidence),
))]
#[must_use]
pub const fn completed_evidence_state(
    state: MissState,
    evidence: Option<(SweepRelation, ResourceObservation)>,
) -> MissState {
    match evidence {
        None => state,
        Some((relation, observation)) => next_state(state, relation, observation),
    }
}

#[cfg_attr(flux, flux::sig(fn(left_generation: u64, right_generation: u64, prefixes_match: bool) -> bool[left_generation == right_generation && prefixes_match]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures
    equal == (left_generation == right_generation && prefixes_match),
))]
#[must_use]
pub const fn authority_is_comparable(
    left_generation: u64,
    right_generation: u64,
    prefixes_match: bool,
) -> bool {
    left_generation == right_generation && prefixes_match
}
