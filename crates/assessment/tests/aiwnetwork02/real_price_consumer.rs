use super::*;
use inventory_assessment::evidence::fact::EvidenceReference;
use inventory_assessment::prices::p01::Currency as PriceCurrency;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p06::{
    ComponentRateSpec, NetworkingComponent, NetworkingFixedQuery,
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
    .expect("fixture offer serializes")
}

fn price_index() -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region"),
        &offer_bytes(),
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

fn query(region: &Region, components: [ComponentRateSpec<'static>; 4]) -> NetworkingFixedQuery<'_> {
    NetworkingFixedQuery {
        partition: Partition::Aws,
        region,
        currency: PriceCurrency::USD,
        at: PriceInstant::parse("2025-06-01T00:00:00Z").expect("fixture instant"),
        components,
    }
}

fn key(id: CheckId) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse(SUBJECT.account).expect("fixture account"),
        region: Region::parse(SUBJECT.region).expect("fixture region"),
        kind: Kind::parse(policy(id).kind.aws_kind()).expect("fixture kind"),
        id: ResourceId::parse(SUBJECT.resource_id).expect("fixture resource"),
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
    .expect("real report path preserves assessment evidence")
}

fn expected_row(amount: &str, coverage: &str) -> String {
    format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,daily,{coverage}\r\n")
}

fn expected_alternative_rate_identity() -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    for part in ["T1", "NAT-SKU.T1.AlternativeRate", "AlternativeRate"] {
        let len = u64::try_from(part.len()).expect("short fixed identity fits u64");
        hasher.update(&len.to_le_bytes());
        hasher.update(part.as_bytes());
    }
    *hasher.finalize().as_bytes()
}

fn expected_rate_identity(id: CheckId) -> [u8; 32] {
    let (offer_term, dimension, identity) = if id == NAT {
        ("T1", "NAT-SKU.T1.SharedRate", "SharedRate")
    } else {
        ("T1", "EP-SKU.T1.SharedRate", "SharedRate")
    };
    let mut hasher = blake3::Hasher::new();
    for part in [offer_term, dimension, identity] {
        let len = u64::try_from(part.len()).expect("short fixed identity fits u64");
        hasher.update(&len.to_le_bytes());
        hasher.update(part.as_bytes());
    }
    *hasher.finalize().as_bytes()
}

