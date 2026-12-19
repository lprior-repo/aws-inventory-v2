use crate::finance::cur2_adapter::{Cur2Line, UsageInterval, MAX_CUR2_ROWS};
use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, DecimalScaled, Money, PriceError};
use thiserror::Error;

mod decision;

pub const MAX_GPU_SAGEMAKER_SPEND_LINES: usize = MAX_CUR2_ROWS;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpendProduct {
    #[cfg_attr(flux, flux::variant(SpendProduct[0]))]
    Unclassified,
    #[cfg_attr(flux, flux::variant(SpendProduct[1]))]
    GpuInstance,
    #[cfg_attr(flux, flux::variant(SpendProduct[2]))]
    SageMaker,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpendEvidenceState {
    #[cfg_attr(flux, flux::variant(SpendEvidenceState[0]))]
    Unverified,
    #[cfg_attr(flux, flux::variant(SpendEvidenceState[1]))]
    Partial,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(recognized: int, unclassified: int, observed: int))]
#[cfg_attr(flux, flux::invariant(observed == recognized + unclassified))]
#[cfg_attr(flux, flux::invariant(0 <= recognized && recognized <= observed))]
#[cfg_attr(flux, flux::invariant(0 <= unclassified && unclassified <= observed))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpendCoverageEvidence {
    #[cfg_attr(flux, flux::field(usize[recognized]))]
    pub(super) recognized_lines: usize,
    #[cfg_attr(flux, flux::field(usize[unclassified]))]
    pub(super) unclassified_lines: usize,
    #[cfg_attr(flux, flux::field(usize[observed]))]
    pub(super) observed_lines: usize,
}

impl SpendCoverageEvidence {
    pub const fn recognized_lines(self) -> usize { self.recognized_lines }
    pub const fn unclassified_lines(self) -> usize { self.unclassified_lines }
    pub const fn observed_lines(self) -> usize { self.observed_lines }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpendGroup<'a> {
    product: SpendProduct,
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    service: &'a str,
    period: BillingPeriod<'a>,
    resource_id: Option<&'a str>,
    line_item_type: &'a str,
    reservation_arn: Option<&'a str>,
    usage: &'a str,
    interval: UsageInterval<'a>,
    usage_amount: DecimalScaled,
    currency: Currency,
    amount: Money,
    line_count: usize,
}

impl<'a> SpendGroup<'a> {
    pub const fn product(&self) -> SpendProduct { self.product }
    pub const fn payer_account(&self) -> &'a str { self.payer_account }
    pub const fn usage_account(&self) -> Option<&'a str> { self.usage_account }
    pub const fn region(&self) -> &'a str { self.region }
    pub const fn service(&self) -> &'a str { self.service }
    pub const fn period(&self) -> BillingPeriod<'a> { self.period }
    pub const fn resource_id(&self) -> Option<&'a str> { self.resource_id }
    pub const fn line_item_type(&self) -> &'a str { self.line_item_type }
    pub const fn reservation_arn(&self) -> Option<&'a str> { self.reservation_arn }
    pub const fn usage(&self) -> &'a str { self.usage }
    pub const fn interval(&self) -> UsageInterval<'a> { self.interval }
    pub const fn usage_amount(&self) -> DecimalScaled { self.usage_amount }
    pub const fn currency(&self) -> Currency { self.currency }
    pub const fn amount(&self) -> Money { self.amount }
    pub const fn line_count(&self) -> usize { self.line_count }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ServiceSpendTotal<'a> {
    product: SpendProduct,
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    service: &'a str,
    period: BillingPeriod<'a>,
    currency: Currency,
    amount: Money,
    line_count: usize,
}

impl<'a> ServiceSpendTotal<'a> {
    pub const fn product(&self) -> SpendProduct { self.product }
    pub const fn payer_account(&self) -> &'a str { self.payer_account }
    pub const fn usage_account(&self) -> Option<&'a str> { self.usage_account }
    pub const fn region(&self) -> &'a str { self.region }
    pub const fn service(&self) -> &'a str { self.service }
    pub const fn period(&self) -> BillingPeriod<'a> { self.period }
    pub const fn currency(&self) -> Currency { self.currency }
    pub const fn amount(&self) -> Money { self.amount }
    pub const fn line_count(&self) -> usize { self.line_count }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnclassifiedSpendTotal<'a> {
    service: &'a str,
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    period: BillingPeriod<'a>,
    resource_id: Option<&'a str>,
    line_item_type: &'a str,
    reservation_arn: Option<&'a str>,
    usage: &'a str,
    interval: UsageInterval<'a>,
    usage_amount: DecimalScaled,
    currency: Currency,
    amount: Money,
    line_count: usize,
}

