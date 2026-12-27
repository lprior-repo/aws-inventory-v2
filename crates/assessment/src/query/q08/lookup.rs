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

pub open spec fn find_id_found_spec(ids: Seq<u32>, wanted: u32) -> bool {
    exists|index: int| 0 <= index < ids.len() && ids[index] == wanted
}

}
