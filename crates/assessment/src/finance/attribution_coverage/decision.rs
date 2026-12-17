#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::prices::p01::{Money, PriceError};

use super::{AttributionCoverageError, AttributionCoverageState, AttributionCurrencyTotals};

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(observed_lines: usize, unresolved_lines: usize) -> AttributionCoverageState[
        if observed_lines == 0 { 0 } else if unresolved_lines > 0 { 1 } else { 2 }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(state => ensures
    state == if observed_lines == 0 {
        AttributionCoverageState::Unknown
    } else if unresolved_lines > 0 {
        AttributionCoverageState::Partial
    } else {
        AttributionCoverageState::Complete
    },
    observed_lines == 0 ==> state == AttributionCoverageState::Unknown,
    observed_lines > 0 && unresolved_lines > 0 ==> state == AttributionCoverageState::Partial,
    observed_lines > 0 && unresolved_lines == 0 ==> state == AttributionCoverageState::Complete,
))]
pub(super) fn coverage_state(
    observed_lines: usize,
    unresolved_lines: usize,
) -> AttributionCoverageState {
    if observed_lines == 0 {
        AttributionCoverageState::Unknown
    } else if unresolved_lines > 0 {
        AttributionCoverageState::Partial
    } else {
        AttributionCoverageState::Complete
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.currency == totals.currency,
    result.is_ok() ==> result->Ok_0.observed.scaled_units() as int
        == totals.observed.scaled_units() as int + amount.scaled_units() as int,
    result.is_ok() && attributed ==> result->Ok_0.attributed.scaled_units() as int
        == totals.attributed.scaled_units() as int + amount.scaled_units() as int
        && result->Ok_0.unresolved == totals.unresolved,
    result.is_ok() && !attributed ==> result->Ok_0.unresolved.scaled_units() as int
        == totals.unresolved.scaled_units() as int + amount.scaled_units() as int
        && result->Ok_0.attributed == totals.attributed,
))]
pub(super) fn include_amount(
    totals: AttributionCurrencyTotals,
    amount: Money,
    attributed: bool,
) -> Result<AttributionCurrencyTotals, AttributionCoverageError> {
    if totals.currency != amount.currency() {
        return Err(AttributionCoverageError::Total(PriceError::CurrencyMismatch));
    }

    let observed = sum(totals.observed, amount)?;
    let attributed_total = if attributed {
        sum(totals.attributed, amount)?
    } else {
        totals.attributed
    };
    let unresolved_total = if attributed {
        totals.unresolved
    } else {
        sum(totals.unresolved, amount)?
    };

    Ok(AttributionCurrencyTotals {
        currency: totals.currency,
        attributed: attributed_total,
        unresolved: unresolved_total,
        observed,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.scaled_units() as int
        == total.scaled_units() as int + amount.scaled_units() as int,
    result.is_err() ==> result == Err(PriceError::Overflow),
))]
fn sum(total: Money, amount: Money) -> Result<Money, PriceError> {
    match total
        .scaled_units()
        .checked_add(amount.scaled_units())
    {
        Some(units) => Ok(Money::new(units, total.currency())),
        None => Err(PriceError::Overflow),
    }
}

#[cfg(inventory_verus)]
verus! {
    proof fn no_observations_are_unknown(unresolved_lines: usize)
        ensures coverage_state(0, unresolved_lines) == AttributionCoverageState::Unknown,
    {
        assert(coverage_state(0, unresolved_lines) == AttributionCoverageState::Unknown);
    }

    proof fn unresolved_observation_is_partial(observed_lines: usize, unresolved_lines: usize)
        requires 0 < observed_lines, 0 < unresolved_lines,
        ensures coverage_state(observed_lines, unresolved_lines) == AttributionCoverageState::Partial,
    {
        assert(coverage_state(observed_lines, unresolved_lines) == AttributionCoverageState::Partial);
    }

    proof fn fully_attributed_observations_are_complete(observed_lines: usize)
        requires 0 < observed_lines,
        ensures coverage_state(observed_lines, 0) == AttributionCoverageState::Complete,
    {
        assert(coverage_state(observed_lines, 0) == AttributionCoverageState::Complete);
    }
}
