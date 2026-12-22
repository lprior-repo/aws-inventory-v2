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

fn item<T>(items: &[T], index: usize) -> Result<&T, Box<dyn std::error::Error>> {
    items
        .get(index)
        .ok_or_else(|| "test fixture item is missing".into())
}

#[test]
fn public_bound_batch_reaches_priced_savings_and_action_plan_consumers()
-> Result<(), Box<dyn std::error::Error>> {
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
        Region::parse("us-east-1")?,
        document.as_bytes(),
    )?;
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")?;
    fn quantity(unit: Unit, value: i128) -> Result<UsageQuantity, Box<dyn std::error::Error>> {
        Ok(UsageQuantity::new(
            unit,
            DecimalScaled::from_scaled(
                value
                    .checked_mul(PRICE_SCALE)
                    .ok_or("public price quantity overflow")?,
            ),
        )?)
    }
    fn query<'a>(
        index: &'a PriceIndex,
        inclusions: &'a StorageInclusionEvidence<'a>,
        throughput: i128,
        iops: i128,
    ) -> Result<StorageQuery<'a>, Box<dyn std::error::Error>> {
        Ok(StorageQuery {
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
            at: PriceInstant::parse("2026-03-01T00:00:00Z")?,
            capacity: Some(quantity(Unit::GBMonth, 100)?),
            provisioned_iops: Some(quantity(Unit::MonthlyIOPS, iops)?),
            provisioned_throughput: Some(quantity(Unit::MonthlyThroughput, throughput)?),
        })
    }
    let resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse("vol-0123456789abcdef0")?,
    };
    let second_resource = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse("vol-abcdef0123456789")?,
    };
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeVolumes")?,
        None,
    )?;
    let throughput_evidence = evidence(CheckId::ExcessThroughput, 500, Some(120), Some(30));
    let iops_evidence = evidence(CheckId::ExcessIops, 5000, Some(2900), Some(30));
    let inputs = [
        BoundStorageInput {
            check: CheckId::ExcessThroughput,
            resource: &resource,
            scope: &scope,
            evidence_resource: &resource,
            evidence_scope: &scope,
            evidence_source: b"inventory://ebs/volume",
            evidence_reference: [7; 32],
            period: 30,
            observed_at_ms: 1_772_323_200_000,
            evidence: throughput_evidence,
            query: query(&index, &inclusions, 500, 3000)?,
        },
        BoundStorageInput {
            check: CheckId::ExcessIops,
            resource: &resource,
            scope: &scope,
            evidence_resource: &resource,
            evidence_scope: &scope,
            evidence_source: b"inventory://ebs/volume",
            evidence_reference: [8; 32],
            period: 30,
            observed_at_ms: 1_772_323_200_000,
            evidence: iops_evidence,
            query: query(&index, &inclusions, 125, 5000)?,
        },
    ];
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let throughput_input = *inputs.first().ok_or("throughput input is missing")?;
    let iops_input = *inputs.get(1).ok_or("IOPS input is missing")?;
    let result = publish_bound_storage_batch(
        &[throughput_input, iops_input, throughput_input, iops_input],
        Some(&index),
        &[],
        &policy,
    )?;
    assert_eq!(result.len(), 2);

    let second_throughput = BoundStorageInput {
        resource: &second_resource,
        evidence_resource: &second_resource,
        evidence_reference: [9; 32],
        ..throughput_input
    };
    let same_id_distinct_subjects = publish_bound_storage_batch(
        &[throughput_input, second_throughput],
        Some(&index),
        &[],
        &policy,
    )?;
    assert_eq!(same_id_distinct_subjects.len(), 2);
    let first_subject = same_id_distinct_subjects
        .first()
        .ok_or("first subject publication is missing")?;
    let second_subject = same_id_distinct_subjects
        .get(1)
        .ok_or("second subject publication is missing")?;
    let first_action = first_subject
        .action_plan()
        .unprioritized()
        .first()
        .ok_or("first subject action is missing")?;
    let second_action = second_subject
        .action_plan()
        .unprioritized()
        .first()
        .ok_or("second subject action is missing")?;
    assert_ne!(first_action.finding_id(), second_action.finding_id());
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

    assert_eq!(item(&result, 0)?.check(), CheckId::ExcessIops);
    assert_eq!(
        item(&result, 0)?.assessment(),
        BoundStorageAssessment::Priced { excess: 2000 }
    );
    assert!(
        item(&result, 0)?
            .savings_csv()
            .contains(",10.000000,USD,monthly,known\r\n")
    );
    assert_eq!(item(&result, 1)?.check(), CheckId::ExcessThroughput);
    assert_eq!(
        item(&result, 1)?.assessment(),
        BoundStorageAssessment::Priced { excess: 375 }
    );
    assert!(
        item(&result, 1)?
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
            && entry
                .action_plan()
                .unprioritized()
                .first()
                .is_some_and(|item| {
                    item.next_action() == inventory_assessment::evidence::fact::NextAction::Assess
                })
    }));

    let [throughput_input, iops_input] = inputs;
    for (check, throughput, older) in [
        (CheckId::ExcessThroughput, true, throughput_input),
        (CheckId::ExcessIops, false, iops_input),
    ] {
        let threshold = rule_for(check).threshold;
        let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
            cases: 12,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_5E03),
            ..ProptestConfig::default()
        });
        let runner_result = runner.run(&(1_i128..=20), |excess| {
            let mut latest = older;
            latest.observed_at_ms = latest
                .observed_at_ms
                .checked_add(1)
                .ok_or_else(|| TestCaseError::fail("observation timestamp overflow"))?;
            let evidence_byte = u8::try_from(excess)
                .map_err(|_| TestCaseError::fail("evidence reference byte overflow"))?;
            latest.evidence_reference = [evidence_byte; 32];
            let provisioned = threshold
                .checked_add(excess)
                .ok_or_else(|| TestCaseError::fail("provisioned quantity overflow"))?;
            latest.evidence = evidence(check, provisioned, Some(threshold), Some(30));
            let throughput_quantity = if throughput {
                rule_for(CheckId::ExcessThroughput)
                    .threshold
                    .checked_add(excess)
                    .ok_or_else(|| TestCaseError::fail("throughput quantity overflow"))?
            } else {
                rule_for(CheckId::ExcessThroughput).threshold
            };
            let iops_quantity = if throughput {
                rule_for(CheckId::ExcessIops).threshold
            } else {
                rule_for(CheckId::ExcessIops)
                    .threshold
                    .checked_add(excess)
                    .ok_or_else(|| TestCaseError::fail("IOPS quantity overflow"))?
            };
            latest.query = query(&index, &inclusions, throughput_quantity, iops_quantity)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let publications =
                publish_bound_storage_batch(&[latest, older, latest], Some(&index), &[], &policy)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(publications.len(), 1);
            let publication = publications
                .first()
                .ok_or_else(|| TestCaseError::fail("expected one publication"))?;
            prop_assert_eq!(publication.check(), check);
            prop_assert_eq!(
                publication.assessment(),
                BoundStorageAssessment::Priced { excess }
            );
            let micros_per_unit = if throughput { 20_000_i128 } else { 5_000_i128 };
            let expected_micros = excess
                .checked_mul(micros_per_unit)
                .ok_or_else(|| TestCaseError::fail("independent price overflow"))?;
            let expected_csv_amount = format!(
                ",{}.{:06},USD,monthly,known\r\n",
                expected_micros / 1_000_000,
                expected_micros % 1_000_000,
            );
            prop_assert!(publication.savings_csv().contains(&expected_csv_amount));
            Ok(())
        });
        assert!(runner_result.is_ok(), "{runner_result:?}");
    }

    let accepted_iops = iops_input;
    let mut adverse_iops = accepted_iops;
    adverse_iops.observed_at_ms = adverse_iops
        .observed_at_ms
        .checked_add(1_000)
        .ok_or("test timestamp overflow")?;
    adverse_iops.evidence.volume.max_observed = None;
    let adverse =
        publish_bound_storage_batch(&[accepted_iops, adverse_iops], Some(&index), &[], &policy)?;
    assert_eq!(adverse.len(), 1);
    assert_eq!(
        item(&adverse, 0)?.assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert!(
        item(&adverse, 0)?
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!item(&adverse, 0)?.savings_csv().contains("10.000000"));

    let recovered = publish_bound_storage_batch(&[accepted_iops], Some(&index), &[], &policy)?;
    assert_eq!(
        item(&recovered, 0)?.assessment(),
        BoundStorageAssessment::Priced { excess: 2000 }
    );
    assert!(
        item(&recovered, 0)?
            .savings_csv()
            .contains(",10.000000,USD,monthly,known\r\n")
    );

    let accepted_throughput = throughput_input;
    let mut adverse_throughput = accepted_throughput;
    adverse_throughput.observed_at_ms = adverse_throughput
        .observed_at_ms
        .checked_add(1_000)
        .ok_or("test timestamp overflow")?;
    adverse_throughput.evidence.volume.lookback_days = None;
    let adverse = publish_bound_storage_batch(
        &[accepted_throughput, adverse_throughput],
        Some(&index),
        &[],
        &policy,
    )?;
    assert_eq!(adverse.len(), 1);
    assert_eq!(
        item(&adverse, 0)?.assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::InsufficientLookback)
    );
    assert!(
        item(&adverse, 0)?
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!item(&adverse, 0)?.savings_csv().contains("7.500000"));

    let recovered =
        publish_bound_storage_batch(&[accepted_throughput], Some(&index), &[], &policy)?;
    assert_eq!(
        item(&recovered, 0)?.assessment(),
        BoundStorageAssessment::Priced { excess: 375 }
    );
    assert!(
        item(&recovered, 0)?
            .savings_csv()
            .contains(",7.500000,USD,monthly,known\r\n")
    );

    let mut unknown_scope = accepted_throughput;
    unknown_scope.observed_at_ms = unknown_scope
        .observed_at_ms
        .checked_add(2_000)
        .ok_or("test timestamp overflow")?;
    unknown_scope.evidence.scope = DependencyScope::Unknown;
    let unknown = publish_bound_storage_batch(
        &[accepted_throughput, unknown_scope],
        Some(&index),
        &[],
        &policy,
    )?;
    assert_eq!(
        item(&unknown, 0)?.assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::UnknownDependencyScope)
    );
    assert!(
        item(&unknown, 0)?
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!item(&unknown, 0)?.savings_csv().contains("7.500000"));

    let mut unknown_iops_scope = accepted_iops;
    unknown_iops_scope.observed_at_ms = unknown_iops_scope
        .observed_at_ms
        .checked_add(2_000)
        .ok_or("test timestamp overflow")?;
    unknown_iops_scope.evidence.scope = DependencyScope::Unknown;
    let unknown = publish_bound_storage_batch(
        &[accepted_iops, unknown_iops_scope],
        Some(&index),
        &[],
        &policy,
    )?;
    assert_eq!(unknown.len(), 1);
    assert_eq!(
        item(&unknown, 0)?.assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::UnknownDependencyScope)
    );
    assert!(
        item(&unknown, 0)?
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!item(&unknown, 0)?.savings_csv().contains("10.000000"));

    let mut protected = accepted_throughput;
    protected.evidence.protection = ProtectionStatus::Protected;
    let excluded = publish_bound_storage_batch(&[protected], Some(&index), &[], &policy)?;
    assert!(excluded.is_empty());
    Ok(())
}

