use super::{CheckId, Classification, ExclusionReason, NotAssessedReason};
use crate::evidence::fact::{AmountBasis, EvidenceReference, StableId};
use crate::evidence::view::FindingView;
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput,
};
use inventory_core::inventory::ResourceKey;
use sha2::{Digest, Sha256};

use crate::prices::p01::{Currency, PriceDate};
use crate::prices::quote::PricedItemRate;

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
    #[error("savings input rejected by the shared boundary: {0}")]
    Savings(#[from] SavingsInputError),
    #[error("priced classification carried a negative amount")]
    NegativeAmount,
    #[error("savings amount could not be rendered within its bounded representation")]
    AmountRendering,
    #[error("recommendation check and finding identity do not match")]
    CheckFindingMismatch,
    #[error("container observation does not match its resource and selected finding provenance")]
    EvidenceMismatch,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsumerEligibility {
    EligibleForProjection,
    Withheld(Withheld),
}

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

fn render_decimal(value: i128, out: &mut String) -> Result<(), RecommendationError> {
    if value < 0 {
        return Err(RecommendationError::NegativeAmount);
    }
    use std::fmt::Write;
    write!(out, "{value}").map_err(|_| RecommendationError::AmountRendering)
}

fn require_monthly_period(period: BillingPeriod) -> Result<(), RecommendationError> {
    if period == BillingPeriod::Monthly {
        Ok(())
    } else {
        Err(RecommendationError::UnsupportedBillingPeriod)
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ContainerAssessment<'a> {
    pub finding: FindingView<'a>,
    pub check: CheckId,
    pub evidence: super::ContainerEvidence,
    pub classification: Classification,
}

#[derive(Clone, Copy, Debug)]
pub struct ProjectionContext<'index, 'query> {
    pub price: PricedItemRate<'index, 'query>,
    pub period: BillingPeriod,
}

pub fn project_recommendation<'a>(
    assessment: &ContainerAssessment<'a>,
    context: &ProjectionContext<'_, '_>,
    amount_buffer: &'a mut String,
) -> Result<Option<SavingsRecommendationInput<'a>>, RecommendationError> {
    let ContainerAssessment {
        finding,
        check,
        evidence,
        classification,
    } = *assessment;
    let ProjectionContext { price, period } = *context;
    let monthly_savings = match classification {
        Classification::Priced { monthly_savings } => monthly_savings,
        Classification::BelowThreshold { .. }
        | Classification::Excluded { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible => return Ok(None),
    };
    if !matches!(
        finding.amount_basis(),
        AmountBasis::Gross { .. } | AmountBasis::Incremental { .. }
    ) {
        return Err(RecommendationError::PriceMismatch);
    }
    price_identity(&finding, check, &evidence, &price, monthly_savings)?;
    require_monthly_period(period)?;
    let original_len = amount_buffer.len();
    if let Err(error) = render_decimal(monthly_savings, amount_buffer) {
        amount_buffer.truncate(original_len);
        return Err(error);
    }
    let validation = amount_buffer
        .get(original_len..)
        .ok_or(RecommendationError::AmountRendering)
        .and_then(|amount| {
            SavingsRecommendationInput::new(finding, Some(amount), "USD", period)
                .map(|_| ())
                .map_err(RecommendationError::from)
        });
    if validation.is_err() {
        amount_buffer.truncate(original_len);
    }
    validation?;
    let amount = amount_buffer
        .get(original_len..)
        .ok_or(RecommendationError::AmountRendering)?;
    Ok(Some(SavingsRecommendationInput::new(
        finding,
        Some(amount),
        "USD",
        period,
    )?))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct PriceIdentity {
    source: [u8; 32],
    rate: [u8; 32],
    priced_amount: i128,
}

fn observation_date(finding: &FindingView<'_>) -> Result<PriceDate, RecommendationError> {
    let observed_millis = finding.finding().envelope().observed_at_ms();
    let observed_seconds = i64::try_from(observed_millis.div_euclid(1_000))
        .map_err(|_| RecommendationError::PriceMismatch)?;
    let observed = time::OffsetDateTime::from_unix_timestamp(observed_seconds)
        .map_err(|_| RecommendationError::PriceMismatch)?;
    PriceDate::new(
        u16::try_from(observed.year()).map_err(|_| RecommendationError::PriceMismatch)?,
        u8::from(observed.month()),
        observed.day(),
    )
    .map_err(|_| RecommendationError::PriceMismatch)
}

fn expected_memory_rate(
    finding: &FindingView<'_>,
    check: CheckId,
    evidence: &super::ContainerEvidence,
    monthly_savings: i128,
) -> Result<i128, RecommendationError> {
    let matching_kind = match check {
        CheckId::LowRequestedMemory => {
            finding.resource().kind.as_str() == "AWS::ECS::TaskDefinition"
                && evidence.kind == super::ResourceKind::EcsTaskDefinition
        }
        CheckId::UnscheduledReservedCapacity => {
            finding.resource().kind.as_str() == "AWS::ECS::Service"
                && evidence.kind == super::ResourceKind::EcsService
        }
    };
    if finding.finding().rule_id() != check.as_str().as_bytes()
        || finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
        || !matching_kind
        || super::classify(check, *evidence) != (Classification::Priced { monthly_savings })
    {
        return Err(RecommendationError::CheckFindingMismatch);
    }
    match check {
        CheckId::LowRequestedMemory => {
            let rate_per_mib = evidence
                .memory_rate_per_mib_month
                .ok_or(RecommendationError::PriceMismatch)?;
            rate_per_mib
                .checked_mul(1024)
                .and_then(|item_rate| item_rate.checked_mul(PRICE_DECIMAL_SCALE))
                .ok_or(RecommendationError::PriceMismatch)
        }
        CheckId::UnscheduledReservedCapacity => Err(RecommendationError::UnsupportedPriceUnit),
    }
}

fn price_identity(
    finding: &FindingView<'_>,
    check: CheckId,
    evidence: &super::ContainerEvidence,
    priced: &PricedItemRate<'_, '_>,
    monthly_savings: i128,
) -> Result<PriceIdentity, RecommendationError> {
    let source = priced.source();
    let rate = priced.selected().rate();
    let observed_date = observation_date(finding)?;
    let amount = rate.amount();
    let is_usd = amount.currency() == Currency::USD;
    let expected_amount = monthly_savings
        .checked_mul(PRICE_DECIMAL_SCALE)
        .ok_or(RecommendationError::PriceMismatch)?;
    let expected_rate = expected_memory_rate(finding, check, evidence, monthly_savings)?;
    let offer = priced.selected().offer();
    let dimensions = offer.dimensions();
    if offer.sku() != priced.selected().candidate().sku
        || dimensions.len() != 3
        || !dimensions
            .iter()
            .any(|(key, value)| key == "servicecode" && value == "AmazonECS")
        || !dimensions
            .iter()
            .any(|(key, value)| key == "regionCode" && value == source.region().as_str())
        || !dimensions
            .iter()
            .any(|(key, value)| key == "location" && !value.is_empty())
        || !dimensions
            .iter()
            .all(|(key, _)| matches!(key.as_str(), "servicecode" | "regionCode" | "location"))
        || !offer
            .rates()
            .iter()
            .any(|candidate| candidate.identity() == rate.identity())
        || rate.unit() != "GB-Mo"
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

#[derive(Clone, Copy, Debug)]
pub struct ContainerObservationInput<'a> {
    pub resource: &'a ResourceKey,
    pub check: CheckId,
    pub evidence: super::ContainerEvidence,
    pub source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

record! {
    #[derive(Clone, Copy, Debug)]
    pub struct ContainerObservation<'a> {
        resource: &'a ResourceKey,
        check: CheckId,
        evidence: super::ContainerEvidence,
        source: &'a [u8],
        evidence_reference: EvidenceReference,
        period: u64,
    }
}

impl<'a> ContainerObservation<'a> {
    #[must_use]
    pub fn new(input: ContainerObservationInput<'a>) -> Self {
        let ContainerObservationInput {
            resource,
            check,
            evidence,
            source,
            evidence_reference,
            period,
        } = input;
        Self {
            resource,
            check,
            evidence,
            source,
            evidence_reference,
            period,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AdmittedContainerObservation<'a> {
    finding: FindingView<'a>,
    observation: ContainerObservation<'a>,
}

fn hash_container_field(hasher: &mut Sha256, field: &[u8]) {
    let length = u64::try_from(field.len()).unwrap_or(u64::MAX);
    hasher.update(length.to_le_bytes());
    hasher.update(field);
}

fn hash_observed(hasher: &mut Sha256, value: &super::Observed) {
    match value {
        super::Observed::Known(known_value) => {
            hasher.update([0]);
            hasher.update(known_value.to_le_bytes());
        }
        super::Observed::Missing => hasher.update([1]),
        super::Observed::Partial => hasher.update([2]),
    }
}

fn hash_observed_family(hasher: &mut Sha256, value: &super::ObservedFamily) {
    match value {
        super::ObservedFamily {
            state: super::ObservedFamilyState::Known,
            family,
        } => {
            hasher.update([0]);
            hash_container_field(hasher, family.as_bytes());
        }
        super::ObservedFamily {
            state: super::ObservedFamilyState::Missing,
            ..
        } => hasher.update([1]),
        super::ObservedFamily {
            state: super::ObservedFamilyState::Partial,
            ..
        } => hasher.update([2]),
    }
}

fn hash_memory_observations(hasher: &mut Sha256, evidence: &super::ContainerEvidence) {
    hash_observed(hasher, &evidence.requested_mib);
    hash_observed(hasher, &evidence.p95_used_mib);
    hash_observed(hasher, &evidence.task_definition_revision);
    hash_observed_family(hasher, &evidence.task_definition_family);
    hash_observed(hasher, &evidence.active_task_definition_revision);
    hash_observed_family(hasher, &evidence.active_task_definition_family);
    hash_observed(hasher, &evidence.metric_task_definition_revision);
    hash_observed_family(hasher, &evidence.metric_task_definition_family);
    hash_observed(hasher, &evidence.memory_window_task_definition_revision);
    hash_observed_family(hasher, &evidence.memory_window_task_definition_family);
    hash_observed(hasher, &evidence.memory_window_start_day);
    hash_observed(hasher, &evidence.memory_window_end_day);
    hash_observed(hasher, &evidence.memory_window_sample_count);
    hash_observed(hasher, &evidence.memory_window_required_sample_count);
    hash_observed(hasher, &evidence.memory_window_covered_day_count);
    hash_observed(hasher, &evidence.p95_sample_count);
    hash_observed(hasher, &evidence.p95_required_sample_count);
    hash_observed(hasher, &evidence.p95_covered_day_count);
    hash_observed(hasher, &evidence.p95_window_start_day);
    hash_observed(hasher, &evidence.p95_window_end_day);
    hasher.update([u8::from(evidence.memory_window_complete)]);
}

#[must_use]
pub fn container_observation_reference(
    resource: &ResourceKey,
    check: CheckId,
    evidence: super::ContainerEvidence,
    source: &[u8],
    period: u64,
) -> EvidenceReference {
    let mut hasher = Sha256::new();
    hasher.update(b"aws-inventory-wcontainers02-observation-v3\\0");
    hash_container_field(&mut hasher, check.as_str().as_bytes());
    hash_container_field(&mut hasher, resource.account.as_str().as_bytes());
    hash_container_field(&mut hasher, resource.region.as_str().as_bytes());
    hash_container_field(&mut hasher, resource.kind.as_str().as_bytes());
    hash_container_field(&mut hasher, resource.id.as_str().as_bytes());
    hash_container_field(&mut hasher, source);
    hasher.update(period.to_le_bytes());
    hasher.update([match evidence.kind {
        super::ResourceKind::EcsTaskDefinition => 0,
        super::ResourceKind::EcsService => 1,
    }]);
    hash_memory_observations(&mut hasher, &evidence);
    hash_observed(&mut hasher, &evidence.reserved_units);
    hash_observed(&mut hasher, &evidence.assigned_tasks);
    hash_observed(&mut hasher, &evidence.schedule_window_start_day);
    hash_observed(&mut hasher, &evidence.schedule_window_end_day);
    hash_observed(&mut hasher, &evidence.schedule_window_covered_day_count);
    hash_observed(&mut hasher, &evidence.task_history_start_day);
    hash_observed(&mut hasher, &evidence.task_history_end_day);
    hash_observed(&mut hasher, &evidence.task_history_covered_day_count);
    hasher.update([u8::from(evidence.standby)]);
    hasher.update([match evidence.cleanup_safety {
        super::CleanupSafety::Clear => 0,
        super::CleanupSafety::ProtectionEnabled => 1,
        super::CleanupSafety::RetentionActive => 2,
        super::CleanupSafety::Unknown => 3,
    }]);
    match evidence.memory_rate_per_mib_month {
        Some(rate) => {
            hasher.update([1]);
            hasher.update(rate.to_le_bytes());
        }
        None => hasher.update([0]),
    }
    match evidence.reserved_unit_rate_per_month {
        Some(rate) => {
            hasher.update([1]);
            hasher.update(rate.to_le_bytes());
        }
        None => hasher.update([0]),
    }
    EvidenceReference::from_bytes(hasher.finalize().into())
}

impl<'a> AdmittedContainerObservation<'a> {
    pub fn bind(
        finding: FindingView<'a>,
        observation: ContainerObservation<'a>,
    ) -> Result<Self, RecommendationError> {
        let selected = finding.finding().selected_provenance();
        if finding.resource() != observation.resource
            || finding.finding().rule_id() != observation.check.as_str().as_bytes()
            || selected.source() != observation.source
            || selected.evidence_reference() != observation.evidence_reference
            || selected.evidence_reference()
                != container_observation_reference(
                    observation.resource,
                    observation.check,
                    observation.evidence,
                    observation.source,
                    observation.period,
                )
            || finding.finding().period() != observation.period
            || match observation.check {
                CheckId::LowRequestedMemory => {
                    observation.resource.kind.as_str() != "AWS::ECS::TaskDefinition"
                        || observation.evidence.kind != super::ResourceKind::EcsTaskDefinition
                }
                CheckId::UnscheduledReservedCapacity => {
                    observation.resource.kind.as_str() != "AWS::ECS::Service"
                        || observation.evidence.kind != super::ResourceKind::EcsService
                }
            }
        {
            return Err(RecommendationError::EvidenceMismatch);
        }
        Ok(Self {
            finding,
            observation,
        })
    }

    #[must_use]
    pub fn classification(&self) -> Classification {
        super::classify(self.observation.check, self.observation.evidence)
    }
}

pub fn project_observation<'a>(
    finding: FindingView<'a>,
    observation: ContainerObservation<'a>,
    price: PricedItemRate<'_, '_>,
    billing_period: BillingPeriod,
    amount_buffer: &'a mut String,
) -> Result<Option<SavingsRecommendationInput<'a>>, RecommendationError> {
    let admitted = AdmittedContainerObservation::bind(finding, observation)?;
    project_admitted_observation(admitted, price, billing_period, amount_buffer)
}

pub fn project_admitted_observation<'a>(
    observation: AdmittedContainerObservation<'a>,
    price: PricedItemRate<'_, '_>,
    billing_period: BillingPeriod,
    amount_buffer: &'a mut String,
) -> Result<Option<SavingsRecommendationInput<'a>>, RecommendationError> {
    let assessment = ContainerAssessment {
        finding: observation.finding,
        check: observation.observation.check,
        evidence: observation.observation.evidence,
        classification: observation.classification(),
    };
    let context = ProjectionContext {
        price,
        period: billing_period,
    };
    project_recommendation(&assessment, &context, amount_buffer)
}

