use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_fleet_core::Partition;

use super::*;
use crate::evidence::fact::NextAction;
use crate::prices::p01::{DecimalScaled, UsageQuantity};
use crate::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use crate::prices::p05::{StorageInclusionEvidence, StorageQuery, price_storage};
use crate::report::action_plan::{ActionPlan, ActionScheduleInput, ActionUrgency};
use crate::report::redaction::RedactionPolicy;
use crate::waste::webs03::{
    AwsSource, DependencyScope, ProtectionStatus, RetentionStatus, Unpriced, VolumeEvidence,
    VolumeKind,
};

const SCALE: i128 = 10_000_000_000;
const OBSERVED_AT_MS: u64 = 1_772_323_200_000; // 2026-03-01T00:00:00Z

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

fn index() -> PriceIndex {
    let document = format!(
        r#"{{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{{{},{},{}}},"terms":{{"OnDemand":{{{},{},{}}}}}}}"#,
        product("CAPACITY", "EBS:VolumeUsage.gp3"),
        product("IOPS", "EBS:VolumeP-IOPS.gp3"),
        product("THROUGHPUT", "EBS:VolumeP-Throughput.gp3"),
        term("CAPACITY", "capacity", "GB-Mo", "0.10"),
        term("IOPS", "iops", "IOPS-Mo", "0.005"),
        term("THROUGHPUT", "throughput", "MBps-Mo", "0.02"),
    );
    ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        document.as_bytes(),
    )
    .unwrap()
}

fn quantity(unit: Unit, value: i128) -> UsageQuantity {
    UsageQuantity::new(
        unit,
        DecimalScaled::from_scaled(value.checked_mul(SCALE).unwrap()),
    )
    .unwrap()
}

const CAPACITY_DIMENSIONS: [(&str, &str); 4] = [
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonEC2"),
    ("volumeApiName", "gp3"),
    ("usagetype", "EBS:VolumeUsage.gp3"),
];
const IOPS_DIMENSIONS: [(&str, &str); 4] = [
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonEC2"),
    ("volumeApiName", "gp3"),
    ("usagetype", "EBS:VolumeP-IOPS.gp3"),
];
const THROUGHPUT_DIMENSIONS: [(&str, &str); 4] = [
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonEC2"),
    ("volumeApiName", "gp3"),
    ("usagetype", "EBS:VolumeP-Throughput.gp3"),
];

fn query<'a>(
    index: &'a PriceIndex,
    inclusions: &'a StorageInclusionEvidence<'a>,
    provisioned_throughput: i128,
    provisioned_iops: i128,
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
        capacity_dimensions: &CAPACITY_DIMENSIONS,
        iops_dimensions: &IOPS_DIMENSIONS,
        throughput_dimensions: &THROUGHPUT_DIMENSIONS,
        inclusions: Some(inclusions),
        currency: Currency::USD,
        at: PriceInstant::parse("2026-03-01T00:00:00Z").unwrap(),
        capacity: Some(quantity(Unit::GBMonth, 100)),
        provisioned_iops: Some(quantity(Unit::MonthlyIOPS, provisioned_iops)),
        provisioned_throughput: Some(quantity(Unit::MonthlyThroughput, provisioned_throughput)),
    }
}

fn storage(
    index: &PriceIndex,
    provisioned_throughput: i128,
    provisioned_iops: i128,
) -> StoragePrice<'_> {
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(index, "CAPACITY", "AmazonEC2")
            .unwrap();
    price_storage(
        index,
        query(index, &inclusions, provisioned_throughput, provisioned_iops),
    )
    .unwrap()
}

fn evidence(check: CheckId, provisioned: i128, observed: i128) -> DeploymentEvidence {
    DeploymentEvidence {
        volume: VolumeEvidence {
            provisioned,
            max_observed: Some(observed),
            lookback_days: Some(30),
        },
        kind: Some(VolumeKind::Gp3),
        config_source: Some(AwsSource::Config),
        metric_source: Some(AwsSource::CloudWatch),
        unit: Some(rule_for(check).unit),
        scope: DependencyScope::Known,
        protection: ProtectionStatus::Unprotected,
        retention: RetentionStatus::None,
    }
}