#[test]
fn indexed_fixed_rates_flow_through_the_real_consumer_for_both_checks() {
    let index = price_index();
    let region = Region::parse(REGION).expect("fixture region");
    let specs = specs();
    let query = query(&region, specs);
    for (id, expected, daily) in [
        (NAT, 151_200_000_000, "1.08"),
        (ENDPOINT, 16_800_000_000, "0.24"),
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
        let assessment = assess_fixed(input).expect("indexed charge binds to the observation");
        assert_eq!(assessment.savings_minor(), Some(expected));
        let key = if id == ENDPOINT {
            ResourceKey {
                id: ResourceId::parse(subject.resource_id).expect("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        assert_eq!(key.id.as_str(), subject.resource_id);
        assert_eq!(project(input, &key), Some(expected_row(daily, "known")));

        let mut missing = observation(id);
        missing.metrics = None;
        let unknown_input = FixedAssessmentInput {
            observation: missing,
            ..input
        };
        let unknown = assess_fixed(unknown_input).expect("observation errors precede pricing");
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
        let mismatch = assess_fixed(mismatch_input).expect("resource mismatch precedes pricing");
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

        let mut incomplete = observation_for_subject(id, subject);
        match incomplete.metrics.as_mut().expect("metrics") {
            MetricEvidence::Nat {
                bytes_in_from_source,
                ..
            } => {
                bytes_in_from_source
                    .as_mut()
                    .expect("sample")
                    .datapoint_count = Some(policy(id).lookback_hours as u64 - 1);
            }
            MetricEvidence::Endpoint { bytes_processed } => {
                bytes_processed.as_mut().expect("sample").datapoint_count =
                    Some(policy(id).lookback_hours as u64 - 1);
            }
        }
        let incomplete_input = FixedAssessmentInput {
            observation: incomplete,
            ..input
        };
        let incomplete =
            assess_fixed(incomplete_input).expect("incomplete datapoints precede pricing");
        assert!(matches!(
            incomplete,
            Assessment::Unknown {
                reason: UnknownReason::IncompleteDatapointCoverage,
                ..
            }
        ));
        assert_eq!(incomplete.savings_minor(), None);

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
            .expect("p06 unpriced charge is an assessment result, not a caller error");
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
        let recovered = assess_fixed(input).expect("restored indexed SKU restores pricing");
        let Assessment::Match { matched, .. } = recovered else {
            panic!("valid price evidence must restore a match");
        };
        assert!(matches!(
            matched.decision,
            PriceDecision::Priced(PriceComponent {
                provenance: Some(PriceProvenance::IndexedAwsRateIdentity(identity)),
                ..
            }) if identity == expected_rate_identity(id)
        ));
        assert_eq!(recovered.savings_minor(), Some(expected));
        let recovered_csv = project(input, &key).expect("recovered price has a report row");
        assert_eq!(recovered_csv, expected_row(daily, "known"));
        let unpriced_report = project_fixed_savings_with_assessment(
            unpriced_input,
            &key,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .expect("report preserves the typed policy decision beside shared facts");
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
    }
}

#[test]
fn selected_alternative_indexed_nat_rate_changes_identity_and_expected_savings() {
    let index = price_index();
    let region = Region::parse(REGION).expect("fixture region");
    let mut components = specs();
    components[1].dimension_code = "NAT-SKU.T1.AlternativeRate";
    let query = query(&region, components);
    let input = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &index,
        query,
    };

    let assessment = assess_fixed(input).expect("alternative indexed rate is selectable");
    assert_eq!(assessment.savings_minor(), Some(168_000_000_000));
    let Assessment::Match { matched, .. } = assessment else {
        panic!("selected valid rate must produce a priced match");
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
        Some(expected_row("1.20", "known"))
    );
}

// Fixed-seed exploration broadens input pairing; the deterministic test below
// guarantees every policy ID and cleanup-block combination.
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
            (NAT, 151_200_000_000, "1.08")
        } else {
            (ENDPOINT, 16_800_000_000, "0.24")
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
                id: ResourceId::parse(subject.resource_id).expect("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        let index = price_index();
        let region = Region::parse(REGION).expect("fixture region");
        let input = FixedAssessmentInput {
            id,
            subject,
            observation: observation_for_subject(id, subject),
            index: &index,
            query: query(&region, specs()),
        };
        let clear = project_fixed_savings_with_assessment(
            input,
            &resource,
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        ).expect("valid fixed rate reaches report boundary");
        prop_assert!(matches!(
            clear.assessment,
            Assessment::Match { matched: Match { decision: PriceDecision::Priced(_), .. }, .. }
        ));
        prop_assert_eq!(clear.assessment.savings_minor(), Some(expected_savings));
        prop_assert_eq!(clear.csv.as_deref(), Some(expected_row(daily, "known").as_str()));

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
        ).expect("blocked fixed rate reaches report boundary");
        prop_assert!(matches!(
            blocked.assessment,
            Assessment::Match { matched: Match { decision: PriceDecision::CleanupBlocked(actual), .. }, .. }
                if actual == block
        ));
        prop_assert_eq!(blocked.assessment.savings_minor(), None);
        prop_assert_eq!(blocked.csv.as_deref(), Some(expected_row("", "unknown").as_str()));
    }
}

#[test]
fn real_price_consumer_deterministically_covers_both_ids_and_both_cleanup_blocks() {
    let index = price_index();
    let region = Region::parse(REGION).expect("fixture region");
    let query = query(&region, specs());
    for (id, expected_savings, daily) in [
        (NAT, 151_200_000_000, "1.08"),
        (ENDPOINT, 16_800_000_000, "0.24"),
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
                id: ResourceId::parse(subject.resource_id).expect("fixture endpoint resource"),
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
        .expect("valid fixed rate reaches report boundary");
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
        assert_eq!(clear.csv, Some(expected_row(daily, "known")));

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
            .expect("protected or retained fixed rate reaches report boundary");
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
    let region = Region::parse(REGION).expect("fixture region");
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
                id: ResourceId::parse(subject.resource_id).expect("fixture endpoint resource"),
                ..key(id)
            }
        } else {
            key(id)
        };
        assert_eq!(key.id.as_str(), subject.resource_id);
        let valid_csv = project(valid, &key).expect("valid evidence publishes one priced row");
        assert_eq!(valid_csv, expected_row(daily, "known"));

        let rejected = FixedAssessmentInput {
            observation: Observation {
                dependency_scope: None,
                ..observation_for_subject(id, subject)
            },
            ..valid
        };
        let rejected_csv = project(rejected, &key).expect("rejected evidence remains explicit");
        assert_eq!(rejected_csv, expected_row("", "unknown"));
        let rejected_assessment =
            assess_fixed(rejected).expect("missing dependency scope precedes pricing");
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
            assess_fixed(active).expect("active traffic is an assessment result");
        assert!(matches!(
            active_assessment,
            Assessment::NoMatch {
                reason: NoMatchReason::ActiveTraffic,
                ..
            }
        ));
        assert_eq!(active_assessment.savings_minor(), None);
        assert_eq!(project(active, &key), None);

        let recovered_csv = project(valid, &key).expect("valid evidence recovers after rejection");
        assert_eq!(recovered_csv, valid_csv);
    }
}

