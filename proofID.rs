#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/prices/p08/decision.rs"]
mod p08_decision;
use p08_decision::ConversionError;
#[path = "crates/assessment/src/prices/p08/arithmetic.rs"]
mod p08_arithmetic;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn capacity_dimensions_do_not_alias_requests() {
        let concurrency = p08_decision::classify_indexed_unit("Concurrency");
        let cache = p08_decision::classify_indexed_unit("Cache");
        let inference = p08_decision::classify_indexed_unit("Inference");
        let database = p08_decision::classify_indexed_unit("DatabaseThroughput");
        let requests = p08_decision::classify_indexed_unit("Requests");
        let unknown = p08_decision::classify_indexed_unit("Quantum");
        let concurrency_dimension = p08_decision::dimension_for_unit(concurrency);
        let cache_dimension = p08_decision::dimension_for_unit(cache);
        let inference_dimension = p08_decision::dimension_for_unit(inference);
        let database_dimension = p08_decision::dimension_for_unit(database);
        let request_dimension = p08_decision::dimension_for_unit(requests);
        let unknown_dimension = p08_decision::dimension_for_unit(unknown);
        assert(concurrency_dimension == Some(p08_decision::CapacityDimension::Concurrency));
        assert(cache_dimension == Some(p08_decision::CapacityDimension::Cache));
        assert(inference_dimension == Some(p08_decision::CapacityDimension::Inference));
        assert(database_dimension == Some(p08_decision::CapacityDimension::DatabaseThroughput));
        assert(request_dimension == None::<p08_decision::CapacityDimension>);
        assert(unknown_dimension == None::<p08_decision::CapacityDimension>);
    }

    proof fn capacity_gcd_is_divisor(value: int, divisor: int)
        requires value >= 0, divisor > 0, value % divisor == 0,
        ensures p08_decision::gcd_spec(value, divisor) == divisor,
    {
        reveal_with_fuel(p08_decision::gcd_spec, 2);
        vstd::arithmetic::div_mod::lemma_mod_self_0(divisor);
        assert(p08_decision::gcd_spec(value, divisor) == p08_decision::gcd_spec(divisor, 0));
        assert(p08_decision::gcd_spec(divisor, 0) == divisor);
    }

    proof fn capacity_fractional_spec(units: i128)
        requires 0 <= units && units <= i128::MAX / 3_600,
        ensures p08_arithmetic::capacity_quantity_model(units as int, 1_800int, 2int, 1int)
            == Ok::<i128, ConversionError>(units),
    {
        if units == 0 {
            reveal_with_fuel(p08_arithmetic::capacity_quantity_model, 1);
        } else {
            let product = units as int * 3_600int;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(product, 3_600int);
            assert(product % 3_600int == 0) by (nonlinear_arith)
                requires product == units as int * 3_600int;
            assert(product / 3_600int == units as int) by (nonlinear_arith)
                requires product == units as int * 3_600int,
                    product % 3_600int == 0,
                    product == 3_600int * (product / 3_600int)
                        + product % 3_600int;
            p08_arithmetic::exact_capacity_quantity(
                units as int, 1_800int, 2int, 1int, 3_600int, units as int, units as int,
            );
        }
    }
    proof fn capacity_one_hour_exact(units: i128)
        requires 0 <= units && units <= i128::MAX,
        ensures p08_decision::capacity_quantity_spec(units, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>(units),
    {
        let capacity = units as int;
        let duration = 3_600int;
        let common = p08_decision::gcd_spec(capacity, duration);
        p08_decision::gcd_positive(capacity, duration);
        p08_decision::gcd_divides_inputs(capacity, duration);
        let reduced_capacity = capacity / common;
        let reduced_duration = duration / common;
        assert(capacity % common == 0);
        assert(duration % common == 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(capacity, common);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(duration, common);
        assert(capacity == common * reduced_capacity) by (nonlinear_arith)
            requires capacity % common == 0,
                reduced_capacity == capacity / common,
                capacity == common * (capacity / common) + capacity % common;
        assert(duration == common * reduced_duration) by (nonlinear_arith)
            requires duration % common == 0,
                reduced_duration == duration / common,
                duration == common * (duration / common) + duration % common;
        assert(reduced_duration > 0) by (nonlinear_arith)
            requires common > 0, duration > 0, duration == common * reduced_duration;
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(duration, reduced_duration);
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(common, 0, reduced_duration);
        assert(duration % reduced_duration == 0);
        capacity_gcd_is_divisor(duration, reduced_duration);

        let second = p08_decision::gcd_spec(duration, reduced_duration);
        p08_decision::gcd_positive(duration, reduced_duration);
        p08_decision::gcd_divides_inputs(duration, reduced_duration);
        capacity_gcd_is_divisor(duration, reduced_duration);
        assert(second == reduced_duration);
        assert(duration == 3_600);
        assert(duration == common * reduced_duration);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(duration, reduced_duration);
        assert(duration % reduced_duration == 0);
        assert(duration == reduced_duration * (duration / reduced_duration)
            + duration % reduced_duration);
        assert(duration >= reduced_duration) by (nonlinear_arith)
            requires duration == common * reduced_duration,
                common > 0, reduced_duration > 0;
        vstd::arithmetic::div_mod::lemma_div_pos_is_pos(duration, reduced_duration);
        assert(duration / reduced_duration == common) by (nonlinear_arith)
            requires duration == common * reduced_duration,
                duration == reduced_duration * (duration / reduced_duration)
                    + duration % reduced_duration,
                duration % reduced_duration == 0,
                duration / reduced_duration > 0,
                common > 0, reduced_duration > 0;
        let numerator_gcd = p08_decision::gcd_spec(1, 1);
        capacity_gcd_is_divisor(1, 1);
        assert(numerator_gcd == 1);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(1, numerator_gcd);
        assert(1int / numerator_gcd == 1int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(capacity, common);
        assert(capacity == common * reduced_capacity) by (nonlinear_arith)
            requires capacity % common == 0,
                reduced_capacity == capacity / common,
                capacity == common * (capacity / common) + capacity % common;
        assert(reduced_capacity * common == capacity) by (nonlinear_arith)
            requires capacity == common * reduced_capacity;
        reveal_with_fuel(p08_decision::capacity_quantity_spec, 1);
    }

    proof fn capacity_factor_one_hour_doubles_exactly(units: i128)
        requires 0 <= units && units <= i128::MAX / 7_200,
        ensures p08_decision::capacity_quantity_spec((units * 2) as i128, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>((units * 2) as i128),
    {
        let doubled = (units * 2) as i128;
        assert(doubled <= i128::MAX) by (nonlinear_arith)
            requires units <= i128::MAX / 7_200, units >= 0;
        capacity_one_hour_exact(units);
        capacity_one_hour_exact(doubled);
        assert(p08_decision::capacity_quantity_spec((units * 2) as i128, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>((units * 2) as i128));

        let one = p08_decision::capacity_quantity(10_000_000_000i128, 3_600, 1, 1);
        let two = p08_decision::capacity_quantity(20_000_000_000i128, 3_600, 1, 1);
        assert(one == p08_decision::capacity_quantity_spec(10_000_000_000i128, 3_600, 1, 1));
        assert(two == p08_decision::capacity_quantity_spec(20_000_000_000i128, 3_600, 1, 1));
        assert(p08_decision::capacity_quantity_spec(10_000_000_000i128, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
        assert(p08_decision::capacity_quantity_spec(20_000_000_000i128, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>(20_000_000_000i128)) by (compute);
    }

    proof fn capacity_rejects_nonpositive_conversion_factors(units: i128)
        requires units >= 0,
    {
        let zero_numerator = p08_decision::capacity_quantity(units, 3_600, 0, 1);
        let zero_denominator = p08_decision::capacity_quantity(units, 3_600, 1, 0);
        assert(zero_numerator == p08_decision::capacity_quantity_spec(units, 3_600, 0, 1));
        assert(zero_denominator == p08_decision::capacity_quantity_spec(units, 3_600, 1, 0));
        assert(zero_numerator == Err::<i128, p08_decision::ConversionError>(p08_decision::ConversionError::InvalidFactor));
        assert(zero_denominator == Err::<i128, p08_decision::ConversionError>(p08_decision::ConversionError::InvalidFactor));

        let zero_numerator = p08_decision::capacity_quantity(10_000_000_000i128, 3_600, 0, 1);
        let zero_denominator = p08_decision::capacity_quantity(10_000_000_000i128, 3_600, 1, 0);
        assert(zero_numerator == p08_decision::capacity_quantity_spec(10_000_000_000i128, 3_600, 0, 1));
        assert(zero_denominator == p08_decision::capacity_quantity_spec(10_000_000_000i128, 3_600, 1, 0));
        assert(zero_numerator == Err::<i128, p08_decision::ConversionError>(p08_decision::ConversionError::InvalidFactor));
        assert(zero_denominator == Err::<i128, p08_decision::ConversionError>(p08_decision::ConversionError::InvalidFactor));
    }

    proof fn capacity_exact_fractional_time_conserves(units: i128)
        requires 0 <= units && units <= i128::MAX / 3_600,
        ensures p08_arithmetic::capacity_quantity_model(units as int, 1_800int, 2int, 1int)
                == Ok::<i128, p08_decision::ConversionError>(units),
            p08_decision::capacity_quantity_spec(units, 3_600, 1, 1)
                == Ok::<i128, p08_decision::ConversionError>(units),
    {
        let half_hour = p08_decision::capacity_quantity(units, 1_800, 2, 1);
        let full_hour = p08_decision::capacity_quantity(units, 3_600, 1, 1);
        assert(half_hour == p08_decision::capacity_quantity_spec(units, 1_800, 2, 1));
        assert(full_hour == p08_decision::capacity_quantity_spec(units, 3_600, 1, 1));
        capacity_one_hour_exact(units);
        capacity_fractional_spec(units);

        let half_hour = p08_decision::capacity_quantity(10_000_000_000i128, 1_800, 2, 1);
        let full_hour = p08_decision::capacity_quantity(10_000_000_000i128, 3_600, 1, 1);
        assert(half_hour == p08_decision::capacity_quantity_spec(10_000_000_000i128, 1_800, 2, 1));
        assert(full_hour == p08_decision::capacity_quantity_spec(10_000_000_000i128, 3_600, 1, 1));
        assert(p08_decision::capacity_quantity_spec(10_000_000_000i128, 1_800, 2, 1)
            == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
        assert(p08_decision::capacity_quantity_spec(10_000_000_000i128, 3_600, 1, 1)
            == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
    }

    proof fn capacity_exact_one_second_boundary_is_preserved() {
        let quantity = p08_decision::capacity_quantity(10_000_000_000i128, 1, 3_600, 1);
        assert(quantity == p08_decision::capacity_quantity_spec(10_000_000_000i128, 1, 3_600, 1));
        assert(p08_decision::capacity_quantity_spec(10_000_000_000i128, 1, 3_600, 1)
            == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
    }

    proof fn capacity_rejects_inexact_thresholds() {
        let small = p08_decision::capacity_quantity(1i128, 1, 1, 1);
        let boundary = p08_decision::capacity_quantity(10_000_000_000i128, 1, 1, 1);
        assert(small == p08_decision::capacity_quantity_spec(1i128, 1, 1, 1));
        assert(boundary == p08_decision::capacity_quantity_spec(10_000_000_000i128, 1, 1, 1));
        assert(p08_decision::capacity_quantity_spec(1i128, 1, 1, 1)
            == Err::<i128, p08_decision::ConversionError>(p08_decision::ConversionError::Inexact)) by (compute);
        assert(p08_decision::capacity_quantity_spec(10_000_000_000i128, 1, 1, 1)
            == Err::<i128, p08_decision::ConversionError>(p08_decision::ConversionError::Inexact)) by (compute);
    }

    proof fn capacity_half_hour_with_double_conversion_is_exact() {
        let quantity = p08_decision::capacity_quantity(10_000_000_000i128, 1_800, 2, 1);
        assert(quantity == p08_decision::capacity_quantity_spec(10_000_000_000i128, 1_800, 2, 1));
        assert(p08_decision::capacity_quantity_spec(10_000_000_000i128, 1_800, 2, 1)
            == Ok::<i128, p08_decision::ConversionError>(10_000_000_000i128)) by (compute);
    }

    fn executable_conversion_matches_spec(units: i128) -> (result: Result<i128, p08_decision::ConversionError>)
        requires 0 <= units && units <= i128::MAX / 3_600,
        ensures result == p08_decision::capacity_quantity_spec(units, 3_600, 1, 1),
    {
        p08_decision::capacity_quantity(units, 3_600, 1, 1)
    }
}

#[path = "crates/assessment/src/report/pdf/decision.rs"]
mod pdf_decision;

#[path = "crates/assessment/src/evidence/status.rs"]
pub mod section_status;

pub mod evidence {
    pub mod status {
        pub use crate::section_status::*;
    }
}

#[path = "specs/verus/assessment_air16_pdf_block.rs"]
mod pdf_proof_block;

#[path = "crates/assessment/src/maps/aggregation/decision.rs"]
mod aggregation_decision;

#[path = "crates/assessment/src/finance/gpu_sagemaker_spend/decision.rs"]
mod aib24_decision;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_threshold_boundaries() -> bool {
    aggregation_decision::verify_threshold_boundaries()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
fn verify_production_grouping_boundaries() -> bool {
    aggregation_decision::verify_grouping_boundaries()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_membership_conservation() -> bool {
    let Some(at) = aggregation_decision::production_projection_step(7, 14, 8, 0, false) else {
        return false;
    };
    let Some(below) = aggregation_decision::production_projection_step(3, 11, 8, 0, false) else {
        return false;
    };
    aggregation_decision::production_partition_conserves_members(at, 8)
        && aggregation_decision::production_partition_conserves_members(below, 8)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_projection_kernel() -> bool {
    let Some(below) = aggregation_decision::production_projection_step(11, 18, 8, 13, true) else {
        return false;
    };
    let Some(at) = aggregation_decision::production_projection_step(11, 19, 8, 13, false) else {
        return false;
    };
    below.scope_start == 11
        && below.scope_end == 18
        && below.source_start == 11
        && below.source_end == 12
        && below.next_cursor == 12
        && !below.aggregate
        && below.unresolved_summary == 0
        && below.incomplete_coverage
        && at.scope_start == 11
        && at.scope_end == 19
        && at.source_start == 11
        && at.source_end == 19
        && at.next_cursor == 19
        && at.aggregate
        && at.unresolved_summary == 13
        && !at.incomplete_coverage
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_below_threshold_preserves_source_and_unresolved_disposition() -> bool {
    let Some(step) = aggregation_decision::production_projection_step(0, 3, 4, 2, true) else {
        return false;
    };
    !step.aggregate
        && step.scope_start == 0
        && step.scope_end == 3
        && step.source_start == 0
        && step.source_end == 1
        && step.next_cursor == 1
        && step.unresolved_summary == 0
        && step.incomplete_coverage
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_production_projection_cases() -> bool {
    let Some(below) = aggregation_decision::production_projection_step(0, 319, 320, 7, true) else {
        return false;
    };
    let Some(at) = aggregation_decision::production_projection_step(0, 320, 320, 7, true) else {
        return false;
    };
    let Some(above) = aggregation_decision::production_projection_step(0, 321, 320, 7, false)
    else {
        return false;
    };
    below.source_start == 0
        && below.source_end == 1
        && below.next_cursor == 1
        && below.scope_start == 0
        && below.scope_end == 319
        && !below.aggregate
        && below.unresolved_summary == 0
        && below.incomplete_coverage
        && at.source_start == 0
        && at.source_end == 320
        && at.next_cursor == 320
        && at.aggregate
        && at.unresolved_summary == 7
        && at.incomplete_coverage
        && above.source_start == 0
        && above.source_end == 321
        && above.next_cursor == 321
        && above.aggregate
        && above.unresolved_summary == 7
        && !above.incomplete_coverage
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn verify_flux_threshold_boundaries() -> bool {
    aggregation_decision::verify_threshold_boundaries()
        && aggregation_decision::verify_grouping_boundaries()
        && verify_production_projection_kernel()
        && verify_production_projection_cases()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == aib24_decision::ProductClass::Ec2Gpu))]
#[cfg_attr(flux, flux::sig(fn() -> aib24_decision::ProductClass[1]))]
fn verify_aib24_ec2_gpu_classification() -> aib24_decision::ProductClass {
    aib24_decision::classify_codes(1, 1)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == aib24_decision::ProductClass::SageMakerGpu))]
#[cfg_attr(flux, flux::sig(fn() -> aib24_decision::ProductClass[2]))]
fn verify_aib24_sagemaker_gpu_classification() -> aib24_decision::ProductClass {
    aib24_decision::classify_codes(2, 1)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == aib24_decision::ProductClass::Unclassified))]
#[cfg_attr(flux, flux::sig(fn() -> aib24_decision::ProductClass[0]))]
fn verify_aib24_wrong_product_is_unclassified() -> aib24_decision::ProductClass {
    aib24_decision::classify_codes(1, 2)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == aib24_decision::ProductClass::Unclassified))]
#[cfg_attr(flux, flux::sig(fn() -> aib24_decision::ProductClass[0]))]
fn verify_aib24_unknown_service_is_unclassified() -> aib24_decision::ProductClass {
    aib24_decision::classify_codes(3, 1)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (service_code == 1 || service_code == 2)))]
#[cfg_attr(flux, flux::sig(fn(service_code: u8) -> bool[service_code == 1 || service_code == 2]))]
fn verify_aib24_service_code_boundary(service_code: u8) -> bool {
    aib24_decision::known_compute_service_code(service_code)
}