fn input(check: CheckId, evidence: DeploymentEvidence) -> DeploymentInput<'static> {
    DeploymentInput {
        check,
        subject_key: b"vol-0123456789abcdef0",
        evidence_source: b"inventory://ebs/vol-0123456789abcdef0",
        scope_id: b"123456789012/us-east-1/ec2/DescribeVolumes",
        evidence_reference: [7; 32],
        period: 30,
        observed_at_ms: OBSERVED_AT_MS,
        evidence,
        price: None,
    }
}

fn bound_input<'a>(
    check: CheckId,
    evidence: DeploymentEvidence,
    resource: &'a ResourceKey,
    scope: &'a ScopeKey,
    query: StorageQuery<'a>,
) -> BoundStorageInput<'a> {
    BoundStorageInput {
        check,
        resource,
        scope,
        evidence_source: b"inventory://ebs/vol-0123456789abcdef0",
        evidence_reference: [7; 32],
        period: 30,
        observed_at_ms: OBSERVED_AT_MS,
        evidence,
        query,
    }
}

fn bound_case<'a>(
    check: CheckId,
    evidence: DeploymentEvidence,
    provisioned: i128,
    resource: &'a ResourceKey,
    scope: &'a ScopeKey,
    index: &'a PriceIndex,
    inclusions: &'a StorageInclusionEvidence<'a>,
) -> BoundStorageInput<'a> {
    let (throughput, iops) = match check {
        CheckId::ExcessThroughput => (provisioned, 3000),
        CheckId::ExcessIops => (125, provisioned),
    };
    bound_input(
        check,
        evidence,
        resource,
        scope,
        query(index, inclusions, throughput, iops),
    )
}

fn resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse("AWS::EC2::Volume").unwrap(),
        id: ResourceId::parse("vol-0123456789abcdef0").unwrap(),
    }
}

fn scope() -> ScopeKey {
    ScopeKey::new(
        AccountId::parse("123456789012").unwrap(),
        Region::parse("us-east-1").unwrap(),
        ServiceId::parse("ec2").unwrap(),
        OperationId::parse("DescribeVolumes").unwrap(),
        None,
    )
    .unwrap()
}

#[test]
fn real_aws_offer_components_reach_only_their_own_report_id() {
    let index = index();
    let storage = storage(&index, 500, 5000);
    let resource = resource();
    let scope = scope();
    assert_eq!(
        storage.inclusions().included_throughput().scaled_units(),
        125 * SCALE
    );
    assert_eq!(
        storage.inclusions().included_iops().scaled_units(),
        3000 * SCALE
    );

    for (check, provisioned, observed, excess, monthly_micros) in [
        (CheckId::ExcessThroughput, 500, 120, 375, 7_500_000),
        (CheckId::ExcessIops, 5000, 2900, 2000, 10_000_000),
    ] {
        assert_eq!(
            storage_excess_price(check, &storage).unwrap(),
            ExcessPrice {
                priced_quantity: excess,
                monthly_micros,
            }
        );
        let output = evaluate_storage_deployed(
            input(check, evidence(check, provisioned, observed)),
            Some(&storage),
        )
        .unwrap();
        assert_eq!(
            output.assessment,
            Assessment::Priced {
                excess,
                monthly_micros,
            }
        );
        let finding = output.finding.as_ref().unwrap();
        assert_eq!(finding.rule_id(), check.as_str().as_bytes());
        assert_eq!(
            finding.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: monthly_micros as u64,
            }
        );
        let view = output.publish(&resource, &scope).unwrap().unwrap();
        let published: Vec<_> = view.findings().collect();
        assert_eq!(published.len(), 1);
        assert_eq!(published[0].stable_id(), finding.stable_id());
        assert_eq!(
            published[0].amount_basis(),
            AmountBasis::Gross {
                usd_micros: monthly_micros as u64,
            }
        );

        // Repeat the accepted result through the actual action-plan consumer.
        // The scheduled action retains the finding identity and resource; the
        // priced amount remains on the source AssessmentView, not a synthetic
        // action-plan amount.
        let schedules = [ActionScheduleInput::new(
            published[0].stable_id(),
            &resource,
            Some(ActionUrgency::Medium),
            Some(7),
        )];
        let plan = ActionPlan::from_view(&view, &schedules).unwrap();
        let [first, second, third] = plan.windows();
        assert_eq!(first.actions().len(), 1);
        assert!(second.actions().is_empty());
        assert!(third.actions().is_empty());
        assert!(plan.unprioritized().is_empty());
        assert_eq!(first.actions()[0].finding_id(), published[0].stable_id());
        assert_eq!(first.actions()[0].resource(), &resource);
        assert_eq!(first.actions()[0].next_action(), NextAction::Assess);
    }
}