#[test]
fn throughput_isolates_its_own_id_evidence_and_price() -> Result<(), Box<dyn std::error::Error>> {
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
    Ok(())
}

#[test]
fn iops_isolates_its_own_id_evidence_and_price() -> Result<(), Box<dyn std::error::Error>> {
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
    Ok(())
}

#[test]
fn active_counterexamples_never_match_either_id() -> Result<(), Box<dyn std::error::Error>> {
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
    Ok(())
}

#[test]
fn adverse_after_accepted_leaves_no_stale_claim() -> Result<(), Box<dyn std::error::Error>> {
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
    Ok(())
}

#[test]
fn rule_table_is_complete_and_stable() -> Result<(), Box<dyn std::error::Error>> {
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
    Ok(())
}

#[test]
fn unpriced_reason_is_explicit_not_zero() -> Result<(), Box<dyn std::error::Error>> {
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
    Ok(())
}

#[test]
fn exact_thresholds_and_exclusions_are_fail_closed() -> Result<(), Box<dyn std::error::Error>> {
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
        let above_threshold = threshold
            .checked_add(1)
            .ok_or_else(|| std::io::Error::other("test threshold overflow"))?;
        assert_eq!(
            assess(
                check,
                evidence(check, above_threshold, Some(threshold), Some(30)),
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
                evidence(check, above_threshold, Some(above_threshold), Some(30)),
                None
            ),
            Assessment::BelowThreshold,
        );

        let protected = DeploymentEvidence {
            protection: ProtectionStatus::Protected,
            ..evidence(check, above_threshold, Some(below), Some(30))
        };
        let retained = DeploymentEvidence {
            retention: RetentionStatus::Retained,
            ..evidence(check, above_threshold, Some(below), Some(30))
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
    Ok(())
}
