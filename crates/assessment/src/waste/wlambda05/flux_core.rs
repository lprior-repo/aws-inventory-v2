#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(share: i128) -> bool{valid: valid == (share >= 0 && share <= 10_000)})
)]
pub(super) fn architecture_share_valid(share: i128) -> bool {
    share >= 0 && share <= 10_000
}

#[cfg_attr(
    flux,
    flux::sig(fn(age: i128, threshold: i128, retention: i128) -> bool{eligible: eligible == (age >= threshold && age >= retention)})
)]
pub(super) fn alias_retention_satisfied(age: i128, threshold: i128, retention: i128) -> bool {
    age >= threshold && age >= retention
}

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::prelude::{verus_spec, verus_verify};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidShare,
    InvalidAge,
    InvalidRate,
    InvalidPolicy,
    InvalidBinding,
    MissingDuration,
    MissingRequests,
    MissingArchShare,
    MissingRate,
    MissingAliasAge,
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
        has_duration: bool,
        has_requests: bool,
        has_share: bool,
        quantities_valid: bool,
        policy_valid: bool,
        is_expired: bool,
        has_alias_age: bool,
        alias_age: i128,
        alias_threshold: i128,
        retention_days: i128,
    ) -> Classification {
        if is_arch {
            if !is_x86 {
                Classification::NotEligible
            } else if !has_duration {
                Classification::NotAssessed(NotAssessedReason::MissingDuration)
            } else if !has_requests {
                Classification::NotAssessed(NotAssessedReason::MissingRequests)
            } else if !has_share {
                Classification::NotAssessed(NotAssessedReason::MissingArchShare)
            } else if !quantities_valid {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if !policy_valid {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else {
                Classification::NotAssessed(NotAssessedReason::MissingRate)
            }
        } else if !is_expired {
            Classification::NotEligible
        } else if !has_alias_age {
            Classification::NotAssessed(NotAssessedReason::MissingAliasAge)
        } else if alias_age < 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if !policy_valid {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if alias_age < alias_threshold || alias_age < retention_days {
            Classification::NotEligible
        } else {
            Classification::BelowThreshold { monthly_cost: 0 }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classification_case_spec(
        is_arch, is_x86, has_duration, has_requests, has_share, quantities_valid,
        policy_valid, is_expired, has_alias_age, alias_age, alias_threshold, retention_days,
    )
))]
pub(crate) fn classification_case(
    is_arch: bool,
    is_x86: bool,
    has_duration: bool,
    has_requests: bool,
    has_share: bool,
    quantities_valid: bool,
    policy_valid: bool,
    is_expired: bool,
    has_alias_age: bool,
    alias_age: i128,
    alias_threshold: i128,
    retention_days: i128,
) -> Classification {
    let result = if is_arch {
        if !is_x86 {
            Classification::NotEligible
        } else if !has_duration {
            Classification::NotAssessed(NotAssessedReason::MissingDuration)
        } else if !has_requests {
            Classification::NotAssessed(NotAssessedReason::MissingRequests)
        } else if !has_share {
            Classification::NotAssessed(NotAssessedReason::MissingArchShare)
        } else if !quantities_valid {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else if !policy_valid {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        }
    } else if !is_expired {
        Classification::NotEligible
    } else if !has_alias_age {
        Classification::NotAssessed(NotAssessedReason::MissingAliasAge)
    } else if alias_age < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if !policy_valid {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if alias_age < alias_threshold || alias_age < retention_days {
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
                has_duration,
                has_requests,
                has_share,
                quantities_valid,
                policy_valid,
                is_expired,
                has_alias_age,
                alias_age,
                alias_threshold,
                retention_days,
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
#[cfg_attr(flux, flux::sig(fn(raw: i128) -> i128[if raw >= 0 { raw / 10_000 } else { 0 - ((0 - (raw + 1)) / 10_000) - if ((0 - (raw + 1)) % 10_000 == 9_999) { 1 } else { 0 } }]))]
pub(super) fn truncated_micros(raw: i128) -> i128 {
    if raw < 0 {
        let magnitude_minus_one = 0 - (raw + 1);
        let quotient = magnitude_minus_one / 10_000;
        let round_up = if magnitude_minus_one % 10_000 == 9_999 {
            1
        } else {
            0
        };
        0 - quotient - round_up
    } else {
        raw / 10_000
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
