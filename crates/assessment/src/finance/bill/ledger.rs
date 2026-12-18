#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{BillContribution, BillKey};
use crate::prices::p01::PriceError;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(ordered_ids: &[(usize, &str)]) -> Option<&str>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == exists|index: int|
        1 <= index < ordered_ids@.len()
            && ordered_ids@[index - 1].1 == ordered_ids@[index].1,
    result.is_some() ==> exists|index: int|
        1 <= index < ordered_ids@.len()
            && ordered_ids@[index - 1].1 == ordered_ids@[index].1
            && result->Some_0@ == ordered_ids@[index].1@,
))]
pub(super) fn first_duplicate_file_id<'a>(
    ordered_ids: &[(usize, &'a str)],
) -> Option<&'a str> {
    super::decision::first_adjacent_duplicate_id(ordered_ids)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    initial.start < contributions.len(),
    initial.start == initial.end,
    initial.charges == 0,
    initial.credits == 0,
    contributions@[initial.start as int].key == key,
    ensures
    result.is_ok() ==> result->Ok_0.start == initial.start,
    result.is_ok() ==> initial.start < result->Ok_0.end <= contributions.len(),
    result.is_ok() ==> result->Ok_0.charges as int
        == super::bill_charge_sum(contributions@, initial.start as int, result->Ok_0.end as int),
    result.is_ok() ==> result->Ok_0.credits as int
        == super::bill_credit_sum(contributions@, initial.start as int, result->Ok_0.end as int),
    result.is_ok() ==> forall|contribution_index: int|
        initial.start as int <= contribution_index < result->Ok_0.end as int ==>
            contributions@[contribution_index].key == key,
    result.is_ok() ==> result->Ok_0.end == contributions.len()
        || contributions@[result->Ok_0.end as int].key != key,
))]
pub(super) fn aggregate_key<'id, 'data>(
    contributions: &[BillContribution<'id, 'data>],
    initial: super::decision::GroupFold,
    key: BillKey<'data>,
) -> Result<super::decision::GroupFold, PriceError> {
    let mut state = initial;
    let mut index = initial.end;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant state.start == initial.start,
        invariant state.end == index,
        invariant index <= contributions.len(),
        invariant state.charges as int
            == super::bill_charge_sum(contributions@, initial.start as int, index as int),
        invariant state.credits as int
            == super::bill_credit_sum(contributions@, initial.start as int, index as int),
        invariant forall|contribution_index: int|
            initial.start as int <= contribution_index < index as int ==>
                contributions@[contribution_index].key == key,
        decreases contributions.len() - index,
    ))]
    while let Some(contribution) = contributions.get(index) {
        let same_group = contribution.key() == key;
        let Some(step) = super::decision::fold_ordered_row(
            state,
            same_group,
            contribution.amount().scaled_units(),
        ) else {
            return Err(PriceError::Overflow);
        };
        if !same_group {
            return step.closed.ok_or(PriceError::Overflow);
        }
        #[cfg(inventory_verus)]
        let previous_index = index;
        state = step.state;
        #[cfg(inventory_verus)]
        proof! {
            super::bill_charge_sum_step(contributions@, initial.start as int, previous_index as int);
            super::bill_credit_sum_step(contributions@, initial.start as int, previous_index as int);
        }
        index = state.end;
    }
    Ok(state)
}
