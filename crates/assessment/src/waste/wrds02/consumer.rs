#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::decision::{
    CheckId, Classification, MonthlyRate, NotAssessedReason, RdsEvidence, ResourceKind, classify,
};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{BillingPeriod, SavingsInputError, SavingsRecommendationInput};
#[cfg(not(inventory_verus))]
use std::fmt::Write as _;

#[cfg(not(inventory_verus))]
use crate::prices::{
    p01::{Currency, DecimalScaled, Unit, UsageQuantity},
    p02::{PriceIndex, PriceInstant},
    quote::{ItemPricingError, ItemRateQuery, RateCandidate, price_item_quantity},
};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
#[cfg(not(inventory_verus))]
use inventory_fleet_core::Partition;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct RdsPricingRequest<'a> {
    pub price_index: &'a PriceIndex,
    pub partition: Partition,
    pub region: &'a Region,
    pub currency: Currency,
    pub at: PriceInstant,
    pub resource_digest: [u8; 32],
    pub sku: &'a str,
    pub dimension_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub term_type: &'a str,
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct BoundaryRow<'a> {
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub pricing: RdsPricingRequest<'a>,
    pub savings_threshold: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryOutcome {
    Priced {
        check: CheckId,
        deployed_resource_digest: [u8; 32],
        monthly_savings: i128,
    },
    NotPriced {
        check: CheckId,
        reason: UnpricedReason,
    },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BoundBoundaryOutcome<'a> {
    finding: FindingView<'a>,
    outcome: BoundaryOutcome,
}

#[cfg(not(inventory_verus))]
impl<'a> BoundBoundaryOutcome<'a> {
    pub fn finding(&self) -> FindingView<'a> {
        self.finding
    }

    pub fn outcome(&self) -> BoundaryOutcome {
        self.outcome
    }

    pub fn check(&self) -> CheckId {
        match self.outcome {
            BoundaryOutcome::Priced { check, .. } | BoundaryOutcome::NotPriced { check, .. } => {
                check
            }
        }
    }

    pub fn monthly_savings(&self) -> Option<i128> {
        match self.outcome {
            BoundaryOutcome::Priced {
                monthly_savings, ..
            } => Some(monthly_savings),
            BoundaryOutcome::NotPriced { .. } => None,
        }
    }

    pub fn unpriced_reason(&self) -> Option<UnpricedReason> {
        match self.outcome {
            BoundaryOutcome::Priced { .. } => None,
            BoundaryOutcome::NotPriced { reason, .. } => Some(reason),
        }
    }

    #[cfg(not(inventory_verus))]
    pub fn savings_recommendation<'b>(
        &self,
        amount_buffer: &'b mut String,
    ) -> Result<SavingsRecommendationInput<'b>, RecommendationError>
    where
        'a: 'b,
    {
        amount_buffer.clear();
        let amount = match self.outcome {
            BoundaryOutcome::Priced {
                monthly_savings, ..
            } => {
                write!(
                    amount_buffer,
                    "{}.{:06}",
                    monthly_savings / 1_000_000,
                    monthly_savings % 1_000_000
                )
                .map_err(|_| RecommendationError::AmountFormatting)?;
                while amount_buffer.ends_with('0') {
                    amount_buffer.pop();
                }
                if amount_buffer.ends_with('.') {
                    amount_buffer.pop();
                }
                Some(amount_buffer.as_str())
            }
            BoundaryOutcome::NotPriced { .. } => None,
        };
        SavingsRecommendationInput::new(self.finding, amount, "USD", BillingPeriod::Monthly)
            .map_err(RecommendationError::InvalidInput)
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum RecommendationError {
    #[error("unable to format the projected savings amount")]
    AmountFormatting,
    #[error("projected savings input is invalid: {0}")]
    InvalidInput(#[from] SavingsInputError),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    BelowThreshold,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
verus! {
pub(crate) open spec fn project_classification_spec(
    check: CheckId,
    evidence: RdsEvidence,
    classification: Classification,
) -> BoundaryOutcome {
    match classification {
        Classification::Priced { monthly_savings } => match evidence.deployed_resource_digest {
            Some(digest) => BoundaryOutcome::Priced {
                check,
                deployed_resource_digest: digest,
                monthly_savings,
            },
            None => BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
            },
        },
        Classification::BelowThreshold { .. } => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::BelowThreshold,
        },
        Classification::NotAssessed(reason) => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(reason),
        },
        Classification::NotEligible => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotEligible,
        },
    }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
impl BoundaryOutcome {
    pub const fn monthly_savings(&self) -> Option<i128> {
        match self {
            BoundaryOutcome::Priced {
                monthly_savings, ..
            } => Some(*monthly_savings),
            _ => None,
        }
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == project_classification_spec(check, evidence, classification),))]
pub(crate) fn project_classification(
    check: CheckId,
    evidence: RdsEvidence,
    classification: Classification,
) -> BoundaryOutcome {
    match classification {
        Classification::Priced { monthly_savings } => match evidence.deployed_resource_digest {
            Some(digest) => BoundaryOutcome::Priced {
                check,
                deployed_resource_digest: digest,
                monthly_savings,
            },
            None => BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
            },
        },
        Classification::BelowThreshold { .. } => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::BelowThreshold,
        },
        Classification::NotAssessed(reason) => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(reason),
        },
        Classification::NotEligible => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotEligible,
        },
    }
}

