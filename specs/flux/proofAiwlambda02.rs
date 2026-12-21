//! Flux obligations for the two Lambda waste-policy IDs.

#[path = "../../crates/assessment/src/waste/wlambda02/flux_core.rs"]
mod production;

const MIN_LOOKBACK_DAYS: i128 = 30;

// Universal contracts invoke the exact source file consumed by production,
// with no bounded input assumptions.
#[cfg_attr(flux, flux::sig(fn(value: i128) -> bool[value >= 0]))]
fn production_quantity_gate_is_exact(value: i128) -> bool {
    production::quantity_is_nonnegative(value)
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128, lookback: i128, minimum: i128) -> bool[
    invocations == 0 && lookback >= 0 && lookback >= minimum
]))]
fn production_hygiene_gate_is_exact(invocations: i128, lookback: i128, minimum: i128) -> bool {
    production::unused_function_observation_matches(invocations, lookback, minimum)
}

#[cfg_attr(flux, flux::sig(fn(references: i128) -> bool[references == 0]))]
fn production_reference_gate_is_exact(references: i128) -> bool {
    production::version_has_no_references(references)
}

#[cfg_attr(flux, flux::sig(fn(size_kib: i128) -> bool[size_kib >= 0]))]
fn production_size_gate_is_exact(size_kib: i128) -> bool {
    production::version_size_is_admissible(size_kib)
}

// The production Option gates give exact completeness results for both IDs:
// absent measurements stay missing, and only two observed fields are complete.
#[cfg_attr(flux, flux::sig(fn(invocations: Option<i128>, lookback_days: Option<i128>) -> bool[
    invocations.is_some() && lookback_days.is_some()
]))]
fn function_measurements_are_complete(
    invocations: Option<i128>,
    lookback_days: Option<i128>,
) -> bool {
    production::hygiene_measurements_present(invocations, lookback_days)
}

#[cfg_attr(flux, flux::sig(fn(invocations: Option<i128>, lookback_days: Option<i128>) -> bool[
    invocations.is_none() || lookback_days.is_none()
]))]
fn missing_function_measurement_remains_missing(
    invocations: Option<i128>,
    lookback_days: Option<i128>,
) -> bool {
    !production::hygiene_measurements_present(invocations, lookback_days)
}

#[cfg_attr(flux, flux::sig(fn(references: Option<i128>, size_kib: Option<i128>) -> bool[
    references.is_some() && size_kib.is_some()
]))]
fn version_measurements_are_complete(references: Option<i128>, size_kib: Option<i128>) -> bool {
    production::version_measurements_present(references, size_kib)
}

#[cfg_attr(flux, flux::sig(fn(references: Option<i128>, size_kib: Option<i128>) -> bool[
    references.is_none() || size_kib.is_none()
]))]
fn missing_version_measurement_remains_missing(
    references: Option<i128>,
    size_kib: Option<i128>,
) -> bool {
    !production::version_measurements_present(references, size_kib)
}

// Exact threshold and immediately adjacent lookback cases use the same gate
// that classify_hygiene calls in production.
#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 0}, lookback: i128{v: v == MIN_LOOKBACK_DAYS}) -> bool[true]))]
fn zero_invocations_at_minimum_lookback_flags(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(invocations, lookback, MIN_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 0}, lookback: i128{v: v == MIN_LOOKBACK_DAYS - 1}) -> bool[false]))]
fn one_day_short_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(invocations, lookback, MIN_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 1}, lookback: i128{v: v >= MIN_LOOKBACK_DAYS}) -> bool[false]))]
fn active_function_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(invocations, lookback, MIN_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == -1}, lookback: i128{v: v >= MIN_LOOKBACK_DAYS}) -> bool[false]))]
fn negative_invocation_quantity_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(invocations, lookback, MIN_LOOKBACK_DAYS)
}

#[cfg_attr(flux, flux::sig(fn(invocations: i128{v: v == 0}, lookback: i128{v: v == -1}) -> bool[false]))]
fn negative_lookback_is_not_a_hygiene_match(invocations: i128, lookback: i128) -> bool {
    production::unused_function_observation_matches(invocations, lookback, MIN_LOOKBACK_DAYS)
}

// Published-version eligibility requires exactly zero references. The
// production classifier separately rejects negative quantities before using
// this gate; sizes remain nonnegative KiB evidence, never a price conversion.
#[cfg_attr(flux, flux::sig(fn(references: i128{v: v == 0}) -> bool[true]))]
fn unreferenced_published_version_is_eligible(references: i128) -> bool {
    production::version_has_no_references(references)
}

#[cfg_attr(flux, flux::sig(fn(references: i128{v: v == 1}) -> bool[false]))]
fn one_alias_reference_rejects_version(references: i128) -> bool {
    production::version_has_no_references(references)
}

#[cfg_attr(flux, flux::sig(fn(references: i128{v: v == -1}) -> bool[false]))]
fn negative_reference_count_is_not_unreferenced(references: i128) -> bool {
    production::version_has_no_references(references)
}

#[cfg_attr(flux, flux::sig(fn(size_kib: i128{v: v == 0}) -> bool[true]))]
fn zero_kib_is_admissible(size_kib: i128) -> bool {
    production::version_size_is_admissible(size_kib)
}

#[cfg_attr(flux, flux::sig(fn(size_kib: i128{v: v > 0}) -> bool[true]))]
fn positive_kib_is_admissible(size_kib: i128) -> bool {
    production::version_size_is_admissible(size_kib)
}

#[cfg_attr(flux, flux::sig(fn(size_kib: i128{v: v == -1}) -> bool[false]))]
fn negative_kib_is_inadmissible(size_kib: i128) -> bool {
    production::version_size_is_admissible(size_kib)
}
