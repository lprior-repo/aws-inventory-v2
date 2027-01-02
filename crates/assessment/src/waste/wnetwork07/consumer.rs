use super::{
    Assessment, ChargeEvidence, Currency as WasteCurrency, Decision, DependencyScope, Evidence,
    Guidance, HOUR_SCALE, Interval, LOOKBACK_HOURS, NetworkKind, POLICIES, Policy, PolicyId,
    PriceSource, UnknownReason, UnpricedReason, assess, interval_valid, policy_kind,
    scaled_to_minor,
};
use crate::evidence::fact::EvidenceReference;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::ops::networking_cost::{
    AddressOwnership, NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
use crate::prices::p01::{Currency, Money};
use crate::prices::p02::PriceIndex;
use crate::prices::p06::{BytesRateSpec, ComponentCharge, ComponentRateSpec, NetworkingComponent};
use crate::prices::quote::UnpricedReason as QuoteUnpricedReason;
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_RECOMMENDATIONS, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use crate::waste::decimal::{Style, scaled};
use inventory_core::inventory::{Region, ResourceKey};
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use thiserror::Error;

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

impl ConsumerInput<'_> {
    pub fn evidence_reference(&self, source: &[u8]) -> Result<EvidenceReference, ConsumerError> {
        let mut hash = Sha256::new();
        hash.update(b"aws-inventory/wnetwork07-observation/v2\0");
        hash_part(&mut hash, source)?;
        hash.update(self.id.indexed().to_le_bytes());
        hash_resource(&mut hash, self.networking.resource)?;
        hash_scope(&mut hash, &self.observation_scope)?;
        hash_scope(&mut hash, &self.usage_scope)?;
        hash_evidence(&mut hash, &self.observation);
        hash_length(&mut hash, self.networking.resources.len())?;
        for resource in self.networking.resources {
            hash_component(&mut hash, resource.component)?;
            hash.update(resource.hours.scaled_units().to_le_bytes());
            hash_optional_bytes(&mut hash, resource.shared_address.map(str::as_bytes))?;
        }
        match self.networking.ownership {
            AddressOwnership::Unattested => {
                hash.update([0]);
            }
            AddressOwnership::Complete { owned } => {
                hash.update([1]);
                hash_length(&mut hash, owned.len())?;
                for address in owned {
                    hash_part(&mut hash, address.as_bytes())?;
                }
            }
        }
        hash_optional_i128(&mut hash, self.networking.variable_bytes.as_ref());
        hash_length(&mut hash, self.networking.components.len())?;
        for spec in self.networking.components {
            hash_rate_spec(&mut hash, spec)?;
        }
        match self.networking.bytes_spec {
            Some(spec) => {
                hash.update([1]);
                hash_bytes_rate_spec(&mut hash, &spec)?;
            }
            None => hash.update([0]),
        }
        let price_date = self.networking.at.date();
        hash.update(price_date.year().to_le_bytes());
        hash.update([price_date.month(), price_date.day()]);
        hash.update(self.networking.at.second_of_day().to_le_bytes());
        hash_part(
            &mut hash,
            self.networking.resource.region.as_str().as_bytes(),
        )?;
        Ok(EvidenceReference::from_bytes(hash.finalize().into()))
    }
}

fn hash_length(hash: &mut Sha256, value: usize) -> Result<(), ConsumerError> {
    let length = u64::try_from(value).map_err(|_| ConsumerError::LengthOverflow)?;
    hash.update(length.to_le_bytes());
    Ok(())
}

fn hash_part(hash: &mut Sha256, value: &[u8]) -> Result<(), ConsumerError> {
    hash_length(hash, value.len())?;
    hash.update(value);
    Ok(())
}

fn hash_optional_bytes(hash: &mut Sha256, value: Option<&[u8]>) -> Result<(), ConsumerError> {
    match value {
        Some(present_value) => {
            hash.update([1]);
            hash_part(hash, present_value)?;
        }
        None => hash.update([0]),
    }
    Ok(())
}

