use std::cmp::Ordering;

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{Assessment, compare_assessments, swap_assessments};
#[cfg(inventory_verus)]
use super::{compare_assessments_spec, insert_to_spec, insertion_sort_spec, swapped};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    requires old(rows)@.len() == old(subjects)@.len(),
    ensures (final(rows)@, final(subjects)@) == insertion_sort_spec(
        old(rows)@, old(subjects)@, old(rows)@.len() as int,
    ),
))]
pub(crate) fn sort_assessments<'a>(
    rows: &mut [Assessment<'a>],
    subjects: &mut [Option<(&'a str, &'a str, &'a str)>],
) {
    let len = rows.len();
    if len == 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(insertion_sort_spec);
            assert((rows@, subjects@) == insertion_sort_spec(rows@, subjects@, 0));
        }
        return;
    }
    #[cfg(inventory_verus)]
    proof_decl! {
        let ghost original = (rows@, subjects@);
    }
    let mut end = 1_usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            1 <= end && end <= len && rows@.len() == len && subjects@.len() == len,
            end <= rows@.len() && end <= subjects@.len(),
            (rows@, subjects@) == insertion_sort_spec(
                original.0, original.1, end as int,
            ),
        decreases len - end,
    ))]
    while end < len {
        let item_index = end;
        #[cfg(inventory_verus)]
        proof_decl! {
            let ghost before = (rows@, subjects@);
        }
        let mut current = item_index;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                0 <= current && current <= item_index && item_index < len,
                rows@.len() == before.0.len() && subjects@.len() == before.1.len(),
                (rows@, subjects@) == insert_to_spec(
                    before.0, before.1, item_index as int, current as int,
                ),
            decreases current,
        ))]
        while current > 0 {
            #[cfg(inventory_verus)]
            proof! {
                reveal(insert_to_spec);
                assert(0 < current && current <= item_index);
                assert(item_index < before.0.len() && item_index < before.1.len());
                assert(rows@.len() == before.0.len());
                assert(subjects@.len() == before.1.len());
            }
            let Some(previous) = current.checked_sub(1) else {
                break;
            };
            let (Some(previous_row), Some(current_row)) = (rows.get(previous), rows.get(current))
            else {
                break;
            };
            let (Some(&previous_subject), Some(&current_subject)) =
                (subjects.get(previous), subjects.get(current))
            else {
                break;
            };
            let ordering =
                compare_assessments(previous_row, previous_subject, current_row, current_subject);
            if ordering == Ordering::Greater {
                swap_assessments(rows, subjects, previous, current);
            }
            #[cfg(inventory_verus)]
            proof! {
                reveal(insert_to_spec);
                reveal(compare_assessments_spec);
                reveal(swapped);
                assert((rows@, subjects@) == insert_to_spec(
                    before.0, before.1, item_index as int, previous as int,
                ));
            }
            current = previous;
        }
        let Some(next_end) = end.checked_add(1) else {
            break;
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(insertion_sort_spec);
            reveal(insert_to_spec);
            assert((rows@, subjects@) == insertion_sort_spec(
                original.0, original.1, next_end as int,
            ));
        }
        end = next_end;
    }
}
