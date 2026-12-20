use super::ClassifiedCost;
use super::OwnershipState;

use super::classify_cost;
use super::decision;
use crate::prices::p01::Money;
use vstd::prelude::*;

verus! {

fn linked_consumer_preserves_class_and_signed_amount(
    state: OwnershipState,
    amount: Money,
) -> (classified: ClassifiedCost)
    ensures
        classified.class == decision::shared_cost_class_spec(state),
        classified.amount.units() == amount.units(),
        classified.amount.denomination() == amount.denomination(),
{
    classify_cost(state, amount)
}

} // verus!