#[test]
fn real_price_adverse_after_acceptance_has_no_stale_action_or_amount() {
    let index = index();
    let storage = storage(&index, 500, 5000);
    let resource = resource();
    let scope = scope();
    let check = CheckId::ExcessThroughput;
    let accepted =
        evaluate_storage_deployed(input(check, evidence(check, 500, 120)), Some(&storage)).unwrap();
    let accepted_view = accepted.publish(&resource, &scope).unwrap().unwrap();
    let accepted_finding = accepted_view.findings().next().unwrap();
    let accepted_schedule = [ActionScheduleInput::new(
        accepted_finding.stable_id(),
        &resource,
        Some(ActionUrgency::Medium),
        Some(7),
    )];
    let accepted_plan = ActionPlan::from_view(&accepted_view, &accepted_schedule).unwrap();
    assert_eq!(accepted_plan.windows()[0].actions().len(), 1);

    let mut missing = evidence(check, 500, 120);
    missing.volume.max_observed = None;
    let rejected = evaluate_storage_deployed(input(check, missing), Some(&storage)).unwrap();
    assert!(matches!(rejected.assessment, Assessment::NotAssessed(_)));
    assert_eq!(rejected.published_micros(), None);
    let rejected_view = rejected.publish(&resource, &scope).unwrap().unwrap();
    let rejected_finding = rejected_view.findings().next().unwrap();
    assert_eq!(rejected_finding.amount_basis(), AmountBasis::Absent);
    assert_eq!(rejected_finding.next_action(), NextAction::CollectMissing);
    let rejected_plan = ActionPlan::from_view(&rejected_view, &[]).unwrap();
    assert!(
        rejected_plan
            .windows()
            .iter()
            .all(|window| window.actions().is_empty())
    );
    assert_eq!(rejected_plan.unprioritized().len(), 1);
    assert_eq!(
        rejected_plan.unprioritized()[0].next_action(),
        NextAction::CollectMissing
    );
}

