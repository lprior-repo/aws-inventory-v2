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

use inventory_assessment::prices::{
    p01::{Currency, DecimalScaled, Unit, UsageQuantity},
    p02::{PriceIndex, PriceInstant, ingest_offer_file},
    p04::{EC2_FAMILY, Ec2Query, LicenseModel, OperatingSystem, Platform, Tenancy},
};
use inventory_assessment::snapshot::s03::ResourceIdentity;
use inventory_assessment::waste::wec202::{
    CheckId, Classification, Ec2AssessmentContext, Ec2RemediationTarget, Exclusion, Finding,
    InstanceEvidence, InstanceKind, NotAssessedReason, ObservationEvidence, Wec202Config, classify,
    classify_with_ec2_prices, encode_savings_csv_for_findings, resource_identity_digest,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;

const HEADER: &str =
    "subject_id,check_id,priced,amount_cents,unpriced_reason,account_id,region,resource_kind\n";

macro_rules! ensure_eq {
    ($actual:expr, $expected:expr $(,)?) => {{
        let actual = $actual;
        let expected = $expected;
        if actual != expected {
            return Err(format!(
                "assertion failed: actual `{:?}` did not equal expected `{:?}`",
                actual, expected
            ));
        }
    }};
}

fn set_json_value(
    document: &mut serde_json::Value,
    path: &[&str],
    value: serde_json::Value,
) -> Result<(), String> {
    let mut current = document;
    for component in path {
        current = current
            .get_mut(*component)
            .ok_or_else(|| format!("missing JSON field {component}"))?;
    }
    *current = value;
    Ok(())
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)));
        }
    };
}

fn assert_public_price_binding_rejects_foreign_resource_id(foreign_id: &str) -> Result<(), String> {
    let index = price_index(true)?;
    let [memory_fixture, accelerator_fixture] = deployed_fixtures()?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;

    for (fixture, source_type, target_type, expected_savings) in [
        (memory_fixture, "mem.large", "mem.small", 3_650),
        (accelerator_fixture, "acc.large", "acc.small", 7_300),
    ] {
        let cost_evidence = InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..fixture.evidence
        };
        let valid_assessment = classify_with_ec2_prices(
            Ec2AssessmentContext {
                identity: fixture.identity,
                index: &index,
                source_query: ec2_query(source_type, &region)?,
                target_query: ec2_query(target_type, &region)?,
                remediation_target: remediation_target(fixture.check, target_type),
            },
            fixture.check,
            cost_evidence,
            Wec202Config::default(),
        );
        ensure_eq!(
            valid_assessment.classification(),
            Classification::Priced {
                monthly_savings: expected_savings
            }
        );
        let valid_finding = Finding::from_assessment(valid_assessment);
        ensure_eq!(
            publish(&[valid_finding])?,
            format!(
                "{HEADER}{},{},true,{expected_savings},,{},{},{}\n",
                fixture.identity.id(),
                fixture.check.as_str(),
                fixture.identity.account(),
                fixture.identity.region(),
                fixture.identity.kind(),
            )
        );

        let foreign_identity = ResourceIdentity::new(
            "123456789012",
            "us-east-1",
            "aws::ec2::instance",
            foreign_id,
        )
        .map_err(|error| error.to_string())?;
        let bound = classify_with_ec2_prices(
            Ec2AssessmentContext {
                identity: foreign_identity,
                index: &index,
                source_query: ec2_query(source_type, &region)?,
                target_query: ec2_query(target_type, &region)?,
                remediation_target: remediation_target(fixture.check, target_type),
            },
            fixture.check,
            cost_evidence,
            Wec202Config::default(),
        );
        ensure_eq!(
            bound.classification(),
            Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
        );
        ensure_eq!(
            publish(&[Finding::from_assessment(bound)])?,
            format!(
                "{HEADER}{},{},false,,invalid-price-quote,123456789012,us-east-1,aws::ec2::instance\n",
                foreign_id,
                fixture.check.as_str(),
            )
        );
    }
    Ok(())
}

#[test]
fn public_price_binding_rejects_foreign_resource_id_300() -> Result<(), String> {
    assert_public_price_binding_rejects_foreign_resource_id("300")
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xAEC2_2026),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_price_binding_rejects_foreign_resource_ids(
        foreign_id in 300_i128..=999_i128,
    ) {
        assert_public_price_binding_rejects_foreign_resource_id(&foreign_id.to_string())
            .map_err(TestCaseError::fail)?;
    }
}

#[derive(Clone)]
struct DeployedEc2 {
    identity: ResourceIdentity<'static>,
    subject_id: i128,
    check: CheckId,
    id: &'static str,
    other_check: CheckId,
    evidence: InstanceEvidence,
    expected_savings: i128,
}

