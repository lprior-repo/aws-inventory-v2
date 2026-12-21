//! Production-facing projection of wcontainers02 classifications into the
//! existing shared savings recommendation boundary
//! ([`crate::report::csv::savings`]).
//!
//! No parallel engine: the pure [`super::classify`] result is the only input.
//! A [`super::Classification::Priced`] becomes a recommendation only when the
//! amount renders as bounded decimal text and the caller's currency passes
//! the shared validators; container savings are monthly, so other billing
//! periods fail closed. Every other classification is withheld with a typed
//! reason — never recast as zero, never fabricated. Subject and evidence
//! reference come solely from the caller-supplied [`FindingView`]; binding
//! into a view is enforced downstream by the shared `rows` projection.
//! [`deduplicate_batch`] is the production batch intake to run before
//! `rows`/`encode_savings_csv`: it removes identical repeats and rejects
//! conflicting evidence for the same check and full resource identity.

use super::{CheckId, Classification, ExclusionReason, NotAssessedReason};
use crate::evidence::fact::StableId;
use crate::evidence::view::FindingView;
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
use inventory_core::inventory::ResourceKey;
use sha2::{Digest, Sha256};

use crate::prices::p01::{Currency, PriceDate};
use crate::prices::quote::PricedItemRate;

/// Maximum decimal digits of an `i128` magnitude (`u128::MAX` is 39 digits).
const MAX_AMOUNT_DIGITS: usize = 39;
const PRICE_DECIMAL_SCALE: i128 = 10_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BatchSavingsError {
    #[error(transparent)]
    Recommendation(#[from] RecommendationError),
    #[error(transparent)]
    Projection(#[from] SavingsProjectionError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum RecommendationError {
    /// Currency or amount text rejected by the shared boundary validators.
    #[error("savings input rejected by the shared boundary: {0}")]
    Savings(#[from] SavingsInputError),
    /// A priced classification carried a negative amount: contract violation,
    /// fail closed rather than emit a negative savings claim.
    #[error("priced classification carried a negative amount")]
    NegativeAmount,
    #[error("savings amount could not be rendered within its bounded representation")]
    AmountRendering,
    #[error("recommendation check and finding identity do not match")]
    CheckFindingMismatch,
    #[error("resolved price does not match the finding's scope, currency, date, or savings amount")]
    PriceMismatch,
    #[error("the shared AWS price model has no rate unit for reserved ECS task capacity")]
    UnsupportedPriceUnit,
    #[error("container savings are monthly and cannot be published with another billing period")]
    UnsupportedBillingPeriod,
    #[error("conflicting savings amounts for finding {finding_id:?}")]
    ConflictingAmount { finding_id: StableId },
    #[error("conflicting savings evidence for finding {finding_id:?}")]
    ConflictingEvidence { finding_id: StableId },
    #[error("savings batch exceeds the shared recommendation limit")]
    TooManyRecommendations,
    #[error("savings batch allocation failed")]
    Allocation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Withheld {
    NotEligible,
    UnsupportedPriceUnit,
    BelowThreshold { delta: i128 },
    Excluded(ExclusionReason),
    NotAssessed(NotAssessedReason),
}

/// Whether the consumer may proceed for one classification.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumerEligibility {
    /// Classification is priced in a unit recognized by the consumer; the actual
    /// projection still validates finding, evidence, and resolved price identity.
    EligibleForProjection,
    Withheld(Withheld),
}

/// Typed classification decision without needing an amount buffer.
/// `EligibleForProjection` is not a recommendation: the actual projection still
/// validates finding, evidence, and resolved price identity. Reserved task
/// capacity is withheld because its unit is not supported.
#[must_use]
pub fn eligibility_for_classification(
    check: CheckId,
    classification: Classification,
) -> ConsumerEligibility {
    match (check, classification) {
        (CheckId::UnscheduledReservedCapacity, Classification::Priced { .. }) => {
            ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit)
        }
        (CheckId::LowRequestedMemory, Classification::Priced { .. }) => {
            ConsumerEligibility::EligibleForProjection
        }
        (_, Classification::BelowThreshold { delta }) => {
            ConsumerEligibility::Withheld(Withheld::BelowThreshold { delta })
        }
        (_, Classification::Excluded { reason }) => {
            ConsumerEligibility::Withheld(Withheld::Excluded(reason))
        }
        (_, Classification::NotAssessed(reason)) => {
            ConsumerEligibility::Withheld(Withheld::NotAssessed(reason))
        }
        (_, Classification::NotEligible) => ConsumerEligibility::Withheld(Withheld::NotEligible),
    }
}

/// Render a non-negative integer as plain decimal digits, most significant
/// first. Bounded by the digit count of `u128::MAX`; no allocation beyond the
/// output the caller owns.
fn render_decimal(value: i128, out: &mut String) -> Result<(), RecommendationError> {
    if value < 0 {
        return Err(RecommendationError::NegativeAmount);
    }
    let magnitude = u128::try_from(value).map_err(|_| RecommendationError::AmountRendering)?;
    let mut digits = [0u8; MAX_AMOUNT_DIGITS];
    let mut len = 0usize;
    let mut remaining = magnitude;
    loop {
        let Some(slot) = digits.get_mut(len) else {
            // Unreachable for u128; fail closed rather than index unchecked.
            return Err(RecommendationError::AmountRendering);
        };
        let remainder = remaining
            .checked_rem(10)
            .ok_or(RecommendationError::AmountRendering)?;
        let digit = u8::try_from(remainder).map_err(|_| RecommendationError::AmountRendering)?;
        *slot = b'0'
            .checked_add(digit)
            .ok_or(RecommendationError::AmountRendering)?;
        len = len
            .checked_add(1)
            .ok_or(RecommendationError::AmountRendering)?;
        remaining = remaining
            .checked_div(10)
            .ok_or(RecommendationError::AmountRendering)?;
        if remaining == 0 {
            break;
        }
    }
    while len > 0 {
        len = len
            .checked_sub(1)
            .ok_or(RecommendationError::AmountRendering)?;
        if let Some(byte) = digits.get(len) {
            out.push(char::from(*byte));
        }
    }
    Ok(())
}

fn require_monthly_period(period: BillingPeriod) -> Result<(), RecommendationError> {
    if period == BillingPeriod::Monthly {
        Ok(())
    } else {
        Err(RecommendationError::UnsupportedBillingPeriod)
    }
}

/// Project one classification into the shared savings recommendation input.
///
/// `amount_buffer` receives the rendered decimal text as a suffix and is
/// borrowed for the lifetime of the returned input. Earlier caller contents
/// are preserved and excluded from the recommendation amount. Rendering and
/// validation are transactional: any error restores the original contents.
/// Withheld classifications return `Ok(None)` and leave the buffer untouched.
/// Currency is validated by the shared [`SavingsRecommendationInput::new`]:
/// an invalid currency fails closed instead of pricing without terms. Since
/// the classified amount is monthly, only `BillingPeriod::Monthly` is valid.
pub fn project_recommendation<'a>(
    finding: FindingView<'a>,
    check: CheckId,
    evidence: super::ContainerEvidence,
    classification: Classification,
    price: PricedItemRate<'_, '_>,
    period: BillingPeriod,
    amount_buffer: &'a mut String,
) -> Result<Option<SavingsRecommendationInput<'a>>, RecommendationError> {
    let monthly_savings = match classification {
        Classification::Priced { monthly_savings } => monthly_savings,
        _ => return Ok(None),
    };
    require_monthly_period(period)?;
    price_identity(
        finding,
        check,
        evidence,
        classification,
        price,
        monthly_savings,
    )?;
    let original_len = amount_buffer.len();
    if let Err(error) = render_decimal(monthly_savings, amount_buffer) {
        amount_buffer.truncate(original_len);
        return Err(error);
    }
    // Validate through the shared boundary without letting its borrow escape;
    // every rejection can therefore restore the caller's original contents.
    let validation = {
        let amount = amount_buffer.get(original_len..);
        match amount {
            Some(amount) => SavingsRecommendationInput::new(finding, Some(amount), "USD", period)
                .map(|_| ())
                .map_err(RecommendationError::from),
            None => Err(RecommendationError::AmountRendering),
        }
    };
    if let Err(error) = validation {
        amount_buffer.truncate(original_len);
        return Err(error);
    }

    // The identical validation succeeded and nothing mutated the buffer since;
    // only this successful path takes the borrow retained by the recommendation.
    let amount = amount_buffer
        .get(original_len..)
        .ok_or(RecommendationError::AmountRendering)?;
    let recommendation = SavingsRecommendationInput::new(finding, Some(amount), "USD", period)?;
    Ok(Some(recommendation))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PriceIdentity {
    source: [u8; 32],
    rate: [u8; 32],
    priced_amount: i128,
}

fn price_identity(
    finding: FindingView<'_>,
    check: CheckId,
    evidence: super::ContainerEvidence,
    classification: Classification,
    priced: PricedItemRate<'_, '_>,
    monthly_savings: i128,
) -> Result<PriceIdentity, RecommendationError> {
    let source = priced.source();
    let rate = priced.selected().rate();
    let observed_millis = finding.finding().envelope().observed_at_ms();
    let observed_seconds = i64::try_from(observed_millis.div_euclid(1_000))
        .map_err(|_| RecommendationError::PriceMismatch)?;
    let observed = time::OffsetDateTime::from_unix_timestamp(observed_seconds)
        .map_err(|_| RecommendationError::PriceMismatch)?;
    let observed_date = PriceDate::new(
        u16::try_from(observed.year()).map_err(|_| RecommendationError::PriceMismatch)?,
        u8::from(observed.month()),
        u8::try_from(observed.day()).map_err(|_| RecommendationError::PriceMismatch)?,
    )
    .map_err(|_| RecommendationError::PriceMismatch)?;
    let amount = rate.amount();
    let is_usd = amount.currency() == Currency::USD;
    let expected_amount = monthly_savings
        .checked_mul(PRICE_DECIMAL_SCALE)
        .ok_or(RecommendationError::PriceMismatch)?;
    let expected_rate = match check {
        CheckId::LowRequestedMemory => {
            if finding.finding().rule_id() != check.as_str().as_bytes()
                || finding.resource().kind.as_str() != "AWS::ECS::TaskDefinition"
                || evidence.kind != super::ResourceKind::EcsTaskDefinition
                || super::classify(check, evidence) != classification
            {
                return Err(RecommendationError::CheckFindingMismatch);
            }
            let rate_per_mib = evidence
                .memory_rate_per_mib_month
                .ok_or(RecommendationError::PriceMismatch)?;
            rate_per_mib
                .checked_mul(1024)
                .and_then(|rate| rate.checked_mul(PRICE_DECIMAL_SCALE))
                .ok_or(RecommendationError::PriceMismatch)?
        }
        CheckId::UnscheduledReservedCapacity => {
            // The shared price model has no AWS rate unit representing a
            // reserved ECS task-capacity unit per month. Do not map this hygiene
            // quantity onto an unrelated GB-month offer.
            if finding.finding().rule_id() != check.as_str().as_bytes()
                || finding.resource().kind.as_str() != "AWS::ECS::Service"
                || evidence.kind != super::ResourceKind::EcsService
                || super::classify(check, evidence) != classification
            {
                return Err(RecommendationError::CheckFindingMismatch);
            }
            return Err(RecommendationError::UnsupportedPriceUnit);
        }
    };
    let dimensions = [
        ("servicecode", "AmazonECS"),
        ("regionCode", source.region().as_str()),
    ];
    let offer = source
        .sku(priced.selected().candidate().sku, &dimensions)
        .ok_or(RecommendationError::PriceMismatch)?;
    if !offer
        .rates()
        .iter()
        .any(|candidate| candidate.identity() == rate.identity())
        || rate.unit() != crate::prices::p01::Unit::GBMonth
        || amount.scaled_units() != expected_rate
        || priced.priced().unit() != crate::prices::p01::Unit::GBMonth
        || monthly_savings < 0
        || source.partition() != inventory_fleet_core::Partition::Aws
        || source.region() != &finding.resource().region
        || source.source_date() > observed_date
        || !rate.effective_interval().contains(observed_date)
        || rate.amount().currency() != Currency::USD
        || priced.priced().amount().currency() != Currency::USD
        || priced.priced().rate_date() != rate.effective_interval().starts_on()
        || !is_usd
        || priced.priced().amount().scaled_units() != expected_amount
    {
        return Err(RecommendationError::PriceMismatch);
    }
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory/wcontainers02-price-identity/v1\0");
    hash.update(rate.identity().as_bytes());
    Ok(PriceIdentity {
        source: *source.source_sha256(),
        rate: hash.finalize().into(),
        priced_amount: priced.priced().amount().scaled_units(),
    })
}

/// The authoritative result from one current evidence observation and its
/// attempted savings projection. Classification is returned even when the
/// consumer withholds it or rejects an unsupported unit.
pub struct CurrentRecommendation<'a> {
    pub classification: Classification,
    pub eligibility: ConsumerEligibility,
    pub projection: Result<Option<SavingsRecommendationInput<'a>>, RecommendationError>,
}