#[test]
fn real_storage_quantity_mismatch_and_missing_price_never_publish_amounts() {
    let index = index();
    let mismatched = storage(&index, 600, 5000);
    let output = evaluate_storage_deployed(
        input(
            CheckId::ExcessThroughput,
            evidence(CheckId::ExcessThroughput, 500, 120),
        ),
        Some(&mismatched),
    )
    .unwrap();
    assert_eq!(
        output.assessment,
        Assessment::Unpriced {
            excess: 375,
            reason: Unpriced::QuantityMismatch,
        }
    );
    assert_eq!(output.published_micros(), None);
    assert_eq!(
        output.finding.unwrap().envelope().amount_basis(),
        AmountBasis::Absent
    );

    let missing = evaluate_storage_deployed(
        input(
            CheckId::ExcessIops,
            evidence(CheckId::ExcessIops, 5000, 2900),
        ),
        None,
    )
    .unwrap();
    assert_eq!(
        missing.assessment,
        Assessment::Unpriced {
            excess: 2000,
            reason: Unpriced::NoProvenRate,
        }
    );
    assert_eq!(missing.published_micros(), None);
    assert_eq!(
        missing.finding.unwrap().envelope().amount_basis(),
        AmountBasis::Absent
    );
}
#[test]
fn bound_storage_recomputes_subject_scope_price_and_feeds_action_plan_report() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    for (check, provisioned, observed, query_throughput, query_iops, excess, monthly_micros) in [
        (
            CheckId::ExcessThroughput,
            500,
            120,
            500,
            5000,
            375,
            7_500_000,
        ),
        (CheckId::ExcessIops, 5000, 2900, 500, 5000, 2000, 10_000_000),
    ] {
        let input = bound_input(
            check,
            evidence(check, provisioned, observed),
            &resource,
            &scope,
            query(&index, &inclusions, query_throughput, query_iops),
        );
        let output = evaluate_bound_storage(input, Some(&index)).unwrap();
        assert_eq!(
            output.assessment,
            Assessment::Priced {
                excess,
                monthly_micros
            }
        );
        let finding = output.finding.as_ref().unwrap();
        assert_eq!(finding.rule_id(), check.as_str().as_bytes());
        assert_eq!(finding.subject_key(), input.resource.id.as_str().as_bytes());
        assert_eq!(finding.evidence_source(), input.evidence_source);
        assert_eq!(
            finding
                .selected_provenance()
                .evidence_reference()
                .as_bytes(),
            &input.evidence_reference
        );
        assert_eq!(finding.envelope().observed_at_ms(), input.observed_at_ms);
        assert_eq!(
            finding.envelope().amount_basis(),
            AmountBasis::Gross {
                usd_micros: monthly_micros as u64,
            }
        );
        let schedules = [ActionScheduleInput::new(
            finding.stable_id(),
            &resource,
            Some(ActionUrgency::Medium),
            Some(7),
        )];
        assert!(matches!(
            bound_storage_action_plan(&input, &output, None, &[]),
            Err(BoundStorageError::PriceSourceMismatch)
        ));
        let mut later_input = input;
        later_input.observed_at_ms += 1_000;
        let later_output = evaluate_bound_storage(later_input, Some(&index)).unwrap();
        assert!(matches!(
            bound_storage_action_plan(&input, &later_output, Some(&index), &[]),
            Err(BoundStorageError::OutputMismatch)
        ));
        let report = publish_bound_storage(input, Some(&index), &schedules)
            .unwrap()
            .unwrap();
        let actions: Vec<_> = report
            .windows()
            .iter()
            .flat_map(|window| window.actions())
            .collect();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].finding_id(), finding.stable_id());
        assert_eq!(actions[0].next_action(), NextAction::Assess);
        assert!(report.unprioritized().is_empty());

        let unpriced = evaluate_bound_storage(input, None).unwrap();
        assert_eq!(
            unpriced.assessment,
            Assessment::Unpriced {
                excess,
                reason: Unpriced::NoProvenRate,
            }
        );
        assert_eq!(unpriced.published_micros(), None);
        assert_eq!(
            unpriced.finding.as_ref().unwrap().envelope().amount_basis(),
            AmountBasis::Absent
        );
        let unpriced_report = publish_bound_storage(input, None, &[]).unwrap().unwrap();
        assert!(
            unpriced_report
                .windows()
                .iter()
                .all(|window| window.actions().is_empty())
        );
        assert_eq!(unpriced_report.unprioritized().len(), 1);
        assert_eq!(
            unpriced_report.unprioritized()[0].next_action(),
            NextAction::CollectMissing
        );
    }
}

#[test]
fn bound_storage_rejects_a_quote_after_the_observation_without_requiring_hours() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let check = CheckId::ExcessThroughput;
    let input = bound_input(
        check,
        evidence(check, 500, 120),
        &resource,
        &scope,
        query(&index, &inclusions, 500, 5000),
    );
    // The query uses MonthlyThroughput/MonthlyIOPS, not hourly units.
    assert!(matches!(
        evaluate_bound_storage(input, Some(&index))
            .unwrap()
            .assessment,
        Assessment::Priced { .. }
    ));
    let mut stale = input;
    stale.observed_at_ms = 1_700_000_000_000; // 2023-11-14, before the quote
    assert!(matches!(
        evaluate_bound_storage(stale, Some(&index)),
        Err(BoundStorageError::PriceInstantMismatch)
    ));
}

