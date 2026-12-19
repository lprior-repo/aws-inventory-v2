#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::finance::bill::BillKey;
use crate::prices::p01::Money;

pub(super) use state::{amount_totals_conserve, line_counts_conserve};

use super::{AttributionCoverageError, BillKeyCoverage};

#[path = "decision/state.rs"]
mod state;
pub use state::{AttributionCoverageState, coverage_state};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.key == key,
    result.observed == amount,
    result.matched == if matched { amount } else { Money::new(0, amount.currency()) },
    result.unresolved == if matched { Money::new(0, amount.currency()) } else { amount },
    result.evidence.observed_lines == 1,
    result.evidence.matched_lines == if matched { 1 } else { 0 },
    result.evidence.unresolved_lines == if matched { 0 } else { 1 },
))]
pub(super) fn first_line(key: BillKey<'_>, amount: Money, matched: bool) -> BillKeyCoverage<'_> {
    let zero = Money::new(0, amount.currency());
    let (matched_total, unresolved_total) = if matched {
        (amount, zero)
    } else {
        (zero, amount)
    };
    BillKeyCoverage {
        key,
        state: AttributionCoverageState::Unknown,
        evidence: super::AttributionCoverageEvidence {
            observed_lines: 1,
            matched_lines: usize::from(matched),
            unresolved_lines: usize::from(!matched),
        },
        matched: matched_total,
        unresolved: unresolved_total,
        observed: amount,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.key == totals.key,
    result.is_ok() ==> result->Ok_0.observed.scaled_units() as int
        == totals.observed.scaled_units() as int + amount.scaled_units() as int,
    result.is_ok() ==> result->Ok_0.state == totals.state,
    result.is_ok() && matched ==> result->Ok_0.matched.scaled_units() as int
        == totals.matched.scaled_units() as int + amount.scaled_units() as int
        && result->Ok_0.unresolved == totals.unresolved,
    result.is_ok() && !matched ==> result->Ok_0.unresolved.scaled_units() as int
        == totals.unresolved.scaled_units() as int + amount.scaled_units() as int
        && result->Ok_0.matched == totals.matched,
    result.is_ok() ==> result->Ok_0.evidence.observed_lines
        == totals.evidence.observed_lines + 1,
    result.is_ok() && matched ==> result->Ok_0.evidence.matched_lines
        == totals.evidence.matched_lines + 1
        && result->Ok_0.evidence.unresolved_lines == totals.evidence.unresolved_lines,
    result.is_ok() && !matched ==> result->Ok_0.evidence.unresolved_lines
        == totals.evidence.unresolved_lines + 1
        && result->Ok_0.evidence.matched_lines == totals.evidence.matched_lines,
))]
pub(super) fn include_line(
    totals: BillKeyCoverage<'_>,
    amount: Money,
    matched: bool,
) -> Result<BillKeyCoverage<'_>, AttributionCoverageError> {
    let observed = sum(totals.observed, amount)?;
    let (matched_total, unresolved_total) = if matched {
        (sum(totals.matched, amount)?, totals.unresolved)
    } else {
        (totals.matched, sum(totals.unresolved, amount)?)
    };
    let evidence = super::AttributionCoverageEvidence {
        observed_lines: totals
            .evidence
            .observed_lines
            .checked_add(1)
            .ok_or(AttributionCoverageError::InconsistentReport)?,
        matched_lines: if matched {
            totals
                .evidence
                .matched_lines
                .checked_add(1)
                .ok_or(AttributionCoverageError::InconsistentReport)?
        } else {
            totals.evidence.matched_lines
        },
        unresolved_lines: if matched {
            totals.evidence.unresolved_lines
        } else {
            totals
                .evidence
                .unresolved_lines
                .checked_add(1)
                .ok_or(AttributionCoverageError::InconsistentReport)?
        },
    };
    Ok(BillKeyCoverage {
        key: totals.key,
        state: totals.state,
        evidence,
        matched: matched_total,
        unresolved: unresolved_total,
        observed,
    })
}

fn sum(total: Money, amount: Money) -> Result<Money, AttributionCoverageError> {
    total
        .checked_add(amount)
        .map_err(AttributionCoverageError::Amount)
}

#[cfg(inventory_verus)]
verus! {
    proof fn coverage_unknown_without_lines(unresolved: usize)
        ensures coverage_state(0, unresolved) == AttributionCoverageState::Unknown,
    {
        assert(coverage_state(0, unresolved) == AttributionCoverageState::Unknown);
    }

    proof fn unresolved_line_is_partial(observed: usize, unresolved: usize)
        requires 0 < observed, 0 < unresolved,
        ensures coverage_state(observed, unresolved) == AttributionCoverageState::Partial,
    {
        assert(coverage_state(observed, unresolved) == AttributionCoverageState::Partial);
    }

    proof fn matched_observed_lines_are_complete(observed: usize)
        requires 0 < observed,
        ensures coverage_state(observed, 0) == AttributionCoverageState::Complete,
    {
        assert(coverage_state(observed, 0) == AttributionCoverageState::Complete);
    }
}
