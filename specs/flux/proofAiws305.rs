#[path = "../../crates/assessment/src/waste/ws305/flux_core.rs"]
mod flux_core;

use flux_core::{
    REPLICATION_LOOKBACK_DAYS, TRANSITION_LOOKBACK_DAYS, charge_is_positive, cleanup_allowed,
    lookback_elapsed, penalty_applies,
};

#[cfg_attr(flux, flux::sig(fn(days: i128{days < 30}) -> bool[false]))]
fn transition_waits_thirty_days(days: i128) -> bool {
    lookback_elapsed(days, TRANSITION_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn transition_is_assessed_on_day_thirty() -> bool {
    lookback_elapsed(30, TRANSITION_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn(days: i128{days < 90}) -> bool[false]))]
fn replica_waits_ninety_days(days: i128) -> bool {
    lookback_elapsed(days, REPLICATION_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn replica_is_assessed_on_day_ninety() -> bool {
    lookback_elapsed(90, REPLICATION_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn(days: i128, later: i128{later >= days}) -> bool[true]))]
fn an_elapsed_lookback_stays_elapsed(days: i128, later: i128) -> bool {
    !lookback_elapsed(days, REPLICATION_LOOKBACK_DAYS)
        || lookback_elapsed(later, REPLICATION_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn(monthly_cents: i128{monthly_cents <= 0}) -> bool[false]))]
fn a_charge_that_is_not_positive_is_no_saving(monthly_cents: i128) -> bool {
    charge_is_positive(monthly_cents)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_cent_is_a_saving() -> bool {
    charge_is_positive(1)
}

#[cfg_attr(flux, flux::sig(fn(stored: i128{stored >= 131072 && stored < 1000000}) -> bool[false]))]
fn objects_at_the_minimum_size_have_no_penalty(stored: i128) -> bool {
    penalty_applies(131_072 - stored)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_byte_below_the_minimum_size_has_a_penalty() -> bool {
    penalty_applies(131_072 - 131_071)
}

#[cfg_attr(flux, flux::sig(fn(other: bool) -> bool[true]))]
fn protection_or_retention_alone_blocks_cleanup(other: bool) -> bool {
    !cleanup_allowed(true, other) && !cleanup_allowed(other, true)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn an_unprotected_bucket_can_be_cleaned_up() -> bool {
    cleanup_allowed(false, false)
}

fn main() {}
