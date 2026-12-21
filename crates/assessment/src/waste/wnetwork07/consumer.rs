//! Production consumer binding inventory evidence to the real networking
//! pricer. No hygiene observation in this module constructs a price.

use super::{
    Assessment, ChargeEvidence, Currency as WasteCurrency, Decision, Evidence, Guidance,
    HOUR_SCALE, Interval, LOOKBACK_HOURS, NetworkKind, POLICIES, Policy, PolicyId, PriceSource,
    UnknownReason, UnpricedReason, assess, policy_kind, scaled_to_minor,
};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::ops::networking_cost::{
    NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
use crate::prices::p01::{Currency, Money};
use crate::prices::p02::PriceIndex;
use crate::prices::p06::{ComponentCharge, NetworkingComponent};
use crate::prices::quote::UnpricedReason as QuoteUnpricedReason;
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use inventory_core::inventory::{Region, ResourceKey};
use std::collections::BTreeMap;
use thiserror::Error;

/// Absolute inventory scope attested for an observation or its usage rows.
/// The consumer requires both scopes to describe the same resource, region,
/// and complete interval before it will resolve a price.
#[derive(Clone, Copy, Debug)]
pub struct Scope<'a> {
    pub resource: &'a ResourceKey,
    pub region: &'a Region,
    pub interval: Interval,
}

