//! Verified Route53 observation adapter for the real assessment and savings consumers.
//!
//! The real edge assessment and typed observation supply dependency/usage facts; p02 selects
//! the price. This module derives every assessment identity from the resource, then emits only
//! e05 recommendations backed by that price's AwsPriceList publication, offer, rate, unit,
//! region and resource digest.

use super::{
    AwsSource, DependencyScope, NetworkEvidence, NetworkKind, NetworkObservation, NetworkPrice,
    NetworkSignal, PolicyId, PriceProvenance, RegionId, SubjectId, assess, decision,
};
use crate::evidence::e05::{self, Estimate};
use crate::evidence::edge::{
    AuthorityPolicy, NeighborhoodAssessment, NeighborhoodDecision, ReferenceState, ScopeState,
};
use crate::prices::p01::{
    DecimalScaled, Money, PriceError, Rate, Unit, UsageQuantity, price_quantity,
};
use crate::prices::p02::PriceIndex;
use crate::prices::quote::{ItemPricingError, ItemRateQuery, price_item_quantity};
use crate::snapshot::s05::{Endpoint, ReferenceOutcome, Resolution, ResolutionStatus};
use inventory_core::inventory::{Observation, ResourceKey, ScopeOutcome};
use inventory_core::record::{FieldId, RecordError, ValueRef};
use thiserror::Error;

