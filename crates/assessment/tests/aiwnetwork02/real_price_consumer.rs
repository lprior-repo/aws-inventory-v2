use super::*;
use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, EvidenceReference, Finding, ReasonCode,
};
use inventory_assessment::prices::p01::Currency as PriceCurrency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p06::{
    ComponentRateSpec, NetworkingComponent, NetworkingFixedQuery, NetworkingPriceError,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::waste::wnetwork02::{
    Assessment, BatchReportError, CleanupBlock, FixedAssessmentError, FixedAssessmentInput, Match,
    PriceDecision, PriceProvenance, Protection, Retention, UnpricedReason, assess_fixed,
    project_fixed_savings, project_fixed_savings_batch, project_fixed_savings_with_assessment,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use proptest::test_runner::{Config as ProptestConfig, RngSeed};
use serde_json::{Map, json};

trait AssertOk<T> {
    fn assert_ok(self, message: &str) -> T;
}

impl<T, E: std::fmt::Debug> AssertOk<T> for Result<T, E> {
    fn assert_ok(self, message: &str) -> T {
        assert!(self.is_ok(), "{message}: {:?}", self.as_ref().err());
        match self {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        }
    }
}

const REGION: &str = "us-east-1";
static NAT_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonNAT")];
static EIP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonEC2")];
static EP_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AmazonVPC")];
static LB_DIMS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", "AWSAppELB")];

fn offer_bytes() -> Vec<u8> {
    offer_bytes_with_endpoint_unit("Hrs")
}

fn offer_bytes_with_endpoint_unit(endpoint_unit: &str) -> Vec<u8> {
    offer_bytes_with_units(endpoint_unit, "Hrs")
}

fn offer_bytes_with_units(endpoint_unit: &str, nat_unit: &str) -> Vec<u8> {
    offer_bytes_with_component_units(endpoint_unit, nat_unit, "Hrs")
}

fn offer_bytes_with_component_units(
    endpoint_unit: &str,
    nat_unit: &str,
    ipv4_unit: &str,
) -> Vec<u8> {
    let mut products = Map::new();
    for (sku, service) in [
        ("NAT-SKU", "AmazonNAT"),
        ("EIP-SKU", "AmazonEC2"),
        ("EP-SKU", "AmazonVPC"),
        ("LB-SKU", "AWSAppELB"),
    ] {
        products.insert(
            sku.to_owned(),
            json!({"sku": sku, "attributes": {
                "regionCode": REGION, "servicecode": service
            }}),
        );
    }
    let mut terms = Map::new();
    for (sku, rate_code, amount) in [
        ("NAT-SKU", "NAT-SKU.T1.SharedRate", "0.045"),
        ("EIP-SKU", "EIP-SKU.T1.SharedRate", "0.005"),
        ("EP-SKU", "EP-SKU.T1.SharedRate", "0.010"),
        ("LB-SKU", "LB-SKU.T1.SharedRate", "0.025"),
    ] {
        let mut dimensions = Map::new();
        dimensions.insert(
            rate_code.to_owned(),
            json!({
                "rateCode": rate_code,
                "description": "fixed hourly component",
                "unit": match sku {
                    "EP-SKU" => endpoint_unit,
                    "NAT-SKU" => nat_unit,
                    "EIP-SKU" => ipv4_unit,
                    _ => "Hrs",
                },
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": amount}
            }),
        );
        if sku == "NAT-SKU" {
            dimensions.insert(
                "NAT-SKU.T1.AlternativeRate".to_owned(),
                json!({
                    "rateCode": "NAT-SKU.T1.AlternativeRate",
                    "description": "alternate fixed hourly component",
                    "unit": "Hrs",
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": "0.050"}
                }),
            );
        }
        let mut offer_terms = Map::new();
        offer_terms.insert(
            format!("{sku}.T1"),
            json!({
                "sku": sku,
                "offerTermCode": "T1",
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {},
                "priceDimensions": dimensions
            }),
        );
        terms.insert(sku.to_owned(), json!(offer_terms));
    }
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": terms}
    }))
    .assert_ok("fixture offer serializes")
}

fn price_index() -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).assert_ok("fixture region"),
        &offer_bytes(),
    )
    .assert_ok("fixture offer indexes")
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
            "EIP-SKU.T1.SharedRate",
        ),
        spec(
            NetworkingComponent::NatGateway,
            "NAT-SKU",
            "AmazonNAT",
            &NAT_DIMS,
            "NAT-SKU.T1.SharedRate",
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
            "LB-SKU",
            "AWSAppELB",
            &LB_DIMS,
            "LB-SKU.T1.SharedRate",
        ),
    ]
}

fn query<'a>(
    region: &'a Region,
    components: [ComponentRateSpec<'static>; 4],
) -> NetworkingFixedQuery<'a> {
    NetworkingFixedQuery {
        partition: Partition::Aws,
        region,
        currency: PriceCurrency::USD,
        at: PriceInstant::parse("2025-06-01T00:00:00Z").assert_ok("fixture instant"),
        components,
    }
}

fn key(id: CheckId) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse(SUBJECT.account).assert_ok("fixture account"),
        region: Region::parse(SUBJECT.region).assert_ok("fixture region"),
        kind: Kind::parse(policy(id).kind.aws_kind()).assert_ok("fixture kind"),
        id: ResourceId::parse(SUBJECT.resource_id).assert_ok("fixture resource"),
    }
}

fn project(input: FixedAssessmentInput<'_, '_, '_>, key: &ResourceKey) -> Option<String> {
    project_fixed_savings(
        input,
        key,
        EvidenceReference::from_bytes([7; 32]),
        1_735_689_600_000,
        true,
    )
    .assert_ok("real report path preserves assessment evidence")
}

fn observation_for_subject(id: CheckId, _subject: Subject<'static>) -> Observation {
    observation(id)
}

fn metrics_for_subject(id: CheckId, _subject: Subject<'static>, bytes: i128) -> MetricEvidence {
    metrics(id, bytes)
}

