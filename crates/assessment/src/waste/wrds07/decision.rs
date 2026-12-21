#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable independent RDS check identities.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    UnmatchedReservedDb,
    StoppedRetainedCapacity,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnmatchedReservedDb => "wrds07.unmatched_reserved_db",
            Self::StoppedRetainedCapacity => "wrds07.stopped_retained_capacity",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    RdsDbInstance,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lifecycle {
    Available,
    Stopped,
    Other,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn report_check_for_lifecycle_spec(lifecycle: Lifecycle) -> Option<CheckId> {
        match lifecycle {
            Lifecycle::Available => Some(CheckId::UnmatchedReservedDb),
            Lifecycle::Stopped => Some(CheckId::StoppedRetainedCapacity),
            Lifecycle::Other => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == report_check_for_lifecycle_spec(lifecycle),
))]
pub fn report_check_for_lifecycle(lifecycle: Lifecycle) -> Option<CheckId> {
    let result = match lifecycle {
        Lifecycle::Available => Some(CheckId::UnmatchedReservedDb),
        Lifecycle::Stopped => Some(CheckId::StoppedRetainedCapacity),
        Lifecycle::Other => None,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(report_check_for_lifecycle_spec);
        assert(result == report_check_for_lifecycle_spec(lifecycle));
    }
    result
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn report_check_matches_spec(lifecycle: Lifecycle, check: CheckId) -> bool {
        match lifecycle {
            Lifecycle::Available => match check {
                CheckId::UnmatchedReservedDb => true,
                CheckId::StoppedRetainedCapacity => false,
            },
            Lifecycle::Stopped => match check {
                CheckId::UnmatchedReservedDb => false,
                CheckId::StoppedRetainedCapacity => true,
            },
            Lifecycle::Other => match check {
                CheckId::UnmatchedReservedDb => false,
                CheckId::StoppedRetainedCapacity => false,
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == report_check_matches_spec(lifecycle, check),
))]
pub fn report_check_matches(lifecycle: Lifecycle, check: CheckId) -> bool {
    let result = match lifecycle {
        Lifecycle::Available => match check {
            CheckId::UnmatchedReservedDb => true,
            CheckId::StoppedRetainedCapacity => false,
        },
        Lifecycle::Stopped => match check {
            CheckId::UnmatchedReservedDb => false,
            CheckId::StoppedRetainedCapacity => true,
        },
        Lifecycle::Other => match check {
            CheckId::UnmatchedReservedDb => false,
            CheckId::StoppedRetainedCapacity => false,
        },
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(report_check_matches_spec);
        assert(result == report_check_matches_spec(lifecycle, check));
    }
    result
}

/// Reservation matching dimensions. Equality is intentionally exact: no
/// cross-account, region, engine, class, or deployment-mode inference.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(account: int, region: int, engine: int, db_class: int, multi_az: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReservationScope {
    #[cfg_attr(flux, flux::field(u64[account]))]
    pub account: u64,
    #[cfg_attr(flux, flux::field(u32[region]))]
    pub region: u32,
    #[cfg_attr(flux, flux::field(u32[engine]))]
    pub engine: u32,
    #[cfg_attr(flux, flux::field(u32[db_class]))]
    pub db_class: u32,
    #[cfg_attr(flux, flux::field(bool[multi_az]))]
    pub multi_az: bool,
}

/// AWS observation facts. `None` is unknown, never zero. The digest binds
/// repeated rows to the same deployed subject at the consuming boundary.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub subject: [u8; 32],
    pub resource_kind: ResourceKind,
    pub lifecycle: Lifecycle,
    pub scope_complete: bool,
    pub lookback_hours: Option<i128>,
    pub observed_hours: Option<i128>,
    pub status_age_hours: Option<i128>,
    pub continuously_stopped: Option<bool>,
    pub continuously_unmatched: Option<bool>,
    pub reservation_scope: Option<ReservationScope>,
    pub deployed_scope: Option<ReservationScope>,
    pub reserved_units: Option<i128>,
    pub active_matching_units: Option<i128>,
    pub retained_storage_gib: Option<i128>,
    pub deletion_protected: Option<bool>,
    pub backup_retention_blocks_deletion: Option<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub eligible_kind: ResourceKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_hours: i128,
    pub lookback_hours: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// Reviewable policy table. The reserved-DB row is a commitment hygiene
