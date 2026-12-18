#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::{
    weight_is_valid, weight_total_is_complete, MAX_SHARED_COST_OWNER_ID_BYTES,
    MAX_SHARED_COST_OWNERS, OwnerShare,
    OwnerWeight, SHARED_COST_WEIGHT_SCALE, SharedCostAllocation, SharedCostAllocationError,
    SharedCostAllocationFailure,
};
use crate::finance::cur2_adapter::Cur2Line;
use crate::prices::p01::Money;

#[cfg(inventory_verus)]
verus! {
    closed spec fn weight_total(weights: Seq<OwnerWeight<'_>>, count: int) -> int
        recommends 0 <= count <= weights.len(),
        decreases count,
    {
        if count == 0 { 0 }
        else { weight_total(weights, count - 1) + weights[count - 1].weight_units() as int }
    }

    closed spec fn weighted_share_spec(source_units: i128, weight_units: i128) -> int {
        if source_units < 0 {
            - ((-(source_units as int) * weight_units as int) / SHARED_COST_WEIGHT_SCALE as int)
        } else {
            ((source_units as int * weight_units as int) / SHARED_COST_WEIGHT_SCALE as int)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result->Some_0 as int == weighted_share_spec(source_units, weight_units),
))]
fn weighted_share(source_units: i128, weight_units: i128) -> Option<i128> {
    let magnitude = source_units.unsigned_abs();
    let weight = u128::try_from(weight_units).ok()?;
    let scale = u128::try_from(SHARED_COST_WEIGHT_SCALE).ok()?;
    let whole = magnitude.checked_div(scale)?;
    let fraction = magnitude.checked_rem(scale)?;
    let whole_share = whole.checked_mul(weight)?;
    let fraction_product = fraction.checked_mul(weight)?;
    let fractional_share = fraction_product.checked_div(scale)?;
    let share = whole_share.checked_add(fractional_share)?;
    if source_units < 0 {
        if share == i128::MIN.unsigned_abs() {
            Some(i128::MIN)
        } else {
            i128::try_from(share).ok()?.checked_neg()
        }
    } else {
        i128::try_from(share).ok()
    }
}

#[cfg(inventory_verus)]
use crate::finance::shared_cost_allocation::shared_cost_weight_scale;

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn share_sum(shares: Seq<OwnerShare<'_>>, count: int) -> int
        recommends 0 <= count <= shares.len(),
        decreases count,
    {
        if count == 0 { 0 }
        else { share_sum(shares, count - 1) + shares[count - 1].amount.scaled_units() as int }
    }
}

fn owner_id_sort_key(owner_id: &str) -> &[u8] {
    let bytes = owner_id.as_bytes();
    match bytes.get(..bytes.len().min(MAX_SHARED_COST_OWNER_ID_BYTES + 1)) {
        Some(key) => key,
        None => &[],
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.source == source,
    result.is_ok() ==> result->Ok_0.original_amount == source.amount(),
    result.is_ok() ==> result->Ok_0.unallocated_remainder.scaled_units() as int
        + share_sum(result->Ok_0.shares@, result->Ok_0.shares@.len())
        == source.amount().scaled_units() as int,
    result.is_err() ==> result->Err_0.source_row_number == source.row_number(),
    result.is_err() ==> result->Err_0.original_amount == source.amount(),
    weights.len() == 0 ==> result.is_err() && result->Err_0.is_shared,
))]
pub(super) fn allocate<'a>(
    source: Cur2Line<'a>,
    weights: &[OwnerWeight<'a>],
) -> Result<SharedCostAllocation<'a>, SharedCostAllocationError> {
    let source_row_number = source.row_number();
    let original_amount = source.amount();
    let failure = |failure|         SharedCostAllocationError {
        source_row_number,
        original_amount,
        is_shared: true,
        failure,
    };
    if weights.is_empty() {
        return Err(failure(SharedCostAllocationFailure::NoWeights));
    }
    if weights.len() > MAX_SHARED_COST_OWNERS {
        return Err(failure(SharedCostAllocationFailure::TooManyWeights));
    }

    let mut owner_indices = Vec::new();
    owner_indices
        .try_reserve_exact(weights.len())
        .map_err(|_| failure(SharedCostAllocationFailure::AllocationFailure))?;
    owner_indices.extend(0..weights.len());
    owner_indices.sort_unstable_by(|left_index, right_index| {
        let left_key = weights
            .get(*left_index)
            .map(|weight| owner_id_sort_key(weight.owner_id()));
        let right_key = weights
            .get(*right_index)
            .map(|weight| owner_id_sort_key(weight.owner_id()));
        left_key
            .cmp(&right_key)
            .then_with(|| left_index.cmp(right_index))
    });

    let mut total_weight = 0_i128;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            total_weight >= 0,
            total_weight <= index as int * SHARED_COST_WEIGHT_SCALE as int,
            index <= weights.len(),
            index <= MAX_SHARED_COST_OWNERS,
            forall|weight_index: int| 0 <= weight_index < index as int ==> (
                0 <= weights@[weight_index].weight_units() as int
                    <= shared_cost_weight_scale()
                && weights@[weight_index].source() == source
            ),
        decreases weights.len() - index,
    ))]
    for (index, weight) in weights.iter().enumerate() {
        let owner = weight.owner_id().as_bytes();
        if owner.is_empty()
            || owner.len() > MAX_SHARED_COST_OWNER_ID_BYTES
            || weight.owner_id().trim().is_empty()
            || weight.owner_id().chars().any(char::is_control)
        {
            return Err(failure(SharedCostAllocationFailure::InvalidOwnerId { index }));
        }
        if weight.source() != source {
            return Err(failure(SharedCostAllocationFailure::WeightSourceMismatch {
                index,
                actual_row_number: weight.source_row_number(),
            }));
        }
        let units = weight.weight_units();
        if !weight_is_valid(units) {
            return Err(failure(SharedCostAllocationFailure::WeightOutOfRange { index, units }));
        }
        total_weight = match total_weight.checked_add(units) {
            Some(total) => total,
            None => return Err(failure(SharedCostAllocationFailure::ArithmeticOverflow)),
        };
        let owner_key = owner_id_sort_key(weight.owner_id());
        let duplicate_start = owner_indices.partition_point(|candidate_index| {
            weights
                .get(*candidate_index)
                .is_some_and(|candidate| owner_id_sort_key(candidate.owner_id()) < owner_key)
        });
        if let Some(&first_index) = owner_indices.get(duplicate_start)
            && first_index < index
            && weights
                .get(first_index)
                .is_some_and(|first_weight| first_weight.owner_id() == weight.owner_id())
        {
            return Err(failure(SharedCostAllocationFailure::DuplicateOwner {
                first_index,
                second_index: index,
            }));
        }
    }
    if !weight_total_is_complete(total_weight) {
        return Err(failure(SharedCostAllocationFailure::WeightTotalMismatch {
            actual_units: total_weight,
        }));
    }

    let mut shares = Vec::new();
    shares
        .try_reserve_exact(weights.len())
        .map_err(|_| failure(SharedCostAllocationFailure::AllocationFailure))?;
    let mut allocated_units = 0_i128;
    let source_units = original_amount.scaled_units();
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            allocated_units as int == share_sum(shares@, shares@.len()),
            shares@.len() <= weights.len(),
            shares@.len() <= MAX_SHARED_COST_OWNERS,
        decreases weights.len() - shares.len(),
    ))]
    for weight in weights.iter() {
        let weight_units = weight.weight_units();
        let units = match weighted_share(source_units, weight_units) {
            Some(units) => units,
            None => return Err(failure(SharedCostAllocationFailure::ArithmeticOverflow)),
        };
        allocated_units = match allocated_units.checked_add(units) {
            Some(total) => total,
            None => return Err(failure(SharedCostAllocationFailure::ArithmeticOverflow)),
        };
        #[cfg(inventory_verus)]
        let previous_share_count = shares.len();
        shares.push(OwnerShare {
            owner_id: weight.owner_id(),
            amount: Money::new(units, original_amount.currency()),
        });
        #[cfg(inventory_verus)]
        proof! {
            assert(shares@.len() == previous_share_count + 1);
            assert(share_sum(shares@, shares@.len())
                == share_sum(
                    shares@.subrange(0, previous_share_count as int),
                    previous_share_count as int,
                ) + units as int);
        }
    }
    let remainder = match source_units.checked_sub(allocated_units) {
        Some(units) => units,
        None => return Err(failure(SharedCostAllocationFailure::ArithmeticOverflow)),
    };
    Ok(SharedCostAllocation {
        source,
        original_amount,
        shares,
        unallocated_remainder: Money::new(remainder, original_amount.currency()),
    })
}