fn with_coverage(mut sample: MetricSample, _interval_hours: i64, timestamps: &[i64]) -> MetricSample {
    sample.interval = Some(Interval {
        start_hour: 0,
        end_hour: timestamps.last().copied().unwrap_or(0),
    });
    sample
}

fn endpoint_zone_evidence(
    subject: Subject<'static>,
    zones: &[(&'static str, &'static str)],
) -> EndpointZoneEvidence {
    let mut distinct: Vec<&'static str> = Vec::new();
    for (_, az) in zones {
        if !distinct.contains(az) {
            distinct.push(az);
        }
    }
    EndpointZoneEvidence {
        distinct_azs: distinct.len() as u32,
        resource_id: subject.resource_id.to_owned(),
    }
}

fn fixture_resource(kind: &'static str, resource_id: &'static str, record: Record) -> InventoryResource {
    InventoryResource { kind, resource_id, record }
}

fn published_envelope(
    finding: Option<Finding>,
) -> Option<(CoverageClass, ReasonCode, AmountBasis)> {
    finding.map(|finding| {
        let envelope = finding.envelope();
        (
            envelope.coverage_class(),
            envelope.reason_code(),
            envelope.amount_basis(),
        )
    })
}

fn expected_row(amount: &str, coverage: &str) -> String {
    expected_account_row("123456789012", amount, coverage)
}

fn expected_account_row(account: &str, amount: &str, coverage: &str) -> String {
    format!("{SAVINGS_CSV_HEADER}{account},{amount},USD,monthly,{coverage}\r\n")
}

fn assert_nat_series_timestamp_coverage_rejected<'a>(
    base: FixedAssessmentInput<'a, '_, '_>,
    timestamps: &[i64],
) {
    let names = [
        MetricName::BytesInFromSource,
        MetricName::BytesInFromDestination,
        MetricName::BytesOutToSource,
        MetricName::BytesOutToDestination,
        MetricName::ActiveConnectionCount,
    ];
    for index in 0..names.len() {
        let mut samples = [
            sample(NAT, MetricName::BytesInFromSource, 0),
            sample(NAT, MetricName::BytesInFromDestination, 0),
            sample(NAT, MetricName::BytesOutToSource, 0),
            sample(NAT, MetricName::BytesOutToDestination, 0),
            sample(NAT, MetricName::ActiveConnectionCount, 0),
        ];
        samples[index] = with_coverage(sample(NAT, names[index], 0), 3600, timestamps);
        let observation = Observation {
            metrics: Some(nat_metrics(NAT, samples)),
            ..base.observation
        };
        let input = FixedAssessmentInput {
            observation,
            ..base
        };
        let assessment = assess_fixed(input)
            .assert_ok("every NAT series must independently cover the full interval");
        assert!(matches!(
            assessment,
            Assessment::Unknown {
                reason: UnknownReason::IncompleteDatapointCoverage,
                ..
            }
        ));
        assert_eq!(assessment.savings_minor(), None);
        assert_eq!(project(input, &key(NAT)), Some(expected_row("", "unknown")));
    }
}

fn expected_alternative_rate_identity() -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    for part in ["T1", "NAT-SKU.T1.AlternativeRate", "AlternativeRate"] {
        let len = u64::try_from(part.len()).assert_ok("short fixed identity fits u64");
        hasher.update(&len.to_le_bytes());
        hasher.update(part.as_bytes());
    }
    *hasher.finalize().as_bytes()
}

fn incomplete_metrics(id: CheckId, subject: Subject<'static>) -> Option<MetricEvidence<'static>> {
    let mut metrics = metrics_for_subject(id, subject, 0);
    let incomplete_count = u64::try_from(policy(id).lookback_hours)
        .ok()
        .and_then(|count| count.checked_sub(1));
    match &mut metrics {
        MetricEvidence::Nat {
            active_connection_count: Some(sample),
            ..
        } => sample.datapoint_count = incomplete_count,
        MetricEvidence::Endpoint {
            request_count: Some(sample),
            ..
        } => sample.datapoint_count = incomplete_count,
        _ => return None,
    }
    Some(metrics)
}

fn expected_rate_identity(id: CheckId) -> [u8; 32] {
    let (offer_term, dimension, identity) = if id == NAT {
        ("T1", "NAT-SKU.T1.SharedRate", "SharedRate")
    } else {
        ("T1", "EP-SKU.T1.SharedRate", "SharedRate")
    };
    let mut hasher = blake3::Hasher::new();
    for part in [offer_term, dimension, identity] {
        let len = u64::try_from(part.len()).assert_ok("short fixed identity fits u64");
        hasher.update(&len.to_le_bytes());
        hasher.update(part.as_bytes());
    }
    *hasher.finalize().as_bytes()
}

#[test]
fn endpoint_indexed_price_multiplies_by_proven_availability_zone_count() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    let subject = Subject {
        resource_id: "vpce-0123456789abcdef0",
        ..SUBJECT
    };
    let input = FixedAssessmentInput {
        id: ENDPOINT,
        subject,
        observation: Observation {
            endpoint_zones: Some(endpoint_zone_evidence(
                subject,
                &[
                    ("subnet-0123456789abcdef0", "use1-az1"),
                    ("subnet-1123456789abcdef0", "use1-az2"),
                ],
            )),
            ..observation_for_subject(ENDPOINT, subject)
        },
        index: &index,
        query,
    };
    let assessment = assess_fixed(input).assert_ok("both endpoint AZs are billed");
    assert_eq!(assessment.savings_minor(), Some(144_000_000_000));
    assert_eq!(
        project(
            input,
            &ResourceKey {
                id: ResourceId::parse(subject.resource_id).assert_ok("fixture endpoint"),
                ..key(ENDPOINT)
            }
        ),
        Some(expected_row("0.48", "known"))
    );
}

