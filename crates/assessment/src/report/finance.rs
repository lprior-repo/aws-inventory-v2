use crate::finance::annualized_cost::{
    Annualization, AnnualizationUnavailable, FxRate, ObservationWindow,
};
use crate::finance::attribution_coverage::{
    AttributionCoverage, AttributionCoverageEvidence, AttributionCoverageState,
    AttributionCoverageTotals, BillKeyCoverage,
};
use crate::finance::bill::{BillCalculationStatus, BillEvidenceQualification, BillSourceEvidence};
use crate::finance::cost_trend::{
    CoverageEvidence, CoverageStatus, SourceCoverage, TrendScope, aggregate_trend,
};
use crate::finance::cur_line::BillingPeriod;
use crate::maps::graph::SnapshotCoverage;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinanceAttributionReport<'key> {
    pub(crate) state: AttributionCoverageState,
    pub(crate) evidence: AttributionCoverageEvidence,
    pub(crate) keys: Vec<FinanceAttributionKey<'key>>,
    pub(crate) totals: Vec<AttributionCoverageTotals>,
    pub(crate) source: FinanceAttributionSource,
    pub(crate) graph_coverage: Option<SnapshotCoverage>,
    pub(crate) complete_attribution: Option<bool>,
    annualization: Option<Annualization<'key>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FinanceAttributionKey<'a> {
    pub(crate) payer_account: &'a str,
    pub(crate) usage_account: Option<&'a str>,
    pub(crate) region: &'a str,
    pub(crate) service: &'a str,
    pub(crate) usage: &'a str,
    pub(crate) period_year: u16,
    pub(crate) period_month: u8,
    pub(crate) currency: [u8; 3],
    pub(crate) resource_id: Option<&'a str>,
    pub(crate) state: AttributionCoverageState,
    pub(crate) observed_lines: usize,
    pub(crate) matched_lines: usize,
    pub(crate) unresolved_lines: usize,
    pub(crate) observed: i128,
    pub(crate) matched: i128,
    pub(crate) unresolved: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum FinanceAttributionSource {
    Reconciled {
        status: BillCalculationStatus,
        qualification: BillEvidenceQualification,
        graph_coverage: SnapshotCoverage,
        provisional: bool,
        files: Vec<FinanceSourceFile>,
    },
    ObservedEmpty {
        file_id: String,
        checksum: [u8; 32],
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FinanceSourceFile {
    pub(crate) checksum: [u8; 32],
    pub(crate) source_rows: Vec<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FinanceAttributionReportError {
    kind: FinanceAttributionReportErrorKind,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum FinanceAttributionReportErrorKind {
    Allocation,
    Arithmetic,
    InconsistentSourceEvidence,
    ObservedTrend,
}

impl Display for FinanceAttributionReportError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.kind {
            FinanceAttributionReportErrorKind::Allocation => {
                formatter.write_str("unable to allocate finance attribution report")
            }
            FinanceAttributionReportErrorKind::Arithmetic => {
                formatter.write_str("finance attribution aggregate arithmetic failed")
            }
            FinanceAttributionReportErrorKind::InconsistentSourceEvidence => {
                formatter.write_str("finance attribution source evidence is inconsistent")
            }
            FinanceAttributionReportErrorKind::ObservedTrend => {
                formatter.write_str("unable to aggregate observed finance cost trend")
            }
        }
    }
}

impl Error for FinanceAttributionReportError {}

impl<'key> FinanceAttributionReport<'key> {
    pub fn from_coverage<'source, 'rows, 'line>(
        coverage: &AttributionCoverage<'source, 'rows, 'line>,
    ) -> Result<FinanceAttributionReport<'line>, FinanceAttributionReportError> {
        let totals = coverage
            .totals()
            .map_err(|_| report_error(FinanceAttributionReportErrorKind::Arithmetic))?;
        let mut keys = Vec::new();
        keys.try_reserve_exact(coverage.key_totals().len())
            .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
        keys.extend(
            coverage
                .key_totals()
                .iter()
                .map(FinanceAttributionKey::from),
        );
        let source = report_source(coverage)?;
        Ok(FinanceAttributionReport {
            state: coverage.state(),
            evidence: coverage.evidence(),
            keys,
            totals,
            source,
            graph_coverage: coverage.graph_coverage(),
            complete_attribution: coverage.is_complete_attribution(),
            annualization: None,
        })
    }

    pub fn from_coverage_with_annualization<'source, 'rows, 'line>(
        coverage: &AttributionCoverage<'source, 'rows, 'line>,
        window: ObservationWindow<'line>,
        fx: FxRate<'_>,
    ) -> Result<FinanceAttributionReport<'line>, FinanceAttributionReportError> {
        let mut report = Self::from_coverage(coverage)?;
        report.annualization = Some(annualize_observed_coverage(coverage, window, fx)?);
        Ok(report)
    }

    pub const fn state(&self) -> AttributionCoverageState {
        self.state
    }

    pub const fn observed_lines(&self) -> usize {
        self.evidence.observed_lines()
    }

    pub const fn matched_lines(&self) -> usize {
        self.evidence.matched_lines()
    }

    pub const fn unresolved_lines(&self) -> usize {
        self.evidence.unresolved_lines()
    }

    pub(crate) fn keys(&self) -> &[FinanceAttributionKey<'key>] {
        &self.keys
    }

    pub(crate) fn totals(&self) -> &[AttributionCoverageTotals] {
        &self.totals
    }

    pub const fn graph_coverage(&self) -> Option<SnapshotCoverage> {
        self.graph_coverage
    }

    pub const fn complete_attribution(&self) -> Option<bool> {
        self.complete_attribution
    }

    pub fn annualization(&self) -> Option<&Annualization<'key>> {
        self.annualization.as_ref()
    }

    pub(crate) fn source(&self) -> &FinanceAttributionSource {
        &self.source
    }
}

