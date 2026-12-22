use super::*;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use crate::ops::networking_cost::AddressOwnership;
use crate::prices::p01::DecimalScaled;
use crate::prices::p02::{PriceInstant, ingest_offer_file};
use crate::prices::p06::{ComponentRateSpec, NetworkingResource};
use crate::report::csv::savings::UNKNOWN_SAVINGS_COVERAGE;
use crate::report::redaction::{RedactionPolicy, share_view};
use crate::waste::wnetwork07::{Currency as WasteCurrency, DependencyScope};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use serde_json::{Map, json};

const REGION: &str = "us-east-1";
const AT: &str = "2025-06-01T00:00:00Z";
const ABSOLUTE_INTERVAL: Interval = Interval {
    start_hour: 485_760,
    end_hour: 486_480,
};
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
    offer_bytes_with_services(include_rates, endpoint_amount, address_amount, "AmazonVPC")
}

fn offer_bytes_with_services(
    include_rates: bool,
    endpoint_amount: &str,
    address_amount: &str,
    endpoint_service: &str,
) -> Vec<u8> {
    let mut products = Map::new();
    let mut terms = Map::new();
    for (sku, service) in [
        (
            if include_rates {
                "EP-SKU"
            } else {
                "UNRELATED-EP-SKU"
            },
            endpoint_service,
        ),
        (
            if include_rates {
                "EIP-SKU"
            } else {
                "UNRELATED-EIP-SKU"
            },
            "AmazonEC2",
        ),
    ] {
        products.insert(
            sku.to_owned(),
            json!({"sku": sku, "attributes": {
                "regionCode": REGION, "servicecode": service
            }}),
        );
        let rate_code = if sku == "EP-SKU" {
            format!("{sku}.T1.SharedRate")
        } else {
            format!("{sku}.T1.hourly")
        };
        let amount = if sku == "EP-SKU" {
            endpoint_amount
        } else {
            address_amount
        };
        let mut dimensions = Map::new();
        dimensions.insert(
            rate_code.clone(),
            json!({
                "rateCode": rate_code,
                "description": "fixed hourly component",
                "unit": "Hrs",
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": amount}
            }),
        );
        let mut offer_term = Map::new();
        offer_term.insert(
            format!("{sku}.T1"),
            json!({
                "sku": sku,
                "offerTermCode": "T1",
                "effectiveDate": EFFECTIVE,
                "termAttributes": {},
                "priceDimensions": dimensions
            }),
        );
        terms.insert(sku.to_owned(), json!(offer_term));
    }
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": terms}
    }))
    .expect("fixture offer serializes")
}

fn index(include_rates: bool) -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region"),
        &offer_bytes(include_rates),
    )
    .expect("fixture offer indexes")
}

fn index_with_amounts(endpoint_amount: &str, address_amount: &str) -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region"),
        &offer_bytes_with_amounts(true, endpoint_amount, address_amount),
    )
    .expect("fixture offer indexes")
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
        spec(
            NetworkingComponent::PublicIpv4,
            "EIP-SKU",
            "AmazonEC2",
            &EIP_DIMS,
            "EIP-SKU.T1.hourly",
        ),
        spec(
            NetworkingComponent::NatGateway,
            "MISSING-NAT",
            "AmazonNAT",
            &EP_DIMS,
            "MISSING-NAT.T1.hourly",
        ),
        spec(
            NetworkingComponent::VpcEndpoint,
            "EP-SKU",
            "AmazonVPC",
            &EP_DIMS,
            "EP-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::LoadBalancer,
            "MISSING-LB",
            "AWSAppELB",
            &EP_DIMS,
            "MISSING-LB.T1.hourly",
        ),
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
    consume(
        index,
        ConsumerInput {
            id,
            observation,
            observation_scope: scope,
            usage_scope: scope,
            networking: NetworkingEvidence {
                resource: &resource,
                resources: &resources,
                components: &components,
                bytes_spec: None,
                variable_bytes: None,
                ownership: AddressOwnership::Unattested,
                at: PriceInstant::parse(AT).expect("fixture instant"),
            },
        },
    )
}

#[derive(Clone, Copy)]
enum ScopeCase {
    Resource,
    Region,
    ObservationRegion,
    Interval,
    ShortInterval,
    InvalidUsage,
}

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
    let other_region = Region::parse("us-west-2").expect("other fixture region");
    let base = Scope {
        resource: &resource,
        region: &resource.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let short_interval = Interval {
        start_hour: 485_760,
        end_hour: 485_761,
    };
    let observation_scope = match case {
        ScopeCase::Resource => Scope {
            resource: &other_resource,
            ..base
        },
        ScopeCase::ObservationRegion => Scope {
            region: &other_region,
            ..base
        },
        ScopeCase::ShortInterval => Scope {
            interval: short_interval,
            ..base
        },
        _ => base,
    };
    let usage_scope = match case {
        ScopeCase::Region => Scope {
            region: &other_region,
            ..base
        },
        ScopeCase::ShortInterval => Scope {
            interval: short_interval,
            ..base
        },
        ScopeCase::Interval => Scope {
            interval: Interval {
                start_hour: 485_761,
                end_hour: 486_481,
            },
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
        component: component(id),
        hours: DecimalScaled::from_scaled(hours),
        shared_address: None,
    }];
    let components = specs();
    consume(
        index,
        ConsumerInput {
            id,
            observation,
            observation_scope,
            usage_scope,
            networking: NetworkingEvidence {
                resource: &resource,
                resources: &resources,
                components: &components,
                bytes_spec: None,
                variable_bytes: None,
                ownership: AddressOwnership::Unattested,
                at: PriceInstant::parse(AT).expect("fixture instant"),
            },
        },
    )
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
    assert_eq!(
        result.assessment.decision,
        Decision::Unknown(UnknownReason::MissingDependencyScope)
    );
    assert!(result.amount.is_none());
    let invalid_quantity = evaluate_scope_case(
        &index(true),
        id,
        kind,
        observation(),
        ScopeCase::InvalidUsage,
    )
    .expect("invalid quantity is decided before pricing");
    assert_eq!(
        invalid_quantity.assessment.decision,
        Decision::Unknown(UnknownReason::InvalidQuantity)
    );
    assert!(invalid_quantity.amount.is_none());

    for case in [
        ScopeCase::Resource,
        ScopeCase::Region,
        ScopeCase::ObservationRegion,
        ScopeCase::Interval,
    ] {
        let result = evaluate_scope_case(&index(true), id, kind, observation(), case)
            .expect("scope mismatch is a result");
        assert_eq!(
            result.assessment.decision,
            Decision::Unknown(UnknownReason::ConflictingEvidence)
        );
        assert!(result.amount.is_none());
        assert!(result.provenance.is_none());
    }

    let short_observation = Evidence {
        interval: Some(Interval {
            start_hour: 485_760,
            end_hour: 485_761,
        }),
        ..observation()
    };
    let short = evaluate_scope_case(
        &empty,
        id,
        kind,
        short_observation,
        ScopeCase::ShortInterval,
    )
    .expect("short evidence interval is an unknown assessment before pricing");
    assert_eq!(
        short.assessment.decision,
        Decision::Unknown(UnknownReason::InvalidObservationInterval)
    );
    assert!(short.amount.is_none());
    assert!(short.provenance.is_none());
}

