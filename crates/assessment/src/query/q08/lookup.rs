//! Shared first-match scan for the named-query resolver and run paths.
//!
//! [`define_find_position!`] generates the single early-return loop over
//! borrowed entries. Production q08 binds it to actual runtime records and
//! the real id projection; the single generic proof graph verifies that same
//! macro body, with concrete native tests binding the production projection.
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
macro_rules! lookup_scan_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        while $($condition)* { $($body)* }
    };
}

#[cfg(inventory_verus)]
macro_rules! lookup_scan_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        verus_exec_expr! {
            while $($condition)*
                invariant $($invariant)*
                decreases $($decreases)*
            { $($body)* }
        }
    };
}

/// Generates the shared position lookup over a borrowed entry slice.
///
/// * `$project` names an `fn(&Entry) -> u32` typed id projection. In verified
///   shells its `ensures` ties each result to the entry's spec-level id (for
///   example `result == spec_entry_id(entry)`).
/// * `$contract` names a spec fn `(Option<usize>, &[Entry], u32) -> bool`
///   stating the lookup's postcondition: `Some(position)` means the entry at
///   `position` projects to the wanted id and no earlier entry does; `None`
///   means no entry does.
/// * `$prefix` names a spec fn `(&[Entry], usize, u32) -> bool` stating that
///   no entry before the given index projects to the wanted id (the scan
///   invariant).
///
/// `$contract` and `$prefix` are only instantiated where `inventory_verus` is
/// enabled; production builds discard those tokens with the cfg.
macro_rules! define_find_position {
    ($fn_name:ident, $entry:ty, $project:ident, $contract:ident, $prefix:ident) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(result => ensures $contract(entries, result, wanted)))]
        pub fn $fn_name(entries: &[$entry], wanted: u32) -> Option<usize> {
            let mut index = 0usize;
            lookup_scan_loop!(
                (index < entries.len()),
                [
                    index <= entries.len(),
                    $prefix(entries, index, wanted),
                ],
                [entries.len() - index],
                {
                    if let Some(entry) = entries.get(index) {
                        #[cfg(inventory_verus)]
                        proof! {
                            assert(*entry == entries@[index as int]);
                        }
                        if $project(entry) == wanted {
                            return Some(index);
                        }
                    }
                    index = index.saturating_add(1);
                }
            );
            None
        }
    };
}

#[cfg(inventory_verus)]
verus! {

/// Spec twin of the shared lookup's found/not-found decision on a bare id
/// sequence, so both consumers' path specifications reference one predicate.
pub open spec fn find_id_found_spec(ids: Seq<u32>, wanted: u32) -> bool {
    exists|index: int| 0 <= index < ids.len() && ids[index] == wanted
}

} // verus!