pub const ROUTE53_PRICE_SERVICE: &str = "AmazonRoute53";
const QUANTITY_FIELD_ID: u32 = 9_006;

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum VerifiedNetworkError {
    #[error("Route53 dependency, usage, price, or policy identities do not match")]
    IdentityMismatch,
    #[error("the typed usage record is unavailable: {0}")]
    Record(#[from] RecordError),
    #[error("the typed usage record has no quantity field")]
    MissingQuantity,
    #[error("the typed usage quantity is invalid")]
    InvalidQuantity,
    #[error("the selected AwsPriceList rate could not price the quantity: {0}")]
    Pricing(#[from] ItemPricingError),
    #[error("the verified rate could not reprice the actual usage: {0}")]
    Price(#[from] PriceError),
    #[error("the savings boundary rejected the verified recommendation: {0}")]
    Savings(#[from] e05::AssessmentError),
}

#[derive(Clone, Copy, Debug)]
pub struct VerifiedRoute53Dependency<'a> {
    resource: &'a ResourceKey,
    policy_id: PolicyId,
    signal: NeighborhoodDecision,
    scope_state: ScopeState,
    scope_outcome: ScopeOutcome,
}

impl<'a> VerifiedRoute53Dependency<'a> {
    /// Copy only decisions produced by the real edge assessor, bound to the same identity and
    /// to the exact neighborhood facts from which that decision was computed.
    pub fn from_assessment(
        resource: &'a ResourceKey,
        assessment: &NeighborhoodAssessment<'_, '_, '_, '_>,
    ) -> Result<Self, VerifiedNetworkError> {
        let identity = assessment.identity;
        if identity.account() != resource.account.as_str()
            || identity.region() != resource.region.as_str()
            || identity.id() != resource.id.as_str()
            || !resource.kind.as_str().eq_ignore_ascii_case(identity.kind())
            || !resource_kind_matches(resource)
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let policy_id = match assessment.authority_binding {
            Some(binding) => {
                if !binding.matches_assessment(assessment) {
                    return Err(VerifiedNetworkError::IdentityMismatch);
                }
                let policy = binding
                    .policy()
                    .ok_or(VerifiedNetworkError::IdentityMismatch)?;
                policy_for_authority(policy, resource)
                    .ok_or(VerifiedNetworkError::IdentityMismatch)?
            }
            None => {
                // A missing scope is safe to carry as indeterminate evidence, but no unbound
                // row may manufacture a complete/empty scope or an authority source.
                if assessment.expected_scope_count.is_some()
                    || assessment.scope_outcomes.is_some()
                    || assessment.scope_source.is_some()
                    || assessment.authority_scope.is_some()
                    || assessment.scope_state != ScopeState::Missing
                {
                    return Err(VerifiedNetworkError::IdentityMismatch);
                }
                policy_for_resource(resource).ok_or(VerifiedNetworkError::IdentityMismatch)?
            }
        };
        let scope_state = recomputed_scope_state(assessment);
        let reference_state = recomputed_reference_state(assessment, scope_state);
        let actual_decision = if !assessment.forward.is_empty() || !assessment.reverse.is_empty() {
            NeighborhoodDecision::ReferenceClaimsObserved
        } else if scope_state == ScopeState::Complete && reference_state == ReferenceState::Complete
        {
            NeighborhoodDecision::Isolated
        } else {
            NeighborhoodDecision::Indeterminate
        };
        if assessment.scope_state != scope_state
            || assessment.reference_state != reference_state
            || assessment.decision != actual_decision
            || assessment.missing_scope != assessment.scope_outcomes.is_none()
            || assessment.expected_scope_count.is_some() != assessment.scope_outcomes.is_some()
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let scope_outcome = match assessment.scope_outcomes {
            Some(outcomes)
                if scope_state == ScopeState::Complete
                    && assessment.expected_scope_count == Some(outcomes.len())
                    && outcomes
                        .iter()
                        .all(|outcome| *outcome == ScopeOutcome::Complete) =>
            {
                ScopeOutcome::Complete
            }
            Some(outcomes) if outcomes.is_empty() => ScopeOutcome::Unobserved,
            Some(_) => ScopeOutcome::Partial,
            None => ScopeOutcome::Unobserved,
        };
        Ok(Self {
            resource,
            policy_id,
            signal: actual_decision,
            scope_state,
            scope_outcome,
        })
    }
}

fn recomputed_scope_state(assessment: &NeighborhoodAssessment<'_, '_, '_, '_>) -> ScopeState {
    let (Some(expected), Some(outcomes)) =
        (assessment.expected_scope_count, assessment.scope_outcomes)
    else {
        return if assessment.expected_scope_count.is_none() && assessment.scope_outcomes.is_none() {
            ScopeState::Missing
        } else {
            ScopeState::Incomplete
        };
    };
    let counts_complete = expected == outcomes.len()
        && outcomes
            .iter()
            .all(|outcome| *outcome == ScopeOutcome::Complete);
    // An explicitly sealed incomplete row is adverse evidence, including an empty row. Never
    // upgrade it merely because its member is present in a native census.
    if assessment.scope_state == ScopeState::Incomplete {
        return ScopeState::Incomplete;
    }
    let authority_complete = assessment_endpoint(assessment).is_some_and(|endpoint| {
        let Some(binding) = assessment.authority_binding else {
            return false;
        };
        let Some(scope) = binding.scope() else {
            return false;
        };
        assessment
            .authority_scope
            .is_some_and(|candidate| candidate == scope)
            && binding.complete_for(endpoint)
    });
    if counts_complete && scope_linked(assessment, expected, outcomes) && authority_complete {
        ScopeState::Complete
    } else if expected == 0 && outcomes.is_empty() {
        ScopeState::Missing
    } else {
        ScopeState::Incomplete
    }
}

fn assessment_endpoint<'a>(
    assessment: &NeighborhoodAssessment<'_, '_, 'a, '_>,
) -> Option<Endpoint<'a>> {
    let identity = assessment.identity;
    Endpoint::new(
        identity.account(),
        identity.region(),
        identity.kind(),
        identity.id(),
    )
    .ok()
}

fn scope_linked(
    assessment: &NeighborhoodAssessment<'_, '_, '_, '_>,
    expected: usize,
    outcomes: &[ScopeOutcome],
) -> bool {
    if expected == 0 && outcomes.is_empty() {
        return true;
    }
    let Some(endpoint) = assessment_endpoint(assessment) else {
        return false;
    };
    assessment.forward.iter().any(|outcome| {
        outcome.from() == endpoint
            && matches!(
                outcome.resolution(),
                ResolutionStatus::VerifiedResolved | ResolutionStatus::VerifiedAmbiguous
            )
    })
}

fn recomputed_reference_state(
    assessment: &NeighborhoodAssessment<'_, '_, '_, '_>,
    scope_state: ScopeState,
) -> ReferenceState {
    let forward = combined_reference_state(
        assessment
            .forward
            .iter()
            .map(|outcome| reference_state_of(outcome)),
    );
    let reverse = combined_reference_state(
        assessment
            .reverse
            .iter()
            .map(|reference| reference_state_of(reference.outcome())),
    );
    match (forward, reverse) {
        (Some(left), Some(right)) => merge_reference_state(left, right),
        (Some(state), None) | (None, Some(state)) => state,
        (None, None) if scope_state == ScopeState::Complete => ReferenceState::Complete,
        (None, None) => ReferenceState::UnverifiedClaim,
    }
}

fn combined_reference_state(
    states: impl Iterator<Item = ReferenceState>,
) -> Option<ReferenceState> {
    let mut states = states;
    let first = states.next()?;
    Some(states.fold(first, merge_reference_state))
}

fn reference_state_of(outcome: &ReferenceOutcome<'_>) -> ReferenceState {
    match outcome.claimed_resolution() {
        Resolution::Unresolved => ReferenceState::Unresolved,
        Resolution::Ambiguous(_) if outcome.resolution() == ResolutionStatus::VerifiedAmbiguous => {
            ReferenceState::Ambiguous
        }
        Resolution::Resolved(_) if outcome.resolution() == ResolutionStatus::VerifiedResolved => {
            ReferenceState::Complete
        }
        Resolution::Ambiguous(_) | Resolution::Resolved(_) => ReferenceState::UnverifiedClaim,
    }
}

fn merge_reference_state(left: ReferenceState, right: ReferenceState) -> ReferenceState {
    match (left, right) {
        (ReferenceState::Unresolved, _) | (_, ReferenceState::Unresolved) => {
            ReferenceState::Unresolved
        }
        (ReferenceState::UnverifiedClaim, _) | (_, ReferenceState::UnverifiedClaim) => {
            ReferenceState::UnverifiedClaim
        }
        (ReferenceState::Ambiguous, _) | (_, ReferenceState::Ambiguous) => {
            ReferenceState::Ambiguous
        }
        _ => ReferenceState::Complete,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VerifiedRoute53Usage<'a> {
    resource: &'a ResourceKey,
    quantity: UsageQuantity,
}

impl<'a> VerifiedRoute53Usage<'a> {
    /// Decode the typed quantity field; callers cannot inject a decimal or a unit.
    pub fn from_record(observation: &'a Observation) -> Result<Self, VerifiedNetworkError> {
        let quantity = match observation
            .record()
            .root()
            .get_field(FieldId::new(QUANTITY_FIELD_ID)?)?
        {
            Some(ValueRef::Int(scaled)) => {
                UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(i128::from(scaled)))
                    .map_err(|_| VerifiedNetworkError::InvalidQuantity)?
            }
            Some(_) => return Err(VerifiedNetworkError::InvalidQuantity),
            None => return Err(VerifiedNetworkError::MissingQuantity),
        };
        Ok(Self {
            resource: observation.key(),
            quantity,
        })
    }
}

#[derive(Clone, Debug)]
pub struct VerifiedNetworkPrice {
    resource_digest: [u8; 32],
    subject: SubjectId,
    region: RegionId,
    unit: Unit,
    quantity_scaled: i128,
    rate: Rate,
    amount: Money,
    evidence_source: String,
}

impl VerifiedNetworkPrice {
    /// Select and calculate through p02/quote/p01; no caller-supplied rate or amount is accepted.
    pub fn price(
        resource: &ResourceKey,
        index: &PriceIndex,
        query: ItemRateQuery<'_>,
        quantity: UsageQuantity,
        expected_unit: Unit,
    ) -> Result<Self, VerifiedNetworkError> {
        if query.service_code != ROUTE53_PRICE_SERVICE
            || query.region != &resource.region
            || index.region() != &resource.region
            || quantity.unit() != Unit::Hours
            || expected_unit != Unit::Hours
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let priced = price_item_quantity(index, query, quantity)?;
        let selected = priced.selected();
        let rate = selected
            .rate()
            .as_rate()
            .ok_or(ItemPricingError::UnsupportedRate)?;
        let dimensions = selected.offer().dimensions();
        let dimension = |name: &str| {
            dimensions
                .iter()
                .find(|(key, _)| key.as_str() == name)
                .map(|(_, value)| value.as_str())
        };
        if rate.unit() != Unit::Hours
            || !matches!(selected.rate().unit(), "Hrs" | "Hours" | "hours")
            || dimension("servicecode") != Some(ROUTE53_PRICE_SERVICE)
            || dimension("regionCode") != Some(resource.region.as_str())
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let digest = *resource.digest().as_bytes();
        let evidence_source = format!(
            "AwsPriceList:{}:{:02x?}:service={}:unit={}:region={}:sku={}:rate={}",
            index.publication_timestamp(),
            index.source_sha256(),
            query.service_code,
            selected.rate().unit(),
            resource.region.as_str(),
            selected.offer().sku(),
            selected.rate().identity(),
        );
        Ok(Self {
            resource_digest: digest,
            subject: subject_for(resource),
            region: region_for(resource),
            unit: rate.unit(),
            quantity_scaled: quantity.amount().scaled_units(),
            rate,
            amount: priced.priced().amount(),
            evidence_source,
        })
    }

    pub const fn amount(&self) -> Money {
        self.amount
    }

    pub fn evidence_source(&self) -> &str {
        &self.evidence_source
    }
}

#[derive(Clone, Copy, Debug)]
pub struct VerifiedNetworkObservation<'a> {
    policy_id: PolicyId,
    dependency: VerifiedRoute53Dependency<'a>,
    usage: VerifiedRoute53Usage<'a>,
    price: Option<&'a VerifiedNetworkPrice>,
    interval_start_ms: i64,
    interval_end_ms: i64,
    source_evidence: &'a str,
}