#[test]
fn endpoint_duplicate_azs_bill_distinct_zones_only() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let subject = Subject {
        resource_id: "vpce-0123456789abcdef0",
        ..SUBJECT
    };
    let evidence = endpoint_zone_evidence(
        subject,
        &[
            ("subnet-0123456789abcdef0", "use1-az1"),
            ("subnet-1123456789abcdef0", "use1-az1"),
        ],
    );
    let input = FixedAssessmentInput {
        id: ENDPOINT,
        subject,
        observation: Observation {
            endpoint_zones: Some(evidence),
            ..observation_for_subject(ENDPOINT, subject)
        },
        index: &index,
        query: query(&region, specs()),
    };
    let assessment = assess_fixed(input).assert_ok("two subnets in one AZ bill once");
    assert_eq!(assessment.savings_minor(), Some(72_000_000_000));
}

#[test]
fn endpoint_missing_or_zero_availability_zones_are_unpriced_without_savings() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    let subject = Subject {
        resource_id: "vpce-0123456789abcdef0",
        ..SUBJECT
    };
    let invalid_endpoint = fixture_resource(
        "AWS::EC2::VPCEndpoint",
        subject.resource_id,
        Record::encode(&Value::Map(BTreeMap::new())).expect("fixture endpoint record encodes"),
    );
    assert!(matches!(
        wnetwork02::EndpointZoneEvidence::from_inventory(
            &invalid_endpoint,
            subject,
            FieldId::new(1).expect("fixture field ID is valid"),
            &[],
            FieldId::new(2).expect("fixture field ID is valid"),
            FieldId::new(3).expect("fixture field ID is valid"),
        ),
        Err(wnetwork02::EndpointZoneEvidenceError::MissingSubnetIds)
    ));
    let input = FixedAssessmentInput {
        id: ENDPOINT,
        subject,
        observation: Observation {
            endpoint_zones: None,
            ..observation_for_subject(ENDPOINT, subject)
        },
        index: &index,
        query,
    };
    let assessment = assess_fixed(input).assert_ok("unproven AZ count is unpriced");
    assert_eq!(assessment.savings_minor(), None);
    assert!(matches!(
        assessment,
        Assessment::Match {
            matched: Match {
                decision: PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity),
                ..
            },
            ..
        }
    ));
}

#[test]
fn nat_indexed_rates_reject_incomplete_timestamps_in_each_series() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    let subject = SUBJECT;
    let base = FixedAssessmentInput {
        id: NAT,
        subject,
        observation: observation_for_subject(NAT, subject),
        index: &index,
        query,
    };
    let mut gapped: Vec<i64> = (0..720).map(|index| 360_000 + index * 3_600).collect();
    for index in 40..gapped.len() {
        let Some(timestamp) = gapped.get_mut(index) else {
            assert!(false, "NAT fixture gap suffix is in bounds");
            return;
        };
        let Some(shifted) = timestamp.checked_add(3600) else {
            assert!(false, "shifted NAT fixture timestamp fits i64");
            return;
        };
        *timestamp = shifted;
    }
    let mut duplicated: Vec<i64> = (0..720).map(|index| 360_000 + index * 3_600).collect();
    let Some(previous) = duplicated.get(39).copied() else {
        assert!(false, "NAT fixture contains timestamp 39");
        return;
    };
    let Some(timestamp) = duplicated.get_mut(40) else {
        assert!(false, "NAT fixture contains timestamp 40");
        return;
    };
    *timestamp = previous;

    assert_nat_series_timestamp_coverage_rejected(base, &gapped);
    assert_nat_series_timestamp_coverage_rejected(base, &duplicated);
}

