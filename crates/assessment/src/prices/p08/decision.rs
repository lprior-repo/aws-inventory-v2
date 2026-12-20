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
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(dimension_matches_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures matches == dimension_matches_spec(requested, indexed),))]
pub(super) fn dimension_matches(requested: CapacityDimension, indexed: CapacityDimension) -> bool {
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
    pub(super) open spec fn dimension_matches_spec(
        requested: CapacityDimension,
        indexed: CapacityDimension,
    ) -> bool {
        match (requested, indexed) {
            (CapacityDimension::Concurrency, CapacityDimension::Concurrency)
            | (CapacityDimension::Cache, CapacityDimension::Cache)
            | (CapacityDimension::Inference, CapacityDimension::Inference)
            | (CapacityDimension::DatabaseThroughput, CapacityDimension::DatabaseThroughput) => true,
            _ => false,
        }
    }

    pub(super) open spec fn indexed_unit_spec(unit: &str) -> IndexedUnit {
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

    pub(super) open spec fn capacity_dimension_spec(unit: IndexedUnit) -> Option<CapacityDimension> {
        match unit {
            IndexedUnit::Concurrency => Some(CapacityDimension::Concurrency),
            IndexedUnit::Cache => Some(CapacityDimension::Cache),
            IndexedUnit::Inference => Some(CapacityDimension::Inference),
            IndexedUnit::DatabaseThroughput => Some(CapacityDimension::DatabaseThroughput),
            IndexedUnit::Requests | IndexedUnit::Other => None,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn strings_equal_spec(left: &str, right: &str) -> bool {
        left@ == right@
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == strings_equal_spec(left, right),))]
fn strings_equal(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(flux, flux::sig(fn(unit: &str) -> IndexedUnit[if unit == "Concurrency" { 0 } else if unit == "Cache" { 1 } else if unit == "Inference" { 2 } else if unit == "DatabaseThroughput" { 3 } else if unit == "Requests" { 4 } else { 5 }]))]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(indexed_unit_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == indexed_unit_spec(unit),))]
pub(super) fn classify_indexed_unit(unit: &str) -> IndexedUnit {
    if strings_equal(unit, "Concurrency") {
        IndexedUnit::Concurrency
    } else if strings_equal(unit, "Cache") {
        IndexedUnit::Cache
    } else if strings_equal(unit, "Inference") {
        IndexedUnit::Inference
    } else if strings_equal(unit, "DatabaseThroughput") {
        IndexedUnit::DatabaseThroughput
    } else if strings_equal(unit, "Requests") {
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
#[cfg_attr(inventory_verus, verus_spec(result => requires
    dividend >= 0, divisor > 0, dividend as int % divisor as int == 0,
    ensures result is Ok,
        result->Ok_0 as int == dividend as int / divisor as int,
        dividend > 0 ==> result->Ok_0 > 0,
))]
fn divide_capacity_exact(dividend: i128, divisor: i128) -> Result<i128, ConversionError> {
    #[cfg(inventory_verus)]
    proof! {
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            dividend as int, divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_div_pos_is_pos(
            dividend as int, divisor as int,
        );
        if dividend > 0 {
            assert(dividend as int / divisor as int > 0) by (nonlinear_arith)
                requires dividend as int > 0,
                    divisor as int > 0,
                    dividend as int % divisor as int == 0,
                    dividend as int
                        == divisor as int * (dividend as int / divisor as int)
                            + dividend as int % divisor as int;
        }
    }
    match dividend.checked_div(divisor) {
        Some(quotient) => Ok(quotient),
        None => Err(ConversionError::Overflow),
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn gcd_spec(left: int, right: int) -> int
        recommends left >= 0 && right >= 0,
        decreases right
    {
        if right > 0 {
            proof {
                vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
                assert(0 <= left % right < right);
            }
            gcd_spec(right, left % right)
        } else {
            left
        }
    }
    pub(super) open spec fn gcd_result_spec(left: i128, right: i128) -> Result<i128, ConversionError>
        recommends left >= 0 && right > 0
    {
        Ok::<i128, ConversionError>(gcd_spec(left as int, right as int) as i128)
    }

    pub proof fn gcd_remainder_preserves(left: int, right: int)
        requires left >= 0 && right > 0,
        ensures gcd_spec(left, right) == gcd_spec(right, left % right),
    {
        vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
        reveal_with_fuel(gcd_spec, 1);
    }

    pub proof fn gcd_positive(left: int, right: int)
        requires left >= 0, right > 0,
        ensures gcd_spec(left, right) > 0,
        decreases right,
    {
        if left % right == 0 {
            reveal_with_fuel(gcd_spec, 1);
            vstd::arithmetic::div_mod::lemma_mod_self_0(right);
            assert(gcd_spec(right, 0) == right);
            assert(gcd_spec(left, right) == right);
        } else {
            vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
            let remainder = left % right;
            assert(remainder > 0);
            gcd_positive(right, remainder);
            gcd_remainder_preserves(left, right);
            assert(gcd_spec(left, right) == gcd_spec(right, remainder));
        }
    }

    pub proof fn gcd_divides_inputs(left: int, right: int)
        requires left >= 0, right > 0,
        ensures left % gcd_spec(left, right) == 0,
            right % gcd_spec(left, right) == 0,
        decreases right,
    {
        vstd::arithmetic::div_mod::lemma_mod_bound(left, right);
        gcd_positive(left, right);
        let divisor = gcd_spec(left, right);
        let remainder = left % right;
        if remainder == 0 {
            reveal_with_fuel(gcd_spec, 2);
            assert(divisor == right);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left, right);
            vstd::arithmetic::div_mod::lemma_mod_self_0(right);
            assert(left == right * (left / right)) by (nonlinear_arith)
                requires left == right * (left / right) + left % right,
                    left % right == 0;
            vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(left / right, 0, right);
            assert(left % divisor == 0);
            assert(right % divisor == 0);
        } else {
            gcd_divides_inputs(right, remainder);
            gcd_remainder_preserves(left, right);
            assert(divisor == gcd_spec(right, remainder));
            assert(right % divisor == 0);
            assert(remainder % divisor == 0);
            let quotient = left / right;
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(left, right);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(right, divisor);
            vstd::arithmetic::div_mod::lemma_fundamental_div_mod(remainder, divisor);
            assert(left == quotient * right + remainder) by (nonlinear_arith)
                requires quotient == left / right, remainder == left % right,
                    left == right * (left / right) + left % right;
            let right_quotient = right / divisor;
            let remainder_quotient = remainder / divisor;
            assert(left == divisor * (quotient * right_quotient + remainder_quotient))
                by (nonlinear_arith)
                requires right % divisor == 0, remainder % divisor == 0,
                    right == divisor * (right / divisor),
                    remainder == divisor * (remainder / divisor),
                    right_quotient == right / divisor,
                    remainder_quotient == remainder / divisor,
                    left == quotient * right + remainder;
            vstd::arithmetic::div_mod::lemma_mod_multiples_vanish(
                quotient * right_quotient + remainder_quotient, 0, divisor,
            );
            assert(left % divisor == 0);
        }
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
    #[cfg(inventory_verus)]
    let original_capacity = capacity;
    if capacity < 0 {
        return Err(ConversionError::NegativeCapacity);
    }
    if duration_seconds <= 0 {
        return Err(ConversionError::InvalidDuration);
    }
    if !conversion_is_positive(numerator, denominator) {
        return Err(ConversionError::InvalidFactor);
    }
    let divisor = 3_600_i128
        .checked_mul(i128::from(denominator))
        .ok_or(ConversionError::Overflow)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(divisor as int == 3600 * denominator as int);
        assert(divisor > 0) by (nonlinear_arith)
            requires divisor as int == 3600 * denominator as int, denominator > 0;
    }
    let capacity_divisor = greatest_common_divisor(capacity, divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(capacity_divisor as int == gcd_spec(capacity as int, divisor as int));
        assert(capacity_divisor > 0);
        assert(capacity as int % capacity_divisor as int == 0);
        assert(divisor as int % capacity_divisor as int == 0);
    }
    let reduced_capacity = divide_capacity_exact(capacity, capacity_divisor)?;
    let reduced_divisor = divide_capacity_exact(divisor, capacity_divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(reduced_capacity as int == capacity as int / capacity_divisor as int);
        assert(reduced_divisor as int == divisor as int / capacity_divisor as int);
        assert(reduced_divisor > 0);
    }
    let duration = i128::from(duration_seconds);
    let duration_divisor = greatest_common_divisor(duration, reduced_divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(duration_divisor as int == gcd_spec(duration as int, reduced_divisor as int));
        assert(duration_divisor > 0);
        assert(duration as int % duration_divisor as int == 0);
        assert(reduced_divisor as int % duration_divisor as int == 0);
    }
    let reduced_duration = divide_capacity_exact(duration, duration_divisor)?;
    let second_divisor = divide_capacity_exact(reduced_divisor, duration_divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(reduced_duration as int == duration as int / duration_divisor as int);
        assert(second_divisor as int == reduced_divisor as int / duration_divisor as int);
        assert(second_divisor > 0);
    }
    let numerator_units = i128::from(numerator);
    let numerator_divisor = greatest_common_divisor(numerator_units, second_divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(numerator_divisor as int == gcd_spec(numerator as int, second_divisor as int));
        assert(numerator_divisor > 0);
        assert(numerator as int % numerator_divisor as int == 0);
        assert(second_divisor as int % numerator_divisor as int == 0);
    }
    let reduced_numerator = divide_capacity_exact(numerator_units, numerator_divisor)?;
    let final_divisor = divide_capacity_exact(second_divisor, numerator_divisor)?;
    #[cfg(inventory_verus)]
    proof! {
        assert(reduced_numerator as int == numerator as int / numerator_divisor as int);
        assert(final_divisor as int == second_divisor as int / numerator_divisor as int);
        assert(final_divisor > 0);
    }
    if final_divisor != 1 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(capacity_quantity_spec);
            assert(gcd_spec(capacity as int, divisor as int) == capacity_divisor as int);
            assert(gcd_spec(duration_seconds as int, reduced_divisor as int)
                == duration_divisor as int);
            assert(gcd_spec(numerator as int, second_divisor as int)
                == numerator_divisor as int);
            assert(final_divisor as int == second_divisor as int / numerator_divisor as int);
            assert(capacity_quantity_spec(
                original_capacity,
                duration_seconds,
                numerator,
                denominator,
            ) == Err::<i128, ConversionError>(ConversionError::Inexact));
        }
        return Err(ConversionError::Inexact);
    }
    let first_product = reduced_capacity.checked_mul(reduced_duration);
    let final_product = match first_product {
        Some(product) => product.checked_mul(reduced_numerator),
        None => None,
    };
    let result = final_product.ok_or(ConversionError::Overflow);
    #[cfg(inventory_verus)]
    proof! {
        reveal(capacity_quantity_spec);
        assert(3_600int * denominator as int == divisor as int);
        assert(gcd_spec(original_capacity as int, divisor as int)
            == capacity_divisor as int);
        assert(original_capacity as int % capacity_divisor as int == 0);
        assert(divisor as int % capacity_divisor as int == 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            original_capacity as int,
            capacity_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            divisor as int,
            capacity_divisor as int,
        );
        assert(original_capacity as int / capacity_divisor as int == reduced_capacity as int);
        assert(divisor as int / capacity_divisor as int == reduced_divisor as int);
        assert(gcd_spec(duration_seconds as int, reduced_divisor as int)
            == duration_divisor as int);
        assert(duration_seconds as int % duration_divisor as int == 0);
        assert(reduced_divisor as int % duration_divisor as int == 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            duration_seconds as int,
            duration_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            reduced_divisor as int,
            duration_divisor as int,
        );
        assert(duration_seconds as int / duration_divisor as int == reduced_duration as int);
        assert(reduced_divisor as int / duration_divisor as int == second_divisor as int);
        assert(gcd_spec(numerator as int, second_divisor as int)
            == numerator_divisor as int);
        assert(numerator as int % numerator_divisor as int == 0);
        assert(second_divisor as int % numerator_divisor as int == 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            numerator as int,
            numerator_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            second_divisor as int,
            numerator_divisor as int,
        );
        assert(numerator as int / numerator_divisor as int == reduced_numerator as int);
        assert(second_divisor as int / numerator_divisor as int == 1);
        assert(reduced_capacity >= 0);
        assert(reduced_duration > 0);
        assert(reduced_numerator > 0);
        assert(duration as int == duration_seconds as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            capacity as int,
            capacity_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            divisor as int,
            capacity_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            duration as int,
            duration_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            reduced_divisor as int,
            duration_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            numerator as int,
            numerator_divisor as int,
        );
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            second_divisor as int,
            numerator_divisor as int,
        );
        assert(capacity as int == capacity_divisor as int * reduced_capacity as int)
            by (nonlinear_arith)
            requires capacity as int
                    == capacity_divisor as int * (capacity as int / capacity_divisor as int)
                        + capacity as int % capacity_divisor as int,
                capacity as int % capacity_divisor as int == 0,
                reduced_capacity as int == capacity as int / capacity_divisor as int;
        assert(divisor as int == capacity_divisor as int * reduced_divisor as int)
            by (nonlinear_arith)
            requires divisor as int
                    == capacity_divisor as int * (divisor as int / capacity_divisor as int)
                        + divisor as int % capacity_divisor as int,
                divisor as int % capacity_divisor as int == 0,
                reduced_divisor as int == divisor as int / capacity_divisor as int;
        assert(duration as int == duration_divisor as int * reduced_duration as int)
            by (nonlinear_arith)
            requires duration as int
                    == duration_divisor as int * (duration as int / duration_divisor as int)
                        + duration as int % duration_divisor as int,
                duration as int % duration_divisor as int == 0,
                reduced_duration as int == duration as int / duration_divisor as int;
        assert(reduced_divisor as int == duration_divisor as int * second_divisor as int)
            by (nonlinear_arith)
            requires reduced_divisor as int
                    == duration_divisor as int
                        * (reduced_divisor as int / duration_divisor as int)
                        + reduced_divisor as int % duration_divisor as int,
                reduced_divisor as int % duration_divisor as int == 0,
                second_divisor as int == reduced_divisor as int / duration_divisor as int;
        assert(numerator as int == numerator_divisor as int * reduced_numerator as int)
            by (nonlinear_arith)
            requires numerator as int
                    == numerator_divisor as int * (numerator as int / numerator_divisor as int)
                        + numerator as int % numerator_divisor as int,
                numerator as int % numerator_divisor as int == 0,
                reduced_numerator as int == numerator as int / numerator_divisor as int;
        assert(second_divisor as int == numerator_divisor as int * final_divisor as int)
            by (nonlinear_arith)
            requires second_divisor as int
                    == numerator_divisor as int
                        * (second_divisor as int / numerator_divisor as int)
                        + second_divisor as int % numerator_divisor as int,
                second_divisor as int % numerator_divisor as int == 0,
                final_divisor as int == second_divisor as int / numerator_divisor as int;
        assert(final_divisor as int == 1);
        let reduced_product = reduced_capacity as int
            * reduced_duration as int
            * reduced_numerator as int;
        assert(reduced_product * divisor as int
            == capacity as int * duration as int * numerator as int)
            by (nonlinear_arith)
            requires capacity as int == capacity_divisor as int * reduced_capacity as int,
                divisor as int == capacity_divisor as int * reduced_divisor as int,
                duration as int == duration_divisor as int * reduced_duration as int,
                duration as int == duration_seconds as int,
                reduced_divisor as int
                    == duration_divisor as int * second_divisor as int,
                numerator as int == numerator_divisor as int * reduced_numerator as int,
                second_divisor as int
                    == numerator_divisor as int * final_divisor as int,
                final_divisor as int == 1,
                reduced_product == reduced_capacity as int
                    * reduced_duration as int * reduced_numerator as int;
        assert(0 <= 0 < divisor as int);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            capacity as int * duration_seconds as int * numerator as int,
            divisor as int,
            reduced_product,
            0,
        );
        assert(reduced_product
            == capacity as int * duration_seconds as int * numerator as int / divisor as int);
        match first_product {
            Some(product) => {
                assert(product as int == reduced_capacity as int * reduced_duration as int);
                assert(product >= 0);
                assert(product as int * reduced_numerator as int >= i128::MIN as int)
                    by (nonlinear_arith)
                    requires product >= 0,
                        reduced_numerator > 0;
                match final_product {
                    Some(quantity) => {
                        assert(quantity as int
                            == product as int * reduced_numerator as int);
                        assert(quantity as int == reduced_product) by (nonlinear_arith)
                            requires product as int
                                    == reduced_capacity as int * reduced_duration as int,
                                quantity as int
                                    == product as int * reduced_numerator as int,
                                reduced_product == reduced_capacity as int
                                    * reduced_duration as int * reduced_numerator as int;
                        assert(quantity >= 0) by (nonlinear_arith)
                            requires quantity as int == reduced_product,
                                reduced_product >= 0;
                        assert(quantity <= i128::MAX);
                        assert(capacity_quantity_spec(
                            original_capacity,
                            duration_seconds,
                            numerator,
                            denominator,
                        ) == Ok::<i128, ConversionError>(quantity));
                        assert(result == Ok::<i128, ConversionError>(quantity));
                        assert(result == capacity_quantity_spec(
                            original_capacity,
                            duration_seconds,
                            numerator,
                            denominator,
                        ));
                    }
                    None => {
                        assert(product as int * reduced_numerator as int
                            > i128::MAX as int) by (nonlinear_arith)
                            requires final_product == None::<i128>,
                                final_product == product.checked_mul(reduced_numerator),
                                product >= 0,
                                reduced_numerator > 0;
                        assert(reduced_product > i128::MAX as int) by (nonlinear_arith)
                            requires product as int
                                    == reduced_capacity as int * reduced_duration as int,
                                reduced_product == reduced_capacity as int
                                    * reduced_duration as int * reduced_numerator as int,
                                product as int * reduced_numerator as int
                                    > i128::MAX as int;
                        assert(capacity_quantity_spec(
                            original_capacity,
                            duration_seconds,
                            numerator,
                            denominator,
                        ) == Err::<i128, ConversionError>(ConversionError::Overflow));
                        assert(result == Err::<i128, ConversionError>(ConversionError::Overflow));
                        assert(result == capacity_quantity_spec(
                            original_capacity,
                            duration_seconds,
                            numerator,
                            denominator,
                        ));
                    }
                }
            }
            None => {
                assert(first_product == reduced_capacity.checked_mul(reduced_duration));
                assert((reduced_capacity as int * reduced_duration as int) < i128::MIN as int
                    || (reduced_capacity as int * reduced_duration as int) > i128::MAX as int);
                assert(reduced_capacity as int * reduced_duration as int > i128::MAX as int)
                    by (nonlinear_arith)
                    requires reduced_capacity >= 0,
                        reduced_duration > 0,
                        (reduced_capacity as int * reduced_duration as int) < i128::MIN as int
                            || (reduced_capacity as int * reduced_duration as int) > i128::MAX as int;
                assert(final_product == None::<i128>);
                assert(reduced_capacity as int * reduced_duration as int
                    > i128::MAX as int);
                assert(reduced_product > i128::MAX as int) by (nonlinear_arith)
                    requires reduced_capacity as int * reduced_duration as int
                            > i128::MAX as int,
                        reduced_numerator > 0,
                        reduced_product == reduced_capacity as int
                            * reduced_duration as int * reduced_numerator as int;
                assert(capacity_quantity_spec(
                    original_capacity,
                    duration_seconds,
                    numerator,
                    denominator,
                ) == Err::<i128, ConversionError>(ConversionError::Overflow));
                assert(result == Err::<i128, ConversionError>(ConversionError::Overflow));
                assert(result == capacity_quantity_spec(
                    original_capacity,
                    duration_seconds,
                    numerator,
                    denominator,
                ));
            }
        }
    }
    result
}

