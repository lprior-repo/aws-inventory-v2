#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::finance::cur2_adapter::{Cur2Line, MAX_CUR2_ROWS};
use crate::finance::resource_identity::{CurResourceIdentity, normalize_cur_line};
use crate::prices::p01::{Currency, Money, PriceError};
use thiserror::Error;

mod decision;
#[cfg(kani)]
mod proofs;

pub const MAX_ATTRIBUTION_COVERAGE_LINES: usize = MAX_CUR2_ROWS;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum AttributionCoverageState {
    #[cfg_attr(flux, flux::variant(AttributionCoverageState[0]))]
    Unknown,
    #[cfg_attr(flux, flux::variant(AttributionCoverageState[1]))]
    Partial,
    #[cfg_attr(flux, flux::variant(AttributionCoverageState[2]))]
    Complete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(observed: int, attributed: int, unresolved: int))]
#[cfg_attr(flux, flux::invariant(observed == attributed + unresolved))]
#[cfg_attr(flux, flux::invariant(0 <= attributed && attributed <= observed))]
#[cfg_attr(flux, flux::invariant(0 <= unresolved && unresolved <= observed))]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttributionCoverageEvidence {
    #[cfg_attr(flux, flux::field(usize[observed]))]
    observed_lines: usize,
    #[cfg_attr(flux, flux::field(usize[attributed]))]
    attributed_lines: usize,
    #[cfg_attr(flux, flux::field(usize[unresolved]))]
    unresolved_lines: usize,
}

impl AttributionCoverageEvidence {
    pub const fn observed_lines(self) -> usize {
        self.observed_lines
    }

    pub const fn attributed_lines(self) -> usize {
        self.attributed_lines
    }

    pub const fn unresolved_lines(self) -> usize {
        self.unresolved_lines
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttributionCurrencyTotals {
    currency: Currency,
    attributed: Money,
    unresolved: Money,
    observed: Money,
}

impl AttributionCurrencyTotals {
    pub const fn currency(self) -> Currency {
        self.currency
    }

    pub const fn attributed(self) -> Money {
        self.attributed
    }

    pub const fn unresolved(self) -> Money {
        self.unresolved
    }

    pub const fn observed(self) -> Money {
        self.observed
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributionCoverage {
    state: AttributionCoverageState,
    evidence: AttributionCoverageEvidence,
    currency_totals: Option<Vec<AttributionCurrencyTotals>>,
}

impl AttributionCoverage {
    pub const fn state(&self) -> AttributionCoverageState {
        self.state
    }

    pub const fn evidence(&self) -> &AttributionCoverageEvidence {
        &self.evidence
    }

    pub fn currency_totals(&self) -> Option<&[AttributionCurrencyTotals]> {
        self.currency_totals.as_deref()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AttributionCoverageError {
    #[error("CUR2 export has more than {MAX_ATTRIBUTION_COVERAGE_LINES} rows")]
    TooManyLines,
    #[error("could not reserve space for attribution coverage totals")]
    AllocationFailure,
    #[error("could not aggregate attribution coverage totals: {0}")]
    Total(#[from] PriceError),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.evidence.observed_lines == lines.len(),
    result.is_ok() ==> result->Ok_0.evidence.attributed_lines as int
        + result->Ok_0.evidence.unresolved_lines as int == lines.len() as int,
    result.is_ok() ==> result->Ok_0.state == decision::coverage_state(
        result->Ok_0.evidence.observed_lines, result->Ok_0.evidence.unresolved_lines,
    ),
    result.is_ok() ==> (lines.len() == 0) == result->Ok_0.currency_totals.is_none(),
))]
pub fn assess_attribution_coverage(
    lines: &[Cur2Line<'_>],
) -> Result<AttributionCoverage, AttributionCoverageError> {
    if lines.len() > MAX_ATTRIBUTION_COVERAGE_LINES {
        return Err(AttributionCoverageError::TooManyLines);
    }

    let mut evidence = AttributionCoverageEvidence::default();
    let mut currency_totals: Vec<AttributionCurrencyTotals> = Vec::new();

    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= lines.len(),
            evidence.observed_lines == index,
            evidence.attributed_lines as int + evidence.unresolved_lines as int == index as int,
        decreases lines.len() - index,
    ))]
    while index < lines.len() {
        let Some(line) = lines.get(index) else {
            return Err(AttributionCoverageError::TooManyLines);
        };
        evidence.observed_lines += 1;
        let amount = line.amount();
        let attributed = matches!(
            normalize_cur_line(line.normalized()),
            CurResourceIdentity::Matched(_)
        );
        if attributed {
            evidence.attributed_lines += 1;
        } else {
            evidence.unresolved_lines += 1;
        }

        if let Some(totals) = currency_totals
            .iter_mut()
            .find(|totals| totals.currency == amount.currency())
        {
            *totals = decision::include_amount(*totals, amount, attributed)?;
        } else {
            currency_totals
                .try_reserve(1)
                .map_err(|_| AttributionCoverageError::AllocationFailure)?;
            let zero = Money::new(0, amount.currency());
            let initial = AttributionCurrencyTotals {
                currency: amount.currency(),
                attributed: zero,
                unresolved: zero,
                observed: zero,
            };
            currency_totals.push(decision::include_amount(initial, amount, attributed)?);
        }
        index += 1;
    }

    let state = decision::coverage_state(evidence.observed_lines, evidence.unresolved_lines);
    let currency_totals = if evidence.observed_lines == 0 {
        None
    } else {
        Some(currency_totals)
    };

    Ok(AttributionCoverage {
        state,
        evidence,
        currency_totals,
    })
}