pub struct CurrentRecommendation<'a> {
    pub classification: Classification,
    pub eligibility: ConsumerEligibility,
    pub projection: Result<Option<SavingsRecommendationInput<'a>>, RecommendationError>,
}

pub fn assess_and_project_admitted<'a>(
    observation: AdmittedContainerObservation<'a>,
    price: PricedItemRate<'_, '_>,
    billing_period: BillingPeriod,
    amount_buffer: &'a mut String,
) -> CurrentRecommendation<'a> {
    let classification = observation.classification();
    let eligibility = eligibility_for_classification(observation.observation.check, classification);
    let projection =
        project_admitted_observation(observation, price, billing_period, amount_buffer);
    CurrentRecommendation {
        classification,
        eligibility,
        projection,
    }
}

pub fn assess_and_project_recommendation<'a>(
    finding: FindingView<'a>,
    check: CheckId,
    evidence: super::ContainerEvidence,
    context: &ProjectionContext<'_, '_>,
    amount_buffer: &'a mut String,
) -> CurrentRecommendation<'a> {
    let classification = super::classify(check, evidence);
    let eligibility = eligibility_for_classification(check, classification);
    let selected = finding.finding().selected_provenance();
    let observation = ContainerObservation::new(ContainerObservationInput {
        resource: finding.resource(),
        check,
        evidence,
        source: selected.source(),
        evidence_reference: selected.evidence_reference(),
        period: finding.finding().period(),
    });
    let projection = if matches!(classification, Classification::NotAssessed(_)) {
        Ok(None)
    } else {
        AdmittedContainerObservation::bind(finding, observation).and_then(|admitted| {
            project_admitted_observation(admitted, context.price, context.period, amount_buffer)
        })
    };
    CurrentRecommendation {
        classification,
        eligibility,
        projection,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct BatchRecommendation<'a> {
    check: CheckId,
    finding: FindingView<'a>,
    recommendation: SavingsRecommendationInput<'a>,
    price: PriceIdentity,
}