#[test]
fn public_consumer_preserves_sub_cent_amounts_and_cent_boundaries() {
    let index = index_with_amounts("0.0000001", "0.005");
    let below = evaluate(
        &index,
        PolicyId::UnreferencedEndpoint,
        "AWS::EC2::VPCEndpoint",
        observation(),
    )
    .expect("sub-cent charge is a result");
    assert_eq!(
        below.assessment.decision,
        Decision::BelowThreshold { amount_minor: 0 }
    );
    assert_eq!(
        below.amount.expect("exact public amount").scaled_units(),
        720_000
    );
    assert_eq!(
        scaled_to_minor(Money::new(9_999_999_999, Currency::USD).scaled_units()).unwrap(),
        99
    );
    assert_eq!(
        scaled_to_minor(Money::new(10_000_000_000, Currency::USD).scaled_units()).unwrap(),
        100
    );

    let below = index_with_amounts("0.0013888888", "0.005");
    let below = evaluate(
        &below,
        PolicyId::UnreferencedEndpoint,
        "AWS::EC2::VPCEndpoint",
        observation(),
    )
    .expect("below boundary prices");
    assert_eq!(
        below.assessment.decision,
        Decision::BelowThreshold { amount_minor: 99 }
    );
    let at = index_with_amounts("0.0013888889", "0.005");
    let at = evaluate(
        &at,
        PolicyId::UnreferencedEndpoint,
        "AWS::EC2::VPCEndpoint",
        observation(),
    )
    .expect("exact boundary prices");
    assert_eq!(
        at.assessment.decision,
        Decision::Priced { amount_minor: 100 }
    );

    let below = index_with_amounts("0.01", "0.0027777777");
    let below = evaluate(
        &below,
        PolicyId::DisabledRegionRetainedAddress,
        "AWS::EC2::EIP",
        observation(),
    )
    .expect("address below boundary prices");
    assert_eq!(
        below.assessment.decision,
        Decision::BelowThreshold { amount_minor: 199 }
    );
    let at = index_with_amounts("0.01", "0.0027777778");
    let at = evaluate(
        &at,
        PolicyId::DisabledRegionRetainedAddress,
        "AWS::EC2::EIP",
        observation(),
    )
    .expect("address exact boundary prices");
    assert_eq!(
        at.assessment.decision,
        Decision::Priced { amount_minor: 200 }
    );
}

#[test]
fn protected_endpoint_retains_its_measured_hourly_price() {
    let index = index_with_amounts("0.001", "0.005");
    let protected = evaluate(
        &index,
        PolicyId::UnreferencedEndpoint,
        "AWS::EC2::VPCEndpoint",
        Evidence {
            protected: true,
            ..observation()
        },
    )
    .expect("protected endpoint is still priced");
    assert_eq!(
        protected.assessment.decision,
        Decision::BelowThreshold { amount_minor: 72 }
    );
    assert_eq!(protected.assessment.guidance, Guidance::None);
    assert_eq!(protected.assessment.charge.amount_minor, Some(72));
    assert!(protected.amount.is_some());
    assert!(protected.provenance.is_some());
}

#[test]
fn public_consumer_prices_both_policies_with_real_provenance() {
    let index = index(true);
    let endpoint = evaluate(
        &index,
        PolicyId::UnreferencedEndpoint,
        "AWS::EC2::VPCEndpoint",
        observation(),
    )
    .expect("endpoint prices");
    assert_eq!(endpoint.assessment.id, PolicyId::UnreferencedEndpoint);
    assert_eq!(endpoint.assessment.id, endpoint.policy.id);
    assert_eq!(endpoint.assessment.evidence, endpoint.observation);
    assert_eq!(
        endpoint.assessment.decision,
        Decision::Priced { amount_minor: 720 }
    );
    assert_eq!(
        endpoint.amount.expect("endpoint amount").scaled_units(),
        72_000_000_000
    );
    assert_eq!(
        endpoint
            .provenance
            .expect("endpoint provenance")
            .publication_timestamp,
        "2026-03-01T00:00:00Z"
    );

    let address = evaluate(
        &index,
        PolicyId::DisabledRegionRetainedAddress,
        "AWS::EC2::EIP",
        observation(),
    )
    .expect("address prices");
    assert_eq!(
        address.assessment.id,
        PolicyId::DisabledRegionRetainedAddress
    );
    assert_eq!(address.assessment.id, address.policy.id);
    assert_eq!(address.assessment.evidence, address.observation);
    assert_eq!(
        address.assessment.decision,
        Decision::Priced { amount_minor: 360 }
    );
    assert!(address.provenance.is_some());
}