#[test]
fn bound_storage_adverse_after_acceptance_republishes_no_stale_success() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    for (check, provisioned, observed, active_observed, query_throughput, query_iops) in [
        (CheckId::ExcessThroughput, 500, 120, 126, 500, 5000),
        (CheckId::ExcessIops, 5000, 2900, 3001, 500, 5000),
    ] {
        let valid_evidence = evidence(check, provisioned, observed);
        let accepted_input = bound_input(
            check,
            valid_evidence,
            &resource,
            &scope,
            query(&index, &inclusions, query_throughput, query_iops),
        );
        let finding = evaluate_bound_storage(accepted_input, Some(&index))
            .unwrap()
            .finding()
            .unwrap()
            .stable_id();
        let schedules = [ActionScheduleInput::new(
            finding,
            &resource,
            Some(ActionUrgency::Medium),
            Some(7),
        )];
        let accepted = publish_bound_storage(accepted_input, Some(&index), &schedules)
            .unwrap()
            .unwrap();
        assert_eq!(accepted.windows()[0].actions().len(), 1);

        let adverse = [
            DeploymentEvidence {
                kind: None,
                ..valid_evidence
            },
            DeploymentEvidence {
                volume: VolumeEvidence {
                    max_observed: None,
                    ..valid_evidence.volume
                },
                ..valid_evidence
            },
            DeploymentEvidence {
                volume: VolumeEvidence {
                    lookback_days: None,
                    ..valid_evidence.volume
                },
                ..valid_evidence
            },
            DeploymentEvidence {
                scope: DependencyScope::Unknown,
                ..valid_evidence
            },
        ];
        for rejected_evidence in adverse {
            let rejected_input = bound_input(
                check,
                rejected_evidence,
                &resource,
                &scope,
                query(&index, &inclusions, query_throughput, query_iops),
            );
            let rejected_output = evaluate_bound_storage(rejected_input, Some(&index)).unwrap();
            assert!(matches!(
                rejected_output.assessment,
                Assessment::NotAssessed(_)
            ));
            assert_eq!(rejected_output.published_micros(), None);
            let rejected_finding = rejected_output.finding.as_ref().unwrap();
            assert_eq!(rejected_finding.rule_id(), check.as_str().as_bytes());
            assert_eq!(
                rejected_finding.envelope().amount_basis(),
                AmountBasis::Absent
            );
            let rejected = publish_bound_storage(rejected_input, Some(&index), &schedules)
                .unwrap()
                .unwrap();
            assert!(
                rejected
                    .windows()
                    .iter()
                    .all(|window| window.actions().is_empty())
            );
            assert_eq!(rejected.unprioritized().len(), 1);
            assert_eq!(
                rejected.unprioritized()[0].next_action(),
                NextAction::CollectMissing
            );
        }

        let active_input = bound_input(
            check,
            evidence(check, provisioned, active_observed),
            &resource,
            &scope,
            query(&index, &inclusions, query_throughput, query_iops),
        );
        let active_output = evaluate_bound_storage(active_input, Some(&index)).unwrap();
        assert_eq!(active_output.assessment, Assessment::BelowThreshold);
        assert!(active_output.finding().is_none());
        assert!(
            publish_bound_storage(active_input, Some(&index), &schedules)
                .unwrap()
                .is_none()
        );

        let recovered = publish_bound_storage(accepted_input, Some(&index), &schedules)
            .unwrap()
            .unwrap();
        assert_eq!(recovered, accepted);
    }
}

