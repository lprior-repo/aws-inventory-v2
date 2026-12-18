#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RegionClass<'a> {
    #[cfg_attr(flux, flux::variant(RegionClass[1]))]
    Global,
    #[cfg_attr(flux, flux::variant((&str) -> RegionClass[2]))]
    Regional(&'a str),
    #[cfg_attr(flux, flux::variant(RegionClass[3]))]
    Unallocated,
    #[cfg_attr(flux, flux::variant(RegionClass[0]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum RegionEvidence<'a> {
    #[cfg_attr(flux, flux::variant(RegionEvidence[1]))]
    Global,
    #[cfg_attr(flux, flux::variant((&str) -> RegionEvidence[2]))]
    Regional(&'a str),
    #[cfg_attr(flux, flux::variant(RegionEvidence[0]))]
    UnknownRegion,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(region: RegionEvidence[@kind]) -> RegionClass[kind]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(class => ensures
        class == match region {
            RegionEvidence::UnknownRegion => RegionClass::Unknown,
            RegionEvidence::Global => RegionClass::Global,
            RegionEvidence::Regional(value) => RegionClass::Regional(value),
        },
    )
)]
pub(super) fn classify_region<'a>(region: RegionEvidence<'a>) -> RegionClass<'a> {
    match region {
        RegionEvidence::UnknownRegion => RegionClass::Unknown,
        RegionEvidence::Global => RegionClass::Global,
        RegionEvidence::Regional(value) => RegionClass::Regional(value),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(region: &str, is_global: bool, is_empty: bool, is_regional: bool) -> RegionClass[
    if is_global { 1 } else if is_empty { 0 }
    else if is_regional { 2 } else { 3 }
]))]
#[cfg_attr(
    inventory_verus,
    verus_spec(class =>
        requires
            is_global == (region@ == "global"@),
            is_empty == (region@.len() == 0),
        ensures
            class == if is_global {
                RegionClass::Global
        } else if is_empty {
            RegionClass::Unknown
        } else if is_regional {
            RegionClass::Regional(region)
        } else {
            RegionClass::Unallocated
        },
    )
)]
pub(super) fn classify_bill_region<'a>(
    region: &'a str,
    is_global: bool,
    is_empty: bool,
    is_regional: bool,
) -> RegionClass<'a> {
    if is_global {
        RegionClass::Global
    } else if is_empty {
        RegionClass::Unknown
    } else if is_regional {
        RegionClass::Regional(region)
    } else {
        RegionClass::Unallocated
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: i128, right: i128) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    result.is_some() ==> result->Some_0 as int == left as int + right as int,
))]
pub(super) fn checked_add(left: i128, right: i128) -> Option<i128> {
    left.checked_add(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(lines: usize, maximum: usize) -> bool[lines <= maximum]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (lines <= maximum),))]
pub(super) fn line_count_admitted(lines: usize, maximum: usize) -> bool {
    lines <= maximum
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(source_total: i128, bucket_total: i128, partition_total: i128) -> bool[source_total == bucket_total && source_total == partition_total]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (source_total == bucket_total && source_total == partition_total),
))]
pub(super) fn partition_reconciles(
    source_total: i128,
    bucket_total: i128,
    partition_total: i128,
) -> bool {
    source_total == bucket_total && source_total == partition_total
}
