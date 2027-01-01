use super::*;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
fn rds_test_basis(check: CheckId) -> crate::evidence::fact::AmountBasis {
    match check {
        CheckId::ZeroConnectionInstance => crate::evidence::fact::AmountBasis::Gross {
            usd_micros: 10_000_000,
        },
        CheckId::LowCpuMemoryHeadroom => crate::evidence::fact::AmountBasis::Gross {
            usd_micros: 24_000_000,
        },
    }
}

fn rds_resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let parsed_kind = Kind::parse(kind)?;
    let parsed_id = ResourceId::parse(id)?;
    Ok(ResourceKey {
        account,
        region,
        kind: parsed_kind,
        id: parsed_id,
    })
}

fn rds_binding(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    evidence_byte: u8,
    period: u64,
) -> RdsBinding {
    RdsBinding {
        resource: rds_resource(kind, subject).expect("valid rds resource"),
        source: source.to_string(),
        stable_id: consumer_tests::consumer::rds_finding_version(
            check.as_str().as_bytes(),
            b"1",
            subject,
            source.as_bytes(),
            rds_test_basis(check),
            evidence_byte,
            period,
        )
        .expect("valid rds stable identity")
        .stable_id(),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
    }
}

fn zero_connection_ev(connections: i128, quantity: i128, age_days: i128) -> RdsEvidence {
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections,
        cpu_observed: true,
        cpu_p95_pct: 11,
        memory_observed: true,
        memory_p95_used_pct: 26,
        quantity,
        age_days,
        instance_state_observed: true,
        instance_running: true,
        role_observed: true,
        role: RdsRole::Primary,
        reservation_observed: true,
        reservation_covered: false,
        alternative_instance_class_digest: Some(*blake3::hash(b"db.m6g.medium").as_bytes()),
        instance_class_digest: Some(*blake3::hash(b"db.m6g.large").as_bytes()),
    }
}

fn low_cpu_ev(
    cpu_p95_pct: i128,
    memory_p95_used_pct: i128,
    quantity: i128,
    age_days: i128,
) -> RdsEvidence {
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections: 3,
        cpu_observed: true,
        cpu_p95_pct,
        memory_observed: true,
        memory_p95_used_pct,
        quantity,
        age_days,
        instance_state_observed: true,
        instance_running: true,
        role_observed: true,
        role: RdsRole::Primary,
        reservation_observed: true,
        reservation_covered: false,
        alternative_instance_class_digest: Some(*blake3::hash(b"db.m6g.medium").as_bytes()),
        instance_class_digest: Some(*blake3::hash(b"db.m6g.large").as_bytes()),
    }
}

fn unobserved_zero_connection_ev(quantity: i128, age_days: i128) -> RdsEvidence {
    RdsEvidence {
        connections_observed: false,
        lookback_days: 30,
        connections: 0,
        cpu_observed: true,
        cpu_p95_pct: 50,
        memory_observed: true,
        memory_p95_used_pct: 80,
        quantity,
        age_days,
        instance_state_observed: false,
        instance_running: false,
        role_observed: false,
        role: RdsRole::Primary,
        reservation_observed: true,
        reservation_covered: false,
        alternative_instance_class_digest: None,
        instance_class_digest: None,
    }
}

fn unobserved_low_cpu_ev(quantity: i128, age_days: i128) -> RdsEvidence {
    RdsEvidence {
        connections_observed: true,
        lookback_days: 30,
        connections: 0,
        cpu_observed: false,
        cpu_p95_pct: 0,
        memory_observed: false,
        memory_p95_used_pct: 0,
        quantity,
        age_days,
        instance_state_observed: false,
        instance_running: false,
        role_observed: false,
        role: RdsRole::Primary,
        reservation_observed: true,
        reservation_covered: false,
        alternative_instance_class_digest: None,
        instance_class_digest: None,
    }
}

fn zero_connection_input(subject: &str, quantity: i128) -> RdsInput {
    RdsInput {
        binding: rds_binding(
            CheckId::ZeroConnectionInstance,
            "AWS::RDS::DBInstance",
            subject,
            "cur://rds",
            23,
            17,
        ),
        check: CheckId::ZeroConnectionInstance,
        evidence: zero_connection_ev(0, quantity, 45),
    }
}

fn low_cpu_input(subject: &str, quantity: i128) -> RdsInput {
    RdsInput {
        binding: rds_binding(
            CheckId::LowCpuMemoryHeadroom,
            "AWS::RDS::DBInstance",
            subject,
            "cur://rds",
            24,
            18,
        ),
        check: CheckId::LowCpuMemoryHeadroom,
        evidence: low_cpu_ev(5, 20, quantity, 45),
    }
}

