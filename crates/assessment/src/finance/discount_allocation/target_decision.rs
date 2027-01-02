#[cfg(not(inventory_verus))]
use crate::finance::charge_category::ChargeCategory;
#[cfg(inventory_verus)]
use crate::finance::charge_category::decision::Category as ChargeCategory;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct LinkageIdentity<'a> {
    pub(super) payer_account: &'a str,
    pub(super) usage_account: Option<&'a str>,
    pub(super) region: &'a str,
    pub(super) service: &'a str,
    pub(super) usage: &'a str,
    pub(super) period: &'a str,
    pub(super) usage_start: &'a str,
    pub(super) usage_end: &'a str,
    pub(super) resource_id: Option<&'a str>,
}

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct LinkageIdentity<'a> {
        pub(super) payer_account: &'a str,
        pub(super) usage_account: Option<&'a str>,
        pub(super) region: &'a str,
        pub(super) service: &'a str,
        pub(super) usage: &'a str,
        pub(super) period: &'a str,
        pub(super) usage_start: &'a str,
        pub(super) usage_end: &'a str,
        pub(super) resource_id: Option<&'a str>,
    }

    pub(super) open spec fn linkage_matches_spec<'source, 'target>(
        source: LinkageIdentity<'source>,
        target: LinkageIdentity<'target>,
    ) -> bool {
        match (source.usage_account, target.usage_account, source.resource_id, target.resource_id) {
            (Some(source_account), Some(target_account), Some(source_id), Some(target_id)) => {
                source.payer_account@ == target.payer_account@
                    && source_account@ == target_account@
                    && source.region@ == target.region@
                    && source.service@ == target.service@
                    && source.usage@ == target.usage@
                    && source.period@ == target.period@
                    && source.usage_start@ == target.usage_start@
                    && source.usage_end@ == target.usage_end@
                    && source_id@ == target_id@
            }
            _ => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left@ == right@),
))]
fn same_linkage_text(left: &str, right: &str) -> bool {
    left == right
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == linkage_matches_spec(*source, *target),
))]
pub(super) fn linkage_matches<'source, 'target>(
    source: &LinkageIdentity<'source>,
    target: &LinkageIdentity<'target>,
) -> bool {
    if !same_linkage_text(source.payer_account, target.payer_account) {
        return false;
    }
    let (Some(source_account), Some(target_account)) = (source.usage_account, target.usage_account)
    else {
        return false;
    };
    if !same_linkage_text(source_account, target_account) {
        return false;
    }
    if !same_linkage_text(source.region, target.region) {
        return false;
    }
    if !same_linkage_text(source.service, target.service) {
        return false;
    }
    if !same_linkage_text(source.usage, target.usage) {
        return false;
    }
    if !same_linkage_text(source.period, target.period) {
        return false;
    }
    if !same_linkage_text(source.usage_start, target.usage_start) {
        return false;
    }
    if !same_linkage_text(source.usage_end, target.usage_end) {
        return false;
    }
    match (source.resource_id, target.resource_id) {
        (Some(source_id), Some(target_id)) => same_linkage_text(source_id, target_id),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::{LinkageIdentity, linkage_matches};

    #[test]
    fn linkage_requires_both_usage_accounts_and_exact_equality() {
        let source = LinkageIdentity {
            payer_account: "payer",
            usage_account: Some("usage"),
            region: "region",
            service: "service",
            usage: "usage-kind",
            period: "period",
            usage_start: "start",
            usage_end: "end",
            resource_id: Some("resource"),
        };
        let missing_source = LinkageIdentity {
            usage_account: None,
            ..source
        };
        let missing_target = LinkageIdentity {
            usage_account: None,
            ..source
        };
        let different_target = LinkageIdentity {
            usage_account: Some("other"),
            ..source
        };

        assert!(linkage_matches(&source, &source));
        assert!(!linkage_matches(&missing_source, &missing_target));
        assert!(!linkage_matches(&missing_source, &source));
        assert!(!linkage_matches(&source, &missing_target));
        assert!(!linkage_matches(&source, &different_target));
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct EligibleLinkedUsage {
    proof: (),
}

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(super) struct EligibleLinkedUsage {
        proof: (),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result.is_some() == (
    linkage_matches_spec(source, target)
        && target_category == ChargeCategory::Usage
        && target_amount > 0
        && usage_amount > 0
)))]
pub(super) fn qualify_linked_usage(
    source: LinkageIdentity<'_>,
    target: LinkageIdentity<'_>,
    target_category: ChargeCategory,
    target_amount: i128,
    usage_amount: i128,
) -> Option<EligibleLinkedUsage> {
    if !linkage_matches(&source, &target)
        || target_category != ChargeCategory::Usage
        || target_amount <= 0
        || usage_amount <= 0
    {
        return None;
    }
    Some(EligibleLinkedUsage { proof: () })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result == (eligible.is_some() && remaining_capacity > 0),))]
