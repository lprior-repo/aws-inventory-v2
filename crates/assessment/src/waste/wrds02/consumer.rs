//! Consuming boundary for wrds02. Production rows carry an exact Price List
//! request rather than a caller-supplied amount. The boundary resolves the
//! quote for the deployed resource and only then projects savings.

#[cfg(inventory_verus)]
use super::decision::classify_spec;
#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::decision::{
    CheckId, Classification, MonthlyRate, NotAssessedReason, RdsEvidence, classify,
};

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

/// An exact, scoped AWS Price List query associated with one deployed resource.
/// The evidence digest and the reader's engine/instance dimensions must match
/// before the quote can be used. Proxy pricing is deliberately not accepted:
/// proxy charges are request-based and this policy has no proven request count.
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

/// One input row at the consuming boundary.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg(inventory_verus)]
pub struct BoundaryRow {
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub rate: MonthlyRate,
    pub idle_connection_ceiling: i128,
    pub savings_threshold: i128,
}

/// Production callers cannot supply a monthly amount; it is derived from the
/// quote resolved using `pricing`.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct BoundaryRow<'a> {
    pub check: CheckId,
    pub evidence: RdsEvidence,
    pub pricing: RdsPricingRequest<'a>,
    pub idle_connection_ceiling: i128,
    pub savings_threshold: i128,
}

/// The observable result for one ID: only its own evidence and either the
/// priced component or an explicit unpriced reason.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BoundaryOutcome {
    Priced {
        check: CheckId,
        deployed_resource_digest: [u8; 32],
        monthly_savings: i128,
    },
    /// No savings claim: the explicit unpriced reason for this ID.
    NotPriced {
        check: CheckId,
        reason: UnpricedReason,
    },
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
/// Specification of the verifier-only numeric boundary projection. Production
/// callers use `RdsPricingRequest` and quote resolution below.
pub open spec fn project_row_spec(row: BoundaryRow) -> BoundaryOutcome {
    let classification = classify_spec(
        row.check,
        row.evidence,
        if row.check == CheckId::UnusedProxy {
            MonthlyRate::unbound(None)
        } else {
            row.rate
        },
        row.idle_connection_ceiling,
        row.savings_threshold,
    );
    match classification {
        Classification::Priced { monthly_savings } => {
            match row.evidence.deployed_resource_digest {
                Some(digest) => BoundaryOutcome::Priced {
                    check: row.check,
                    deployed_resource_digest: digest,
                    monthly_savings,
                },
                None => BoundaryOutcome::NotPriced {
                    check: row.check,
                    reason: UnpricedReason::NotAssessed(
                        NotAssessedReason::MissingDeployedIdentity,
                    ),
                },
            }
        }
        Classification::BelowThreshold { .. } => BoundaryOutcome::NotPriced {
            check: row.check,
            reason: UnpricedReason::BelowThreshold,
        },
        Classification::NotAssessed(reason) => BoundaryOutcome::NotPriced {
            check: row.check,
            reason: UnpricedReason::NotAssessed(reason),
        },
        Classification::NotEligible => BoundaryOutcome::NotPriced {
            check: row.check,
            reason: UnpricedReason::NotEligible,
        },
    }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
impl BoundaryOutcome {
    /// Savings are claimed only for a priced outcome.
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == project_row_spec(*row),))]
fn project_row(row: &BoundaryRow) -> BoundaryOutcome {
    let classification = classify(
        row.check,
        row.evidence,
        if row.check == CheckId::UnusedProxy {
            MonthlyRate::unbound(None)
        } else {
            row.rate
        },
        row.idle_connection_ceiling,
        row.savings_threshold,
    );
    project_classification(row.check, row.evidence, classification)
}

#[cfg(inventory_verus)]
fn project_classification(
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

/// Digest the RDS Price List's resource attributes that distinguish reader
/// instance prices. Scope and all other dimensions are separately verified by
/// the Price List index query.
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
    let mut matching_offers = 0usize;
    let mut selected_sku_matches = false;
    for offer in request.price_index.products() {
        if offer.product_family() == Some("Database Instance")
            && offer_dimensions_match(offer, request.dimensions)
        {
            matching_offers += 1;
            selected_sku_matches = offer.sku() == request.sku;
            if matching_offers > 1 {
                return false;
            }
        }
    }
    matching_offers == 1 && selected_sku_matches
}

fn resolve_monthly_rate(
    evidence: RdsEvidence,
    request: RdsPricingRequest<'_>,
) -> Result<MonthlyRate, NotAssessedReason> {
    if evidence.deployed_resource_digest != Some(request.resource_digest) {
        return Err(NotAssessedReason::PriceResourceMismatch);
    }
    if evidence.kind != super::decision::ResourceKind::ReaderInstance {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    let expected_identity = evidence
        .price_identity_digest
        .ok_or(NotAssessedReason::PriceQuoteUnavailable)?;
    let request_identity = request_price_identity_digest(request.dimensions)
        .ok_or(NotAssessedReason::PriceQuoteUnavailable)?;
    if request_identity != expected_identity {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    if request.currency != Currency::USD {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    if request.partition != Partition::Aws || request.region.as_str() == "global" {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    if !unique_database_instance_offer_matches(request) {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    let candidates = [RateCandidate {
        sku: request.sku,
        dimension_code: request.dimension_code,
    }];
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(7_300_000_000_000))
        .map_err(|_| NotAssessedReason::PriceQuoteUnavailable)?;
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
    let scaled_amount = priced.amount().scaled_units();
    if scaled_amount % 10_000 != 0 {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
    let monthly_micros = scaled_amount / 10_000;
    if monthly_micros < 0 {
        return Err(NotAssessedReason::PriceQuoteUnavailable);
    }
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
        row.idle_connection_ceiling,
        row.savings_threshold,
    );
    if unresolved != Classification::NotAssessed(NotAssessedReason::MissingMonthlyRate) {
        return project_resolved_classification(row.check, row.evidence, unresolved);
    }
    let classification = match resolve_monthly_rate(row.evidence, row.pricing) {
        Ok(rate) => classify(
            row.check,
            row.evidence,
            rate,
            row.idle_connection_ceiling,
            row.savings_threshold,
        ),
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

/// Project one row. Price resolution is scoped to the AWS partition, region,
/// exact SKU/dimension, currency and effective instant before a rate is used.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == project_row_spec(*row),))]
pub fn project_row_public(row: &BoundaryRow) -> BoundaryOutcome {
    project_row(row)
}

#[cfg(not(inventory_verus))]
pub fn project_row_public(row: &BoundaryRow<'_>) -> BoundaryOutcome {
    project_row(row)
}

/// Project a batch. Duplicate (check, deployed resource) bindings fail closed;
/// distinct check IDs stay isolated. No partial publication: any error drops
/// the whole batch.
#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum BatchError {
    #[error("duplicate savings binding in batch")]
    DuplicateBinding,
}

#[cfg(not(inventory_verus))]
pub fn project_batch(rows: &[BoundaryRow<'_>]) -> Result<Vec<BoundaryOutcome>, BatchError> {
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    let mut outcomes = Vec::new();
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
