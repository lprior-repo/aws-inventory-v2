use super::{
    CommitmentComponent, CommitmentUtilization, CommitmentUtilizationOutcome,
    PartialCommitmentUtilization, UnknownUtilizationReason, UtilizationWindow,
    assess_commitment_utilization,
};
use crate::finance::commitment_charge::assess_commitment_charge;
use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_ROWS};
use crate::prices::p01::{Money, PriceError};
use thiserror::Error;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnknownChargeTotal {
    reason: UnknownUtilizationReason,
    charges: Money,
    count: usize,
}

impl UnknownChargeTotal {
    pub const fn reason(self) -> UnknownUtilizationReason {
        self.reason
    }

    pub const fn charges(self) -> Money {
        self.charges
    }

    pub const fn count(self) -> usize {
        self.count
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
    #[error("could not reserve space for unknown commitment reasons")]
    AllocationFailure,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CommitmentUtilizationSummary {
    source_coverage: CommitmentSourceCoverage,
    commitment_count: usize,
    total_commitment_charge: Option<Money>,
    complete_count: usize,
    complete_committed: Option<Money>,
    complete_utilized: Option<Money>,
    complete_unused: Option<Money>,
    partial_count: usize,
    partial_observed_committed: Option<Money>,
    partial_observed_utilized: Option<Money>,
    unknown_count: usize,
    unknown_totals: Vec<UnknownChargeTotal>,
    unavailable_count: usize,
    unavailable_charges: Option<Money>,
}

impl CommitmentUtilizationSummary {
    pub const fn source_coverage(&self) -> CommitmentSourceCoverage {
        self.source_coverage
    }

    pub const fn commitment_count(&self) -> usize {
        self.commitment_count
    }

    pub const fn total_commitment_charge(&self) -> Option<Money> {
        self.total_commitment_charge
    }

    pub const fn complete_count(&self) -> usize {
        self.complete_count
    }

    pub const fn complete_committed(&self) -> Option<Money> {
        self.complete_committed
    }

    pub const fn complete_utilized(&self) -> Option<Money> {
        self.complete_utilized
    }

    pub const fn complete_unused(&self) -> Option<Money> {
        self.complete_unused
    }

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

    pub const fn partial_count(&self) -> usize {
        self.partial_count
    }

    pub const fn partial_observed_committed(&self) -> Option<Money> {
        self.partial_observed_committed
    }

    pub const fn partial_observed_utilized(&self) -> Option<Money> {
        self.partial_observed_utilized
    }

    pub const fn unknown_count(&self) -> usize {
        self.unknown_count
    }

    pub fn unknown_totals(&self) -> &[UnknownChargeTotal] {
        &self.unknown_totals
    }

    pub const fn unavailable_count(&self) -> usize {
        self.unavailable_count
    }

    pub const fn unavailable_charges(&self) -> Option<Money> {
        self.unavailable_charges
    }

    fn record_outcome(
        &mut self,
        outcome: CommitmentUtilizationOutcome<'_>,
        charge: Money,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        match outcome {
            CommitmentUtilizationOutcome::Complete(value) => self.record_complete(value),
            CommitmentUtilizationOutcome::Partial(value) => self.record_partial(value),
            CommitmentUtilizationOutcome::Unknown(reason) => self.record_unknown(reason, charge),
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
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.unknown_count)?;
        if let Some(total) = self
            .unknown_totals
            .iter_mut()
            .find(|total| total.reason == reason)
        {
            increment(&mut total.count)?;
            total.charges = total.charges.checked_add(charge)?;
            return Ok(());
        }
        self.unknown_totals
            .try_reserve(1)
            .map_err(|_| CommitmentUtilizationSummaryError::AllocationFailure)?;
        self.unknown_totals.push(UnknownChargeTotal {
            reason,
            charges: charge,
            count: 1,
        });
        Ok(())
    }

    fn record_unavailable(
        &mut self,
        charge: Money,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.unavailable_count)?;
        add_total(&mut self.unavailable_charges, charge)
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
        add_total(&mut summary.total_commitment_charge, charge.amount())?;
        match windows {
            Some(windows) => summary.record_outcome(
                assess_commitment_utilization(charge, windows),
                charge.amount(),
            )?,
            None => summary.record_unavailable(charge.amount())?,
        }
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
