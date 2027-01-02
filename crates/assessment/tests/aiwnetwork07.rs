#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, Finding, ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::ops::networking_cost::{AddressOwnership, NetworkingEvidence};
use inventory_assessment::prices::p01::DecimalScaled;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p06::{
    ComponentRateSpec, NetworkingComponent, NetworkingResource,
};
use inventory_assessment::report::csv::savings::UNKNOWN_SAVINGS_COVERAGE;
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wnetwork07::consumer::{
    ConsumerAssessment, ConsumerInput, NetworkReport, Scope, assess_and_publish_batch,
    assess_batch, consume,
};
use inventory_assessment::waste::wnetwork07::{
    ChargeEvidence, Currency as WasteCurrency, Decision, DependencyScope, Evidence, Guidance,
    Interval, PolicyId, PriceSource, UnknownReason, UnpricedReason, assess, policy_kind,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use serde_json::{Map, json};

const REGION: &str = "us-east-1";
const PRICE_AT: &str = "2025-06-01T00:00:00Z";
const EFFECTIVE: &str = "2025-01-01T00:00:00Z";
const INTERVAL: Interval = Interval {
    start_hour: 485_760,
    end_hour: 486_480,
};
const QUANTITY_SCALED: i128 = 7_200_000_000_000;
const SOURCE: &[u8] = b"aws-inventory://aiwnetwork07-integration";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const EP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
const EIP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
macro_rules! expect_test {
    ($result:expr, $message:literal) => {{
        let result = $result;
        assert!(result.is_ok(), $message);
        match result {
            Ok(value) => value,
            Err(_) => return,
        }
    }};
}

fn rate_spec(
    component: NetworkingComponent,
    sku: &'static str,
    service_code: &'static str,
    dimensions: &'static [(&'static str, &'static str)],
    rate_code: &'static str,
) -> ComponentRateSpec<'static> {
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

fn offer_bytes(
    include_rates: bool,
    endpoint_amount: &str,
    address_amount: &str,
) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut products = Map::new();
    let mut terms = Map::new();
    for (sku, service, amount) in [
        (
            if include_rates {
                "EP-SKU"
            } else {
                "UNRELATED-EP-SKU"
            },
            "AmazonVPC",
            endpoint_amount,
        ),
        (
            if include_rates {
                "EIP-SKU"
            } else {
                "UNRELATED-EIP-SKU"
            },
            "AmazonEC2",
            address_amount,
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
    Ok(serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": terms}
    }))?)
}

fn index(
    include_rates: bool,
    endpoint_amount: &str,
    address_amount: &str,
) -> Result<PriceIndex, Box<dyn Error>> {
    let bytes = offer_bytes(include_rates, endpoint_amount, address_amount)?;
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &bytes,
    )?)
}