#[test]
fn bound_storage_duplicates_thresholds_and_exclusions_are_id_scoped() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    for (check, threshold, below, unit_micros) in [
        (CheckId::ExcessThroughput, 125, 124, 20_000),
        (CheckId::ExcessIops, 3000, 2999, 5_000),
    ] {
        let at_threshold = bound_case(
            check,
            evidence(check, threshold, below),
            threshold,
            &resource,
            &scope,
            &index,
            &inclusions,
        );
        let at_output = evaluate_bound_storage(at_threshold, Some(&index)).unwrap();
        assert_eq!(at_output.assessment, Assessment::BelowThreshold);
        assert!(
            publish_bound_storage(at_threshold, Some(&index), &[])
                .unwrap()
                .is_none()
        );

        let above_evidence = evidence(check, threshold + 1, threshold);
        let above = bound_case(
            check,
            above_evidence,
            threshold + 1,
            &resource,
            &scope,
            &index,
            &inclusions,
        );
        let above_output = evaluate_bound_storage(above, Some(&index)).unwrap();
        assert_eq!(
            above_output.assessment,
            Assessment::Priced {
                excess: 1,
                monthly_micros: unit_micros,
            }
        );
        let finding = above_output.finding().unwrap();
        assert_eq!(finding.rule_id(), check.as_str().as_bytes());
        let schedules = [ActionScheduleInput::new(
            finding.stable_id(),
            &resource,
            Some(ActionUrgency::Medium),
            Some(7),
        )];
        let first = publish_bound_storage(above, Some(&index), &schedules)
            .unwrap()
            .unwrap();
        let duplicate = publish_bound_storage(above, Some(&index), &schedules)
            .unwrap()
            .unwrap();
        assert_eq!(duplicate, first);
        let actions: Vec<_> = first
            .windows()
            .iter()
            .flat_map(|window| window.actions())
            .collect();
        assert_eq!(actions.len(), 1);
        assert_eq!(actions[0].finding_id(), finding.stable_id());
        assert!(first.unprioritized().is_empty());

        let active = bound_case(
            check,
            evidence(check, threshold + 1, threshold + 1),
            threshold + 1,
            &resource,
            &scope,
            &index,
            &inclusions,
        );
        assert!(
            publish_bound_storage(active, Some(&index), &schedules)
                .unwrap()
                .is_none()
        );

        for excluded_evidence in [
            DeploymentEvidence {
                protection: ProtectionStatus::Protected,
                ..above_evidence
            },
            DeploymentEvidence {
                retention: RetentionStatus::Retained,
                ..above_evidence
            },
        ] {
            let excluded = bound_case(
                check,
                excluded_evidence,
                threshold + 1,
                &resource,
                &scope,
                &index,
                &inclusions,
            );
            let output = evaluate_bound_storage(excluded, Some(&index)).unwrap();
            assert!(matches!(output.assessment, Assessment::Excluded(_)));
            assert!(output.finding().is_none());
            assert!(
                publish_bound_storage(excluded, Some(&index), &schedules)
                    .unwrap()
                    .is_none()
            );
        }
    }
}

#[test]
fn public_batch_publishes_distinct_ids_with_real_monthly_savings_and_deduplicates() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let throughput = bound_case(
        CheckId::ExcessThroughput,
        evidence(CheckId::ExcessThroughput, 500, 120),
        500,
        &resource,
        &scope,
        &index,
        &inclusions,
    );
    let iops = bound_case(
        CheckId::ExcessIops,
        evidence(CheckId::ExcessIops, 5000, 2900),
        5000,
        &resource,
        &scope,
        &index,
        &inclusions,
    );
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let published =
        publish_bound_storage_batch(&[throughput, iops, throughput], Some(&index), &[], &policy)
            .unwrap();
    assert_eq!(published.len(), 2);
    assert_eq!(published[0].check(), CheckId::ExcessIops);
    assert_eq!(
        published[0].assessment(),
        BoundStorageAssessment::Priced { excess: 2000 }
    );
    assert!(
        published[0]
            .savings_csv()
            .contains(",10.000000,USD,monthly,known\r\n")
    );
    assert_eq!(published[1].check(), CheckId::ExcessThroughput);
    assert_eq!(
        published[1].assessment(),
        BoundStorageAssessment::Priced { excess: 375 }
    );
    assert!(
        published[1]
            .savings_csv()
            .contains(",7.500000,USD,monthly,known\r\n")
    );
    assert!(published.iter().all(|entry| {
        entry
            .action_plan()
            .windows()
            .iter()
            .all(|window| window.actions().is_empty())
            && entry.action_plan().unprioritized().len() == 1
    }));
}

