#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(share: i128) -> bool{valid: valid == (share >= 0 && share <= 10_000)})
)]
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
#[allow(clippy::arithmetic_side_effects)]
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}
#[cfg(inventory_verus)]
verus! {
    pub open spec fn classification_case_spec(
        is_arch: bool,
        is_x86: bool,
        has_compatibility: bool,
        is_compatible: bool,
        has_duration: bool,
        has_requests: bool,
        has_share: bool,
        quantities_valid: bool,
        has_alias_evidence: bool,
        alias_references_complete: bool,
        alias_invocations_valid: bool,
        is_alias_candidate: bool,
    ) -> Classification {
        if is_arch {
            if !is_x86 {
                Classification::NotEligible
            } else if !has_compatibility {
                Classification::NotAssessed(NotAssessedReason::MissingCompatibility)
            } else if !is_compatible {
                Classification::NotEligible
            } else if !has_duration {
                Classification::NotAssessed(NotAssessedReason::MissingDuration)
            } else if !has_requests {
                Classification::NotAssessed(NotAssessedReason::MissingRequests)
            } else if !has_share {
                Classification::NotAssessed(NotAssessedReason::MissingArchShare)
            } else if !quantities_valid {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else {
                Classification::NotAssessed(NotAssessedReason::MissingRate)
            }
        } else if !has_alias_evidence || !alias_references_complete {
            Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence)
        } else if !alias_invocations_valid {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if !is_alias_candidate {
            Classification::NotEligible
        } else {
            Classification::BelowThreshold { monthly_cost: 0 }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classification_case_spec(
        is_arch, is_x86, has_compatibility, is_compatible, has_duration, has_requests, has_share, quantities_valid,
        has_alias_evidence, alias_references_complete, alias_invocations_valid,
        is_alias_candidate,
    )
))]
#[cfg(inventory_verus)]
pub(crate) fn classification_case(
    is_arch: bool,
    is_x86: bool,
    has_compatibility: bool,
    is_compatible: bool,
    has_duration: bool,
    has_requests: bool,
    has_share: bool,
    quantities_valid: bool,
    has_alias_evidence: bool,
    alias_references_complete: bool,
    alias_invocations_valid: bool,
    is_alias_candidate: bool,
) -> Classification {
    let result = if is_arch {
        if !is_x86 {
            Classification::NotEligible
        } else if !has_compatibility {
            Classification::NotAssessed(NotAssessedReason::MissingCompatibility)
        } else if !is_compatible {
            Classification::NotEligible
        } else if !has_duration {
            Classification::NotAssessed(NotAssessedReason::MissingDuration)
        } else if !has_requests {
            Classification::NotAssessed(NotAssessedReason::MissingRequests)
        } else if !has_share {
            Classification::NotAssessed(NotAssessedReason::MissingArchShare)
        } else if !quantities_valid {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        }
    } else if !has_alias_evidence || !alias_references_complete {
        Classification::NotAssessed(NotAssessedReason::MissingAliasEvidence)
    } else if !alias_invocations_valid {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !is_alias_candidate {
        Classification::NotEligible
    } else {
        Classification::BelowThreshold { monthly_cost: 0 }
    };
    #[cfg(inventory_verus)]
    {
        proof! {
            reveal(classification_case_spec);
            assert(result == classification_case_spec(
                is_arch,
                is_x86,
                has_compatibility,
                is_compatible,
                has_duration,
                has_requests,
                has_share,
                quantities_valid,
                has_alias_evidence,
                alias_references_complete,
                alias_invocations_valid,
                is_alias_candidate,
            ));
        }
    }
    result
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub(super) fn checked_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub(super) fn checked_difference(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}
#[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 100_000_000 } else { 0 - ((0 - (raw + 1)) / 100_000_000) - if ((0 - (raw + 1)) % 100_000_000 == 99_999_999) { 1 } else { 0 } }]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == truncated_micros_spec(raw as int)))]
#[allow(clippy::arithmetic_side_effects)]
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

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub(super) fn architecture_delta_micros(
    duration: i128,
    share: i128,
    x86: i128,
    arm: i128,
) -> Option<i128> {
    let partial = checked_product(duration, share)?;
    let spread = checked_difference(x86, arm)?;
    let raw = checked_product(partial, spread)?;
    Some(truncated_micros(raw))
}

#[allow(clippy::arithmetic_side_effects)]
pub(super) fn arch_classification(
    duration: i128,
    share: i128,
    x86: i128,
    arm: i128,
) -> Classification {
    if !discount_qualified(x86, arm) {
        return Classification::NotEligible;
    }
    match architecture_delta_micros(duration, share, x86, arm) {
        Some(delta) if delta > 0 => Classification::Priced {
            monthly_savings: delta,
        },
        Some(delta) => Classification::BelowThreshold {
            monthly_cost: delta,
        },
        None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
    }
}
