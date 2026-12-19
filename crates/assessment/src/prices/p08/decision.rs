#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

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
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == (requested == indexed),))]
pub(super) fn dimension_matches(requested: CapacityDimension, indexed: CapacityDimension) -> bool {
    requested == indexed
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum IndexedUnit {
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

#[cfg(inventory_verus)]
verus! {
    pub open spec fn gcd_spec(left: int, right: int) -> int
        recommends left >= 0 && right >= 0
        decreases right
    {
        if right == 0 { left } else { gcd_spec(right, left % right) }
    }

    pub open spec fn gcd_result_spec(left: i128, right: i128) -> Result<i128, ConversionError> {
        Ok(gcd_spec(left as int, right as int) as i128)
    }

    pub proof fn gcd_remainder_preserves(left: int, right: int)
        requires left >= 0 && right > 0,
        ensures gcd_spec(left, right) == gcd_spec(right, left % right),
    {
        assert(left % right >= 0) by (nonlinear_arith);
    }

    pub open spec fn capacity_quantity_spec(
        capacity: i128,
        duration_seconds: i64,
        numerator: u64,
        denominator: u64,
    ) -> Result<i128, ConversionError> {
        if capacity < 0 {
            Err(ConversionError::NegativeCapacity)
        } else if duration_seconds <= 0 {
            Err(ConversionError::InvalidDuration)
        } else if numerator == 0 || denominator == 0 {
            Err(ConversionError::InvalidFactor)
        } else if 3_600int * denominator as int > i128::MAX as int {
            Err(ConversionError::Overflow)
        } else {
            let divisor = 3_600int * denominator as int;
            let capacity_gcd = gcd_spec(capacity as int, divisor);
            let reduced_capacity = capacity as int / capacity_gcd;
            let divisor = divisor / capacity_gcd;
            let duration = duration_seconds as int;
            let duration_gcd = gcd_spec(duration, divisor);
            let reduced_duration = duration / duration_gcd;
            let divisor = divisor / duration_gcd;
            let numerator = numerator as int;
            let numerator_gcd = gcd_spec(numerator, divisor);
            let reduced_numerator = numerator / numerator_gcd;
            let divisor = divisor / numerator_gcd;
            if divisor != 1 {
                Err(ConversionError::Inexact)
            } else {
                let quotient = reduced_capacity * reduced_duration * reduced_numerator;
                if quotient > i128::MAX as int {
                    Err(ConversionError::Overflow)
                } else {
                    Ok(quotient as i128)
                }
            }
        }
    }
}
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(capacity_quantity_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn(capacity: i128, duration_seconds: i64, numerator: u64, denominator: u64) -> Result<i128, ConversionError>[
        if capacity < 0 {
            result is Err && result->Err_0 is ConversionError[0]
        } else if duration_seconds <= 0 {
            result is Err && result->Err_0 is ConversionError[1]
        } else if numerator == 0 || denominator == 0 {
            result is Err && result->Err_0 is ConversionError[2]
        } else if (capacity as int * duration_seconds as int * numerator as int)
            % (3_600int * denominator as int) != 0
        {
            result is Err && result->Err_0 is ConversionError[3]
        } else if (capacity as int * duration_seconds as int * numerator as int)
            / (3_600int * denominator as int) > i128::MAX as int
        {
            result is Err && result->Err_0 is ConversionError[4]
        } else {
            result is Ok
                && result->Ok_0 as int == (capacity as int * duration_seconds as int * numerator as int)
                    / (3_600int * denominator as int)
        }
    ]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == capacity_quantity_spec(capacity, duration_seconds, numerator, denominator),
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
    if !conversion_is_positive(numerator, denominator) {
        return Err(ConversionError::InvalidFactor);
    }
    let mut divisor = 3_600_i128
        .checked_mul(i128::from(denominator))
        .ok_or(ConversionError::Overflow)?;
    let capacity_divisor = greatest_common_divisor(capacity, divisor)?;
    let capacity = capacity
        .checked_div(capacity_divisor)
        .ok_or(ConversionError::Overflow)?;
    divisor = divisor
        .checked_div(capacity_divisor)
        .ok_or(ConversionError::Overflow)?;
    let duration = i128::from(duration_seconds);
    let duration_divisor = greatest_common_divisor(duration, divisor)?;
    let duration = duration
        .checked_div(duration_divisor)
        .ok_or(ConversionError::Overflow)?;
    divisor = divisor
        .checked_div(duration_divisor)
        .ok_or(ConversionError::Overflow)?;
    let numerator = i128::from(numerator);
    let numerator_divisor = greatest_common_divisor(numerator, divisor)?;
    let numerator = numerator
        .checked_div(numerator_divisor)
        .ok_or(ConversionError::Overflow)?;
    divisor = divisor
        .checked_div(numerator_divisor)
        .ok_or(ConversionError::Overflow)?;
    if divisor != 1 {
        return Err(ConversionError::Inexact);
    }
    capacity
        .checked_mul(duration)
        .and_then(|value| value.checked_mul(numerator))
        .ok_or(ConversionError::Overflow)
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(gcd_result_spec))]
#[cfg_attr(inventory_verus, verus_verify(dual_spec, open))]
#[cfg_attr(flux, flux::sig(fn(left: i128{left >= 0}, right: i128{right > 0}) -> Result<i128, ConversionError>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == Ok(gcd_spec(left as int, right as int) as i128),
    result.is_ok() ==> result->Ok_0 > 0
        && left as int % result->Ok_0 as int == 0
        && right as int % result->Ok_0 as int == 0,
))]
pub(super) fn greatest_common_divisor(left: i128, right: i128) -> Result<i128, ConversionError> {
    if left == 0 {
        return Ok(right);
    }
    let mut candidate_left = left;
    let mut candidate_right = right;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant candidate_left >= 0,
            candidate_right >= 0,
            candidate_left > 0 || candidate_right > 0,
            gcd_spec(candidate_left as int, candidate_right as int)
                == gcd_spec(left as int, right as int),
        decreases candidate_right,
    ))]
    while candidate_right != 0 {
        let remainder = candidate_left
            .checked_rem(candidate_right)
            .ok_or(ConversionError::Overflow)?;
        #[cfg(inventory_verus)]
        proof! {
            gcd_remainder_preserves(candidate_left as int, candidate_right as int);
            assert(candidate_left as int % candidate_right as int == remainder as int)
                by (nonlinear_arith);
        }
        candidate_left = candidate_right;
        candidate_right = remainder;
    }
    Ok(candidate_left)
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
            (
                "DatabaseThroughput",
                Some(CapacityDimension::DatabaseThroughput),
            ),
            ("Requests", None),
            ("Quantum", None),
        ];
        for (unit, expected) in cases {
            assert_eq!(dimension_for_unit(classify_indexed_unit(unit)), expected);
        }
        assert_eq!(classify_indexed_unit("Requests"), IndexedUnit::Requests);
        assert_eq!(classify_indexed_unit("Quantum"), IndexedUnit::Other);
        assert!(!dimension_matches(
            CapacityDimension::Concurrency,
            CapacityDimension::Cache
        ));
    }

    #[test]
    fn capacity_conversion_uses_checked_exact_integer_arithmetic() {
        assert_eq!(
            capacity_quantity(10_000_000_000, 3_600, 1, 1),
            Ok(10_000_000_000)
        );
        assert_eq!(
            capacity_quantity(10_000_000_000, 1_800, 2, 1),
            Ok(10_000_000_000)
        );
        assert_eq!(
            capacity_quantity(10_000_000_000, 1, 3_600, 1),
            Ok(10_000_000_000)
        );
        assert_eq!(
            capacity_quantity(10_000_000_000, 3_600, u64::MAX, u64::MAX),
            Ok(10_000_000_000),
        );
        assert_eq!(
            capacity_quantity(1, 1, 1, 1),
            Err(super::ConversionError::Inexact)
        );
        assert_eq!(
            capacity_quantity(-1, 3_600, 1, 1),
            Err(super::ConversionError::NegativeCapacity)
        );
        assert_eq!(
            capacity_quantity(1, 0, 1, 1),
            Err(super::ConversionError::InvalidDuration)
        );
        assert_eq!(
            capacity_quantity(1, 3_600, 0, 1),
            Err(super::ConversionError::InvalidFactor)
        );
        assert_eq!(
            capacity_quantity(i128::MAX / 3_600 * 3_600, i64::MAX, u64::MAX, 1),
            Err(super::ConversionError::Overflow)
        );
        assert!(!conversion_is_positive(0, 1));
        assert!(!conversion_is_positive(1, 0));
    }
}
