#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::finance::bill::BillKey;
use crate::prices::p01::decision::checked_sum;
use crate::prices::p01::{Currency, Money, PriceError};

pub(super) use state::{amount_totals_conserve, line_counts_conserve};

use super::{AttributionCoverageError, AttributionCoverageEvidence, BillKeyCoverage};

#[path = "decision/state.rs"]
mod state;
pub use state::{AttributionCoverageState, attribution_state_for, coverage_state};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttributionCoverageTotals {
    pub(super) state: AttributionCoverageState,
    pub(super) evidence: AttributionCoverageEvidence,
    pub(super) currency: Currency,
    pub(super) observed: Money,
    pub(super) matched: Money,
    pub(super) unresolved: Money,
}

impl AttributionCoverageTotals {
    pub const fn state(&self) -> AttributionCoverageState {
        self.state
    }

    pub const fn evidence(&self) -> AttributionCoverageEvidence {
        self.evidence
    }

    pub const fn currency(&self) -> Currency {
        self.currency
    }

    pub const fn observed(&self) -> Money {
        self.observed
    }

    pub const fn matched(&self) -> Money {
        self.matched
    }

    pub const fn unresolved(&self) -> Money {
        self.unresolved
    }
}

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

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    key_totals_conserve(key),
    ensures currency_totals_conserve(result, graph_complete),
))]
fn first_currency_total(
    key: BillKeyCoverage<'_>,
    graph_complete: bool,
) -> AttributionCoverageTotals {
    AttributionCoverageTotals {
        state: attribution_state_for(
            graph_complete,
            key.evidence.observed_lines,
            key.evidence.unresolved_lines,
        ),
        evidence: key.evidence,
        currency: key.observed.currency(),
        observed: key.observed,
        matched: key.matched,
        unresolved: key.unresolved,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    currency_totals_conserve(total, graph_complete),
    key_totals_conserve(key),
    total.currency == key.observed.currency(),
    ensures result.is_ok() ==> currency_totals_conserve(result->Ok_0, graph_complete),
    ensures result.is_ok() ==> result->Ok_0.observed.scaled_units() as int
        == total.observed.scaled_units() as int + key.observed.scaled_units() as int,
    ensures result.is_ok() ==> result->Ok_0.matched.scaled_units() as int
        == total.matched.scaled_units() as int + key.matched.scaled_units() as int,
    ensures result.is_ok() ==> result->Ok_0.unresolved.scaled_units() as int
        == total.unresolved.scaled_units() as int + key.unresolved.scaled_units() as int,
    ensures result.is_ok() ==> result->Ok_0.evidence.observed_lines
        == total.evidence.observed_lines + key.evidence.observed_lines,
    ensures result.is_ok() ==> result->Ok_0.evidence.matched_lines
        == total.evidence.matched_lines + key.evidence.matched_lines,
    ensures result.is_ok() ==> result->Ok_0.evidence.unresolved_lines
        == total.evidence.unresolved_lines + key.evidence.unresolved_lines,
))]
fn include_currency_total(
    total: AttributionCoverageTotals,
    key: BillKeyCoverage<'_>,
    graph_complete: bool,
) -> Result<AttributionCoverageTotals, AttributionCoverageError> {
    let evidence = AttributionCoverageEvidence {
        observed_lines: total
            .evidence
            .observed_lines
            .checked_add(key.evidence.observed_lines)
            .ok_or(AttributionCoverageError::InconsistentReport)?,
        matched_lines: total
            .evidence
            .matched_lines
            .checked_add(key.evidence.matched_lines)
            .ok_or(AttributionCoverageError::InconsistentReport)?,
        unresolved_lines: total
            .evidence
            .unresolved_lines
            .checked_add(key.evidence.unresolved_lines)
            .ok_or(AttributionCoverageError::InconsistentReport)?,
    };
    Ok(AttributionCoverageTotals {
        state: attribution_state_for(
            graph_complete,
            evidence.observed_lines,
            evidence.unresolved_lines,
        ),
        evidence,
        currency: total.currency,
        observed: sum(total.observed, key.observed)?,
        matched: sum(total.matched, key.matched)?,
        unresolved: sum(total.unresolved, key.unresolved)?,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    forall|i: int| 0 <= i < keys@.len() ==> key_totals_conserve(keys@[i]),
    ensures result.is_ok() ==> forall|i: int| 0 <= i < result->Ok_0@.len()
        ==> currency_totals_conserve(result->Ok_0@[i], graph_complete),
))]
pub(super) fn aggregate_totals(
    keys: &[BillKeyCoverage<'_>],
    graph_complete: bool,
) -> Result<Vec<AttributionCoverageTotals>, AttributionCoverageError> {
    let mut totals: Vec<AttributionCoverageTotals> = Vec::new();
    let mut key_index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant key_index <= keys.len(),
        invariant forall|i: int| 0 <= i < totals@.len()
            ==> currency_totals_conserve(totals@[i], graph_complete),
        decreases keys.len() - key_index,
    ))]
    while key_index < keys.len() {
        let key = *keys
            .get(key_index)
            .ok_or(AttributionCoverageError::InconsistentReport)?;
        let currency = key.observed.currency();
        let mut total_index = 0usize;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant total_index <= totals.len(),
            decreases totals.len() - total_index,
        ))]
        while total_index < totals.len()
            && totals
                .get(total_index)
                .is_some_and(|total| total.currency != currency)
        {
            total_index = total_index
                .checked_add(1)
                .ok_or(AttributionCoverageError::InconsistentReport)?;
        }
        if total_index < totals.len() {
            let total = *totals
                .get(total_index)
                .ok_or(AttributionCoverageError::InconsistentReport)?;
            let updated = include_currency_total(total, key, graph_complete)?;
            *totals
                .get_mut(total_index)
                .ok_or(AttributionCoverageError::InconsistentReport)? = updated;
        } else {
            totals
                .try_reserve(1)
                .map_err(|_| AttributionCoverageError::AllocationFailure)?;
            totals.push(first_currency_total(key, graph_complete));
        }
        key_index = key_index
            .checked_add(1)
            .ok_or(AttributionCoverageError::InconsistentReport)?;
    }
    Ok(totals)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.scaled_units() as int
        == total.scaled_units() as int + amount.scaled_units() as int,
    result.is_ok() ==> result->Ok_0.currency() == total.currency(),
))]
fn sum(total: Money, amount: Money) -> Result<Money, AttributionCoverageError> {
    if total.currency() != amount.currency() {
        return Err(AttributionCoverageError::Amount(
            PriceError::CurrencyMismatch,
        ));
    }
    let units = checked_sum(
        total.scaled_units(),
        amount.scaled_units(),
        PriceError::Overflow,
    )
    .map_err(AttributionCoverageError::Amount)?;
    Ok(Money::new(units, total.currency()))
}