#[test]
fn indexed_fixed_rates_flow_through_the_real_consumer_for_both_checks() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let specs = specs();
    let query = query(&region, specs);
    for (id, stable_id, expected, daily) in [
        (NAT, "network.nat_zero_traffic", 324_000_000_000, "1.08"),
        (
            ENDPOINT,
            "network.endpoint_zero_traffic",
            72_000_000_000,
            "0.24",
        ),
    ] {
        let subject = if id == ENDPOINT {
            Subject {
                resource_id: "vpce-0123456789abcdef0",
                ..SUBJECT
            }
        } else {
            SUBJECT
        };
        let input = FixedAssessmentInput {
            id,
            subject,
            observation: observation_for_subject(id, subject),
            index: &index,
            query,
        };
        if id == ENDPOINT {
            let endpoint_key = ResourceKey {
                id: ResourceId::parse(subject.resource_id).assert_ok("fixture endpoint resource"),
                ..key(ENDPOINT)
            };
            let mismatched_subject = Subject {
                resource_id: "vpce-1123456789abcdef0",
                ..subject
            };
            let stale_evidence = FixedAssessmentInput {
                observation: Observation {
                    endpoint_zones: Some(endpoint_zone_evidence(
                        mismatched_subject,
                        &[("subnet-2123456789abcdef0", "use1-az2")],
                    )),
                    ..input.observation
                },
                ..input
            };
            let stale = assess_fixed(stale_evidence)
                .assert_ok("AZ evidence for another endpoint is unpriced");
            assert_eq!(stale.savings_minor(), None);
            assert!(matches!(
                stale,
                Assessment::Match {
                    matched: Match {
                        decision: PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity),
                        ..
                    },
                    ..
                }
            ));
            let rejected_report = project_fixed_savings_with_assessment(
                stale_evidence,
                &endpoint_key,
                EvidenceReference::from_bytes([7; 32]),
                1_735_689_600_000,
                true,
            )
            .assert_ok("mismatched endpoint evidence is rejected at the CSV boundary");
            assert_eq!(rejected_report.csv, Some(expected_row("", "unknown")));
            assert_eq!(rejected_report.assessment.savings_minor(), None);
            assert!(matches!(
                rejected_report.assessment,
                Assessment::Match {
                    subject: report_subject,
                    matched: Match {
                        id: CheckId::EndpointSustainedZeroTraffic,
                        decision: PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity),
                        ..
                    },
                } if report_subject == subject
            ));
            let recovered = assess_fixed(input)
                .assert_ok("same endpoint evidence recovers after mismatched AZ evidence");
            assert_eq!(recovered.savings_minor(), Some(expected));
            let recovered_report = project_fixed_savings_with_assessment(
                input,
                &endpoint_key,
                EvidenceReference::from_bytes([7; 32]),
                1_735_689_600_000,
                true,
            )
            .assert_ok("valid endpoint evidence recovers at the CSV boundary");
            assert_eq!(recovered_report.csv, Some(expected_row("0.24", "known")));
            assert_eq!(recovered_report.assessment.savings_minor(), Some(expected));
            assert!(matches!(
                recovered_report.assessment,
                Assessment::Match {
                    subject: report_subject,
                    matched: Match {
                        id: CheckId::EndpointSustainedZeroTraffic,
                        decision: PriceDecision::Priced(_),
                        ..
                    },
                } if report_subject == subject
            ));
            let account_b_subject = Subject {
                account: "210987654321",
                ..subject
            };
            let account_b_input = FixedAssessmentInput {
                subject: account_b_subject,
                observation: Observation {
                    endpoint_zones: Some(endpoint_zone_evidence(
                        subject,
                        &[("subnet-3123456789abcdef0", "use1-az2")],
                    )),
                    ..observation_for_subject(ENDPOINT, account_b_subject)
                },
                ..input
            };
            let account_b_key = ResourceKey {
                account: AccountId::parse(account_b_subject.account).assert_ok("fixture account B"),
                ..endpoint_key
            };
            let account_b_rejected = project_fixed_savings_with_assessment(
                account_b_input,
                &account_b_key,
                EvidenceReference::from_bytes([7; 32]),
                1_735_689_600_000,
                true,
            )
            .assert_ok("account A zone evidence cannot price account B");
            assert_eq!(account_b_rejected.assessment.savings_minor(), None);
            assert_eq!(
                account_b_rejected.csv,
                Some(expected_account_row("210987654321", "", "unknown"))
            );
            assert!(matches!(
                account_b_rejected.assessment,
                Assessment::Match {
                    subject: report_subject,
                    matched: Match {
                        id: CheckId::EndpointSustainedZeroTraffic,
                        decision: PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity),
                        ..
                    },
                } if report_subject == account_b_subject
            ));
            let account_b_valid_input = FixedAssessmentInput {
                observation: observation_for_subject(ENDPOINT, account_b_subject),
                ..account_b_input
            };
            let account_b_recovered = project_fixed_savings_with_assessment(
                account_b_valid_input,
                &account_b_key,
                EvidenceReference::from_bytes([7; 32]),
                1_735_689_600_000,
                true,
            )
            .assert_ok("account B zone evidence recovers at the CSV boundary");
            assert_eq!(
                account_b_recovered.csv,
                Some(expected_account_row("210987654321", "0.24", "known"))
            );
            assert_eq!(
                account_b_recovered.assessment.savings_minor(),
                Some(expected)
            );
        }
        let assessment = match assess_fixed(input) {
            Ok(assessment) => assessment,
            Err(error) => {
                assert!(false, "indexed charge binds to observation: {error}");
                continue;
            }
        };
        assert_eq!(assessment.savings_minor(), Some(expected));
        let Assessment::Match { matched, .. } = assessment else {
            assert!(
                false,
                "valid indexed-rate assessment must retain its policy ID"
            );
            continue;
        };
        assert_eq!(matched.id.as_str(), id.as_str());
        assert!(matches!(
            matched.decision,
            PriceDecision::Priced(PriceComponent {
                provenance: Some(PriceProvenance::IndexedAwsRateIdentity(identity)),
                ..
            }) if identity == expected_rate_identity(id)
        ));
        let active_input = FixedAssessmentInput {
            observation: Observation {
                metrics: Some(metrics_for_subject(id, subject, 1)),
                ..input.observation
            },
            ..input
        };
        let active = assess_fixed(active_input)
            .assert_ok("active counterexample is rejected before savings");
        assert!(matches!(active, Assessment::NoMatch { .. }));
        assert_eq!(active.savings_minor(), None);
        let report_key = if id == ENDPOINT {
            ResourceKey {
                id: ResourceId::parse(subject.resource_id).assert_ok("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        let active_report = project_fixed_savings_with_assessment(
            active_input,
            &report_key,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("active counterexample remains rejected at the report boundary");
        assert_eq!(active_report.csv, None);
        assert!(matches!(
            active_report.assessment,
            Assessment::NoMatch { .. }
        ));
        let recovered =
            assess_fixed(input).assert_ok("valid indexed evidence recovers after active rejection");
        assert_eq!(recovered.savings_minor(), Some(expected));
        let Assessment::Match { matched, .. } = recovered else {
            assert!(false, "recovered valid observation must restore a match");
            continue;
        };
        assert!(matches!(
            matched.decision,
            PriceDecision::Priced(PriceComponent {
                provenance: Some(PriceProvenance::IndexedAwsRateIdentity(identity)),
                ..
            }) if identity == expected_rate_identity(id)
        ));
        let key = if id == ENDPOINT {
            ResourceKey {
                id: ResourceId::parse(subject.resource_id).assert_ok("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        assert_eq!(key.id.as_str(), subject.resource_id);
        let report = project_fixed_savings_with_assessment(
            input,
            &key,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("indexed price reaches the report boundary with its policy identity");
        let Assessment::Match { matched, .. } = report.assessment else {
            assert!(false, "priced report assessment must retain its policy ID");
            continue;
        };
        assert_eq!(matched.id.as_str(), stable_id);
        assert_eq!(report.csv, Some(expected_row(daily, "known")));

        let mut missing = observation(id);
        missing.metrics = None;
        let unknown_input = FixedAssessmentInput {
            observation: missing,
            ..input
        };
        let unknown = assess_fixed(unknown_input).assert_ok("observation errors precede pricing");
        assert!(matches!(
            unknown,
            Assessment::Unknown {
                reason: UnknownReason::MissingMetrics,
                ..
            }
        ));
        assert_eq!(unknown.savings_minor(), None);
        assert_eq!(
            project(unknown_input, &key),
            Some(expected_row("", "unknown"))
        );

        let wrong_resource = observation_for_subject(
            id,
            Subject {
                resource_id: "another-gateway",
                ..SUBJECT
            },
        );
        let mismatch_input = FixedAssessmentInput {
            observation: wrong_resource,
            ..input
        };
        let mismatch = assess_fixed(mismatch_input).assert_ok("resource mismatch precedes pricing");
        assert!(matches!(
            mismatch,
            Assessment::Unknown {
                reason: UnknownReason::MetricResourceMismatch,
                ..
            }
        ));
        assert_eq!(mismatch.savings_minor(), None);
        assert_eq!(
            project(mismatch_input, &key),
            Some(expected_row("", "unknown"))
        );

        let Some(incomplete_metrics) = incomplete_metrics(id, subject) else {
            assert!(false, "fixture metrics must have selected policy shape");
            continue;
        };
        let incomplete = Observation {
            metrics: Some(incomplete_metrics),
            ..observation_for_subject(id, subject)
        };
        let incomplete_input = FixedAssessmentInput {
            observation: incomplete,
            ..input
        };
        let incomplete =
            assess_fixed(incomplete_input).assert_ok("incomplete datapoints precede pricing");
        assert!(matches!(
            incomplete,
            Assessment::Unknown {
                reason: UnknownReason::IncompleteDatapointCoverage,
                ..
            }
        ));
        assert_eq!(incomplete.savings_minor(), None);
        let gap = project_fixed_savings_with_assessment(
            incomplete_input,
            &key,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("incomplete datapoints project as an evidence gap");
        assert_eq!(
            published_envelope(gap.finding),
            Some((
                CoverageClass::NoCoverage,
                ReasonCode::FieldAbsent,
                AmountBasis::Absent
            ))
        );
        assert_eq!(gap.csv, Some(expected_row("", "unknown")));

        let mut unpriced_specs = specs;
        let component = if id == NAT {
            NetworkingComponent::NatGateway
        } else {
            NetworkingComponent::VpcEndpoint
        };
        for spec in &mut unpriced_specs {
            if spec.component == component {
                spec.sku = "ABSENT-SKU";
            }
        }
        let unpriced_input = FixedAssessmentInput {
            query: NetworkingFixedQuery {
                components: unpriced_specs,
                ..query
            },
            ..input
        };
        let unpriced = assess_fixed(unpriced_input)
            .assert_ok("p06 unpriced charge is an assessment result, not a caller error");
        assert!(matches!(
            unpriced,
            Assessment::Match {
                matched: Match {
                    decision: PriceDecision::Unpriced(UnpricedReason::PriceSkuAbsent),
                    ..
                },
                ..
            }
        ));
        assert_eq!(unpriced.savings_minor(), None);
        let recovered = match assess_fixed(input) {
            Ok(assessment) => assessment,
            Err(error) => {
                assert!(false, "restored indexed SKU restores pricing: {error}");
                continue;
            }
        };
        let Assessment::Match { matched, .. } = recovered else {
            assert!(false, "valid price evidence must restore a match");
            continue;
        };
        assert!(matches!(
            matched.decision,
            PriceDecision::Priced(PriceComponent {
                provenance: Some(PriceProvenance::IndexedAwsRateIdentity(identity)),
                ..
            }) if identity == expected_rate_identity(id)
        ));
        assert_eq!(recovered.savings_minor(), Some(expected));
        let recovered_csv = project(input, &key);
        assert_eq!(
            recovered_csv.as_deref(),
            Some(expected_row(daily, "known").as_str())
        );
        let unpriced_report = project_fixed_savings_with_assessment(
            unpriced_input,
            &key,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("report preserves the typed policy decision beside shared facts");
        assert!(matches!(
            unpriced_report.assessment,
            Assessment::Match {
                matched: Match {
                    decision: PriceDecision::Unpriced(UnpricedReason::PriceSkuAbsent),
                    ..
                },
                ..
            }
        ));
        assert_eq!(unpriced_report.csv, Some(expected_row("", "unknown")));
        assert_eq!(
            published_envelope(unpriced_report.finding),
            Some((
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 }
            ))
        );
    }
}

#[test]
fn selected_alternative_indexed_nat_rate_changes_identity_and_expected_savings() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let mut components = specs();
    let Some(component) = components.get_mut(1) else {
        assert!(false, "fixed query must contain the NAT charge");
        return;
    };
    component.dimension_code = "NAT-SKU.T1.AlternativeRate";
    let query = query(&region, components);
    let input = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &index,
        query,
    };

    let assessment = assess_fixed(input).assert_ok("alternative indexed rate is selectable");
    assert_eq!(assessment.savings_minor(), Some(360_000_000_000));
    let Assessment::Match { matched, .. } = assessment else {
        assert!(false, "selected valid rate must produce a priced match");
        return;
    };
    assert!(matches!(
        matched.decision,
        PriceDecision::Priced(PriceComponent {
            provenance: Some(PriceProvenance::IndexedAwsRateIdentity(identity)),
            ..
        }) if identity == expected_alternative_rate_identity()
            && identity != expected_rate_identity(NAT)
    ));
    assert_eq!(
        project(input, &key(NAT)),
        Some(expected_row("1.2", "known"))
    );
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: RngSeed::Fixed(0xA1_02_02),
        ..ProptestConfig::default()
    })]

    #[test]
    fn real_price_consumer_never_publishes_savings_when_protection_or_retention_blocks(
        id_index in 0usize..2,
        block_index in 0usize..2,
    ) {
        let (id, expected_savings, daily) = if id_index == 0 {
            (NAT, 324_000_000_000, "1.08")
        } else {
            (ENDPOINT, 72_000_000_000, "0.24")
        };
        let subject = if id == ENDPOINT {
            Subject {
                resource_id: "vpce-0123456789abcdef0",
                ..SUBJECT
            }
        } else {
            SUBJECT
        };
        let resource = if id == ENDPOINT {
            ResourceKey {
                id: ResourceId::parse(subject.resource_id).assert_ok("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        let index = price_index();
        let region = Region::parse(REGION).assert_ok("fixture region");
        let pricing_query = query(&region, specs());
        let input = FixedAssessmentInput {
            id,
            subject,
            observation: observation_for_subject(id, subject),
            index: &index,
            query: pricing_query,
        };
        let clear_csv = expected_row(daily, "known");
        let clear = project_fixed_savings_with_assessment(
            input,
            &resource,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        ).assert_ok("valid fixed rate reaches report boundary");
        prop_assert!(matches!(
            clear.assessment,
            Assessment::Match { matched: Match { decision: PriceDecision::Priced(_), .. }, .. }
        ), "valid price evidence reaches the report boundary");
        prop_assert_eq!(clear.assessment.savings_minor(), Some(expected_savings));
        prop_assert_eq!(clear.csv.as_deref(), Some(clear_csv.as_str()));

        let (protection, retention, block) = if block_index == 0 {
            (Protection::Protected, Retention::None, CleanupBlock::Protected)
        } else {
            (Protection::None, Retention::Retained, CleanupBlock::Retained)
        };
        let blocked_input = FixedAssessmentInput {
            observation: Observation {
                protection: Some(protection),
                retention: Some(retention),
                ..observation_for_subject(id, subject)
            },
            ..input
        };
        let blocked = project_fixed_savings_with_assessment(
            blocked_input,
            &resource,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        ).assert_ok("blocked fixed rate reaches report boundary");
        prop_assert!(matches!(
            blocked.assessment,
            Assessment::Match { matched: Match { decision: PriceDecision::CleanupBlocked(actual), .. }, .. }
                if actual == block
        ), "cleanup block is preserved");
        prop_assert_eq!(blocked.assessment.savings_minor(), None);
        let blocked_csv = expected_row("", "unknown");
        prop_assert_eq!(blocked.csv.as_deref(), Some(blocked_csv.as_str()));
        prop_assert_eq!(
            published_envelope(blocked.finding),
            Some((
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Uncertain { usd_micros: 0 }
            ))
        );
    }
}

#[test]
fn real_price_consumer_deterministically_covers_both_ids_and_both_cleanup_blocks() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    for (id, expected_savings, monthly) in [
        (NAT, 151_200_000_000, "32.85"),
        (ENDPOINT, 16_800_000_000, "7.3"),
    ] {
        let subject = if id == ENDPOINT {
            Subject {
                resource_id: "vpce-0123456789abcdef0",
                ..SUBJECT
            }
        } else {
            SUBJECT
        };
        let resource = if id == ENDPOINT {
            ResourceKey {
                id: ResourceId::parse(subject.resource_id).assert_ok("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        let input = FixedAssessmentInput {
            id,
            subject,
            observation: observation_for_subject(id, subject),
            index: &index,
            query,
        };
        let clear = project_fixed_savings_with_assessment(
            input,
            &resource,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("valid fixed rate reaches report boundary");
        assert!(matches!(
            clear.assessment,
            Assessment::Match {
                matched: Match {
                    decision: PriceDecision::Priced(_),
                    ..
                },
                ..
            }
        ));
        assert_eq!(clear.assessment.savings_minor(), Some(expected_savings));
        assert_eq!(clear.csv, Some(expected_row(monthly, "known")));

        for (protection, retention, expected_block) in [
            (
                Protection::Protected,
                Retention::None,
                CleanupBlock::Protected,
            ),
            (
                Protection::None,
                Retention::Retained,
                CleanupBlock::Retained,
            ),
        ] {
            let blocked_input = FixedAssessmentInput {
                observation: Observation {
                    protection: Some(protection),
                    retention: Some(retention),
                    ..observation_for_subject(id, subject)
                },
                ..input
            };
            let blocked = project_fixed_savings_with_assessment(
                blocked_input,
                &resource,
                EvidenceReference::from_bytes([7; 32]),
                1_735_689_600_000,
                true,
            )
            .assert_ok("protected or retained fixed rate reaches report boundary");
            assert!(matches!(
                blocked.assessment,
                Assessment::Match {
                    matched: Match {
                        decision: PriceDecision::CleanupBlocked(block),
                        ..
                    },
                    ..
                } if block == expected_block
            ));
            assert_eq!(blocked.assessment.savings_minor(), None);
            assert_eq!(blocked.csv, Some(expected_row("", "unknown")));
        }
    }
}

#[test]
fn consuming_boundary_recovers_after_rejection_and_active_counterexample_is_none() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    for (id, daily) in [(NAT, "1.08"), (ENDPOINT, "0.24")] {
        let subject = if id == ENDPOINT {
            Subject {
                resource_id: "vpce-0123456789abcdef0",
                ..SUBJECT
            }
        } else {
            SUBJECT
        };
        let valid = FixedAssessmentInput {
            id,
            subject,
            observation: observation_for_subject(id, subject),
            index: &index,
            query,
        };
        let key = if id == ENDPOINT {
            ResourceKey {
                id: ResourceId::parse(subject.resource_id).assert_ok("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        assert_eq!(key.id.as_str(), subject.resource_id);
        let valid_csv = project(valid, &key);
        assert_eq!(
            valid_csv.as_deref(),
            Some(expected_row(daily, "known").as_str())
        );

        let rejected = FixedAssessmentInput {
            observation: Observation {
                dependency_scope: None,
                ..observation_for_subject(id, subject)
            },
            ..valid
        };
        let rejected_csv = project(rejected, &key);
        assert_eq!(
            rejected_csv.as_deref(),
            Some(expected_row("", "unknown").as_str())
        );
        let rejected_assessment =
            assess_fixed(rejected).assert_ok("missing dependency scope precedes pricing");
        assert!(matches!(
            rejected_assessment,
            Assessment::Unknown {
                reason: UnknownReason::MissingDependencyScope,
                ..
            }
        ));
        assert_eq!(rejected_assessment.savings_minor(), None);

        let active = FixedAssessmentInput {
            observation: Observation {
                metrics: Some(metrics_for_subject(id, subject, 1)),
                ..observation_for_subject(id, subject)
            },
            ..valid
        };
        let active_assessment =
            assess_fixed(active).assert_ok("active traffic is an assessment result");
        assert!(matches!(
            active_assessment,
            Assessment::NoMatch {
                reason: NoMatchReason::ActiveTraffic,
                ..
            }
        ));
        assert_eq!(active_assessment.savings_minor(), None);
        assert_eq!(project(active, &key), None);

        let recovered_csv = project(valid, &key);
        assert_eq!(recovered_csv, valid_csv);
    }
}

#[test]
fn indexed_batch_consumer_reports_both_ids_deduplicates_and_recovers() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    let nat_key = key(NAT);
    let endpoint_key = ResourceKey {
        id: ResourceId::parse("vpce-0123456789abcdef0").assert_ok("fixture endpoint"),
        ..key(ENDPOINT)
    };
    let nat = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &index,
        query,
    };
    let endpoint = FixedAssessmentInput {
        id: ENDPOINT,
        subject: Subject {
            resource_id: "vpce-0123456789abcdef0",
            ..SUBJECT
        },
        observation: observation_for_subject(
            ENDPOINT,
            Subject {
                resource_id: "vpce-0123456789abcdef0",
                ..SUBJECT
            },
        ),
        index: &index,
        query,
    };
    let endpoint_key = ResourceKey {
        id: ResourceId::parse("vpce-0123456789abcdef0").assert_ok("fixture endpoint"),
        ..endpoint_key
    };
    let expected = format!(
        "{SAVINGS_CSV_HEADER}123456789012,1.08,USD,monthly,known\r\n123456789012,0.24,USD,monthly,known\r\n"
    );
    let projected = project_fixed_savings_batch(
        &[nat, endpoint, nat],
        &[nat_key.clone(), endpoint_key.clone(), nat_key.clone()],
        EvidenceReference::from_bytes([7; 32]),
        1_735_689_600_000,
        true,
    )
    .assert_ok("real batch consumer emits canonical report rows");
    assert_eq!(projected, expected);
    let duplicate_endpoint = project_fixed_savings_batch(
        &[nat, endpoint, endpoint],
        &[nat_key.clone(), endpoint_key.clone(), endpoint_key.clone()],
        EvidenceReference::from_bytes([7; 32]),
        1_735_689_600_000,
        true,
    )
    .assert_ok("duplicate endpoint evidence collapses through the report boundary");
    assert_eq!(duplicate_endpoint, expected);
    assert_eq!(
        project_fixed_savings_batch(
            &[endpoint, nat],
            &[endpoint_key.clone(), nat_key.clone()],
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("input order does not affect canonical output"),
        expected
    );

    let mut invalid = nat;
    invalid.observation.metrics = None;
    let rejected = project_fixed_savings_batch(
        &[nat, invalid],
        &[nat_key.clone(), nat_key.clone()],
        EvidenceReference::from_bytes([7; 32]),
        1_735_689_600_000,
        true,
    );
    assert!(matches!(
        rejected,
        Err(BatchReportError::ConflictingEvidence)
    ));

    let mut incomplete = nat;
    incomplete.observation.dependency_scope = None;
    assert_eq!(
        project_fixed_savings_batch(
            &[incomplete],
            &[nat_key.clone()],
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("missing scope projects an explicit unpriced finding"),
        expected_row("", "unknown")
    );

    let mut active = nat;
    active.observation.metrics = Some(metrics(NAT, 1));
    assert_eq!(
        project_fixed_savings_batch(
            &[active],
            &[nat_key.clone()],
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("active counterexample emits no report finding"),
        SAVINGS_CSV_HEADER
    );
    assert_eq!(
        project_fixed_savings_batch(
            &[nat],
            &[nat_key],
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .assert_ok("valid case recovers after rejection"),
        format!("{SAVINGS_CSV_HEADER}123456789012,1.08,USD,monthly,known\r\n")
    );
}

#[test]
fn each_selected_component_is_classified_independently_of_other_unsupported_rates() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).assert_ok("fixture region"),
        &offer_bytes_with_units("GB-Mo", "Hrs"),
    )
    .assert_ok("unsupported endpoint unit and valid NAT rate index");
    let region = Region::parse(REGION).assert_ok("fixture region");
    let nat_input = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &index,
        query: query(&region, specs()),
    };
    let nat_assessment = assess_fixed(nat_input).assert_ok("valid NAT rate remains usable");
    assert_eq!(nat_assessment.savings_minor(), Some(324_000_000_000));

    let endpoint_subject = Subject {
        resource_id: "vpce-0123456789abcdef0",
        ..SUBJECT
    };
    let endpoint_input = FixedAssessmentInput {
        id: ENDPOINT,
        subject: endpoint_subject,
        observation: observation_for_subject(ENDPOINT, endpoint_subject),
        index: &index,
        query: query(&region, specs()),
    };
    let endpoint_assessment =
        assess_fixed(endpoint_input).assert_ok("unsupported endpoint price is an assessment");
    assert_eq!(endpoint_assessment.savings_minor(), None);
    assert!(matches!(
        endpoint_assessment,
        Assessment::Match {
            matched: Match {
                decision: PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit),
                ..
            },
            ..
        }
    ));
}

#[test]
fn unrelated_non_hourly_indexed_component_does_not_unprice_nat() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).assert_ok("fixture region"),
        &offer_bytes_with_component_units("Hrs", "Hrs", "GB-Mo"),
    )
    .assert_ok("unsupported unrelated IPv4 unit indexes");
    let region = Region::parse(REGION).assert_ok("fixture region");
    let components = specs();
    let pricing_query = query(&region, components);
    let good_index = price_index();
    let good_nat = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &good_index,
        query: pricing_query,
    };
    let before = assess_fixed(good_nat).assert_ok("valid NAT evidence prices before rejection");
    assert_eq!(before.savings_minor(), Some(324_000_000_000));
    assert_eq!(
        project(good_nat, &key(NAT)),
        Some(expected_row("1.08", "known"))
    );
    let nat = FixedAssessmentInput {
        index: &index,
        ..good_nat
    };
    let priced = assess_fixed(nat).assert_ok("NAT quote must not inherit unrelated IPv4 failure");
    assert_eq!(priced.savings_minor(), Some(324_000_000_000));
    assert_eq!(project(nat, &key(NAT)), Some(expected_row("1.08", "known")));
    let mut adverse_specs = specs();
    for component in &mut adverse_specs {
        if component.component == NetworkingComponent::NatGateway {
            component.sku = "ABSENT-SKU";
        }
    }
    let unpriced = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &good_index,
        query: query(&region, adverse_specs),
    };
    let immediate_rejection = assess_fixed(unpriced)
        .assert_ok("immediately adverse selected rate remains an explicit unpriced assessment");
    assert_eq!(immediate_rejection.savings_minor(), None);
    assert!(matches!(
        immediate_rejection,
        Assessment::Match {
            matched: Match {
                decision: PriceDecision::Unpriced(UnpricedReason::PriceSkuAbsent),
                ..
            },
            ..
        }
    ));
    let unpriced_report = project_fixed_savings_with_assessment(
        unpriced,
        &key(NAT),
        EvidenceReference::from_bytes([7; 32]),
        1_735_689_600_000,
        true,
    )
    .assert_ok("typed policy assessment accompanies the canonical report");
    assert!(matches!(
        unpriced_report.assessment,
        Assessment::Match {
            matched: Match {
                decision: PriceDecision::Unpriced(UnpricedReason::PriceSkuAbsent),
                ..
            },
            ..
        }
    ));
    assert_eq!(unpriced_report.csv, Some(expected_row("", "unknown")));
    assert_eq!(
        published_envelope(unpriced_report.finding),
        Some((
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 }
        ))
    );
    let recovered = assess_fixed(good_nat).assert_ok("valid NAT evidence recovers after rejection");
    assert_eq!(recovered.savings_minor(), Some(324_000_000_000));
    assert_eq!(
        project(good_nat, &key(NAT)),
        Some(expected_row("1.08", "known"))
    );

    let endpoint_subject = Subject {
        resource_id: "vpce-0123456789abcdef0",
        ..SUBJECT
    };
    let endpoint = FixedAssessmentInput {
        id: ENDPOINT,
        subject: endpoint_subject,
        observation: observation_for_subject(ENDPOINT, endpoint_subject),
        index: &index,
        query: pricing_query,
    };
    let endpoint_price = assess_fixed(endpoint).assert_ok("endpoint has its own valid rate");
    assert_eq!(endpoint_price.savings_minor(), Some(72_000_000_000));
    let endpoint_key = ResourceKey {
        id: ResourceId::parse(endpoint_subject.resource_id).assert_ok("fixture endpoint"),
        ..key(ENDPOINT)
    };
    assert_eq!(
        project(endpoint, &endpoint_key),
        Some(expected_row("0.24", "known"))
    );
}