/// Classify the supplied current evidence and immediately pass that exact
/// result through the production savings consumer. No previously computed
/// classification can leak into this observation.
pub fn assess_and_project_recommendation<'a>(
    finding: FindingView<'a>,
    check: CheckId,
    evidence: super::ContainerEvidence,
    price: PricedItemRate<'_, '_>,
    period: BillingPeriod,
    amount_buffer: &'a mut String,
) -> CurrentRecommendation<'a> {
    let classification = super::classify(check, evidence);
    let eligibility = eligibility_for_classification(check, classification);
    let projection = project_recommendation(
        finding,
        check,
        evidence,
        classification,
        price,
        period,
        amount_buffer,
    );
    CurrentRecommendation {
        classification,
        eligibility,
        projection,
    }
}

/// One recommendation submitted to the container-waste batch intake.
///
/// The check and finding are kept explicit so deduplication is by check ID
/// and full resource identity, not by the amount or a caller-supplied row.
#[derive(Clone, Copy, Debug)]
pub struct BatchRecommendation<'a> {
    check: CheckId,
    finding: FindingView<'a>,
    recommendation: SavingsRecommendationInput<'a>,
    price: PriceIdentity,
}

impl<'a> BatchRecommendation<'a> {
    pub fn new(
        check: CheckId,
        finding: FindingView<'a>,
        evidence: super::ContainerEvidence,
        classification: Classification,
        recommendation: SavingsRecommendationInput<'a>,
        priced: PricedItemRate<'_, '_>,
    ) -> Result<Self, RecommendationError> {
        let amount = recommendation
            .amount()
            .ok_or(RecommendationError::PriceMismatch)?
            .as_str()
            .parse::<i128>()
            .map_err(|_| RecommendationError::PriceMismatch)?;
        require_monthly_period(recommendation.billing_period())?;
        let expected_classification = super::classify(check, evidence);
        if expected_classification != classification {
            return Err(RecommendationError::CheckFindingMismatch);
        }
        let price = price_identity(finding, check, evidence, classification, priced, amount)?;
        let expected = SavingsRecommendationInput::new(
            finding,
            recommendation.amount().map(|amount| amount.as_str()),
            recommendation.currency().as_str(),
            recommendation.billing_period(),
        )?;
        if finding.finding().rule_id() != check.as_str().as_bytes() || expected != recommendation {
            return Err(RecommendationError::CheckFindingMismatch);
        }
        Ok(Self {
            check,
            finding,
            recommendation,
            price,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct BatchKey<'a> {
    check: CheckId,
    resource: &'a ResourceKey,
}

fn same_terms(left: SavingsRecommendationInput<'_>, right: SavingsRecommendationInput<'_>) -> bool {
    left.currency() == right.currency()
        && left.billing_period() == right.billing_period()
        && left.evidence_reference() == right.evidence_reference()
        && left.evidence_period() == right.evidence_period()
}

/// Deduplicate identical check/resource evidence before the shared CSV intake.
///
/// The first exact finding-binding and recommendation duplicate wins. A
/// repeated check/resource with a different amount, finding binding,
/// provenance, envelope, or terms fails closed; distinct checks and full
/// resource identities remain independent rows.
pub fn deduplicate_batch<'a>(
    batch: &[BatchRecommendation<'a>],
) -> Result<Vec<SavingsRecommendationInput<'a>>, RecommendationError> {
    if batch.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(RecommendationError::TooManyRecommendations);
    }
    let mut keys: Vec<BatchKey<'a>> = Vec::new();
    let mut bindings: Vec<FindingView<'a>> = Vec::new();
    let mut prices: Vec<PriceIdentity> = Vec::new();
    let mut unique: Vec<SavingsRecommendationInput<'a>> = Vec::new();
    keys.try_reserve_exact(batch.len())
        .map_err(|_| RecommendationError::Allocation)?;
    bindings
        .try_reserve_exact(batch.len())
        .map_err(|_| RecommendationError::Allocation)?;
    prices
        .try_reserve_exact(batch.len())
        .map_err(|_| RecommendationError::Allocation)?;
    unique
        .try_reserve_exact(batch.len())
        .map_err(|_| RecommendationError::Allocation)?;
    for item in batch {
        let key = BatchKey {
            check: item.check,
            resource: item.finding.resource(),
        };
        if let Some(index) = keys.iter().position(|existing| *existing == key) {
            let existing = unique.get(index).ok_or(RecommendationError::Allocation)?;
            let existing_binding = bindings.get(index).ok_or(RecommendationError::Allocation)?;
            let existing_price = prices.get(index).ok_or(RecommendationError::Allocation)?;
            if existing.amount() != item.recommendation.amount() {
                return Err(RecommendationError::ConflictingAmount {
                    finding_id: item.finding.stable_id(),
                });
            }
            if *existing_binding != item.finding
                || existing.finding_id() != item.recommendation.finding_id()
                || *existing_price != item.price
                || !same_terms(*existing, item.recommendation)
            {
                return Err(RecommendationError::ConflictingEvidence {
                    finding_id: item.finding.stable_id(),
                });
            }
            continue;
        }
        keys.push(key);
        bindings.push(item.finding);
        prices.push(item.price);
        unique.push(item.recommendation);
    }
    Ok(unique)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn withheld_classifications_never_render_an_amount() {
        let cases = [
            Classification::NotEligible,
            Classification::BelowThreshold { delta: 767 },
            Classification::Excluded {
                reason: ExclusionReason::Standby,
            },
            Classification::NotAssessed(NotAssessedReason::IncompleteWindow),
            Classification::NotAssessed(NotAssessedReason::MissingCleanupSafety),
        ];
        for classification in cases {
            assert!(matches!(
                eligibility_for_classification(CheckId::LowRequestedMemory, classification),
                ConsumerEligibility::Withheld(_)
            ));
        }
        assert_eq!(
            eligibility_for_classification(
                CheckId::LowRequestedMemory,
                Classification::Priced {
                    monthly_savings: 768
                }
            ),
            ConsumerEligibility::EligibleForProjection
        );
        assert_eq!(
            eligibility_for_classification(
                CheckId::UnscheduledReservedCapacity,
                Classification::Priced {
                    monthly_savings: 30,
                },
            ),
            ConsumerEligibility::Withheld(Withheld::UnsupportedPriceUnit)
        );
    }

    #[test]
    fn render_decimal_is_exact_and_bounded() {
        let mut out = String::new();
        assert!(render_decimal(768, &mut out).is_ok());
        assert_eq!(out, "768");
        out.clear();
        assert!(render_decimal(0, &mut out).is_ok());
        assert_eq!(out, "0");
        out.clear();
        assert!(render_decimal(i128::MAX, &mut out).is_ok());
        assert_eq!(out, i128::MAX.to_string());
        out.clear();
        assert_eq!(
            render_decimal(-1, &mut out),
            Err(RecommendationError::NegativeAmount)
        );
        assert!(out.is_empty());
    }
}
