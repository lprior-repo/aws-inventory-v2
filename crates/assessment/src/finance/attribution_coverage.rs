#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

use crate::finance::bill::{
    BillCalculationStatus, BillEvidenceQualification, BillFile, BillKey, BillReconciliation,
    BillSourceEvidence, MAX_BILL_LINES,
};
use crate::finance::cur_attribution::{Attribution, AttributionReport};
use crate::maps::graph::SnapshotCoverage;
use crate::prices::p01::{Money, PriceError};
use thiserror::Error;

mod decision;

pub const MAX_ATTRIBUTION_COVERAGE_LINES: usize = MAX_BILL_LINES;

pub use decision::{AttributionCoverageState, AttributionCoverageTotals};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttributionCoverageEvidence {
    observed_lines: usize,
    matched_lines: usize,
    unresolved_lines: usize,
}

impl AttributionCoverageEvidence {
    pub const fn observed_lines(self) -> usize {
        self.observed_lines
    }

    pub const fn matched_lines(self) -> usize {
        self.matched_lines
    }

    pub const fn unresolved_lines(self) -> usize {
        self.unresolved_lines
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillKeyCoverage<'bill> {
    key: BillKey<'bill>,
    state: AttributionCoverageState,
    evidence: AttributionCoverageEvidence,
    matched: Money,
    unresolved: Money,
    observed: Money,
}

impl<'bill> BillKeyCoverage<'bill> {
    pub const fn key(self) -> BillKey<'bill> {
        self.key
    }

    pub const fn state(self) -> AttributionCoverageState {
        self.state
    }

    pub const fn evidence(self) -> AttributionCoverageEvidence {
        self.evidence
    }

    pub const fn matched(self) -> Money {
        self.matched
    }

    pub const fn unresolved(self) -> Money {
        self.unresolved
    }

    pub const fn observed(self) -> Money {
        self.observed
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug)]
pub enum AttributionCoverageInput<'source, 'bill: 'source, 'rows, 'line, 'snapshot> {
    Reconciled(&'source AttributionReport<'bill, 'line, 'snapshot>),
    ObservedEmpty(&'source BillFile<'rows, 'line>),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributionCoverageSource<'source, 'rows, 'line> {
    Reconciled(&'source BillReconciliation<'source, 'line>),
    ObservedEmpty(&'source BillFile<'rows, 'line>),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttributionCoverage<'source, 'rows, 'line> {
    state: AttributionCoverageState,
    evidence: AttributionCoverageEvidence,
    key_totals: Vec<BillKeyCoverage<'line>>,
    source: AttributionCoverageSource<'source, 'rows, 'line>,
    graph_coverage: Option<SnapshotCoverage>,
    complete_attribution: Option<bool>,
}

impl<'source, 'rows, 'line> AttributionCoverage<'source, 'rows, 'line> {
    pub const fn state(&self) -> AttributionCoverageState {
        self.state
    }

    pub const fn evidence(&self) -> AttributionCoverageEvidence {
        self.evidence
    }

    pub fn key_totals(&self) -> &[BillKeyCoverage<'line>] {
        &self.key_totals
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => requires
        forall|i: int| 0 <= i < self.key_totals@.len()
            ==> decision::key_totals_conserve(self.key_totals@[i]),
        ensures result.is_ok() ==> forall|i: int| 0 <= i < result->Ok_0@.len()
            ==> decision::currency_totals_conserve(result->Ok_0@[i]),
    ))]
    pub fn totals(&self) -> Result<Vec<AttributionCoverageTotals>, AttributionCoverageError> {
        let mut totals = decision::aggregate_totals(&self.key_totals)?;
        if self.graph_coverage == Some(SnapshotCoverage::Partial) {
            for total in &mut totals {
                if total.evidence().observed_lines() > 0 {
                    total.state = AttributionCoverageState::Partial;
                }
            }
        }
        Ok(totals)
    }

    pub const fn source(&self) -> AttributionCoverageSource<'source, 'rows, 'line> {
        self.source
    }

    pub const fn source_bill(&self) -> Option<&'source BillReconciliation<'source, 'line>> {
        match self.source {
            AttributionCoverageSource::Reconciled(bill) => Some(bill),
            AttributionCoverageSource::ObservedEmpty(_) => None,
        }
    }

    pub const fn observed_empty_file(&self) -> Option<&'source BillFile<'rows, 'line>> {
        match self.source {
            AttributionCoverageSource::Reconciled(_) => None,
            AttributionCoverageSource::ObservedEmpty(file) => Some(file),
        }
    }

