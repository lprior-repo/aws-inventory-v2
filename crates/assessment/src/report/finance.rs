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
    CoverageEvidence, CoverageStatus, SourceCoverage, TrendScope, TrendScopeInput, aggregate_trend,
};
use crate::finance::cur_line::BillingPeriod;
use crate::finance::gpu_sagemaker_spend::{
    ComputeProduct, ComputeServiceTotals, ComputeSpendAttribution, ComputeSpendKey,
    ComputeSpendSource,
};
use crate::maps::graph::SnapshotCoverage;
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
        report.annualization = Some(annualize_observed_coverage(coverage, &window, &fx)?);
        Ok(report)
    }

    pub fn from_compute_spend<'line, 'data>(
        spend: &ComputeServiceTotals<'line, 'data>,
    ) -> Result<FinanceAttributionReport<'line>, FinanceAttributionReportError> {
        let coverage = spend.attribution().ok_or_else(inconsistent_source)?;
        if coverage.observed_lines() == 0 || spend.line_count() != coverage.observed_lines() {
            return Err(inconsistent_source());
        }
        let complete_graph = coverage.graph_coverage() == SnapshotCoverage::Complete;
        let (keys, files) = collect_compute_totals(spend, complete_graph)?;
        let compute_totals = compute_currency_totals(&keys, complete_graph)?;
        let (observed_lines, matched_lines, unresolved_lines) =
            sum_compute_total_counts(&compute_totals)?;
        if observed_lines != coverage.observed_lines()
            || matched_lines != coverage.matched_lines()
            || unresolved_lines != coverage.unresolved_lines()
        {
            return Err(inconsistent_source());
        }
        let source_files = finalize_compute_source_files(files)?;
        let state = attribution_state_for(complete_graph, observed_lines, unresolved_lines);
        Ok(FinanceAttributionReport {
            state,
            observed_lines,
            matched_lines,
            unresolved_lines,
            keys,
            totals: Vec::new(),
            compute_totals,
            source: FinanceAttributionSource::Reconciled {
                status: coverage.source_status(),
                qualification: coverage.source_qualification(),
                graph_coverage: coverage.graph_coverage(),
                provisional: coverage.is_provisional(),
                files: source_files,
            },
            graph_coverage: Some(coverage.graph_coverage()),
            complete_attribution: Some(state == AttributionCoverageState::Complete),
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

    #[must_use]
    pub fn annualization(&self) -> Option<&Annualization<'key>> {
        self.annualization.as_ref()
    }

    pub(crate) fn source(&self) -> &FinanceAttributionSource {
        &self.source
    }
}

fn annualize_observed_coverage<'source, 'rows, 'line>(
    coverage: &AttributionCoverage<'source, 'rows, 'line>,
    window: &ObservationWindow<'line>,
    fx: &FxRate<'_>,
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
        let scope = TrendScope::new(TrendScopeInput {
            payer_account: key.payer_account(),
            usage_account: key.usage_account(),
            region: key.region(),
            service: key.service(),
            usage: key.usage(),
            resource_id: key.resource_id(),
            currency: key.currency(),
        });
        let status = if total.state() == AttributionCoverageState::Complete {
            CoverageStatus::Complete
        } else {
            CoverageStatus::Partial
        };
        evidence.push(CoverageEvidence::new(scope, period, status));
    }
    let trend = aggregate_trend(bill, &periods, &SourceCoverage::new(&evidence))
        .map_err(|_| report_error(FinanceAttributionReportErrorKind::ObservedTrend))?;
    Ok(trend.annualize(window, fx))
}

fn observed_periods<'a>(
    window: &ObservationWindow<'a>,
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
    fn from_compute_total(
        key: &ComputeSpendKey<'a>,
        product: ComputeProduct,
        total: &FinanceComputeTotal,
    ) -> Self {
        let period = key.period();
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
            state: total.state,
            observed_lines: total.observed_lines,
            matched_lines: total.matched_lines,
            unresolved_lines: total.unresolved_lines,
            observed: total.observed,
            matched: total.matched,
            unresolved: total.unresolved,
        }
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

type ComputeTotals<'line> = (
    Vec<FinanceAttributionKey<'line>>,
    Vec<(usize, FinanceSourceFile)>,
);