fn deployed_fixtures() -> Result<[DeployedEc2; 2], String> {
    let observation = ObservationEvidence {
        lookback_days: Some(30),
        required_min_days: 14,
    };
    let memory_identity =
        ResourceIdentity::new("123456789012", "us-east-1", "aws::ec2::instance", "101")
            .map_err(|error| error.to_string())?;
    let accelerator_identity =
        ResourceIdentity::new("123456789012", "us-east-1", "aws::ec2::instance", "202")
            .map_err(|error| error.to_string())?;
    Ok([
        DeployedEc2 {
            identity: memory_identity,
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
                resource_identity_digest: Some(resource_identity_digest(&memory_identity)),
                instance_type_digest: Some(*blake3::hash(b"mem.large").as_bytes()),
                exclusion: None,
            },
            expected_savings: 25_000,
        },
        DeployedEc2 {
            identity: accelerator_identity,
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
                resource_identity_digest: Some(resource_identity_digest(&accelerator_identity)),
                instance_type_digest: Some(*blake3::hash(b"acc.large").as_bytes()),
                exclusion: None,
            },
            expected_savings: 20_000,
        },
    ])
}

fn memory_fixture() -> Result<DeployedEc2, String> {
    let [fixture, _] = deployed_fixtures()?;
    Ok(fixture)
}

fn accelerator_fixture() -> Result<DeployedEc2, String> {
    let [_, fixture] = deployed_fixtures()?;
    Ok(fixture)
}

fn assess(subject_id: i128, check: CheckId, evidence: InstanceEvidence) -> Finding<'static> {
    Finding::unbound(
        subject_id,
        check,
        classify(check, evidence, Wec202Config::default()),
    )
}

fn publish(findings: &[Finding<'_>]) -> Result<String, String> {
    encode_savings_csv_for_findings(findings).map_err(|error| format!("{error:?}"))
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
fn pure_classifier_adverse_counterexample_and_recovery_for_each_id() -> Result<(), String> {
    for fixture in deployed_fixtures()? {
        let accepted = assess(fixture.subject_id, fixture.check, fixture.evidence);
        ensure_eq!(
            accepted.classification(),
            Classification::Priced {
                monthly_savings: fixture.expected_savings,
            }
        );
        let sibling = Finding::unbound(
            fixture.subject_id,
            fixture.other_check,
            classify(
                fixture.other_check,
                fixture.evidence,
                Wec202Config::default(),
            ),
        );
        ensure_eq!(sibling.classification(), Classification::NotEligible);
        ensure_eq!(
            publish(&[sibling])?,
            format!(
                "{HEADER}{},{},false,,not-eligible,,,\n",
                fixture.subject_id,
                fixture.other_check.as_str()
            )
        );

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
        for (evidence, reason, _reason_text) in adverse_cases {
            let rejected = assess(fixture.subject_id, fixture.check, evidence);
            ensure_eq!(
                rejected.classification(),
                Classification::NotAssessed(reason)
            );
        }

        let counterexample = assess(
            fixture.subject_id,
            fixture.check,
            active_counterexample(fixture.check, fixture.evidence),
        );
        ensure_eq!(
            counterexample.classification(),
            Classification::BelowThreshold {
                delta: fixture.expected_savings,
            }
        );

        let recovered = assess(fixture.subject_id, fixture.check, fixture.evidence);
        ensure_eq!(recovered.classification(), accepted.classification());
    }
    Ok(())
}

#[test]
fn pure_classifier_zero_day_requested_window_is_rejected() -> Result<(), String> {
    for fixture in deployed_fixtures()? {
        let evidence = InstanceEvidence {
            observation: ObservationEvidence {
                lookback_days: Some(0),
                required_min_days: 0,
            },
            ..fixture.evidence
        };
        let finding = assess(fixture.subject_id, fixture.check, evidence);
        ensure_eq!(
            finding.classification(),
            Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
        );
        ensure_eq!(
            publish(&[finding])?,
            format!(
                "{HEADER}{},{},false,,short-observation-window,,,\n",
                fixture.subject_id, fixture.id
            )
        );
    }
    Ok(())
}

#[test]
fn pure_classifier_fourteen_day_window_recovers() -> Result<(), String> {
    for fixture in deployed_fixtures()? {
        let evidence = InstanceEvidence {
            observation: ObservationEvidence {
                lookback_days: Some(14),
                required_min_days: 0,
            },
            ..fixture.evidence
        };
        let finding = assess(fixture.subject_id, fixture.check, evidence);
        ensure_eq!(
            finding.classification(),
            Classification::Priced {
                monthly_savings: fixture.expected_savings,
            }
        );
    }
    Ok(())
}

#[test]
fn pure_classifier_threshold_exact_and_one_below_for_each_id() -> Result<(), String> {
    for fixture in deployed_fixtures()? {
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
            ),
            (below_source, Classification::BelowThreshold { delta: 999 }),
        ];
        for (source, expected) in cases {
            let finding = assess(
                fixture.subject_id,
                fixture.check,
                InstanceEvidence {
                    monthly_cost_cents: Some(source),
                    target_monthly_cost_cents: Some(target),
                    ..fixture.evidence
                },
            );
            ensure_eq!(finding.classification(), expected);
        }
    }
    Ok(())
}