#[test]
fn indexed_batch_consumer_reports_both_ids_deduplicates_and_recovers() {
    let index = price_index();
    let region = Region::parse(REGION).expect("fixture region");
    let query = query(&region, specs());
    let nat_key = key(NAT);
    let endpoint_key = key(ENDPOINT);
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
        id: ResourceId::parse("vpce-0123456789abcdef0").expect("fixture endpoint"),
        ..endpoint_key
    };
    let expected = format!(
        "{SAVINGS_CSV_HEADER}123456789012,1.08,USD,daily,known\r\n123456789012,0.24,USD,daily,known\r\n"
    );
    let projected = project_fixed_savings_batch(
        &[nat, endpoint, nat],
        &[nat_key.clone(), endpoint_key.clone(), nat_key.clone()],
        EvidenceReference::from_bytes([7; 32]),
        1_735_689_600_000,
        true,
    )
    .expect("real batch consumer emits canonical report rows");
    assert_eq!(projected, expected);
    let duplicate_endpoint = project_fixed_savings_batch(
        &[nat, endpoint, endpoint],
        &[nat_key.clone(), endpoint_key.clone(), endpoint_key.clone()],
        EvidenceReference::from_bytes([7; 32]),
        1_735_689_600_000,
        true,
    )
    .expect("duplicate endpoint evidence collapses through the report boundary");
    assert_eq!(duplicate_endpoint, expected);
    assert_eq!(
        project_fixed_savings_batch(
            &[endpoint, nat],
            &[endpoint_key.clone(), nat_key.clone()],
            EvidenceReference::from_bytes([7; 32]),
            1_735_689_600_000,
            true,
        )
        .expect("input order does not affect canonical output"),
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
        .expect("missing scope projects an explicit unpriced finding"),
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
        .expect("active counterexample emits no report finding"),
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
        .expect("valid case recovers after rejection"),
        format!("{SAVINGS_CSV_HEADER}123456789012,1.08,USD,daily,known\r\n")
    );
}

#[test]
fn each_selected_component_is_classified_independently_of_other_unsupported_rates() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region"),
        &offer_bytes_with_units("GB-Mo", "Hrs"),
    )
    .expect("unsupported endpoint unit and valid NAT rate index");
    let region = Region::parse(REGION).expect("fixture region");
    let nat_input = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &index,
        query: query(&region, specs()),
    };
    let nat_assessment = assess_fixed(nat_input).expect("valid NAT rate remains usable");
    assert_eq!(nat_assessment.savings_minor(), Some(75_600_000_000));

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
        assess_fixed(endpoint_input).expect("unsupported endpoint price is an assessment");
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
        Region::parse(REGION).expect("fixture region"),
        &offer_bytes_with_component_units("Hrs", "Hrs", "GB-Mo"),
    )
    .expect("unsupported unrelated IPv4 unit indexes");
    let region = Region::parse(REGION).expect("fixture region");
    let components = specs();
    let query = query(&region, components);
    let good_index = price_index();
    let good_nat = FixedAssessmentInput {
        id: NAT,
        subject: SUBJECT,
        observation: observation(NAT),
        index: &good_index,
        query,
    };
    let before = assess_fixed(good_nat).expect("valid NAT evidence prices before rejection");
    assert_eq!(before.savings_minor(), Some(151_200_000_000));
    assert_eq!(
        project(good_nat, &key(NAT)),
        Some(expected_row("1.08", "known"))
    );
    let nat = FixedAssessmentInput {
        index: &index,
        ..good_nat
    };
    let priced = assess_fixed(nat).expect("NAT quote must not inherit unrelated IPv4 failure");
    assert_eq!(priced.savings_minor(), Some(151_200_000_000));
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
        .expect("immediately adverse selected rate remains an explicit unpriced assessment");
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
    .expect("typed policy assessment accompanies the canonical report");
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
    let recovered = assess_fixed(good_nat).expect("valid NAT evidence recovers after rejection");
    assert_eq!(recovered.savings_minor(), Some(151_200_000_000));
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
        query,
    };
    let endpoint_price = assess_fixed(endpoint).expect("endpoint has its own valid rate");
    assert_eq!(endpoint_price.savings_minor(), Some(16_800_000_000));
    let endpoint_key = ResourceKey {
        id: ResourceId::parse(endpoint_subject.resource_id).expect("fixture endpoint"),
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
        Region::parse(REGION).expect("fixture region"),
        &offer_bytes_with_endpoint_unit("GB-Mo"),
    )
    .expect("supported monthly-unit endpoint rate indexes");
    let region = Region::parse(REGION).expect("fixture region");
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
        assess_fixed(input).expect("unsupported fixed unit becomes unpriced assessment");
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
                id: ResourceId::parse("vpce-0123456789abcdef0").expect("fixture endpoint"),
                ..key(ENDPOINT)
            }
        ),
        Some(expected_row("", "unknown"))
    );
}

#[test]
fn real_consumer_rejects_wrong_service_and_region() {
    let index = price_index();
    let region = Region::parse(REGION).expect("fixture region");
    let query = query(&region, specs());
    let mut wrong_service = specs();
    wrong_service[1].service_code = "AmazonEC2";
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

    let error = assess_fixed(FixedAssessmentInput {
        id: NAT,
        subject: Subject {
            region: "us-west-2",
            ..SUBJECT
        },
        observation: observation(NAT),
        index: &index,
        query,
    });
    assert!(matches!(error, Err(FixedAssessmentError::RegionMismatch)));
}