impl<'a> BatchRecommendation<'a> {
    pub fn new(
        assessment: &ContainerAssessment<'a>,
        recommendation: SavingsRecommendationInput<'a>,
        priced: PricedItemRate<'_, '_>,
    ) -> Result<Self, RecommendationError> {
        let ContainerAssessment {
            finding,
            check,
            evidence,
            classification,
        } = *assessment;
        let amount = recommendation
            .amount()
            .ok_or(RecommendationError::PriceMismatch)?
            .as_str()
            .parse::<i128>()
            .map_err(|_| RecommendationError::PriceMismatch)?;
        if recommendation.currency().as_str() != "USD" {
            return Err(RecommendationError::PriceMismatch);
        }
        require_monthly_period(recommendation.billing_period())?;
        if !matches!(
            finding.amount_basis(),
            AmountBasis::Gross { .. } | AmountBasis::Incremental { .. }
        ) {
            return Err(RecommendationError::PriceMismatch);
        }
        let expected_classification = super::classify(check, evidence);
        if expected_classification != classification {
            return Err(RecommendationError::CheckFindingMismatch);
        }
        let expected = SavingsRecommendationInput::new(
            finding,
            recommendation
                .amount()
                .map(|item_amount| item_amount.as_str()),
            recommendation.currency().as_str(),
            recommendation.billing_period(),
        )?;
        if finding.finding().rule_id() != check.as_str().as_bytes() || expected != recommendation {
            return Err(RecommendationError::CheckFindingMismatch);
        }
        if !matches!(classification, Classification::Priced { monthly_savings } if monthly_savings == amount)
            || recommendation.currency().as_str() != "USD"
        {
            return Err(RecommendationError::PriceMismatch);
        }
        let price = price_identity(&finding, check, &evidence, &priced, amount)?;
        Ok(Self {
            check,
            finding,
            recommendation,
            price,
        })
    }
}