impl<'a> VerifiedNetworkObservation<'a> {
    pub fn from_record(
        policy_id: PolicyId,
        observation: &'a Observation,
        dependency: VerifiedRoute53Dependency<'a>,
        price: Option<&'a VerifiedNetworkPrice>,
        interval_start_ms: i64,
        interval_end_ms: i64,
        source_evidence: &'a str,
    ) -> Result<Self, VerifiedNetworkError> {
        let resource = observation.key();
        if dependency.resource != resource {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        let usage = VerifiedRoute53Usage::from_record(observation)?;
        Self::new(
            policy_id,
            dependency,
            usage,
            price,
            interval_start_ms,
            interval_end_ms,
            source_evidence,
        )
    }

    pub fn new(
        policy_id: PolicyId,
        dependency: VerifiedRoute53Dependency<'a>,
        usage: VerifiedRoute53Usage<'a>,
        price: Option<&'a VerifiedNetworkPrice>,
        interval_start_ms: i64,
        interval_end_ms: i64,
        source_evidence: &'a str,
    ) -> Result<Self, VerifiedNetworkError> {
        let resource = dependency.resource;
        if usage.resource != resource
            || dependency.policy_id != policy_id
            || !resource_kind_matches_for_policy(policy_id, resource)
        {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
        if let Some(price) = price {
            if price.resource_digest != *resource.digest().as_bytes()
                || price.subject != subject_for(resource)
                || price.region != region_for(resource)
                || price.unit != Unit::Hours
                || usage.quantity.unit() != price.unit
                || usage.quantity.amount().scaled_units() != price.quantity_scaled
            {
                return Err(VerifiedNetworkError::IdentityMismatch);
            }
        }
        Ok(Self {
            policy_id,
            dependency,
            usage,
            price,
            interval_start_ms,
            interval_end_ms,
            source_evidence,
        })
    }
}

#[derive(Clone, Debug)]
pub struct VerifiedNetworkSavings {
    pub assessment: super::Assessment,
    pub savings: e05::Assessment,
}

/// Consume the typed facts through the production network decision and e05 savings boundary.
pub fn assess_verified(
    input: &VerifiedNetworkObservation<'_>,
) -> Result<VerifiedNetworkSavings, VerifiedNetworkError> {
    let resource = input.dependency.resource;
    let subject = subject_for(resource);
    let interval_ms = input
        .interval_end_ms
        .checked_sub(input.interval_start_ms)
        .and_then(|value| u64::try_from(value).ok());
    let observed_at_ms = u64::try_from(input.interval_end_ms).ok();
    let evidence = NetworkEvidence {
        kind: Some(kind_for(input.policy_id)),
        subject: Some(subject),
        source: Some(source_for(input.policy_id)),
        region: Some(region_for(resource)),
        observed_at_ms,
        interval_ms,
        lookback_ms: Some(decision::LOOKBACK_MS),
        dependency_scope: scope_for(
            input.policy_id,
            input.dependency.scope_state,
            input.dependency.scope_outcome,
        ),
        quantity_scaled: Some(input.usage.quantity.amount().scaled_units()),
        signal: signal_for(input.dependency.signal),
    };
    let price = input.price.map(|verified| NetworkPrice {
        subject: verified.subject,
        interval_ms: interval_ms.unwrap_or(0),
        source: source_for(input.policy_id),
        provenance: Some(PriceProvenance::AwsPriceList),
        rate: verified.rate,
    });
    if let Some(verified) = input.price {
        let repriced = price_quantity(verified.rate, input.usage.quantity)?.amount();
        if repriced != verified.amount {
            return Err(VerifiedNetworkError::IdentityMismatch);
        }
    }
    let observation = NetworkObservation {
        policy_id: input.policy_id,
        evidence,
        price,
    };
    let assessment = assess(&observation);
    let admitted = assessment.priced.is_some_and(|priced| {
        decision::verified_savings_admitted(
            assessment.decision,
            assessment.policy_id,
            input.policy_id,
            assessment.subject,
            priced.subject,
            Some(priced.provenance),
            priced.amount.scaled_units(),
        )
    });
    let mut recommendations = Vec::new();
    let mut scopes = Vec::new();
    if admitted {
        let priced = assessment
            .priced
            .ok_or(VerifiedNetworkError::IdentityMismatch)?;
        let verified = input.price.ok_or(VerifiedNetworkError::IdentityMismatch)?;
        recommendations.push(e05::Recommendation {
            resource,
            component: "route53",
            interval_start_ms: input.interval_start_ms,
            interval_end_ms: input.interval_end_ms,
            alternative_group: input.policy_id.as_str(),
            estimate: Estimate::Gross(priced.amount),
            verified: Some(priced.amount),
            eligible: true,
            source_evidence: verified.evidence_source(),
        });
    }
    scopes.push(e05::ResourceScope {
        resource,
        outcome: input.dependency.scope_outcome,
        source_evidence: input.source_evidence,
    });
    let savings = e05::deduplicate(&recommendations, &scopes)?;
    Ok(VerifiedNetworkSavings {
        assessment,
        savings,
    })
}

fn resource_kind_matches(resource: &ResourceKey) -> bool {
    policy_for_resource(resource).is_some()
}

fn policy_for_resource(resource: &ResourceKey) -> Option<PolicyId> {
    if resource_kind_matches_for_policy(PolicyId::UnreferencedResolverEndpoint, resource) {
        Some(PolicyId::UnreferencedResolverEndpoint)
    } else if resource_kind_matches_for_policy(PolicyId::UnusedPrivateHostedZone, resource) {
        Some(PolicyId::UnusedPrivateHostedZone)
    } else {
        None
    }
}

fn policy_for_authority(policy: AuthorityPolicy<'_>, resource: &ResourceKey) -> Option<PolicyId> {
    let policy_id = policy_for_resource(resource)?;
    let (service, operation, kind) = match policy_id {
        PolicyId::UnreferencedResolverEndpoint => (
            "route53resolver",
            "ListResolverEndpoints",
            "AWS::Route53Resolver::ResolverEndpoint",
        ),
        PolicyId::UnusedPrivateHostedZone => {
            ("route-53", "ListHostedZones", "AWS::Route53::HostedZone")
        }
    };
    (policy.service == service
        && policy.operation == operation
        && policy.kind.eq_ignore_ascii_case(kind)
        && resource.kind.as_str().eq_ignore_ascii_case(kind))
    .then_some(policy_id)
}

fn resource_kind_matches_for_policy(policy_id: PolicyId, resource: &ResourceKey) -> bool {
    let expected = match policy_id {
        PolicyId::UnreferencedResolverEndpoint => "AWS::Route53Resolver::ResolverEndpoint",
        PolicyId::UnusedPrivateHostedZone => "AWS::Route53::HostedZone",
    };
    resource.kind.as_str().eq_ignore_ascii_case(expected)
}

fn kind_for(policy_id: PolicyId) -> NetworkKind {
    match policy_id {
        PolicyId::UnreferencedResolverEndpoint => NetworkKind::ResolverEndpoint,
        PolicyId::UnusedPrivateHostedZone => NetworkKind::PrivateHostedZone,
    }
}

fn source_for(policy_id: PolicyId) -> AwsSource {
    match policy_id {
        PolicyId::UnreferencedResolverEndpoint => AwsSource::Route53Resolver,
        PolicyId::UnusedPrivateHostedZone => AwsSource::Route53HostedZones,
    }
}

fn scope_for(
    policy_id: PolicyId,
    scope_state: ScopeState,
    outcome: ScopeOutcome,
) -> Option<DependencyScope> {
    if scope_state != ScopeState::Complete || outcome != ScopeOutcome::Complete {
        return None;
    }
    match policy_id {
        PolicyId::UnreferencedResolverEndpoint => {
            Some(DependencyScope::ResolverRuleAndVpcAssociations)
        }
        PolicyId::UnusedPrivateHostedZone => {
            Some(DependencyScope::HostedZoneQueryLogsAndVpcAssociations)
        }
    }
}

fn signal_for(signal: NeighborhoodDecision) -> NetworkSignal {
    match signal {
        NeighborhoodDecision::ReferenceClaimsObserved => NetworkSignal::Active,
        NeighborhoodDecision::Isolated => NetworkSignal::Candidate,
        NeighborhoodDecision::Indeterminate => NetworkSignal::Unknown,
    }
}

fn subject_for(resource: &ResourceKey) -> SubjectId {
    SubjectId(u64::from_be_bytes(
        resource
            .digest()
            .as_bytes()
            .first_chunk()
            .copied()
            .unwrap_or_default(),
    ))
}

fn region_for(resource: &ResourceKey) -> RegionId {
    let digest = blake3::hash(resource.region.as_str().as_bytes());
    RegionId(u64::from_be_bytes(
        digest.as_bytes().first_chunk().copied().unwrap_or_default(),
    ))
}

#[cfg(test)]
mod tests {
    use super::super::{Decision, NoMatchReason};
    use super::*;
    use crate::prices::p01::{Currency, PriceDate};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

    fn resource() -> ResourceKey {
        ResourceKey {
            account: AccountId::parse("123456789012").unwrap(),
            region: Region::parse("us-east-1").unwrap(),
            kind: Kind::parse("aws::route53resolver::resolverendpoint").unwrap(),
            id: ResourceId::parse("rslvr-endpoint-1234").unwrap(),
        }
    }

    fn price(resource: &ResourceKey, quantity: UsageQuantity) -> VerifiedNetworkPrice {
        let rate = Rate::new(
            Money::new(1_000_000, Currency::USD),
            Unit::Hours,
            PriceDate::new(2026, 1, 1).unwrap(),
        );
        VerifiedNetworkPrice {
            resource_digest: *resource.digest().as_bytes(),
            subject: subject_for(resource),
            region: region_for(resource),
            unit: Unit::Hours,
            quantity_scaled: quantity.amount().scaled_units(),
            rate,
            amount: price_quantity(rate, quantity).unwrap().amount(),
            evidence_source: "test-price".to_owned(),
        }
    }

    fn observation<'a>(
        resource: &'a ResourceKey,
        quantity: UsageQuantity,
        price: Option<&'a VerifiedNetworkPrice>,
    ) -> VerifiedNetworkObservation<'a> {
        VerifiedNetworkObservation::new(
            PolicyId::UnreferencedResolverEndpoint,
            VerifiedRoute53Dependency {
                resource,
                policy_id: PolicyId::UnreferencedResolverEndpoint,
                signal: NeighborhoodDecision::Isolated,
                scope_state: ScopeState::Complete,
                scope_outcome: ScopeOutcome::Complete,
            },
            VerifiedRoute53Usage { resource, quantity },
            price,
            0,
            decision::LOOKBACK_MS as i64,
            "test-observation",
        )
        .unwrap()
    }

