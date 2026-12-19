#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
pub(crate) mod arithmetic;
#[cfg(inventory_verus)]
use arithmetic::*;
#[cfg(inventory_verus)]
use arithmetic::{capacity_quantity_model, gcd_spec};
#[cfg(inventory_verus)]
verus! {
    struct ReducedCapacityQuantity {
        capacity: i128,
        duration: i64,
        numerator: u64,
        denominator: u64,
        capacity_factor: i128,
        duration_factor: i128,
        numerator_factor: i128,
        remaining_divisor: i128,
    }
}

#[cfg(not(inventory_verus))]
struct ReducedCapacityQuantity {
    capacity: i128,
    duration: i64,
    numerator: u64,
    denominator: u64,
    capacity_factor: i128,
    duration_factor: i128,
    numerator_factor: i128,
    remaining_divisor: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CapacityDimension {
    #[cfg_attr(flux, flux::variant(CapacityDimension[0]))]
    Concurrency,
    #[cfg_attr(flux, flux::variant(CapacityDimension[1]))]
    Cache,
    #[cfg_attr(flux, flux::variant(CapacityDimension[2]))]
    Inference,
    #[cfg_attr(flux, flux::variant(CapacityDimension[3]))]
    DatabaseThroughput,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
pub enum ConversionError {
    #[cfg_attr(flux, flux::variant(ConversionError[0]))]
    NegativeCapacity,
    #[cfg_attr(flux, flux::variant(ConversionError[1]))]
    InvalidDuration,
    #[cfg_attr(flux, flux::variant(ConversionError[2]))]
    InvalidFactor,
    #[cfg_attr(flux, flux::variant(ConversionError[3]))]
    Inexact,
    #[cfg_attr(flux, flux::variant(ConversionError[4]))]
    Overflow,
}

#[cfg_attr(flux, flux::sig(fn(requested: CapacityDimension, indexed: CapacityDimension) -> bool[requested == indexed]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == match (requested, indexed) {
    (CapacityDimension::Concurrency, CapacityDimension::Concurrency)
    | (CapacityDimension::Cache, CapacityDimension::Cache)
    | (CapacityDimension::Inference, CapacityDimension::Inference)
    | (CapacityDimension::DatabaseThroughput, CapacityDimension::DatabaseThroughput) => true,
    _ => false,
},))]
pub(super) fn dimension_matches(
    requested: CapacityDimension,
    indexed: CapacityDimension,
) -> bool {
    matches!(
        (requested, indexed),
        (CapacityDimension::Concurrency, CapacityDimension::Concurrency)
            | (CapacityDimension::Cache, CapacityDimension::Cache)
            | (CapacityDimension::Inference, CapacityDimension::Inference)
            | (CapacityDimension::DatabaseThroughput, CapacityDimension::DatabaseThroughput)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexedUnit {
    #[cfg_attr(flux, flux::variant(IndexedUnit[0]))]
    Concurrency,
    #[cfg_attr(flux, flux::variant(IndexedUnit[1]))]
    Cache,
    #[cfg_attr(flux, flux::variant(IndexedUnit[2]))]
    Inference,
    #[cfg_attr(flux, flux::variant(IndexedUnit[3]))]
    DatabaseThroughput,
    #[cfg_attr(flux, flux::variant(IndexedUnit[4]))]
    Requests,
    #[cfg_attr(flux, flux::variant(IndexedUnit[5]))]
    Other,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn indexed_unit_spec(unit: &str) -> IndexedUnit {
        if unit@ == "Concurrency"@ {
            IndexedUnit::Concurrency
        } else if unit@ == "Cache"@ {
            IndexedUnit::Cache
        } else if unit@ == "Inference"@ {
            IndexedUnit::Inference
        } else if unit@ == "DatabaseThroughput"@ {
            IndexedUnit::DatabaseThroughput
        } else if unit@ == "Requests"@ {
            IndexedUnit::Requests
        } else {
            IndexedUnit::Other
        }
    }

    pub open spec fn capacity_dimension_spec(unit: IndexedUnit) -> Option<CapacityDimension> {
        match unit {
            IndexedUnit::Concurrency => Some(CapacityDimension::Concurrency),
            IndexedUnit::Cache => Some(CapacityDimension::Cache),
            IndexedUnit::Inference => Some(CapacityDimension::Inference),
            IndexedUnit::DatabaseThroughput => Some(CapacityDimension::DatabaseThroughput),
            IndexedUnit::Requests | IndexedUnit::Other => None,
        }
    }
}

#[cfg_attr(flux, flux::sig(fn(unit: &str) -> IndexedUnit[if unit == "Concurrency" { 0 } else if unit == "Cache" { 1 } else if unit == "Inference" { 2 } else if unit == "DatabaseThroughput" { 3 } else if unit == "Requests" { 4 } else { 5 }]))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(indexed_unit_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == indexed_unit_spec(unit),))]
pub(super) fn classify_indexed_unit(unit: &str) -> IndexedUnit {
    if unit == "Concurrency" {
        IndexedUnit::Concurrency
    } else if unit == "Cache" {
        IndexedUnit::Cache
    } else if unit == "Inference" {
        IndexedUnit::Inference
    } else if unit == "DatabaseThroughput" {
        IndexedUnit::DatabaseThroughput
    } else if unit == "Requests" {
        IndexedUnit::Requests
    } else {
        IndexedUnit::Other
    }
}

#[cfg_attr(flux, flux::sig(fn(unit: IndexedUnit[@code]) -> Option<CapacityDimension[if code < 4 { code } else { 0 }]>[if code < 4 { 1 } else { 0}]))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(capacity_dimension_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == capacity_dimension_spec(unit),))]
pub(super) fn dimension_for_unit(unit: IndexedUnit) -> Option<CapacityDimension> {
    match unit {
        IndexedUnit::Concurrency => Some(CapacityDimension::Concurrency),
        IndexedUnit::Cache => Some(CapacityDimension::Cache),
        IndexedUnit::Inference => Some(CapacityDimension::Inference),
        IndexedUnit::DatabaseThroughput => Some(CapacityDimension::DatabaseThroughput),
        IndexedUnit::Requests | IndexedUnit::Other => None,
    }
}

#[cfg_attr(flux, flux::sig(fn(numerator: u64, denominator: u64) -> bool[numerator > 0 && denominator > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(positive => ensures positive == (numerator > 0 && denominator > 0),))]
pub(super) fn conversion_is_positive(numerator: u64, denominator: u64) -> bool {
    numerator > 0 && denominator > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128{left >= 0}, right: i128{right > 0}) -> Result<i128, ConversionError>))]