#[cfg(not(inventory_verus))]
pub(super) fn request_price_identity_digest(dimensions: &[(&str, &str)]) -> Option<[u8; 32]> {
    if dimensions.len() != 4 {
        return None;
    }
    let mut engine = None;
    let mut instance_type = None;
    let mut region = None;
    let mut service = None;
    for &(key, value) in dimensions {
        let slot = match key {
            "databaseEngine" => &mut engine,
            "instanceType" => &mut instance_type,
            "regionCode" => &mut region,
            "servicecode" => &mut service,
            _ => return None,
        };
        if slot.replace(value).is_some() {
            return None;
        }
    }
    let (Some(engine), Some(instance_type), Some(region), Some("AmazonRDS")) =
        (engine, instance_type, region, service)
    else {
        return None;
    };
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory/wrds02/price-identity/v1\0");
    for value in [engine, instance_type, region] {
        hasher.update(value.as_bytes());
        hasher.update(b"\0");
    }
    Some(*hasher.finalize().as_bytes())
}

#[cfg(not(inventory_verus))]
fn offer_dimensions_match(
    offer: &crate::prices::p02::SkuOffer,
    dimensions: &[(&str, &str)],
) -> bool {
    let indexed = offer.dimensions();
    indexed.len() == dimensions.len()
        && dimensions.iter().all(|(key, value)| {
            indexed
                .iter()
                .any(|(indexed_key, indexed_value)| indexed_key == key && indexed_value == value)
        })
}

#[cfg(not(inventory_verus))]
fn unique_database_instance_offer_matches(request: RdsPricingRequest<'_>) -> bool {
    let mut matching_sku = None;
    for offer in request.price_index.products() {
        if offer.product_family() == Some("Database Instance")
            && offer_dimensions_match(offer, request.dimensions)
        {
            if matching_sku.is_some() {
                return false;
            }
            matching_sku = Some(offer.sku());
        }
    }
    matching_sku == Some(request.sku)
}

