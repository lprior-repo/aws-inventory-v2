#[path = "/home/lewis/src/isoloated/ship.Tde3c6v7/land-aib141850/crates/assessment/src/finance/region_allocation/decision.rs"]
mod region_allocation_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn region_fold_accumulation_is_a_checked_production_step(left: i128, right: i128)
        -> (result: Option<i128>)
        ensures
            result.is_some() ==
                (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
            result.is_some() ==>
                result->Some_0 as int == left as int + right as int,
    {
        region_allocation_decision::checked_add(left, right)
    }

    fn caller_identity_classification_preserves_all_variants<'a>(
        region: region_allocation_decision::RegionEvidence<'a>,
    ) -> (class: region_allocation_decision::RegionClass<'a>)
        ensures
            class == match region {
                region_allocation_decision::RegionEvidence::UnknownRegion =>
                    region_allocation_decision::RegionClass::Unknown,
                region_allocation_decision::RegionEvidence::Global =>
                    region_allocation_decision::RegionClass::Global,
                region_allocation_decision::RegionEvidence::Regional(value) =>
                    region_allocation_decision::RegionClass::Regional(value),
                region_allocation_decision::RegionEvidence::Unallocated(_) =>
                    region_allocation_decision::RegionClass::Unallocated,
            },
    {
        region_allocation_decision::classify_region(region)
    }


    fn bill_region_classification_mapping_matches_supplied_facts(
        region: &str,
        is_global: bool,
        is_empty: bool,
        is_valid_region: bool,
    ) -> (class: region_allocation_decision::RegionClass<'_>)
        ensures
            class == if is_global {
                region_allocation_decision::RegionClass::Global
            } else if is_empty {
                region_allocation_decision::RegionClass::Unknown
            } else if is_valid_region {
                region_allocation_decision::RegionClass::Regional(region)
            } else {
                region_allocation_decision::RegionClass::Unallocated
            },
    {
        region_allocation_decision::classify_bill_region_mapping(
            region,
            is_global,
            is_empty,
            is_valid_region,
        )
    }





    fn allocation_line_count_respects_fixed_bound(lines: usize, maximum: usize)
        -> (admitted: bool)
        ensures admitted == (lines <= maximum),
    {
        region_allocation_decision::line_count_admitted(lines, maximum)
    }
}