impl<'a> UnclassifiedSpendTotal<'a> {
    pub const fn service(self) -> &'a str { self.service }
    pub const fn payer_account(self) -> &'a str { self.payer_account }
    pub const fn usage_account(self) -> Option<&'a str> { self.usage_account }
    pub const fn region(self) -> &'a str { self.region }
    pub const fn period(self) -> BillingPeriod<'a> { self.period }
    pub const fn resource_id(self) -> Option<&'a str> { self.resource_id }
    pub const fn line_item_type(self) -> &'a str { self.line_item_type }
    pub const fn reservation_arn(self) -> Option<&'a str> { self.reservation_arn }
    pub const fn usage(self) -> &'a str { self.usage }
    pub const fn interval(self) -> UsageInterval<'a> { self.interval }
    pub const fn usage_amount(self) -> DecimalScaled { self.usage_amount }
    pub const fn currency(self) -> Currency { self.currency }
    pub const fn amount(self) -> Money { self.amount }
    pub const fn line_count(self) -> usize { self.line_count }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GpuSageMakerSpend<'a> {
    evidence_state: SpendEvidenceState,
    evidence: SpendCoverageEvidence,
    line_count: usize,
    groups: Vec<SpendGroup<'a>>,
    service_totals: Vec<ServiceSpendTotal<'a>>,
    unclassified_totals: Vec<UnclassifiedSpendTotal<'a>>,
}

impl<'a> GpuSageMakerSpend<'a> {
    pub const fn evidence_state(&self) -> SpendEvidenceState { self.evidence_state }
    pub const fn evidence(&self) -> SpendCoverageEvidence { self.evidence }
    pub const fn line_count(&self) -> usize { self.line_count }
    pub fn groups(&self) -> &[SpendGroup<'a>] { &self.groups }
    pub fn service_totals(&self) -> &[ServiceSpendTotal<'a>] { &self.service_totals }
    pub fn unclassified_totals(&self) -> &[UnclassifiedSpendTotal<'a>] { &self.unclassified_totals }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum GpuSageMakerSpendError {
    #[error("GPU and SageMaker spend input has more than {MAX_GPU_SAGEMAKER_SPEND_LINES} CUR2 rows")]
    TooManyLines,
    #[error("could not reserve space for GPU and SageMaker spend results")]
    AllocationFailure,
    #[error("GPU and SageMaker spend amount arithmetic failed: {0}")]
    Total(#[from] PriceError),
}

#[derive(Clone, Copy)]
pub(super) struct SpendContribution<'a> {
    product: SpendProduct,
    payer_account: &'a str,
    usage_account: Option<&'a str>,
    region: &'a str,
    service: &'a str,
    period: BillingPeriod<'a>,
    resource_id: Option<&'a str>,
    line_item_type: &'a str,
    reservation_arn: Option<&'a str>,
    usage: &'a str,
    interval: UsageInterval<'a>,
    usage_amount: DecimalScaled,
    currency: Currency,
    amount: Money,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result->Ok_0.line_count == lines.len(),
))]
pub fn assess_gpu_sagemaker_spend<'a>(
    lines: &[Cur2Line<'a>],
) -> Result<GpuSageMakerSpend<'a>, GpuSageMakerSpendError> {
    if lines.len() > MAX_GPU_SAGEMAKER_SPEND_LINES {
        return Err(GpuSageMakerSpendError::TooManyLines);
    }

    let mut contributions = Vec::new();
    contributions
        .try_reserve_exact(lines.len())
        .map_err(|_| GpuSageMakerSpendError::AllocationFailure)?;
    for line in lines {
        let normalized = line.normalized();
        contributions.push(SpendContribution {
            product: decision::classify_product(
                normalized.service(),
                line.line_item_type(),
                normalized.usage(),
            ),
            payer_account: normalized.payer_account(),
            usage_account: normalized.usage_account(),
            region: normalized.region(),
            service: normalized.service(),
            period: normalized.billing_period(),
            resource_id: normalized.resource_id(),
            line_item_type: line.line_item_type(),
            reservation_arn: line.reservation_arn(),
            usage: normalized.usage(),
            interval: line.usage_interval(),
            usage_amount: line.usage_amount(),
            currency: line.currency(),
            amount: line.amount(),
        });
    }
    decision::aggregate(lines.len(), contributions)
}
