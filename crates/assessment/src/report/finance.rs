use crate::finance::attribution_coverage::{AttributionCoverage, AttributionCoverageState, BillKeyCoverage};
use crate::finance::bill::{BillCalculationStatus, BillEvidenceQualification, BillSourceEvidence};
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
    pub(crate) source: FinanceAttributionSource,
    pub(crate) graph_coverage: Option<SnapshotCoverage>,
    pub(crate) complete_attribution: Option<bool>,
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
    InconsistentSourceEvidence,
    AmountOverflow,
}

impl Display for FinanceAttributionReportError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self.kind {
            FinanceAttributionReportErrorKind::Allocation => {
                formatter.write_str("unable to allocate finance attribution report")
            }
            FinanceAttributionReportErrorKind::InconsistentSourceEvidence => {
                formatter.write_str("finance attribution source evidence is inconsistent")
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
        let evidence = coverage.evidence();
        Ok(FinanceAttributionReport {
            state: coverage.state(),
            observed_lines: evidence.observed_lines(),
            matched_lines: evidence.matched_lines(),
            unresolved_lines: evidence.unresolved_lines(),
            keys,
            source,
            graph_coverage: coverage.graph_coverage(),
            complete_attribution: coverage.is_complete_attribution(),
        })
    }

    pub fn from_compute_spend<'line, 'data>(
        spend: &ComputeServiceTotals<'line, 'data>,
    ) -> Result<FinanceAttributionReport<'line>, FinanceAttributionReportError> {
        let coverage = spend.attribution().ok_or_else(inconsistent_source)?;
        if coverage.observed_lines() == 0 || spend.line_count() != coverage.observed_lines() {
            return Err(inconsistent_source());
        }
        let mut keys: Vec<FinanceAttributionKey<'line>> = Vec::new();
        keys.try_reserve_exact(spend.totals().len())
            .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
        let mut files: Vec<(usize, FinanceSourceFile)> = Vec::new();
        for total in spend.totals() {
            for source in total.sources() {
                let matched = match source.attribution() {
                    ComputeSpendAttribution::Matched(_) => {
                        total.product() != ComputeProduct::Unclassified
                    }
                    ComputeSpendAttribution::Unresolved(_) => false,
                    ComputeSpendAttribution::NotProvided => return Err(inconsistent_source()),
                };
                if keys.last().is_some_and(|key| {
                    key.matches_compute_key(total.key(), total.product())
                })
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
        }
        let mut observed_lines = 0usize;
        let mut matched_lines = 0usize;
        let mut unresolved_lines = 0usize;
        for key in &mut keys {
            observed_lines = checked_report_count(observed_lines, key.observed_lines)?;
            matched_lines = checked_report_count(matched_lines, key.matched_lines)?;
            unresolved_lines = checked_report_count(unresolved_lines, key.unresolved_lines)?;
            key.state = compute_coverage_state(key.observed_lines, key.unresolved_lines);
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
            if file.source_rows.windows(2).any(|rows| rows[0] == rows[1]) {
                return Err(inconsistent_source());
            }
        }
        let mut source_files = Vec::new();
        source_files
            .try_reserve_exact(files.len())
            .map_err(|_| report_error(FinanceAttributionReportErrorKind::Allocation))?;
        source_files.extend(files.into_iter().map(|(_, file)| file));
        let state = compute_coverage_state(observed_lines, unresolved_lines);
        Ok(FinanceAttributionReport {
            state,
            observed_lines,
            matched_lines,
            unresolved_lines,
            keys,
            source: FinanceAttributionSource::Reconciled {
                status: coverage.source_status(),
                qualification: coverage.source_qualification(),
                graph_coverage: coverage.graph_coverage(),
                provisional: coverage.is_provisional(),
                files: source_files,
            },
            graph_coverage: Some(coverage.graph_coverage()),
            complete_attribution: Some(state == AttributionCoverageState::Complete),
        })
    }

    pub const fn state(&self) -> AttributionCoverageState {
        self.state
    }

    pub const fn observed_lines(&self) -> usize {
        self.observed_lines
    }

    pub const fn matched_lines(&self) -> usize {
        self.matched_lines
    }

    pub const fn unresolved_lines(&self) -> usize {
        self.unresolved_lines
    }

    pub(crate) fn keys(&self) -> &[FinanceAttributionKey<'key>] {
        &self.keys
    }

    pub const fn graph_coverage(&self) -> Option<SnapshotCoverage> {
        self.graph_coverage
    }

    pub const fn complete_attribution(&self) -> Option<bool> {
        self.complete_attribution
    }

    pub(crate) fn source(&self) -> &FinanceAttributionSource {
        &self.source
    }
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
            self.matched = self.matched.checked_add(amount).ok_or_else(amount_overflow)?;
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

fn compute_coverage_state(observed: usize, unresolved: usize) -> AttributionCoverageState {
    if observed == 0 {
        AttributionCoverageState::Unknown
    } else if unresolved == 0 {
        AttributionCoverageState::Complete
    } else {
        AttributionCoverageState::Partial
    }
}

fn checked_report_count(
    left: usize,
    right: usize,
) -> Result<usize, FinanceAttributionReportError> {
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
