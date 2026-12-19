#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{BillContribution, BillKey};
use crate::prices::p01::{Money, PriceError};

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
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> start < contributions.len(),
    result.is_ok() ==> contributions@[start as int].key == key,
    result.is_ok() ==> result->Ok_0.0.currency() == key.currency,
    result.is_ok() ==> result->Ok_0.1.currency() == key.currency,
    result.is_ok() ==> result->Ok_0.0.scaled_units() as int
        == super::bill_charge_sum(contributions@, start as int, result->Ok_0.2 as int),
    result.is_ok() ==> result->Ok_0.1.scaled_units() as int
        == super::bill_credit_sum(contributions@, start as int, result->Ok_0.2 as int),
    result.is_ok() ==> start < result->Ok_0.2 <= contributions.len(),
    result.is_ok() ==> forall|contribution_index: int|
        start as int <= contribution_index < result->Ok_0.2 as int ==>
            contributions@[contribution_index].key == key,
))]
pub(super) fn aggregate_key<'id, 'data>(
    contributions: &[BillContribution<'id, 'data>],
    start: usize,
    key: BillKey<'data>,
    zero: Money,
) -> Result<(Money, Money, usize), PriceError> {
    let mut index = start;
    let mut charges = zero;
    let mut credits = zero;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant start <= index,
        index <= contributions.len(),
        charges.scaled_units() as int
            == super::bill_charge_sum(contributions@, start as int, index as int),
        credits.scaled_units() as int
            == super::bill_credit_sum(contributions@, start as int, index as int),
        forall|contribution_index: int|
            start as int <= contribution_index < index as int ==>
                contributions@[contribution_index].key == key,
        charges.currency() == key.currency,
        credits.currency() == key.currency,
        decreases contributions.len() - index,
    ))]
    while let Some(contribution) = contributions.get(index) {
        if contribution.key() != key {
            break;
        }
        #[cfg(inventory_verus)]
        let previous_index = index;
        let amount = contribution.amount().scaled_units();
        let (charge_units, credit_units) = super::decision::accumulate_signed(
            charges.scaled_units(),
            credits.scaled_units(),
            amount,
        )
        .ok_or(PriceError::Overflow)?;
        charges = Money::new(charge_units, key.currency);
        credits = Money::new(credit_units, key.currency);
        #[cfg(inventory_verus)]
        proof! {
            super::bill_charge_sum_step(contributions@, start as int, previous_index as int);
            super::bill_credit_sum_step(contributions@, start as int, previous_index as int);
        }
        index = index.saturating_add(1);
    }
    Ok((charges, credits, index))
}
