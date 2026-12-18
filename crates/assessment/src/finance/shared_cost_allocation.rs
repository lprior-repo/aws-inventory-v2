#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use crate::finance::cur2_adapter::Cur2Line;
use crate::finance::shared_cost::{
    CostDisposition, OwnershipEvidence, OwnershipEvidenceState, SharedCostError, assess_shared_cost,
};
use crate::prices::p01::{DecimalScaled, Money};
use thiserror::Error;

mod decision;

pub const MAX_SHARED_COST_OWNERS: usize = 4096;
pub const MAX_SHARED_COST_OWNER_ID_BYTES: usize = 256;
pub const SHARED_COST_WEIGHT_SCALE: i128 = 10_000_000_000;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn shared_cost_weight_scale() -> int {
        SHARED_COST_WEIGHT_SCALE as int
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(units: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerWeight<'a> {
    source: Cur2Line<'a>,
    owner_id: &'a str,
    #[cfg_attr(flux, flux::field(i128[units]))]
    units: i128,
}

impl<'a> OwnerWeight<'a> {
    pub const fn new(source: &Cur2Line<'a>, owner_id: &'a str, weight: DecimalScaled) -> Self {
        Self {
            source: *source,
            owner_id,
            units: weight.scaled_units(),
        }
    }

    pub const fn source(self) -> Cur2Line<'a> {
        self.source
    }

    pub const fn source_row_number(self) -> usize {
        self.source.row_number()
    }

    pub const fn owner_id(self) -> &'a str {
        self.owner_id
    }

    pub const fn weight(self) -> DecimalScaled {
        DecimalScaled::from_scaled(self.units)
    }

    #[cfg_attr(flux, flux::sig(fn(self: &OwnerWeight[@units]) -> i128[units]))]
    pub const fn weight_units(self) -> i128 {
        self.units
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OwnerShare<'a> {
    owner_id: &'a str,
    amount: Money,
}

impl<'a> OwnerShare<'a> {
    pub const fn owner_id(self) -> &'a str {
        self.owner_id
    }

    pub const fn amount(self) -> Money {
        self.amount
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SharedCostAllocation<'a> {
    source: Cur2Line<'a>,
    original_amount: Money,
    shares: Vec<OwnerShare<'a>>,
    unallocated_remainder: Money,
}

impl<'a> SharedCostAllocation<'a> {
    pub const fn source(&self) -> Cur2Line<'a> {
        self.source
    }

    pub const fn source_row_number(&self) -> usize {
        self.source.row_number()
    }

    pub const fn original_amount(&self) -> Money {
        self.original_amount
    }

    pub fn shares(&self) -> &[OwnerShare<'a>] {
        &self.shares
    }

    pub const fn unallocated_remainder(&self) -> Money {
        self.unallocated_remainder
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SharedCostAllocationFailure {
    EvidenceScopeMismatch,
    InvalidOwnershipEvidence,
    NotSharedEvidence,
    NoWeights,
    TooManyWeights,
    InvalidOwnerId { index: usize },
    WeightOutOfRange { index: usize, units: i128 },
    WeightSourceMismatch { index: usize, actual_row_number: usize },
    DuplicateOwner { first_index: usize, second_index: usize },
    WeightTotalMismatch { actual_units: i128 },
    ArithmeticOverflow,
    AllocationFailure,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[error("shared cost allocation failed for CUR2 row {source_row_number}: {failure:?}")]
pub struct SharedCostAllocationError {
    source_row_number: usize,
    original_amount: Money,
    is_shared: bool,
    failure: SharedCostAllocationFailure,
}

impl SharedCostAllocationError {
    pub const fn source_row_number(self) -> usize {
        self.source_row_number
    }

    pub const fn original_amount(self) -> Money {
        self.original_amount
    }

    pub const fn shared_amount(self) -> Option<Money> {
        if self.is_shared {
            Some(self.original_amount)
        } else {
            None
        }
    }

    pub const fn failure(self) -> SharedCostAllocationFailure {
        self.failure
    }
}

#[cfg_attr(inventory_verus, verus_spec(
    valid => ensures valid == (units >= 0 && units <= shared_cost_weight_scale()),
))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(units: i128) -> bool[0 <= units && units <= 10000000000]))]
fn weight_is_valid(units: i128) -> bool {
    (0..=SHARED_COST_WEIGHT_SCALE).contains(&units)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(complete => ensures complete == (units == shared_cost_weight_scale()),))]
#[cfg_attr(flux, flux::sig(fn(units: i128) -> bool[units == 10000000000]))]
fn weight_total_is_complete(units: i128) -> bool {
    units == SHARED_COST_WEIGHT_SCALE
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.source == *source,
    result.is_ok() ==> result->Ok_0.original_amount == source.amount(),
    result.is_ok() ==> result->Ok_0.unallocated_remainder.scaled_units() as int
        + decision::share_sum(result->Ok_0.shares@, result->Ok_0.shares@.len())
        == source.amount().scaled_units() as int,
    result.is_err() ==> result->Err_0.source_row_number == source.row_number(),
    result.is_err() ==> result->Err_0.original_amount == source.amount(),
))]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn allocate_shared_cost<'a>(
    source: &Cur2Line<'a>,
    evidence: OwnershipEvidence<'_>,
    weights: &[OwnerWeight<'a>],
) -> Result<SharedCostAllocation<'a>, SharedCostAllocationError> {
    let ownership = assess_shared_cost(source, evidence).map_err(|error| {
        let failure = match error {
            SharedCostError::ScopeMismatch => SharedCostAllocationFailure::EvidenceScopeMismatch,
            SharedCostError::InvalidExclusiveOwner => SharedCostAllocationFailure::InvalidOwnershipEvidence,

        };
        SharedCostAllocationError {
            source_row_number: source.row_number(),
            original_amount: source.amount(),
            is_shared: false,
            failure,
        }
    })?;
    if ownership.evidence_state() != OwnershipEvidenceState::Shared
        || ownership.disposition() != CostDisposition::Shared
    {
        return Err(SharedCostAllocationError {
            source_row_number: source.row_number(),
            original_amount: source.amount(),
            is_shared: false,
            failure: SharedCostAllocationFailure::NotSharedEvidence,
        });
    }
    decision::allocate(*source, weights)
}