fn hash_optional_i128(hash: &mut Sha256, value: Option<&i128>) {
    match value {
        Some(present_value) => {
            hash.update([1]);
            hash.update(present_value.to_le_bytes());
        }
        None => hash.update([0]),
    }
}

fn hash_str_pairs(hash: &mut Sha256, values: &[(&str, &str)]) -> Result<(), ConsumerError> {
    hash_length(hash, values.len())?;
    for (key, value) in values {
        hash_part(hash, key.as_bytes())?;
        hash_part(hash, value.as_bytes())?;
    }
    Ok(())
}

fn hash_strs(hash: &mut Sha256, values: &[&str]) -> Result<(), ConsumerError> {
    hash_length(hash, values.len())?;
    for value in values {
        hash_part(hash, value.as_bytes())?;
    }
    Ok(())
}

fn hash_rate_spec(hash: &mut Sha256, spec: &ComponentRateSpec<'_>) -> Result<(), ConsumerError> {
    hash_component(hash, spec.component)?;
    for value in [
        spec.sku,
        spec.service_code,
        spec.dimension_code,
        spec.term_type,
    ] {
        hash_part(hash, value.as_bytes())?;
    }
    hash_str_pairs(hash, spec.dimensions)?;
    hash_str_pairs(hash, spec.term_attributes)?;
    hash_strs(hash, spec.applicable_to)?;
    Ok(())
}

fn hash_bytes_rate_spec(hash: &mut Sha256, spec: &BytesRateSpec<'_>) -> Result<(), ConsumerError> {
    for value in [
        spec.sku,
        spec.service_code,
        spec.dimension_code,
        spec.term_type,
    ] {
        hash_part(hash, value.as_bytes())?;
    }
    hash_str_pairs(hash, spec.dimensions)?;
    hash_str_pairs(hash, spec.term_attributes)?;
    hash_strs(hash, spec.applicable_to)?;
    Ok(())
}

fn hash_resource(hash: &mut Sha256, resource: &ResourceKey) -> Result<(), ConsumerError> {
    for value in [
        resource.account.as_str(),
        resource.region.as_str(),
        resource.kind.as_str(),
        resource.id.as_str(),
    ] {
        hash_part(hash, value.as_bytes())?;
    }
    Ok(())
}

fn hash_scope(hash: &mut Sha256, scope: &Scope<'_>) -> Result<(), ConsumerError> {
    hash_resource(hash, scope.resource)?;
    hash_part(hash, scope.region.as_str().as_bytes())?;
    hash.update(scope.interval.start_hour.to_le_bytes());
    hash.update(scope.interval.end_hour.to_le_bytes());
    Ok(())
}

fn hash_evidence(hash: &mut Sha256, evidence: &Evidence) {
    for value in [
        evidence.deployed,
        evidence.region_enabled,
        evidence.address_retained,
    ] {
        hash.update([match value {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        }]);
    }
    match evidence.interval {
        Some(interval) => {
            hash.update([1]);
            hash.update(interval.start_hour.to_le_bytes());
            hash.update(interval.end_hour.to_le_bytes());
        }
        None => hash.update([0]),
    }
    match evidence.dependency_scope {
        Some(DependencyScope::Complete { active_references }) => {
            hash.update([1]);
            hash.update(active_references.to_le_bytes());
        }
        None => hash.update([0]),
    }
    hash.update([
        u8::from(evidence.protected),
        u8::from(evidence.retention_required),
    ]);
}

