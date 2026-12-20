//! Production consumer binding inventory evidence to the real networking
//! pricer. No hygiene observation in this module constructs a price.

use super::{
    Assessment, ChargeEvidence, Currency as WasteCurrency, Decision, Evidence, Guidance, Interval,
    HOUR_SCALE, LOOKBACK_HOURS, NetworkKind, POLICIES, Policy, PolicyId, PriceSource, UnknownReason,
    UnpricedReason, assess, policy_kind, scaled_to_minor,
};
use crate::ops::networking_cost::{NetworkingCostError, NetworkingEvidence, resolve_networking_price};
use crate::prices::p01::{Currency, Money};
use crate::prices::p02::PriceIndex;
use crate::prices::p06::{ComponentCharge, NetworkingComponent};
use crate::prices::quote::UnpricedReason as QuoteUnpricedReason;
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
        PublicationKey { subject: self.subject.clone(), id: self.policy.id }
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
    #[error("the production pricer returned a non-USD charge")]
    UnsupportedCurrency,
    #[error("the production pricer returned an unrepresentable monetary amount")]
    AmountConversion,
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
    let Some(spec) = components.iter().find(|spec| spec.component == component(id)) else {
        return false;
    };
    if spec.service_code != expected_service
        || !spec.dimensions.iter().any(|(key, value)| {
            *key == "servicecode" && *value == expected_service
        })
    {
        return false;
    }
    index.sku(spec.sku, spec.dimensions).is_some_and(|offer| {
        offer.dimensions().iter().any(|(key, value)| {
            key == "servicecode" && value == expected_service
        })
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
    let policy = *POLICIES.iter().find(|policy| policy.id == input.id)
        .expect("every policy id has table metadata");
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
    let matching = input.networking.resources.iter()
        .filter(|usage| usage.component == wanted)
        .count();
    if matching != 1 {
        return Err(ConsumerError::AmbiguousSubjectComponents);
    }
    let quantity = input.networking.resources.iter()
        .find(|usage| usage.component == wanted)
        .expect("the matching usage was counted")
        .hours.scaled_units();
    if quantity < 0 || quantity != LOOKBACK_HOURS as i128 * HOUR_SCALE {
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
    let charge = price.charges().iter().find(|charge| charge.component() == wanted)
        .copied().expect("p06 emits every networking component");
    if let ComponentCharge::Priced(priced) = charge {
        if priced.billed_hours().scaled_units() != quantity {
            return Ok(conflict_assessment(&input, policy));
        }
    }
    let (charge_evidence, amount, provenance) = charge_parts(&price, charge, quantity)?;
    let assessment = assess(input.id, policy_kind(input.id), input.observation, charge_evidence);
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
            let amount_minor = scaled_to_minor(amount.scaled_units())
                .ok_or(ConsumerError::AmountConversion)?;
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
                if existing.assessment.decision == Decision::Unknown(UnknownReason::ConflictingEvidence)
                    && incoming.assessment.decision != Decision::Unknown(UnknownReason::ConflictingEvidence) =>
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
mod tests {
    use super::*;
    use crate::ops::networking_cost::AddressOwnership;
    use crate::prices::p01::DecimalScaled;
    use crate::prices::p02::{PriceInstant, ingest_offer_file};
    use crate::prices::p06::{ComponentRateSpec, NetworkingResource};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    use inventory_fleet_core::Partition;
    use serde_json::{Map, json};

    // A disabled-by-default region makes the EIP region evidence coherent.
    const REGION: &str = "ap-southeast-5";
    const AT: &str = "2025-06-01T00:00:00Z";
    const ABSOLUTE_INTERVAL: Interval = Interval { start_hour: 485_760, end_hour: 486_480 };
    const EFFECTIVE: &str = "2025-01-01T00:00:00Z";
    const EP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
    const EIP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonEC2")];

    fn offer_bytes(include_rates: bool) -> Vec<u8> {
        offer_bytes_with_amounts(include_rates, "0.010", "0.005")
    }

    fn offer_bytes_with_amounts(
        include_rates: bool,
        endpoint_amount: &str,
        address_amount: &str,
    ) -> Vec<u8> {
        offer_bytes_with_services(
            include_rates,
            endpoint_amount,
            address_amount,
            "AmazonVPC",
        )
    }

    fn offer_bytes_with_services(
        include_rates: bool,
        endpoint_amount: &str,
        address_amount: &str,
        endpoint_service: &str,
    ) -> Vec<u8> {
        let mut products = Map::new();
        let mut terms = Map::new();
        if include_rates {
            for (sku, service) in [("EP-SKU", endpoint_service), ("EIP-SKU", "AmazonEC2")] {
                products.insert(sku.to_owned(), json!({"sku": sku, "attributes": {
                    "regionCode": REGION, "servicecode": service
                }}));
                let rate_code = format!("{sku}.T1.SharedRate");
                let amount = if sku == "EP-SKU" { endpoint_amount } else { address_amount };
                let mut dimensions = Map::new();
                dimensions.insert(rate_code.clone(), json!({
                    "rateCode": rate_code,
                    "description": "fixed hourly component",
                    "unit": "Hrs",
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }));
                let mut offer_term = Map::new();
                offer_term.insert(format!("{sku}.T1"), json!({
                    "sku": sku,
                    "offerTermCode": "T1",
                    "effectiveDate": EFFECTIVE,
                    "termAttributes": {},
                    "priceDimensions": dimensions
                }));
                terms.insert(sku.to_owned(), json!(offer_term));
            }
        }
        serde_json::to_vec(&json!({
            "formatVersion": "v1.0",
            "publicationDate": "2026-03-01T00:00:00Z",
            "products": products,
            "terms": {"OnDemand": terms}
        })).expect("fixture offer serializes")
    }

    fn index(include_rates: bool) -> PriceIndex {
        ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION).expect("fixture region"),
            &offer_bytes(include_rates),
        ).expect("fixture offer indexes")
    }

    fn index_with_amounts(endpoint_amount: &str, address_amount: &str) -> PriceIndex {
        ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION).expect("fixture region"),
            &offer_bytes_with_amounts(true, endpoint_amount, address_amount),
        ).expect("fixture offer indexes")
    }

    fn index_with_endpoint_offer_service(service: &str) -> PriceIndex {
        ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION).expect("fixture region"),
            &offer_bytes_with_services(true, "0.010", "0.005", service),
        )
        .expect("fixture offer indexes")
    }

    fn spec<'a>(
        component: NetworkingComponent,
        sku: &'a str,
        service_code: &'a str,
        dimensions: &'a [(&'a str, &'a str)],
        rate_code: &'a str,
    ) -> ComponentRateSpec<'a> {
        ComponentRateSpec {
            component,
            sku,
            service_code,
            dimensions,
            dimension_code: rate_code,
            term_type: "OnDemand",
            term_attributes: &[],
            applicable_to: &[],
        }
    }

    fn specs() -> [ComponentRateSpec<'static>; 4] {
        [
            spec(NetworkingComponent::PublicIpv4, "EIP-SKU", "AmazonEC2", &EIP_DIMS,
                "EIP-SKU.T1.SharedRate"),
            spec(NetworkingComponent::NatGateway, "MISSING-NAT", "AmazonNAT", &EP_DIMS,
                "MISSING-NAT.T1.SharedRate"),
            spec(NetworkingComponent::VpcEndpoint, "EP-SKU", "AmazonVPC", &EP_DIMS,
                "EP-SKU.T1.SharedRate"),
            spec(NetworkingComponent::LoadBalancer, "MISSING-LB", "AWSAppELB", &EP_DIMS,
                "MISSING-LB.T1.SharedRate"),
        ]
    }

    fn observation() -> Evidence {
        Evidence {
            deployed: Some(true),
            interval: Some(ABSOLUTE_INTERVAL),
            dependency_scope: Some(super::super::DependencyScope::Complete {
                active_references: 0,
            }),
            region_enabled: Some(false),
            address_retained: Some(true),
            protected: false,
            retention_required: false,
        }
    }

    fn evaluate(
        index: &PriceIndex,
        id: PolicyId,
        kind: &str,
        observation: Evidence,
    ) -> Result<ConsumerAssessment, ConsumerError> {
        let components = specs();
        evaluate_with_components(index, id, kind, observation, &components)
    }

    fn evaluate_with_components(
        index: &PriceIndex,
        id: PolicyId,
        kind: &str,
        observation: Evidence,
        components: &[ComponentRateSpec<'static>; 4],
    ) -> Result<ConsumerAssessment, ConsumerError> {
        let resource = ResourceKey {
            account: AccountId::parse("123456789012").expect("fixture account"),
            region: Region::parse(REGION).expect("fixture region"),
            kind: Kind::parse(kind).expect("fixture kind"),
            id: ResourceId::parse("network-1").expect("fixture resource"),
        };
        let resources = [NetworkingResource {
            component: component(id),
            hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
            shared_address: None,
        }];
        let scope = Scope {
            resource: &resource,
            region: &resource.region,
            interval: ABSOLUTE_INTERVAL,
        };
        consume(index, ConsumerInput {
            id,
            observation,
            observation_scope: scope,
            usage_scope: scope,
            networking: NetworkingEvidence {
                resource: &resource,
                resources: &resources,
                components,
                bytes_spec: None,
                variable_bytes: None,
                ownership: AddressOwnership::Unattested,
                at: PriceInstant::parse(AT).expect("fixture instant"),
            },
        })
    }

    #[derive(Clone, Copy)]
    enum ScopeCase { Resource, Region, Interval, InvalidUsage }

    fn evaluate_scope_case(
        index: &PriceIndex,
        id: PolicyId,
        kind: &str,
        observation: Evidence,
        case: ScopeCase,
    ) -> Result<ConsumerAssessment, ConsumerError> {
        let resource = ResourceKey {
            account: AccountId::parse("123456789012").expect("fixture account"),
            region: Region::parse(REGION).expect("fixture region"),
            kind: Kind::parse(kind).expect("fixture kind"),
            id: ResourceId::parse("network-1").expect("fixture resource"),
        };
        let other_resource = ResourceKey {
            account: resource.account.clone(),
            region: resource.region.clone(),
            kind: resource.kind.clone(),
            id: ResourceId::parse("network-2").expect("other fixture resource"),
        };
        let other_region = Region::parse("us-east-1").expect("other fixture region");
        let base = Scope { resource: &resource, region: &resource.region, interval: ABSOLUTE_INTERVAL };
        let observation_scope = match case {
            ScopeCase::Resource => Scope { resource: &other_resource, ..base },
            _ => base,
        };
        let usage_scope = match case {
            ScopeCase::Region => Scope { region: &other_region, ..base },
            ScopeCase::Interval => Scope {
                interval: Interval { start_hour: 485_761, end_hour: 486_481 },
                ..base
            },
            _ => base,
        };
        let hours = if matches!(case, ScopeCase::InvalidUsage) {
            -super::super::HOUR_SCALE
        } else {
            720 * super::super::HOUR_SCALE
        };
        let resources = [NetworkingResource {
            component: component(id), hours: DecimalScaled::from_scaled(hours), shared_address: None,
        }];
        let components = specs();
        consume(index, ConsumerInput {
            id,
            observation,
            observation_scope,
            usage_scope,
            networking: NetworkingEvidence {
                resource: &resource,
                resources: &resources,
                components,
                bytes_spec: None,
                variable_bytes: None,
                ownership: AddressOwnership::Unattested,
                at: PriceInstant::parse(AT).expect("fixture instant"),
            },
        })
    }

    #[test]
    fn evidence_precedes_pricing_and_cross_scope_mismatches_fail_closed() {
        let empty = index(false);
        let id = PolicyId::UnreferencedEndpoint;
        let kind = "AWS::EC2::VPCEndpoint";
        let mut missing = observation();
        missing.dependency_scope = None;
        let result = evaluate_scope_case(&empty, id, kind, missing, ScopeCase::InvalidUsage)
            .expect("missing evidence is decided before pricing");
        assert_eq!(result.assessment.decision,
            Decision::Unknown(UnknownReason::MissingDependencyScope));
        assert!(result.amount.is_none());
        let invalid_quantity = evaluate_scope_case(
            &index(true), id, kind, observation(), ScopeCase::InvalidUsage,
        ).expect("invalid quantity is decided before pricing");
        assert_eq!(invalid_quantity.assessment.decision,
            Decision::Unknown(UnknownReason::InvalidQuantity));
        assert!(invalid_quantity.amount.is_none());

        for case in [ScopeCase::Resource, ScopeCase::Region, ScopeCase::Interval] {
            let result = evaluate_scope_case(&empty, id, kind, observation(), case)
                .expect("scope mismatch is a result");
            assert_eq!(result.assessment.decision,
                Decision::Unknown(UnknownReason::ConflictingEvidence));
            assert!(result.amount.is_none());
            assert!(result.provenance.is_none());
        }
    }

    #[test]
    fn public_consumer_preserves_sub_cent_amounts_and_cent_boundaries() {
        let index = index_with_amounts("0.0000001", "0.005");
        let below = evaluate(&index, PolicyId::UnreferencedEndpoint,
            "AWS::EC2::VPCEndpoint", observation()).expect("sub-cent charge is a result");
        assert_eq!(below.assessment.decision, Decision::BelowThreshold { amount_minor: 0 });
        assert_eq!(below.amount.expect("exact public amount").scaled_units(), 720_000);
        assert_eq!(scaled_to_minor(Money::new(9_999_999_999, Currency::USD).scaled_units()).unwrap(), 99);
        assert_eq!(scaled_to_minor(Money::new(10_000_000_000, Currency::USD).scaled_units()).unwrap(), 100);

        let below = index_with_amounts("0.0013888888", "0.005");
        let below = evaluate(&below, PolicyId::UnreferencedEndpoint,
            "AWS::EC2::VPCEndpoint", observation()).expect("below boundary prices");
        assert_eq!(below.assessment.decision, Decision::BelowThreshold { amount_minor: 99 });
        let at = index_with_amounts("0.0013888889", "0.005");
        let at = evaluate(&at, PolicyId::UnreferencedEndpoint,
            "AWS::EC2::VPCEndpoint", observation()).expect("exact boundary prices");
        assert_eq!(at.assessment.decision, Decision::Priced { amount_minor: 100 });

        let below = index_with_amounts("0.01", "0.0027777777");
        let below = evaluate(&below, PolicyId::DisabledRegionRetainedAddress,
            "AWS::EC2::EIP", observation()).expect("address below boundary prices");
        assert_eq!(below.assessment.decision, Decision::BelowThreshold { amount_minor: 199 });
        let at = index_with_amounts("0.01", "0.0027777778");
        let at = evaluate(&at, PolicyId::DisabledRegionRetainedAddress,
            "AWS::EC2::EIP", observation()).expect("address exact boundary prices");
        assert_eq!(at.assessment.decision, Decision::Priced { amount_minor: 200 });
    }

    #[test]
    fn public_consumer_prices_both_policies_with_real_provenance() {
        let index = index(true);
        let endpoint = evaluate(&index, PolicyId::UnreferencedEndpoint,
            "AWS::EC2::VPCEndpoint", observation()).expect("endpoint prices");
        assert_eq!(endpoint.assessment.decision, Decision::Priced { amount_minor: 720 });
        assert_eq!(endpoint.amount.expect("endpoint amount").scaled_units(), 72_000_000_000);
        assert_eq!(endpoint.provenance.expect("endpoint provenance").publication_timestamp,
            "2026-03-01T00:00:00Z");

        let address = evaluate(&index, PolicyId::DisabledRegionRetainedAddress,
            "AWS::EC2::EIP", observation()).expect("address prices");
        assert_eq!(address.assessment.decision, Decision::Priced { amount_minor: 360 });
        assert!(address.provenance.is_some());
    }

    #[test]
    fn publication_deduplicates_conflicts_recovers_and_reorders() {
        let index = index(true);
        let id = PolicyId::UnreferencedEndpoint;
        let valid = evaluate(&index, id, "AWS::EC2::VPCEndpoint", observation()).unwrap();
        let mut publication = Publication::new();
        assert_eq!(publication.publish(valid.clone()), PublishOutcome::Published);
        assert_eq!(publication.publish(valid.clone()), PublishOutcome::Duplicate);

        let mut removed = observation();
        removed.deployed = None;
        let rejected = evaluate(&index, id, "AWS::EC2::VPCEndpoint", removed).unwrap();
        assert_eq!(publication.publish(rejected), PublishOutcome::Conflict);
        let key = valid.key();
        let conflict = publication.items().get(&key).unwrap();
        assert_eq!(conflict.assessment.decision,
            Decision::Unknown(UnknownReason::ConflictingEvidence));
        assert!(conflict.amount.is_none());
        assert!(conflict.provenance.is_none());
        assert_eq!(publication.publish(valid.clone()), PublishOutcome::Recovered);
        assert!(publication.items().get(&key).unwrap().amount.is_some());

        let address = evaluate(&index, PolicyId::DisabledRegionRetainedAddress,
            "AWS::EC2::EIP", observation()).unwrap();
        let mut forward = Publication::new();
        forward.publish(valid.clone());
        forward.publish(address.clone());
        let mut reverse = Publication::new();
        reverse.publish(address);
        reverse.publish(valid);
        assert_eq!(forward.items(), reverse.items());
    }

    #[test]
    fn foreign_component_sku_is_explicitly_unpriced() {
        let index = index_with_endpoint_offer_service("AmazonEC2");
        let mut components = specs();
        components[2] = spec(
            NetworkingComponent::VpcEndpoint,
            "EP-SKU",
            "AmazonVPC",
            &EP_DIMS,
            "EP-SKU.T1.SharedRate",
        );
        let result = evaluate_with_components(
            &index,
            PolicyId::UnreferencedEndpoint,
            "AWS::EC2::VPCEndpoint",
            observation(),
            &components,
        )
        .expect("foreign catalog offer is an explicit unpriced result");
        assert_eq!(result.assessment.decision, Decision::Unpriced(UnpricedReason::RateUnavailable));
        assert!(result.amount.is_none());
        assert!(result.provenance.is_none());
    }

    #[test]
    fn eip_recovers_after_missing_catalog_charge() {
        let missing = evaluate(
            &index(false),
            PolicyId::DisabledRegionRetainedAddress,
            "AWS::EC2::EIP",
            observation(),
        )
        .expect("missing rate remains explicitly unpriced");
        assert_eq!(missing.assessment.decision, Decision::Unpriced(UnpricedReason::RateUnavailable));
        assert!(missing.amount.is_none());

        let recovered = evaluate(
            &index(true),
            PolicyId::DisabledRegionRetainedAddress,
            "AWS::EC2::EIP",
            observation(),
        )
        .expect("catalog EIP rate can be used when present");
        assert_eq!(recovered.assessment.decision, Decision::Priced { amount_minor: 360 });
        assert_eq!(
            recovered.amount.expect("recovered public EIP charge").scaled_units(),
            36_000_000_000,
        );
        assert!(recovered.provenance.is_some());
    }

    #[test]
    fn unpriced_and_unsupported_service_kind_fail_closed() {
        let empty = index(false);
        let unpriced = evaluate(&empty, PolicyId::UnreferencedEndpoint,
            "AWS::EC2::VPCEndpoint", observation()).expect("unpriced is a result");
        assert_eq!(unpriced.assessment.decision,
            Decision::Unpriced(UnpricedReason::RateUnavailable));
        assert!(unpriced.amount.is_none());
        assert!(unpriced.provenance.is_none());

        let wrong_kind = evaluate(&empty, PolicyId::UnreferencedEndpoint,
            "AWS::EC2::VPCEndpointService", observation()).expect("kind mismatch is a pure result");
        assert_eq!(wrong_kind.assessment.decision, Decision::NoMatch);
        assert!(wrong_kind.amount.is_none());
        assert!(wrong_kind.provenance.is_none());
    }
}
