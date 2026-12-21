#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wrds07/decision.rs"]
mod rds_decision;

// Numeric Flux obligations below bind to pure kernels called by each production
// classifier. Missing-value behavior is separately an exhaustive Rust `Option`
// match: unmatched observations map missing lookback/observed/continuity to
// MissingObservation and missing reservation fields to MissingReservationQuantity;
// stopped observations map missing time/continuity/protection/backup evidence to
// MissingObservation and missing storage to MissingStorageQuantity. These cases
// do no arithmetic. The selected RDS evidence already carries hour/GiB/count
// units, so this slice contains no conversion kernel to refine.

#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
fn quantity_nonnegative_contract_is_exact(value: i128) -> bool {
    rds_decision::quantity_is_nonnegative(value)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn zero_observation_is_nonnegative_but_still_needs_threshold() -> bool {
    rds_decision::quantity_is_nonnegative(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_observation_is_invalid() -> bool {
    rds_decision::quantity_is_nonnegative(-1)
}

// Both WRDS07 IDs consume this exact production comparison kernel. Its
// contract is universal in both values, including negative inputs.
#[cfg_attr(flux, flux::sig(fn(observed: i128, threshold: i128) -> bool[observed >= threshold]))]
fn observation_comparison_is_exact(observed: i128, threshold: i128) -> bool {
    rds_decision::observation_meets_threshold(observed, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmatched_lookback_at_threshold_is_admitted() -> bool {
    rds_decision::observation_meets_threshold(
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmatched_lookback_one_below_is_rejected() -> bool {
    rds_decision::observation_meets_threshold(
        rds_decision::UNMATCHED_THRESHOLD_HOURS - 1,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmatched_lookback_one_above_is_admitted() -> bool {
    rds_decision::observation_meets_threshold(
        rds_decision::UNMATCHED_THRESHOLD_HOURS + 1,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stopped_age_at_threshold_is_admitted() -> bool {
    rds_decision::observation_meets_threshold(
        rds_decision::STOPPED_THRESHOLD_HOURS,
        rds_decision::STOPPED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stopped_age_one_below_is_rejected() -> bool {
    rds_decision::observation_meets_threshold(
        rds_decision::STOPPED_THRESHOLD_HOURS - 1,
        rds_decision::STOPPED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stopped_age_one_above_is_admitted() -> bool {
    rds_decision::observation_meets_threshold(
        rds_decision::STOPPED_THRESHOLD_HOURS + 1,
        rds_decision::STOPPED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn(lookback: i128, observed: i128, threshold: i128) -> bool[lookback >= threshold && observed >= threshold]))]
fn both_policy_windows_require_each_threshold(
    lookback: i128,
    observed: i128,
    threshold: i128,
) -> bool {
    rds_decision::observation_window_meets_threshold(lookback, observed, threshold)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmatched_two_windows_at_threshold_are_admitted() -> bool {
    rds_decision::observation_window_meets_threshold(
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmatched_short_lookback_is_rejected() -> bool {
    rds_decision::observation_window_meets_threshold(
        rds_decision::UNMATCHED_THRESHOLD_HOURS - 1,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmatched_short_observation_is_rejected() -> bool {
    rds_decision::observation_window_meets_threshold(
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
        rds_decision::UNMATCHED_THRESHOLD_HOURS - 1,
        rds_decision::UNMATCHED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stopped_two_windows_at_threshold_are_admitted() -> bool {
    rds_decision::observation_window_meets_threshold(
        rds_decision::STOPPED_THRESHOLD_HOURS,
        rds_decision::STOPPED_THRESHOLD_HOURS,
        rds_decision::STOPPED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stopped_short_lookback_is_rejected() -> bool {
    rds_decision::observation_window_meets_threshold(
        rds_decision::STOPPED_THRESHOLD_HOURS - 1,
        rds_decision::STOPPED_THRESHOLD_HOURS,
        rds_decision::STOPPED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stopped_short_observation_is_rejected() -> bool {
    rds_decision::observation_window_meets_threshold(
        rds_decision::STOPPED_THRESHOLD_HOURS,
        rds_decision::STOPPED_THRESHOLD_HOURS - 1,
        rds_decision::STOPPED_THRESHOLD_HOURS,
    )
}

#[cfg_attr(flux, flux::sig(fn(reservation: rds_decision::ReservationScope, deployed: rds_decision::ReservationScope) -> bool{v: v == (reservation.account == deployed.account && reservation.region == deployed.region && reservation.engine == deployed.engine && reservation.db_class == deployed.db_class && reservation.multi_az == deployed.multi_az)}))]
fn exact_reservation_scope_contract(
    reservation: rds_decision::ReservationScope,
    deployed: rds_decision::ReservationScope,
) -> bool {
    rds_decision::reservation_scopes_match(reservation, deployed)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn identical_reservation_dimensions_match() -> bool {
    let scope = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    rds_decision::reservation_scopes_match(scope, scope)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn different_account_is_not_matching_scope() -> bool {
    let reservation = rds_decision::ReservationScope {
        account: 8,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    let deployed = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    rds_decision::reservation_scopes_match(reservation, deployed)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn different_region_is_not_matching_scope() -> bool {
    let reservation = rds_decision::ReservationScope {
        account: 7,
        region: 3,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    let deployed = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    rds_decision::reservation_scopes_match(reservation, deployed)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn different_engine_is_not_matching_scope() -> bool {
    let reservation = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 4,
        db_class: 4,
        multi_az: false,
    };
    let deployed = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    rds_decision::reservation_scopes_match(reservation, deployed)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn different_db_class_is_not_matching_scope() -> bool {
    let reservation = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 5,
        multi_az: false,
    };
    let deployed = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    rds_decision::reservation_scopes_match(reservation, deployed)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn different_multi_az_is_not_matching_scope() -> bool {
    let reservation = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: true,
    };
    let deployed = rds_decision::ReservationScope {
        account: 7,
        region: 2,
        engine: 3,
        db_class: 4,
        multi_az: false,
    };
    rds_decision::reservation_scopes_match(reservation, deployed)
}

// This kernel is only called by the unmatched-reservation production branch
// after exact scope equality and explicit invalid-quantity rejection.
#[cfg_attr(flux, flux::sig(fn(scope_matches: bool, reserved: i128, active: i128) -> bool[scope_matches && reserved >= 0 && active >= 0 && reserved > active]))]
fn unmatched_excess_is_exact(scope_matches: bool, reserved: i128, active: i128) -> bool {
    rds_decision::unmatched_reservation_exceeds(scope_matches, reserved, active)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unmatched_reserved_excess_is_admitted() -> bool {
    rds_decision::unmatched_reservation_exceeds(true, 2, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmatched_equal_quantity_is_not_excess() -> bool {
    rds_decision::unmatched_reservation_exceeds(true, 1, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmatched_scope_mismatch_is_inadmissible() -> bool {
    rds_decision::unmatched_reservation_exceeds(false, 2, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmatched_negative_reservation_is_inadmissible() -> bool {
    rds_decision::unmatched_reservation_exceeds(true, -1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unmatched_negative_active_count_is_inadmissible() -> bool {
    rds_decision::unmatched_reservation_exceeds(true, 1, -1)
}

// `retained_storage_gib` is already GiB at this pure production boundary;
// the predicate makes no conversion or pricing claim.
#[cfg_attr(flux, flux::sig(fn(gib: i128) -> bool[gib > 0]))]
fn stopped_storage_predicate_is_exact(gib: i128) -> bool {
    rds_decision::stopped_storage_is_retained(gib)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stopped_zero_gib_is_not_retained_capacity() -> bool {
    rds_decision::stopped_storage_is_retained(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stopped_zero_gib_is_valid_nonnegative_observation() -> bool {
    rds_decision::quantity_is_nonnegative(0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn stopped_one_gib_is_retained_capacity() -> bool {
    rds_decision::stopped_storage_is_retained(1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stopped_negative_gib_is_inadmissible() -> bool {
    rds_decision::stopped_storage_is_retained(-1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn stopped_negative_gib_is_invalid_quantity() -> bool {
    rds_decision::quantity_is_nonnegative(-1)
}