#[test]
fn public_batch_conflicting_duplicate_fails_and_newest_is_order_independent() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let accepted = bound_case(
        CheckId::ExcessThroughput,
        evidence(CheckId::ExcessThroughput, 500, 120),
        500,
        &resource,
        &scope,
        &index,
        &inclusions,
    );
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let mut adverse = accepted;
    adverse.evidence.volume.max_observed = None;
    assert!(matches!(
        publish_bound_storage_batch(&[accepted, adverse], Some(&index), &[], &policy),
        Err(BoundStorageError::Deployment(
            DeploymentError::ConflictingEvidence
        ))
    ));

    let mut newer = accepted;
    newer.observed_at_ms += 1_000;
    newer.evidence.volume.max_observed = None;
    let forward =
        publish_bound_storage_batch(&[accepted, newer], Some(&index), &[], &policy).unwrap();
    let reverse =
        publish_bound_storage_batch(&[newer, accepted], Some(&index), &[], &policy).unwrap();
    assert_eq!(
        forward[0].assessment(),
        BoundStorageAssessment::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(forward[0].assessment(), reverse[0].assessment());
    assert_eq!(forward[0].savings_csv(), reverse[0].savings_csv());
    assert!(!forward[0].savings_csv().contains("7.500000"));
}

#[test]
fn public_batch_redacts_monthly_amount_without_cost_consent() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let input = bound_case(
        CheckId::ExcessThroughput,
        evidence(CheckId::ExcessThroughput, 500, 120),
        500,
        &resource,
        &scope,
        &index,
        &inclusions,
    );
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let publication = publish_bound_storage_batch(&[input], Some(&index), &[], &policy).unwrap();
    assert_eq!(publication.len(), 1);
    assert_eq!(
        publication[0].assessment(),
        BoundStorageAssessment::Priced { excess: 375 }
    );
    assert!(
        publication[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!publication[0].savings_csv().contains("7.500000"));
}

