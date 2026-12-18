use crate::finance::cur2_adapter::Cur2Line;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn usage_kind(kind: &str) -> bool {
        kind@ == "Usage"@ || kind@ == "DiscountedUsage"@
            || kind@ == "SavingsPlanCoveredUsage"@
    }

    pub(super) closed spec fn linked_cur_rows_spec(
        source: &Cur2Line<'_>,
        target: &Cur2Line<'_>,
    ) -> bool {
        source.normalized().payer_account() == target.normalized().payer_account()
            && source.normalized().usage_account() == target.normalized().usage_account()
            && source.normalized().region() == target.normalized().region()
            && source.normalized().service() == target.normalized().service()
            && source.normalized().usage() == target.normalized().usage()
            && source.normalized().period() == target.normalized().period()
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

    pub(super) closed spec fn has_linked_usage_before(
        source: &Cur2Line<'_>,
        rows: Seq<Cur2Line<'_>>,
        count: int,
    ) -> bool
        recommends 0 <= count <= rows.len(),
    {
        exists|j: int| 0 <= j < count
            && usage_kind(rows[j].line_item_type())
            && linked_cur_rows_spec(source, &rows[j])
            && rows[j].amount().scaled_units() > 0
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
                && usage_kind(rows[j].line_item_type())
                && linked_cur_rows_spec(source, &rows[j])
                && rows[j].amount().scaled_units() > 0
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == has_eligible_target,
    result.is_err() ==> result.unwrap_err() == remainder,
))]
#[cfg_attr(flux, flux::sig(fn(bool[@eligible], i128[@remainder]) -> Result<(), i128[remainder]>[eligible]))]
pub(super) fn require_eligible_target(
    has_eligible_target: bool,
    remainder: i128,
) -> Result<(), i128> {
    if has_eligible_target {
        Ok(())
    } else {
        Err(remainder)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == linked_cur_rows_spec(source, target),
))]
pub(super) fn linked_cur_rows(source: &Cur2Line<'_>, target: &Cur2Line<'_>) -> bool {
    let source = source.normalized();
    let target = target.normalized();
    source.payer_account() == target.payer_account()
        && source.usage_account() == target.usage_account()
        && source.region() == target.region()
        && source.service() == target.service()
        && source.usage() == target.usage()
        && source.period() == target.period()
        && source.resource_id().is_some()
        && source.resource_id() == target.resource_id()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(remaining: i128, capacity: i128, linked: bool, eligible: bool) -> i128[
    if linked && eligible && capacity > 0 {
        if remaining < 0 {
            if remaining >= -capacity { remaining } else { -capacity }
        } else if remaining < capacity { remaining } else { capacity }
    } else { 0 }
]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result as int == if linked && eligible && capacity > 0 {
        if remaining < 0 {
            if remaining >= -capacity { remaining as int } else { -capacity }
        } else if remaining < capacity { remaining as int } else { capacity as int }
    } else { 0int },
    (!linked || !eligible || capacity <= 0) ==> result == 0,
    linked && eligible && capacity > 0 && remaining < 0 && remaining >= -capacity
        ==> result == remaining,
    linked && eligible && capacity > 0 && remaining < 0 && remaining < -capacity
        ==> result == -capacity,
    linked && eligible && capacity > 0 && remaining >= 0 && remaining < capacity
        ==> result == remaining,
    linked && eligible && capacity > 0 && remaining >= capacity
        ==> result == capacity,
    linked && eligible && capacity > 0 && remaining < 0
        ==> -capacity <= result < 0,
    linked && eligible && capacity > 0 && remaining > 0
        ==> 0 < result <= capacity,
    (!linked || !eligible || capacity <= 0) ==> result == 0,
    linked && eligible && capacity > 0 && remaining < 0
        ==> remaining <= result && result >= -capacity,
    linked && eligible && capacity > 0 && remaining >= 0
        ==> 0 <= result && result <= capacity && (result <= remaining || remaining >= capacity),
))]
pub(super) fn allocate_for_target(
    remaining: i128,
    capacity: i128,
    linked: bool,
    eligible: bool,
) -> i128 {
    if !linked || !eligible || capacity <= 0 {
        return 0;
    }
    if remaining < 0 {
        let Some(lower) = 0i128.checked_sub(capacity) else {
            return 0;
        };
        if remaining < lower { lower } else { remaining }
    } else if remaining < capacity {
        remaining
    } else {
        capacity
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::allocate_for_target;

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