    #[test]
    fn consumer_recomputes_amount_and_rejects_a_contradiction() {
        let resource = resource();
        let quantity = UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::from_scaled(decision::THRESHOLD_QUANTITY_SCALED),
        )
        .unwrap();
        let price = price(&resource, quantity);
        let valid = observation(&resource, quantity, Some(&price));
        assert_eq!(
            assess_verified(&valid).unwrap().assessment.decision,
            Decision::Match
        );

        let forged = VerifiedNetworkPrice {
            amount: Money::new(price.amount.scaled_units() + 1, Currency::USD),
            ..price.clone()
        };
        let contradictory = observation(&resource, quantity, Some(&forged));
        assert!(matches!(
            assess_verified(&contradictory),
            Err(VerifiedNetworkError::IdentityMismatch)
        ));
    }

    #[test]
    fn consumer_accepts_matching_zero_quantity_and_price() {
        let resource = resource();
        let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(0)).unwrap();
        let price = price(&resource, quantity);
        let input = observation(&resource, quantity, Some(&price));
        let assessed = assess_verified(&input).unwrap();
        assert_eq!(assessed.assessment.decision, Decision::NoMatch);
        assert_eq!(
            assessed.assessment.no_match_reason,
            Some(NoMatchReason::BelowThreshold)
        );
        assert!(assessed.savings.amounts().is_empty());
    }
}