#[test]
fn publication_deduplicates_conflicts_recovers_and_reorders() {
    let index = index(true);
    let id = PolicyId::UnreferencedEndpoint;
    let valid = evaluate(&index, id, "AWS::EC2::VPCEndpoint", observation()).unwrap();
    let mut publication = Publication::new();
    assert_eq!(
        publication.publish(valid.clone()),
        PublishOutcome::Published
    );
    assert_eq!(
        publication.publish(valid.clone()),
        PublishOutcome::Duplicate
    );

    let mut removed = observation();
    removed.deployed = None;
    let rejected = evaluate(&index, id, "AWS::EC2::VPCEndpoint", removed).unwrap();
    assert_eq!(publication.publish(rejected), PublishOutcome::Conflict);
    let key = valid.key();
    let conflict = publication.items().get(&key).unwrap();
    assert_eq!(
        conflict.assessment.decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert!(conflict.amount.is_none());
    assert!(conflict.provenance.is_none());
    assert_eq!(
        publication.publish(valid.clone()),
        PublishOutcome::Recovered
    );
    assert!(publication.items().get(&key).unwrap().amount.is_some());

    let address = evaluate(
        &index,
        PolicyId::DisabledRegionRetainedAddress,
        "AWS::EC2::EIP",
        observation(),
    )
    .unwrap();
    let mut forward = Publication::new();
    forward.publish(valid.clone());
    forward.publish(address.clone());
    let mut reverse = Publication::new();
    reverse.publish(address);
    reverse.publish(valid);
    assert_eq!(forward.items(), reverse.items());
}

#[test]
fn public_batch_deduplicates_suppresses_conflicts_and_recovers() {
    let index = index(true);
    let resource = ResourceKey {
        account: AccountId::parse("123456789012").expect("fixture account"),
        region: Region::parse(REGION).expect("fixture region"),
        kind: Kind::parse("AWS::EC2::VPCEndpoint").expect("fixture kind"),
        id: ResourceId::parse("network-1").expect("fixture resource"),
    };
    let resources = [NetworkingResource {
        component: NetworkingComponent::VpcEndpoint,
        hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
        shared_address: None,
    }];
    let scope = Scope {
        resource: &resource,
        region: &resource.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let components = specs();
    let networking = NetworkingEvidence {
        resource: &resource,
        resources: &resources,
        components: &components,
        bytes_spec: None,
        variable_bytes: None,
        ownership: AddressOwnership::Unattested,
        at: PriceInstant::parse(AT).expect("fixture instant"),
    };
    let valid = ConsumerInput {
        id: PolicyId::UnreferencedEndpoint,
        observation: observation(),
        observation_scope: scope,
        usage_scope: scope,
        networking,
    };
    let mut missing_evidence = observation();
    missing_evidence.dependency_scope = None;
    let rejected_input = ConsumerInput {
        observation: missing_evidence,
        ..valid
    };

    let duplicate_result = assess_batch(&index, &[valid, valid]);
    assert!(duplicate_result.is_ok());
    let duplicate = duplicate_result.ok();
    assert!(duplicate.is_some());
    let Some(duplicate) = duplicate else {
        return;
    };
    assert_eq!(duplicate.assessments.len(), 1);
    assert_eq!(
        duplicate
            .assessments
            .first()
            .map(|item| item.assessment.decision),
        Some(Decision::Priced { amount_minor: 720 })
    );
    assert_eq!(duplicate.total_savings_minor, 720);

    let rejected_result = assess_batch(&index, &[valid, rejected_input]);
    assert!(rejected_result.is_ok());
    let Some(rejected_report) = rejected_result.ok() else {
        return;
    };
    assert_eq!(rejected_report.assessments.len(), 1);
    assert_eq!(
        rejected_report
            .assessments
            .first()
            .map(|item| item.assessment.decision),
        Some(Decision::Unknown(UnknownReason::ConflictingEvidence))
    );
    assert_eq!(rejected_report.total_savings_minor, 0);
    assert!(
        rejected_report
            .assessments
            .first()
            .is_some_and(|item| item.amount.is_none())
    );
    assert!(
        rejected_report
            .assessments
            .first()
            .is_some_and(|item| item.provenance.is_none())
    );

    let recovered_result = assess_batch(&index, &[valid, rejected_input, valid]);
    assert!(recovered_result.is_ok());
    let Some(recovered) = recovered_result.ok() else {
        return;
    };
    assert_eq!(recovered.assessments.len(), 1);
    assert_eq!(
        recovered
            .assessments
            .first()
            .map(|item| item.assessment.decision),
        Some(Decision::Priced { amount_minor: 720 })
    );
    assert_eq!(recovered.total_savings_minor, 720);
}

#[test]
fn public_consumer_rejects_released_address_in_disabled_region() {
    let mut evidence = observation();
    evidence.region_enabled = Some(false);
    evidence.address_retained = Some(false);
    let outcome = evaluate(
        &index(true),
        PolicyId::DisabledRegionRetainedAddress,
        "AWS::EC2::EIP",
        evidence,
    )
    .map(|result| {
        (
            result.assessment.decision,
            result.amount.is_none(),
            result.provenance.is_none(),
        )
    })
    .map_err(|error| error.to_string());
    assert_eq!(outcome, Ok((Decision::NoMatch, true, true)));
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA107),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_consumer_tracks_network_evidence_and_hourly_offer(policy_index in 0_u8..=1, hourly_millis in 1_u8..=10, gate in 0_u8..=7) {
        let (id, kind, threshold, active) = match policy_index {
            0 => (
                PolicyId::UnreferencedEndpoint,
                "AWS::EC2::VPCEndpoint",
                100,
                gate != 1 && gate != 3,
            ),
            _ => (
                PolicyId::DisabledRegionRetainedAddress,
                "AWS::EC2::EIP",
                200,
                gate != 1 && gate != 3 && gate != 7,
            ),
        };
        let rate = format!("0.{hourly_millis:03}");
        let index = index_with_amounts(&rate, &rate);
        let mut evidence = observation();
        if id == PolicyId::UnreferencedEndpoint {
            evidence.dependency_scope = match gate {
                2 => None,
                3 => Some(super::super::DependencyScope::Complete { active_references: 1 }),
                _ => Some(super::super::DependencyScope::Complete {
                    active_references: if active { 0 } else { 1 },
                }),
            };
        } else {
            evidence.region_enabled = match gate {
                2 => None,
                3 => Some(true),
                7 => Some(false),
                _ => Some(!active),
            };
            evidence.address_retained = Some(gate != 7);
        }
        if gate == 4 {
            evidence.interval = None;
        }
        evidence.protected = gate == 5;
        evidence.retention_required = gate == 6;
        if policy_index == 0 && hourly_millis == 1 && gate == 5 {
            prop_assert_eq!(id, PolicyId::UnreferencedEndpoint);
            prop_assert!(evidence.protected);
        }

        let result = match evaluate(&index, id, kind, evidence) {
            Ok(result) => result,
            Err(error) => return Err(TestCaseError::fail(format!("supported fixed hourly offer: {error}"))),
        };
        prop_assert_eq!(result.policy.id, id);
        prop_assert_eq!(result.observation, evidence);
        prop_assert_eq!(result.assessment.id, id);
        if policy_index == 0 && hourly_millis == 1 && gate == 5 {
            prop_assert_eq!(result.assessment.charge.amount_minor, Some(72));
            prop_assert_eq!(result.assessment.decision, Decision::BelowThreshold { amount_minor: 72 });
            prop_assert_eq!(result.assessment.guidance, Guidance::None);
        }
        if matches!(gate, 2 | 4) {
            let reason = if gate == 2 && id == PolicyId::UnreferencedEndpoint {
                UnknownReason::MissingDependencyScope
            } else if gate == 2 {
                UnknownReason::MissingRegionStatus
            } else {
                UnknownReason::MissingObservationInterval
            };
            prop_assert_eq!(result.assessment.decision, Decision::Unknown(reason));
            prop_assert!(result.amount.is_none());
            prop_assert!(result.provenance.is_none());
        } else if !active {
            prop_assert_eq!(result.assessment.decision, Decision::NoMatch);
            prop_assert!(result.amount.is_none());
            prop_assert!(result.provenance.is_none());
        } else {
            prop_assert_eq!(evidence.address_retained, Some(true));
            let expected_minor = i128::from(hourly_millis) * 72;
            prop_assert_eq!(result.assessment.charge.quantity_scaled, Some(720 * super::super::HOUR_SCALE));
            prop_assert_eq!(result.assessment.charge.amount_minor, Some(expected_minor));
            prop_assert_eq!(result.assessment.charge.currency, Some(WasteCurrency::Usd));
            prop_assert_eq!(result.assessment.charge.source, Some(PriceSource::AwsPriceIndex));
            prop_assert!(result.assessment.charge.provenance_present);
            prop_assert!(result.provenance.is_some());
            let Some(amount) = result.amount else {
                return Err(TestCaseError::fail("eligible offer yields public amount"));
            };
            prop_assert_eq!(amount.currency(), crate::prices::p01::Currency::USD);
            prop_assert_eq!(amount.scaled_units(), expected_minor * 100_000_000);
            let expected_decision = if expected_minor >= threshold {
                Decision::Priced { amount_minor: expected_minor }
            } else {
                Decision::BelowThreshold { amount_minor: expected_minor }
            };
            prop_assert_eq!(result.assessment.decision, expected_decision);
            let expected_guidance = if expected_minor >= threshold && gate == 5 {
                Guidance::BlockedByProtection
            } else if expected_minor >= threshold && gate == 6 {
                Guidance::BlockedByRetention
            } else if expected_minor >= threshold {
                Guidance::ReviewRemediation
            } else {
                Guidance::None
            };
            prop_assert_eq!(result.assessment.guidance, expected_guidance);
        }
    }
}

fn deployed_finding<'a>(id: PolicyId, resource: &'a ResourceKey, period: u64) -> Finding {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
            .expect("fixture evidence context"),
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )
    .expect("fixture finding envelope");
    Finding::new(
        id.as_str().as_bytes(),
        b"1",
        resource.id.as_str().as_bytes(),
        b"aws-inventory://deployed-network",
        EvidenceReference::from_bytes(
            [match id {
                PolicyId::UnreferencedEndpoint => 1,
                PolicyId::DisabledRegionRetainedAddress => 2,
            }; 32],
        ),
        period,
        envelope,
    )
    .expect("fixture deployed finding")
}

