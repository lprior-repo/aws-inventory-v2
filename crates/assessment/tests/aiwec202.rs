//! External-consumer coverage for the public wec202 assessment boundary.
//!
//! Fixtures represent deployed `AWS::EC2::Instance` evidence: provisioned
//! memory and accelerator count come from EC2, peaks are metered CloudWatch
//! observations (GiB and percent). Public-price cases resolve current and
//! target costs from dated, scoped USD EC2 quotes; pure policy cases accept
//! already-resolved cents only to cover classifier behavior.

use inventory_assessment::prices::{
    p01::{Currency, DecimalScaled, Unit, UsageQuantity},
    p02::{PriceIndex, PriceInstant, ingest_offer_file},
    p04::{EC2_FAMILY, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy},
};
use inventory_assessment::waste::wec202::{
    CheckId, Classification, Exclusion, Finding, InstanceEvidence, InstanceKind, NotAssessedReason,
    ObservationEvidence, Wec202Config, classify, classify_with_ec2_prices,
    encode_savings_csv_for_findings,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

const HEADER: &str = "subject_id,check_id,priced,amount_cents,unpriced_reason\n";

#[derive(Clone, Copy)]
struct DeployedEc2 {
    subject_id: i128,
    check: CheckId,
    id: &'static str,
    other_check: CheckId,
    evidence: InstanceEvidence,
    expected_savings: i128,
}

fn deployed_fixtures() -> [DeployedEc2; 2] {
    let observation = ObservationEvidence {
        lookback_days: Some(30),
        required_min_days: 14,
    };
    [
        DeployedEc2 {
            subject_id: 101,
            check: CheckId::OversizedMemory,
            id: "wec202.oversized_memory",
            other_check: CheckId::UnderusedAccelerator,
            evidence: InstanceEvidence {
                kind: InstanceKind::MemoryOptimized,
                provisioned_memory_gib: 256,
                observed_peak_memory_gib: Some(32),
                accelerator_count: 0,
                observed_peak_accelerator_pct: None,
                observation,
                monthly_cost_cents: Some(50_000),
                target_monthly_cost_cents: Some(25_000),
                exclusion: None,
            },
            expected_savings: 25_000,
        },
        DeployedEc2 {
            subject_id: 202,
            check: CheckId::UnderusedAccelerator,
            id: "wec202.underused_accelerator",
            other_check: CheckId::OversizedMemory,
            evidence: InstanceEvidence {
                kind: InstanceKind::AcceleratedComputing,
                provisioned_memory_gib: 96,
                observed_peak_memory_gib: None,
                accelerator_count: 4,
                observed_peak_accelerator_pct: Some(5),
                observation,
                monthly_cost_cents: Some(60_000),
                target_monthly_cost_cents: Some(40_000),
                exclusion: None,
            },
            expected_savings: 20_000,
        },
    ]
}

fn assess(subject_id: i128, check: CheckId, evidence: InstanceEvidence) -> Finding {
    Finding::new(
        subject_id,
        check,
        classify(check, evidence, Wec202Config::default()),
    )
}

fn publish(findings: &[Finding]) -> Result<String, String> {
    encode_savings_csv_for_findings(findings).map_err(|error| format!("{error:?}"))
}

fn accepted_csv(fixture: &DeployedEc2) -> String {
    format!(
        "{HEADER}{},{},true,{},\n",
        fixture.subject_id, fixture.id, fixture.expected_savings
    )
}

fn without_required_signal(check: CheckId, mut evidence: InstanceEvidence) -> InstanceEvidence {
    match check {
        CheckId::OversizedMemory => evidence.observed_peak_memory_gib = None,
        CheckId::UnderusedAccelerator => evidence.observed_peak_accelerator_pct = None,
    }
    evidence
}

fn active_counterexample(check: CheckId, mut evidence: InstanceEvidence) -> InstanceEvidence {
    match check {
        CheckId::OversizedMemory => {
            evidence.observed_peak_memory_gib = Some(evidence.provisioned_memory_gib);
        }
        CheckId::UnderusedAccelerator => evidence.observed_peak_accelerator_pct = Some(11),
    }
    evidence
}

#[test]
fn public_valid_adverse_counterexample_and_recovery_for_each_id() -> Result<(), String> {
    for fixture in deployed_fixtures() {
        let accepted = assess(fixture.subject_id, fixture.check, fixture.evidence);
        assert_eq!(
            accepted.classification,
            Classification::Priced {
                monthly_savings: fixture.expected_savings,
            }
        );
        let sibling = Finding::new(
            fixture.subject_id,
            fixture.other_check,
            classify(
                fixture.other_check,
                fixture.evidence,
                Wec202Config::default(),
            ),
        );
        assert_eq!(sibling.classification, Classification::NotEligible);
        assert_eq!(
            publish(&[sibling])?,
            format!(
                "{HEADER}{},{},false,,not-eligible\n",
                fixture.subject_id,
                fixture.other_check.as_str()
            )
        );
        assert_eq!(
            publish(&[accepted, sibling])?,
            format!(
                "{HEADER}{},{},true,{},\n{},{},false,,not-eligible\n",
                fixture.subject_id,
                fixture.id,
                fixture.expected_savings,
                fixture.subject_id,
                fixture.other_check.as_str()
            )
        );
        let accepted_output = publish(&[accepted])?;
        assert_eq!(accepted_output, accepted_csv(&fixture));
        assert_eq!(accepted_output.lines().count(), 2);

        let adverse_cases = [
            (
                without_required_signal(fixture.check, fixture.evidence),
                NotAssessedReason::MissingObservation,
                "missing-observation",
            ),
            (
                InstanceEvidence {
                    observation: ObservationEvidence {
                        lookback_days: None,
                        ..fixture.evidence.observation
                    },
                    ..fixture.evidence
                },
                NotAssessedReason::MissingObservation,
                "missing-observation",
            ),
            (
                InstanceEvidence {
                    monthly_cost_cents: None,
                    ..fixture.evidence
                },
                NotAssessedReason::MissingSourceCost,
                "missing-source-cost",
            ),
            (
                InstanceEvidence {
                    target_monthly_cost_cents: None,
                    ..fixture.evidence
                },
                NotAssessedReason::MissingTargetCost,
                "missing-target-cost",
            ),
        ];
        for (evidence, reason, reason_text) in adverse_cases {
            let rejected = assess(fixture.subject_id, fixture.check, evidence);
            assert_eq!(rejected.classification, Classification::NotAssessed(reason));
            let rejected_output = publish(&[rejected])?;
            assert_eq!(
                rejected_output,
                format!(
                    "{HEADER}{},{},false,,{reason_text}\n",
                    fixture.subject_id, fixture.id
                )
            );
            assert!(!rejected_output.contains(",true,"));
        }

        let counterexample = assess(
            fixture.subject_id,
            fixture.check,
            active_counterexample(fixture.check, fixture.evidence),
        );
        assert_eq!(
            counterexample.classification,
            Classification::BelowThreshold {
                delta: fixture.expected_savings,
            }
        );
        let counterexample_output = publish(&[counterexample])?;
        assert_eq!(
            counterexample_output,
            format!(
                "{HEADER}{},{},false,,below-threshold\n",
                fixture.subject_id, fixture.id
            )
        );

        let recovered = assess(fixture.subject_id, fixture.check, fixture.evidence);
        assert_eq!(recovered, accepted);
        assert_eq!(publish(&[recovered])?, accepted_output);
    }
    Ok(())
}

#[test]
fn public_zero_day_requested_window_cannot_publish_savings() -> Result<(), String> {
    for fixture in deployed_fixtures() {
        let evidence = InstanceEvidence {
            observation: ObservationEvidence {
                lookback_days: Some(0),
                required_min_days: 0,
            },
            ..fixture.evidence
        };
        let finding = assess(fixture.subject_id, fixture.check, evidence);
        assert_eq!(
            finding.classification,
            Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
        );
        assert_eq!(
            publish(&[finding])?,
            format!(
                "{HEADER}{},{},false,,short-observation-window\n",
                fixture.subject_id, fixture.id
            )
        );
    }
    Ok(())
}

#[test]
fn public_zero_day_requested_window_recovers_at_fourteen_days() -> Result<(), String> {
    for fixture in deployed_fixtures() {
        let evidence = InstanceEvidence {
            observation: ObservationEvidence {
                lookback_days: Some(14),
                required_min_days: 0,
            },
            ..fixture.evidence
        };
        let finding = assess(fixture.subject_id, fixture.check, evidence);
        assert_eq!(
            finding.classification,
            Classification::Priced {
                monthly_savings: fixture.expected_savings,
            }
        );
        assert_eq!(publish(&[finding])?, accepted_csv(&fixture));
    }
    Ok(())
}

#[test]
fn public_threshold_exact_and_one_below_for_each_id() -> Result<(), String> {
    for fixture in deployed_fixtures() {
        let (exact_source, below_source, target) = match fixture.check {
            CheckId::OversizedMemory => (11_000, 10_999, 10_000),
            CheckId::UnderusedAccelerator => (41_000, 40_999, 40_000),
        };
        let cases = [
            (
                exact_source,
                Classification::Priced {
                    monthly_savings: 1_000,
                },
                "true",
                "1000",
                "",
            ),
            (
                below_source,
                Classification::BelowThreshold { delta: 999 },
                "false",
                "",
                "below-threshold",
            ),
        ];
        for (source, expected, priced, amount, reason) in cases {
            let finding = assess(
                fixture.subject_id,
                fixture.check,
                InstanceEvidence {
                    monthly_cost_cents: Some(source),
                    target_monthly_cost_cents: Some(target),
                    ..fixture.evidence
                },
            );
            assert_eq!(finding.classification, expected);
            assert_eq!(
                publish(&[finding])?,
                format!(
                    "{HEADER}{},{},{priced},{amount},{reason}\n",
                    fixture.subject_id, fixture.id
                )
            );
        }
    }
    Ok(())
}

fn offer_document(include_memory_target: bool, memory_rate: &'static str) -> serde_json::Value {
    use serde_json::json;

    let products = [
        ("mem.large", "MEM-SOURCE", memory_rate),
        ("mem.small", "MEM-TARGET", "0.0500000000"),
        ("acc.large", "ACC-SOURCE", "0.2000000000"),
        ("acc.small", "ACC-TARGET", "0.1000000000"),
    ];
    let mut product_map = serde_json::Map::new();
    let mut term_map = serde_json::Map::new();
    for (instance_type, sku, amount) in products {
        if !include_memory_target && sku == "MEM-TARGET" {
            continue;
        }
        let term_key = format!("{sku}.ONDEMAND");
        let dimension = format!("{term_key}.hourly");
        product_map.insert(
            sku.to_owned(),
            json!({
                "sku": sku, "productFamily": EC2_FAMILY,
                "attributes": {
                    "instanceType": instance_type, "operatingSystem": "Linux",
                    "platform": "NA", "regionCode": "us-east-1",
                    "tenancy": "Shared", "licenseModel": "No License required",
                    "servicecode": "AmazonEC2"
                }
            }),
        );
        term_map.insert(
            sku.to_owned(),
            json!({(term_key): {
                "sku": sku, "offerTermCode": "ONDEMAND",
                "effectiveDate": "2026-01-01T00:00:00Z", "termAttributes": {},
                "priceDimensions": {(dimension): {
                    "rateCode": dimension, "description": "monthly assessment EC2 rate",
                    "unit": "Hrs", "beginRange": "0", "endRange": "Inf",
                    "appliesTo": [], "pricePerUnit": {"USD": amount}
                }}
            }}),
        );
    }
    json!({
        "formatVersion": "v1.0", "publicationDate": "2026-01-15T00:00:00Z",
        "products": product_map, "terms": {"OnDemand": term_map}
    })
}

fn price_index(include_memory_target: bool) -> Result<PriceIndex, String> {
    price_index_with_rate(include_memory_target, "0.1000000000")
}

fn price_index_with_rate(
    include_memory_target: bool,
    memory_rate: &'static str,
) -> Result<PriceIndex, String> {
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec(&offer_document(include_memory_target, memory_rate))
        .map_err(|error| error.to_string())?;
    ingest_offer_file(Partition::Aws, region, &bytes).map_err(|error| error.to_string())
}

fn ec2_query<'a>(instance_type: &'static str, region: &'a Region) -> Ec2Query<'a> {
    Ec2Query {
        partition: Partition::Aws,
        family: EC2_FAMILY,
        instance_type,
        platform: Platform::Linux,
        region,
        operating_system: OperatingSystem::Linux,
        tenancy: Tenancy::Shared,
        license_model: LicenseModel::NoLicenseRequired,
        hours: UsageQuantity::new(Unit::Hours, DecimalScaled::parse("1").unwrap()).unwrap(),
        currency: Currency::USD,
        at: PriceInstant::parse("2026-02-01T00:00:00Z").unwrap(),
    }
}

#[test]
fn public_price_index_quotes_each_deployed_check_and_publishes_only_exact_usd_cents()
-> Result<(), String> {
    let index = price_index(true)?;
    let inexact_index = price_index_with_rate(true, "0.1000000001")?;
    let same_day_future_bytes = serde_json::to_vec(&{
        let mut document = offer_document(true, "0.1000000000");
        document["publicationDate"] = serde_json::Value::String("2026-02-01T00:00:01Z".to_owned());
        document
    })
    .map_err(|error| error.to_string())?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let mut output = Vec::new();
    for fixture in deployed_fixtures() {
        let (source_type, target_type, expected) = match fixture.check {
            CheckId::OversizedMemory => ("mem.large", "mem.small", 3_650),
            CheckId::UnderusedAccelerator => ("acc.large", "acc.small", 7_300),
        };
        let finding = Finding::new(
            fixture.subject_id,
            fixture.check,
            classify_with_ec2_prices(
                fixture.check,
                InstanceEvidence {
                    monthly_cost_cents: None,
                    target_monthly_cost_cents: None,
                    ..fixture.evidence
                },
                &index,
                ec2_query(source_type, &region),
                ec2_query(target_type, &region),
                Wec202Config::default(),
            ),
        );
        assert_eq!(
            finding.classification,
            Classification::Priced {
                monthly_savings: expected
            }
        );
        output.push(finding);
    }
    assert_eq!(
        publish(&output)?,
        format!(
            "{HEADER}101,wec202.oversized_memory,true,3650,\n202,wec202.underused_accelerator,true,7300,\n"
        )
    );
    let supplied_costs = classify_with_ec2_prices(
        CheckId::OversizedMemory,
        deployed_fixtures()[0].evidence,
        &index,
        ec2_query("mem.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        supplied_costs,
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    assert!(!matches!(supplied_costs, Classification::Priced { .. }));
    let inexact_cents = classify_with_ec2_prices(
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..deployed_fixtures()[0].evidence
        },
        &inexact_index,
        ec2_query("mem.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        inexact_cents,
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    assert!(!matches!(inexact_cents, Classification::Priced { .. }));
    let same_day_future_index =
        ingest_offer_file(Partition::Aws, region.clone(), &same_day_future_bytes)
            .map_err(|error| error.to_string())?;
    let same_day_future = classify_with_ec2_prices(
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..deployed_fixtures()[0].evidence
        },
        &same_day_future_index,
        ec2_query("mem.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        same_day_future,
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    assert_eq!(
        publish(&[Finding::new(101, CheckId::OversizedMemory, same_day_future)])?,
        format!("{HEADER}101,wec202.oversized_memory,false,,invalid-price-quote\n")
    );
    let exact_publication_boundary = classify_with_ec2_prices(
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..deployed_fixtures()[0].evidence
        },
        &same_day_future_index,
        Ec2Query {
            at: PriceInstant::parse("2026-02-01T00:00:01Z").unwrap(),
            ..ec2_query("mem.large", &region)
        },
        Ec2Query {
            at: PriceInstant::parse("2026-02-01T00:00:01Z").unwrap(),
            ..ec2_query("mem.small", &region)
        },
        Wec202Config::default(),
    );
    assert_eq!(
        exact_publication_boundary,
        Classification::Priced {
            monthly_savings: 3_650
        }
    );
    Ok(())
}

#[test]
fn public_price_quote_missing_scope_and_recovery_never_claim_savings() -> Result<(), String> {
    let full_index = price_index(true)?;
    let missing_target_index = price_index(false)?;
    let future_index_bytes = serde_json::to_vec(&{
        let mut document = offer_document(true, "0.1000000000");
        document["publicationDate"] = serde_json::Value::String("2026-03-01T00:00:00Z".to_owned());
        document
    })
    .map_err(|error| error.to_string())?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let other_region = Region::parse("us-west-2").map_err(|error| error.to_string())?;
    let future_index = ingest_offer_file(Partition::Aws, region.clone(), &future_index_bytes)
        .map_err(|error| error.to_string())?;
    let fixture = deployed_fixtures()[0];
    let evidence = InstanceEvidence {
        monthly_cost_cents: None,
        target_monthly_cost_cents: None,
        ..fixture.evidence
    };
    let run = |index: &PriceIndex, source_region: &Region, target_type: &'static str| {
        classify_with_ec2_prices(
            fixture.check,
            evidence,
            index,
            ec2_query("mem.large", source_region),
            ec2_query(target_type, source_region),
            Wec202Config::default(),
        )
    };

    let missing = run(&missing_target_index, &region, "mem.small");
    assert_eq!(
        missing,
        Classification::NotAssessed(NotAssessedReason::MissingTargetCost)
    );
    assert!(!matches!(missing, Classification::Priced { .. }));
    let missing_source = classify_with_ec2_prices(
        fixture.check,
        evidence,
        &full_index,
        ec2_query("mem.absent", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        missing_source,
        Classification::NotAssessed(NotAssessedReason::MissingSourceCost)
    );
    assert!(!matches!(missing_source, Classification::Priced { .. }));
    let missing_source_finding = Finding::new(fixture.subject_id, fixture.check, missing_source);
    assert_eq!(
        publish(&[missing_source_finding])?,
        format!("{HEADER}101,wec202.oversized_memory,false,,missing-source-cost\n")
    );
    let missing_finding = Finding::new(fixture.subject_id, fixture.check, missing);
    assert_eq!(
        publish(&[missing_finding])?,
        format!("{HEADER}101,wec202.oversized_memory,false,,missing-target-cost\n")
    );

    let bad_scope = run(&full_index, &other_region, "mem.small");
    assert_eq!(
        bad_scope,
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    assert!(!matches!(bad_scope, Classification::Priced { .. }));

    let recovered = run(&full_index, &region, "mem.small");
    assert_eq!(
        recovered,
        Classification::Priced {
            monthly_savings: 3_650
        }
    );
    let accelerator = deployed_fixtures()[1];
    let accelerator_evidence = InstanceEvidence {
        monthly_cost_cents: None,
        target_monthly_cost_cents: None,
        ..accelerator.evidence
    };
    let accelerator_accepted = classify_with_ec2_prices(
        accelerator.check,
        accelerator_evidence,
        &full_index,
        ec2_query("acc.large", &region),
        ec2_query("acc.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        accelerator_accepted,
        Classification::Priced {
            monthly_savings: 7_300
        }
    );
    assert_eq!(
        publish(&[Finding::new(
            accelerator.subject_id,
            accelerator.check,
            accelerator_accepted,
        )])?,
        accepted_csv(&accelerator)
    );
    let accelerator_bad_scope = classify_with_ec2_prices(
        accelerator.check,
        accelerator_evidence,
        &full_index,
        ec2_query("acc.large", &other_region),
        ec2_query("acc.small", &other_region),
        Wec202Config::default(),
    );
    assert_eq!(
        accelerator_bad_scope,
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    assert_eq!(
        publish(&[Finding::new(
            accelerator.subject_id,
            accelerator.check,
            accelerator_bad_scope,
        )])?,
        format!("{HEADER}202,wec202.underused_accelerator,false,,invalid-price-quote\n")
    );
    let accelerator_recovered = classify_with_ec2_prices(
        accelerator.check,
        accelerator_evidence,
        &full_index,
        ec2_query("acc.large", &region),
        ec2_query("acc.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        accelerator_recovered,
        Classification::Priced {
            monthly_savings: 7_300
        }
    );
    assert_eq!(
        publish(&[Finding::new(
            accelerator.subject_id,
            accelerator.check,
            accelerator_recovered,
        )])?,
        accepted_csv(&accelerator)
    );
    let adverse_signal = classify_with_ec2_prices(
        fixture.check,
        InstanceEvidence {
            observed_peak_memory_gib: Some(200),
            ..evidence
        },
        &missing_target_index,
        ec2_query("mem.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(adverse_signal, Classification::BelowThreshold { delta: 0 });
    assert!(!matches!(adverse_signal, Classification::Priced { .. }));
    let bad_dimensions = classify_with_ec2_prices(
        fixture.check,
        evidence,
        &full_index,
        ec2_query("acc.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        bad_dimensions,
        Classification::NotAssessed(NotAssessedReason::MissingSourceCost)
    );
    let missing_window = classify_with_ec2_prices(
        fixture.check,
        InstanceEvidence {
            observation: ObservationEvidence {
                lookback_days: Some(3),
                required_min_days: 14,
            },
            ..evidence
        },
        &full_index,
        ec2_query("mem.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        missing_window,
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
    );
    assert!(!matches!(missing_window, Classification::Priced { .. }));

    let wrong_kind = classify_with_ec2_prices(
        CheckId::OversizedMemory,
        InstanceEvidence {
            kind: InstanceKind::ComputeOptimized,
            ..evidence
        },
        &full_index,
        ec2_query("mem.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(wrong_kind, Classification::NotEligible);
    let future_source_date = classify_with_ec2_prices(
        fixture.check,
        evidence,
        &future_index,
        ec2_query("mem.large", &region),
        ec2_query("mem.small", &region),
        Wec202Config::default(),
    );
    assert_eq!(
        future_source_date,
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    assert!(!matches!(future_source_date, Classification::Priced { .. }));
    let future_date_row = Finding::new(fixture.subject_id, fixture.check, future_source_date);
    assert_eq!(
        publish(&[future_date_row])?,
        format!("{HEADER}101,wec202.oversized_memory,false,,invalid-price-quote\n")
    );
    Ok(())
}

#[test]
fn public_duplicate_evidence_publishes_one_row_per_subject_and_id() -> Result<(), String> {
    for fixture in deployed_fixtures() {
        let finding = assess(fixture.subject_id, fixture.check, fixture.evidence);
        let output = publish(&[finding, finding, finding])?;
        assert_eq!(output, accepted_csv(&fixture));
        assert_eq!(output.lines().count(), 2);
    }
    Ok(())
}

#[test]
fn public_protection_and_retention_block_pricing_for_each_id() -> Result<(), String> {
    for fixture in deployed_fixtures() {
        for (exclusion, reason) in [
            (Exclusion::Protection, "excluded-protection"),
            (Exclusion::Retention, "excluded-retention"),
        ] {
            let finding = assess(
                fixture.subject_id,
                fixture.check,
                InstanceEvidence {
                    exclusion: Some(exclusion),
                    ..fixture.evidence
                },
            );
            assert_eq!(finding.classification, Classification::Excluded(exclusion));
            assert_eq!(
                publish(&[finding])?,
                format!(
                    "{HEADER}{},{},false,,{reason}\n",
                    fixture.subject_id, fixture.id
                )
            );
        }
    }
    Ok(())
}