#[test]
fn public_batch_keeps_unavailable_price_as_explicit_unpriced_reason() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let input = bound_case(
        CheckId::ExcessThroughput,
        evidence(CheckId::ExcessThroughput, 500, 120),
        500,
        &resource,
        &scope,
        &index,
        &inclusions,
    );
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let publication = publish_bound_storage_batch(&[input], None, &[], &policy).unwrap();
    assert_eq!(publication.len(), 1);
    assert!(
        publication[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert_eq!(
        publication[0].assessment(),
        BoundStorageAssessment::Unpriced {
            excess: 375,
            reason: Unpriced::NoProvenRate,
        }
    );
}

#[test]
fn public_batch_price_loss_after_success_has_no_stale_savings_and_recovers() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let accepted = bound_case(
        CheckId::ExcessIops,
        evidence(CheckId::ExcessIops, 5000, 2900),
        5000,
        &resource,
        &scope,
        &index,
        &inclusions,
    );
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let mut unavailable = accepted;
    unavailable.observed_at_ms += 1_000;
    unavailable.query = StorageQuery {
        iops_sku: "MISSING",
        ..unavailable.query
    };
    let adverse =
        publish_bound_storage_batch(&[accepted, unavailable], Some(&index), &[], &policy).unwrap();
    assert_eq!(
        adverse[0].assessment(),
        BoundStorageAssessment::Unpriced {
            excess: 2000,
            reason: Unpriced::NoProvenRate,
        }
    );
    assert!(
        adverse[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!adverse[0].savings_csv().contains("10.000000"));

    let recovered = publish_bound_storage_batch(&[accepted], Some(&index), &[], &policy).unwrap();
    assert_eq!(
        recovered[0].assessment(),
        BoundStorageAssessment::Priced { excess: 2000 }
    );
    assert!(
        recovered[0]
            .savings_csv()
            .contains(",10.000000,USD,monthly,known\r\n")
    );
}

#[test]
fn public_batch_adverse_after_success_has_no_stale_savings_and_recovers() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let accepted = bound_case(
        CheckId::ExcessThroughput,
        evidence(CheckId::ExcessThroughput, 500, 120),
        500,
        &resource,
        &scope,
        &index,
        &inclusions,
    );
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let success = publish_bound_storage_batch(&[accepted], Some(&index), &[], &policy).unwrap();
    assert_eq!(success.len(), 1);
    assert!(
        success[0]
            .savings_csv()
            .contains(",7.500000,USD,monthly,known\r\n")
    );

    let mut missing = accepted;
    missing.observed_at_ms += 1_000;
    missing.evidence.volume.max_observed = None;
    let adverse =
        publish_bound_storage_batch(&[accepted, missing], Some(&index), &[], &policy).unwrap();
    assert_eq!(adverse.len(), 1);
    assert!(matches!(
        adverse[0].assessment(),
        BoundStorageAssessment::NotAssessed(_)
    ));
    assert!(
        adverse[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!adverse[0].savings_csv().contains("7.500000"));

    let mut missing_interval = accepted;
    missing_interval.observed_at_ms += 1_000;
    missing_interval.evidence.volume.lookback_days = None;
    let interval =
        publish_bound_storage_batch(&[accepted, missing_interval], Some(&index), &[], &policy)
            .unwrap();
    assert!(matches!(
        interval[0].assessment(),
        BoundStorageAssessment::NotAssessed(_)
    ));
    assert!(
        interval[0]
            .savings_csv()
            .contains(",,USD,monthly,unknown\r\n")
    );
    assert!(!interval[0].savings_csv().contains("7.500000"));

    let mut unknown_scope = accepted;
    unknown_scope.observed_at_ms += 1_000;
    unknown_scope.evidence.scope = DependencyScope::Unknown;
    let scope = publish_bound_storage_batch(&[accepted, unknown_scope], Some(&index), &[], &policy)
        .unwrap();
    assert!(matches!(
        scope[0].assessment(),
        BoundStorageAssessment::NotAssessed(_)
    ));
    assert!(scope[0].savings_csv().contains(",,USD,monthly,unknown\r\n"));
    assert!(!scope[0].savings_csv().contains("7.500000"));

    let mut active = accepted;
    active.observed_at_ms += 2_000;
    active.evidence.volume.max_observed = Some(126);
    let no_match = publish_bound_storage_batch(&[active], Some(&index), &[], &policy).unwrap();
    assert!(no_match.is_empty());

    let recovered = publish_bound_storage_batch(&[accepted], Some(&index), &[], &policy).unwrap();
    assert_eq!(recovered.len(), 1);
    assert!(
        recovered[0]
            .savings_csv()
            .contains(",7.500000,USD,monthly,known\r\n")
    );
}

#[test]
fn bound_storage_rejects_quantity_and_subject_scope_substitution() {
    let index = index();
    let inclusions =
        StorageInclusionEvidence::from_price_list_attributes(&index, "CAPACITY", "AmazonEC2")
            .unwrap();
    let resource = resource();
    let scope = scope();
    let check = CheckId::ExcessThroughput;
    let mismatched_quantity = bound_input(
        check,
        evidence(check, 500, 120),
        &resource,
        &scope,
        query(&index, &inclusions, 600, 5000),
    );
    assert!(matches!(
        evaluate_bound_storage(mismatched_quantity, Some(&index)),
        Err(BoundStorageError::PriceQuantityMismatch)
    ));

    let other_scope = ScopeKey::new(
        AccountId::parse("123456789012").unwrap(),
        Region::parse("us-east-1").unwrap(),
        ServiceId::parse("ec2").unwrap(),
        OperationId::parse("DescribeVolumes").unwrap(),
        None,
    )
    .unwrap()
    .with_branch("other".to_string())
    .unwrap();
    let mismatched_scope = bound_input(
        check,
        evidence(check, 500, 120),
        &resource,
        &other_scope,
        query(&index, &inclusions, 500, 5000),
    );
    let output = evaluate_bound_storage(mismatched_scope, Some(&index)).unwrap();
    let original = bound_input(
        check,
        evidence(check, 500, 120),
        &resource,
        &scope,
        query(&index, &inclusions, 500, 5000),
    );
    assert!(matches!(
        bound_storage_action_plan(&original, &output, Some(&index), &[]),
        Err(BoundStorageError::OutputMismatch)
    ));

    // A caller-supplied quantity/amount is not subject- and scope-bound price
    // evidence, even when its numbers happen to equal the real component.
    let quantity_only = evaluate_storage_deployed(
        input(check, evidence(check, 500, 120)),
        Some(&storage(&index, 500, 5000)),
    )
    .unwrap();
    assert!(matches!(
        bound_storage_action_plan(&original, &quantity_only, Some(&index), &[]),
        Err(BoundStorageError::OutputMismatch)
    ));
}