#[test]
fn production_batch_publishes_network_assessments_into_the_live_report() {
    let index_builder = index;
    let price_index = index_builder(true);
    let account = AccountId::parse("123456789012").expect("fixture account");
    let region = Region::parse(REGION).expect("fixture region");
    let endpoint_resource = ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse("AWS::EC2::VPCEndpoint").expect("fixture endpoint kind"),
        id: ResourceId::parse("endpoint-1").expect("fixture endpoint ID"),
    };
    let address_resource = ResourceKey {
        account,
        region,
        kind: Kind::parse("AWS::EC2::EIP").expect("fixture address kind"),
        id: ResourceId::parse("address-1").expect("fixture address ID"),
    };
    let endpoint_finding = deployed_finding(
        PolicyId::UnreferencedEndpoint,
        &endpoint_resource,
        ABSOLUTE_INTERVAL.end_hour as u64,
    );
    let address_finding = deployed_finding(
        PolicyId::DisabledRegionRetainedAddress,
        &address_resource,
        ABSOLUTE_INTERVAL.end_hour as u64,
    );
    let findings = [&endpoint_finding, &address_finding];
    let source = b"aws-inventory://deployed-network";
    let coverage = [
        ResourceCoverageEvidence::new(&endpoint_resource, Eligibility::Eligible, true, source),
        ResourceCoverageEvidence::new(&address_resource, Eligibility::Eligible, true, source),
    ];
    let finding_bindings = [
        FindingResourceBinding::new(&endpoint_finding, &endpoint_resource),
        FindingResourceBinding::new(&address_finding, &address_resource),
    ];
    let source_links = [
        (&endpoint_resource, source.as_slice()),
        (&address_resource, source.as_slice()),
    ];
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "network",
                status: SectionStatus::Complete,
                findings: &findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: 2,
                    observed: 2,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            },
            &finding_bindings,
        )
        .expect("deployed report section");
    let view = builder.finish();
    let redacted_accounts: [AccountId; 0] = [];
    let redacted_resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&redacted_accounts, &redacted_resources, &contacts)
        .with_cost_consent();
    let safe_report = share_view(&view, &policy).expect("share-safe report");
    let endpoint_view = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id() == PolicyId::UnreferencedEndpoint.as_str().as_bytes()
        })
        .expect("endpoint report finding");
    let address_view = view
        .findings()
        .find(|finding| {
            finding.finding().rule_id()
                == PolicyId::DisabledRegionRetainedAddress.as_str().as_bytes()
        })
        .expect("address report finding");

    let endpoint_usage = [NetworkingResource {
        component: NetworkingComponent::VpcEndpoint,
        hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
        shared_address: None,
    }];
    let address_usage = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
        shared_address: None,
    }];
    let endpoint_scope = Scope {
        resource: &endpoint_resource,
        region: &endpoint_resource.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let address_scope = Scope {
        resource: &address_resource,
        region: &address_resource.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let components = specs();
    let endpoint_input = ConsumerInput {
        id: PolicyId::UnreferencedEndpoint,
        observation: observation(),
        observation_scope: endpoint_scope,
        usage_scope: endpoint_scope,
        networking: NetworkingEvidence {
            resource: &endpoint_resource,
            resources: &endpoint_usage,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture price instant"),
        },
    };
    let address_input = ConsumerInput {
        id: PolicyId::DisabledRegionRetainedAddress,
        observation: observation(),
        observation_scope: address_scope,
        usage_scope: address_scope,
        networking: NetworkingEvidence {
            resource: &address_resource,
            resources: &address_usage,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture price instant"),
        },
    };
    let valid_rows = [
        (endpoint_input, endpoint_view),
        (endpoint_input, endpoint_view),
        (address_input, address_view),
        (address_input, address_view),
    ];
    let mismatched = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(endpoint_input, address_view)],
    );
    assert!(matches!(
        mismatched,
        Err(ReportPublicationError::FindingBinding)
    ));
    let valid = assess_and_publish_batch(&price_index, &view, &safe_report, &valid_rows)
        .expect("production batch publishes into report");
    assert_eq!(valid.network.assessments.len(), 2);
    assert_eq!(valid.network.total_savings_minor, 1_080);
    let endpoint_result = valid
        .network
        .assessments
        .iter()
        .find(|result| result.policy.id == PolicyId::UnreferencedEndpoint)
        .expect("endpoint result");
    assert_eq!(endpoint_result.assessment.id, endpoint_result.policy.id);
    assert_eq!(
        endpoint_result.assessment.evidence,
        endpoint_result.observation
    );
    assert_eq!(
        endpoint_result.assessment.guidance,
        Guidance::ReviewRemediation
    );
    let address_result = valid
        .network
        .assessments
        .iter()
        .find(|result| result.policy.id == PolicyId::DisabledRegionRetainedAddress)
        .expect("address result");
    assert_eq!(address_result.assessment.id, address_result.policy.id);
    assert_eq!(
        address_result.assessment.evidence,
        address_result.observation
    );
    assert_eq!(
        address_result.assessment.guidance,
        Guidance::ReviewRemediation
    );
    assert_eq!(
        valid
            .savings_csv
            .matches("123456789012,7.2,USD,monthly,known\r\n")
            .count(),
        1
    );
    assert!(
        valid
            .savings_csv
            .contains("123456789012,7.2,USD,monthly,known\r\n")
    );
    assert!(
        valid
            .savings_csv
            .contains("123456789012,3.6,USD,monthly,known\r\n")
    );
    assert_eq!(
        valid
            .savings_csv
            .matches("123456789012,3.6,USD,monthly,known\r\n")
            .count(),
        1
    );

    let mut missing_dependency = observation();
    missing_dependency.dependency_scope = None;
    let rejected_endpoint = ConsumerInput {
        observation: missing_dependency,
        ..endpoint_input
    };
    let rejected_after_valid_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[
            (endpoint_input, endpoint_view),
            (rejected_endpoint, endpoint_view),
        ],
    )
    .expect("rejected observation after valid report");
    assert_eq!(rejected_after_valid_report.network.total_savings_minor, 0);
    let rejected_after_valid = rejected_after_valid_report
        .network
        .assessments
        .first()
        .expect("one conflicted result");
    assert_eq!(
        rejected_after_valid.assessment.decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert!(rejected_after_valid.amount.is_none());
    assert!(rejected_after_valid.provenance.is_none());
    assert!(rejected_after_valid_report.savings_csv.contains(&format!(
        "123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
    )));
    assert!(!rejected_after_valid_report.savings_csv.contains("7.2"));

    let rejected_endpoint_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(rejected_endpoint, endpoint_view)],
    )
    .expect("missing endpoint scope report");
    assert_eq!(rejected_endpoint_report.network.total_savings_minor, 0);
    assert_eq!(
        rejected_endpoint_report
            .network
            .assessments
            .first()
            .expect("one network result")
            .assessment
            .decision,
        Decision::Unknown(UnknownReason::MissingDependencyScope)
    );
    assert!(rejected_endpoint_report.savings_csv.contains(&format!(
        "123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
    )));
    assert!(!rejected_endpoint_report.savings_csv.contains("7.2"));

    let missing_interval = ConsumerInput {
        observation: Evidence {
            interval: None,
            ..observation()
        },
        ..endpoint_input
    };
    let interval_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(missing_interval, endpoint_view)],
    )
    .expect("missing interval report");
    assert_eq!(interval_report.network.total_savings_minor, 0);
    assert_eq!(
        interval_report
            .network
            .assessments
            .first()
            .expect("one network result")
            .assessment
            .decision,
        Decision::Unknown(UnknownReason::MissingObservationInterval)
    );
    assert!(!interval_report.savings_csv.contains("7.2"));

    let missing_region = ConsumerInput {
        observation: Evidence {
            region_enabled: None,
            ..observation()
        },
        ..address_input
    };
    let region_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(missing_region, address_view)],
    )
    .expect("missing region report");
    assert_eq!(region_report.network.total_savings_minor, 0);
    assert_eq!(
        region_report
            .network
            .assessments
            .first()
            .expect("one network result")
            .assessment
            .decision,
        Decision::Unknown(UnknownReason::MissingRegionStatus)
    );
    assert!(!region_report.savings_csv.contains("3.6"));

    let missing_address_region = ConsumerInput {
        observation: Evidence {
            region_enabled: None,
            ..observation()
        },
        ..address_input
    };
    let address_conflict_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[
            (address_input, address_view),
            (missing_address_region, address_view),
        ],
    )
    .expect("missing address evidence after valid report");
    assert_eq!(address_conflict_report.network.total_savings_minor, 0);
    let address_conflict = address_conflict_report
        .network
        .assessments
        .first()
        .expect("one conflicted address result");
    assert_eq!(
        address_conflict.assessment.decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert!(address_conflict.amount.is_none());
    assert!(address_conflict.provenance.is_none());
    assert!(address_conflict_report.savings_csv.contains(&format!(
        "123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
    )));
    assert!(!address_conflict_report.savings_csv.contains("3.6"));

    let address_recovered_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[
            (address_input, address_view),
            (missing_address_region, address_view),
            (address_input, address_view),
        ],
    )
    .expect("address evidence recovers after conflict");
    assert_eq!(address_recovered_report.network.total_savings_minor, 360);
    assert_eq!(
        address_recovered_report
            .network
            .assessments
            .first()
            .expect("one recovered address result")
            .assessment
            .decision,
        Decision::Priced { amount_minor: 360 }
    );
    assert_eq!(
        address_recovered_report
            .savings_csv
            .matches("123456789012,3.6,USD,monthly,known\r\n")
            .count(),
        1
    );
    assert_eq!(address_recovered_report.network.assessments.len(), 1);

    let missing_retention = ConsumerInput {
        observation: Evidence {
            address_retained: None,
            ..observation()
        },
        ..address_input
    };
    let retention_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(missing_retention, address_view)],
    )
    .expect("missing retention report");
    assert_eq!(retention_report.network.total_savings_minor, 0);
    assert_eq!(
        retention_report
            .network
            .assessments
            .first()
            .expect("one network result")
            .assessment
            .decision,
        Decision::Unknown(UnknownReason::MissingRetentionEvidence)
    );
    assert!(!retention_report.savings_csv.contains("3.6"));

    let enabled_address = ConsumerInput {
        observation: Evidence {
            region_enabled: Some(true),
            ..observation()
        },
        ..address_input
    };
    let enabled_address_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(enabled_address, address_view)],
    )
    .expect("enabled-region address no-match report");
    assert_eq!(enabled_address_report.network.total_savings_minor, 0);
    assert_eq!(
        enabled_address_report
            .network
            .assessments
            .first()
            .expect("one address result")
            .assessment
            .decision,
        Decision::NoMatch
    );
    assert!(!enabled_address_report.savings_csv.contains("3.6"));

    let active_endpoint = ConsumerInput {
        observation: Evidence {
            dependency_scope: Some(DependencyScope::Complete {
                active_references: 1,
            }),
            ..observation()
        },
        ..endpoint_input
    };
    let active_endpoint_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(active_endpoint, endpoint_view)],
    )
    .expect("active reference no-match report");
    assert_eq!(active_endpoint_report.network.total_savings_minor, 0);
    assert_eq!(
        active_endpoint_report
            .network
            .assessments
            .first()
            .expect("one network result")
            .assessment
            .decision,
        Decision::NoMatch
    );
    assert!(!active_endpoint_report.savings_csv.contains("7.2"));

    let protected_endpoint = ConsumerInput {
        observation: Evidence {
            protected: true,
            ..observation()
        },
        ..endpoint_input
    };
    let protected_endpoint_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(protected_endpoint, endpoint_view)],
    )
    .expect("protected endpoint report");
    assert_eq!(protected_endpoint_report.network.total_savings_minor, 720);
    let protected_endpoint_result = protected_endpoint_report
        .network
        .assessments
        .first()
        .expect("one protected endpoint result");
    assert_eq!(
        protected_endpoint_result.assessment.decision,
        Decision::Priced { amount_minor: 720 }
    );
    assert_eq!(
        protected_endpoint_result.assessment.guidance,
        Guidance::BlockedByProtection
    );
    assert!(
        protected_endpoint_report
            .savings_csv
            .contains("123456789012,7.2,USD,monthly,known\r\n")
    );

    let protected_address = ConsumerInput {
        observation: Evidence {
            protected: true,
            ..observation()
        },
        ..address_input
    };
    let protected_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(protected_address, address_view)],
    )
    .expect("protected address report");
    assert_eq!(protected_report.network.total_savings_minor, 360);
    let protected_address_result = protected_report
        .network
        .assessments
        .first()
        .expect("one protected address result");
    assert_eq!(
        protected_address_result.assessment.decision,
        Decision::Priced { amount_minor: 360 }
    );
    assert_eq!(
        protected_address_result.assessment.guidance,
        Guidance::BlockedByProtection
    );
    assert!(
        protected_report
            .savings_csv
            .contains("123456789012,3.6,USD,monthly,known\r\n")
    );

    let retention_locked_address = ConsumerInput {
        observation: Evidence {
            retention_required: true,
            ..observation()
        },
        ..address_input
    };
    let retention_locked_report = assess_and_publish_batch(
        &price_index,
        &view,
        &safe_report,
        &[(retention_locked_address, address_view)],
    )
    .expect("retention-locked address report");
    assert_eq!(retention_locked_report.network.total_savings_minor, 360);
    let retention_locked_result = retention_locked_report
        .network
        .assessments
        .first()
        .expect("one retention-locked address result");
    assert_eq!(
        retention_locked_result.assessment.decision,
        Decision::Priced { amount_minor: 360 }
    );
    assert_eq!(
        retention_locked_result.assessment.guidance,
        Guidance::BlockedByRetention
    );
    assert!(
        retention_locked_report
            .savings_csv
            .contains("123456789012,3.6,USD,monthly,known\r\n")
    );

    let no_rate_index = index_builder(false);
    let unpriced_report = assess_and_publish_batch(
        &no_rate_index,
        &view,
        &safe_report,
        &[(endpoint_input, endpoint_view)],
    )
    .expect("missing authoritative offer emits an explicit unpriced report");
    assert_eq!(unpriced_report.network.total_savings_minor, 0);
    assert_eq!(
        unpriced_report
            .network
            .assessments
            .first()
            .expect("one unpriced network result")
            .assessment
            .decision,
        Decision::Unpriced(UnpricedReason::RateUnavailable)
    );
    assert!(unpriced_report.savings_csv.contains(&format!(
        "123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
    )));
    assert!(!unpriced_report.savings_csv.contains("7.2"));
    let unpriced_address = assess_and_publish_batch(
        &no_rate_index,
        &view,
        &safe_report,
        &[(address_input, address_view)],
    )
    .expect("missing EIP offer emits explicit no-savings");
    assert_eq!(unpriced_address.network.total_savings_minor, 0);
    assert_eq!(
        unpriced_address
            .network
            .assessments
            .first()
            .expect("one unpriced address result")
            .assessment
            .decision,
        Decision::Unpriced(UnpricedReason::RateUnavailable)
    );
    assert!(unpriced_address.savings_csv.contains(&format!(
        "123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"
    )));
    assert!(!unpriced_address.savings_csv.contains("3.6"));
}

