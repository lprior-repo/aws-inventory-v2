#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "flux_core.rs"]
mod flux_core;

pub(crate) use flux_core::{
    asg_excess_units, observation_admissible, reservation_excess_units, threshold_met,
};
#[cfg(not(inventory_verus))]
pub(super) const REQUIRED_LOOKBACK_DAYS: i128 = 14;
#[cfg(inventory_verus)]
verus! {
pub(super) const REQUIRED_LOOKBACK_DAYS: i128 = 14;
}
#[cfg(inventory_verus)]
use flux_core::{
    asg_excess_units_spec, observation_admissible_spec, reservation_excess_units_spec,
    threshold_met_spec,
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
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reason {
    MissingObservation,
    ShortObservation,
    IncompleteDependencyScope,
    MissingSignal,
    InvalidQuantity,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Input {
    pub check: Check,
    pub kind: Kind,
    pub lookback_days: Option<i128>,
    pub dependency_scope_complete: bool,
    pub reserved_units: Option<i128>,
    pub peak_used_units: Option<i128>,
    pub min_size: Option<i128>,
    pub peak_in_service: Option<i128>,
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
        peak_in_service: i128,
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
    REQUIRED_LOOKBACK_DAYS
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
            None => match input.lookback_days {
                None => Outcome::NotAssessed(Reason::MissingObservation),
                Some(days) if days < 0 => Outcome::NotAssessed(Reason::InvalidQuantity),
                Some(days) if days < required_lookback_days_spec() => {
                    Outcome::NotAssessed(Reason::ShortObservation)
                },
                Some(_) if !input.dependency_scope_complete => {
                    Outcome::NotAssessed(Reason::IncompleteDependencyScope)
                },
                Some(days) => match input.check {
                    Check::Reservation => match (input.reserved_units, input.peak_used_units) {
                        (None, _) | (_, None) => Outcome::NotAssessed(Reason::MissingSignal),
                        (Some(reserved), Some(used)) => {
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
                                    lookback_days: days,
                                    excess_units: reserved,
                                }
                            }
                        },
                    },
                    Check::Asg => match (input.min_size, input.peak_in_service) {
                        (None, _) | (_, None) => Outcome::NotAssessed(Reason::MissingSignal),
                        (Some(min_size), Some(peak)) => {
                            if min_size < 0 || peak < 0 {
                                Outcome::NotAssessed(Reason::InvalidQuantity)
                            } else if min_size <= peak {
                                Outcome::NoMatch
                            } else {
                                match asg_excess_units_spec(min_size, peak) {
                                    None => Outcome::NotAssessed(Reason::ArithmeticOverflow),
                                    Some(excess) => {
                                        if excess < input.threshold_units {
                                            Outcome::NoMatch
                                        } else {
                                            Outcome::AsgExcess {
                                                min_size,
                                                peak_in_service: peak,
                                                lookback_days: days,
                                                excess_units: excess,
                                            }
                                        }
                                    }
                                }
                            }
                        },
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
        reveal(reservation_excess_units_spec);
        reveal(asg_excess_units_spec);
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
    let days = match input.lookback_days {
        Some(days) => days,
        None => return Outcome::NotAssessed(Reason::MissingObservation),
    };
    if days < 0 {
        return Outcome::NotAssessed(Reason::InvalidQuantity);
    }
    if !observation_admissible(
        days,
        REQUIRED_LOOKBACK_DAYS,
        input.dependency_scope_complete,
    ) {
        return if days < REQUIRED_LOOKBACK_DAYS {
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
                lookback_days: days,
                excess_units: excess,
            }
        }
        Check::Asg => {
            let (min_size, peak) = match (input.min_size, input.peak_in_service) {
                (Some(min_size), Some(peak)) => (min_size, peak),
                _ => return Outcome::NotAssessed(Reason::MissingSignal),
            };
            if min_size < 0 || peak < 0 {
                return Outcome::NotAssessed(Reason::InvalidQuantity);
            }
            if min_size <= peak {
                return Outcome::NoMatch;
            }
            let excess = match asg_excess_units(min_size, peak) {
                Some(excess) => excess,
                None => return Outcome::NotAssessed(Reason::ArithmeticOverflow),
            };
            if !threshold_met(excess, input.threshold_units) {
                return Outcome::NoMatch;
            }
            Outcome::AsgExcess {
                min_size,
                peak_in_service: peak,
                lookback_days: days,
                excess_units: excess,
            }
        }
    }
}