#[cfg_attr(inventory_verus, verus_spec(
    result => requires left >= 0 && right > 0,
        ensures result == Ok(gcd_spec(left as int, right as int) as i128),
            result is Ok ==> result->Ok_0 as int == gcd_spec(left as int, right as int),
            result is Ok ==> result->Ok_0 > 0 && result->Ok_0 <= right,
))]
fn greatest_common_divisor(left: i128, right: i128) -> Result<i128, ConversionError> {
    let mut candidate_left = left;
    let mut candidate_right = right;
    #[cfg(inventory_verus)]
    proof! {
        assert(left as int >= 0);
        assert(right as int > 0);
        assert(candidate_left as int >= 0);
        assert(candidate_right as int >= 0);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant left as int >= 0,
            right as int > 0,
            candidate_left as int >= 0,
            candidate_right as int >= 0,
            candidate_right as int <= right as int,
            candidate_left as int <= right as int || candidate_right == right,
            candidate_left as int > 0 || candidate_right as int > 0,
            gcd_spec(candidate_left as int, candidate_right as int)
                == gcd_spec(left as int, right as int),
        decreases candidate_right as int,
    ))]
    while candidate_right > 0 {
        #[cfg(inventory_verus)]
        let previous_left = candidate_left;
        #[cfg(inventory_verus)]
        let previous_right = candidate_right;
        #[cfg(inventory_verus)]
        proof! {
            assert(candidate_left as int >= 0);
            assert(candidate_right as int > 0);
            assert(candidate_left.checked_rem(candidate_right).is_some());
        }
        let Some(remainder) = candidate_left.checked_rem(candidate_right) else {
            return Err(ConversionError::Overflow);
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(candidate_left as int >= 0);
            assert(candidate_right as int > 0);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
                candidate_left as int, candidate_right as int,
            );
            vstd::arithmetic::div_mod::lemma_mod_bound(
                candidate_left as int, candidate_right as int,
            );
            assert(remainder as int == candidate_left as int % candidate_right as int);
            assert(remainder as int >= 0 && (remainder as int) < (candidate_right as int));
            assert(0 <= (remainder as int) && (remainder as int) < (candidate_right as int));
            gcd_step(candidate_left as int, candidate_right as int);
        }
        candidate_left = candidate_right;
        candidate_right = remainder;
        #[cfg(inventory_verus)]
        proof! {
            assert(candidate_left as int >= 0);
            assert(candidate_right as int >= 0);
            assert(remainder as int == previous_left as int % previous_right as int);
            assert(candidate_right < previous_right);
            assert(gcd_spec(candidate_left as int, candidate_right as int)
                == gcd_spec(left as int, right as int));
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(left as int >= 0 && right as int > 0);
        assert(candidate_left as int >= 0);
        assert(candidate_right as int == 0);
        reveal_with_fuel(gcd_spec, 1);
        assert(candidate_left as int == gcd_spec(left as int, right as int));
        gcd_positive(left as int, right as int);
        assert(candidate_left > 0);
    }
    Ok(candidate_left)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(value: i128{value >= 0}, divisor: i128{divisor > 0}) -> Result<i128, ConversionError>))]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    value >= 0 && divisor > 0 && value as int % divisor as int == 0,
    ensures result == Ok((value as int / divisor as int) as i128),
        result is Ok ==> result->Ok_0 as int * divisor as int == value as int,
        result is Ok && value > 0 ==> result->Ok_0 > 0,
))]
fn exact_quotient(value: i128, divisor: i128) -> Result<i128, ConversionError> {
    let Some(quotient) = value.checked_div(divisor) else {
        #[cfg(inventory_verus)]
        proof! {
            assert(value >= 0 && divisor > 0);
            assert(value.checked_div(divisor).is_some());
        }
        return Err(ConversionError::Overflow);
    };
    #[cfg(inventory_verus)]
    proof! {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(value as int, divisor as int);
        assert(quotient as int == value as int / divisor as int);
        assert(quotient as int * divisor as int == value as int) by (nonlinear_arith)
            requires quotient as int == value as int / divisor as int,
                value as int % divisor as int == 0,
                value as int == (value as int / divisor as int) * divisor as int
                    + value as int % divisor as int;
        if value > 0 {
            assert(quotient > 0) by (nonlinear_arith)
                requires quotient as int * divisor as int == value as int,
                    divisor > 0, value > 0;
        }
    }
    Ok(quotient)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    *factor > 0 && *divisor > 0,
    ensures result == Ok(()) && *final(factor) > 0 && *final(divisor) > 0,
        (*old(divisor) as int) % (*final(divisor) as int) == 0,
        gcd_spec(*final(factor) as int, *final(divisor) as int) == 1,
    *final(factor) as int * (*old(divisor)) as int
        == (*old(factor)) as int * *final(divisor) as int,
))]
fn reduce_factor(factor: &mut i128, divisor: &mut i128) -> Result<(), ConversionError> {
    let original_factor = *factor;
    let original_divisor = *divisor;
    let common = greatest_common_divisor(original_factor, original_divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        gcd_divides_inputs(original_factor as int, original_divisor as int);
        assert(common == gcd_spec(original_factor as int, original_divisor as int) as i128);
        assert(common as int == gcd_spec(original_factor as int, original_divisor as int));
        assert(original_factor as int % common as int == 0);
        assert(original_divisor as int % common as int == 0);
    }
    let reduced_factor = exact_quotient(original_factor, common)?;
    let reduced_divisor = exact_quotient(original_divisor, common)?;
    #[cfg(inventory_verus)]
    proof! {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            original_factor as int, common as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            original_divisor as int, common as int,
        );
        assert(reduced_factor as int * common as int == original_factor as int);
        assert(reduced_divisor as int * common as int == original_divisor as int);
        assert(gcd_spec(original_factor as int, original_divisor as int)
            == common as int);
        assert(reduced_factor as int * common as int == original_factor as int);
        assert(reduced_divisor as int * common as int == original_divisor as int);
        assert(reduced_factor as int * original_divisor as int
            == original_factor as int * reduced_divisor as int) by (nonlinear_arith)
            requires reduced_factor as int * common as int == original_factor as int,
                reduced_divisor as int * common as int == original_divisor as int,
                common as int > 0;
        vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(
            common as int, 0, reduced_divisor as int,
        );
        assert(original_divisor as int % reduced_divisor as int == 0);
        assert(reduced_factor as int == original_factor as int / common as int);
        assert(reduced_divisor as int == original_divisor as int / common as int);
        gcd_reduced_is_one(original_factor as int, original_divisor as int);
        assert(gcd_spec(reduced_factor as int, reduced_divisor as int) == 1);
    }
    *factor = reduced_factor;
    *divisor = reduced_divisor;
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    left > 0 && middle > 0 && right > 0,
    ensures (result is Ok) == (left as int * middle as int * right as int <= i128::MAX as int),
        result is Ok ==> result->Ok_0 as int == left as int * middle as int * right as int,
))]
fn checked_product(left: i128, middle: i128, right: i128) -> Result<i128, ()> {
    let Some(partial) = left.checked_mul(middle) else {
        #[cfg(inventory_verus)]
        proof! {
            assert((left as int * middle as int) > i128::MAX as int);
            assert(left as int * middle as int * right as int > i128::MAX as int)
                by (nonlinear_arith)
                requires left > 0, middle > 0, right > 0,
                    left as int * middle as int > i128::MAX as int;
        }
        return Err(());
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(partial as int == left as int * middle as int);
    }
    let Some(product) = partial.checked_mul(right) else {
        #[cfg(inventory_verus)]
        proof! {
            assert((partial as int * right as int) > i128::MAX as int);
            assert(left as int * middle as int * right as int > i128::MAX as int)
                by (nonlinear_arith)
                requires left > 0, middle > 0, right > 0,
                    partial as int == left as int * middle as int,
                    partial as int * right as int > i128::MAX as int;
        }
        return Err(());
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(partial as int == left as int * middle as int);
        assert(product as int == partial as int * right as int);
        assert(product as int == left as int * middle as int * right as int)
            by (nonlinear_arith)
            requires partial as int == left as int * middle as int,
                product as int == partial as int * right as int;
    }
    Ok(product)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    input.capacity > 0 && input.duration > 0 && input.numerator > 0 && input.denominator > 0,
    input.remaining_divisor > 0,
    input.capacity_factor > 0 && input.duration_factor > 0 && input.numerator_factor > 0,
    input.capacity_factor as int * input.duration_factor as int * input.numerator_factor as int
        * (3600int * input.denominator as int)
        == input.capacity as int * input.duration as int * input.numerator as int * input.remaining_divisor as int,
    gcd_spec(
        input.capacity_factor as int * input.duration_factor as int * input.numerator_factor as int,
        input.remaining_divisor as int,
    ) == 1,
    ensures result == capacity_quantity_model(
        input.capacity as int, input.duration as int, input.numerator as int, input.denominator as int,
    ),
))]
fn finish_capacity_quantity(input: ReducedCapacityQuantity) -> Result<i128, ConversionError> {
    let ReducedCapacityQuantity {
        capacity: _capacity,
        duration: _duration,
        numerator: _numerator,
        denominator: _denominator,
        capacity_factor,
        duration_factor,
        numerator_factor,
        remaining_divisor,
    } = input;
    if remaining_divisor != 1 {
        #[cfg(inventory_verus)]
        proof! {
            let reduced_product = capacity_factor as int * duration_factor as int * numerator_factor as int;
            inexact_capacity_quantity(
                _capacity as int, _duration as int, _numerator as int, _denominator as int,
                3600int * _denominator as int, remaining_divisor as int, reduced_product,
            );
        }
        return Err(ConversionError::Inexact);
    }
    let checked = checked_product(capacity_factor, duration_factor, numerator_factor);
    match checked {
        Ok(quantity) => {
            #[cfg(inventory_verus)]
            proof! {
                let reduced_product = capacity_factor as int * duration_factor as int * numerator_factor as int;
                exact_capacity_quantity(
                    _capacity as int, _duration as int, _numerator as int, _denominator as int,
                    3600int * _denominator as int, reduced_product, quantity as int,
                );
            }
            Ok(quantity)
        }
        Err(()) => {
            #[cfg(inventory_verus)]
            proof! {
                let reduced_product = capacity_factor as int * duration_factor as int * numerator_factor as int;
                overflow_capacity_quantity(
                    _capacity as int, _duration as int, _numerator as int, _denominator as int,
                    3600int * _denominator as int, reduced_product,
                );
            }
            Err(ConversionError::Overflow)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn(capacity: i128, duration_seconds: i64, numerator: u64, denominator: u64)
        -> Result<i128, ConversionError>
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == capacity_quantity_model(
        capacity as int, duration_seconds as int, numerator as int, denominator as int,
    ),
    capacity < 0 ==> result == Err(ConversionError::NegativeCapacity),
    capacity >= 0 && duration_seconds <= 0 ==> result == Err(ConversionError::InvalidDuration),
    capacity >= 0 && duration_seconds > 0 && (numerator == 0 || denominator == 0)
        ==> result == Err(ConversionError::InvalidFactor),
    result is Ok ==> result->Ok_0 >= 0,
))]
pub(super) fn capacity_quantity(
    capacity: i128,
    duration_seconds: i64,
    numerator: u64,
    denominator: u64,
) -> Result<i128, ConversionError> {
    if capacity < 0 {
        return Err(ConversionError::NegativeCapacity);
    }
    if duration_seconds <= 0 {
        return Err(ConversionError::InvalidDuration);
    }
    if numerator == 0 || denominator == 0 {
        return Err(ConversionError::InvalidFactor);
    }
    if capacity == 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal_with_fuel(capacity_quantity_model, 1);
            assert(capacity_quantity_model(
                capacity as int, duration_seconds as int, numerator as int, denominator as int,
            ) == Ok(0));
        }
        return Ok(0);
    }
    let mut capacity_factor = capacity;
    let mut duration_factor = i128::from(duration_seconds);
    let mut numerator_factor = i128::from(numerator);
    let mut divisor = 3_600_i128
        .checked_mul(i128::from(denominator))
        .ok_or(ConversionError::Overflow)?;
    reduce_factor(&mut capacity_factor, &mut divisor)?;
    #[cfg(inventory_verus)]
    let first_divisor = divisor;
    reduce_factor(&mut duration_factor, &mut divisor)?;
    #[cfg(inventory_verus)]
    let second_divisor = divisor;
    reduce_factor(&mut numerator_factor, &mut divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        reduced_capacity_product(
            capacity as int, duration_seconds as int, numerator as int,
            3600int * denominator as int, first_divisor as int, second_divisor as int,
            divisor as int, capacity_factor as int, duration_factor as int, numerator_factor as int,
        );
    }
    finish_capacity_quantity(ReducedCapacityQuantity {
        capacity,
        duration: duration_seconds,
        numerator,
        denominator,
        capacity_factor,
        duration_factor,
        numerator_factor,
        remaining_divisor: divisor,
    })
}

