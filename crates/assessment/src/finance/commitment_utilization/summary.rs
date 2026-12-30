use super::{
    CommitmentComponent, CommitmentUtilization, CommitmentUtilizationOutcome,
    PartialCommitmentUtilization, UnknownUtilizationReason, UtilizationWindow,
    assess_commitment_utilization,
};
use crate::finance::account_allocation::exact_signed_sum;
use crate::finance::commitment_charge::assess_commitment_charge;
use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_ROWS};
use crate::prices::p01::{Money, PriceError};
use thiserror::Error;

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct UnknownChargeTotal {
        reason: UnknownUtilizationReason => const_take,
        charges: Money => const_take,
        count: usize => const_take,
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CommitmentSourceCoverage {
    #[default]
    Incomplete,
    Complete,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum CommitmentUtilizationSummaryError {
    #[error("CUR2 assessment has more than {MAX_CUR2_ROWS} rows")]
    TooManyCharges,
    #[error("CUR2 assessment amount aggregation failed: {0}")]
    Amount(#[from] PriceError),
    #[error("CUR2 assessment counter overflow")]
    CountOverflow,
    #[error("could not reserve space for commitment summary totals")]
    AllocationFailure,
}

record! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct CommitmentUtilizationSummary {
        source_coverage: CommitmentSourceCoverage => const_value,
        commitment_count: usize => const_value,
        total_commitment_charge: Option<Money> => const_value,
        complete_count: usize => const_value,
        complete_committed: Option<Money> => const_value,
        complete_utilized: Option<Money> => const_value,
        complete_unused: Option<Money> => const_value,
        partial_count: usize => const_value,
        partial_observed_committed: Option<Money> => const_value,
        partial_observed_utilized: Option<Money> => const_value,
        unknown_count: usize => const_value,
        unknown_totals: Vec<UnknownChargeTotal> => borrow &[UnknownChargeTotal],
        unavailable_count: usize => const_value,
        unavailable_charges: Option<Money> => const_value,
    }
}

#[derive(Default)]
struct PendingSignedTotals {
    commitment: Vec<Money>,
    unavailable: Vec<Money>,
    unknown: Vec<PendingUnknownTotal>,
}

struct PendingUnknownTotal {
    reason: UnknownUtilizationReason,
    charges: Vec<Money>,
}

fn push_signed(
    values: &mut Vec<Money>,
    value: Money,
) -> Result<(), CommitmentUtilizationSummaryError> {
    if values
        .first()
        .is_some_and(|first| first.currency() != value.currency())
    {
        return Err(PriceError::CurrencyMismatch.into());
    }
    values
        .try_reserve(1)
        .map_err(|_| CommitmentUtilizationSummaryError::AllocationFailure)?;
    values.push(value);
    Ok(())
}

fn finish_signed(values: &[Money]) -> Result<Option<Money>, CommitmentUtilizationSummaryError> {
    let Some(first) = values.first() else {
        return Ok(None);
    };
    let units = exact_signed_sum(values.iter().map(|value| value.scaled_units()))
        .ok_or(PriceError::Overflow)?;
    Ok(Some(Money::new(units, first.currency())))
}

impl CommitmentUtilizationSummary {
    fn supplied_complete_ratio(&self) -> Option<super::ExactRatio> {
        if self.complete_count == 0 || self.complete_count != self.commitment_count {
            return None;
        }
        let committed = self.complete_committed?;
        let utilized = self.complete_utilized?;
        let committed_units = committed.scaled_units();
        let utilized_units = utilized.scaled_units();
        if committed_units <= 0 || utilized_units < 0 || utilized_units > committed_units {
            return None;
        }
        Some(super::ExactRatio {
            numerator: utilized_units,
            denominator: committed_units,
        })
    }

    pub fn complete_ratio(&self) -> Option<super::ExactRatio> {
        if self.source_coverage != CommitmentSourceCoverage::Complete {
            return None;
        }
        self.supplied_complete_ratio()
    }

    fn record_outcome(
        &mut self,
        outcome: CommitmentUtilizationOutcome<'_>,
        charge: Money,
        pending: &mut PendingSignedTotals,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        match outcome {
            CommitmentUtilizationOutcome::Complete(value) => self.record_complete(value),
            CommitmentUtilizationOutcome::Partial(value) => self.record_partial(value),
            CommitmentUtilizationOutcome::Unknown(reason) => {
                self.record_unknown(reason, charge, pending)
            }
        }
    }

    fn record_complete(
        &mut self,
        value: CommitmentUtilization<'_>,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.complete_count)?;
        add_total(&mut self.complete_committed, value.committed())?;
        add_total(&mut self.complete_utilized, value.utilized())?;
        add_total(&mut self.complete_unused, value.unused())
    }

    fn record_partial(
        &mut self,
        value: PartialCommitmentUtilization<'_>,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.partial_count)?;
        add_total(
            &mut self.partial_observed_committed,
            value.observed_committed(),
        )?;
        add_total(
            &mut self.partial_observed_utilized,
            value.observed_utilized(),
        )
    }

    fn record_unknown(
        &mut self,
        reason: UnknownUtilizationReason,
        charge: Money,
        pending: &mut PendingSignedTotals,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.unknown_count)?;
        if let Some(total) = pending
            .unknown
            .iter_mut()
            .find(|total| total.reason == reason)
        {
            return push_signed(&mut total.charges, charge);
        }
        pending
            .unknown
            .try_reserve(1)
            .map_err(|_| CommitmentUtilizationSummaryError::AllocationFailure)?;
        let mut charges = Vec::new();
        push_signed(&mut charges, charge)?;
        pending
            .unknown
            .push(PendingUnknownTotal { reason, charges });
        Ok(())
    }

    fn record_unavailable(
        &mut self,
        charge: Money,
        pending: &mut PendingSignedTotals,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.unavailable_count)?;
        push_signed(&mut pending.unavailable, charge)
    }
}