#[cfg(not(inventory_verus))]
fn resolve_monthly_rate(
    evidence: RdsEvidence,
    request: RdsPricingRequest<'_>,
) -> Result<MonthlyRate, NotAssessedReason> {
    let expected_price_identity = evidence.price_identity_digest;
    let request_price_identity = request_price_identity_digest(request.dimensions);
    let unique_offer_matches = unique_database_instance_offer_matches(request);
    let supported_scope =
        request.partition == Partition::Aws && request.region.as_str() != "global";
    super::decision::pricing_request_gate(
        evidence,
        request.resource_digest,
        request.currency == Currency::USD,
        expected_price_identity,
        request_price_identity,
        unique_offer_matches,
        supported_scope,
    )
    .map_err(|gate_error| match gate_error {
        super::decision::PricingGateError::PriceResourceMismatch => {
            NotAssessedReason::PriceResourceMismatch
        }
        super::decision::PricingGateError::PriceQuoteUnavailable => {
            NotAssessedReason::PriceQuoteUnavailable
        }
        super::decision::PricingGateError::MissingReaderRole => {
            NotAssessedReason::MissingReaderRole
        }
    })?;
    let digest_matches = evidence.billed_resource_digest == Some(request.resource_digest);
    let has_billed = evidence.billed_reader_hours_scaled.is_some();
    let billed_hours_scalar = evidence.billed_reader_hours_scaled.unwrap_or(0);
    let billed_hours = super::decision::billed_hours_for_pricing(
        evidence,
        request.resource_digest,
        digest_matches,
        has_billed,
        billed_hours_scalar,
    )?;
    let candidates = [RateCandidate {
        sku: request.sku,
        dimension_code: request.dimension_code,
    }];
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(billed_hours))
        .map_err(|_| NotAssessedReason::InvalidQuantity)?;
    let priced = price_item_quantity(
        request.price_index,
        ItemRateQuery {
            partition: request.partition,
            region: request.region,
            service_code: "AmazonRDS",
            dimensions: request.dimensions,
            candidates: &candidates,
            term_attributes: request.term_attributes,
            applicable_to: request.applicable_to,
            term_type: request.term_type,
            currency: request.currency,
            at: request.at,
            tier: 0,
        },
        quantity,
    )
    .map_err(map_quote_error)?;
    let selected = priced.selected();
    let rate = selected
        .rate()
        .as_rate()
        .filter(|rate| rate.unit() == Unit::Hours && rate.amount().currency() == request.currency)
        .ok_or(NotAssessedReason::PriceQuoteUnavailable)?;
    let priced = priced.priced();
    if priced.unit() != Unit::Hours
        || priced.amount().currency() != request.currency
        || priced.rate_date() != rate.rate_date()
    {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    let hourly_rate_scaled = rate.amount().scaled_units();
    let product = billed_hours
        .checked_mul(hourly_rate_scaled)
        .ok_or(NotAssessedReason::PriceQuoteUnavailable)?;
    let priced_amount = super::decision::priced_amount_from_hours(product)
        .ok_or(NotAssessedReason::PriceQuoteUnavailable)?;
    if priced_amount != priced.amount().scaled_units() {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    let monthly_micros = super::decision::monthly_rate_from_scaled_amount(priced_amount)
        .ok_or(NotAssessedReason::PriceQuoteUnavailable)?;
    Ok(MonthlyRate::unbound(Some(monthly_micros)))
}

#[cfg(not(inventory_verus))]
fn map_quote_error(_error: ItemPricingError) -> NotAssessedReason {
    NotAssessedReason::PriceQuoteUnavailable
}

#[cfg(not(inventory_verus))]
fn project_row(row: &BoundaryRow<'_>) -> BoundaryOutcome {
    let unresolved = classify(
        row.check,
        row.evidence,
        MonthlyRate::unbound(None),
        row.savings_threshold,
    );
    if unresolved != Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate) {
        return project_resolved_classification(row.check, row.evidence, unresolved);
    }
    let classification = match resolve_monthly_rate(row.evidence, row.pricing) {
        Ok(rate) => classify(row.check, row.evidence, rate, row.savings_threshold),
        Err(reason) => Classification::NotAssessed(reason),
    };
    project_resolved_classification(row.check, row.evidence, classification)
}

#[cfg(not(inventory_verus))]
fn project_resolved_classification(
    check: CheckId,
    evidence: RdsEvidence,
    classification: Classification,
) -> BoundaryOutcome {
    match classification {
        Classification::Priced { monthly_savings } => match evidence.deployed_resource_digest {
            Some(digest) => BoundaryOutcome::Priced {
                check,
                deployed_resource_digest: digest,
                monthly_savings,
            },
            None => BoundaryOutcome::NotPriced {
                check,
                reason: UnpricedReason::NotAssessed(NotAssessedReason::MissingDeployedIdentity),
            },
        },
        Classification::BelowThreshold { .. } => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::BelowThreshold,
        },
        Classification::NotAssessed(reason) => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotAssessed(reason),
        },
        Classification::NotEligible => BoundaryOutcome::NotPriced {
            check,
            reason: UnpricedReason::NotEligible,
        },
    }
}