/// signal; it does not assert that committed RI charges are avoidable savings.
const UNMATCHED_EXCLUSIONS: &str = "incomplete account/region scope, mismatched engine/class/multi-AZ scope, and unknown quantities";
const STOPPED_EXCLUSIONS: &str = "incomplete observation/scope, non-RDS or active instances, missing storage, deletion protection, or backup retention blocks cleanup guidance";
pub const POLICIES: [Policy; 2] = [
    Policy {
        id: CheckId::UnmatchedReservedDb,
        eligible_kind: ResourceKind::RdsDbInstance,
        aws_source: "RDS DescribeDBInstances + DescribeReservedDBInstances; continuous utilization observation",
        units: "DB instances (count)",
        evidenced_signal: "reserved count exceeds active matching deployed count in identical account/region/engine/class/multi-AZ scope continuously throughout the observation window",
        threshold_hours: UNMATCHED_THRESHOLD_HOURS,
        lookback_hours: UNMATCHED_THRESHOLD_HOURS,
        exclusions: UNMATCHED_EXCLUSIONS,
        remediation: "review reservation utilization and future commitment renewal; no cleanup guidance",
    },
    Policy {
        id: CheckId::StoppedRetainedCapacity,
        eligible_kind: ResourceKind::RdsDbInstance,
        aws_source: "RDS DescribeDBInstances DBInstanceStatus + AllocatedStorage",
        units: "DB status age (hours); retained allocated storage (GiB)",
        evidenced_signal: "DBInstanceStatus=stopped continuously for the policy threshold while allocated storage remains",
        threshold_hours: STOPPED_THRESHOLD_HOURS,
        lookback_hours: STOPPED_THRESHOLD_HOURS,
        exclusions: STOPPED_EXCLUSIONS,
        remediation: "review retained storage; cleanup guidance is blocked by deletion protection or backup retention",
    },
];

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingScope,
    MissingObservation,
    InsufficientLookback,
    MissingReservationQuantity,
    InvalidQuantity,
    MissingStorageQuantity,
    InvalidObservation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Evidence qualifies but no independently proven price component exists.
    Unpriced {
        reason: UnpricedReason,
    },
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    ReservationCommitmentNotAvoidable,
    RetainedStoragePriceUnbound,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const UNMATCHED_THRESHOLD_HOURS: i128 = 24;
#[cfg_attr(inventory_verus, verus_verify)]
pub const STOPPED_THRESHOLD_HOURS: i128 = 24;

/// Exact nonnegative-value check used before interpreting observed quantities.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool{v: v == (value >= 0)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value >= 0),))]
pub(crate) fn quantity_is_nonnegative(value: i128) -> bool {
    value >= 0
}

/// Exact comparison of hour-valued observations against the caller's threshold.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(observed: i128, threshold: i128) -> bool{v: v == (observed >= threshold)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed >= threshold),))]
pub(crate) fn observation_meets_threshold(observed: i128, threshold: i128) -> bool {
    observed >= threshold
}

/// Both independent hour observations must meet the policy threshold.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(lookback: i128, observed: i128, threshold: i128) -> bool{v: v == (lookback >= threshold && observed >= threshold)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (lookback >= threshold && observed >= threshold),))]
pub(crate) fn observation_window_meets_threshold(
    lookback: i128,
    observed: i128,
    threshold: i128,
) -> bool {
    observation_meets_threshold(lookback, threshold)
        && observation_meets_threshold(observed, threshold)
}