fn hash_component(hash: &mut Sha256, component: NetworkingComponent) -> Result<(), ConsumerError> {
    let code = [
        (NetworkingComponent::PublicIpv4, 0),
        (NetworkingComponent::NatGateway, 1),
        (NetworkingComponent::VpcEndpoint, 2),
        (NetworkingComponent::LoadBalancer, 3),
    ]
    .into_iter()
    .find_map(|(kind, code)| (component == kind).then_some(code))
    .ok_or(ConsumerError::UnsupportedComponent)?;
    hash.update([code]);
    Ok(())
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
    #[must_use]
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
    #[error("a networking component has no stable evidence identifier")]
    UnsupportedComponent,
    #[error("an evidence field length exceeds the reference encoding")]
    LengthOverflow,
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

fn validate_report_rows<'view>(
    view: &'view AssessmentView<'_>,
    rows: &[(ConsumerInput<'_>, FindingView<'view>)],
) -> Result<(), ReportPublicationError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ReportPublicationError::TooManyRows);
    }
    for (input, finding) in rows {
        let period = u64::try_from(input.observation_scope.interval.end_hour)
            .map_err(|_| ReportPublicationError::FindingBinding)?;
        let source = finding.finding().evidence_source();
        let linked_observation = view.sections().iter().any(|section| {
            section
                .findings()
                .iter()
                .any(|candidate| candidate == finding)
                && section.source_links().iter().any(|link| {
                    link.resource() == input.networking.resource && link.evidence_source() == source
                })
                && section.resource_coverage().iter().any(|coverage| {
                    coverage.resource() == input.networking.resource
                        && coverage.eligibility() == crate::evidence::fact::Eligibility::Eligible
                        && coverage.observed()
                        && coverage.evidence_source() == source
                })
        });
        if finding.resource() != input.networking.resource
            || finding.finding().rule_id() != input.id.as_str().as_bytes()
            || finding.finding().rule_version() != b"1"
            || finding.finding().subject_key() != input.networking.resource.id.as_str().as_bytes()
            || finding.finding().period() != period
            || finding.finding().selected_provenance().evidence_reference()
                != input
                    .evidence_reference(source)
                    .map_err(|_| ReportPublicationError::FindingBinding)?
            || !linked_observation
            || !view.findings().any(|candidate| candidate == *finding)
        {
            return Err(ReportPublicationError::FindingBinding);
        }
    }
    Ok(())
}

fn report_amounts(
    assessments: &[ConsumerAssessment],
) -> Result<Vec<Option<String>>, ReportPublicationError> {
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(assessments.len())
        .map_err(|_| ReportPublicationError::Allocation)?;
    for result in assessments {
        let amount = match result.assessment.decision {
            Decision::Priced { .. } => match result.amount.as_ref() {
                Some(amount)
                    if amount.currency().code() == *b"USD" && amount.scaled_units() > 0 =>
                    Some(usd_amount_text(amount)?),
                _ => None,
            },
            Decision::BelowThreshold { .. }
            | Decision::Unpriced(_)
            | Decision::NoMatch
            | Decision::Unknown(_) => None,
        };
        amounts.push(amount);
    }
    Ok(amounts)
}

