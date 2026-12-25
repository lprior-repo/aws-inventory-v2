use crate::finance::bill::{
    BillCalculationStatus, BillEvidenceQualification, BillFile, BillSourceEvidence, reconcile_bill,
};
use crate::finance::cur_attribution::{
    Attribution, AttributionError, AttributionReport, UnresolvedReason, attribute_reconciliation,
};
use crate::finance::cur_line::{BillingPeriod, CurLine, MAX_CUR_BATCH_ROWS};
use crate::finance::cur2_adapter::Cur2ExportRow;
use crate::maps::graph::SnapshotCoverage;
use crate::prices::p01::{Currency, Money, PriceError};
use core::cmp::Ordering;
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

pub(crate) mod decision;

use decision::ProductClass;
pub use decision::ProductClass as ComputeProduct;
pub(crate) use decision::{
    classify_codes, compute_service_code, gpu_usage_product_code, known_compute_service_code,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum ComputeService {
    Ec2,
    SageMaker,
}

impl ComputeService {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ec2 => "AmazonEC2",
            Self::SageMaker => "Amazon SageMaker",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputeSpendKey<'a> {
    service: ComputeService,
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    resource_id: Option<&'a str>,
    usage: &'a str,
    period: BillingPeriod<'a>,
    currency: Currency,
}

impl<'a> ComputeSpendKey<'a> {
    pub const fn service(self) -> ComputeService {
        self.service
    }
    pub const fn payer_account(self) -> &'a str {
        self.payer_account
    }
    pub const fn usage_account(self) -> Option<&'a str> {
        self.usage_account
    }
    pub const fn region(self) -> &'a str {
        self.region
    }
    pub const fn resource_id(self) -> Option<&'a str> {
        self.resource_id
    }
    pub const fn usage(self) -> &'a str {
        self.usage
    }
    pub const fn period(self) -> BillingPeriod<'a> {
        self.period
    }
    pub const fn currency(self) -> Currency {
        self.currency
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComputeSpendAttribution<'data> {
    NotProvided,
    Matched(&'data ResourceKey),
    Unresolved(UnresolvedReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputeSpendSource<'data> {
    input_index: usize,
    amount: Money,
    attribution: ComputeSpendAttribution<'data>,
    source_row_number: Option<usize>,
    source_file_index: Option<usize>,
    source_line_index: Option<usize>,
    source_checksum: Option<[u8; 32]>,
}

impl<'data> ComputeSpendSource<'data> {
    pub const fn input_index(self) -> usize {
        self.input_index
    }
    pub const fn amount(self) -> Money {
        self.amount
    }
    pub const fn attribution(&self) -> ComputeSpendAttribution<'data> {
        self.attribution
    }
    pub const fn source_row_number(self) -> Option<usize> {
        self.source_row_number
    }
    pub const fn source_file_index(self) -> Option<usize> {
        self.source_file_index
    }
    pub const fn source_line_index(self) -> Option<usize> {
        self.source_line_index
    }
    pub const fn source_checksum(self) -> Option<[u8; 32]> {
        self.source_checksum
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputeSpendTotal<'line, 'data> {
    key: ComputeSpendKey<'line>,
    product: ProductClass,
    spend: Money,
    sources: Vec<ComputeSpendSource<'data>>,
}

impl<'line, 'data> ComputeSpendTotal<'line, 'data> {
    pub const fn key(&self) -> ComputeSpendKey<'line> {
        self.key
    }
    pub const fn product(&self) -> ProductClass {
        self.product
    }
    pub const fn spend(&self) -> Money {
        self.spend
    }
    pub fn sources(&self) -> &[ComputeSpendSource<'data>] {
        &self.sources
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ComputeSpendObservation {
    NoComputeServiceLines,
    ComputeServiceLines,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ComputeAttributionCoverage {
    source_status: BillCalculationStatus,
    source_qualification: BillEvidenceQualification,
    graph_coverage: SnapshotCoverage,
    observed_lines: usize,
    matched_lines: usize,
    unresolved_lines: usize,
}

impl ComputeAttributionCoverage {
    pub const fn source_status(self) -> BillCalculationStatus {
        self.source_status
    }
    pub const fn source_qualification(self) -> BillEvidenceQualification {
        self.source_qualification
    }
    pub const fn graph_coverage(self) -> SnapshotCoverage {
        self.graph_coverage
    }
    pub const fn observed_lines(self) -> usize {
        self.observed_lines
    }
    pub const fn matched_lines(self) -> usize {
        self.matched_lines
    }
    pub const fn unresolved_lines(self) -> usize {
        self.unresolved_lines
    }
    pub const fn is_provisional(self) -> bool {
        true
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ComputeServiceTotals<'line, 'data> {
    totals: Vec<ComputeSpendTotal<'line, 'data>>,
    observation: ComputeSpendObservation,
    line_count: usize,
    attribution: Option<ComputeAttributionCoverage>,
}

impl<'line, 'data> ComputeServiceTotals<'line, 'data> {
    pub fn totals(&self) -> &[ComputeSpendTotal<'line, 'data>] {
        &self.totals
    }
    pub const fn observation(&self) -> ComputeSpendObservation {
        self.observation
    }
    pub const fn line_count(&self) -> usize {
        self.line_count
    }
    pub const fn attribution(&self) -> Option<ComputeAttributionCoverage> {
        self.attribution
    }
    pub fn unclassified_totals(&self) -> impl Iterator<Item = &ComputeSpendTotal<'line, 'data>> {
        self.totals
            .iter()
            .filter(|total| total.product == ProductClass::Unclassified)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum ComputeSpendError {
    #[error("CUR input exceeds {MAX_CUR_BATCH_ROWS} rows")]
    TooManyLines,
    #[error("could not reserve compute spend aggregation memory")]
    AllocationFailure,
    #[error("CUR input line {input_index} spend arithmetic failed: {source}")]
    Spend {
        input_index: usize,
        #[source]
        source: PriceError,
    },
    #[error("billing or attribution evidence is not valid for compute aggregation")]
    InvalidAttributionEvidence,
}

#[derive(Debug, Error)]
pub enum ReconciledComputeSpendError<'rows> {
    #[error("bill reconciliation failed: {0}")]
    Billing(crate::finance::bill::BillError<'rows>),
    #[error(transparent)]
    Attribution(AttributionError),
    #[error(transparent)]
    Spend(ComputeSpendError),
}

#[derive(Clone, Copy)]
struct Contribution<'line, 'data> {
    key: ComputeSpendKey<'line>,
    product: ProductClass,
    source: ComputeSpendSource<'data>,
}

#[derive(Clone, Copy)]
struct ComputeAttributionSource<'source> {
    source_status: BillCalculationStatus,
    source_qualification: BillEvidenceQualification,
    graph_coverage: SnapshotCoverage,
    source_evidence: &'source [BillSourceEvidence],
}

#[derive(Clone, Copy)]
struct AttributedInput<'line, 'data> {
    line: CurLine<'line>,
    source: ComputeSpendSource<'data>,
}

pub fn aggregate_gpu_sagemaker<'a>(
    lines: &[CurLine<'a>],
) -> Result<ComputeServiceTotals<'a, 'a>, ComputeSpendError> {
    let inputs = lines
        .iter()
        .enumerate()
        .map(|(input_index, line)| AttributedInput {
            line: *line,
            source: ComputeSpendSource {
                input_index,
                amount: line.amount(),
                attribution: ComputeSpendAttribution::NotProvided,
                source_row_number: None,
                source_file_index: None,
                source_line_index: None,
                source_checksum: None,
            },
        });
    aggregate_inputs(inputs, lines.len(), None)
}

pub fn aggregate_reconciled_gpu_sagemaker<'rows, 'data, 'scope>(
    file_id: &'rows str,
    rows: &[Cur2ExportRow<'data>],
    catalog: &inventory_core::catalog::runtime::RuntimeCatalog<'_>,
    graph: &crate::maps::graph::CanonicalGraph<'data>,
    index: &crate::maps::graph::NeighborhoodAssessmentIndex<'_, 'data, 'scope>,
) -> Result<ComputeServiceTotals<'data, 'data>, ReconciledComputeSpendError<'rows>> {
    if rows.len() > MAX_CUR_BATCH_ROWS {
        return Err(ReconciledComputeSpendError::Spend(
            ComputeSpendError::TooManyLines,
        ));
    }
    let file = BillFile::ingest(file_id, rows).map_err(ReconciledComputeSpendError::Billing)?;
    let bill = reconcile_bill(&[file]).map_err(ReconciledComputeSpendError::Billing)?;
    let attributed = attribute_reconciliation(&bill, catalog, graph, index)
        .map_err(ReconciledComputeSpendError::Attribution)?;
    aggregate_attributed_gpu_sagemaker(&attributed).map_err(ReconciledComputeSpendError::Spend)
}
pub fn aggregate_attributed_gpu_sagemaker<'line, 'bill, 'data>(
    report: &AttributionReport<'bill, 'line, 'data>,
) -> Result<ComputeServiceTotals<'line, 'data>, ComputeSpendError> {
    validate_attribution_report(report)?;
    let inputs = report
        .contributions()
        .iter()
        .enumerate()
        .map(|(input_index, row)| {
            let attribution = match row.attribution() {
                Attribution::Matched(resource) => ComputeSpendAttribution::Matched(resource),
                Attribution::Unresolved(reason) => ComputeSpendAttribution::Unresolved(*reason),
            };
            let source_line = row.source_line();
            let line = source_line.normalized();
            AttributedInput {
                line: *line,
                source: ComputeSpendSource {
                    input_index,
                    amount: row.amount(),
                    attribution,
                    source_row_number: Some(row.source_row_number()),
                    source_file_index: Some(row.source_file_index()),
                    source_line_index: Some(row.source_line_index()),
                    source_checksum: None,
                },
            }
        });
    let coverage = Some(ComputeAttributionSource {
        source_status: report.source_status(),
        source_qualification: report.source_qualification(),
        graph_coverage: report.graph_coverage(),
        source_evidence: report.source_bill().source_evidence(),
    });
    aggregate_inputs(inputs, report.line_count(), coverage)
}

fn validate_attribution_report(
    report: &AttributionReport<'_, '_, '_>,
) -> Result<(), ComputeSpendError> {
    if report.source_status() != BillCalculationStatus::ProvisionalUnverified
        || !report.is_provisional()
        || report.source_qualification()
            != BillEvidenceQualification::ValidatedCurRowsWithoutAuthenticatedSource
        || report.line_count() > MAX_CUR_BATCH_ROWS
    {
        return Err(ComputeSpendError::InvalidAttributionEvidence);
    }
    for row in report.contributions() {
        let source_line = row.source_line();
        let line = source_line.normalized();
        let key = row.key();
        let (_, source_rows) = report
            .source_bill()
            .source_rows(row.source_file_index())
            .ok_or(ComputeSpendError::InvalidAttributionEvidence)?;
        if source_rows.get(row.source_line_index()) != Some(&row.source_row_number()) {
            return Err(ComputeSpendError::InvalidAttributionEvidence);
        }
        if line.payer_account() != key.payer_account()
            || line.usage_account() != key.usage_account()
            || line.region() != key.region()
            || line.service() != key.service()
            || line.usage() != key.usage()
            || line.billing_period() != key.period()
            || line.amount().currency() != key.currency()
            || line.resource_id() != key.resource_id()
            || row.amount() != line.amount()
        {
            return Err(ComputeSpendError::InvalidAttributionEvidence);
        }
    }
    Ok(())
}

fn aggregate_inputs<'line, 'data, 'source>(
    inputs: impl ExactSizeIterator<Item = AttributedInput<'line, 'data>>,
    input_count: usize,
    attribution: Option<ComputeAttributionSource<'source>>,
) -> Result<ComputeServiceTotals<'line, 'data>, ComputeSpendError> {
    if input_count > MAX_CUR_BATCH_ROWS || inputs.len() != input_count {
        return Err(ComputeSpendError::TooManyLines);
    }
    let contributions = collect_contributions(inputs)?;
    let mut totals = aggregate_contributions(&contributions)?;
    if let Some(source) = attribution {
        for total in &mut totals {
            for row in &mut total.sources {
                let file_index = row
                    .source_file_index
                    .ok_or(ComputeSpendError::InvalidAttributionEvidence)?;
                row.source_checksum = Some(
                    source
                        .source_evidence
                        .get(file_index)
                        .ok_or(ComputeSpendError::InvalidAttributionEvidence)?
                        .content_checksum(),
                );
            }
        }
    }
    let matched_lines = contributions
        .iter()
        .filter(|contribution| {
            contribution.product != ProductClass::Unclassified
                && matches!(
                    contribution.source.attribution,
                    ComputeSpendAttribution::Matched(_)
                )
        })
        .count();
    let attribution = attribution.map(|source| ComputeAttributionCoverage {
        source_status: source.source_status,
        source_qualification: source.source_qualification,
        graph_coverage: source.graph_coverage,
        observed_lines: contributions.len(),
        matched_lines,
        unresolved_lines: contributions.len().saturating_sub(matched_lines),
    });
    let observation = if contributions.is_empty() {
        ComputeSpendObservation::NoComputeServiceLines
    } else {
        ComputeSpendObservation::ComputeServiceLines
    };
    Ok(ComputeServiceTotals {
        totals,
        observation,
        line_count: contributions.len(),
        attribution,
    })
}

fn collect_contributions<'line, 'data>(
    inputs: impl ExactSizeIterator<Item = AttributedInput<'line, 'data>>,
) -> Result<Vec<Contribution<'line, 'data>>, ComputeSpendError> {
    let input_count = inputs.len();
    if input_count > MAX_CUR_BATCH_ROWS {
        return Err(ComputeSpendError::TooManyLines);
    }
    let mut contributions = Vec::new();
    contributions
        .try_reserve_exact(input_count)
        .map_err(|_| ComputeSpendError::AllocationFailure)?;
    for input in inputs {
        let service_code = decision::compute_service_code(input.line.service());
        if !decision::known_compute_service_code(service_code) {
            continue;
        }
        if input.source.amount != input.line.amount() {
            return Err(ComputeSpendError::InvalidAttributionEvidence);
        }
        if service_code == 0 {
            continue;
        }
        let line = input.line;
        let key = ComputeSpendKey {
            service: service_from_code(service_code),
            payer_account: line.payer_account(),
            usage_account: line.usage_account(),
            region: line.region(),
            resource_id: line.resource_id(),
            usage: line.usage(),
            period: line.billing_period(),
            currency: line.amount().currency(),
        };
        let product = decision::classify_codes(
            service_code,
            decision::gpu_usage_product_code(service_code, line.usage(), line.region()),
        );
        contributions.push(Contribution {
            key,
            product,
            source: input.source,
        });
    }
    contributions.sort_unstable_by(compare_contributions);
    Ok(contributions)
}

fn service_from_code(code: u8) -> ComputeService {
    if code == 2 {
        ComputeService::SageMaker
    } else {
        ComputeService::Ec2
    }
}

fn aggregate_contributions<'line, 'data>(
    contributions: &[Contribution<'line, 'data>],
) -> Result<Vec<ComputeSpendTotal<'line, 'data>>, ComputeSpendError> {
    let mut totals = Vec::new();
    totals
        .try_reserve_exact(contributions.len())
        .map_err(|_| ComputeSpendError::AllocationFailure)?;
    let mut start = 0usize;
    while start < contributions.len() {
        let mut end = start
            .checked_add(1)
            .ok_or(ComputeSpendError::AllocationFailure)?;
        while end < contributions.len() && same_bucket(contributions, start, end) {
            end = end
                .checked_add(1)
                .ok_or(ComputeSpendError::AllocationFailure)?;
        }
        totals.push(make_total(contributions, start, end)?);
        start = end;
    }
    Ok(totals)
}

fn same_bucket(contributions: &[Contribution<'_, '_>], left: usize, right: usize) -> bool {
    match (contributions.get(left), contributions.get(right)) {
        (Some(left), Some(right)) => {
            left.product == right.product && compare_keys(left.key, right.key) == Ordering::Equal
        }
        _ => false,
    }
}

fn make_total<'line, 'data>(
    contributions: &[Contribution<'line, 'data>],
    start: usize,
    end: usize,
) -> Result<ComputeSpendTotal<'line, 'data>, ComputeSpendError> {
    let first = contributions
        .get(start)
        .ok_or(ComputeSpendError::AllocationFailure)?;
    let count = end
        .checked_sub(start)
        .ok_or(ComputeSpendError::AllocationFailure)?;
    let mut sources = Vec::new();
    sources
        .try_reserve_exact(count)
        .map_err(|_| ComputeSpendError::AllocationFailure)?;
    let mut spend = Money::new(0, first.key.currency);
    for contribution in contributions
        .get(start..end)
        .ok_or(ComputeSpendError::AllocationFailure)?
    {
        spend = spend
            .checked_add(contribution.source.amount)
            .map_err(|source| ComputeSpendError::Spend {
                input_index: contribution.source.input_index,
                source,
            })?;
        sources.push(contribution.source);
    }
    Ok(ComputeSpendTotal {
        key: first.key,
        product: first.product,
        spend,
        sources,
    })
}

fn compare_contributions(left: &Contribution<'_, '_>, right: &Contribution<'_, '_>) -> Ordering {
    compare_keys(left.key, right.key)
        .then_with(|| left.product.cmp(&right.product))
        .then_with(|| left.source.input_index.cmp(&right.source.input_index))
}

fn compare_keys(left: ComputeSpendKey<'_>, right: ComputeSpendKey<'_>) -> Ordering {
    left.service
        .cmp(&right.service)
        .then_with(|| left.payer_account.cmp(right.payer_account))
        .then_with(|| left.usage_account.cmp(&right.usage_account))
        .then_with(|| left.region.cmp(right.region))
        .then_with(|| left.resource_id.cmp(&right.resource_id))
        .then_with(|| left.usage.cmp(right.usage))
        .then_with(|| left.period.year().cmp(&right.period.year()))
        .then_with(|| left.period.month().cmp(&right.period.month()))
        .then_with(|| left.currency.code().cmp(&right.currency.code()))
}