fn offer_document(include_memory_target: bool, memory_rate: &'static str) -> serde_json::Value {
    use serde_json::json;

    let products = [
        (
            "mem.large",
            "MEM-SOURCE",
            memory_rate,
            "Memory optimized",
            "256",
            "N/A",
        ),
        (
            "mem.small",
            "MEM-TARGET",
            "0.0500000000",
            "Memory optimized",
            "128",
            "N/A",
        ),
        (
            "acc.large",
            "ACC-SOURCE",
            "0.2000000000",
            "GPU instance",
            "96",
            "4",
        ),
        (
            "acc.small",
            "ACC-TARGET",
            "0.1000000000",
            "GPU instance",
            "96",
            "2",
        ),
    ];
    let mut product_map = serde_json::Map::new();
    let mut term_map = serde_json::Map::new();
    for (instance_type, sku, amount, instance_family, memory, gpu) in products {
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
                    "instanceType": instance_type, "instanceFamily": instance_family,
                    "memory": format!("{memory} GiB"), "gpu": gpu,
            "vcpu": match sku {
                "MEM-SOURCE" | "MEM-TARGET" => "16",
                "ACC-SOURCE" | "ACC-TARGET" => "32",
                _ => "0",
            },
                    "processorArchitecture": "64-bit",
                    "operatingSystem": "Linux",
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
                "priceDimensions": {(dimension.as_str()): {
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

fn price_index_with_zero_delta_memory_target() -> Result<PriceIndex, String> {
    use serde_json::json;

    let mut document = offer_document(true, "0.1000000000");
    set_json_value(
        &mut document,
        &["products", "MEM-TARGET", "attributes", "memory"],
        json!("224 GiB"),
    )?;
    set_json_value(
        &mut document,
        &[
            "terms",
            "OnDemand",
            "MEM-TARGET",
            "MEM-TARGET.ONDEMAND",
            "priceDimensions",
            "MEM-TARGET.ONDEMAND.hourly",
            "pricePerUnit",
            "USD",
        ],
        json!("0.1000000000"),
    )?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec(&document).map_err(|error| error.to_string())?;
    ingest_offer_file(Partition::Aws, region, &bytes).map_err(|error| error.to_string())
}

fn expected_monthly_savings_cents(
    source_hourly_usd: &str,
    target_hourly_usd: &str,
) -> Result<i128, String> {
    let source_units = DecimalScaled::parse(source_hourly_usd)
        .map_err(|error| error.to_string())?
        .scaled_units();
    let target_units = DecimalScaled::parse(target_hourly_usd)
        .map_err(|error| error.to_string())?
        .scaled_units();
    let monthly_usd_units = source_units
        .checked_sub(target_units)
        .and_then(|difference| difference.checked_mul(730))
        .ok_or_else(|| "monthly savings overflow".to_owned())?;
    if monthly_usd_units % 100_000_000 != 0 {
        return Err("monthly savings are not exact cents".to_owned());
    }
    Ok(monthly_usd_units / 100_000_000)
}

fn price_index_with_mismatched_vcpu() -> Result<PriceIndex, String> {
    use serde_json::json;

    let mut document = offer_document(true, "0.1000000000");
    set_json_value(
        &mut document,
        &["products", "MEM-SOURCE", "attributes", "vcpu"],
        json!("16"),
    )?;
    set_json_value(
        &mut document,
        &["products", "MEM-TARGET", "attributes", "vcpu"],
        json!("8"),
    )?;
    set_json_value(
        &mut document,
        &["products", "ACC-SOURCE", "attributes", "vcpu"],
        json!("32"),
    )?;
    set_json_value(
        &mut document,
        &["products", "ACC-TARGET", "attributes", "vcpu"],
        json!("16"),
    )?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let bytes = serde_json::to_vec(&document).map_err(|error| error.to_string())?;
    ingest_offer_file(Partition::Aws, region, &bytes).map_err(|error| error.to_string())
}

fn remediation_target(
    check: CheckId,
    instance_type: &'static str,
) -> Ec2RemediationTarget<'static> {
    match check {
        CheckId::OversizedMemory | CheckId::UnderusedAccelerator => {
            Ec2RemediationTarget { instance_type }
        }
    }
}

fn ec2_query<'a>(instance_type: &'static str, region: &'a Region) -> Result<Ec2Query<'a>, String> {
    Ok(Ec2Query {
        partition: Partition::Aws,
        family: EC2_FAMILY,
        instance_type,
        platform: Platform::Linux,
        region,
        operating_system: OperatingSystem::Linux,
        tenancy: Tenancy::Shared,
        license_model: LicenseModel::NoLicenseRequired,
        hours: UsageQuantity::new(
            Unit::Hours,
            DecimalScaled::parse("1").map_err(|error| error.to_string())?,
        )
        .map_err(|error| error.to_string())?,
        currency: Currency::USD,
        at: PriceInstant::parse("2026-02-01T00:00:00Z").map_err(|error| error.to_string())?,
    })
}

#[test]
fn public_price_index_quotes_each_deployed_check_and_publishes_only_exact_usd_cents()
-> Result<(), String> {
    let index = price_index(true)?;
    let inexact_index = price_index_with_rate(true, "0.1000000001")?;
    let same_day_future_bytes = serde_json::to_vec(&{
        let mut document = offer_document(true, "0.1000000000");
        set_json_value(
            &mut document,
            &["publicationDate"],
            serde_json::Value::String("2026-02-01T00:00:01Z".to_owned()),
        )?;
        document
    })
    .map_err(|error| error.to_string())?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let mut output = Vec::new();
    for fixture in deployed_fixtures()? {
        let (source_type, target_type, expected) = match fixture.check {
            CheckId::OversizedMemory => ("mem.large", "mem.small", 3_650),
            CheckId::UnderusedAccelerator => ("acc.large", "acc.small", 7_300),
        };
        let finding = Finding::from_assessment(classify_with_ec2_prices(
            Ec2AssessmentContext {
                identity: fixture.identity,
                index: &index,
                source_query: ec2_query(source_type, &region)?,
                target_query: ec2_query(target_type, &region)?,
                remediation_target: remediation_target(fixture.check, target_type),
            },
            fixture.check,
            InstanceEvidence {
                monthly_cost_cents: None,
                target_monthly_cost_cents: None,
                ..fixture.evidence
            },
            Wec202Config::default(),
        ));
        ensure_eq!(
            finding.classification(),
            Classification::Priced {
                monthly_savings: expected
            }
        );
        output.push(finding);
    }
    ensure_eq!(
        publish(&output)?,
        format!(
            "{HEADER}101,wec202.oversized_memory,true,3650,,123456789012,us-east-1,aws::ec2::instance\n202,wec202.underused_accelerator,true,7300,,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let wrong_resource_identity =
        ResourceIdentity::new("123456789012", "us-east-1", "aws::ec2::instance", "202")
            .map_err(|error| error.to_string())?;
    let mismatched_resource = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: wrong_resource_identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        mismatched_resource.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    ensure_eq!(
        publish(&[Finding::from_assessment(mismatched_resource)])?,
        format!(
            "{HEADER}202,wec202.oversized_memory,false,,invalid-price-quote,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );

    let mismatched_source_type = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &index,
            source_query: ec2_query("mem.other", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        mismatched_source_type.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );

    let unbound_source_type = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            instance_type_digest: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        unbound_source_type.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );

    let source_facts_disagree_with_offer = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            provisioned_memory_gib: 128,
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        source_facts_disagree_with_offer.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );

    let mismatched_target_type = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.different"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        mismatched_target_type.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );

    let supplied_costs = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        memory_fixture()?.evidence,
        Wec202Config::default(),
    );
    ensure_eq!(
        supplied_costs.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    ensure!(!matches!(
        supplied_costs.classification(),
        Classification::Priced { .. }
    ));
    let inexact_cents = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &inexact_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        inexact_cents.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    ensure!(!matches!(
        inexact_cents.classification(),
        Classification::Priced { .. }
    ));
    let same_day_future_index =
        ingest_offer_file(Partition::Aws, region.clone(), &same_day_future_bytes)
            .map_err(|error| error.to_string())?;
    let same_day_future = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &same_day_future_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        same_day_future.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    ensure_eq!(
        publish(&[Finding::from_assessment(same_day_future)])?,
        format!(
            "{HEADER}101,wec202.oversized_memory,false,,invalid-price-quote,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let exact_publication_boundary = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: memory_fixture()?.identity,
            index: &same_day_future_index,
            source_query: Ec2Query {
                at: PriceInstant::parse("2026-02-01T00:00:01Z")
                    .map_err(|error| error.to_string())?,
                ..ec2_query("mem.large", &region)?
            },
            target_query: Ec2Query {
                at: PriceInstant::parse("2026-02-01T00:00:01Z")
                    .map_err(|error| error.to_string())?,
                ..ec2_query("mem.small", &region)?
            },
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..memory_fixture()?.evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        exact_publication_boundary.classification(),
        Classification::Priced {
            monthly_savings: 3_650
        }
    );
    Ok(())
}

#[test]
fn public_price_backed_counterexample_does_not_reuse_prior_result() -> Result<(), String> {
    let index = price_index(true)?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;

    for fixture in deployed_fixtures()? {
        let (source_type, target_type, expected_savings) = match fixture.check {
            CheckId::OversizedMemory => ("mem.large", "mem.small", 3_650),
            CheckId::UnderusedAccelerator => ("acc.large", "acc.small", 7_300),
        };
        let evidence = InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..fixture.evidence
        };
        let evaluate = |next_evidence| -> Result<_, String> {
            Ok(classify_with_ec2_prices(
                Ec2AssessmentContext {
                    identity: fixture.identity,
                    index: &index,
                    source_query: ec2_query(source_type, &region)?,
                    target_query: ec2_query(target_type, &region)?,
                    remediation_target: remediation_target(fixture.check, target_type),
                },
                fixture.check,
                next_evidence,
                Wec202Config::default(),
            ))
        };

        let accepted = Finding::from_assessment(evaluate(evidence)?);
        ensure_eq!(
            accepted.classification(),
            Classification::Priced {
                monthly_savings: expected_savings,
            }
        );
        let accepted_csv = publish(std::slice::from_ref(&accepted))?;
        ensure_eq!(
            accepted_csv.clone(),
            format!(
                "{HEADER}{},{},true,{expected_savings},,123456789012,us-east-1,aws::ec2::instance\n",
                fixture.subject_id, fixture.id
            )
        );

        let rejected =
            Finding::from_assessment(evaluate(active_counterexample(fixture.check, evidence))?);
        let (expected_rejection, reason) = match fixture.check {
            CheckId::OversizedMemory => (
                Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget),
                "invalid-remediation-target",
            ),
            CheckId::UnderusedAccelerator => (
                Classification::BelowThreshold {
                    delta: expected_savings,
                },
                "below-threshold",
            ),
        };
        ensure_eq!(rejected.classification(), expected_rejection);
        ensure_eq!(
            publish(std::slice::from_ref(&rejected))?,
            format!(
                "{HEADER}{},{},false,,{reason},123456789012,us-east-1,aws::ec2::instance\n",
                fixture.subject_id, fixture.id
            )
        );

        let recovered = Finding::from_assessment(evaluate(evidence)?);
        ensure_eq!(recovered.classification(), accepted.classification());
        ensure_eq!(publish(&[recovered])?, accepted_csv.clone());

        if fixture.check == CheckId::OversizedMemory {
            let missing_signal = Finding::from_assessment(evaluate(InstanceEvidence {
                observed_peak_memory_gib: None,
                ..evidence
            })?);
            ensure_eq!(
                missing_signal.classification(),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
            ensure_eq!(
                publish(&[missing_signal])?,
                format!(
                    "{HEADER}{},{},false,,missing-observation,123456789012,us-east-1,aws::ec2::instance\n",
                    fixture.subject_id, fixture.id
                )
            );
            let recovered_after_missing = Finding::from_assessment(evaluate(evidence)?);
            ensure_eq!(
                recovered_after_missing.classification(),
                accepted.classification()
            );
            ensure_eq!(publish(&[recovered_after_missing])?, accepted_csv.clone());
        }
    }
    Ok(())
}

#[test]
fn public_price_quote_missing_scope_and_recovery_never_claim_savings() -> Result<(), String> {
    let full_index = price_index(true)?;
    let missing_target_index = price_index(false)?;
    let future_index_bytes = serde_json::to_vec(&{
        let mut document = offer_document(true, "0.1000000000");
        set_json_value(
            &mut document,
            &["publicationDate"],
            serde_json::Value::String("2026-03-01T00:00:00Z".to_owned()),
        )?;
        document
    })
    .map_err(|error| error.to_string())?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let other_region = Region::parse("us-west-2").map_err(|error| error.to_string())?;
    let future_index = ingest_offer_file(Partition::Aws, region.clone(), &future_index_bytes)
        .map_err(|error| error.to_string())?;
    let fixture = memory_fixture()?;
    let evidence = InstanceEvidence {
        monthly_cost_cents: None,
        target_monthly_cost_cents: None,
        ..fixture.evidence
    };
    let run = |index: &PriceIndex, source_region: &Region, target_type: &'static str| {
        let source_query = ec2_query("mem.large", source_region);
        let target_query = ec2_query(target_type, source_region);
        match (source_query, target_query) {
            (Ok(resolved_source_query), Ok(resolved_target_query)) => Ok(classify_with_ec2_prices(
                Ec2AssessmentContext {
                    identity: fixture.identity,
                    index,
                    source_query: resolved_source_query,
                    target_query: resolved_target_query,
                    remediation_target: remediation_target(CheckId::OversizedMemory, target_type),
                },
                fixture.check,
                evidence,
                Wec202Config::default(),
            )
            .classification()),
            (Err(error), _) | (_, Err(error)) => Err(error),
        }
    };

    let missing = run(&missing_target_index, &region, "mem.small")?;
    ensure_eq!(
        missing,
        Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget)
    );
    ensure!(!matches!(missing, Classification::Priced { .. }));
    let missing_source = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &full_index,
            source_query: ec2_query("mem.absent", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            instance_type_digest: Some(*blake3::hash(b"mem.absent").as_bytes()),
            ..evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        missing_source.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSourceCost)
    );
    ensure!(!matches!(
        missing_source.classification(),
        Classification::Priced { .. }
    ));
    let missing_source_finding = Finding::from_assessment(missing_source);
    ensure_eq!(
        publish(&[missing_source_finding])?,
        format!(
            "{HEADER}101,wec202.oversized_memory,false,,missing-source-cost,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let missing_finding = Finding::from_assessment(classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &missing_target_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        fixture.check,
        evidence,
        Wec202Config::default(),
    ));
    ensure_eq!(
        publish(&[missing_finding])?,
        format!(
            "{HEADER}101,wec202.oversized_memory,false,,invalid-remediation-target,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );

    let bad_scope = run(&full_index, &other_region, "mem.small")?;
    ensure_eq!(
        bad_scope,
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    ensure!(!matches!(bad_scope, Classification::Priced { .. }));

    let recovered = run(&full_index, &region, "mem.small")?;
    ensure_eq!(
        recovered,
        Classification::Priced {
            monthly_savings: 3_650
        }
    );
    let mismatched_memory_cpu_index = price_index_with_mismatched_vcpu()?;
    let mismatched_memory_cpu_offer = run(&mismatched_memory_cpu_index, &region, "mem.small")?;
    ensure_eq!(
        mismatched_memory_cpu_offer,
        Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget)
    );
    let accelerator = accelerator_fixture()?;
    let accelerator_evidence = InstanceEvidence {
        monthly_cost_cents: None,
        target_monthly_cost_cents: None,
        ..accelerator.evidence
    };
    let accelerator_accepted = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: accelerator.identity,
            index: &full_index,
            source_query: ec2_query("acc.large", &region)?,
            target_query: ec2_query("acc.small", &region)?,
            remediation_target: remediation_target(CheckId::UnderusedAccelerator, "acc.small"),
        },
        accelerator.check,
        accelerator_evidence,
        Wec202Config::default(),
    );
    ensure_eq!(
        accelerator_accepted.classification(),
        Classification::Priced {
            monthly_savings: 7_300
        }
    );
    ensure_eq!(
        publish(&[Finding::from_assessment(accelerator_accepted)])?,
        format!(
            "{HEADER}202,wec202.underused_accelerator,true,7300,,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let missing_accelerator_signal = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: accelerator.identity,
            index: &full_index,
            source_query: ec2_query("acc.large", &region)?,
            target_query: ec2_query("acc.small", &region)?,
            remediation_target: remediation_target(CheckId::UnderusedAccelerator, "acc.small"),
        },
        accelerator.check,
        InstanceEvidence {
            observed_peak_accelerator_pct: None,
            ..accelerator_evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        missing_accelerator_signal.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    ensure_eq!(
        publish(&[Finding::from_assessment(missing_accelerator_signal)])?,
        format!(
            "{HEADER}202,wec202.underused_accelerator,false,,missing-observation,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let short_accelerator_lookback = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: accelerator.identity,
            index: &full_index,
            source_query: ec2_query("acc.large", &region)?,
            target_query: ec2_query("acc.small", &region)?,
            remediation_target: remediation_target(CheckId::UnderusedAccelerator, "acc.small"),
        },
        accelerator.check,
        InstanceEvidence {
            observation: ObservationEvidence {
                lookback_days: Some(3),
                required_min_days: 14,
            },
            ..accelerator_evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        short_accelerator_lookback.classification(),
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
    );
    ensure_eq!(
        publish(&[Finding::from_assessment(short_accelerator_lookback)])?,
        format!(
            "{HEADER}202,wec202.underused_accelerator,false,,short-observation-window,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let mismatched_cpu_index = price_index_with_mismatched_vcpu()?;
    let mismatched_cpu_offer = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: accelerator.identity,
            index: &mismatched_cpu_index,
            source_query: ec2_query("acc.large", &region)?,
            target_query: ec2_query("acc.small", &region)?,
            remediation_target: remediation_target(CheckId::UnderusedAccelerator, "acc.small"),
        },
        accelerator.check,
        accelerator_evidence,
        Wec202Config::default(),
    );
    ensure_eq!(
        mismatched_cpu_offer.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget)
    );
    let accelerator_bad_scope = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: accelerator.identity,
            index: &full_index,
            source_query: ec2_query("acc.large", &other_region)?,
            target_query: ec2_query("acc.small", &other_region)?,
            remediation_target: remediation_target(CheckId::UnderusedAccelerator, "acc.small"),
        },
        accelerator.check,
        accelerator_evidence,
        Wec202Config::default(),
    );
    ensure_eq!(
        accelerator_bad_scope.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    ensure_eq!(
        publish(&[Finding::from_assessment(accelerator_bad_scope)])?,
        format!(
            "{HEADER}202,wec202.underused_accelerator,false,,invalid-price-quote,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let invalid_remediation = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: accelerator.identity,
            index: &full_index,
            source_query: ec2_query("acc.large", &region)?,
            target_query: ec2_query("acc.large", &region)?,
            remediation_target: remediation_target(CheckId::UnderusedAccelerator, "acc.large"),
        },
        accelerator.check,
        accelerator_evidence,
        Wec202Config::default(),
    );
    ensure_eq!(
        invalid_remediation.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget)
    );
    ensure!(!matches!(
        invalid_remediation.classification(),
        Classification::Priced { .. }
    ));

    let memory_target_cannot_fit_peak = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &full_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(fixture.check, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            observed_peak_memory_gib: Some(200),
            ..evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        memory_target_cannot_fit_peak.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget)
    );

    let accelerator_recovered = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: accelerator.identity,
            index: &full_index,
            source_query: ec2_query("acc.large", &region)?,
            target_query: ec2_query("acc.small", &region)?,
            remediation_target: remediation_target(CheckId::UnderusedAccelerator, "acc.small"),
        },
        accelerator.check,
        accelerator_evidence,
        Wec202Config::default(),
    );
    ensure_eq!(
        accelerator_recovered.classification(),
        Classification::Priced {
            monthly_savings: 7_300
        }
    );
    let expected_below_threshold_savings =
        expected_monthly_savings_cents("0.1000000000", "0.0500000000")?;
    let below_threshold = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &full_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            observed_peak_memory_gib: Some(100),
            ..evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        below_threshold.classification(),
        Classification::BelowThreshold {
            delta: expected_below_threshold_savings,
        }
    );
    let zero_delta_index = price_index_with_zero_delta_memory_target()?;
    let adverse_signal = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &zero_delta_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            observed_peak_memory_gib: Some(200),
            ..evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        adverse_signal.classification(),
        Classification::BelowThreshold { delta: 0 }
    );
    ensure!(!matches!(
        adverse_signal.classification(),
        Classification::Priced { .. }
    ));
    let bad_dimensions = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &full_index,
            source_query: ec2_query("mem.absent", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            instance_type_digest: Some(*blake3::hash(b"mem.absent").as_bytes()),
            ..evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        bad_dimensions.classification(),
        Classification::NotAssessed(NotAssessedReason::MissingSourceCost)
    );
    let missing_window = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &full_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            observation: ObservationEvidence {
                lookback_days: Some(3),
                required_min_days: 14,
            },
            ..evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(
        missing_window.classification(),
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow)
    );
    ensure!(!matches!(
        missing_window.classification(),
        Classification::Priced { .. }
    ));

    let wrong_kind = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &full_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        CheckId::OversizedMemory,
        InstanceEvidence {
            kind: InstanceKind::ComputeOptimized,
            ..evidence
        },
        Wec202Config::default(),
    );
    ensure_eq!(wrong_kind.classification(), Classification::NotEligible);
    let future_source_date = classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &future_index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(CheckId::OversizedMemory, "mem.small"),
        },
        fixture.check,
        evidence,
        Wec202Config::default(),
    );
    ensure_eq!(
        future_source_date.classification(),
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    );
    ensure!(!matches!(
        future_source_date.classification(),
        Classification::Priced { .. }
    ));
    let future_date_row = Finding::from_assessment(future_source_date);
    ensure_eq!(
        publish(&[future_date_row])?,
        format!(
            "{HEADER}101,wec202.oversized_memory,false,,invalid-price-quote,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    Ok(())
}

#[test]
fn public_batch_preserves_distinct_scopes_for_the_same_local_resource_id() -> Result<(), String> {
    let index = price_index(true)?;
    let fixture = memory_fixture()?;
    let region = Region::parse("us-east-1").map_err(|error| error.to_string())?;
    let other_identity = ResourceIdentity::new(
        "210987654321",
        "us-east-1",
        "aws::ec2::instance",
        fixture.identity.id(),
    )
    .map_err(|error| error.to_string())?;
    let mut other_evidence = fixture.evidence;
    other_evidence.resource_identity_digest = Some(resource_identity_digest(&other_identity));

    let first = Finding::from_assessment(classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(fixture.check, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..fixture.evidence
        },
        Wec202Config::default(),
    ));
    let second = Finding::from_assessment(classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: other_identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(fixture.check, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..other_evidence
        },
        Wec202Config::default(),
    ));
    ensure_eq!(
        first.classification(),
        Classification::Priced {
            monthly_savings: 3_650
        }
    );
    ensure_eq!(second.classification(), first.classification());
    let expected = format!(
        "{HEADER}101,wec202.oversized_memory,true,3650,,123456789012,us-east-1,aws::ec2::instance\n101,wec202.oversized_memory,true,3650,,210987654321,us-east-1,aws::ec2::instance\n"
    );
    ensure_eq!(publish(&[first.clone(), second.clone()])?, expected.clone());
    ensure_eq!(
        publish(&[second.clone(), first.clone()])?,
        format!(
            "{HEADER}101,wec202.oversized_memory,true,3650,,210987654321,us-east-1,aws::ec2::instance\n101,wec202.oversized_memory,true,3650,,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    ensure_eq!(
        publish(&[first.clone(), first.clone()])?,
        format!(
            "{HEADER}101,wec202.oversized_memory,true,3650,,123456789012,us-east-1,aws::ec2::instance\n"
        )
    );
    let other_region = Region::parse("us-west-2").map_err(|error| error.to_string())?;
    let mut other_region_offers = offer_document(true, "0.1000000000");
    for sku in ["MEM-SOURCE", "MEM-TARGET", "ACC-SOURCE", "ACC-TARGET"] {
        set_json_value(
            &mut other_region_offers,
            &["products", sku, "attributes", "regionCode"],
            serde_json::Value::String(other_region.as_str().to_owned()),
        )?;
    }
    let other_region_index = ingest_offer_file(
        Partition::Aws,
        other_region.clone(),
        &serde_json::to_vec(&other_region_offers).map_err(|error| error.to_string())?,
    )
    .map_err(|error| error.to_string())?;
    let region_identity = ResourceIdentity::new(
        "123456789012",
        "us-west-2",
        "aws::ec2::instance",
        fixture.identity.id(),
    )
    .map_err(|error| error.to_string())?;
    let region_evidence = InstanceEvidence {
        resource_identity_digest: Some(resource_identity_digest(&region_identity)),
        ..fixture.evidence
    };
    let region_finding = Finding::from_assessment(classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: region_identity,
            index: &other_region_index,
            source_query: ec2_query("mem.large", &other_region)?,
            target_query: ec2_query("mem.small", &other_region)?,
            remediation_target: remediation_target(fixture.check, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..region_evidence
        },
        Wec202Config::default(),
    ));
    ensure_eq!(region_finding.classification(), first.classification());
    let different_region = publish(&[first.clone(), region_finding])?;
    ensure_eq!(different_region.lines().count(), 3);
    ensure!(different_region.contains(",123456789012,us-west-2,aws::ec2::instance\n"));
    let adverse = Finding::from_assessment(classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(fixture.check, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            exclusion: Some(Exclusion::Protection),
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..fixture.evidence
        },
        Wec202Config::default(),
    ));
    ensure_eq!(
        adverse.classification(),
        Classification::Excluded(Exclusion::Protection)
    );
    ensure!(publish(std::slice::from_ref(&adverse))?.contains("excluded-protection"));
    let recovered = Finding::from_assessment(classify_with_ec2_prices(
        Ec2AssessmentContext {
            identity: fixture.identity,
            index: &index,
            source_query: ec2_query("mem.large", &region)?,
            target_query: ec2_query("mem.small", &region)?,
            remediation_target: remediation_target(fixture.check, "mem.small"),
        },
        fixture.check,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..fixture.evidence
        },
        Wec202Config::default(),
    ));
    ensure_eq!(recovered.classification(), first.classification());
    ensure_eq!(
        publish(std::slice::from_ref(&recovered))?,
        publish(std::slice::from_ref(&first))?
    );
    ensure_eq!(
        publish(&[first.clone(), recovered.clone()])?,
        publish(std::slice::from_ref(&first))?
    );
    ensure_eq!(publish(&[first.clone(), second.clone()])?, expected.clone());
    ensure_eq!(
        publish(&[first.clone(), adverse.clone()]),
        Err("ConflictingFinding".to_owned())
    );
    ensure_eq!(
        publish(&[adverse.clone(), first.clone()]),
        Err("ConflictingFinding".to_owned())
    );
    ensure_eq!(
        publish(&[recovered.clone(), first.clone()])?,
        publish(std::slice::from_ref(&first))?
    );
    ensure_eq!(
        publish(std::slice::from_ref(&first))?,
        expected.lines().take(2).collect::<Vec<_>>().join("\n") + "\n"
    );
    Ok(())
}

#[test]
fn public_duplicate_evidence_publishes_one_row_per_subject_and_id() -> Result<(), String> {
    for fixture in deployed_fixtures()? {
        let finding = Finding::unbound(
            fixture.subject_id,
            fixture.check,
            Classification::NotEligible,
        );
        let output = publish(&[finding.clone(), finding.clone(), finding])?;
        ensure_eq!(output.lines().count(), 2);
        ensure_eq!(
            output,
            format!(
                "{HEADER}{},{},false,,not-eligible,,,\n",
                fixture.subject_id, fixture.id
            )
        );
    }
    Ok(())
}

#[test]
fn public_protection_and_retention_block_pricing_for_each_id() -> Result<(), String> {
    for fixture in deployed_fixtures()? {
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
            ensure_eq!(
                finding.classification(),
                Classification::Excluded(exclusion)
            );
            ensure_eq!(
                publish(&[finding])?,
                format!(
                    "{HEADER}{},{},false,,{reason},,,\n",
                    fixture.subject_id, fixture.id
                )
            );
        }
    }
    Ok(())
}