    pub const fn observed_empty_file_id(&self) -> Option<&'source str> {
        match self.source {
            AttributionCoverageSource::Reconciled(_) => None,
            AttributionCoverageSource::ObservedEmpty(file) => Some(file.file_id()),
        }
    }

    pub const fn observed_empty_checksum(&self) -> Option<[u8; 32]> {
        match self.source {
            AttributionCoverageSource::Reconciled(_) => None,
            AttributionCoverageSource::ObservedEmpty(file) => Some(file.content_checksum()),
        }
    }

    pub fn source_evidence(&self) -> Option<&'source [BillSourceEvidence]> {
        self.source_bill().map(BillReconciliation::source_evidence)
    }

    pub fn source_status(&self) -> Option<BillCalculationStatus> {
        self.source_bill().map(BillReconciliation::status)
    }

    pub fn source_qualification(&self) -> Option<BillEvidenceQualification> {
        self.source_bill()
            .map(BillReconciliation::evidence_qualification)
    }

    pub const fn graph_coverage(&self) -> Option<SnapshotCoverage> {
        self.graph_coverage
    }

    pub const fn is_complete_attribution(&self) -> Option<bool> {
        self.complete_attribution
    }

    pub const fn is_provisional(&self) -> Option<bool> {
        match self.source {
            AttributionCoverageSource::Reconciled(_) => Some(true),
            AttributionCoverageSource::ObservedEmpty(_) => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AttributionCoverageError {
    #[error("bill reconciliation has more than {MAX_ATTRIBUTION_COVERAGE_LINES} contributions")]
    TooManyLines,
    #[error("an observed-empty coverage input contains normalized bill lines")]
    ObservedEmptyHasLines,
    #[error("attribution report counts or bill reconciliation totals are inconsistent")]
    InconsistentReport,
    #[error("could not reserve space for attribution coverage totals")]
    AllocationFailure,
    #[error("attribution coverage arithmetic failed: {0}")]
    Amount(#[from] PriceError),
}

#[cfg_attr(inventory_verus, verus_verify)]
pub fn assess_attribution_coverage<'source, 'bill: 'source, 'rows, 'line, 'snapshot>(
    input: AttributionCoverageInput<'source, 'bill, 'rows, 'line, 'snapshot>,
) -> Result<AttributionCoverage<'source, 'rows, 'line>, AttributionCoverageError> {
    match input {
        AttributionCoverageInput::Reconciled(report) => assess_reconciled_report(report),
        AttributionCoverageInput::ObservedEmpty(file) => assess_observed_empty(file),
    }
}

fn assess_observed_empty<'source, 'rows, 'line>(
    file: &'source BillFile<'rows, 'line>,
) -> Result<AttributionCoverage<'source, 'rows, 'line>, AttributionCoverageError> {
    if !file.lines().is_empty() || !file.source_row_numbers().is_empty() {
        return Err(AttributionCoverageError::ObservedEmptyHasLines);
    }
    Ok(AttributionCoverage {
        state: decision::coverage_state(0, 0),
        evidence: AttributionCoverageEvidence::default(),
        key_totals: Vec::new(),
        source: AttributionCoverageSource::ObservedEmpty(file),
        graph_coverage: None,
        complete_attribution: None,
    })
}

fn assess_reconciled_report<'source, 'bill: 'source, 'rows, 'line, 'snapshot>(
    report: &'source AttributionReport<'bill, 'line, 'snapshot>,
) -> Result<AttributionCoverage<'source, 'rows, 'line>, AttributionCoverageError> {
    let lines = report.contributions();
    if lines.len() > MAX_ATTRIBUTION_COVERAGE_LINES {
        return Err(AttributionCoverageError::TooManyLines);
    }
    if !report_counts_match(report, lines.len()) || report.source_bill().line_count() != lines.len()
    {
        return Err(AttributionCoverageError::InconsistentReport);
    }

    let (evidence, mut key_totals) = aggregate_lines(lines)?;
    if !coverage_totals_reconcile(&key_totals, evidence)
        || !bill_totals_match(report.source_bill(), &key_totals)
        || evidence.matched_lines != report.matched_count()
        || evidence.unresolved_lines != report.unresolved_count()
    {
        return Err(AttributionCoverageError::InconsistentReport);
    }
    let graph_coverage = report.graph_coverage();
    let state = if evidence.observed_lines > 0 && graph_coverage == SnapshotCoverage::Partial {
        AttributionCoverageState::Partial
    } else {
        decision::coverage_state(evidence.observed_lines, evidence.unresolved_lines)
    };
    if report.is_complete_attribution() != (state == AttributionCoverageState::Complete) {
        return Err(AttributionCoverageError::InconsistentReport);
    }
    set_key_states(&mut key_totals, graph_coverage);

    Ok(AttributionCoverage {
        state,
        evidence,
        key_totals,
        source: AttributionCoverageSource::Reconciled(report.source_bill()),
        graph_coverage: Some(graph_coverage),
        complete_attribution: (evidence.observed_lines > 0)
            .then_some(report.is_complete_attribution()),
    })
}

