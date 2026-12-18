use crate::finance::cur2_adapter::Cur2Line;

pub use super::target_decision::{AllocationScope, ExportCompleteness, UnallocatedReason};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn linked_cur_rows_spec(
        source: &Cur2Line<'_>,
        target: &Cur2Line<'_>,
    ) -> bool {
        source.normalized().payer_account() == target.normalized().payer_account()
            && source.normalized().usage_account().is_some()
            && target.normalized().usage_account().is_some()
            && source.normalized().usage_account() == target.normalized().usage_account()
            && source.normalized().region() == target.normalized().region()
            && source.normalized().service() == target.normalized().service()
            && source.normalized().usage() == target.normalized().usage()
            && source.normalized().period() == target.normalized().period()
            && source.usage_interval().start() == target.usage_interval().start()
            && source.usage_interval().end() == target.usage_interval().end()
            && source.resource_id().is_some()
            && source.resource_id() == target.resource_id()
    }

    pub(super) closed spec fn allocated_total(
        allocations: Seq<super::AllocatedChargeGroup>,
        count: int,
    ) -> int
        recommends 0 <= count <= allocations.len(),
        decreases count,
    {
        if count == 0 {
            0
        } else {
            allocated_total(allocations, count - 1)
                + allocations[count - 1].amount().scaled_units() as int
        }
    }

    pub(super) closed spec fn eligible_linked_usage_spec(
        source: &Cur2Line<'_>,
        target: &Cur2Line<'_>,
    ) -> bool {
        crate::finance::charge_category::decision::classify(
            target.line_item_type(),
            target.reservation_arn().is_some(),
        ) == crate::finance::charge_category::ChargeCategory::Usage
            && linked_cur_rows_spec(source, target)
            && target.amount().scaled_units() > 0
            && target.usage_amount().scaled_units() > 0
    }

    pub(super) closed spec fn has_linked_usage_before(
        source: &Cur2Line<'_>,
        rows: Seq<Cur2Line<'_>>,
        count: int,
    ) -> bool
        recommends 0 <= count <= rows.len(),
    {
        exists|j: int| 0 <= j < count
            && eligible_linked_usage_spec(source, &rows[j])
    }

    pub(super) closed spec fn has_linked_usage(
        source: &Cur2Line<'_>,
        rows: Seq<Cur2Line<'_>>,
    ) -> bool {
        has_linked_usage_before(source, rows, rows.len() as int)
    }

    pub(super) closed spec fn allocation_total_with_remainder(
        allocations: Seq<super::AllocatedChargeGroup>,
        remainder: int,
    ) -> int {
        allocated_total(allocations, allocations.len()) + remainder
    }

    pub(super) closed spec fn allocations_linked(
        source: &Cur2Line<'_>,
        rows: Seq<Cur2Line<'_>>,
        count: int,
        allocations: Seq<super::AllocatedChargeGroup>,
    ) -> bool
        recommends 0 <= count <= rows.len(),
    {
        forall|i: int| 0 <= i < allocations.len() ==> exists|j: int|
            0 <= j < count
                && rows[j].row_number() == allocations[i].row_number()
                && eligible_linked_usage_spec(source, &rows[j])
                && allocations[i].amount().currency() == source.amount().currency()
                && if source.amount().scaled_units() < 0 {
                    -(rows[j].amount().scaled_units() as int)
                        <= allocations[i].amount().scaled_units() as int <= 0
                } else {
                    0 <= allocations[i].amount().scaled_units() as int
                        <= rows[j].amount().scaled_units() as int
                }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result.is_some() == eligible_linked_usage_spec(source, target)))]