fn annualize_observed_coverage<'source, 'rows, 'line>(
    coverage: &AttributionCoverage<'source, 'rows, 'line>,
    window: ObservationWindow<'line>,
    fx: FxRate<'_>,
) -> Result<Annualization<'line>, FinanceAttributionReportError> {
    let Some(months) = window.months() else {
        return Ok(Annualization::Unavailable(
            AnnualizationUnavailable::InvalidWindow,
        ));
    };
    let Some(bill) = coverage.source_bill() else {
        return Ok(Annualization::Unavailable(
            AnnualizationUnavailable::EmptyTrend,
        ));
    };
    let periods = observed_periods(window, months)?;
    let mut evidence = Vec::new();
    evidence
        .try_reserve_exact(coverage.key_totals().len())
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
    for total in coverage.key_totals() {
        let key = total.key();
        let period = key.period();
        if !periods.iter().any(|requested| {
            requested.year() == period.year() && requested.month() == period.month()
        }) {
            continue;
        }
        let counts = total.evidence();
        let scope = TrendScope::new(
            key.payer_account(),
            key.usage_account(),
            key.region(),
            key.service(),
            key.usage(),
            key.resource_id(),
            key.currency(),
        );
        let status = if counts.observed_lines() > 0 && counts.unresolved_lines() == 0 {
            CoverageStatus::Complete
        } else {
            CoverageStatus::Partial
        };
        evidence.push(CoverageEvidence::new(scope, period, status));
    }
    let trend = aggregate_trend(bill, &periods, &SourceCoverage::new(&evidence))
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::ObservedTrend))?;
    Ok(trend.annualize(&window, &fx))
}