fn request(inputs: Vec<RdsInput>, rates: RdsRates) -> RdsRequest {
    RdsRequest {
        inputs,
        rates,
        policy: RdsPolicy {
            zero_connection_threshold: 1,
            low_cpu_threshold: 1,
            ..RdsPolicy::default_policy()
        },
    }
}

fn test_price_index(
    region: &str,
    price: &str,
    family: &str,
    instance_type: &str,
) -> crate::prices::p02::PriceIndex {
    let bytes = serde_json::json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {
            "SKU-RDS": {
                "sku": "SKU-RDS",
                "productFamily": family,
                "attributes": {
                    "instanceType": instance_type,
                    "regionCode": region,
                },
            },
            "SKU-RDS-ALT": {
                "sku": "SKU-RDS-ALT",
                "productFamily": "Database Instance",
                "attributes": {
                    "instanceType": "db.m6g.medium",
                    "regionCode": region,
                },
            },
            "SKU-RDS-ALT-SAME": {
                "sku": "SKU-RDS-ALT-SAME",
                "productFamily": "Database Instance",
                "attributes": {
                    "instanceType": "db.m6g.large",
                    "regionCode": region,
                },
            },
            "SKU-RDS-ALT-LARGER": {
                "sku": "SKU-RDS-ALT-LARGER",
                "productFamily": "Database Instance",
                "attributes": {
                    "instanceType": "db.m6g.xlarge",
                    "regionCode": region,
                },
            },
        },
        "terms": {
            "OnDemand": {
                "SKU-RDS": {
                    "SKU-RDS.term": {
                        "sku": "SKU-RDS",
                        "offerTermCode": "term",
                        "effectiveDate": "2026-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "SKU-RDS.term.hourly": {
                                "rateCode": "SKU-RDS.term.hourly",
                                "description": "hourly",
                                "unit": "Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": { "USD": price },
                            },
                        },
                    },
                },
                "SKU-RDS-ALT": {
                    "SKU-RDS-ALT.term": {
                        "sku": "SKU-RDS-ALT",
                        "offerTermCode": "term",
                        "effectiveDate": "2026-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "SKU-RDS-ALT.term.hourly": {
                                "rateCode": "SKU-RDS-ALT.term.hourly",
                                "description": "hourly",
                                "unit": "Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": { "USD": "0.05" },
                            },
                        },
                    },
                },
                "SKU-RDS-ALT-SAME": {
                    "SKU-RDS-ALT-SAME.term": {
                        "sku": "SKU-RDS-ALT-SAME",
                        "offerTermCode": "term",
                        "effectiveDate": "2026-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "SKU-RDS-ALT-SAME.term.hourly": {
                                "rateCode": "SKU-RDS-ALT-SAME.term.hourly",
                                "description": "hourly",
                                "unit": "Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": { "USD": "0.05" },
                            },
                        },
                    },
                },
                "SKU-RDS-ALT-LARGER": {
                    "SKU-RDS-ALT-LARGER.term": {
                        "sku": "SKU-RDS-ALT-LARGER",
                        "offerTermCode": "term",
                        "effectiveDate": "2026-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "SKU-RDS-ALT-LARGER.term.hourly": {
                                "rateCode": "SKU-RDS-ALT-LARGER.term.hourly",
                                "description": "hourly",
                                "unit": "Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": { "USD": "0.192" },
                            },
                        },
                    },
                },
            },
        },
    })
    .to_string();
    crate::prices::p02::ingest_offer_file(
        inventory_fleet_core::Partition::Aws,
        inventory_core::inventory::Region::parse(region).expect("test region"),
        bytes.as_bytes(),
    )
    .expect("test offer file")
}