#[cfg(test)]
mod tests {
    use super::{
        CapacityDimension, IndexedUnit, capacity_quantity, classify_indexed_unit,
        conversion_is_positive, dimension_for_unit, dimension_matches,
    };

    #[test]
    fn capacity_dimensions_are_explicit_and_disjoint_from_requests() {
        let cases = [
            ("Concurrency", Some(CapacityDimension::Concurrency)),
            ("Cache", Some(CapacityDimension::Cache)),
            ("Inference", Some(CapacityDimension::Inference)),
            ("DatabaseThroughput", Some(CapacityDimension::DatabaseThroughput)),
            ("Requests", None),
            ("Quantum", None),
        ];
        for (unit, expected) in cases {
            assert_eq!(dimension_for_unit(classify_indexed_unit(unit)), expected);
        }
        assert_eq!(classify_indexed_unit("Requests"), IndexedUnit::Requests);
        assert_eq!(classify_indexed_unit("Quantum"), IndexedUnit::Other);
        assert!(!dimension_matches(CapacityDimension::Concurrency, CapacityDimension::Cache));
    }

    #[test]
    fn capacity_conversion_uses_checked_exact_integer_arithmetic() {
        assert_eq!(capacity_quantity(10_000_000_000, 3_600, 1, 1), Ok(10_000_000_000));
        assert_eq!(capacity_quantity(10_000_000_000, 1_800, 2, 1), Ok(10_000_000_000));
        assert_eq!(capacity_quantity(10_000_000_000, 1, 3_600, 1), Ok(10_000_000_000));
        assert_eq!(
            capacity_quantity(10_000_000_000, 3_600, u64::MAX, u64::MAX),
            Ok(10_000_000_000),
        );
        assert_eq!(capacity_quantity(1, 1, 1, 1), Err(super::ConversionError::Inexact));
        assert_eq!(capacity_quantity(-1, 3_600, 1, 1), Err(super::ConversionError::NegativeCapacity));
        assert_eq!(capacity_quantity(1, 0, 1, 1), Err(super::ConversionError::InvalidDuration));
        assert_eq!(capacity_quantity(1, 3_600, 0, 1), Err(super::ConversionError::InvalidFactor));
        assert_eq!(
            capacity_quantity(i128::MAX, i64::MAX, u64::MAX, 1),
            Err(super::ConversionError::Overflow)
        );
        assert!(!conversion_is_positive(0, 1));
        assert!(!conversion_is_positive(1, 0));
    }
}