#[cfg_attr(inventory_verus, verifier::when_used_as_spec(gcd_result_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128{left >= 0}, right: i128{right > 0}) -> Result<i128, ConversionError>))]
#[cfg_attr(inventory_verus, verus_spec(result => requires left >= 0, right > 0, ensures
    result is Ok,
    result->Ok_0 as int == gcd_spec(left as int, right as int),
    result->Ok_0 > 0
        && left as int % result->Ok_0 as int == 0
        && right as int % result->Ok_0 as int == 0,
))]
pub(super) fn greatest_common_divisor(left: i128, right: i128) -> Result<i128, ConversionError> {
    let mut candidate_left = left;
    let mut candidate_right = right;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant candidate_left >= 0,
            candidate_right >= 0,
            gcd_spec(candidate_left as int, candidate_right as int)
                == gcd_spec(left as int, right as int),
        decreases candidate_right,
    ))]
    while candidate_right != 0 {
        let previous_left = candidate_left;
        let previous_right = candidate_right;
        let remainder = match previous_left.checked_rem(previous_right) {
            Some(remainder) => remainder,
            None => return Err(ConversionError::Overflow),
        };
        #[cfg(inventory_verus)]
        proof! {
            vstd::arithmetic::div_mod::lemma_mod_bound(
                previous_left as int,
                previous_right as int,
            );
            if previous_left == 0 {
                vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
                    0int,
                    previous_right as int,
                );
                vstd::arithmetic::div_mod::lemma_div_of0(previous_right as int);
                assert(remainder as int == previous_left as int % previous_right as int)
                    by (nonlinear_arith)
                    requires remainder as int == 0,
                        previous_left as int == 0,
                        0int == previous_right as int * (0int / previous_right as int)
                            + 0int % previous_right as int,
                        0int / previous_right as int == 0;
            } else {
                assert(remainder as int == previous_left as int % previous_right as int);
            }
            gcd_remainder_preserves(previous_left as int, previous_right as int);
        }
        candidate_left = previous_right;
        candidate_right = remainder;
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(gcd_spec, 1);
        assert(gcd_spec(candidate_left as int, candidate_right as int)
            == candidate_left as int);
        assert(candidate_left as int == gcd_spec(left as int, right as int));
        gcd_positive(left as int, right as int);
        gcd_divides_inputs(left as int, right as int);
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
            capacity_quantity(129_600_000, 1, u64::MAX, 3_600),
            Ok(184_467_440_737_095_516_150),
        );
        assert_eq!(
            capacity_quantity(1, 3_600, u64::MAX, u64::MAX),
            Ok(1),
        );
        assert_eq!(
            capacity_quantity(540_000_000_000_000, 1_229_782_938_247_303_441, 1, u64::MAX),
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
