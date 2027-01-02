#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(share: i128) -> bool{valid: valid == (share >= 0 && share <= 10_000)})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (share >= 0 && share <= 10_000)))]
pub(super) fn architecture_share_valid(share: i128) -> bool {
    if share < 0 {
        return false;
    }
    share <= 10_000
}

#[cfg_attr(
    flux,
    flux::sig(fn(name_is_test: bool, invocations_90d: i128, references_complete: bool, production_reference: bool, event_mapping: bool) -> bool{eligible: eligible == (name_is_test && invocations_90d == 0 && references_complete && !production_reference && !event_mapping)})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (name_is_test && invocations_90d == 0 && references_complete && !production_reference && !event_mapping)))]
pub(super) fn alias_evidence_qualifies(
    name_is_test: bool,
    invocations_90d: i128,
    references_complete: bool,
    production_reference: bool,
    event_mapping: bool,
) -> bool {
    name_is_test
        && invocations_90d == 0
        && references_complete
        && !production_reference
        && !event_mapping
}

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};

#[cfg(inventory_verus)]
verus! {
    pub open spec fn checked_i128(value: int) -> Option<i128> {
        if value < i128::MIN as int || value > i128::MAX as int {
            None
        } else {
            Some(value as i128)
        }
    }

    pub open spec fn truncated_micros_spec(raw: int) -> int {
        if raw >= 0int {
            raw / 100_000_000int
        } else {
            0int - ((0int - (raw + 1int)) / 100_000_000int)
                - (if (0int - (raw + 1int)) % 100_000_000int == 99_999_999int { 1int } else { 0int })
        }
    }

    pub open spec fn discount_qualified_spec(x86: i128, arm: i128) -> bool {
        if x86 <= 0 || arm < 0 || arm > x86 {
            false
        } else if x86 % 10 == 0 {
            arm <= x86 - x86 / 10
        } else {
            arm < x86 - x86 / 10
        }
    }
}

#[cfg_attr(
    flux,
    flux::sig(fn(x86: i128, arm: i128) -> bool{eligible: eligible == (if x86 <= 0 || arm < 0 || arm > x86 { false } else if x86 % 10 == 0 { arm <= x86 - x86 / 10 } else { arm <= x86 - x86 / 10 - 1 })})
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == discount_qualified_spec(x86, arm)))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "the guarded arithmetic mirrors the Flux and Verus specifications"
)]
pub(super) fn discount_qualified(x86: i128, arm: i128) -> bool {
    let result = if x86 <= 0 || arm < 0 || arm > x86 {
        false
    } else if x86 % 10 == 0 {
        arm <= x86 - x86 / 10
    } else {
        arm < x86 - x86 / 10
    };
    #[cfg(inventory_verus)]
    proof! { assert(result == discount_qualified_spec(x86, arm)); }
    result
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NotAssessedReason {
    InvalidQuantity,
    MissingCompatibility,
    MissingAliasEvidence,
    InvalidRate,
    InvalidBinding,
    MissingDuration,
    MissingRequests,
    MissingArchShare,
    MissingRate,
    ArithmeticOverflow,
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == checked_i128(left as int * right as int)))]
pub(super) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == checked_i128(left as int - right as int)))]
pub(super) fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}
#[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 100_000_000 } else { 0 - ((0 - (raw + 1)) / 100_000_000) - if ((0 - (raw + 1)) % 100_000_000 == 99_999_999) { 1 } else { 0 } }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == truncated_micros_spec(raw as int)))]
#[allow(
    clippy::arithmetic_side_effects,
    reason = "the bounded arithmetic mirrors the Flux and Verus specifications"
)]
pub(super) fn truncated_micros(raw: i128) -> i128 {
    if raw < 0 {
        let magnitude_minus_one = 0 - (raw + 1);
        let quotient = magnitude_minus_one / 100_000_000;
        let round_up = if magnitude_minus_one % 100_000_000 == 99_999_999 {
            1
        } else {
            0
        };
        0 - quotient - round_up
    } else {
        raw / 100_000_000
    }
}