#[test]
fn selected_indexed_non_hour_rate_is_unpriced_without_savings() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).assert_ok("fixture region"),
        &offer_bytes_with_endpoint_unit("GB-Mo"),
    )
    .assert_ok("supported monthly-unit endpoint rate indexes");
    let region = Region::parse(REGION).assert_ok("fixture region");
    let input = FixedAssessmentInput {
        id: ENDPOINT,
        subject: Subject {
            resource_id: "vpce-0123456789abcdef0",
            ..SUBJECT
        },
        observation: observation_for_subject(
            ENDPOINT,
            Subject {
                resource_id: "vpce-0123456789abcdef0",
                ..SUBJECT
            },
        ),
        index: &index,
        query: query(&region, specs()),
    };
    let assessment =
        assess_fixed(input).assert_ok("unsupported fixed unit becomes unpriced assessment");
    assert_eq!(assessment.savings_minor(), None);
    assert!(matches!(
        assessment,
        Assessment::Match {
            matched: Match {
                decision: PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit),
                ..
            },
            ..
        }
    ));
    assert_eq!(
        project(
            input,
            &ResourceKey {
                id: ResourceId::parse("vpce-0123456789abcdef0").assert_ok("fixture endpoint"),
                ..key(ENDPOINT)
            }
        ),
        Some(expected_row("", "unknown"))
    );
}