#[cfg_attr(flux, flux::sig(fn(eligible: Option<EligibleLinkedUsage>, remaining_capacity: i128) -> bool{eligible.is_some() && remaining_capacity > 0}))]
pub(super) const fn has_remaining_eligible_capacity(
    eligible: Option<EligibleLinkedUsage>,
    remaining_capacity: i128,
) -> bool {
    eligible.is_some() && remaining_capacity > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() as int == remaining as int - allocated as int,
))]
pub(super) const fn remaining_after_allocation(remaining: i128, allocated: i128) -> Option<i128> {
    remaining.checked_sub(allocated)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnallocatedReason {
    NoEligibleTarget,
    NoRemainingEligibleCapacity,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AllocationScope {
    ProvidedRowsOnly,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportCompleteness {
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct UnallocatedDecision {
    pub(super) source_row_number: usize,
    pub(super) amount: i128,
    pub(super) reason: UnallocatedReason,
    pub(super) scope: AllocationScope,
    pub(super) export_completeness: ExportCompleteness,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.source_row_number == source_row_number,
    result.amount == amount,
    result.reason == reason,
    result.scope == AllocationScope::ProvidedRowsOnly,
    result.export_completeness == ExportCompleteness::Unknown,
))]
pub(super) fn unallocated_decision(
    source_row_number: usize,
    amount: i128,
    reason: UnallocatedReason,
) -> UnallocatedDecision {
    UnallocatedDecision {
        source_row_number,
        amount,
        reason,
        scope: AllocationScope::ProvidedRowsOnly,
        export_completeness: ExportCompleteness::Unknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (!has_eligible_target || (batch && !has_remaining_capacity)),
    result.is_some() ==> result.unwrap().source_row_number == source_row_number,
    result.is_some() ==> result.unwrap().amount == amount,
    result.is_some() ==> result.unwrap().scope == AllocationScope::ProvidedRowsOnly,
    result.is_some() ==> result.unwrap().export_completeness == ExportCompleteness::Unknown,
    result.is_some() && !has_eligible_target
        ==> result.unwrap().reason == UnallocatedReason::NoEligibleTarget,
    result.is_some() && has_eligible_target
        ==> result.unwrap().reason == UnallocatedReason::NoRemainingEligibleCapacity,
))]
pub(super) fn classify_unallocated_target(
    source_row_number: usize,
    has_eligible_target: bool,
    has_remaining_capacity: bool,
    batch: bool,
    amount: i128,
) -> Option<UnallocatedDecision> {
    if !has_eligible_target {
        Some(unallocated_decision(
            source_row_number,
            amount,
            UnallocatedReason::NoEligibleTarget,
        ))
    } else if batch && !has_remaining_capacity {
        Some(unallocated_decision(
            source_row_number,
            amount,
            UnallocatedReason::NoRemainingEligibleCapacity,
        ))
    } else {
        None
    }
}

#[cfg_attr(flux, flux::sig(fn(capacity: i128{v: 0 < v}) -> i128[0 - capacity]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == 0int - capacity as int,
))]
fn checked_negative_capacity(capacity: i128) -> i128 {
    0i128.checked_sub(capacity).unwrap_or_default()
}

