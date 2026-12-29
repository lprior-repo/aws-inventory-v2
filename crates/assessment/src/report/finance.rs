use crate::finance::account_allocation::exact_signed_sum;
use crate::finance::annualized_cost::{
    Annualization, AnnualizationUnavailable, FxRate, ObservationWindow,
};
use crate::finance::attribution_coverage::{
    AttributionCoverage, AttributionCoverageState, AttributionCoverageTotals, BillKeyCoverage,
    attribution_state_for,
};
use crate::finance::bill::{BillCalculationStatus, BillEvidenceQualification, BillSourceEvidence};
use crate::finance::cost_trend::{
    CoverageEvidence, CoverageStatus, SourceCoverage, TrendScope, aggregate_trend,
};
use crate::finance::cur_line::BillingPeriod;
use crate::finance::gpu_sagemaker_spend::{
    ComputeProduct, ComputeServiceTotals, ComputeSpendAttribution, ComputeSpendKey,
    ComputeSpendSource,
};
use crate::maps::graph::SnapshotCoverage;
use crate::prices::p01::Money;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FinanceAttributionReport<'key> {
    pub(crate) state: AttributionCoverageState,
    pub(crate) observed_lines: usize,
    pub(crate) matched_lines: usize,
    pub(crate) unresolved_lines: usize,
    pub(crate) keys: Vec<FinanceAttributionKey<'key>>,
    pub(crate) totals: Vec<AttributionCoverageTotals>,
    pub(crate) compute_totals: Vec<FinanceComputeTotal>,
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
    pub(crate) product: Option<ComputeProduct>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct FinanceComputeTotal {
    pub(crate) currency: [u8; 3],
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
    AmountOverflow,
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
            FinanceAttributionReportErrorKind::AmountOverflow => {
                formatter.write_str("finance attribution amount arithmetic failed")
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
        let mut keys = reserved(coverage.key_totals().len())?;
        keys.extend(
            coverage
                .key_totals()
                .iter()
                .map(FinanceAttributionKey::from),
        );
        let source = report_source(coverage)?;
        Ok(FinanceAttributionReport {
            state: coverage.state(),
            observed_lines: coverage.evidence().observed_lines(),
            matched_lines: coverage.evidence().matched_lines(),
            unresolved_lines: coverage.evidence().unresolved_lines(),
            keys,
            totals,
            compute_totals: Vec::new(),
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

    pub fn from_compute_spend<'line, 'data>(
        spend: &ComputeServiceTotals<'line, 'data>,
    ) -> Result<FinanceAttributionReport<'line>, FinanceAttributionReportError> {
        let coverage = spend.attribution().ok_or_else(inconsistent_source)?;
        if coverage.observed_lines() == 0 || spend.line_count() != coverage.observed_lines() {
            return Err(inconsistent_source());
        }
        let mut keys: Vec<FinanceAttributionKey<'line>> = reserved(spend.totals().len())?;
        let mut files: Vec<(usize, FinanceSourceFile)> = Vec::new();
        let mut compute_totals = reserved(spend.totals().len())?;
        for total in spend.totals() {
            let mut source_amount = 0i128;
            let mut source_total = FinanceComputeTotal {
                currency: total.key().currency().code(),
                state: AttributionCoverageState::Unknown,
                observed_lines: 0,
                matched_lines: 0,
                unresolved_lines: 0,
                observed: 0,
                matched: 0,
                unresolved: 0,
            };
            for source in total.sources() {
                let matched = match source.attribution() {
                    ComputeSpendAttribution::Matched(_) => {
                        total.product() != ComputeProduct::Unclassified
                    }
                    ComputeSpendAttribution::Unresolved(_) => false,
                    ComputeSpendAttribution::NotProvided => return Err(inconsistent_source()),
                };
                source_amount = source_amount
                    .checked_add(source.amount().scaled_units())
                    .ok_or_else(amount_overflow)?;
                source_total.observed = source_total
                    .observed
                    .checked_add(source.amount().scaled_units())
                    .ok_or_else(amount_overflow)?;
                source_total.observed_lines = checked_report_count(source_total.observed_lines, 1)?;
                if matched {
                    source_total.matched = source_total
                        .matched
                        .checked_add(source.amount().scaled_units())
                        .ok_or_else(amount_overflow)?;
                    source_total.matched_lines =
                        checked_report_count(source_total.matched_lines, 1)?;
                } else {
                    source_total.unresolved = source_total
                        .unresolved
                        .checked_add(source.amount().scaled_units())
                        .ok_or_else(amount_overflow)?;
                    source_total.unresolved_lines =
                        checked_report_count(source_total.unresolved_lines, 1)?;
                }
                if keys
                    .last()
                    .is_some_and(|key| key.matches_compute_key(total.key(), total.product()))
                {
                    keys.last_mut()
                        .ok_or_else(inconsistent_source)?
                        .include_compute_source(source.amount(), matched)?;
                } else {
                    keys.push(FinanceAttributionKey::from_compute_source(
                        total.key(),
                        total.product(),
                        source.amount(),
                        matched,
                    ));
                }
                append_compute_source_file(&mut files, source)?;
            }
            if source_amount != total.spend().scaled_units() {
                return Err(inconsistent_source());
            }
            source_total.state = attribution_state_for(
                coverage.graph_coverage() == SnapshotCoverage::Complete,
                source_total.observed_lines,
                source_total.unresolved_lines,
            );
            source_total.observed = total.spend().scaled_units();
            compute_totals.push(source_total);
        }
        compute_totals.sort_unstable_by_key(|total| total.currency);
        let mut merged_compute_totals = reserved(compute_totals.len())?;
        for group in compute_totals.chunk_by(|left, right| left.currency == right.currency) {
            merged_compute_totals.push(merge_compute_currency(
                group,
                coverage.graph_coverage() == SnapshotCoverage::Complete,
            )?);
        }
        let mut observed_lines = 0usize;
        let mut matched_lines = 0usize;
        let mut unresolved_lines = 0usize;
        for key in &mut keys {
            observed_lines = checked_report_count(observed_lines, key.observed_lines)?;
            matched_lines = checked_report_count(matched_lines, key.matched_lines)?;
            unresolved_lines = checked_report_count(unresolved_lines, key.unresolved_lines)?;
            key.state = attribution_state_for(
                coverage.graph_coverage() == SnapshotCoverage::Complete,
                key.observed_lines,
                key.unresolved_lines,
            );
        }
        if observed_lines != coverage.observed_lines()
            || matched_lines != coverage.matched_lines()
            || unresolved_lines != coverage.unresolved_lines()
        {
            return Err(inconsistent_source());
        }
        files.sort_unstable_by_key(|(file_index, _)| *file_index);
        for (_, file) in &mut files {
            file.source_rows.sort_unstable();
            if file
                .source_rows
                .windows(2)
                .any(|rows| rows.first() == rows.last())
            {
                return Err(inconsistent_source());
            }
        }
        let mut source_files = reserved(files.len())?;
        source_files.extend(files.into_iter().map(|(_, file)| file));
        let state = attribution_state_for(
            coverage.graph_coverage() == SnapshotCoverage::Complete,
            observed_lines,
            unresolved_lines,
        );
        Ok(FinanceAttributionReport {
            state,
            observed_lines,
            matched_lines,
            unresolved_lines,
            keys,
            totals: Vec::new(),
            compute_totals: merged_compute_totals,
            source: FinanceAttributionSource::Reconciled {
                status: coverage.source_status(),
                qualification: coverage.source_qualification(),
                graph_coverage: coverage.graph_coverage(),
                provisional: coverage.is_provisional(),
                files: source_files,
            },
            graph_coverage: Some(coverage.graph_coverage()),
            complete_attribution: Some(
                state == AttributionCoverageState::Complete
                    && coverage.graph_coverage() == SnapshotCoverage::Complete,
            ),
            annualization: None,
        })
    }

    read_fields! {
        const_value state: AttributionCoverageState;
        const_value observed_lines: usize;
        const_value matched_lines: usize;
        const_value unresolved_lines: usize;
    }

    pub(crate) fn keys(&self) -> &[FinanceAttributionKey<'key>] {
        &self.keys
    }

    pub(crate) fn totals(&self) -> &[AttributionCoverageTotals] {
        &self.totals
    }

    read_fields! {
        const_value graph_coverage: Option<SnapshotCoverage>;
        const_value complete_attribution: Option<bool>;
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
    let mut evidence = reserved(coverage.key_totals().len())?;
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
    let mut periods = reserved(usize::from(months))?;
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
    fn from_compute_source(
        key: ComputeSpendKey<'a>,
        product: ComputeProduct,
        amount: Money,
        matched: bool,
    ) -> Self {
        let period = key.period();
        let amount = amount.scaled_units();
        Self {
            payer_account: key.payer_account(),
            usage_account: key.usage_account(),
            region: key.region(),
            service: key.service().as_str(),
            usage: key.usage(),
            product: Some(product),
            period_year: period.year(),
            period_month: period.month(),
            currency: key.currency().code(),
            resource_id: key.resource_id(),
            state: AttributionCoverageState::Unknown,
            observed_lines: 1,
            matched_lines: usize::from(matched),
            unresolved_lines: usize::from(!matched),
            observed: amount,
            matched: if matched { amount } else { 0 },
            unresolved: if matched { 0 } else { amount },
        }
    }

    fn matches_compute_key(&self, key: ComputeSpendKey<'_>, product: ComputeProduct) -> bool {
        let period = key.period();
        self.product == Some(product)
            && self.payer_account == key.payer_account()
            && self.usage_account == key.usage_account()
            && self.region == key.region()
            && self.service == key.service().as_str()
            && self.usage == key.usage()
            && self.period_year == period.year()
            && self.period_month == period.month()
            && self.currency == key.currency().code()
            && self.resource_id == key.resource_id()
    }

    fn include_compute_source(
        &mut self,
        amount: Money,
        matched: bool,
    ) -> Result<(), FinanceAttributionReportError> {
        let amount = amount.scaled_units();
        self.observed = self
            .observed
            .checked_add(amount)
            .ok_or_else(amount_overflow)?;
        self.observed_lines = checked_report_count(self.observed_lines, 1)?;
        if matched {
            self.matched = self
                .matched
                .checked_add(amount)
                .ok_or_else(amount_overflow)?;
            self.matched_lines = checked_report_count(self.matched_lines, 1)?;
        } else {
            self.unresolved = self
                .unresolved
                .checked_add(amount)
                .ok_or_else(amount_overflow)?;
            self.unresolved_lines = checked_report_count(self.unresolved_lines, 1)?;
        }
        Ok(())
    }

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
            product: None,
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
        let mut files = reserved(bill.source_evidence().len())?;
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
    let mut source_rows = reserved(rows.len())?;
    source_rows.extend_from_slice(rows);
    Ok(FinanceSourceFile {
        checksum: evidence.content_checksum(),
        source_rows,
    })
}

fn append_compute_source_file(
    files: &mut Vec<(usize, FinanceSourceFile)>,
    source: &ComputeSpendSource<'_>,
) -> Result<(), FinanceAttributionReportError> {
    let file_index = source.source_file_index().ok_or_else(inconsistent_source)?;
    let row_number = source.source_row_number().ok_or_else(inconsistent_source)?;
    let checksum = source.source_checksum().ok_or_else(inconsistent_source)?;
    if let Some((_, file)) = files
        .iter_mut()
        .find(|(candidate, _)| *candidate == file_index)
    {
        if file.checksum != checksum {
            return Err(inconsistent_source());
        }
        file.source_rows
            .try_reserve(1)
            .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
        file.source_rows.push(row_number);
        return Ok(());
    }
    files
        .try_reserve(1)
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
    let mut source_rows = Vec::new();
    source_rows
        .try_reserve(1)
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
    source_rows.push(row_number);
    files.push((
        file_index,
        FinanceSourceFile {
            checksum,
            source_rows,
        },
    ));
    Ok(())
}

fn merge_compute_currency(
    group: &[FinanceComputeTotal],
    complete_graph: bool,
) -> Result<FinanceComputeTotal, FinanceAttributionReportError> {
    let first = group.first().ok_or_else(inconsistent_source)?;
    if group.len() > crate::finance::cur_line::MAX_CUR_BATCH_ROWS {
        return Err(inconsistent_source());
    }
    let observed_lines = group.iter().try_fold(0, |sum, total| {
        checked_report_count(sum, total.observed_lines)
    })?;
    let matched_lines = group.iter().try_fold(0, |sum, total| {
        checked_report_count(sum, total.matched_lines)
    })?;
    let unresolved_lines = group.iter().try_fold(0, |sum, total| {
        checked_report_count(sum, total.unresolved_lines)
    })?;
    Ok(FinanceComputeTotal {
        currency: first.currency,
        state: attribution_state_for(complete_graph, observed_lines, unresolved_lines),
        observed_lines,
        matched_lines,
        unresolved_lines,
        observed: exact_signed_sum(group.iter().map(|total| total.observed))
            .ok_or_else(amount_overflow)?,
        matched: exact_signed_sum(group.iter().map(|total| total.matched))
            .ok_or_else(amount_overflow)?,
        unresolved: exact_signed_sum(group.iter().map(|total| total.unresolved))
            .ok_or_else(amount_overflow)?,
    })
}

fn reserved<T>(capacity: usize) -> Result<Vec<T>, FinanceAttributionReportError> {
    crate::try_vec_exact(
        capacity,
        report_error(FinanceAttributionReportErrorKind::Allocation),
    )
}

fn checked_report_count(left: usize, right: usize) -> Result<usize, FinanceAttributionReportError> {
    left.checked_add(right).ok_or_else(amount_overflow)
}

fn inconsistent_source() -> FinanceAttributionReportError {
    report_error(FinanceAttributionReportErrorKind::InconsistentSourceEvidence)
}

fn amount_overflow() -> FinanceAttributionReportError {
    report_error(FinanceAttributionReportErrorKind::AmountOverflow)
}

fn report_error(kind: FinanceAttributionReportErrorKind) -> FinanceAttributionReportError {
    FinanceAttributionReportError { kind }
}

#[cfg(test)]
mod tests {
    use super::{
        AttributionCoverageState, FinanceAttributionReportError, FinanceComputeTotal,
        merge_compute_currency,
    };

    fn total(amount: i128) -> FinanceComputeTotal {
        FinanceComputeTotal {
            currency: *b"USD",
            state: AttributionCoverageState::Unknown,
            observed_lines: 1,
            matched_lines: 0,
            unresolved_lines: 1,
            observed: amount,
            matched: 0,
            unresolved: amount,
        }
    }

    #[test]
    fn compute_currency_total_is_independent_of_signed_prefix_order()
    -> Result<(), FinanceAttributionReportError> {
        let max = i128::MAX;
        for amounts in [
            [max, 1, -max],
            [max, -max, 1],
            [1, max, -max],
            [1, -max, max],
            [-max, max, 1],
            [-max, 1, max],
        ] {
            let group = amounts.map(total);
            let merged = merge_compute_currency(&group, true)?;
            assert_eq!(
                (merged.observed, merged.matched, merged.unresolved),
                (1, 0, 1)
            );
            assert_eq!(
                (
                    merged.observed_lines,
                    merged.matched_lines,
                    merged.unresolved_lines
                ),
                (3, 0, 3)
            );
        }
        assert!(merge_compute_currency(&[total(max), total(1)], true).is_err());
        Ok(())
    }
}