struct Fixture {
    endpoint: ResourceKey,
    endpoint_service: ResourceKey,
    address: ResourceKey,
    endpoint_usage: [NetworkingResource<'static>; 1],
    address_usage: [NetworkingResource<'static>; 1],
    components: [ComponentRateSpec<'static>; 4],
    at: PriceInstant,
}

impl Fixture {
    fn new() -> Result<Self, Box<dyn Error>> {
        let account = AccountId::parse("123456789012")?;
        let region = Region::parse(REGION)?;
        let endpoint = ResourceKey {
            account: account.clone(),
            region: region.clone(),
            kind: Kind::parse("AWS::EC2::VPCEndpoint")?,
            id: ResourceId::parse("endpoint-integration")?,
        };
        let endpoint_service = ResourceKey {
            account: account.clone(),
            region: region.clone(),
            kind: Kind::parse("AWS::EC2::VPCEndpointService")?,
            id: ResourceId::parse("endpoint-service-integration")?,
        };
        let address = ResourceKey {
            account,
            region,
            kind: Kind::parse("AWS::EC2::EIP")?,
            id: ResourceId::parse("address-integration")?,
        };
        let endpoint_usage = [NetworkingResource {
            component: NetworkingComponent::VpcEndpoint,
            hours: DecimalScaled::from_scaled(QUANTITY_SCALED),
            shared_address: None,
        }];
        let address_usage = [NetworkingResource {
            component: NetworkingComponent::PublicIpv4,
            hours: DecimalScaled::from_scaled(QUANTITY_SCALED),
            shared_address: None,
        }];
        let components = [
            rate_spec(
                NetworkingComponent::PublicIpv4,
                "EIP-SKU",
                "AmazonEC2",
                &EIP_DIMS,
                "EIP-SKU.T1.hourly",
            ),
            rate_spec(
                NetworkingComponent::NatGateway,
                "MISSING-NAT",
                "AmazonNAT",
                &EP_DIMS,
                "MISSING-NAT.T1.hourly",
            ),
            rate_spec(
                NetworkingComponent::VpcEndpoint,
                "EP-SKU",
                "AmazonVPC",
                &EP_DIMS,
                "EP-SKU.T1.SharedRate",
            ),
            rate_spec(
                NetworkingComponent::LoadBalancer,
                "MISSING-LB",
                "AWSAppELB",
                &EP_DIMS,
                "MISSING-LB.T1.hourly",
            ),
        ];
        Ok(Self {
            endpoint,
            endpoint_service,
            address,
            endpoint_usage,
            address_usage,
            components,
            at: PriceInstant::parse(PRICE_AT)?,
        })
    }

    fn input(&self, id: PolicyId, observation: Evidence) -> ConsumerInput<'_> {
        self.input_for_resource(
            id,
            observation,
            match id {
                PolicyId::UnreferencedEndpoint => &self.endpoint,
                PolicyId::DisabledRegionRetainedAddress => &self.address,
            },
        )
    }

    fn input_for_resource<'a>(
        &'a self,
        id: PolicyId,
        observation: Evidence,
        resource: &'a ResourceKey,
    ) -> ConsumerInput<'a> {
        let resources = match id {
            PolicyId::UnreferencedEndpoint => &self.endpoint_usage,
            PolicyId::DisabledRegionRetainedAddress => &self.address_usage,
        };
        let scope = Scope {
            resource,
            region: &resource.region,
            interval: INTERVAL,
        };
        ConsumerInput {
            id,
            observation,
            observation_scope: scope,
            usage_scope: scope,
            networking: NetworkingEvidence {
                resource,
                resources,
                components: &self.components,
                bytes_spec: None,
                variable_bytes: None,
                ownership: AddressOwnership::Unattested,
                at: self.at,
            },
        }
    }
}

fn valid_evidence() -> Evidence {
    Evidence {
        deployed: Some(true),
        interval: Some(INTERVAL),
        dependency_scope: Some(DependencyScope::Complete {
            active_references: 0,
        }),
        region_enabled: Some(false),
        address_retained: Some(true),
        protected: false,
        retention_required: false,
    }
}

fn deployed_finding(input: ConsumerInput<'_>) -> Result<Finding, Box<dyn Error>> {
    let id = input.id;
    let resource = input.networking.resource;
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    let reference = input.evidence_reference(SOURCE)?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: id.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: resource.id.as_str().as_bytes(),
            evidence_source: SOURCE,
            evidence_reference: reference,
            period: u64::try_from(INTERVAL.end_hour)?,
            envelope,
        },
    )?)
}

fn only_assessment(report: &NetworkReport) -> Result<&ConsumerAssessment, Box<dyn Error>> {
    if report.assessments.len() != 1 {
        return Err("expected exactly one subject/policy assessment".into());
    }
    match report.assessments.first() {
        Some(item) => Ok(item),
        None => Err("expected one assessment".into()),
    }
}

fn no_savings_matches(item: &ConsumerAssessment, expected: Decision, evidence: Evidence) -> bool {
    item.assessment.decision == expected
        && item.observation == evidence
        && item.assessment.evidence == evidence
        && item.assessment.savings_minor().is_none()
        && item.assessment.charge.amount_minor.is_none()
        && item.amount.is_none()
        && item.provenance.is_none()
}

fn assert_batch_decision(index: &PriceIndex, input: ConsumerInput<'_>, expected: Decision) {
    let result = (|| -> Result<bool, Box<dyn Error>> {
        let report = assess_batch(index, &[input])?;
        let item = only_assessment(&report)?;
        Ok(report.total_savings_minor == 0
            && item.policy.id == input.id
            && item.assessment.id == input.id
            && item.assessment.decision == expected
            && no_savings_matches(item, expected, input.observation))
    })();
    assert!(matches!(result, Ok(true)));
}