#[test]
fn batch_keeps_endpoint_and_address_policy_results_isolated() {
    let index = index(true);
    let endpoint_resource = ResourceKey {
        account: AccountId::parse("123456789012").expect("fixture account"),
        region: Region::parse(REGION).expect("fixture region"),
        kind: Kind::parse("AWS::EC2::VPCEndpoint").expect("fixture kind"),
        id: ResourceId::parse("endpoint-1").expect("fixture resource"),
    };
    let address_resource = ResourceKey {
        account: endpoint_resource.account.clone(),
        region: endpoint_resource.region.clone(),
        kind: Kind::parse("AWS::EC2::EIP").expect("fixture kind"),
        id: ResourceId::parse("address-1").expect("fixture resource"),
    };
    let endpoint_resources = [NetworkingResource {
        component: NetworkingComponent::VpcEndpoint,
        hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
        shared_address: None,
    }];
    let address_resources = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
        shared_address: None,
    }];
    let endpoint_scope = Scope {
        resource: &endpoint_resource,
        region: &endpoint_resource.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let address_scope = Scope {
        resource: &address_resource,
        region: &address_resource.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let components = specs();
    let endpoint = ConsumerInput {
        id: PolicyId::UnreferencedEndpoint,
        observation: observation(),
        observation_scope: endpoint_scope,
        usage_scope: endpoint_scope,
        networking: NetworkingEvidence {
            resource: &endpoint_resource,
            resources: &endpoint_resources,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture instant"),
        },
    };
    let address = ConsumerInput {
        id: PolicyId::DisabledRegionRetainedAddress,
        observation: observation(),
        observation_scope: address_scope,
        usage_scope: address_scope,
        networking: NetworkingEvidence {
            resource: &address_resource,
            resources: &address_resources,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture instant"),
        },
    };
    let report = assess_batch(&index, &[endpoint, address]).expect("two-policy batch");
    assert_eq!(report.assessments.len(), 2);
    assert_eq!(report.total_savings_minor, 1_080);
    let endpoint = report
        .assessments
        .iter()
        .find(|item| item.policy.id == PolicyId::UnreferencedEndpoint)
        .expect("endpoint report item");
    assert_eq!(endpoint.assessment.id, PolicyId::UnreferencedEndpoint);
    assert_eq!(endpoint.assessment.id, endpoint.policy.id);
    assert_eq!(endpoint.assessment.evidence, endpoint.observation);
    assert_eq!(
        endpoint.assessment.decision,
        Decision::Priced { amount_minor: 720 }
    );
    assert!(endpoint.provenance.is_some());
    let address = report
        .assessments
        .iter()
        .find(|item| item.policy.id == PolicyId::DisabledRegionRetainedAddress)
        .expect("address report item");
    assert_eq!(
        address.assessment.id,
        PolicyId::DisabledRegionRetainedAddress
    );
    assert_eq!(address.assessment.id, address.policy.id);
    assert_eq!(address.assessment.evidence, address.observation);
    assert_eq!(
        address.assessment.decision,
        Decision::Priced { amount_minor: 360 }
    );
    assert!(address.provenance.is_some());
}

#[test]
fn public_batch_deduplicates_mixed_order_by_full_subject_and_policy_key() {
    let index = index(true);
    let account = AccountId::parse("123456789012").expect("fixture account");
    let region = Region::parse(REGION).expect("fixture region");
    let endpoint_a = ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse("AWS::EC2::VPCEndpoint").expect("endpoint kind"),
        id: ResourceId::parse("endpoint-a").expect("endpoint a"),
    };
    let endpoint_b = ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse("AWS::EC2::VPCEndpoint").expect("endpoint kind"),
        id: ResourceId::parse("endpoint-b").expect("endpoint b"),
    };
    let address_a = ResourceKey {
        account: account.clone(),
        region: region.clone(),
        kind: Kind::parse("AWS::EC2::EIP").expect("address kind"),
        id: ResourceId::parse("address-a").expect("address a"),
    };
    let address_b = ResourceKey {
        account,
        region,
        kind: Kind::parse("AWS::EC2::EIP").expect("address kind"),
        id: ResourceId::parse("address-b").expect("address b"),
    };
    let endpoint_usage_a = [NetworkingResource {
        component: NetworkingComponent::VpcEndpoint,
        hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
        shared_address: None,
    }];
    let endpoint_usage_b = endpoint_usage_a;
    let address_usage_a = [NetworkingResource {
        component: NetworkingComponent::PublicIpv4,
        hours: DecimalScaled::from_scaled(720 * super::super::HOUR_SCALE),
        shared_address: None,
    }];
    let address_usage_b = address_usage_a;
    let endpoint_scope_a = Scope {
        resource: &endpoint_a,
        region: &endpoint_a.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let endpoint_scope_b = Scope {
        resource: &endpoint_b,
        region: &endpoint_b.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let address_scope_a = Scope {
        resource: &address_a,
        region: &address_a.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let address_scope_b = Scope {
        resource: &address_b,
        region: &address_b.region,
        interval: ABSOLUTE_INTERVAL,
    };
    let components = specs();
    let endpoint_input_a = ConsumerInput {
        id: PolicyId::UnreferencedEndpoint,
        observation: observation(),
        observation_scope: endpoint_scope_a,
        usage_scope: endpoint_scope_a,
        networking: NetworkingEvidence {
            resource: &endpoint_a,
            resources: &endpoint_usage_a,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture instant"),
        },
    };
    let endpoint_input_b = ConsumerInput {
        id: PolicyId::UnreferencedEndpoint,
        observation: observation(),
        observation_scope: endpoint_scope_b,
        usage_scope: endpoint_scope_b,
        networking: NetworkingEvidence {
            resource: &endpoint_b,
            resources: &endpoint_usage_b,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture instant"),
        },
    };
    let address_input_a = ConsumerInput {
        id: PolicyId::DisabledRegionRetainedAddress,
        observation: observation(),
        observation_scope: address_scope_a,
        usage_scope: address_scope_a,
        networking: NetworkingEvidence {
            resource: &address_a,
            resources: &address_usage_a,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture instant"),
        },
    };
    let address_input_b = ConsumerInput {
        id: PolicyId::DisabledRegionRetainedAddress,
        observation: observation(),
        observation_scope: address_scope_b,
        usage_scope: address_scope_b,
        networking: NetworkingEvidence {
            resource: &address_b,
            resources: &address_usage_b,
            components: &components,
            bytes_spec: None,
            variable_bytes: None,
            ownership: AddressOwnership::Unattested,
            at: PriceInstant::parse(AT).expect("fixture instant"),
        },
    };
    let report = assess_batch(
        &index,
        &[
            endpoint_input_a,
            address_input_a,
            endpoint_input_b,
            address_input_b,
            endpoint_input_b,
            endpoint_input_a,
            address_input_b,
            address_input_a,
        ],
    )
    .expect("mixed duplicate subjects are assessed");
    assert_eq!(report.assessments.len(), 4);
    assert_eq!(report.total_savings_minor, 2_160);
    for (subject, id, amount_minor) in [
        (&endpoint_a, PolicyId::UnreferencedEndpoint, 720),
        (&endpoint_b, PolicyId::UnreferencedEndpoint, 720),
        (&address_a, PolicyId::DisabledRegionRetainedAddress, 360),
        (&address_b, PolicyId::DisabledRegionRetainedAddress, 360),
    ] {
        let key = PublicationKey {
            subject: subject.clone(),
            id,
        };
        let matches = report
            .assessments
            .iter()
            .filter(|item| item.key() == key)
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1);
        let item = matches.first().expect("one result for complete key");
        assert_eq!(item.subject, *subject);
        assert_eq!(item.policy.id, id);
        assert_eq!(item.assessment.id, id);
        assert_eq!(item.assessment.decision, Decision::Priced { amount_minor });
        assert_eq!(item.assessment.charge.amount_minor, Some(amount_minor));
        assert!(item.amount.is_some());
        assert!(item.provenance.is_some());
    }
}

#[test]
fn foreign_component_sku_is_explicitly_unpriced() {
    let index = index_with_endpoint_offer_service("AmazonEC2");
    let mut components = specs();
    let [_, _, component, _] = &mut components;
    *component = spec(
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
    assert_eq!(
        result.assessment.decision,
        Decision::Unpriced(UnpricedReason::RateUnavailable)
    );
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
    assert_eq!(
        missing.assessment.decision,
        Decision::Unpriced(UnpricedReason::RateUnavailable)
    );
    assert!(missing.amount.is_none());

    let recovered = evaluate(
        &index(true),
        PolicyId::DisabledRegionRetainedAddress,
        "AWS::EC2::EIP",
        observation(),
    )
    .expect("catalog EIP rate can be used when present");
    assert_eq!(
        recovered.assessment.decision,
        Decision::Priced { amount_minor: 360 }
    );
    assert_eq!(
        recovered
            .amount
            .expect("recovered public EIP charge")
            .scaled_units(),
        36_000_000_000,
    );
    assert!(recovered.provenance.is_some());
}

#[test]
fn unpriced_and_unsupported_service_kind_fail_closed() {
    let empty = index(false);
    let unpriced = evaluate(
        &empty,
        PolicyId::UnreferencedEndpoint,
        "AWS::EC2::VPCEndpoint",
        observation(),
    )
    .expect("unpriced is a result");
    assert_eq!(
        unpriced.assessment.decision,
        Decision::Unpriced(UnpricedReason::RateUnavailable)
    );
    assert!(unpriced.amount.is_none());
    assert!(unpriced.provenance.is_none());

    let wrong_kind = evaluate(
        &empty,
        PolicyId::UnreferencedEndpoint,
        "AWS::EC2::VPCEndpointService",
        observation(),
    )
    .expect("kind mismatch is a pure result");
    assert_eq!(wrong_kind.assessment.decision, Decision::NoMatch);
    assert!(wrong_kind.amount.is_none());
    assert!(wrong_kind.provenance.is_none());
}
