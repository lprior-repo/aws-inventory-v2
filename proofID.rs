#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/prices/p08/decision.rs"]
mod p08_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn capacity_dimensions_do_not_alias_requests() {
        let concurrency = p08_decision::indexed_unit_spec("Concurrency");
        let cache = p08_decision::indexed_unit_spec("Cache");
        let inference = p08_decision::indexed_unit_spec("Inference");
        let database = p08_decision::indexed_unit_spec("DatabaseThroughput");
        let requests = p08_decision::indexed_unit_spec("Requests");
        let unknown = p08_decision::indexed_unit_spec("Quantum");
        let concurrency_dimension = p08_decision::capacity_dimension_spec(concurrency);
        let cache_dimension = p08_decision::capacity_dimension_spec(cache);
        let inference_dimension = p08_decision::capacity_dimension_spec(inference);
        let database_dimension = p08_decision::capacity_dimension_spec(database);
        let request_dimension = p08_decision::capacity_dimension_spec(requests);
        let unknown_dimension = p08_decision::capacity_dimension_spec(unknown);
        assert(concurrency_dimension == Some(p08_decision::CapacityDimension::Concurrency));
        assert(cache_dimension == Some(p08_decision::CapacityDimension::Cache));
        assert(inference_dimension == Some(p08_decision::CapacityDimension::Inference));
        assert(database_dimension == Some(p08_decision::CapacityDimension::DatabaseThroughput));
        assert(request_dimension == None);
        assert(unknown_dimension == None);
    }

    fn capacity_factor_one_hour_doubles_exactly(units: i128)
        requires 0 <= units && units <= i128::MAX / 7_200,
    {
        let one = p08_decision::capacity_quantity_spec(units, 3_600, 1, 1);
        let two = p08_decision::capacity_quantity_spec(units * 2, 3_600, 1, 1);
        assert(one == Ok(units));
        assert(two == Ok(units * 2));
    }

    fn capacity_rejects_nonpositive_conversion_factors(units: i128)
        requires units >= 0,
    {
        let zero_numerator = p08_decision::capacity_quantity_spec(units, 3_600, 0, 1);
        let zero_denominator = p08_decision::capacity_quantity_spec(units, 3_600, 1, 0);
        assert(zero_numerator == Err(p08_decision::ConversionError::InvalidFactor));
        assert(zero_denominator == Err(p08_decision::ConversionError::InvalidFactor));
    }

    fn capacity_exact_fractional_time_conserves(units: i128)
        requires 0 <= units && units <= i128::MAX / 3_600,
    {
        let half_hour = p08_decision::capacity_quantity_spec(units, 1_800, 2, 1);
        let full_hour = p08_decision::capacity_quantity_spec(units, 3_600, 1, 1);
        assert(half_hour == Ok(units));
        assert(full_hour == Ok(units));
    }

    fn capacity_exact_one_second_boundary_is_preserved() {
        let quantity = p08_decision::capacity_quantity_spec(10_000_000_000, 1, 3_600, 1);
        assert(quantity == Ok(10_000_000_000));
    }

    fn capacity_rejects_inexact_thresholds() {
        let small = p08_decision::capacity_quantity_spec(1, 1, 1, 1);
        let boundary = p08_decision::capacity_quantity_spec(10_000_000_000, 1, 1, 1);
        assert(small == Err(p08_decision::ConversionError::Inexact));
        assert(boundary == Err(p08_decision::ConversionError::Inexact));
    }

    fn capacity_half_hour_with_double_conversion_is_exact() {
        let quantity = p08_decision::capacity_quantity_spec(10_000_000_000, 1_800, 2, 1);
        assert(quantity == Ok(10_000_000_000));
    }

    fn executable_conversion_matches_spec(units: i128)
        requires 0 <= units && units <= i128::MAX / 3_600,
    {
        let actual = p08_decision::capacity_quantity(units, 3_600, 1, 1);
        assert(actual == p08_decision::capacity_quantity_spec(units, 3_600, 1, 1));
    }
}