fn observed_periods<'a>(
    window: ObservationWindow<'a>,
    months: u8,
) -> Result<Vec<BillingPeriod<'a>>, FinanceAttributionReportError> {
    let mut periods = Vec::new();
    periods
        .try_reserve_exact(usize::from(months))
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
    for offset in 0..months {
        let month_index = u32::from(window.start().year())
            .checked_mul(12)
            .and_then(|value| {
                let start_month = window.start().month();
                start_month
                    .checked_sub(1)
                    .and_then(|month| value.checked_add(u32::from(month)))
            })
            .and_then(|value| value.checked_add(u32::from(offset)))
            .ok_or_else(|| report_error(FinanceAttributionReportErrorKind::ObservedTrend))?;
        let year = month_index
            .checked_div(12)
            .and_then(|year| u16::try_from(year).ok())
            .ok_or_else(|| report_error(FinanceAttributionReportErrorKind::ObservedTrend))?;
        let month = month_index
            .checked_rem(12)
            .and_then(|remainder| remainder.checked_add(1))
            .and_then(|month| u8::try_from(month).ok())
            .ok_or_else(|| report_error(FinanceAttributionReportErrorKind::ObservedTrend))?;
        periods.push(BillingPeriod {
            raw: "",
            year,
            month,
        });
    }
    Ok(periods)
}

impl<'a> FinanceAttributionKey<'a> {
    fn from(total: &BillKeyCoverage<'a>) -> Self {
        let key = total.key();
        let evidence = total.evidence();
        let period = key.period();
        Self {
            payer_account: key.payer_account(),
            usage_account: key.usage_account(),
            region: key.region(),
            service: key.service(),
            usage: key.usage(),
            period_year: period.year(),
            period_month: period.month(),
            currency: key.currency().code(),
            resource_id: key.resource_id(),
            state: total.state(),
            observed_lines: evidence.observed_lines(),
            matched_lines: evidence.matched_lines(),
            unresolved_lines: evidence.unresolved_lines(),
            observed: total.observed().scaled_units(),
            matched: total.matched().scaled_units(),
            unresolved: total.unresolved().scaled_units(),
        }
    }
}

fn report_source<'source, 'rows, 'line>(
    coverage: &AttributionCoverage<'source, 'rows, 'line>,
) -> Result<FinanceAttributionSource, FinanceAttributionReportError> {
    if let Some(bill) = coverage.source_bill() {
        let mut files = Vec::new();
        files
            .try_reserve_exact(bill.source_evidence().len())
            .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
        for index in 0..bill.source_evidence().len() {
            let (evidence, rows) = bill.source_rows(index).ok_or_else(|| {
                report_error(FinanceAttributionReportErrorKind::InconsistentSourceEvidence)
            })?;
            files.push(source_file(evidence, rows)?);
        }
        return Ok(FinanceAttributionSource::Reconciled {
            status: bill.status(),
            qualification: bill.evidence_qualification(),
            graph_coverage: coverage.graph_coverage().ok_or_else(|| {
                report_error(FinanceAttributionReportErrorKind::InconsistentSourceEvidence)
            })?,
            provisional: coverage.is_provisional().ok_or_else(|| {
                report_error(FinanceAttributionReportErrorKind::InconsistentSourceEvidence)
            })?,
            files,
        });
    }
    let file = coverage.observed_empty_file().ok_or_else(|| {
        report_error(FinanceAttributionReportErrorKind::InconsistentSourceEvidence)
    })?;
    let checksum = coverage.observed_empty_checksum().ok_or_else(|| {
        report_error(FinanceAttributionReportErrorKind::InconsistentSourceEvidence)
    })?;
    let mut file_id = String::new();
    file_id
        .try_reserve_exact(file.file_id().len())
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
    file_id.push_str(file.file_id());
    Ok(FinanceAttributionSource::ObservedEmpty { file_id, checksum })
}

fn source_file(
    evidence: &BillSourceEvidence,
    rows: &[usize],
) -> Result<FinanceSourceFile, FinanceAttributionReportError> {
    if rows.len() != evidence.source_row_count() {
        return Err(report_error(
            FinanceAttributionReportErrorKind::InconsistentSourceEvidence,
        ));
    }
    let mut source_rows = Vec::new();
    source_rows
        .try_reserve_exact(rows.len())
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
    source_rows.extend_from_slice(rows);
    Ok(FinanceSourceFile {
        checksum: evidence.content_checksum(),
        source_rows,
    })
}

fn report_error(kind: FinanceAttributionReportErrorKind) -> FinanceAttributionReportError {
    FinanceAttributionReportError { kind }
}
