//! Public API exercises for the deployed webs03 EBS gp3 excess-performance slice.
//! Deterministic fixtures exercise both policy and consuming boundaries.

use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit, UsageQuantity};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p05::{StorageInclusionEvidence, StorageQuery};
use inventory_assessment::report::redaction::RedactionPolicy;
use inventory_assessment::waste::webs03::{
    Assessment, AwsSource, BoundStorageAssessment, BoundStorageInput, CheckId, DependencyScope,
    DeploymentEvidence, EvidenceUnit, ExcessPrice, Exclusion, NotAssessedReason, ProtectionStatus,
    Remediation, RetentionStatus, Unpriced, VolumeEvidence, VolumeKind, assess,
    publish_bound_storage_batch, published_micros, rule_for,
};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_fleet_core::Partition;
use proptest::prelude::*;

const PRICE_SCALE: i128 = 10_000_000_000;

fn evidence(
    check: CheckId,
    provisioned: i128,
    observed: Option<i128>,
    lookback_days: Option<u16>,
) -> DeploymentEvidence {
    let rule = rule_for(check);
    DeploymentEvidence {
        volume: VolumeEvidence {
            provisioned,
            max_observed: observed,
            lookback_days,
        },
        kind: Some(rule.eligible_kind),
        config_source: Some(rule.config_source),
        metric_source: Some(rule.metric_source),
        unit: Some(rule.unit),
        scope: DependencyScope::Known,
        protection: ProtectionStatus::Unprotected,
        retention: RetentionStatus::None,
    }
}

fn price(priced_quantity: i128, monthly_micros: i128) -> Option<ExcessPrice> {
    Some(ExcessPrice {
        priced_quantity,
        monthly_micros,
    })
}