#[cfg_attr(flux, flux::sig(fn(source: &Cur2Line, target: &Cur2Line) -> Option<super::target_decision::EligibleLinkedUsage[proof: bool]>[if eligible_linked_usage_spec(source, target) { Some(super::target_decision::EligibleLinkedUsage { proof: true }) } else { None }]))]
pub(super) fn eligible_linked_usage(
    source: &Cur2Line<'_>,
    target: &Cur2Line<'_>,
) -> Option<super::target_decision::EligibleLinkedUsage> {
    let source_interval = source.usage_interval();
    let target_interval = target.usage_interval();
    let source_norm = source.normalized();
    let target_norm = target.normalized();
    let source_identity = super::target_decision::LinkageIdentity {
        payer_account: source_norm.payer_account(),
        usage_account: source_norm.usage_account(),
        region: source_norm.region(),
        service: source_norm.service(),
        usage: source_norm.usage(),
        period: source_norm.period(),
        usage_start: source_interval.start(),
        usage_end: source_interval.end(),
        resource_id: source_norm.resource_id(),
    };
    let target_identity = super::target_decision::LinkageIdentity {
        payer_account: target_norm.payer_account(),
        usage_account: target_norm.usage_account(),
        region: target_norm.region(),
        service: target_norm.service(),
        usage: target_norm.usage(),
        period: target_norm.period(),
        usage_start: target_interval.start(),
        usage_end: target_interval.end(),
        resource_id: target_norm.resource_id(),
    };
    let target_category = crate::finance::charge_category::classify_cur_line(target).category();
    super::target_decision::qualify_linked_usage(
        source_identity,
        target_identity,
        target_category,
        target_norm.amount().scaled_units(),
        target.usage_amount().scaled_units(),
    )
}


#[cfg(kani)]
mod kani_proofs {
    use super::target_decision::allocate_for_target;

    #[kani::proof]
    fn signed_remainder_and_target_bounds_hold_for_all_inputs() {
        let remaining: i128 = kani::any();
        let capacity: i128 = kani::any();
        let linked: bool = kani::any();
        let eligible: bool = kani::any();
        let allocated = allocate_for_target(remaining, capacity, linked, eligible);
        let remainder = remaining.checked_sub(allocated);
        if linked && eligible && capacity > 0 {
            assert!(remainder.is_some());
            if remaining < 0 {
                assert!(allocated <= 0);
                assert!(allocated >= remaining);
                assert!(allocated >= -capacity);
                assert!(remainder.unwrap_or(0) <= 0);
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
                assert!(remainder.unwrap_or(0) >= 0);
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
        kani::cover!(linked && eligible && remaining == -10 && capacity == 6);
        kani::cover!(linked && eligible && remaining == -7 && capacity == 6);
        kani::cover!(linked && eligible && remaining == -6 && capacity == 6);
        kani::cover!(linked && eligible && remaining == -5 && capacity == 6);
        kani::cover!(linked && eligible && remaining == 5 && capacity == 6);
        kani::cover!(linked && eligible && remaining == 6 && capacity == 6);
        kani::cover!(linked && eligible && remaining == 7 && capacity == 6);
        kani::cover!(linked && eligible && remaining == i128::MIN && capacity == i128::MAX);
        kani::cover!(linked && eligible && remaining == i128::MAX && capacity == i128::MAX);
        kani::cover!(linked && eligible && remaining == i128::MIN && capacity == i128::MIN);
        kani::cover!(linked && eligible && remaining == i128::MAX && capacity == i128::MIN);
        kani::cover!(linked && eligible && remaining == -1 && capacity == -1);
        kani::cover!(linked && eligible && remaining == -1 && capacity == 1);
        kani::cover!(linked && eligible && remaining == 1 && capacity == 1);
        kani::cover!(linked && eligible && remaining == 0 && capacity == 1);
        kani::cover!(linked && eligible && remaining == -1 && capacity == 0);
        kani::cover!(linked && eligible && remaining == i128::MIN && capacity == 0);
        kani::cover!(linked && eligible && remaining == i128::MAX && capacity == 0);
        kani::cover!(!linked && eligible && remaining == -10 && capacity == 6);
        kani::cover!(linked && !eligible && remaining == -10 && capacity == 6);
    }
}