/// Compare every billing-scope dimension used for reserved DB eligibility.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(reservation: ReservationScope, deployed: ReservationScope) -> bool{v: v == (reservation.account == deployed.account && reservation.region == deployed.region && reservation.engine == deployed.engine && reservation.db_class == deployed.db_class && reservation.multi_az == deployed.multi_az)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (reservation.account == deployed.account && reservation.region == deployed.region && reservation.engine == deployed.engine && reservation.db_class == deployed.db_class && reservation.multi_az == deployed.multi_az),))]
pub(crate) fn reservation_scopes_match(
    reservation: ReservationScope,
    deployed: ReservationScope,
) -> bool {
    reservation.account == deployed.account
        && reservation.region == deployed.region
        && reservation.engine == deployed.engine
        && reservation.db_class == deployed.db_class
        && reservation.multi_az == deployed.multi_az
}

/// Reservation excess is admissible only with exact scope and nonnegative counts.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(scope_matches: bool, reserved: i128, active: i128) -> bool{v: v == (scope_matches && reserved >= 0 && active >= 0 && reserved > active)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (scope_matches && reserved >= 0 && active >= 0 && reserved > active),))]
pub(crate) fn unmatched_reservation_exceeds(
    scope_matches: bool,
    reserved: i128,
    active: i128,
) -> bool {
    scope_matches && reserved >= 0 && active >= 0 && reserved > active
}

/// Retained-storage eligibility is a strict positive-GiB quantity.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(gib: i128) -> bool{v: v == (gib > 0)}))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (gib > 0),))]
pub(crate) fn stopped_storage_is_retained(gib: i128) -> bool {
    gib > 0
}
#[cfg(inventory_verus)]
verus! {
    // Specification remains a direct, declarative definition independent of the executable helpers.
    pub open spec fn classify_unmatched_spec(e: Evidence, threshold: i128) -> Classification {
        if !match (e.resource_kind, e.lifecycle) {
            (ResourceKind::RdsDbInstance, Lifecycle::Available) => true,
            _ => false,
        } {
            Classification::NotEligible
        } else if !e.scope_complete {
            Classification::NotAssessed(NotAssessedReason::MissingScope)
        } else {
            match (e.lookback_hours, e.observed_hours, e.continuously_unmatched) {
                (Some(lookback), Some(observed), Some(continuously_unmatched)) => {
                    if lookback < 0 || observed < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                    } else if lookback < threshold || observed < threshold {
                        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
                    } else if !continuously_unmatched {
                        Classification::NotEligible
                    } else {
                        match (e.reservation_scope, e.deployed_scope, e.reserved_units, e.active_matching_units) {
                            (Some(reservation), Some(deployed), Some(reserved), Some(active)) => {
                                if reservation.account != deployed.account
                                    || reservation.region != deployed.region
                                    || reservation.engine != deployed.engine
                                    || reservation.db_class != deployed.db_class
                                    || reservation.multi_az != deployed.multi_az
                                {
                                    Classification::NotEligible
                                } else if reserved < 0 || active < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else if reserved > active {
                                    Classification::Unpriced { reason: UnpricedReason::ReservationCommitmentNotAvoidable }
                                } else {
                                    Classification::NotEligible
                                }
                            }
                            _ => Classification::NotAssessed(NotAssessedReason::MissingReservationQuantity),
                        }
                    }
                }
                _ => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            }
        }
    }

    pub open spec fn classify_stopped_spec(e: Evidence, threshold: i128) -> Classification {
        if !match (e.resource_kind, e.lifecycle) {
            (ResourceKind::RdsDbInstance, Lifecycle::Stopped) => true,
            _ => false,
        } {
            Classification::NotEligible
        } else if !e.scope_complete {
            Classification::NotAssessed(NotAssessedReason::MissingScope)
        } else {
            match (
                e.lookback_hours,
                e.observed_hours,
                e.status_age_hours,
                e.continuously_stopped,
                e.deletion_protected,
                e.backup_retention_blocks_deletion,
            ) {
                (
                    Some(lookback),
                    Some(observed),
                    Some(status_age),
                    Some(continuously_stopped),
                    Some(_),
                    Some(_),
                ) => {
                    if lookback < 0 || observed < 0 || status_age < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                    } else if lookback < threshold || observed < threshold {
                        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
                    } else if status_age < threshold || !continuously_stopped {
                        Classification::NotEligible
                    } else {
                        match e.retained_storage_gib {
                            None => Classification::NotAssessed(NotAssessedReason::MissingStorageQuantity),
                            Some(gib) if gib < 0 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                            Some(0) => Classification::NotEligible,
                            Some(_) => Classification::Unpriced { reason: UnpricedReason::RetainedStoragePriceUnbound },
                        }
                    }
                }
                _ => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            }
        }
    }

    pub open spec fn classify_spec(check: CheckId, e: Evidence) -> Classification {
        match check {
            CheckId::UnmatchedReservedDb => classify_unmatched_spec(e, UNMATCHED_THRESHOLD_HOURS),
            CheckId::StoppedRetainedCapacity => classify_stopped_spec(e, STOPPED_THRESHOLD_HOURS),
        }
    }
}