#[cfg(inventory_verus)]
verus! {
    pub(super) open spec fn key_totals_conserve(key: BillKeyCoverage<'_>) -> bool {
        key.matched.units() as int + key.unresolved.units() as int == key.observed.units() as int
            && key.evidence.matched_lines as int + key.evidence.unresolved_lines as int
                == key.evidence.observed_lines as int
            && key.observed.denomination() == key.matched.denomination()
            && key.observed.denomination() == key.unresolved.denomination()
    }

    pub(super) open spec fn currency_totals_conserve(
        total: AttributionCoverageTotals,
        graph_complete: bool,
    ) -> bool {
        total.matched.units() as int + total.unresolved.units() as int
            == total.observed.units() as int
            && total.evidence.matched_lines as int + total.evidence.unresolved_lines as int
                == total.evidence.observed_lines as int
            && total.observed.denomination() == total.currency
            && total.matched.denomination() == total.currency
            && total.unresolved.denomination() == total.currency
            && (total.evidence.observed_lines == 0
                ==> total.state == AttributionCoverageState::Unknown)
            && (total.evidence.observed_lines > 0
                && (!graph_complete || total.evidence.unresolved_lines > 0)
                ==> total.state == AttributionCoverageState::Partial)
            && (graph_complete && total.evidence.observed_lines > 0
                && total.evidence.unresolved_lines == 0
                ==> total.state == AttributionCoverageState::Complete)
    }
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

    proof fn all_matched_first_line_complete_and_totals_reconcile(
        key: BillKey<'_>,
        amount: Money,
        result: BillKeyCoverage<'_>,
    )
        requires
            result == first_line(key, amount, true),
        ensures
            coverage_state(
                result.evidence.observed_lines,
                result.evidence.unresolved_lines,
            ) == AttributionCoverageState::Complete,
            result.evidence.matched_lines == result.evidence.observed_lines,
            result.evidence.unresolved_lines == 0,
            amount_totals_conserve(
                result.matched.scaled_units(),
                result.unresolved.scaled_units(),
                result.observed.scaled_units(),
            ),
            line_counts_conserve(
                result.evidence.matched_lines,
                result.evidence.unresolved_lines,
                result.evidence.observed_lines,
            ),
    {
        assert(result.evidence.observed_lines == 1);
        assert(result.evidence.matched_lines == 1);
        assert(result.evidence.unresolved_lines == 0);
        assert(result.matched == amount);
        assert(result.unresolved.scaled_units() == 0);
        assert(result.observed == amount);
        assert(coverage_state(1, 0) == AttributionCoverageState::Complete);
        assert(amount_totals_conserve(
            result.matched.scaled_units(),
            result.unresolved.scaled_units(),
            result.observed.scaled_units(),
        ));
        assert(line_counts_conserve(1, 0, 1));
    }

    proof fn all_matched_lines_complete_and_totals_reconcile(
        totals: BillKeyCoverage<'_>,
        amount: Money,
        result: BillKeyCoverage<'_>,
    )
        requires
            totals.evidence.observed_lines > 0,
            totals.evidence.matched_lines == totals.evidence.observed_lines,
            totals.evidence.unresolved_lines == 0,
            amount_totals_conserve(
                totals.matched.scaled_units(),
                totals.unresolved.scaled_units(),
                totals.observed.scaled_units(),
            ),
            line_counts_conserve(
                totals.evidence.matched_lines,
                totals.evidence.unresolved_lines,
                totals.evidence.observed_lines,
            ),
            include_line(totals, amount, true) == Ok(result),
        ensures
            coverage_state(
                result.evidence.observed_lines,
                result.evidence.unresolved_lines,
            ) == AttributionCoverageState::Complete,
            result.evidence.matched_lines == result.evidence.observed_lines,
            result.evidence.unresolved_lines == 0,
            amount_totals_conserve(
                result.matched.scaled_units(),
                result.unresolved.scaled_units(),
                result.observed.scaled_units(),
            ),
            line_counts_conserve(
                result.evidence.matched_lines,
                result.evidence.unresolved_lines,
                result.evidence.observed_lines,
            ),
    {
        assert(result.evidence.observed_lines == totals.evidence.observed_lines + 1);
        assert(result.evidence.matched_lines == totals.evidence.matched_lines + 1);
        assert(result.evidence.unresolved_lines == totals.evidence.unresolved_lines);
        assert(result.matched.scaled_units() as int
            == totals.matched.scaled_units() as int + amount.scaled_units() as int);
        assert(result.unresolved == totals.unresolved);
        assert(result.observed.scaled_units() as int
            == totals.observed.scaled_units() as int + amount.scaled_units() as int);
        assert(totals.matched.scaled_units() as int + totals.unresolved.scaled_units() as int
            == totals.observed.scaled_units() as int);
        assert(totals.evidence.matched_lines as int + totals.evidence.unresolved_lines as int
            == totals.evidence.observed_lines as int);
        assert(coverage_state(
            result.evidence.observed_lines,
            result.evidence.unresolved_lines,
        ) == AttributionCoverageState::Complete);
        assert(amount_totals_conserve(
            result.matched.scaled_units(),
            result.unresolved.scaled_units(),
            result.observed.scaled_units(),
        ));
        assert(line_counts_conserve(
            result.evidence.matched_lines,
            result.evidence.unresolved_lines,
            result.evidence.observed_lines,
        ));
    }

    proof fn unresolved_first_line_partial_and_totals_reconcile(
        key: BillKey<'_>,
        amount: Money,
        result: BillKeyCoverage<'_>,
    )
        requires
            result == first_line(key, amount, false),
        ensures
            coverage_state(
                result.evidence.observed_lines,
                result.evidence.unresolved_lines,
            ) == AttributionCoverageState::Partial,
            coverage_state(
                result.evidence.observed_lines,
                result.evidence.unresolved_lines,
            ) != AttributionCoverageState::Complete,
            amount_totals_conserve(
                result.matched.scaled_units(),
                result.unresolved.scaled_units(),
                result.observed.scaled_units(),
            ),
            line_counts_conserve(
                result.evidence.matched_lines,
                result.evidence.unresolved_lines,
                result.evidence.observed_lines,
            ),
    {
        assert(result.evidence.observed_lines == 1);
        assert(result.evidence.matched_lines == 0);
        assert(result.evidence.unresolved_lines == 1);
        assert(result.matched.scaled_units() == 0);
        assert(result.unresolved == amount);
        assert(result.observed == amount);
        assert(coverage_state(1, 1) == AttributionCoverageState::Partial);
        assert(amount_totals_conserve(
            result.matched.scaled_units(),
            result.unresolved.scaled_units(),
            result.observed.scaled_units(),
        ));
        assert(line_counts_conserve(0, 1, 1));
    }

    proof fn any_unresolved_line_partial_and_never_complete(
        totals: BillKeyCoverage<'_>,
        amount: Money,
        result: BillKeyCoverage<'_>,
    )
        requires
            amount_totals_conserve(
                totals.matched.scaled_units(),
                totals.unresolved.scaled_units(),
                totals.observed.scaled_units(),
            ),
            line_counts_conserve(
                totals.evidence.matched_lines,
                totals.evidence.unresolved_lines,
                totals.evidence.observed_lines,
            ),
            include_line(totals, amount, false) == Ok(result),
        ensures
            result.evidence.unresolved_lines > 0,
            coverage_state(
                result.evidence.observed_lines,
                result.evidence.unresolved_lines,
            ) == AttributionCoverageState::Partial,
            coverage_state(
                result.evidence.observed_lines,
                result.evidence.unresolved_lines,
            ) != AttributionCoverageState::Complete,
            amount_totals_conserve(
                result.matched.scaled_units(),
                result.unresolved.scaled_units(),
                result.observed.scaled_units(),
            ),
            line_counts_conserve(
                result.evidence.matched_lines,
                result.evidence.unresolved_lines,
                result.evidence.observed_lines,
            ),
    {
        assert(result.evidence.observed_lines == totals.evidence.observed_lines + 1);
        assert(result.evidence.matched_lines == totals.evidence.matched_lines);
        assert(result.evidence.unresolved_lines == totals.evidence.unresolved_lines + 1);
        assert(result.matched == totals.matched);
        assert(result.unresolved.scaled_units() as int
            == totals.unresolved.scaled_units() as int + amount.scaled_units() as int);
        assert(result.observed.scaled_units() as int
            == totals.observed.scaled_units() as int + amount.scaled_units() as int);
        assert(totals.matched.scaled_units() as int + totals.unresolved.scaled_units() as int
            == totals.observed.scaled_units() as int);
        assert(totals.evidence.matched_lines as int + totals.evidence.unresolved_lines as int
            == totals.evidence.observed_lines as int);
        assert(coverage_state(
            result.evidence.observed_lines,
            result.evidence.unresolved_lines,
        ) == AttributionCoverageState::Partial);
        assert(amount_totals_conserve(
            result.matched.scaled_units(),
            result.unresolved.scaled_units(),
            result.observed.scaled_units(),
        ));
        assert(line_counts_conserve(
            result.evidence.matched_lines,
            result.evidence.unresolved_lines,
            result.evidence.observed_lines,
        ));
    }
}