pub fn assess_and_publish_batch<'view>(
    index: &PriceIndex,
    view: &'view AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[(ConsumerInput<'_>, FindingView<'view>)],
) -> Result<PublishedNetworkReport, ReportPublicationError> {
    validate_report_rows(view, rows)?;
    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(rows.len())
        .map_err(|_| ReportPublicationError::Allocation)?;
    inputs.extend(rows.iter().map(|(input, _)| *input));
    let network = assess_batch(index, &inputs)?;
    let amounts = report_amounts(&network.assessments)?;
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(network.assessments.len())
        .map_err(|_| ReportPublicationError::Allocation)?;
    for (result, amount) in network.assessments.iter().zip(&amounts) {
        let finding = select_finding(rows, result);
        let resolved_finding = finding.ok_or(ReportPublicationError::FindingBinding)?;
        recommendations.push(
            SavingsRecommendationInput::new(
                resolved_finding,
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
fn select_finding<'view>(
    rows: &[(ConsumerInput<'_>, FindingView<'view>)],
    result: &ConsumerAssessment,
) -> Option<FindingView<'view>> {
    let mut finding = None;
    for (_, candidate) in rows.iter().filter(|(input, _)| {
        input.id == result.policy.id && input.networking.resource == &result.subject
    }) {
        let replace = finding.is_some_and(|existing: FindingView<'_>| {
            candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                .as_bytes()
                < existing
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
                    .as_bytes()
        });
        if finding.is_none() || replace {
            finding = Some(*candidate);
        }
    }
    finding
}

fn usd_amount_text(amount: &Money) -> Result<String, ReportPublicationError> {
    if amount.currency().code() != *b"USD" || amount.scaled_units() < 0 {
        return Err(ReportPublicationError::AmountNotRepresentable);
    }
    Ok(scaled(amount.scaled_units(), Style::Compact))
}

pub fn assess_batch(
    index: &PriceIndex,
    inputs: &[ConsumerInput<'_>],
) -> Result<NetworkReport, ConsumerError> {
    let mut publication = Publication::new();
    for input in inputs {
        publication.publish(&consume(index, input)?);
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

fn conflict_assessment(input: &ConsumerInput<'_>, policy: &Policy) -> ConsumerAssessment {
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
        policy: *policy,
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
    policy: &Policy,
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
        policy: *policy,
        observation: input.observation,
        assessment,
        amount: None,
        provenance: None,
    }
}

fn assessment_without_amount(
    input: &ConsumerInput<'_>,
    policy: &Policy,
    assessment: &Assessment,
) -> ConsumerAssessment {
    ConsumerAssessment {
        subject: input.networking.resource.clone(),
        policy: *policy,
        observation: input.observation,
        assessment: *assessment,
        amount: None,
        provenance: None,
    }
}

fn scopes_match(input: &ConsumerInput<'_>) -> bool {
    let resource = input.networking.resource;
    input.observation_scope.resource == resource
        && input.usage_scope.resource == resource
        && input.observation_scope.region == &resource.region
        && input.usage_scope.region == &resource.region
        && input.observation.interval == Some(input.observation_scope.interval)
        && input.observation_scope.interval == input.usage_scope.interval
        && interval_valid(input.observation_scope.interval)
}

fn requested_quantity(
    input: &ConsumerInput<'_>,
    wanted: NetworkingComponent,
) -> Result<i128, ConsumerError> {
    let matching = input
        .networking
        .resources
        .iter()
        .filter(|usage| usage.component == wanted)
        .count();
    if matching != 1 {
        return Err(ConsumerError::AmbiguousSubjectComponents);
    }
    input
        .networking
        .resources
        .iter()
        .find(|usage| usage.component == wanted)
        .map(|usage| usage.hours.scaled_units())
        .ok_or(ConsumerError::AmbiguousSubjectComponents)
}

fn unpriced_reason(reason: QuoteUnpricedReason) -> UnpricedReason {
    match reason {
        QuoteUnpricedReason::AmbiguousSku
        | QuoteUnpricedReason::AmbiguousDimension
        | QuoteUnpricedReason::AmbiguousRate => UnpricedReason::AmbiguousRate,
        QuoteUnpricedReason::SkuAbsent
        | QuoteUnpricedReason::UnknownDimension
        | QuoteUnpricedReason::TermAbsent
        | QuoteUnpricedReason::CurrencyAbsent
        | QuoteUnpricedReason::EffectiveDateAbsent
        | QuoteUnpricedReason::TierAbsent
        | QuoteUnpricedReason::NoMatchingRate
        | QuoteUnpricedReason::UnmatchedDimensions => UnpricedReason::RateUnavailable,
    }
}

pub fn consume(
    index: &PriceIndex,
    input: &ConsumerInput<'_>,
) -> Result<ConsumerAssessment, ConsumerError> {
    let resource = input.networking.resource;
    let policy = POLICIES
        .iter()
        .find(|policy| policy.id == input.id)
        .ok_or(ConsumerError::MissingPolicyMetadata)?;
    if !supports_kind(input.id, resource) {
        let observed_kind = match policy_kind(input.id) {
            NetworkKind::VpcEndpoint => NetworkKind::PublicIpv4,
            NetworkKind::PublicIpv4 => NetworkKind::VpcEndpoint,
        };
        let assessment = assess(input.id, observed_kind, input.observation, empty_charge());
        return Ok(assessment_without_amount(input, policy, &assessment));
    }
    let evidence_assessment = assess(
        input.id,
        policy_kind(input.id),
        input.observation,
        empty_charge(),
    );
    if evidence_assessment.decision != Decision::Unknown(UnknownReason::MissingQuantity) {
        return Ok(assessment_without_amount(
            input,
            policy,
            &evidence_assessment,
        ));
    }
    if !scopes_match(input) {
        return Ok(conflict_assessment(input, policy));
    }
    let wanted = component(input.id);
    let quantity = requested_quantity(input, wanted)?;
    let expected_quantity = i128::from(LOOKBACK_HOURS).checked_mul(HOUR_SCALE);
    if quantity < 0 || Some(quantity) != expected_quantity {
        let charge = ChargeEvidence {
            quantity_scaled: Some(quantity),
            ..empty_charge()
        };
        let assessment = assess(input.id, policy_kind(input.id), input.observation, charge);
        return Ok(assessment_without_amount(input, policy, &assessment));
    }
    if !policy_offer_matches(index, input.id, input.networking.components) {
        return Ok(unpriced_assessment(input, policy, quantity));
    }
    priced_assessment(index, input, policy, wanted, quantity)
}

fn priced_assessment(
    index: &PriceIndex,
    input: &ConsumerInput<'_>,
    policy: &Policy,
    wanted: NetworkingComponent,
    quantity: i128,
) -> Result<ConsumerAssessment, ConsumerError> {
    let price = resolve_networking_price(index, input.networking)?;
    let charge = price
        .charges()
        .iter()
        .find(|charge| charge.component() == wanted)
        .copied()
        .ok_or(ConsumerError::MissingComponentCharge)?;
    if let ComponentCharge::Priced(priced) = charge
        && priced.billed_hours().scaled_units() != quantity
    {
        return Ok(conflict_assessment(input, policy));
    }
    let (charge_evidence, amount, provenance) = charge_parts(&price, &charge, quantity)?;
    let assessment = assess(
        input.id,
        policy_kind(input.id),
        input.observation,
        charge_evidence,
    );
    let (amount, provenance) = match assessment.decision {
        Decision::Priced { .. } | Decision::BelowThreshold { .. } => (amount, provenance),
        Decision::Unpriced(_) | Decision::NoMatch | Decision::Unknown(_) => (None, None),
    };
    Ok(ConsumerAssessment {
        subject: input.networking.resource.clone(),
        policy: *policy,
        observation: input.observation,
        assessment,
        amount,
        provenance,
    })
}

fn charge_parts(
    price: &crate::prices::p06::NetworkingFixedPrice<'_>,
    charge: &ComponentCharge<'_>,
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
                unpriced_reason: Some(unpriced_reason(*reason)),
            };
            Ok((evidence, None, None))
        }
    }
}

impl Publication {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn items(&self) -> &BTreeMap<PublicationKey, ConsumerAssessment> {
        &self.items
    }

    pub fn publish(&mut self, incoming: &ConsumerAssessment) -> PublishOutcome {
        let key = incoming.key();
        match self.items.get(&key) {
            None => {
                self.items.insert(key, incoming.clone());
                PublishOutcome::Published
            }
            Some(existing) if existing == incoming => PublishOutcome::Duplicate,
            Some(existing)
                if existing.assessment.decision
                    == Decision::Unknown(UnknownReason::ConflictingEvidence)
                    && incoming.assessment.decision
                        != Decision::Unknown(UnknownReason::ConflictingEvidence) =>
            {
                self.items.insert(key, incoming.clone());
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