#[test]
fn real_consumer_rejects_wrong_service_and_region() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    let mut wrong_service = specs();
    let Some(component) = wrong_service.get_mut(1) else {
        assert!(false, "fixed query must contain the NAT charge");
        return;
    };
    component.service_code = "AmazonEC2";
    let error = assess_fixed(FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &index,
        query: NetworkingFixedQuery {
            components: wrong_service,
            ..query
        },
    });
    assert!(matches!(error, Err(FixedAssessmentError::ServiceMismatch)));

    let wrong_region_subject = Subject {
        region: "us-west-2",
        ..SUBJECT
    };
    let error = assess_fixed(FixedAssessmentInput {
        id: NAT,
        subject: wrong_region_subject,
        observation: observation_for_subject(NAT, wrong_region_subject),
        index: &index,
        query,
    });
    assert!(matches!(error, Err(FixedAssessmentError::RegionMismatch)));
}

#[test]
fn duplicate_nat_specs_are_validated_in_both_orders_without_deduplicating_exact_duplicates() {
    let index = price_index();
    let region = Region::parse(REGION).assert_ok("fixture region");
    let query = query(&region, specs());
    let valid_nat = specs()[1];
    let mut wrong_nat = valid_nat;
    wrong_nat.service_code = "AmazonEC2";

    for components in [
        [valid_nat, wrong_nat, specs()[2], specs()[3]],
        [wrong_nat, valid_nat, specs()[2], specs()[3]],
    ] {
        let error = assess_fixed(FixedAssessmentInput {
            id: NAT,
            subject: SUBJECT,
            observation: observation(NAT),
            index: &index,
            query: NetworkingFixedQuery {
                components,
                ..query
            },
        });
        assert!(matches!(error, Err(FixedAssessmentError::ServiceMismatch)));
    }

    let mut exact_duplicate = specs();
    exact_duplicate[0] = exact_duplicate[1];
    let error = assess_fixed(FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &index,
        query: NetworkingFixedQuery {
            components: exact_duplicate,
            ..query
        },
    });
    assert!(matches!(
        error,
        Err(FixedAssessmentError::Pricing(
            NetworkingPriceError::InvalidComponentSpecs
        ))
    ));
}
