use super::{
    CommitmentComponent, CommitmentUtilizationOutcome, UnknownUtilizationReason, UtilizationWindow,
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
    complete_committed: Vec<Money>,
    complete_utilized: Vec<Money>,
    complete_unused: Vec<Money>,
    partial_observed_committed: Vec<Money>,
    partial_observed_utilized: Vec<Money>,
    unavailable: Vec<Money>,
    unknown: Vec<PendingUnknownTotal>,
}

struct PendingUnknownTotal {
    reason: UnknownUtilizationReason,
    charges: Vec<Money>,
}

fn push_signed(
    values: &mut Vec<Money>,
    value: &Money,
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
    values.push(*value);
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

    #[must_use]
    pub fn complete_ratio(&self) -> Option<super::ExactRatio> {
        if self.source_coverage != CommitmentSourceCoverage::Complete {
            return None;
        }
        self.supplied_complete_ratio()
    }

    fn record_outcome(
        &mut self,
        outcome: &CommitmentUtilizationOutcome<'_>,
        charge: &Money,
        pending: &mut PendingSignedTotals,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        match outcome {
            CommitmentUtilizationOutcome::Complete(super::CommitmentUtilization {
                committed,
                utilized,
                unused,
                ..
            }) => self.record_complete(committed, utilized, unused, pending),
            CommitmentUtilizationOutcome::Partial(super::PartialCommitmentUtilization {
                observed_committed,
                observed_utilized,
                ..
            }) => self.record_partial(observed_committed, observed_utilized, pending),
            CommitmentUtilizationOutcome::Unknown(reason) => {
                self.record_unknown(*reason, charge, pending)
            }
        }
    }

    fn record_complete<M: core::borrow::Borrow<Money>>(
        &mut self,
        committed: M,
        utilized: M,
        unused: M,
        pending: &mut PendingSignedTotals,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.complete_count)?;
        push_signed(&mut pending.complete_committed, committed.borrow())?;
        push_signed(&mut pending.complete_utilized, utilized.borrow())?;
        push_signed(&mut pending.complete_unused, unused.borrow())
    }

    fn record_partial<M: core::borrow::Borrow<Money>>(
        &mut self,
        observed_committed: M,
        observed_utilized: M,
        pending: &mut PendingSignedTotals,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        increment(&mut self.partial_count)?;
        push_signed(
            &mut pending.partial_observed_committed,
            observed_committed.borrow(),
        )?;
        push_signed(
            &mut pending.partial_observed_utilized,
            observed_utilized.borrow(),
        )
    }

    fn finish_utilization(
        &mut self,
        pending: &PendingSignedTotals,
    ) -> Result<(), CommitmentUtilizationSummaryError> {
        self.complete_committed = finish_signed(&pending.complete_committed)?;
        self.complete_utilized = finish_signed(&pending.complete_utilized)?;
        self.complete_unused = finish_signed(&pending.complete_unused)?;
        self.partial_observed_committed = finish_signed(&pending.partial_observed_committed)?;
        self.partial_observed_utilized = finish_signed(&pending.partial_observed_utilized)?;
        Ok(())
    }

    fn record_unknown(
        &mut self,
        reason: UnknownUtilizationReason,
        charge: &Money,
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
        charge: &Money,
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
        let amount = charge.amount();
        push_signed(&mut pending.commitment, &amount)?;
        match windows {
            Some(present_windows) => summary.record_outcome(
                &assess_commitment_utilization(charge, present_windows),
                &amount,
                &mut pending,
            )?,
            None => summary.record_unavailable(&amount, &mut pending)?,
        }
    }
    summary.total_commitment_charge = finish_signed(&pending.commitment)?;
    summary.finish_utilization(&pending)?;
    summary.unavailable_charges = finish_signed(&pending.unavailable)?;
    summary
        .unknown_totals
        .try_reserve_exact(pending.unknown.len())
        .map_err(|_| CommitmentUtilizationSummaryError::AllocationFailure)?;
    for total in pending.unknown {
        let resolved_charges = finish_signed(&total.charges)?.ok_or(PriceError::Overflow)?;
        summary.unknown_totals.push(UnknownChargeTotal {
            reason: total.reason,
            charges: resolved_charges,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prices::p01::Currency;

    fn usd(units: i128) -> Money {
        Money::new(units, Currency::USD)
    }

    // Exercise signed aggregation independently of window eligibility rules.
    fn aggregate(
        column: usize,
        values: &[Money],
    ) -> Result<[Option<Money>; 5], CommitmentUtilizationSummaryError> {
        let mut summary = CommitmentUtilizationSummary::default();
        let mut pending = PendingSignedTotals::default();
        for &value in values {
            let mut row = [usd(0); 5];
            row[column] = value;
            let [
                committed,
                utilized,
                unused,
                observed_committed,
                observed_utilized,
            ] = row;
            summary.record_complete(committed, utilized, unused, &mut pending)?;
            summary.record_partial(observed_committed, observed_utilized, &mut pending)?;
        }
        summary.finish_utilization(&pending)?;
        assert_eq!(summary.complete_count, values.len());
        assert_eq!(summary.partial_count, values.len());
        Ok([
            summary.complete_committed,
            summary.complete_utilized,
            summary.complete_unused,
            summary.partial_observed_committed,
            summary.partial_observed_utilized,
        ])
    }

    #[test]
    fn utilization_totals_cancel_in_any_order() {
        for column in 0..5 {
            for (limit, step) in [(i128::MAX, 1), (i128::MIN, -1)] {
                let mut expected = [Some(usd(0)); 5];
                expected[column] = Some(usd(limit));
                for order in [
                    [limit, step, -step],
                    [limit, -step, step],
                    [step, -step, limit],
                ] {
                    assert_eq!(aggregate(column, &order.map(usd)), Ok(expected));
                }
            }
        }
    }

    #[test]
    fn utilization_totals_reject_overflow_and_currency_mismatch() {
        for column in 0..5 {
            for (limit, step) in [(i128::MAX, 1), (i128::MIN, -1)] {
                assert_eq!(
                    aggregate(column, &[usd(limit), usd(step)]),
                    Err(PriceError::Overflow.into())
                );
            }
            assert_eq!(
                aggregate(column, &[usd(1), Money::new(-1, Currency::EUR)]),
                Err(PriceError::CurrencyMismatch.into())
            );
        }
    }

    #[test]
    fn missing_utilization_totals_are_not_zero() {
        assert_eq!(aggregate(0, &[]), Ok([None; 5]));
        let mut pending = PendingSignedTotals::default();
        let mut summary = CommitmentUtilizationSummary::default();
        summary
            .record_partial(usd(0), usd(0), &mut pending)
            .unwrap();
        summary.finish_utilization(&pending).unwrap();
        assert_eq!(summary.complete_committed, None);
        assert_eq!(summary.complete_utilized, None);
        assert_eq!(summary.complete_unused, None);
        assert_eq!(summary.partial_observed_committed, Some(usd(0)));
        assert_eq!(summary.partial_observed_utilized, Some(usd(0)));
        assert_eq!(summary.complete_ratio(), None);
    }
}
