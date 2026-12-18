#[path = "crates/assessment/src/prices/p05/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
use vstd::prelude::{verus, verus_spec, verus_verify, *};

#[cfg(inventory_verus)]
verus! {
    fn excess_for_nonnegative_inputs(provisioned: i128, included: i128) -> (result: Option<i128>)
        requires 0 <= provisioned, 0 <= included,
        ensures match result {
            Some(excess) => excess as int ==
                (if provisioned > included {
                    provisioned as int - included as int
                } else {
                    0
                }),
            None => false,
        },
    {
        decision::excess_units(provisioned, included)
    }

    fn rejects_negative_provisioned(included: i128) -> (result: Option<i128>)
        requires 0 <= included,
        ensures result.is_none(),
    {
        decision::excess_units(-1i128, included)
    }

    fn rejects_negative_inclusion(provisioned: i128) -> (result: Option<i128>)
        requires 0 <= provisioned,
        ensures result.is_none(),
    {
        decision::excess_units(provisioned, -1i128)
    }

    fn missing_capacity_blocks_publication(quantities_valid: bool) -> (result: bool)
        ensures !result,
    {
        decision::can_publish_storage_price(false, quantities_valid)
    }

    fn valid_inputs_may_publish() -> (result: bool)
        ensures result,
    {
        decision::can_publish_storage_price(true, true)
    }

    fn invalid_units_block_publication() -> (result: bool)
        ensures !result,
    {
        decision::can_publish_storage_price(true, false)
    }

    fn maximum_excess_remains_representable(zero: i128) -> (result: Option<i128>)
        requires zero == 0i128,
        ensures match result {
            Some(excess) => excess == i128::MAX,
            None => false,
        },
    {
        decision::excess_units(i128::MAX, zero)
    }

    fn maximum_inclusion_minus_one_is_one_excess(included: i128) -> (result: Option<i128>)
        requires included == i128::MAX - 1i128,
        ensures match result {
            Some(excess) => excess == 1,
            None => false,
        },
    {
        decision::excess_units(i128::MAX, included)
    }

    fn maximum_provisioned_below_maximum_inclusion_is_zero(provisioned: i128) -> (result: Option<i128>)
        requires provisioned == i128::MAX - 1i128,
        ensures match result {
            Some(excess) => excess == 0,
            None => false,
        },
    {
        decision::excess_units(provisioned, i128::MAX)
    }

    fn exact_inclusion_has_no_charge(included: i128) -> (result: Option<i128>)
        requires 0 <= included,
        ensures match result {
            Some(excess) => excess == 0,
            None => false,
        },
    {
        decision::excess_units(included, included)
    }

    fn exact_iops_and_one_extra_throughput_remain_separate(
        included_iops: i128,
        included_throughput: i128,
        provisioned_throughput: i128,
    ) -> (result: (Option<i128>, Option<i128>))
        requires 0 <= included_iops, 0 <= included_throughput,
                 included_throughput < i128::MAX,
                 provisioned_throughput == included_throughput + 1i128,
        ensures match (result.0, result.1) {
            (Some(iops), Some(throughput)) => iops == 0 && throughput == 1,
            _ => false,
        },
    {
        (
            decision::excess_units(included_iops, included_iops),
            decision::excess_units(provisioned_throughput, included_throughput),
        )
    }
}