#[derive(Clone, Copy, Debug)]
pub struct ConsumerInput<'a> {
    pub id: PolicyId,
    pub observation: Evidence,
    pub observation_scope: Scope<'a>,
    pub usage_scope: Scope<'a>,
    pub networking: NetworkingEvidence<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceProvenance {
    pub publication_timestamp: String,
    pub source_sha256: [u8; 32],
    pub rate_identity: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumerAssessment {
    pub subject: ResourceKey,
    pub policy: Policy,
    pub observation: Evidence,
    pub assessment: Assessment,
    pub amount: Option<Money>,
    pub provenance: Option<PriceProvenance>,
}

impl ConsumerAssessment {
    pub fn key(&self) -> PublicationKey {
        PublicationKey {
            subject: self.subject.clone(),
            id: self.policy.id,
        }
    }

    fn conflict(&self) -> Self {
        let mut conflict = self.clone();
        conflict.assessment.decision = Decision::Unknown(UnknownReason::ConflictingEvidence);
        conflict.assessment.guidance = Guidance::None;
        conflict.assessment.charge = empty_charge();
        conflict.amount = None;
        conflict.provenance = None;
        conflict
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PublicationKey {
    pub subject: ResourceKey,
    pub id: PolicyId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishOutcome {
    Published,
    Duplicate,
    Conflict,
    Recovered,
}

#[derive(Debug, Default)]
pub struct Publication {
    items: BTreeMap<PublicationKey, ConsumerAssessment>,
}

#[derive(Debug, Error)]
pub enum ConsumerError {
    #[error("networking price resolution failed: {0}")]
    Pricing(#[from] NetworkingCostError),
    #[error("a subject must have exactly one component usage record")]
    AmbiguousSubjectComponents,
    #[error("the requested networking policy has no metadata")]
    MissingPolicyMetadata,
    #[error("the production pricer returned no charge for a requested component")]
    MissingComponentCharge,
    #[error("the production pricer returned a non-USD charge")]
    UnsupportedCurrency,
    #[error("the production pricer returned an unrepresentable monetary amount")]
    AmountConversion,
    #[error("published network savings exceed the supported total")]
    SavingsOverflow,
}

/// Batch output is deduplicated by subject and policy. Savings include only
/// priced assessments that survived evidence conflict resolution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkReport {
    pub assessments: Vec<ConsumerAssessment>,
    pub total_savings_minor: i128,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublishedNetworkReport {
    pub network: NetworkReport,
    pub savings_csv: String,
}

#[derive(Debug, Error)]
pub enum ReportPublicationError {
    #[error(transparent)]
    Consumer(#[from] ConsumerError),
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
    #[error("network observation is not bound to its exact report finding")]
    FindingBinding,
    #[error("network observation batch exceeds the report recommendation limit")]
    TooManyRows,
    #[error("priced network assessment has no USD amount")]
    MissingPricedAmount,
    #[error("network report allocation failed")]
    Allocation,
    #[error("network report amount cannot be represented as a USD decimal")]
    AmountNotRepresentable,
}

/// Consume a batch through the production pricing adapter, bind every result
/// to a current finding in the deployed assessment report, then publish the
/// existing savings CSV projection. Validation or projection failure returns
/// no report, and non-priced decisions become rows with explicitly unknown
/// savings coverage.
pub fn assess_and_publish_batch<'view>(
    index: &PriceIndex,
    view: &'view AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[(ConsumerInput<'_>, FindingView<'view>)],
) -> Result<PublishedNetworkReport, ReportPublicationError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ReportPublicationError::TooManyRows);
    }
    for (input, finding) in rows {
        let Some(period) = u64::try_from(input.observation_scope.interval.end_hour).ok() else {
            return Err(ReportPublicationError::FindingBinding);
        };
        if finding.resource() != input.networking.resource
            || finding.finding().rule_id() != input.id.as_str().as_bytes()
            || finding.finding().subject_key() != input.networking.resource.id.as_str().as_bytes()
            || finding.finding().period() != period
            || !view.findings().any(|candidate| candidate == *finding)
        {
            return Err(ReportPublicationError::FindingBinding);
        }
    }

    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(rows.len())
        .map_err(|_| ReportPublicationError::Allocation)?;
    inputs.extend(rows.iter().map(|(input, _)| *input));
    let network = assess_batch(index, &inputs)?;
    let mut amounts = Vec::new();
    let mut recommendations = Vec::new();
    amounts
        .try_reserve_exact(network.assessments.len())
        .map_err(|_| ReportPublicationError::Allocation)?;
    recommendations
        .try_reserve_exact(network.assessments.len())
        .map_err(|_| ReportPublicationError::Allocation)?;
    for result in &network.assessments {
        let amount = match result.assessment.decision {
            Decision::Priced { .. } => Some(
                result
                    .amount
                    .ok_or(ReportPublicationError::MissingPricedAmount)
                    .and_then(usd_amount_text)?,
            ),
            _ => None,
        };
        amounts.push(amount);
    }
    for (result, amount) in network.assessments.iter().zip(&amounts) {
        let mut finding = None;
        for (_, candidate) in rows.iter().filter(|(input, _)| {
            input.id == result.policy.id && input.networking.resource == &result.subject
        }) {
            if finding.is_some_and(|existing| existing != *candidate) {
                return Err(ReportPublicationError::FindingBinding);
            }
            finding = Some(*candidate);
        }
        let finding = finding.ok_or(ReportPublicationError::FindingBinding)?;
        recommendations.push(
            SavingsRecommendationInput::new(
                finding,
                amount.as_deref(),
                "USD",
                BillingPeriod::Monthly,
            )
            .map_err(|_| ReportPublicationError::AmountNotRepresentable)?,
        );
    }
    let savings_csv = encode_savings_csv(view, safe_report, &recommendations)?;
    Ok(PublishedNetworkReport {
        network,
        savings_csv,
    })
}

fn usd_amount_text(amount: Money) -> Result<String, ReportPublicationError> {
    if amount.currency().code() != *b"USD" || amount.scaled_units() < 0 {
        return Err(ReportPublicationError::AmountNotRepresentable);
    }
    let value = amount.scaled_units();
    let whole = value / 10_000_000_000;
    let fraction = u64::try_from(value % 10_000_000_000)
        .map_err(|_| ReportPublicationError::AmountNotRepresentable)?;
    let mut text = format!("{whole}.{fraction:010}");
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    Ok(text)
}

pub fn assess_batch(
    index: &PriceIndex,
    inputs: &[ConsumerInput<'_>],
) -> Result<NetworkReport, ConsumerError> {
    let mut publication = Publication::new();
    for input in inputs {
        publication.publish(consume(index, *input)?);
    }
    let assessments = publication.items.into_values().collect::<Vec<_>>();
    let total_savings_minor = assessments.iter().try_fold(0_i128, |total, item| {
        total
            .checked_add(item.assessment.savings_minor().unwrap_or(0))
            .ok_or(ConsumerError::SavingsOverflow)
    })?;
    Ok(NetworkReport {
        assessments,
        total_savings_minor,
    })
}

fn conflict_assessment(input: &ConsumerInput<'_>, policy: Policy) -> ConsumerAssessment {
    let mut assessment = assess(
        input.id,
        policy_kind(input.id),
        input.observation,
        empty_charge(),
    );
    assessment.decision = Decision::Unknown(UnknownReason::ConflictingEvidence);
    assessment.guidance = Guidance::None;
    assessment.charge = empty_charge();
    ConsumerAssessment {
        subject: input.networking.resource.clone(),
        policy,
        observation: input.observation,
        assessment,
        amount: None,
        provenance: None,
    }
}

fn empty_charge() -> ChargeEvidence {
    ChargeEvidence {
        quantity_scaled: None,
        amount_minor: None,
        currency: None,
        source: None,
        provenance_present: false,
        unpriced_reason: None,
    }
}

fn component(id: PolicyId) -> NetworkingComponent {
    match policy_kind(id) {
        NetworkKind::VpcEndpoint => NetworkingComponent::VpcEndpoint,
        NetworkKind::PublicIpv4 => NetworkingComponent::PublicIpv4,
    }
}

/// Bind only inventory kinds accepted by the production networking pricer.
/// VPCEndpointService has no supported rate binding and must remain a
/// wrong-kind result rather than borrowing VPCEndpoint rates.
fn supports_kind(id: PolicyId, resource: &ResourceKey) -> bool {
    match policy_kind(id) {
        NetworkKind::VpcEndpoint => resource.kind.as_str() == "AWS::EC2::VPCEndpoint",
        NetworkKind::PublicIpv4 => resource.kind.as_str() == "AWS::EC2::EIP",
    }
}

fn policy_service_code(id: PolicyId) -> &'static str {
    match id {
        PolicyId::UnreferencedEndpoint => "AmazonVPC",
        PolicyId::DisabledRegionRetainedAddress => "AmazonEC2",
    }
}

fn policy_offer_matches(
    index: &PriceIndex,
    id: PolicyId,
    components: &[crate::prices::p06::ComponentRateSpec<'_>; 4],
) -> bool {
    let expected_service = policy_service_code(id);
    let Some(spec) = components
        .iter()
        .find(|spec| spec.component == component(id))
    else {
        return false;
    };
    if spec.service_code != expected_service
        || !spec
            .dimensions
            .iter()
            .any(|(key, value)| *key == "servicecode" && *value == expected_service)
    {
        return false;
    }
    index.sku(spec.sku, spec.dimensions).is_some_and(|offer| {
        offer
            .dimensions()
            .iter()
            .any(|(key, value)| key == "servicecode" && value == expected_service)
    })
}

fn unpriced_assessment(
    input: &ConsumerInput<'_>,
    policy: Policy,
    quantity: i128,
) -> ConsumerAssessment {
    let charge = ChargeEvidence {
        quantity_scaled: Some(quantity),
        unpriced_reason: Some(UnpricedReason::RateUnavailable),
        ..empty_charge()
    };
    let assessment = assess(input.id, policy_kind(input.id), input.observation, charge);
    ConsumerAssessment {
        subject: input.networking.resource.clone(),
        policy,
        observation: input.observation,
        assessment,
        amount: None,
        provenance: None,
    }
}

fn unpriced_reason(reason: QuoteUnpricedReason) -> UnpricedReason {
    match reason {
        QuoteUnpricedReason::AmbiguousSku
        | QuoteUnpricedReason::AmbiguousDimension
        | QuoteUnpricedReason::AmbiguousRate => UnpricedReason::AmbiguousRate,
        _ => UnpricedReason::RateUnavailable,
    }
}

/// Resolve one subject through the production networking pricer. Kind
/// mismatches are pure `NoMatch` results and never reach rate resolution.
pub fn consume(
    index: &PriceIndex,
    input: ConsumerInput<'_>,
) -> Result<ConsumerAssessment, ConsumerError> {
    let resource = input.networking.resource;
    let policy = *POLICIES
        .iter()
        .find(|policy| policy.id == input.id)
        .ok_or(ConsumerError::MissingPolicyMetadata)?;
    if !supports_kind(input.id, resource) {
        let observed_kind = match policy_kind(input.id) {
            NetworkKind::VpcEndpoint => NetworkKind::PublicIpv4,
            NetworkKind::PublicIpv4 => NetworkKind::VpcEndpoint,
        };
        let assessment = assess(input.id, observed_kind, input.observation, empty_charge());
        return Ok(ConsumerAssessment {
            subject: resource.clone(),
            policy,
            observation: input.observation,
            assessment,
            amount: None,
            provenance: None,
        });
    }
    // Probe the pure evidence boundary before touching the pricer. Only a
    // complete evidence record reaches the quantity/price join; all other
    // probe results are already final and must not become pricing errors.
    let evidence_assessment = assess(
        input.id,
        policy_kind(input.id),
        input.observation,
        empty_charge(),
    );
    if evidence_assessment.decision != Decision::Unknown(UnknownReason::MissingQuantity) {
        return Ok(ConsumerAssessment {
            subject: resource.clone(),
            policy,
            observation: input.observation,
            assessment: evidence_assessment,
            amount: None,
            provenance: None,
        });
    }
    let scopes_match = input.observation_scope.resource == resource
        && input.usage_scope.resource == resource
        && input.observation_scope.region == &resource.region
        && input.usage_scope.region == &resource.region
        && input.observation.interval == Some(input.observation_scope.interval)
        && input.observation_scope.interval == input.usage_scope.interval;
    if !scopes_match {
        return Ok(conflict_assessment(&input, policy));
    }
    let wanted = component(input.id);
    let matching = input
        .networking
        .resources
        .iter()
        .filter(|usage| usage.component == wanted)
        .count();
    if matching != 1 {
        return Err(ConsumerError::AmbiguousSubjectComponents);
    }
    let quantity = input
        .networking
        .resources
        .iter()
        .find(|usage| usage.component == wanted)
        .ok_or(ConsumerError::AmbiguousSubjectComponents)?
        .hours
        .scaled_units();
    if quantity < 0 || quantity != i128::from(LOOKBACK_HOURS) * HOUR_SCALE {
        let charge = ChargeEvidence {
            quantity_scaled: Some(quantity),
            ..empty_charge()
        };
        let assessment = assess(input.id, policy_kind(input.id), input.observation, charge);
        return Ok(ConsumerAssessment {
            subject: resource.clone(),
            policy,
            observation: input.observation,
            assessment,
            amount: None,
            provenance: None,
        });
    }
    if !policy_offer_matches(index, input.id, input.networking.components) {
        return Ok(unpriced_assessment(input, policy, quantity));
    }
    let price = resolve_networking_price(index, input.networking)?;
    let charge = price
        .charges()
        .iter()
        .find(|charge| charge.component() == wanted)
        .copied()
        .ok_or(ConsumerError::MissingComponentCharge)?;
    if let ComponentCharge::Priced(priced) = charge {
        if priced.billed_hours().scaled_units() != quantity {
            return Ok(conflict_assessment(&input, policy));
        }
    }
    let (charge_evidence, amount, provenance) = charge_parts(&price, charge, quantity)?;
    let assessment = assess(
        input.id,
        policy_kind(input.id),
        input.observation,
        charge_evidence,
    );
    let (amount, provenance) = match assessment.decision {
        Decision::Priced { .. } | Decision::BelowThreshold { .. } => (amount, provenance),
        _ => (None, None),
    };
    Ok(ConsumerAssessment {
        subject: resource.clone(),
        policy,
        observation: input.observation,
        assessment,
        amount,
        provenance,
    })
}

fn charge_parts(
    price: &crate::prices::p06::NetworkingFixedPrice<'_>,
    charge: ComponentCharge<'_>,
    quantity: i128,
) -> Result<(ChargeEvidence, Option<Money>, Option<PriceProvenance>), ConsumerError> {
    match charge {
        ComponentCharge::Priced(priced) => {
            let amount = priced.amount();
            if amount.currency() != Currency::USD {
                return Err(ConsumerError::UnsupportedCurrency);
            }
            let amount_minor =
                scaled_to_minor(amount.scaled_units()).ok_or(ConsumerError::AmountConversion)?;
            let evidence = ChargeEvidence {
                quantity_scaled: Some(quantity),
                amount_minor: Some(amount_minor),
                currency: Some(WasteCurrency::Usd),
                source: Some(PriceSource::AwsPriceIndex),
                provenance_present: true,
                unpriced_reason: None,
            };
            let provenance = PriceProvenance {
                publication_timestamp: price.source().publication_timestamp().to_owned(),
                source_sha256: *price.source().source_sha256(),
                rate_identity: priced.rate().identity().to_owned(),
            };
            Ok((evidence, Some(amount), Some(provenance)))
        }
        ComponentCharge::Unpriced { reason, .. } => {
            let evidence = ChargeEvidence {
                quantity_scaled: Some(quantity),
                amount_minor: None,
                currency: None,
                source: None,
                provenance_present: false,
                unpriced_reason: Some(unpriced_reason(reason)),
            };
            Ok((evidence, None, None))
        }
    }
}

impl Publication {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn items(&self) -> &BTreeMap<PublicationKey, ConsumerAssessment> {
        &self.items
    }

    /// Exact duplicates are idempotent. Different evidence for an occupied
    /// key immediately replaces any prior success with an explicit conflict;
    /// a later valid observation can recover that conflict without a stale bill.
    pub fn publish(&mut self, incoming: ConsumerAssessment) -> PublishOutcome {
        let key = incoming.key();
        match self.items.get(&key) {
            None => {
                self.items.insert(key, incoming);
                PublishOutcome::Published
            }
            Some(existing) if *existing == incoming => PublishOutcome::Duplicate,
            Some(existing)
                if existing.assessment.decision
                    == Decision::Unknown(UnknownReason::ConflictingEvidence)
                    && incoming.assessment.decision
                        != Decision::Unknown(UnknownReason::ConflictingEvidence) =>
            {
                self.items.insert(key, incoming);
                PublishOutcome::Recovered
            }
            Some(_) => {
                let conflict = incoming.conflict();
                self.items.insert(key, conflict);
                PublishOutcome::Conflict
            }
        }
    }
}

#[cfg(test)]
#[path = "consumer_tests.rs"]
mod tests;
