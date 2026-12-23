#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "flux_core.rs"]
mod flux_core;

#[cfg(not(inventory_verus))]
pub use flux_core::COMPLETE_30_DAY_COVERAGE;
#[cfg(inventory_verus)]
verus! {
pub use flux_core::COMPLETE_30_DAY_COVERAGE;
}
pub(crate) use flux_core::{
    asg_excess_units, observation_admissible, reservation_excess_units,
    scheduled_demand_within_ceiling, threshold_met,
};
#[cfg(inventory_verus)]
verus! {
use flux_core::complete_coverage_spec;
}
#[cfg(not(inventory_verus))]
pub(super) const REQUIRED_LOOKBACK_DAYS: i128 = 30;
#[cfg(not(inventory_verus))]
pub(crate) const ASG_SCHEDULED_DEMAND_CEILING: i128 = 2;
#[cfg(not(inventory_verus))]
pub(crate) const MIN_ASG_FLOOR_UNITS: i128 = 4;
#[cfg(inventory_verus)]
verus! {
pub(super) const REQUIRED_LOOKBACK_DAYS: i128 = 30;
pub(crate) const ASG_SCHEDULED_DEMAND_CEILING: i128 = 2;
pub(crate) const MIN_ASG_FLOOR_UNITS: i128 = 4;
}
#[cfg(inventory_verus)]
use flux_core::{
    asg_excess_units_spec, observation_admissible_spec, reservation_excess_units_spec,
    scheduled_demand_within_ceiling_spec, threshold_met_spec,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Check {
    Reservation,
    Asg,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Reservation,
    Asg,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
    ScheduledReserve,
    FailoverReserve,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    MissingObservation,
    ShortObservation,
    IncompleteDependencyScope,
    MissingSignal,
    MissingHealthPolicy,
    InvalidQuantity,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub check: Check,
    pub kind: Kind,
    pub lookback_days: Option<i128>,
    pub covered_days: Option<u32>,
    pub usage_coverage: Option<u32>,
    pub schedule_coverage: Option<u32>,
    pub dependency_scope_complete: bool,
    pub reserved_units: Option<i128>,
    pub peak_used_units: Option<i128>,
    pub min_size: Option<i128>,
    pub peak_scheduled_demand: Option<i128>,
    pub health_policy_complete: bool,
    pub failover_reserve: Option<bool>,
    pub exclusion: Option<Exclusion>,
    pub threshold_units: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    NoMatch,
    ReservationExcess {
        reserved_units: i128,
        peak_used_units: i128,
        lookback_days: i128,
        excess_units: i128,
    },
    AsgExcess {
        min_size: i128,
        peak_scheduled_demand: i128,
        lookback_days: i128,
        excess_units: i128,
    },
    NotAssessed(Reason),
    NotEligible,
    Excluded(Exclusion),
}

#[cfg(inventory_verus)]
verus! {

pub(crate) open spec fn required_lookback_days_spec() -> i128 {
    30
}

pub(crate) open spec fn asg_scheduled_demand_ceiling_spec() -> i128 {
    2
}

pub(crate) open spec fn classify_spec(input: Input) -> Outcome {
    let eligible = match (input.check, input.kind) {
        (Check::Reservation, Kind::Reservation) | (Check::Asg, Kind::Asg) => true,
        _ => false,
    };
    if !eligible {
        Outcome::NotEligible
    } else {
        match input.exclusion {
            Some(exclusion) => Outcome::Excluded(exclusion),
            None => match (input.lookback_days, input.covered_days) {
                (None, _) | (_, None) => Outcome::NotAssessed(Reason::MissingObservation),
                (Some(lookback), Some(covered))
                    if lookback < 0 || covered > complete_coverage_spec() =>
                {
                    Outcome::NotAssessed(Reason::InvalidQuantity)
                }
                (Some(lookback), Some(covered))
                    if lookback != required_lookback_days_spec()
                        || covered != complete_coverage_spec() =>
                {
                    Outcome::NotAssessed(Reason::ShortObservation)
                }
                (Some(_), Some(_)) if !input.dependency_scope_complete => {
                    Outcome::NotAssessed(Reason::IncompleteDependencyScope)
                }
                (Some(lookback), Some(_)) => match input.check {
                    Check::Reservation => match (input.reserved_units, input.peak_used_units) {
                        (None, _) | (_, None) => Outcome::NotAssessed(Reason::MissingSignal),
                        (Some(reserved), Some(used)) => match input.usage_coverage {
                            None => Outcome::NotAssessed(Reason::MissingSignal),
                            Some(coverage) if coverage > complete_coverage_spec() => {
                                Outcome::NotAssessed(Reason::InvalidQuantity)
                            }
                            Some(coverage) if coverage != complete_coverage_spec() => {
                                Outcome::NotAssessed(Reason::ShortObservation)
                            }
                            Some(_) => {
                                if reserved <= 0 || used < 0 || used > reserved {
                                    Outcome::NotAssessed(Reason::InvalidQuantity)
                                } else if used != 0 {
                                    Outcome::NoMatch
                                } else if reserved < input.threshold_units {
                                    Outcome::NoMatch
                                } else {
                                    Outcome::ReservationExcess {
                                        reserved_units: reserved,
                                        peak_used_units: used,
                                        lookback_days: lookback,
                                        excess_units: reserved,
                                    }
                                }
                            }
                        },
                    },
                    Check::Asg => match (
                        input.min_size,
                        input.peak_scheduled_demand,
                        input.failover_reserve,
                    ) {
                        (None, _, _) | (_, None, _) | (_, _, None) => {
                            Outcome::NotAssessed(Reason::MissingSignal)
                        }
                        (Some(_), Some(_), Some(true)) => {
                            Outcome::Excluded(Exclusion::FailoverReserve)
                        }
                        (Some(min_size), Some(demand), Some(false)) => match input.schedule_coverage {
                            None => Outcome::NotAssessed(Reason::MissingSignal),
                            Some(coverage) if coverage > complete_coverage_spec() => {
                                Outcome::NotAssessed(Reason::InvalidQuantity)
                            }
                            Some(coverage) if coverage != complete_coverage_spec() => {
                                Outcome::NotAssessed(Reason::ShortObservation)
                            }
                            Some(_) => {
                                if min_size < 0 || demand < 0 {
                                    Outcome::NotAssessed(Reason::InvalidQuantity)
                                } else if !input.health_policy_complete {
                                    Outcome::NotAssessed(Reason::MissingHealthPolicy)
                                } else if min_size < MIN_ASG_FLOOR_UNITS
                                    || !threshold_met_spec(min_size, input.threshold_units)
                                    || !scheduled_demand_within_ceiling_spec(
                                        demand,
                                        asg_scheduled_demand_ceiling_spec(),
                                    )
                                {
                                    Outcome::NoMatch
                                } else {
                                    match asg_excess_units_spec(min_size, demand) {
                                        None => Outcome::NotAssessed(Reason::ArithmeticOverflow),
                                        Some(excess) => Outcome::AsgExcess {
                                            min_size,
                                            peak_scheduled_demand: demand,
                                            lookback_days: lookback,
                                            excess_units: excess,
                                        },
                                    }
                                }
                            }
                        }
                    },
                },
            },
        }
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(input),
))]
pub(crate) fn classify(input: Input) -> Outcome {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        reveal(observation_admissible_spec);
        reveal(complete_coverage_spec);
        reveal(required_lookback_days_spec);
        reveal(asg_scheduled_demand_ceiling_spec);
        reveal(reservation_excess_units_spec);
        reveal(asg_excess_units_spec);
        reveal(scheduled_demand_within_ceiling_spec);
        reveal(threshold_met_spec);
    }
    let eligible = matches!(
        (input.check, input.kind),
        (Check::Reservation, Kind::Reservation) | (Check::Asg, Kind::Asg)
    );
    if !eligible {
        return Outcome::NotEligible;
    }
    if let Some(exclusion) = input.exclusion {
        return Outcome::Excluded(exclusion);
    }
    let (lookback_days, covered_days) = match (input.lookback_days, input.covered_days) {
        (Some(lookback_days), Some(covered_days)) => (lookback_days, covered_days),
        _ => return Outcome::NotAssessed(Reason::MissingObservation),
    };
    if lookback_days < 0 || covered_days > COMPLETE_30_DAY_COVERAGE {
        return Outcome::NotAssessed(Reason::InvalidQuantity);
    }
    if !observation_admissible(
        lookback_days,
        covered_days,
        REQUIRED_LOOKBACK_DAYS,
        input.dependency_scope_complete,
    ) {
        return if lookback_days != REQUIRED_LOOKBACK_DAYS
            || covered_days != COMPLETE_30_DAY_COVERAGE
        {
            Outcome::NotAssessed(Reason::ShortObservation)
        } else {
            Outcome::NotAssessed(Reason::IncompleteDependencyScope)
        };
    }
    match input.check {
        Check::Reservation => {
            let (reserved, used) = match (input.reserved_units, input.peak_used_units) {
                (Some(reserved), Some(used)) => (reserved, used),
                _ => return Outcome::NotAssessed(Reason::MissingSignal),
            };
            let usage_coverage = match input.usage_coverage {
                Some(coverage) => coverage,
                None => return Outcome::NotAssessed(Reason::MissingSignal),
            };
            if usage_coverage > 0x3fff_ffff {
                return Outcome::NotAssessed(Reason::InvalidQuantity);
            }
            if usage_coverage != 0x3fff_ffff {
                return Outcome::NotAssessed(Reason::ShortObservation);
            }
            if reserved <= 0 || used < 0 || used > reserved {
                return Outcome::NotAssessed(Reason::InvalidQuantity);
            }
            if used != 0 {
                return Outcome::NoMatch;
            }
            let excess = reservation_excess_units(reserved, used);
            if !threshold_met(excess, input.threshold_units) {
                return Outcome::NoMatch;
            }
            Outcome::ReservationExcess {
                reserved_units: reserved,
                peak_used_units: used,
                lookback_days,
                excess_units: excess,
            }
        }
        Check::Asg => {
            let (min_size, demand) = match (input.min_size, input.peak_scheduled_demand) {
                (Some(min_size), Some(demand)) => (min_size, demand),
                _ => return Outcome::NotAssessed(Reason::MissingSignal),
            };
            let failover_reserve = match input.failover_reserve {
                Some(failover_reserve) => failover_reserve,
                None => return Outcome::NotAssessed(Reason::MissingSignal),
            };
            if failover_reserve {
                return Outcome::Excluded(Exclusion::FailoverReserve);
            }
            let schedule_coverage = match input.schedule_coverage {
                Some(coverage) => coverage,
                None => return Outcome::NotAssessed(Reason::MissingSignal),
            };
            if schedule_coverage > 0x3fff_ffff {
                return Outcome::NotAssessed(Reason::InvalidQuantity);
            }
            if schedule_coverage != 0x3fff_ffff {
                return Outcome::NotAssessed(Reason::ShortObservation);
            }
            if min_size < 0 || demand < 0 {
                return Outcome::NotAssessed(Reason::InvalidQuantity);
            }
            if !input.health_policy_complete {
                return Outcome::NotAssessed(Reason::MissingHealthPolicy);
            }
            if min_size < MIN_ASG_FLOOR_UNITS
                || !threshold_met(min_size, input.threshold_units)
                || !scheduled_demand_within_ceiling(demand, ASG_SCHEDULED_DEMAND_CEILING)
            {
                return Outcome::NoMatch;
            }
            let excess = match asg_excess_units(min_size, demand) {
                Some(excess) => excess,
                None => return Outcome::NotAssessed(Reason::ArithmeticOverflow),
            };
            Outcome::AsgExcess {
                min_size,
                peak_scheduled_demand: demand,
                lookback_days,
                excess_units: excess,
            }
        }
    }
}