#[test]
fn public_bound_batch_reaches_priced_savings_and_action_plan_consumers() {
    const CAPACITY: [(&str, &str); 4] = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonEC2"),
        ("volumeApiName", "gp3"),
        ("usagetype", "EBS:VolumeUsage.gp3"),
    ];
    const IOPS: [(&str, &str); 4] = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonEC2"),
        ("volumeApiName", "gp3"),
        ("usagetype", "EBS:VolumeP-IOPS.gp3"),
    ];
    const THROUGHPUT: [(&str, &str); 4] = [
        ("regionCode", "us-east-1"),
        ("servicecode", "AmazonEC2"),
        ("volumeApiName", "gp3"),
        ("usagetype", "EBS:VolumeP-Throughput.gp3"),
    ];
    fn product(sku: &str, usage_type: &str) -> String {
        format!(
            r#""{sku}":{{"sku":"{sku}","productFamily":"Storage","attributes":{{"regionCode":"us-east-1","servicecode":"AmazonEC2","volumeApiName":"gp3","usagetype":"{usage_type}"}}}}"#
        )
    }
    fn term(sku: &str, dimension: &str, unit: &str, rate: &str) -> String {
        format!(
            r#""{sku}":{{"{sku}.RATE":{{"sku":"{sku}","offerTermCode":"RATE","effectiveDate":"2026-01-01","termAttributes":{{}},"priceDimensions":{{"{sku}.{dimension}":{{"rateCode":"{sku}.{dimension}","description":"gp3","unit":"{unit}","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"{rate}"}}}}}}}}}}"#
        )
    }
    let document = format!(
        r#"{{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{{{},{},{}}},"terms":{{"OnDemand":{{{},{},{}}}}}}}"#,
        product("CAPACITY", "EBS:VolumeUsage.gp3"),
        product("IOPS", "EBS:VolumeP-IOPS.gp3"),
        product("THROUGHPUT", "EBS:VolumeP-Throughput.gp3"),
        term("CAPACITY", "capacity", "GB-Mo", "0.10"),
        term("IOPS", "iops", "IOPS-Mo", "0.005"),
        term("THROUGHPUT", "throughput", "MBps-Mo", "0.02"),
    );
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        document.as_bytes(),
    )
    .unwrap();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    fn quantity(unit: Unit, value: i128) -> UsageQuantity {
        UsageQuantity::new(
            unit,
            DecimalScaled::from_scaled(value.checked_mul(PRICE_SCALE).unwrap()),
        )
        .unwrap()
    }
    fn query<'a>(
        index: &'a PriceIndex,
        inclusions: &'a StorageInclusionEvidence<'a>,
        throughput: i128,
        iops: i128,
    ) -> StorageQuery<'a> {
        StorageQuery {
            partition: Partition::Aws,
            region: index.region(),
            service_code: "AmazonEC2",
            capacity_sku: "CAPACITY",
            iops_sku: "IOPS",
            throughput_sku: "THROUGHPUT",
            term_type: "OnDemand",
            capacity_dimension: "CAPACITY.capacity",
            capacity_usage_type: "EBS:VolumeUsage.gp3",
            iops_dimension: "IOPS.iops",
            iops_usage_type: "EBS:VolumeP-IOPS.gp3",
            throughput_dimension: "THROUGHPUT.throughput",
            throughput_usage_type: "EBS:VolumeP-Throughput.gp3",
            capacity_dimensions: &CAPACITY,
            iops_dimensions: &IOPS,
            throughput_dimensions: &THROUGHPUT,
            inclusions: Some(inclusions),
            currency: Currency::USD,
            at: PriceInstant::parse("2026-03-01T00:00:00Z").unwrap(),
            capacity: Some(quantity(Unit::GBMonth, 100)),
            provisioned_iops: Some(quantity(Unit::MonthlyIOPS, iops)),
            provisioned_throughput: Some(quantity(Unit::MonthlyThroughput, throughput)),
        }
    }
    let resource = ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse("AWS::EC2::Volume").unwrap(),
        id: ResourceId::parse("vol-0123456789abcdef0").unwrap(),
    };
    let second_resource = ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse("AWS::EC2::Volume").unwrap(),
        id: ResourceId::parse("vol-abcdef0123456789").unwrap(),
    };
    let scope = ScopeKey::new(
        AccountId::parse("123456789012").unwrap(),
        Region::parse("us-east-1").unwrap(),
        ServiceId::parse("ec2").unwrap(),
        OperationId::parse("DescribeVolumes").unwrap(),
        None,
    )
    .unwrap();
    let throughput_evidence = evidence(CheckId::ExcessThroughput, 500, Some(120), Some(30));
    let iops_evidence = evidence(CheckId::ExcessIops, 5000, Some(2900), Some(30));
    let inputs = [
        BoundStorageInput {
            check: CheckId::ExcessThroughput,
            resource: &resource,
            scope: &scope,
            evidence_source: b"inventory://ebs/volume",
            evidence_reference: [7; 32],
            period: 30,
            observed_at_ms: 1_772_323_200_000,
            evidence: throughput_evidence,
            query: query(&index, &inclusions, 500, 3000),
        },
        BoundStorageInput {
            check: CheckId::ExcessIops,
            resource: &resource,
            scope: &scope,
            evidence_source: b"inventory://ebs/volume",
            evidence_reference: [8; 32],
            period: 30,
            observed_at_ms: 1_772_323_200_000,
            evidence: iops_evidence,
            query: query(&index, &inclusions, 125, 5000),
        },
    ];
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let result = publish_bound_storage_batch(
        &[inputs[0], inputs[1], inputs[0], inputs[1]],
        Some(&index),
        &[],
        &policy,
    )
    .unwrap();
    assert_eq!(result.len(), 2);

    let second_throughput = BoundStorageInput {
        resource: &second_resource,
        evidence_reference: [9; 32],
        ..inputs[0]
    };
    let same_id_distinct_subjects =
        publish_bound_storage_batch(&[inputs[0], second_throughput], Some(&index), &[], &policy)
            .unwrap();
    assert_eq!(same_id_distinct_subjects.len(), 2);
    assert_ne!(
        same_id_distinct_subjects[0].action_plan().unprioritized()[0].finding_id(),
        same_id_distinct_subjects[1].action_plan().unprioritized()[0].finding_id(),
    );
    assert!(
        same_id_distinct_subjects
            .iter()
            .all(|publication| publication.check() == CheckId::ExcessThroughput)
    );
    assert!(same_id_distinct_subjects.iter().all(|publication| {
        publication.assessment() == BoundStorageAssessment::Priced { excess: 375 }
            && publication
                .savings_csv()
                .contains(",7.500000,USD,monthly,known\r\n")
    }));

    assert_eq!(result[0].check(), CheckId::ExcessIops);
    assert_eq!(
        result[0].assessment(),
        BoundStorageAssessment::Priced { excess: 2000 }
    );
    assert!(
        result[0]
            .savings_csv()
            .contains(",10.000000,USD,monthly,known\r\n")
    );
    assert_eq!(result[1].check(), CheckId::ExcessThroughput);
    assert_eq!(
        result[1].assessment(),
        BoundStorageAssessment::Priced { excess: 375 }
    );
    assert!(
        result[1]
            .savings_csv()
            .contains(",7.500000,USD,monthly,known\r\n")
    );
    assert!(result.iter().all(|entry| {
        entry
            .action_plan()
            .windows()
            .iter()
            .all(|window| window.actions().is_empty())
            && entry.action_plan().unprioritized().len() == 1
            && entry.action_plan().unprioritized()[0].next_action()
                == inventory_assessment::evidence::fact::NextAction::Assess
    }));

    for (check, throughput) in [
        (CheckId::ExcessThroughput, true),
        (CheckId::ExcessIops, false),
    ] {
        let input_index = if throughput { 0 } else { 1 };
        let threshold = rule_for(check).threshold;
        let older = inputs[input_index];
        let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
            cases: 12,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_5E03),
            ..ProptestConfig::default()
        });
        runner
            .run(&(1_i128..=20), |excess| {
                let mut latest = older;
                latest.observed_at_ms += 1;
                latest.evidence_reference = [excess as u8; 32];
                latest.evidence = evidence(check, threshold + excess, Some(threshold), Some(30));
                latest.query = query(
                    &index,
                    &inclusions,
                    if throughput { 125 + excess } else { 125 },
                    if throughput { 3000 } else { 3000 + excess },
                );
                let publications = publish_bound_storage_batch(
                    &[latest, older, latest],
                    Some(&index),
                    &[],
                    &policy,
                )
                .unwrap();
                prop_assert_eq!(publications.len(), 1);
                prop_assert_eq!(publications[0].check(), check);
                prop_assert_eq!(
                    publications[0].assessment(),
                    BoundStorageAssessment::Priced { excess }
                );
                let micros_per_unit = if throughput { 20_000 } else { 5_000 };
                let expected_micros = excess * micros_per_unit;
                let expected_csv_amount = format!(
                    ",{}.{:06},USD,monthly,known\r\n",
                    expected_micros / 1_000_000,
                    expected_micros % 1_000_000,
                );
                prop_assert!(publications[0].savings_csv().contains(&expected_csv_amount));
                Ok(())
            })
            .unwrap();
    }

    let accepted_iops = inputs[1];
    let mut adverse_iops = accepted_iops;
    adverse_iops.observed_at_ms += 1_000;
    adverse_iops.evidence.volume.max_observed = None;
    let adverse =
        publish_bound_storage_batch(&[accepted_iops, adverse_iops], Some(&index), &[], &policy)
            .unwrap();
    assert_eq!(adverse.len(), 1);
    assert_eq!(
        adverse[0].assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert!(
        adverse[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!adverse[0].savings_csv().contains("10.000000"));

    let recovered =
        publish_bound_storage_batch(&[accepted_iops], Some(&index), &[], &policy).unwrap();
    assert_eq!(
        recovered[0].assessment(),
        BoundStorageAssessment::Priced { excess: 2000 }
    );
    assert!(
        recovered[0]
            .savings_csv()
            .contains(",10.000000,USD,monthly,known\r\n")
    );

    let accepted_throughput = inputs[0];
    let mut adverse_throughput = accepted_throughput;
    adverse_throughput.observed_at_ms += 1_000;
    adverse_throughput.evidence.volume.lookback_days = None;
    let adverse = publish_bound_storage_batch(
        &[accepted_throughput, adverse_throughput],
        Some(&index),
        &[],
        &policy,
    )
    .unwrap();
    assert_eq!(adverse.len(), 1);
    assert_eq!(
        adverse[0].assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::InsufficientLookback)
    );
    assert!(
        adverse[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!adverse[0].savings_csv().contains("7.500000"));

    let recovered =
        publish_bound_storage_batch(&[accepted_throughput], Some(&index), &[], &policy).unwrap();
    assert_eq!(
        recovered[0].assessment(),
        BoundStorageAssessment::Priced { excess: 375 }
    );
    assert!(
        recovered[0]
            .savings_csv()
            .contains(",7.500000,USD,monthly,known\r\n")
    );

    let mut unknown_scope = accepted_throughput;
    unknown_scope.observed_at_ms += 2_000;
    unknown_scope.evidence.scope = DependencyScope::Unknown;
    let unknown = publish_bound_storage_batch(
        &[accepted_throughput, unknown_scope],
        Some(&index),
        &[],
        &policy,
    )
    .unwrap();
    assert_eq!(
        unknown[0].assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::UnknownDependencyScope)
    );
    assert!(
        unknown[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!unknown[0].savings_csv().contains("7.500000"));

    let mut protected = accepted_throughput;
    protected.evidence.protection = ProtectionStatus::Protected;
    let excluded = publish_bound_storage_batch(&[protected], Some(&index), &[], &policy).unwrap();
    assert!(excluded.is_empty());
}

#[test]
fn throughput_isolates_its_own_id_evidence_and_price() {
    let check = CheckId::ExcessThroughput;
    let input = evidence(check, 500, Some(120), Some(30));
    let result = assess(check, input, price(375, 2625));
    assert_eq!(
        result,
        Assessment::Priced {
            excess: 375,
            monthly_micros: 2625
        }
    );
    assert_eq!(published_micros(result), Some(2625));
    assert_eq!(rule_for(check).id(), "webs03.excess_gp3_throughput");
    assert_eq!(input.unit, Some(EvidenceUnit::ThroughputMibs));
    assert_eq!(
        assess(CheckId::ExcessIops, input, price(375, 2625)),
        Assessment::NotAssessed(NotAssessedReason::UnitMismatch),
    );
}

#[test]
fn iops_isolates_its_own_id_evidence_and_price() {
    let check = CheckId::ExcessIops;
    let input = evidence(check, 5000, Some(2900), Some(30));
    let result = assess(check, input, price(2000, 8000));
    assert_eq!(
        result,
        Assessment::Priced {
            excess: 2000,
            monthly_micros: 8000
        }
    );
    assert_eq!(published_micros(result), Some(8000));
    assert_eq!(rule_for(check).id(), "webs03.excess_gp3_iops");
    assert_eq!(input.unit, Some(EvidenceUnit::Iops));
    assert_eq!(
        assess(CheckId::ExcessThroughput, input, price(2000, 8000)),
        Assessment::NotAssessed(NotAssessedReason::UnitMismatch),
    );
}

#[test]
fn active_counterexamples_never_match_either_id() {
    for (check, provisioned, observed) in [
        (CheckId::ExcessThroughput, 500, 126),
        (CheckId::ExcessIops, 5000, 3001),
    ] {
        let result = assess(
            check,
            evidence(check, provisioned, Some(observed), Some(30)),
            None,
        );
        assert_eq!(result, Assessment::BelowThreshold);
        assert_eq!(published_micros(result), None);
    }
}

#[test]
fn adverse_after_accepted_leaves_no_stale_claim() {
    let check = CheckId::ExcessThroughput;
    let accepted = assess(
        check,
        evidence(check, 500, Some(120), Some(30)),
        price(375, 2625),
    );
    assert_eq!(published_micros(accepted), Some(2625));

    let missing_observation = evidence(check, 500, None, Some(30));
    let short_interval = evidence(check, 500, Some(120), Some(29));
    let missing_interval = evidence(check, 500, Some(120), None);
    let missing_kind = DeploymentEvidence {
        kind: None,
        ..evidence(check, 500, Some(120), Some(30))
    };
    let missing_source = DeploymentEvidence {
        config_source: None,
        ..evidence(check, 500, Some(120), Some(30))
    };
    let unknown_scope = DeploymentEvidence {
        scope: DependencyScope::Unknown,
        ..evidence(check, 500, Some(120), Some(30))
    };
    for (input, reason) in [
        (missing_observation, NotAssessedReason::MissingObservation),
        (short_interval, NotAssessedReason::InsufficientLookback),
        (missing_interval, NotAssessedReason::InsufficientLookback),
        (missing_kind, NotAssessedReason::MissingRequiredField),
        (missing_source, NotAssessedReason::MissingRequiredField),
        (unknown_scope, NotAssessedReason::UnknownDependencyScope),
    ] {
        let rejected = assess(check, input, price(375, 2625));
        assert_eq!(rejected, Assessment::NotAssessed(reason));
        assert_eq!(published_micros(rejected), None);
    }

    let active = assess(
        check,
        evidence(check, 500, Some(126), Some(30)),
        price(375, 2625),
    );
    assert_eq!(active, Assessment::BelowThreshold);
    assert_eq!(published_micros(active), None);
}

#[test]
fn rule_table_is_complete_and_stable() {
    let throughput = rule_for(CheckId::ExcessThroughput);
    let iops = rule_for(CheckId::ExcessIops);
    assert_eq!(throughput.id(), "webs03.excess_gp3_throughput");
    assert_eq!(iops.id(), "webs03.excess_gp3_iops");
    assert_eq!((throughput.threshold, iops.threshold), (125, 3000));
    assert_eq!((throughput.lookback_days, iops.lookback_days), (30, 30));
    for rule in [throughput, iops] {
        assert_eq!(rule.eligible_kind, VolumeKind::Gp3);
        assert_eq!(rule.config_source, AwsSource::Config);
        assert_eq!(rule.metric_source, AwsSource::CloudWatch);
        assert!(rule.honor_protection);
        assert!(rule.honor_retention);
        assert!(!rule.remediation_guidance().is_empty());
    }
    assert_eq!(throughput.remediation, Remediation::ReduceThroughput);
    assert_eq!(iops.remediation, Remediation::ReduceIops);
}

#[test]
fn unpriced_reason_is_explicit_not_zero() {
    let check = CheckId::ExcessThroughput;
    let input = evidence(check, 500, Some(120), Some(30));
    let no_rate = assess(check, input, None);
    assert_eq!(
        no_rate,
        Assessment::Unpriced {
            excess: 375,
            reason: Unpriced::NoProvenRate
        },
    );
    assert_eq!(published_micros(no_rate), None);
    let mismatch = assess(check, input, price(374, 2625));
    assert_eq!(
        mismatch,
        Assessment::Unpriced {
            excess: 375,
            reason: Unpriced::QuantityMismatch
        },
    );
    assert_eq!(published_micros(mismatch), None);
}

#[test]
fn exact_thresholds_and_exclusions_are_fail_closed() {
    for (check, threshold, below) in [
        (CheckId::ExcessThroughput, 125, 120),
        (CheckId::ExcessIops, 3000, 2900),
    ] {
        assert_eq!(
            assess(
                check,
                evidence(check, threshold, Some(below), Some(30)),
                None
            ),
            Assessment::BelowThreshold,
        );
        assert_eq!(
            assess(
                check,
                evidence(check, threshold + 1, Some(threshold), Some(30)),
                price(1, 7)
            ),
            Assessment::Priced {
                excess: 1,
                monthly_micros: 7
            },
        );
        assert_eq!(
            assess(
                check,
                evidence(check, threshold + 1, Some(threshold + 1), Some(30)),
                None
            ),
            Assessment::BelowThreshold,
        );

        let protected = DeploymentEvidence {
            protection: ProtectionStatus::Protected,
            ..evidence(check, threshold + 1, Some(below), Some(30))
        };
        let retained = DeploymentEvidence {
            retention: RetentionStatus::Retained,
            ..evidence(check, threshold + 1, Some(below), Some(30))
        };
        assert_eq!(
            assess(check, protected, price(1, 7)),
            Assessment::Excluded(Exclusion::Protection)
        );
        assert_eq!(
            assess(check, retained, price(1, 7)),
            Assessment::Excluded(Exclusion::Retention)
        );
        assert_eq!(
            published_micros(assess(check, protected, price(1, 7))),
            None
        );
        assert_eq!(published_micros(assess(check, retained, price(1, 7))), None);
    }
}