fn consume_with_rates(
    fixture: &Fixture,
    id: PolicyId,
    endpoint_amount: &str,
    address_amount: &str,
) -> Result<ConsumerAssessment, Box<dyn Error>> {
    let index = index(true, endpoint_amount, address_amount)?;
    Ok(consume(&index, &fixture.input(id, valid_evidence()))?)
}

fn check_publication_cycle(
    id: PolicyId,
    expected_minor: i128,
    expected_csv: &str,
    adverse: Evidence,
    adverse_observation_region: Option<&str>,
) -> Result<bool, Box<dyn Error>> {
    let index = index(true, "0.010", "0.005")?;
    let fixture = Fixture::new()?;
    let valid = valid_evidence();
    let valid_input = fixture.input(id, valid);
    let mut adverse_evidence = adverse;
    if adverse_evidence == valid {
        adverse_evidence.protected = true;
    } else if adverse_observation_region.is_some() {
        adverse_evidence.protected = !valid.protected;
    }
    let adverse_region = adverse_observation_region.map(Region::parse).transpose()?;
    let mut adverse_input = fixture.input(id, adverse_evidence);
    if let Some(region) = adverse_region.as_ref() {
        adverse_input.observation_scope = Scope {
            region,
            ..adverse_input.observation_scope
        };
    }
    let resource = match id {
        PolicyId::UnreferencedEndpoint => &fixture.endpoint,
        PolicyId::DisabledRegionRetainedAddress => &fixture.address,
    };
    let finding = deployed_finding(valid_input)?;
    let adverse_finding = deployed_finding(adverse_input)?;
    let findings = [&finding, &adverse_finding];
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let bindings = [
        FindingResourceBinding::new(&finding, resource),
        FindingResourceBinding::new(&adverse_finding, resource),
    ];
    let source_links: [(&ResourceKey, &[u8]); 1] = [(resource, SOURCE)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "aiwnetwork07-integration",
            status: SectionStatus::Complete,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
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
            observed_at_ms: OBSERVED_AT_MS,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe_report = share_view(&view, &policy)?;
    let finding_view = view
        .findings()
        .find(|candidate| candidate.finding() == &finding)
        .ok_or("valid deployed finding is present in the assessment view")?;
    let adverse_finding_view = view
        .findings()
        .find(|candidate| candidate.finding() == &adverse_finding)
        .ok_or("adverse deployed finding is present in the assessment view")?;
    let (substituted_input, substituted_finding) = if let Some(region) = adverse_region.as_ref() {
        (
            ConsumerInput {
                observation_scope: Scope {
                    region,
                    ..valid_input.observation_scope
                },
                ..valid_input
            },
            finding_view,
        )
    } else {
        let mut input = adverse_input;
        input.observation.protected = !input.observation.protected;
        (input, adverse_finding_view)
    };
    let rejected = assess_and_publish_batch(
        &index,
        &view,
        &safe_report,
        &[(substituted_input, substituted_finding)],
    );
    let recovered = assess_and_publish_batch(
        &index,
        &view,
        &safe_report,
        &[
            (valid_input, finding_view),
            (valid_input, finding_view),
            (adverse_input, adverse_finding_view),
            (valid_input, finding_view),
        ],
    )?;
    let known_row = format!("123456789012,{expected_csv},USD,monthly,known\r\n");
    let unknown_row = format!("123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");
    let standalone_adverse = assess_and_publish_batch(
        &index,
        &view,
        &safe_report,
        &[(adverse_input, adverse_finding_view)],
    )?;
    let standalone_item = only_assessment(&standalone_adverse.network)?;
    let standalone_decision = if adverse_region.is_some() {
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    } else if adverse.interval != Some(INTERVAL) {
        Decision::Unknown(UnknownReason::InvalidObservationInterval)
    } else {
        match id {
            PolicyId::UnreferencedEndpoint => {
                Decision::Unknown(UnknownReason::MissingDependencyScope)
            }
            PolicyId::DisabledRegionRetainedAddress => {
                Decision::Unknown(UnknownReason::MissingRegionStatus)
            }
        }
    };
    let standalone_matches = standalone_adverse.network.total_savings_minor == 0
        && standalone_item.subject == *resource
        && no_savings_matches(
            standalone_item,
            standalone_decision,
            adverse_input.observation,
        )
        && standalone_adverse
            .savings_csv
            .contains(unknown_row.as_str())
        && !standalone_adverse.savings_csv.contains(known_row.as_str());
    let recovered_item = only_assessment(&recovered.network)?;
    let recovered_matches = recovered_item.policy.id == id
        && recovered_item.assessment.id == id
        && recovered_item.observation == valid
        && recovered_item.assessment.evidence == valid
        && recovered_item.assessment.decision
            == Decision::Priced {
                amount_minor: expected_minor,
            }
        && recovered.network.total_savings_minor == expected_minor
        && recovered_item.amount.is_some()
        && recovered_item.provenance.is_some();
    let known_row_count = recovered.savings_csv.matches(known_row.as_str()).count();
    let adverse_report = assess_and_publish_batch(
        &index,
        &view,
        &safe_report,
        &[
            (valid_input, finding_view),
            (adverse_input, adverse_finding_view),
        ],
    )?;
    let adverse_item = only_assessment(&adverse_report.network)?;
    let adverse_matches = adverse_report.network.total_savings_minor == 0
        && no_savings_matches(
            adverse_item,
            Decision::Unknown(UnknownReason::ConflictingEvidence),
            adverse_input.observation,
        )
        && adverse_report.savings_csv.contains(unknown_row.as_str())
        && !adverse_report.savings_csv.contains(known_row.as_str());
    let recovered_again =
        assess_and_publish_batch(&index, &view, &safe_report, &[(valid_input, finding_view)])?;
    Ok(matches!(rejected, Err(inventory_assessment::waste::wnetwork07::consumer::ReportPublicationError::FindingBinding))
        && recovered_matches
        && standalone_matches
        && known_row_count == 1
        && adverse_matches
        && adverse_report.savings_csv.contains(unknown_row.as_str())
        && !adverse_report.savings_csv.contains(known_row.as_str())
        && recovered_again.network.total_savings_minor == expected_minor
        && recovered_again.savings_csv.contains(known_row.as_str())
        && !recovered_again.savings_csv.contains(unknown_row.as_str()))
}

#[test]
fn deployed_ids_and_duplicate_batches_preserve_real_priced_components() {
    let index = expect_test!(
        index(true, "0.010", "0.005"),
        "priced offer fixture is valid"
    );
    let fixture = expect_test!(Fixture::new(), "resource fixture is valid");
    for (id, kind, expected_minor) in [
        (PolicyId::UnreferencedEndpoint, "AWS::EC2::VPCEndpoint", 720),
        (
            PolicyId::DisabledRegionRetainedAddress,
            "AWS::EC2::EIP",
            360,
        ),
    ] {
        let input = fixture.input(id, valid_evidence());
        let result = expect_test!(
            consume(&index, &input),
            "valid deployed input consumes successfully"
        );
        assert_eq!(result.policy.id, id);
        assert_eq!(result.assessment.id, id);
        assert_eq!(result.subject.kind.as_str(), kind);
        assert_eq!(result.observation, valid_evidence());
        assert_eq!(result.assessment.evidence, valid_evidence());
        assert_eq!(
            result.assessment.decision,
            Decision::Priced {
                amount_minor: expected_minor
            }
        );
        assert_eq!(
            result.assessment.charge.quantity_scaled,
            Some(QUANTITY_SCALED)
        );
        assert_eq!(result.assessment.charge.amount_minor, Some(expected_minor));
        assert_eq!(result.assessment.charge.currency, Some(WasteCurrency::Usd));
        assert_eq!(
            result.assessment.charge.source,
            Some(PriceSource::AwsPriceIndex)
        );
        assert!(result.amount.is_some());
        assert!(result.provenance.is_some());

        let duplicate = expect_test!(
            assess_batch(&index, &[input, input]),
            "duplicate inputs are assessed"
        );
        assert_eq!(duplicate.assessments.len(), 1);
        assert_eq!(duplicate.total_savings_minor, expected_minor);
    }
}

#[test]
fn missing_evidence_and_active_counterexamples_fail_closed() {
    let index = expect_test!(
        index(true, "0.010", "0.005"),
        "priced offer fixture is valid"
    );
    let fixture = expect_test!(Fixture::new(), "resource fixture is valid");
    assert_batch_decision(
        &index,
        fixture.input(
            PolicyId::UnreferencedEndpoint,
            Evidence {
                dependency_scope: None,
                ..valid_evidence()
            },
        ),
        Decision::Unknown(UnknownReason::MissingDependencyScope),
    );
    assert_batch_decision(
        &index,
        fixture.input(
            PolicyId::UnreferencedEndpoint,
            Evidence {
                interval: None,
                ..valid_evidence()
            },
        ),
        Decision::Unknown(UnknownReason::MissingObservationInterval),
    );
    let short_interval = fixture.input(
        PolicyId::UnreferencedEndpoint,
        Evidence {
            interval: Some(Interval {
                start_hour: INTERVAL.start_hour,
                end_hour: INTERVAL.start_hour + 1,
            }),
            ..valid_evidence()
        },
    );
    let short_result = expect_test!(
        consume(&index, &short_interval),
        "valid quantity scope is consumed"
    );
    assert!(no_savings_matches(
        &short_result,
        Decision::Unknown(UnknownReason::InvalidObservationInterval),
        short_interval.observation,
    ));
    assert_batch_decision(
        &index,
        fixture.input(
            PolicyId::DisabledRegionRetainedAddress,
            Evidence {
                region_enabled: None,
                ..valid_evidence()
            },
        ),
        Decision::Unknown(UnknownReason::MissingRegionStatus),
    );
    assert_batch_decision(
        &index,
        fixture.input(
            PolicyId::DisabledRegionRetainedAddress,
            Evidence {
                address_retained: None,
                ..valid_evidence()
            },
        ),
        Decision::Unknown(UnknownReason::MissingRetentionEvidence),
    );
    assert_batch_decision(
        &index,
        fixture.input(
            PolicyId::UnreferencedEndpoint,
            Evidence {
                dependency_scope: Some(DependencyScope::Complete {
                    active_references: 1,
                }),
                ..valid_evidence()
            },
        ),
        Decision::NoMatch,
    );
    let unsupported_endpoint_service = fixture.input_for_resource(
        PolicyId::UnreferencedEndpoint,
        valid_evidence(),
        &fixture.endpoint_service,
    );
    let direct_result = expect_test!(
        consume(&index, &unsupported_endpoint_service),
        "unsupported endpoint service is assessed"
    );
    assert_eq!(
        direct_result.subject.kind.as_str(),
        "AWS::EC2::VPCEndpointService"
    );
    assert!(no_savings_matches(
        &direct_result,
        Decision::NoMatch,
        unsupported_endpoint_service.observation,
    ));
    assert_batch_decision(&index, unsupported_endpoint_service, Decision::NoMatch);
    assert_batch_decision(
        &index,
        fixture.input(
            PolicyId::DisabledRegionRetainedAddress,
            Evidence {
                address_retained: Some(false),
                ..valid_evidence()
            },
        ),
        Decision::NoMatch,
    );
}

#[test]
fn real_price_sides_and_cleanup_flags_remain_distinct() {
    let fixture = expect_test!(Fixture::new(), "resource fixture is valid");
    let endpoint_below = expect_test!(
        consume_with_rates(&fixture, PolicyId::UnreferencedEndpoint, "0.001", "0.005"),
        "endpoint below-threshold rate resolves"
    );
    assert_eq!(
        endpoint_below.assessment.decision,
        Decision::BelowThreshold { amount_minor: 72 }
    );
    let endpoint_above = expect_test!(
        consume_with_rates(&fixture, PolicyId::UnreferencedEndpoint, "0.002", "0.005"),
        "endpoint above-threshold rate resolves"
    );
    assert_eq!(
        endpoint_above.assessment.decision,
        Decision::Priced { amount_minor: 144 }
    );
    let address_below = expect_test!(
        consume_with_rates(
            &fixture,
            PolicyId::DisabledRegionRetainedAddress,
            "0.010",
            "0.002",
        ),
        "address below-threshold rate resolves"
    );
    assert_eq!(
        address_below.assessment.decision,
        Decision::BelowThreshold { amount_minor: 144 }
    );
    let address_above = expect_test!(
        consume_with_rates(
            &fixture,
            PolicyId::DisabledRegionRetainedAddress,
            "0.010",
            "0.004",
        ),
        "address above-threshold rate resolves"
    );
    assert_eq!(
        address_above.assessment.decision,
        Decision::Priced { amount_minor: 288 }
    );

    let index = expect_test!(
        index(true, "0.010", "0.005"),
        "priced offer fixture is valid"
    );
    let protected = expect_test!(
        consume(
            &index,
            &fixture.input(
                PolicyId::UnreferencedEndpoint,
                Evidence {
                    protected: true,
                    ..valid_evidence()
                },
            ),
        ),
        "protected endpoint remains priceable"
    );
    assert_eq!(
        protected.assessment.decision,
        Decision::Priced { amount_minor: 720 }
    );
    assert_eq!(protected.assessment.guidance, Guidance::BlockedByProtection);
    let retention = expect_test!(
        consume(
            &index,
            &fixture.input(
                PolicyId::DisabledRegionRetainedAddress,
                Evidence {
                    retention_required: true,
                    ..valid_evidence()
                },
            ),
        ),
        "retained address remains priceable"
    );
    assert_eq!(
        retention.assessment.decision,
        Decision::Priced { amount_minor: 360 }
    );
    assert_eq!(retention.assessment.guidance, Guidance::BlockedByRetention);
}

fn charge(amount_minor: i128) -> ChargeEvidence {
    ChargeEvidence {
        quantity_scaled: Some(QUANTITY_SCALED),
        amount_minor: Some(amount_minor),
        currency: Some(WasteCurrency::Usd),
        source: Some(PriceSource::AwsPriceIndex),
        provenance_present: true,
        unpriced_reason: None,
    }
}

#[test]
fn exact_threshold_boundaries_are_explicit_at_the_public_decision_api() {
    for (id, below, exact, above) in [
        (PolicyId::UnreferencedEndpoint, 99, 100, 101),
        (PolicyId::DisabledRegionRetainedAddress, 199, 200, 201),
    ] {
        let below_result = assess(id, policy_kind(id), valid_evidence(), charge(below));
        assert_eq!(
            below_result.decision,
            Decision::BelowThreshold {
                amount_minor: below
            }
        );
        let exact_result = assess(id, policy_kind(id), valid_evidence(), charge(exact));
        assert_eq!(
            exact_result.decision,
            Decision::Priced {
                amount_minor: exact
            }
        );
        let above_result = assess(id, policy_kind(id), valid_evidence(), charge(above));
        assert_eq!(
            above_result.decision,
            Decision::Priced {
                amount_minor: above
            }
        );
    }
}

#[test]
fn missing_real_rates_remain_explicitly_unpriced() {
    let index = expect_test!(
        index(false, "0.010", "0.005"),
        "catalog without rates is valid"
    );
    let fixture = expect_test!(Fixture::new(), "resource fixture is valid");
    for id in [
        PolicyId::UnreferencedEndpoint,
        PolicyId::DisabledRegionRetainedAddress,
    ] {
        let result = expect_test!(
            consume(&index, &fixture.input(id, valid_evidence())),
            "valid evidence without real rates remains assessable"
        );
        assert_eq!(result.policy.id, id);
        assert_eq!(result.assessment.id, id);
        assert_eq!(
            result.assessment.decision,
            Decision::Unpriced(UnpricedReason::RateUnavailable)
        );
        assert_eq!(
            result.assessment.charge.unpriced_reason,
            Some(UnpricedReason::RateUnavailable)
        );
        assert_eq!(result.assessment.charge.amount_minor, None);
        assert!(result.amount.is_none());
        assert!(result.provenance.is_none());
    }
}

#[test]
fn public_report_consumer_recover_without_stale_savings() {
    assert!(matches!(
        check_publication_cycle(
            PolicyId::UnreferencedEndpoint,
            720,
            "7.2",
            Evidence {
                dependency_scope: None,
                ..valid_evidence()
            },
            None,
        ),
        Ok(true)
    ));
    assert!(matches!(
        check_publication_cycle(
            PolicyId::DisabledRegionRetainedAddress,
            360,
            "3.6",
            Evidence {
                region_enabled: None,
                ..valid_evidence()
            },
            None,
        ),
        Ok(true)
    ));
    assert!(matches!(
        check_publication_cycle(
            PolicyId::UnreferencedEndpoint,
            720,
            "7.2",
            Evidence {
                interval: Some(Interval {
                    start_hour: INTERVAL.start_hour,
                    end_hour: INTERVAL.start_hour + 1,
                }),
                ..valid_evidence()
            },
            None,
        ),
        Ok(true)
    ));
    assert!(matches!(
        check_publication_cycle(
            PolicyId::UnreferencedEndpoint,
            720,
            "7.2",
            valid_evidence(),
            Some("us-west-2"),
        ),
        Ok(true)
    ));
}