pub fn summarize_commitment_utilization(
    charges: &[(&Cur2Line<'_>, Option<&[UtilizationWindow<'_>]>)],
    source_coverage: CommitmentSourceCoverage,
) -> Result<CommitmentUtilizationSummary, CommitmentUtilizationSummaryError> {
    if charges.len() > MAX_CUR2_ROWS {
        return Err(CommitmentUtilizationSummaryError::TooManyCharges);
    }
    let mut summary = CommitmentUtilizationSummary {
        source_coverage,
        ..CommitmentUtilizationSummary::default()
    };
    let mut pending = PendingSignedTotals::default();
    for (charge, windows) in charges {
        if charge.line_item_type() != "RIFee" {
            continue;
        }
        let Ok(assessment) = assess_commitment_charge(charge, "No Upfront", None) else {
            continue;
        };
        if assessment.component() != CommitmentComponent::CommitmentFee {
            continue;
        }
        increment(&mut summary.commitment_count)?;
        push_signed(&mut pending.commitment, charge.amount())?;
        match windows {
            Some(windows) => summary.record_outcome(
                assess_commitment_utilization(charge, windows),
                charge.amount(),
                &mut pending,
            )?,
            None => summary.record_unavailable(charge.amount(), &mut pending)?,
        }
    }
    summary.total_commitment_charge = finish_signed(&pending.commitment)?;
    summary.unavailable_charges = finish_signed(&pending.unavailable)?;
    summary
        .unknown_totals
        .try_reserve_exact(pending.unknown.len())
        .map_err(|_| CommitmentUtilizationSummaryError::AllocationFailure)?;
    for total in pending.unknown {
        let charges = finish_signed(&total.charges)?.ok_or(PriceError::Overflow)?;
        summary.unknown_totals.push(UnknownChargeTotal {
            reason: total.reason,
            charges,
            count: total.charges.len(),
        });
    }
    Ok(summary)
}

fn increment(value: &mut usize) -> Result<(), CommitmentUtilizationSummaryError> {
    *value = value
        .checked_add(1)
        .ok_or(CommitmentUtilizationSummaryError::CountOverflow)?;
    Ok(())
}

fn add_total(
    total: &mut Option<Money>,
    value: Money,
) -> Result<(), CommitmentUtilizationSummaryError> {
    *total = Some(match *total {
        Some(current) => current.checked_add(value)?,
        None => value,
    });
    Ok(())
}