fn aggregate_lines<'line, 'bill>(
    lines: &[crate::finance::cur_attribution::AttributedContribution<'bill, 'line, '_>],
) -> Result<(AttributionCoverageEvidence, Vec<BillKeyCoverage<'line>>), AttributionCoverageError> {
    let mut evidence = AttributionCoverageEvidence::default();
    let mut key_totals = Vec::new();
    for line in lines {
        let matched = matches!(line.attribution(), Attribution::Matched(_));
        evidence = count_line(evidence, matched)?;
        append_line_total(&mut key_totals, line.key(), line.amount(), matched)?;
    }
    Ok((evidence, key_totals))
}

fn append_line_total<'line>(
    key_totals: &mut Vec<BillKeyCoverage<'line>>,
    key: BillKey<'line>,
    amount: Money,
    matched: bool,
) -> Result<(), AttributionCoverageError> {
    if let Some(totals) = key_totals.last_mut()
        && totals.key == key
    {
        *totals = decision::include_line(*totals, amount, matched)?;
    } else {
        key_totals
            .try_reserve(1)
            .map_err(|_| AttributionCoverageError::AllocationFailure)?;
        key_totals.push(decision::first_line(key, amount, matched));
    }
    Ok(())
}

fn set_key_states(key_totals: &mut [BillKeyCoverage<'_>], graph_coverage: SnapshotCoverage) {
    for totals in key_totals {
        totals.state =
            if totals.evidence.observed_lines > 0 && graph_coverage == SnapshotCoverage::Partial {
                AttributionCoverageState::Partial
            } else {
                decision::coverage_state(
                    totals.evidence.observed_lines,
                    totals.evidence.unresolved_lines,
                )
            };
    }
}

fn count_line(
    evidence: AttributionCoverageEvidence,
    matched: bool,
) -> Result<AttributionCoverageEvidence, AttributionCoverageError> {
    let observed_lines = evidence
        .observed_lines
        .checked_add(1)
        .ok_or(AttributionCoverageError::InconsistentReport)?;
    let matched_lines = if matched {
        evidence
            .matched_lines
            .checked_add(1)
            .ok_or(AttributionCoverageError::InconsistentReport)?
    } else {
        evidence.matched_lines
    };
    let unresolved_lines = if matched {
        evidence.unresolved_lines
    } else {
        evidence
            .unresolved_lines
            .checked_add(1)
            .ok_or(AttributionCoverageError::InconsistentReport)?
    };
    Ok(AttributionCoverageEvidence {
        observed_lines,
        matched_lines,
        unresolved_lines,
    })
}

fn report_counts_match(report: &AttributionReport<'_, '_, '_>, line_count: usize) -> bool {
    report.line_count() == line_count
        && report
            .matched_count()
            .checked_add(report.unresolved_count())
            == Some(line_count)
        && report.is_complete_attribution()
            == (line_count > 0
                && report.unresolved_count() == 0
                && report.graph_coverage() == SnapshotCoverage::Complete)
}

fn coverage_totals_reconcile(
    totals: &[BillKeyCoverage<'_>],
    expected: AttributionCoverageEvidence,
) -> bool {
    let Some(counts) = totals.iter().try_fold(
        (0usize, 0usize, 0usize),
        |(observed, matched, unresolved), total| {
            if !decision::amount_totals_conserve(
                total.matched.scaled_units(),
                total.unresolved.scaled_units(),
                total.observed.scaled_units(),
            ) || !decision::line_counts_conserve(
                total.evidence.matched_lines,
                total.evidence.unresolved_lines,
                total.evidence.observed_lines,
            ) || total.observed.currency() != total.key.currency()
            {
                return None;
            }
            Some((
                observed.checked_add(total.evidence.observed_lines)?,
                matched.checked_add(total.evidence.matched_lines)?,
                unresolved.checked_add(total.evidence.unresolved_lines)?,
            ))
        },
    ) else {
        return false;
    };
    counts
        == (
            expected.observed_lines,
            expected.matched_lines,
            expected.unresolved_lines,
        )
}

fn bill_totals_match(
    bill: &BillReconciliation<'_, '_>,
    key_totals: &[BillKeyCoverage<'_>],
) -> bool {
    if bill.line_count() == 0 {
        return key_totals.is_empty() && bill.totals().is_empty();
    }
    let mut expected = bill.totals().iter();
    for totals in key_totals {
        let Some(total) = expected.next() else {
            return false;
        };
        if total.key() != totals.key || total.net() != totals.observed {
            return false;
        }
    }
    expected.next().is_none()
}