fn same_terms(
    left: &SavingsRecommendationInput<'_>,
    right: &SavingsRecommendationInput<'_>,
) -> bool {
    left.currency() == right.currency()
        && left.billing_period() == right.billing_period()
        && left.evidence_reference() == right.evidence_reference()
        && left.evidence_period() == right.evidence_period()
}

pub fn deduplicate_batch<'a>(
    batch: &[BatchRecommendation<'a>],
) -> Result<Vec<SavingsRecommendationInput<'a>>, RecommendationError> {
    if batch.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(RecommendationError::TooManyRecommendations);
    }
    let mut seen = crate::waste::live_consumer::FirstSeen::try_new(
        batch.len(),
        RecommendationError::Allocation,
    )?;
    let mut unique = crate::try_vec_exact(batch.len(), RecommendationError::Allocation)?;
    for item in batch {
        match seen.prior((item.check.as_str(), item.finding.resource()), item) {
            Some(existing) => reject_conflicting_batch_item(existing, item)?,
            None => unique.push(item.recommendation),
        }
    }
    Ok(unique)
}

fn reject_conflicting_batch_item<'a>(
    existing: &BatchRecommendation<'a>,
    item: &BatchRecommendation<'a>,
) -> Result<(), RecommendationError> {
    if existing.recommendation.amount() != item.recommendation.amount() {
        return Err(RecommendationError::ConflictingAmount {
            finding_id: item.finding.stable_id(),
        });
    }
    if existing.finding == item.finding
        && existing.recommendation.finding_id() == item.recommendation.finding_id()
        && existing.price == item.price
        && same_terms(&existing.recommendation, &item.recommendation)
    {
        return Ok(());
    }
    Err(RecommendationError::ConflictingEvidence {
        finding_id: item.finding.stable_id(),
    })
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