fn collect_compute_totals<'line, 'data>(
    spend: &ComputeServiceTotals<'line, 'data>,
    complete_graph: bool,
) -> Result<ComputeTotals<'line>, FinanceAttributionReportError> {
    let mut keys = reserved(spend.totals().len())?;
    let mut files = Vec::new();
    for total in spend.totals() {
        let currency = total.key().currency().code();
        append_compute_total_sources(&mut files, total.sources(), currency)?;
        let source_total = exact_compute_total_for_total(total, currency, complete_graph)?;
        keys.push(FinanceAttributionKey::from_compute_total(
            &total.key(),
            total.product(),
            &source_total,
        ));
    }
    Ok((keys, files))
}

fn append_compute_total_sources(
    files: &mut Vec<(usize, FinanceSourceFile)>,
    sources: &[ComputeSpendSource<'_>],
    currency: [u8; 3],
) -> Result<(), FinanceAttributionReportError> {
    for source in sources {
        if matches!(source.attribution(), ComputeSpendAttribution::NotProvided)
            || source.amount().currency().code() != currency
        {
            return Err(inconsistent_source());
        }
        append_compute_source_file(files, source)?;
    }
    Ok(())
}

fn exact_compute_total_for_total(
    total: &crate::finance::gpu_sagemaker_spend::ComputeSpendTotal<'_, '_>,
    currency: [u8; 3],
    complete_graph: bool,
) -> Result<FinanceComputeTotal, FinanceAttributionReportError> {
    let source_total =
        exact_compute_source_amounts(total.sources(), currency, complete_graph, |source| {
            (
                source.amount().scaled_units(),
                compute_source_is_matched(source, total.product()),
            )
        })?;
    if source_total.observed != total.spend().scaled_units()
        || total.spend().currency().code() != currency
    {
        return Err(inconsistent_source());
    }
    Ok(source_total)
}

fn sum_compute_total_counts(
    totals: &[FinanceComputeTotal],
) -> Result<(usize, usize, usize), FinanceAttributionReportError> {
    let mut observed_lines = 0usize;
    let mut matched_lines = 0usize;
    let mut unresolved_lines = 0usize;
    for total in totals {
        observed_lines = checked_report_count(observed_lines, total.observed_lines)?;
        matched_lines = checked_report_count(matched_lines, total.matched_lines)?;
        unresolved_lines = checked_report_count(unresolved_lines, total.unresolved_lines)?;
    }
    Ok((observed_lines, matched_lines, unresolved_lines))
}

fn finalize_compute_source_files(
    mut files: Vec<(usize, FinanceSourceFile)>,
) -> Result<Vec<FinanceSourceFile>, FinanceAttributionReportError> {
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
    Ok(source_files)
}

fn compute_source_is_matched(source: &ComputeSpendSource<'_>, product: ComputeProduct) -> bool {
    product != ComputeProduct::Unclassified
        && matches!(source.attribution(), ComputeSpendAttribution::Matched(_))
}

fn exact_compute_source_amounts<T>(
    sources: &[T],
    currency: [u8; 3],
    complete_graph: bool,
    classify: impl Fn(&T) -> (i128, bool),
) -> Result<FinanceComputeTotal, FinanceAttributionReportError> {
    if sources.len() > crate::finance::cur_line::MAX_CUR_BATCH_ROWS {
        return Err(inconsistent_source());
    }
    let matched_lines = sources.iter().filter(|source| classify(source).1).count();
    let unresolved_lines = sources
        .len()
        .checked_sub(matched_lines)
        .ok_or_else(inconsistent_source)?;
    let partition = |matched| {
        sources
            .iter()
            .map(&classify)
            .filter_map(move |(amount, is_match)| (is_match == matched).then_some(amount))
    };
    exact_compute_total(
        currency,
        complete_graph,
        (matched_lines, unresolved_lines),
        partition(true),
        partition(false),
    )
}

fn exact_compute_total(
    currency: [u8; 3],
    complete_graph: bool,
    (matched_lines, unresolved_lines): (usize, usize),
    matched: impl Iterator<Item = i128>,
    unresolved: impl Iterator<Item = i128>,
) -> Result<FinanceComputeTotal, FinanceAttributionReportError> {
    let observed_lines = checked_report_count(matched_lines, unresolved_lines)?;
    let inner_matched = if matched_lines == 0 {
        0
    } else {
        exact_signed_sum(matched).ok_or_else(amount_overflow)?
    };
    let inner_unresolved = if unresolved_lines == 0 {
        0
    } else {
        exact_signed_sum(unresolved).ok_or_else(amount_overflow)?
    };
    // Each partition must fit on its own, even when their net is representable.
    let observed = match (matched_lines, unresolved_lines) {
        (0, _) => inner_unresolved,
        (_, 0) => inner_matched,
        _ => exact_signed_sum([inner_matched, inner_unresolved].into_iter())
            .ok_or_else(amount_overflow)?,
    };
    Ok(FinanceComputeTotal {
        currency,
        state: attribution_state_for(complete_graph, observed_lines, unresolved_lines),
        observed_lines,
        matched_lines,
        unresolved_lines,
        observed,
        matched: inner_matched,
        unresolved: inner_unresolved,
    })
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

fn compute_currency_totals(
    keys: &[FinanceAttributionKey<'_>],
    complete_graph: bool,
) -> Result<Vec<FinanceComputeTotal>, FinanceAttributionReportError> {
    // Sort borrowed keys, not the report's ordered keys or copies of their amounts.
    let mut pending: Vec<&FinanceAttributionKey<'_>> = reserved(keys.len())?;
    pending.extend(keys);
    pending.sort_unstable_by_key(|key| key.currency);
    let mut totals = Vec::new();
    for group in pending.chunk_by(|left, right| left.currency == right.currency) {
        totals
            .try_reserve(1)
            .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
        totals.push(merge_compute_currency(group, complete_graph)?);
    }
    Ok(totals)
}

fn merge_compute_currency(
    group: &[&FinanceAttributionKey<'_>],
    complete_graph: bool,
) -> Result<FinanceComputeTotal, FinanceAttributionReportError> {
    let first = group.first().ok_or_else(inconsistent_source)?;
    if group.len() > crate::finance::cur_line::MAX_CUR_BATCH_ROWS {
        return Err(inconsistent_source());
    }
    let mut matched_lines = 0;
    let mut unresolved_lines = 0;
    for key in group {
        matched_lines = checked_report_count(matched_lines, key.matched_lines)?;
        unresolved_lines = checked_report_count(unresolved_lines, key.unresolved_lines)?;
    }
    exact_compute_total(
        first.currency,
        complete_graph,
        (matched_lines, unresolved_lines),
        group.iter().map(|key| key.matched),
        group.iter().map(|key| key.unresolved),
    )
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
mod compute_source_tests {
    use super::{
        AttributionCoverageState, ComputeProduct, FinanceAttributionKey, FinanceAttributionReport,
        FinanceAttributionReportError, FinanceAttributionSource, FinanceComputeTotal,
        SnapshotCoverage, amount_overflow, compute_currency_totals, exact_compute_source_amounts,
        merge_compute_currency,
    };
    use crate::finance::cur2_adapter::Cur2ExportRow;
    use crate::finance::gpu_sagemaker_spend::aggregate_reconciled_gpu_sagemaker;
    use crate::maps::graph::{CanonicalGraph, SnapshotEvidence};
    use inventory_core::catalog::runtime::RuntimeCatalog;
    use std::error::Error;

    fn source_total(
        rows: &[(i128, bool)],
        complete_graph: bool,
    ) -> Result<FinanceComputeTotal, FinanceAttributionReportError> {
        exact_compute_source_amounts(rows, *b"USD", complete_graph, |row| *row)
    }

    fn key((amount, matched): (i128, bool)) -> FinanceAttributionKey<'static> {
        FinanceAttributionKey {
            payer_account: "123456789012",
            usage_account: None,
            region: "us-east-1",
            service: "AmazonEC2",
            usage: "BoxUsage:p3.2xlarge",
            product: Some(ComputeProduct::Ec2Gpu),
            period_year: 2026,
            period_month: 1,
            currency: *b"USD",
            resource_id: None,
            state: if matched {
                AttributionCoverageState::Complete
            } else {
                AttributionCoverageState::Partial
            },
            observed_lines: 1,
            matched_lines: usize::from(matched),
            unresolved_lines: usize::from(!matched),
            observed: amount,
            matched: if matched { amount } else { 0 },
            unresolved: if matched { 0 } else { amount },
        }
    }

    fn permutations([a, b, c]: [i128; 3]) -> [[i128; 3]; 6] {
        [
            [a, b, c],
            [a, c, b],
            [b, a, c],
            [b, c, a],
            [c, a, b],
            [c, b, a],
        ]
    }

    #[test]
    fn compute_source_partitions_use_final_signed_sums() -> Result<(), FinanceAttributionReportError>
    {
        for (amounts, net) in [
            ([i128::MAX, 1, -i128::MAX], 1),
            ([i128::MAX, 1, -1], i128::MAX),
            ([i128::MIN, -1, 1], i128::MIN),
        ] {
            for order in permutations(amounts) {
                for matched in [false, true] {
                    let rows = order.map(|amount| (amount, matched));
                    let total = source_total(&rows, true)?;
                    assert_eq!(
                        (total.observed, total.matched, total.unresolved),
                        if matched {
                            (net, net, 0)
                        } else {
                            (net, 0, net)
                        }
                    );
                    assert_eq!(
                        (
                            total.observed_lines,
                            total.matched_lines,
                            total.unresolved_lines
                        ),
                        if matched { (3, 3, 0) } else { (3, 0, 3) }
                    );
                    assert_eq!(
                        total.state,
                        if matched {
                            AttributionCoverageState::Complete
                        } else {
                            AttributionCoverageState::Partial
                        }
                    );
                    let keys = rows.map(key);
                    assert_eq!(merge_compute_currency(&keys.each_ref(), true)?, total);
                }
            }
        }
        Ok(())
    }

    #[test]
    fn mixed_partitions_keep_counts_and_cancellation_separate()
    -> Result<(), FinanceAttributionReportError> {
        let mixed = source_total(&[(i128::MIN, true), (-1, false), (1, true)], true)?;
        assert_eq!(
            (mixed.observed, mixed.matched, mixed.unresolved),
            (i128::MIN, i128::MIN + 1, -1)
        );
        for [a, b, c] in permutations([i128::MIN, -1, 1]) {
            for [x, y, z] in permutations([i128::MAX, 1, -1]) {
                let rows = [
                    (a, true),
                    (x, false),
                    (b, true),
                    (y, false),
                    (c, true),
                    (z, false),
                ];
                let total = source_total(&rows, true)?;
                assert_eq!(
                    (total.observed, total.matched, total.unresolved),
                    (-1, i128::MIN, i128::MAX)
                );
                assert_eq!(
                    (
                        total.observed_lines,
                        total.matched_lines,
                        total.unresolved_lines
                    ),
                    (6, 3, 3)
                );
                assert_eq!(total.state, AttributionCoverageState::Partial);
                let keys = rows.map(key);
                assert_eq!(merge_compute_currency(&keys.each_ref(), true)?, total);
            }
        }
        Ok(())
    }

    #[test]
    fn final_overflow_is_rejected_at_each_key_and_currency_boundary() {
        for (limit, step, offset) in [(i128::MAX, 1, -1), (i128::MIN, -1, 1)] {
            for matched in [false, true] {
                // The opposite partition may bring the net back in range, but
                // cannot repair an out-of-range matched or unresolved amount.
                let partition = [(limit, matched), (step, matched), (offset, !matched)];
                let observed = [(limit, matched), (step, !matched)];
                assert_eq!(source_total(&partition, true), Err(amount_overflow()));
                assert_eq!(source_total(&observed, true), Err(amount_overflow()));
                assert_eq!(
                    merge_compute_currency(&partition.map(key).each_ref(), true),
                    Err(amount_overflow())
                );
                assert_eq!(
                    merge_compute_currency(&observed.map(key).each_ref(), true),
                    Err(amount_overflow())
                );
            }
        }
    }

    #[test]
    fn partial_graph_never_promotes_fully_matched_keys_or_currencies()
    -> Result<(), FinanceAttributionReportError> {
        let total = source_total(&[(i128::MIN, true), (-1, true), (1, true)], false)?;
        assert_eq!(total.state, AttributionCoverageState::Partial);
        assert_eq!(
            (total.matched, total.matched_lines, total.unresolved_lines),
            (i128::MIN, 3, 0)
        );
        let mut eur = key((1, true));
        eur.currency = *b"EUR";
        let keys = [key((i128::MIN, true)), eur, key((-1, true)), key((1, true))];
        let totals = compute_currency_totals(&keys, false)?;
        let [next_eur, usd] = totals.as_slice() else {
            return Err(super::inconsistent_source());
        };
        assert_eq!(
            (next_eur.currency, next_eur.matched, next_eur.state),
            (*b"EUR", 1, AttributionCoverageState::Partial)
        );
        assert_eq!(*usd, total);
        Ok(())
    }

    #[test]
    fn compute_report_preserves_alias_sources_and_incomplete_links() -> Result<(), Box<dyn Error>> {
        let catalog =
            RuntimeCatalog::from_bytes(include_bytes!("../../../../catalog/aws-api.catalog"))?;
        let graph = CanonicalGraph::from_snapshot(&SnapshotEvidence {
            coverage: SnapshotCoverage::Partial,
            nodes: &[],
            edges: &[],
            evidence: &[],
        })?;
        let index = graph.neighborhood_index(&[])?;
        let row = |row_number, service, amount| Cur2ExportRow {
            bedrock_model: None,
            row_number,
            line_item_type: Some("Usage"),
            reservation_arn: None,
            bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
            payer_account: Some("123456789012"),
            usage_account: Some("123456789012"),
            region: Some("us-east-1"),
            service: Some(service),
            usage: Some("BoxUsage:p3.2xlarge"),
            usage_start: Some("2026-01-05T12:30:00Z"),
            usage_end: Some("2026-01-05T13:30:00Z"),
            usage_amount: Some("1"),
            amount: Some(amount),
            currency: Some("USD"),
            resource_id: Some("i-0123456789abcdef0"),
        };
        let rows = [
            row(
                1,
                "Amazon Elastic Compute Cloud",
                "-17014118346046923173168730371.5884105728",
            ),
            row(2, "Amazon Elastic Compute Cloud - Compute", "-0.0000000001"),
            row(3, "AmazonEC2", "0.0000000001"),
        ];
        let spend =
            aggregate_reconciled_gpu_sagemaker("compute-alias", &rows, &catalog, &graph, &index)?;
        let report = FinanceAttributionReport::from_compute_spend(&spend)?;
        assert_eq!(report.graph_coverage(), Some(SnapshotCoverage::Partial));
        assert_eq!(report.complete_attribution(), Some(false));
        assert_eq!(report.state(), AttributionCoverageState::Partial);
        assert_eq!(
            (
                report.observed_lines(),
                report.matched_lines(),
                report.unresolved_lines()
            ),
            (3, 0, 3)
        );
        let [key] = report.keys() else {
            return Err("expected one normalized compute key".into());
        };
        assert_eq!(
            (key.product, key.service, key.currency),
            (Some(ComputeProduct::Ec2Gpu), "AmazonEC2", *b"USD")
        );
        assert_eq!(
            (key.observed, key.matched, key.unresolved),
            (i128::MIN, 0, i128::MIN)
        );
        assert_eq!(key.state, AttributionCoverageState::Partial);
        assert_eq!(
            (key.observed_lines, key.matched_lines, key.unresolved_lines),
            (3, 0, 3)
        );
        let [total] = report.compute_totals.as_slice() else {
            return Err("expected one compute currency".into());
        };
        assert_eq!(
            (total.observed, total.matched, total.unresolved),
            (i128::MIN, 0, i128::MIN)
        );
        let FinanceAttributionSource::Reconciled {
            files,
            graph_coverage,
            ..
        } = report.source()
        else {
            return Err("missing reconciliation".into());
        };
        assert_eq!(*graph_coverage, SnapshotCoverage::Partial);
        let [file] = files.as_slice() else {
            return Err("expected one source file".into());
        };
        assert_eq!(file.source_rows, [1, 2, 3]);
        let source = spend
            .totals()
            .first()
            .and_then(|item_total| item_total.sources().first())
            .ok_or("missing source")?;
        assert_eq!(Some(file.checksum), source.source_checksum());

        let mut second_key = row(2, "AmazonEC2", "-0.0000000001");
        second_key.usage = Some("BoxUsage:p3.8xlarge");
        let overflow_rows = [
            row(1, "AmazonEC2", "-17014118346046923173168730371.5884105728"),
            second_key,
        ];
        let next_spend = aggregate_reconciled_gpu_sagemaker(
            "compute-currency",
            &overflow_rows,
            &catalog,
            &graph,
            &index,
        )?;
        assert_eq!(next_spend.totals().len(), 2);
        assert_eq!(
            FinanceAttributionReport::from_compute_spend(&next_spend),
            Err(amount_overflow())
        );
        Ok(())
    }
}