#[cfg_attr(flux, flux::sig(fn(remaining: i128, capacity: i128, eligible: Option<EligibleLinkedUsage>) -> i128[
    if eligible.is_some() && capacity > 0 {
        if remaining < 0 {
            if remaining >= 0 - capacity { remaining } else { 0 - capacity }
        } else if remaining < capacity { remaining } else { capacity }
    } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == if eligible.is_some() && capacity > 0 {
        if remaining < 0 {
            if remaining >= 0int - capacity as int { remaining as int } else { 0int - capacity as int }
        } else if remaining < capacity { remaining as int } else { capacity as int }
    } else { 0int },
    (!eligible.is_some() || capacity <= 0) ==> result == 0,
    eligible.is_some() && capacity > 0 && remaining < 0 && remaining >= -capacity
        ==> result == remaining,
    eligible.is_some() && capacity > 0 && remaining < 0 && remaining < -capacity
        ==> result == -capacity,
    eligible.is_some() && capacity > 0 && remaining >= 0 && remaining < capacity
        ==> result == remaining,
    eligible.is_some() && capacity > 0 && remaining >= capacity
        ==> result == capacity,
    eligible.is_some() && capacity > 0 && remaining < 0
        ==> -capacity <= result < 0,
    eligible.is_some() && capacity > 0 && remaining > 0
        ==> 0 < result <= capacity,
    (!eligible.is_some() || capacity <= 0) ==> result == 0,
    eligible.is_some() && capacity > 0 && remaining < 0
        ==> remaining <= result && result >= -capacity,
    eligible.is_some() && capacity > 0 && remaining >= 0
        ==> 0 <= result && result <= capacity && (result <= remaining || remaining >= capacity),
))]
pub fn allocate_for_target(
    remaining: i128,
    capacity: i128,
    eligible: Option<EligibleLinkedUsage>,
) -> i128 {
    if eligible.is_none() || capacity <= 0 {
        return 0;
    }
    if remaining < 0 {
        let lower_bound = checked_negative_capacity(capacity);
        if remaining < lower_bound {
            lower_bound
        } else {
            remaining
        }
    } else if remaining < capacity {
        remaining
    } else {
        capacity
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::{ChargeCategory, LinkageIdentity, allocate_for_target, qualify_linked_usage};

    #[kani::proof]
    fn signed_remainder_and_target_bounds_hold_for_all_inputs() {
        let remaining: i128 = kani::any();
        let capacity: i128 = kani::any();
        let source = LinkageIdentity {
            payer_account: "payer",
            usage_account: Some("usage-account"),
            region: "region",
            service: "service",
            usage: "usage",
            period: "period",
            usage_start: "start",
            usage_end: "end",
            resource_id: Some("resource"),
        };
        let linked: bool = kani::any();
        let qualifying_amount: bool = kani::any();
        let target = LinkageIdentity {
            resource_id: Some(if linked { "resource" } else { "other-resource" }),
            ..source
        };
        let eligible = qualify_linked_usage(
            source,
            target,
            ChargeCategory::Usage,
            if qualifying_amount { 1 } else { 0 },
            1,
        );
        assert_eq!(eligible.is_some(), linked && qualifying_amount);
        let allocated = allocate_for_target(remaining, capacity, eligible);
        let remainder = remaining.checked_sub(allocated);
        if eligible.is_some() && capacity > 0 {
            assert!(remainder.is_some());
            let remainder_value = match remainder {
                Some(value) => value,
                None => 0,
            };
            if remaining < 0 {
                assert!(allocated <= 0);
                assert!(allocated >= remaining);
                assert!(allocated >= -capacity);
                assert!(remainder_value <= 0);
                if remaining <= -capacity {
                    assert_eq!(allocated, -capacity);
                    assert_eq!(remainder, remaining.checked_add(capacity));
                } else {
                    assert_eq!(allocated, remaining);
                    assert_eq!(remainder, Some(0));
                }
            } else {
                assert!(allocated >= 0);
                assert!(allocated <= remaining || remaining >= capacity);
                assert!(allocated <= capacity);
                assert!(remainder_value >= 0);
                if remaining < capacity {
                    assert_eq!(allocated, remaining);
                    assert_eq!(remainder, Some(0));
                } else {
                    assert_eq!(allocated, capacity);
                    assert_eq!(remainder, remaining.checked_sub(capacity));
                }
            }
        } else {
            assert_eq!(allocated, 0);
            assert_eq!(remainder, Some(remaining));
        }
        kani::cover!(eligible.is_some() && remaining == -10 && capacity == 6);
        kani::cover!(eligible.is_some() && remaining == -7 && capacity == 6);
        kani::cover!(eligible.is_some() && remaining == -6 && capacity == 6);
        kani::cover!(eligible.is_some() && remaining == -5 && capacity == 6);
        kani::cover!(eligible.is_some() && remaining == 5 && capacity == 6);
        kani::cover!(eligible.is_some() && remaining == 6 && capacity == 6);
        kani::cover!(eligible.is_some() && remaining == 7 && capacity == 6);
        kani::cover!(eligible.is_some() && remaining == i128::MIN && capacity == i128::MAX);
        kani::cover!(eligible.is_some() && remaining == i128::MAX && capacity == i128::MAX);
        kani::cover!(eligible.is_some() && remaining == i128::MIN && capacity == i128::MIN);
        kani::cover!(eligible.is_some() && remaining == i128::MAX && capacity == i128::MIN);
        kani::cover!(eligible.is_some() && remaining == -1 && capacity == -1);
        kani::cover!(eligible.is_some() && remaining == -1 && capacity == 1);
        kani::cover!(eligible.is_some() && remaining == 1 && capacity == 1);
        kani::cover!(eligible.is_some() && remaining == 0 && capacity == 1);
        kani::cover!(eligible.is_some() && remaining == -1 && capacity == 0);
        kani::cover!(eligible.is_some() && remaining == i128::MIN && capacity == 0);
        kani::cover!(eligible.is_some() && remaining == i128::MAX && capacity == 0);
        kani::cover!(!linked && qualifying_amount && remaining == -10 && capacity == 6);
        kani::cover!(linked && !qualifying_amount && remaining == -10 && capacity == 6);
    }
}