#[cfg(all(test, not(inventory_verus)))]
pub(super) fn project_row_unbound(row: &BoundaryRow<'_>) -> BoundaryOutcome {
    project_row(row)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BoundaryBindingError {
    #[error("no unique current report finding matches this policy result")]
    FindingUnavailable,
}

#[cfg(not(inventory_verus))]
fn matching_view_finding<'data>(
    view: &AssessmentView<'data>,
    check: CheckId,
    evidence: RdsEvidence,
) -> Result<FindingView<'data>, BoundaryBindingError> {
    let mut matched = None;
    for finding in view.findings() {
        let kind = match finding.resource().kind.as_str() {
            "AWS::RDS::DBInstance" => ResourceKind::ReaderInstance,
            "AWS::RDS::Proxy" => ResourceKind::Proxy,
            _ => ResourceKind::Other,
        };
        if finding.finding().rule_id() == check.finding_rule_id()
            && super::decision::finding_binding_matches(
                check,
                evidence,
                *finding.resource().digest().as_bytes(),
                kind,
            )
        {
            if matched.is_some() {
                return Err(BoundaryBindingError::FindingUnavailable);
            }
            matched = Some(finding);
        }
    }
    matched.ok_or(BoundaryBindingError::FindingUnavailable)
}

#[cfg(not(inventory_verus))]
pub fn project_row_public<'data>(
    view: &AssessmentView<'data>,
    row: &BoundaryRow<'_>,
) -> Result<BoundBoundaryOutcome<'data>, BoundaryBindingError> {
    let finding = matching_view_finding(view, row.check, row.evidence)?;
    Ok(BoundBoundaryOutcome {
        finding,
        outcome: project_row(row),
    })
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BatchError {
    #[error("duplicate savings binding in batch")]
    DuplicateBinding,
    #[error("no unique current report finding matches a policy result")]
    FindingUnavailable,
    #[error("unable to allocate bound policy results")]
    Allocation,
}

#[cfg(not(inventory_verus))]
#[cfg(test)]
pub(super) fn project_batch_unbound(
    rows: &[BoundaryRow<'_>],
) -> Result<Vec<BoundaryOutcome>, BatchError> {
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| BatchError::Allocation)?;
    let mut outcomes = Vec::new();
    outcomes
        .try_reserve_exact(rows.len())
        .map_err(|_| BatchError::Allocation)?;
    for row in rows {
        if let Some(digest) = row.evidence.deployed_resource_digest {
            let binding = (row.check, digest);
            if seen.contains(&binding) {
                return Err(BatchError::DuplicateBinding);
            }
            seen.push(binding);
        }
        outcomes.push(project_row(row));
    }
    Ok(outcomes)
}

#[cfg(not(inventory_verus))]
pub fn project_batch<'data>(
    view: &AssessmentView<'data>,
    rows: &[BoundaryRow<'_>],
) -> Result<Vec<BoundBoundaryOutcome<'data>>, BatchError> {
    if rows.len() > crate::evidence::view::MAX_FINDINGS {
        return Err(BatchError::FindingUnavailable);
    }
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| BatchError::Allocation)?;
    let mut outcomes = Vec::new();
    outcomes
        .try_reserve_exact(rows.len())
        .map_err(|_| BatchError::Allocation)?;
    for row in rows {
        let digest = row
            .evidence
            .deployed_resource_digest
            .ok_or(BatchError::FindingUnavailable)?;
        let binding = (row.check, digest);
        if seen.contains(&binding) {
            return Err(BatchError::DuplicateBinding);
        }
        seen.push(binding);
        let finding = matching_view_finding(view, row.check, row.evidence)
            .map_err(|_| BatchError::FindingUnavailable)?;
        outcomes.push(BoundBoundaryOutcome {
            finding,
            outcome: project_row(row),
        });
    }
    Ok(outcomes)
}