fn production_rates_for_test(resource: &ResourceKey) -> RdsRates {
    let index = test_price_index("us-east-1", "0.096", "Database Instance", "db.m6g.large");
    let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z").expect("instant");
    RdsRates::from_price_index(
        &index,
        resource,
        RdsOfferQuery {
            sku: "SKU-RDS",
            dimensions: &[
                ("instanceType", "db.m6g.large"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS.term.hourly",
        },
        RdsOfferQuery {
            sku: "SKU-RDS-ALT",
            dimensions: &[
                ("instanceType", "db.m6g.medium"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS-ALT.term.hourly",
        },
        at,
    )
    .expect("test rates")
}

#[test]
fn production_rate_requires_a_current_exact_regional_instance_offer_and_binds_authority() {
    let resource = rds_resource("AWS::RDS::DBInstance", "db-1").expect("resource");
    let dimensions = [
        ("instanceType", "db.m6g.large"),
        ("regionCode", "us-east-1"),
    ];
    let alt = RdsOfferQuery {
        sku: "SKU-RDS-ALT",
        dimensions: &[
            ("instanceType", "db.m6g.medium"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS-ALT.term.hourly",
    };
    let index = test_price_index("us-east-1", "0.096", "Database Instance", "db.m6g.large");
    let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z").expect("instant");
    let rates = RdsRates::from_price_index(
        &index,
        &resource,
        RdsOfferQuery {
            sku: "SKU-RDS",
            dimensions: &dimensions,
            dimension_code: "SKU-RDS.term.hourly",
        },
        alt,
        at,
    )
    .expect("resolved exact regional SKU");
    assert_eq!(rates.rate_per_unit, Some(69_120_000));
    assert_eq!(rates.alternative_rate_per_unit, Some(36_000_000));
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            RdsPolicy::default_policy(),
            RdsRates::unresolved(),
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let authority = rates.authority().expect("bound price provenance");
    assert_eq!(authority.resource(), &resource);
    assert_eq!(authority.sku(), "SKU-RDS");
    assert_eq!(
        authority.dimensions(),
        &[
            ("instanceType".to_owned(), "db.m6g.large".to_owned()),
            ("regionCode".to_owned(), "us-east-1".to_owned())
        ]
    );
    assert_eq!(authority.currency(), *b"USD");
    assert_eq!(authority.unit(), crate::prices::p01::Unit::Hours);
    assert_eq!(authority.monthly_usd_micros(), 69_120_000);
    assert_eq!(
        authority.index_date(),
        crate::prices::p01::PriceDate::new(2026, 3, 1).expect("date")
    );
    assert!(authority.rate_date() <= authority.index_date());
    assert!(authority.index_date() <= authority.assessment_date());
    assert_eq!(authority.assessment_date(), at.date());
    assert_eq!(authority.region(), "us-east-1");
    assert_eq!(
        authority.rate_date(),
        crate::prices::p01::PriceDate::new(2026, 1, 1).expect("date")
    );
    assert!(authority.index_sha256().iter().any(|byte| *byte != 0));
    assert!(rates.applies_to(&resource));
    let other = rds_resource("AWS::RDS::DBInstance", "db-2").expect("other resource");
    assert!(!rates.applies_to(&other));
}

#[test]
fn production_rate_rejects_missing_or_wrong_pricing_scope_and_recovers() {
    let resource = rds_resource("AWS::RDS::DBInstance", "db-1").expect("resource");
    let region_dimensions = [
        ("instanceType", "db.m6g.large"),
        ("regionCode", "us-east-1"),
    ];
    let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z").expect("instant");
    let index = test_price_index("us-east-1", "0.096", "Database Instance", "db.m6g.large");
    let wrong_region = test_price_index("us-west-2", "0.096", "Database Instance", "db.m6g.large");
    let wrong_region_alt = RdsOfferQuery {
        sku: "SKU-RDS-ALT",
        dimensions: &[
            ("instanceType", "db.m6g.medium"),
            ("regionCode", "us-west-2"),
        ],
        dimension_code: "SKU-RDS-ALT.term.hourly",
    };
    let alt = || RdsOfferQuery {
        sku: "SKU-RDS-ALT",
        dimensions: &[
            ("instanceType", "db.m6g.medium"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS-ALT.term.hourly",
    };
    assert_eq!(
        RdsRates::from_price_index(
            &wrong_region,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &[
                    ("instanceType", "db.m6g.large"),
                    ("regionCode", "us-west-2")
                ],
                dimension_code: "SKU-RDS.term.hourly"
            },
            wrong_region_alt,
            at
        ),
        Err(RdsPriceError::RegionMismatch)
    );
    assert_eq!(
        RdsRates::from_price_index(
            &index,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &[("regionCode", "us-east-1")],
                dimension_code: "SKU-RDS.term.hourly"
            },
            alt(),
            at
        ),
        Err(RdsPriceError::MissingInstanceType)
    );
    assert_eq!(
        RdsRates::from_price_index(
            &index,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &[("instanceType", ""), ("regionCode", "us-east-1")],
                dimension_code: "SKU-RDS.term.hourly"
            },
            alt(),
            at
        ),
        Err(RdsPriceError::MissingInstanceType)
    );
    assert_eq!(
        RdsRates::from_price_index(
            &index,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &region_dimensions,
                dimension_code: "unknown"
            },
            alt(),
            at
        ),
        Err(RdsPriceError::UnresolvedOffer)
    );
    assert_eq!(
        RdsRates::from_price_index(
            &index,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &[
                    ("instanceType", "db.m6g.large"),
                    ("instanceType", "db.m6g.large"),
                    ("regionCode", "us-east-1")
                ],
                dimension_code: "SKU-RDS.term.hourly"
            },
            alt(),
            at
        ),
        Err(RdsPriceError::UnresolvedOffer)
    );
    let wrong_family = test_price_index("us-east-1", "0.096", "Database Storage", "db.m6g.large");
    assert_eq!(
        RdsRates::from_price_index(
            &wrong_family,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &region_dimensions,
                dimension_code: "SKU-RDS.term.hourly"
            },
            alt(),
            at
        ),
        Err(RdsPriceError::WrongProductFamily)
    );
    let future = crate::prices::p02::PriceInstant::parse("2026-02-28T23:59:59Z").expect("instant");
    assert_eq!(
        RdsRates::from_price_index(
            &index,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &region_dimensions,
                dimension_code: "SKU-RDS.term.hourly"
            },
            alt(),
            future
        ),
        Err(RdsPriceError::PriceIndexFromFuture)
    );
    let recovered = RdsRates::from_price_index(
        &index,
        &resource,
        RdsOfferQuery {
            sku: "SKU-RDS",
            dimensions: &region_dimensions,
            dimension_code: "SKU-RDS.term.hourly",
        },
        alt(),
        at,
    )
    .expect("valid evidence recovers");
    assert_eq!(recovered.rate_per_unit, Some(69_120_000));
}

#[test]
fn authoritative_low_cpu_class_must_match_the_observed_resource_class() {
    let resource = rds_resource("AWS::RDS::DBInstance", "db-1").expect("resource");
    let rates = production_rates_for_test(&resource);
    let mut evidence = low_cpu_ev(5, 20, 1, 45);
    evidence.instance_class_digest = None;
    assert_eq!(
        classify_for_resource(
            CheckId::LowCpuMemoryHeadroom,
            evidence,
            RdsPolicy::default_policy(),
            rates.clone(),
            &resource,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );

    evidence.instance_class_digest = Some(*blake3::hash(b"db.m6g.xlarge").as_bytes());
    assert_eq!(
        classify_for_resource(
            CheckId::LowCpuMemoryHeadroom,
            evidence,
            RdsPolicy::default_policy(),
            rates.clone(),
            &resource,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );

    evidence.instance_class_digest = Some(*blake3::hash(b"db.m6g.large").as_bytes());
    assert!(matches!(
        classify_for_resource(
            CheckId::LowCpuMemoryHeadroom,
            evidence,
            RdsPolicy::default_policy(),
            rates,
            &resource,
        ),
        Classification::Priced { .. }
    ));
}

#[test]
fn production_rate_rejects_same_class_and_larger_alternative_offers() {
    let resource = rds_resource("AWS::RDS::DBInstance", "db-1").expect("resource");
    let index = test_price_index("us-east-1", "0.096", "Database Instance", "db.m6g.large");
    let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z").expect("instant");
    let current = RdsOfferQuery {
        sku: "SKU-RDS",
        dimensions: &[
            ("instanceType", "db.m6g.large"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS.term.hourly",
    };
    let same_class = RdsOfferQuery {
        sku: "SKU-RDS-ALT-SAME",
        dimensions: &[
            ("instanceType", "db.m6g.large"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS-ALT-SAME.term.hourly",
    };
    let larger_class = RdsOfferQuery {
        sku: "SKU-RDS-ALT-LARGER",
        dimensions: &[
            ("instanceType", "db.m6g.xlarge"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS-ALT-LARGER.term.hourly",
    };
    let incompatible_class = RdsOfferQuery {
        sku: "SKU-RDS-ALT",
        dimensions: &[("regionCode", "us-east-1")],
        dimension_code: "SKU-RDS-ALT.term.hourly",
    };
    for alternative in [same_class, larger_class, incompatible_class] {
        assert_eq!(
            RdsRates::from_price_index(&index, &resource, current, alternative, at),
            Err(RdsPriceError::MissingAlternativeOffer)
        );
    }
    let distinct_smaller = RdsOfferQuery {
        sku: "SKU-RDS-ALT",
        dimensions: &[
            ("instanceType", "db.m6g.medium"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS-ALT.term.hourly",
    };
    let rates = RdsRates::from_price_index(&index, &resource, current, distinct_smaller, at)
        .expect("distinct smaller alternative recovers");
    assert_eq!(rates.rate_per_unit, Some(69_120_000));
    assert_eq!(
        rates
            .authority()
            .and_then(|authority| authority.alternative_monthly_usd_micros()),
        Some(36_000_000)
    );
}

fn assess_against(request: &RdsRequest, authoritative: &[RdsInput]) -> RdsAssessment {
    let findings = authoritative
        .iter()
        .map(|input| {
            consumer_tests::consumer::rds_finding_for_input(input)
                .expect("valid authoritative finding")
        })
        .collect::<Vec<_>>();
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view =
        consumer_tests::consumer::view_for(&finding_refs, &keys).expect("valid authoritative view");
    assess_rds(&view, request)
}

fn assess_authoritative(request: &RdsRequest) -> RdsAssessment {
    assess_against(request, &request.inputs)
}

#[test]
fn production_pricing_rejects_wrong_resource_kind() {
    let resource = rds_resource("AWS::RDS::DBCluster", "cluster-1").expect("resource");
    let index = test_price_index("us-east-1", "0.096", "Database Instance", "db.m6g.large");
    let alt = RdsOfferQuery {
        sku: "SKU-RDS-ALT",
        dimensions: &[
            ("instanceType", "db.m6g.medium"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS-ALT.term.hourly",
    };
    let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z").expect("instant");
    assert_eq!(
        RdsRates::from_price_index(
            &index,
            &resource,
            RdsOfferQuery {
                sku: "SKU-RDS",
                dimensions: &[
                    ("instanceType", "db.m6g.large"),
                    ("regionCode", "us-east-1")
                ],
                dimension_code: "SKU-RDS.term.hourly"
            },
            alt,
            at,
        ),
        Err(RdsPriceError::WrongResourceKind),
    );
}

#[test]
fn production_price_authority_drives_each_finding_and_rejects_scope_transfer() {
    let subject = "db-1";
    let zero = zero_connection_input(subject, 1);
    let low = low_cpu_input(subject, 1);
    let authoritative = [zero.clone(), low.clone()];
    let resource = zero.binding.resource.clone();
    let index = test_price_index("us-east-1", "0.096", "Database Instance", "db.m6g.large");
    let at = crate::prices::p02::PriceInstant::parse("2026-03-01T00:00:00Z").expect("instant");
    let rates = RdsRates::from_price_index(
        &index,
        &resource,
        RdsOfferQuery {
            sku: "SKU-RDS",
            dimensions: &[
                ("instanceType", "db.m6g.large"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS.term.hourly",
        },
        RdsOfferQuery {
            sku: "SKU-RDS-ALT",
            dimensions: &[
                ("instanceType", "db.m6g.medium"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS-ALT.term.hourly",
        },
        at,
    )
    .expect("bound current offer");
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            authoritative[0].evidence,
            RdsPolicy::default_policy(),
            rates.clone(),
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidBinding),
        "a resource-bound production rate cannot be used without the resource binding",
    );
    let assessment = assess_against(&request(vec![zero, low], rates.clone()), &authoritative);
    assert_eq!(assessment.items()[0].check, CheckId::ZeroConnectionInstance);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::Priced {
            monthly_savings: 69_120_000
        }
    );
    assert_eq!(assessment.items()[1].check, CheckId::LowCpuMemoryHeadroom);
    assert_eq!(
        assessment.items()[1].classification,
        Classification::Priced {
            monthly_savings: 33_120_000
        }
    );
    assert_eq!(assessment.priced_total_monthly_savings(), 69_120_000);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.publication()[0].check,
        CheckId::ZeroConnectionInstance
    );

    let other_resource = rds_resource("AWS::RDS::DBInstance", "db-2").expect("other resource");
    let alt = RdsOfferQuery {
        sku: "SKU-RDS-ALT",
        dimensions: &[
            ("instanceType", "db.m6g.medium"),
            ("regionCode", "us-east-1"),
        ],
        dimension_code: "SKU-RDS-ALT.term.hourly",
    };
    let transferred = RdsRates::from_price_index(
        &index,
        &other_resource,
        RdsOfferQuery {
            sku: "SKU-RDS",
            dimensions: &[
                ("instanceType", "db.m6g.large"),
                ("regionCode", "us-east-1"),
            ],
            dimension_code: "SKU-RDS.term.hourly",
        },
        alt,
        at,
    )
    .expect("offer is valid, but bound to other db");
    let rejected = assess_against(
        &request(vec![authoritative[0].clone()], transferred),
        &authoritative[..1],
    );
    assert_eq!(
        rejected.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    let recovered = assess_against(
        &request(vec![authoritative[0].clone()], rates),
        &authoritative[..1],
    );
    assert_eq!(recovered.items().len(), 1);
    assert_eq!(
        recovered.items()[0].classification,
        Classification::Priced {
            monthly_savings: 69_120_000
        }
    );
    assert_eq!(recovered.priced_total_monthly_savings(), 69_120_000);
}

#[test]
fn positive_volume_and_cluster_isolate_their_ids() {
    let policy = RdsPolicy {
        zero_connection_threshold: 1,
        low_cpu_threshold: 1,
        ..RdsPolicy::default_policy()
    };
    let rates = RdsRates::resolved_with_alternative(2, 1);
    let vol = zero_connection_ev(0, 1, 45);
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            vol,
            policy,
            RdsRates::resolved(1)
        ),
        Classification::Priced { monthly_savings: 1 }
    );
    assert_eq!(
        classify(CheckId::LowCpuMemoryHeadroom, vol, policy, rates.clone()),
        Classification::NotEligible
    );
    let cl = low_cpu_ev(5, 20, 1, 45);
    assert_eq!(
        classify(CheckId::LowCpuMemoryHeadroom, cl, policy, rates.clone()),
        Classification::Priced { monthly_savings: 1 }
    );
    assert_eq!(
        classify(CheckId::ZeroConnectionInstance, cl, policy, rates.clone()),
        Classification::NotEligible
    );
    assert_eq!(
        CheckId::ZeroConnectionInstance.as_str(),
        "rds.zero_connection_instance"
    );
    assert_eq!(
        CheckId::LowCpuMemoryHeadroom.as_str(),
        "rds.low_cpu_memory_headroom"
    );
    assert_eq!(
        CheckId::ZeroConnectionInstance.source_unit(),
        ("rds:DescribeDBInstances+CloudWatch", "db instance-month")
    );
    assert_eq!(
        CheckId::LowCpuMemoryHeadroom.source_unit(),
        ("rds:DescribeDBInstances+CloudWatch", "db instance-month")
    );
}

#[test]
fn low_cpu_cpu_p95_boundary_is_eligible() {
    let result = classify(
        CheckId::LowCpuMemoryHeadroom,
        low_cpu_ev(10, 20, 1, 45),
        RdsPolicy::default_policy(),
        RdsRates::resolved_with_alternative(101, 1),
    );
    assert_eq!(
        result,
        Classification::Priced {
            monthly_savings: 100
        }
    );
}

#[test]
fn threshold_exact_and_either_side() {
    let policy = RdsPolicy {
        zero_connection_threshold: 10,
        low_cpu_threshold: 24,
        ..RdsPolicy::default_policy()
    };
    for (check, evidence, rate, threshold) in [
        (
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            10,
            10,
        ),
        (
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            9,
            10,
        ),
        (
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            11,
            10,
        ),
        (
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(5, 20, 1, 45),
            24,
            24,
        ),
        (
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(3, 20, 1, 45),
            23,
            24,
        ),
        (
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(5, 20, 1, 45),
            25,
            24,
        ),
    ] {
        let expected = if rate >= threshold {
            Classification::Priced {
                monthly_savings: rate,
            }
        } else {
            Classification::BelowThreshold { monthly_cost: rate }
        };
        assert_eq!(
            classify(
                check,
                evidence,
                policy,
                match check {
                    CheckId::ZeroConnectionInstance => RdsRates::resolved(rate),
                    CheckId::LowCpuMemoryHeadroom => {
                        RdsRates::resolved_with_alternative(rate + 1, 1)
                    }
                }
            ),
            expected
        );
    }
    assert_eq!(
        threshold_classification(10, 10),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        threshold_classification(9, 10),
        Classification::BelowThreshold { monthly_cost: 9 }
    );
    assert_eq!(
        threshold_classification(-1, 10),
        Classification::BelowThreshold { monthly_cost: -1 }
    );
}

#[test]
fn overlapping_signals_preserve_diagnostics_but_price_one_instance_month() {
    let inputs = vec![
        zero_connection_input("db-overlap", 1),
        low_cpu_input("db-overlap", 1),
    ];
    let authoritative = inputs.clone();
    let assessment = assess_against(
        &request(inputs, RdsRates::resolved_with_alternative(2, 1)),
        &authoritative,
    );

    assert_eq!(assessment.items().len(), 2);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::Priced { monthly_savings: 2 }
    );
    assert_eq!(
        assessment.items()[1].classification,
        Classification::Priced { monthly_savings: 1 }
    );
    assert_eq!(assessment.priced_total_monthly_savings(), 2);
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(
        assessment.publication()[0].check,
        CheckId::ZeroConnectionInstance
    );
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let inputs = vec![
        zero_connection_input("db-1", 1),
        zero_connection_input("db-1", 1),
        low_cpu_input("db-1", 1),
        low_cpu_input("db-1", 1),
        zero_connection_input("db-2", 1),
    ];
    let authoritative = vec![
        zero_connection_input("db-1", 1),
        low_cpu_input("db-1", 1),
        zero_connection_input("db-2", 1),
    ];
    let assessment = assess_against(
        &request(inputs, RdsRates::resolved_with_alternative(2, 1)),
        &authoritative,
    );
    let results = assessment.items();
    let db1 = rds_resource("AWS::RDS::DBInstance", "db-1").expect("db-1 resource");
    let db2 = rds_resource("AWS::RDS::DBInstance", "db-2").expect("db-2 resource");
    let expected = [
        (db1.clone(), CheckId::ZeroConnectionInstance, 2, true),
        (db1, CheckId::LowCpuMemoryHeadroom, 1, false),
        (db2, CheckId::ZeroConnectionInstance, 2, true),
    ];
    assert_eq!(results.len(), expected.len());
    assert_eq!(assessment.publication().len(), 2);
    assert_eq!(assessment.priced_total_monthly_savings(), 4);
    for (resource, check, savings, should_publish) in expected {
        let matches: Vec<_> = results
            .iter()
            .filter(|result| result.binding.resource == resource && result.check == check)
            .collect();
        assert_eq!(
            matches.len(),
            1,
            "exactly one result for {resource:?}/{check:?}"
        );
        assert_eq!(
            matches[0].classification,
            Classification::Priced {
                monthly_savings: savings
            }
        );
        let published: Vec<_> = assessment
            .publication()
            .iter()
            .filter(|result| result.binding.resource == resource && result.check == check)
            .collect();
        assert_eq!(published.len(), usize::from(should_publish));
        if should_publish {
            assert_eq!(
                published[0].classification,
                Classification::Priced {
                    monthly_savings: savings
                }
            );
        }
    }
}

#[test]
fn missing_rate_is_not_assessed_with_no_savings() {
    let rates = RdsRates::unresolved();
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            RdsPolicy::default_policy(),
            rates.clone()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(5, 20, 1, 45),
            RdsPolicy::default_policy(),
            rates.clone()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn short_observation_window_is_unknown_not_a_negative_signal() {
    let policy = RdsPolicy::default_policy();
    let rates = RdsRates::resolved_with_alternative(2, 1);
    let short = RdsEvidence {
        lookback_days: 29,
        ..zero_connection_ev(0, 1, 45)
    };
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            short,
            policy,
            rates.clone()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let next_short = RdsEvidence {
        lookback_days: 29,
        ..low_cpu_ev(5, 20, 1, 45)
    };
    assert_eq!(
        classify(CheckId::LowCpuMemoryHeadroom, next_short, policy, rates.clone()),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn missing_observation_is_not_assessed() {
    for age_days in [29, 45] {
        assert_eq!(
            classify(
                CheckId::LowCpuMemoryHeadroom,
                unobserved_low_cpu_ev(1, age_days),
                RdsPolicy::default_policy(),
                RdsRates::resolved_with_alternative(2, 1)
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            classify(
                CheckId::ZeroConnectionInstance,
                unobserved_zero_connection_ev(1, 45),
                RdsPolicy::default_policy(),
                RdsRates::resolved(1)
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 29),
            RdsPolicy::default_policy(),
            RdsRates::unresolved()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(-1, 40, 1, 29),
            RdsPolicy::default_policy(),
            RdsRates::resolved_with_alternative(2, 1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
}

#[test]
fn non_instance_resources_cannot_receive_rds_recommendations() {
    let mut input = zero_connection_input("db-1", 1);
    input.binding.resource.kind =
        inventory_core::inventory::Kind::parse("AWS::RDS::DBCluster").expect("cluster kind");
    let assessment = assess_authoritative(&request(vec![input], RdsRates::resolved(1)));
    assert_eq!(assessment.items().len(), 1);
    assert_eq!(
        assessment.items()[0].classification,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding)
    );
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

#[test]
fn active_counterexamples_are_not_eligible() {
    assert_eq!(
        classify(
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(24, 40, 1, 45),
            RdsPolicy::default_policy(),
            RdsRates::resolved_with_alternative(2, 1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(3, 1, 45),
            RdsPolicy::default_policy(),
            RdsRates::resolved(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::LowCpuMemoryHeadroom,
            zero_connection_ev(0, 1, 45),
            RdsPolicy::default_policy(),
            RdsRates::resolved_with_alternative(2, 1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            low_cpu_ev(5, 20, 1, 45),
            RdsPolicy::default_policy(),
            RdsRates::resolved_with_alternative(2, 1)
        ),
        Classification::NotEligible
    );
}

#[test]
fn retention_blocks_guidance_including_adjacent_and_invalid() {
    let policy = RdsPolicy {
        zero_connection_threshold: 1,
        low_cpu_threshold: 1,
        ..RdsPolicy::default_policy()
    };
    let rates = RdsRates::resolved(1);
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 29),
            policy,
            rates.clone()
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 30),
            policy,
            rates.clone()
        ),
        Classification::Priced { monthly_savings: 1 }
    );
    assert_eq!(
        classify(
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(5, 20, 1, 29),
            policy,
            RdsRates::resolved_with_alternative(2, 1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, -1),
            policy,
            rates.clone()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    );
    let bad_policy = RdsPolicy {
        retention_days: -1,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 30),
            bad_policy,
            rates.clone()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    let zero_policy = RdsPolicy {
        retention_days: 0,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 0),
            zero_policy,
            rates.clone()
        ),
        Classification::Priced { monthly_savings: 1 }
    );
    let invalid_lookback = RdsPolicy {
        lookback_days: 0,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            invalid_lookback,
            rates.clone()
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    assert_eq!(
        classify(
            CheckId::LowCpuMemoryHeadroom,
            low_cpu_ev(5, 20, 1, 45),
            invalid_lookback,
            RdsRates::resolved_with_alternative(2, 1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}

#[test]
fn non_unit_quantities_are_invalid() {
    let policy = RdsPolicy::default_policy();
    for quantity in [0, -1, 2] {
        assert_eq!(
            classify(
                CheckId::ZeroConnectionInstance,
                zero_connection_ev(0, quantity, 45),
                policy,
                RdsRates::resolved(1)
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            RdsPolicy {
                zero_connection_threshold: 5,
                ..policy
            },
            RdsRates::resolved(5)
        ),
        Classification::Priced { monthly_savings: 5 }
    );
    let negative_rate = RdsRates::resolved(-2);
    assert_eq!(
        classify(
            CheckId::ZeroConnectionInstance,
            zero_connection_ev(0, 1, 45),
            policy,
            negative_rate
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn consumer_publishes_only_priced_and_never_republishes_after_rejection() {
    let valid = assess_authoritative(&request(
        vec![zero_connection_input("db-1", 1), low_cpu_input("db-2", 1)],
        RdsRates::resolved_with_alternative(2, 1),
    ));
    assert_eq!(valid.items().len(), 2);
    assert_eq!(valid.publication().len(), 2);
    assert_eq!(valid.priced_total_monthly_savings(), 3);
    assert!(
        valid
            .publication()
            .iter()
            .all(|r| matches!(r.classification, Classification::Priced { .. }))
    );

    let rejected = assess_authoritative(&request(
        vec![zero_connection_input("db-1", 1), low_cpu_input("db-2", 1)],
        RdsRates::unresolved(),
    ));
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert!(rejected.publication().is_empty());
    assert!(
        rejected.items().iter().all(
            |r| r.classification == Classification::NotAssessed(NotAssessedReason::MissingRate)
        )
    );

    let mut unavailable = zero_connection_input("db-2", 1);
    unavailable.evidence.connections_observed = false;
    let mixed_request = RdsRequest {
        inputs: vec![
            zero_connection_input("db-1", 1),
            unavailable,
            low_cpu_input("db-2", 1),
        ],
        rates: RdsRates::resolved_with_alternative(1, 0),
        policy: RdsPolicy {
            zero_connection_threshold: 1,
            low_cpu_threshold: 10,
            ..RdsPolicy::default_policy()
        },
    };
    let findings = mixed_request
        .inputs
        .iter()
        .map(|input| consumer_tests::consumer::rds_finding_for_input(input).expect("finding"))
        .collect::<Vec<_>>();
    let keys = mixed_request
        .inputs
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = consumer_tests::consumer::view_for(&finding_refs, &keys).expect("view");
    let mixed = assess_rds(&view, &mixed_request);
    assert_eq!(mixed.items().len(), 3);
    assert!(mixed.items().iter().any(|result| {
        result.binding.resource.id.as_str() == "db-2"
            && result.check == CheckId::ZeroConnectionInstance
            && result.classification
                == Classification::NotAssessed(NotAssessedReason::MissingObservation)
    }));
    assert!(mixed.items().iter().any(|result| {
        result.binding.resource.id.as_str() == "db-2"
            && result.check == CheckId::LowCpuMemoryHeadroom
            && result.classification == Classification::BelowThreshold { monthly_cost: 1 }
    }));
    assert_eq!(mixed.publication().len(), 1);
    assert_eq!(mixed.publication()[0].binding.resource.id.as_str(), "db-1");
    assert_eq!(mixed.priced_total_monthly_savings(), 1);
}

#[test]
fn overflow_rejects_priced_publication_without_losing_observations() {
    let priced = |subject: &str, monthly_savings| {
        let input = zero_connection_input(subject, 1);
        RdsResult {
            binding: input.binding,
            check: input.check,
            evidence: input.evidence,
            classification: Classification::Priced { monthly_savings },
        }
    };
    let rejected = assessment_from_items(vec![priced("first", i128::MAX), priced("second", 1)]);
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert_eq!(rejected.items().len(), 2);
    assert!(rejected.items().iter().all(|item| item.classification
        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)));
    let valid = assessment_from_items(vec![priced("first", i128::MAX - 1), priced("second", 1)]);
    assert_eq!(valid.priced_total_monthly_savings(), i128::MAX);
    assert_eq!(valid.publication().len(), 2);
}