/// Deterministically classify one check against one evidence row. No I/O,
/// clock access, inferred zeroes, or billing claims from policy hygiene alone.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e),
))]
pub fn classify(check: CheckId, e: Evidence) -> Classification {
    let result = match check {
        CheckId::UnmatchedReservedDb => classify_unmatched(e, UNMATCHED_THRESHOLD_HOURS),
        CheckId::StoppedRetainedCapacity => classify_stopped(e, STOPPED_THRESHOLD_HOURS),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, e)) by {
            reveal(classify_spec);
            reveal(classify_unmatched_spec);
            reveal(classify_stopped_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_unmatched_spec(e, threshold),
))]
fn classify_unmatched(e: Evidence, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    proof! { reveal(classify_unmatched_spec); }
    if !match (e.resource_kind, e.lifecycle) {
        (ResourceKind::RdsDbInstance, Lifecycle::Available) => true,
        _ => false,
    } {
        Classification::NotEligible
    } else if !e.scope_complete {
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    } else {
        match (e.lookback_hours, e.observed_hours, e.continuously_unmatched) {
            (Some(lookback), Some(observed), Some(continuously_unmatched)) => {
                let lookback_valid = quantity_is_nonnegative(lookback);
                let observed_valid = quantity_is_nonnegative(observed);
                #[cfg(inventory_verus)]
                proof! {
                    assert(lookback_valid == (lookback >= 0));
                    assert(observed_valid == (observed >= 0));
                }
                if !lookback_valid || !observed_valid {
                    Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                } else {
                    let observation_window_valid =
                        observation_window_meets_threshold(lookback, observed, threshold);
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(observation_window_valid == (lookback >= threshold && observed >= threshold));
                    }
                    if !observation_window_valid {
                        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
                    } else if !continuously_unmatched {
                        Classification::NotEligible
                    } else {
                        match (
                            e.reservation_scope,
                            e.deployed_scope,
                            e.reserved_units,
                            e.active_matching_units,
                        ) {
                            (Some(reservation), Some(deployed), Some(reserved), Some(active)) => {
                                let scope_matches = reservation_scopes_match(reservation, deployed);
                                #[cfg(inventory_verus)]
                                proof! {
                                    assert(scope_matches == (
                                        reservation.account == deployed.account
                                            && reservation.region == deployed.region
                                            && reservation.engine == deployed.engine
                                            && reservation.db_class == deployed.db_class
                                            && reservation.multi_az == deployed.multi_az
                                    ));
                                }
                                if !scope_matches {
                                    Classification::NotEligible
                                } else {
                                    let reserved_valid = quantity_is_nonnegative(reserved);
                                    let active_valid = quantity_is_nonnegative(active);
                                    #[cfg(inventory_verus)]
                                    proof! {
                                        assert(reserved_valid == (reserved >= 0));
                                        assert(active_valid == (active >= 0));
                                    }
                                    if !reserved_valid || !active_valid {
                                        Classification::NotAssessed(
                                            NotAssessedReason::InvalidQuantity,
                                        )
                                    } else {
                                        let unmatched =
                                            unmatched_reservation_exceeds(true, reserved, active);
                                        #[cfg(inventory_verus)]
                                        proof! {
                                            assert(unmatched == (reserved >= 0 && active >= 0 && reserved > active));
                                        }
                                        if unmatched {
                                            Classification::Unpriced {
                                                reason: UnpricedReason::ReservationCommitmentNotAvoidable,
                                            }
                                        } else {
                                            Classification::NotEligible
                                        }
                                    }
                                }
                            }
                            _ => Classification::NotAssessed(
                                NotAssessedReason::MissingReservationQuantity,
                            ),
                        }
                    }
                }
            }
            _ => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_stopped_spec(e, threshold),
))]
fn classify_stopped(e: Evidence, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    proof! { reveal(classify_stopped_spec); }
    if !match (e.resource_kind, e.lifecycle) {
        (ResourceKind::RdsDbInstance, Lifecycle::Stopped) => true,
        _ => false,
    } {
        Classification::NotEligible
    } else if !e.scope_complete {
        Classification::NotAssessed(NotAssessedReason::MissingScope)
    } else {
        match (
            e.lookback_hours,
            e.observed_hours,
            e.status_age_hours,
            e.continuously_stopped,
            e.deletion_protected,
            e.backup_retention_blocks_deletion,
        ) {
            (
                Some(lookback),
                Some(observed),
                Some(status_age),
                Some(continuously_stopped),
                Some(_),
                Some(_),
            ) => {
                let lookback_valid = quantity_is_nonnegative(lookback);
                let observed_valid = quantity_is_nonnegative(observed);
                let status_age_valid = quantity_is_nonnegative(status_age);
                #[cfg(inventory_verus)]
                proof! {
                    assert(lookback_valid == (lookback >= 0));
                    assert(observed_valid == (observed >= 0));
                    assert(status_age_valid == (status_age >= 0));
                }
                if !lookback_valid || !observed_valid || !status_age_valid {
                    Classification::NotAssessed(NotAssessedReason::InvalidObservation)
                } else {
                    let observation_window_valid =
                        observation_window_meets_threshold(lookback, observed, threshold);
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(observation_window_valid == (lookback >= threshold && observed >= threshold));
                    }
                    if !observation_window_valid {
                        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
                    } else {
                        let status_age_valid = observation_meets_threshold(status_age, threshold);
                        #[cfg(inventory_verus)]
                        proof! {
                            assert(status_age_valid == (status_age >= threshold));
                        }
                        if !status_age_valid || !continuously_stopped {
                            Classification::NotEligible
                        } else {
                            match e.retained_storage_gib {
                                None => Classification::NotAssessed(
                                    NotAssessedReason::MissingStorageQuantity,
                                ),
                                Some(gib) => {
                                    let gib_valid = quantity_is_nonnegative(gib);
                                    #[cfg(inventory_verus)]
                                    proof! {
                                        assert(gib_valid == (gib >= 0));
                                    }
                                    if !gib_valid {
                                        Classification::NotAssessed(
                                            NotAssessedReason::InvalidQuantity,
                                        )
                                    } else {
                                        let storage_retained = stopped_storage_is_retained(gib);
                                        #[cfg(inventory_verus)]
                                        proof! {
                                            assert(storage_retained == (gib > 0));
                                        }
                                        if storage_retained {
                                            Classification::Unpriced {
                                                reason: UnpricedReason::RetainedStoragePriceUnbound,
                                            }
                                        } else {
                                            Classification::NotEligible
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
            _ => Classification::NotAssessed(NotAssessedReason::MissingObservation),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scope() -> ReservationScope {
        ReservationScope {
            account: 7,
            region: 2,
            engine: 3,
            db_class: 4,
            multi_az: false,
        }
    }

    fn evidence(lifecycle: Lifecycle) -> Evidence {
        Evidence {
            subject: [1; 32],
            resource_kind: ResourceKind::RdsDbInstance,
            lifecycle,
            scope_complete: true,
            lookback_hours: Some(720),
            observed_hours: Some(720),
            status_age_hours: Some(720),
            continuously_stopped: Some(true),
            continuously_unmatched: Some(true),
            reservation_scope: Some(scope()),
            deployed_scope: Some(scope()),
            reserved_units: Some(2),
            active_matching_units: Some(1),
            retained_storage_gib: Some(100),
            deletion_protected: Some(false),
            backup_retention_blocks_deletion: Some(false),
        }
    }

    #[test]
    fn policy_table_has_distinct_stable_ids_and_rds_only_units() {
        assert_eq!(POLICIES.len(), 2);
        assert_eq!(POLICIES[0].id.as_str(), "wrds07.unmatched_reserved_db");
        assert_eq!(POLICIES[1].id.as_str(), "wrds07.stopped_retained_capacity");
        assert!(
            POLICIES
                .iter()
                .all(|policy| policy.eligible_kind == ResourceKind::RdsDbInstance)
        );
        assert_eq!(POLICIES[0].threshold_hours, 24);
        assert_eq!(POLICIES[1].threshold_hours, 24);
    }

    #[test]
    fn unmatched_commitment_is_one_unpriced_hygiene_result() {
        let mut e = evidence(Lifecycle::Available);
        e.deletion_protected = None;
        e.backup_retention_blocks_deletion = None;
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, e),
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        let mut missing_interval = e;
        missing_interval.continuously_unmatched = None;
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, missing_interval),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let mut below_threshold = e;
        below_threshold.lookback_hours = Some(23);
        below_threshold.observed_hours = Some(24);
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, below_threshold),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
        let mut below_observation = e;
        below_observation.lookback_hours = Some(24);
        below_observation.observed_hours = Some(23);
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, below_observation),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
        let mut exact_threshold = e;
        exact_threshold.lookback_hours = Some(24);
        exact_threshold.observed_hours = Some(24);
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, exact_threshold),
            Classification::Unpriced {
                reason: UnpricedReason::ReservationCommitmentNotAvoidable
            }
        );
        let mut active_match = e;
        active_match.continuously_unmatched = Some(false);
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, active_match),
            Classification::NotEligible
        );
        let mut partial_scope = e;
        partial_scope.scope_complete = false;
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, partial_scope),
            Classification::NotAssessed(NotAssessedReason::MissingScope)
        );
        let mut missing_deployed_scope = e;
        missing_deployed_scope.deployed_scope = None;
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, missing_deployed_scope),
            Classification::NotAssessed(NotAssessedReason::MissingReservationQuantity)
        );
        let mut mismatched_scope = e;
        mismatched_scope.deployed_scope = Some(ReservationScope {
            account: 8,
            ..scope()
        });
        assert_eq!(
            classify(CheckId::UnmatchedReservedDb, mismatched_scope),
            Classification::NotEligible
        );
    }

    #[test]
    fn stopped_retained_storage_is_unpriced_until_a_quote_is_bound_and_respects_boundaries() {
        let mut e = evidence(Lifecycle::Stopped);
        e.lookback_hours = Some(24);
        e.observed_hours = Some(24);
        e.status_age_hours = Some(24);
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, e),
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
        let mut before = e;
        before.status_age_hours = Some(23);
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, before),
            Classification::NotEligible
        );
        let mut below_lookback = e;
        below_lookback.lookback_hours = Some(23);
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, below_lookback),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
        let mut short_lookback = e;
        short_lookback.observed_hours = Some(23);
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, short_lookback),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
        let mut unknown = e;
        unknown.observed_hours = None;
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, unknown),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let mut missing_dependency = e;
        missing_dependency.deletion_protected = None;
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, missing_dependency),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let mut missing_retention = e;
        missing_retention.backup_retention_blocks_deletion = None;
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, missing_retention),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        let mut active = e;
        active.lifecycle = Lifecycle::Available;
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, active),
            Classification::NotEligible
        );
    }

    #[test]
    fn protection_and_retention_are_cleanup_gates_not_price_evidence() {
        let mut e = evidence(Lifecycle::Stopped);
        e.deletion_protected = Some(true);
        e.backup_retention_blocks_deletion = Some(true);
        assert_eq!(
            classify(CheckId::StoppedRetainedCapacity, e),
            Classification::Unpriced {
                reason: UnpricedReason::RetainedStoragePriceUnbound
            }
        );
    }
}
