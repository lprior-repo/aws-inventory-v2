use super::*;

fn fixture_evidence_reference() -> EvidenceReference {
    EvidenceReference::from_bytes([29; 32])
}

fn service_ev(
    memory_observed: bool,
    provisioned_mib: i128,
    observed_mib: i128,
    tasks_observed: bool,
    desired: i128,
    minimum: i128,
    workload_active_periods: i128,
    age_days: i128,
) -> ContainersEvidence {
    ContainersEvidence {
        assessment_observed_at_ms: 1_738_281_600_000,
        resource_kind: ResourceKind::EcsService,
        memory_observed,
        provisioned_memory_mib: provisioned_mib,
        observed_memory_mib: observed_mib,
        tasks_observed,
        minimum_maintained: true,
        desired_count: desired,
        minimum_count: minimum,
        workload_active_periods,
        oom_headroom_mib: 0,
        deployment_floor_tasks: 0,
        failover_floor_tasks: 0,
        scaling_floor_tasks: 0,
        period: 17,
        observation_started_at_ms: 1_735_689_600_000,
        observation_ended_at_ms: 1_738_281_600_000,
        evidence_reference: fixture_evidence_reference(),
        age_days,
        protected: false,
    }
}

fn cluster_ev() -> ContainersEvidence {
    ContainersEvidence {
        assessment_observed_at_ms: 1_738_281_600_000,
        resource_kind: ResourceKind::EcsCluster,
        memory_observed: true,
        provisioned_memory_mib: 100,
        observed_memory_mib: 0,
        tasks_observed: true,
        minimum_maintained: true,
        desired_count: 10,
        minimum_count: 1,
        workload_active_periods: 0,
        oom_headroom_mib: 0,
        deployment_floor_tasks: 0,
        failover_floor_tasks: 0,
        scaling_floor_tasks: 0,
        observation_started_at_ms: 1_735_689_600_000,
        observation_ended_at_ms: 1_738_281_600_000,
        evidence_reference: fixture_evidence_reference(),
        age_days: 45,
        period: 17,
        protected: false,
    }
}

fn memory_input(subject: &str, reclaimable_mib: i128) -> ContainersInput {
    let provisioned = reclaimable_mib + reclaimable_mib / 3;
    let observed = reclaimable_mib / 3;
    ContainersInput {
        subject_id: subject.to_string(),
        account_id: "123456789012".to_string(),
        region: "us-east-1".to_string(),
        check: CheckId::UnderutilizedEcsMemory,
        evidence: service_ev(true, provisioned, observed, true, 1, 1, 0, 45),
    }
}

fn desired_input(subject: &str, excess_tasks: i128) -> ContainersInput {
    ContainersInput {
        subject_id: subject.to_string(),
        account_id: "123456789012".to_string(),
        region: "us-east-1".to_string(),
        check: CheckId::ExcessDesiredMinimum,
        evidence: service_ev(true, 100, 100, true, 1 + excess_tasks, 1, 0, 45),
    }
}

fn request(inputs: Vec<ContainersInput>, rates: ContainersRates) -> ContainersRequest {
    ContainersRequest {
        inputs,
        rates,
        policy: ContainersPolicy::default_policy(),
    }
}

#[test]
fn positive_memory_and_desired_isolate_their_ids() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    let mem = service_ev(true, 100, 25, true, 1, 1, 0, 45);
    assert_eq!(
        classify(CheckId::UnderutilizedEcsMemory, mem, policy, rates),
        Classification::Priced {
            monthly_savings: 75
        }
    );
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, mem, policy, rates),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    let des = service_ev(true, 100, 100, true, 3, 1, 0, 45);
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, des, policy, rates),
        Classification::Priced {
            monthly_savings: 20
        }
    );
    assert_eq!(
        classify(CheckId::UnderutilizedEcsMemory, des, policy, rates),
        Classification::NotEligible
    );
    assert_eq!(
        CheckId::UnderutilizedEcsMemory.as_str(),
        "containers.underutilized_ecs_memory"
    );
    assert_eq!(
        CheckId::ExcessDesiredMinimum.as_str(),
        "containers.excess_desired_minimum"
    );
    assert_eq!(
        CheckId::UnderutilizedEcsMemory.source_unit(),
        (
            "ecs:DescribeTaskDefinition+cloudwatch:GetMetricData",
            "MiB-month"
        )
    );
    assert_eq!(
        CheckId::ExcessDesiredMinimum.source_unit(),
        ("ecs:DescribeServices/ListTasks+schedule", "task-month")
    );
    assert_eq!(CheckId::UnderutilizedEcsMemory.signal().0, "EcsService");
    assert_eq!(CheckId::ExcessDesiredMinimum.signal().0, "EcsService");
}

#[test]
fn threshold_exact_and_either_side() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    let mem = service_ev(true, 100, 25, true, 1, 1, 0, 45);
    let des = |q: i128| service_ev(true, 100, 100, true, 1 + q, 1, 0, 45);
    let memory_at_threshold = ContainersPolicy {
        memory_threshold: 75,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            mem,
            memory_at_threshold,
            rates
        ),
        Classification::Priced {
            monthly_savings: 75
        }
    );
    let memory_below_threshold = ContainersPolicy {
        memory_threshold: 76,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            mem,
            memory_below_threshold,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 75 }
    );
    let memory_above_threshold = ContainersPolicy {
        memory_threshold: 74,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            mem,
            memory_above_threshold,
            rates
        ),
        Classification::Priced {
            monthly_savings: 75
        }
    );
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, des(2), policy, rates),
        Classification::Priced {
            monthly_savings: 20
        }
    );
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, des(1), policy, rates),
        Classification::BelowThreshold { monthly_cost: 10 }
    );
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, des(3), policy, rates),
        Classification::Priced {
            monthly_savings: 30
        }
    );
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
fn duplicate_evidence_is_one_item_per_subject_and_id() {
    let cases = [
        (
            CheckId::UnderutilizedEcsMemory,
            memory_input("svc-1", 10),
            memory_input("svc-1", 99),
        ),
        (
            CheckId::ExcessDesiredMinimum,
            desired_input("svc-1", 2),
            desired_input("svc-1", 3),
        ),
    ];
    for (check, first, conflicting) in cases {
        let identical = vec![first.clone(), first.clone()];
        let results = classify_batch(
            &identical,
            ContainersPolicy::default_policy(),
            ContainersRates::resolved(1, 10),
        );
        assert_eq!(results.len(), 1);
        assert!(results.first().is_some_and(|result| {
            result.check == check && matches!(result.classification, Classification::Priced { .. })
        }));

        let outcome = assess_containers(&request(
            vec![first, conflicting],
            ContainersRates::resolved(1, 10),
        ));
        assert!(!outcome.overflowed());
        let items = outcome.items();
        let publication = outcome.publication();
        let priced_total_monthly_savings = outcome
            .priced_total_monthly_savings()
            .expect("non-overflowed assessment has a total");
        assert_eq!(items.len(), 1);
        assert!(items.first().is_some_and(|item| {
            item.check == check
                && item.classification
                    == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        }));
        assert_eq!(priced_total_monthly_savings, 0);
        assert!(publication.is_empty());
    }
}

#[test]
fn protected_service_precedes_missing_observation() {
    let mut evidence = service_ev(false, 100, 90, true, 1, 1, 0, 45);
    evidence.protected = true;
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            evidence,
            ContainersPolicy::default_policy(),
            ContainersRates::resolved(1, 10),
        ),
        Classification::NotEligible,
    );
}

#[test]
fn missing_rate_is_not_assessed_with_no_savings() {
    let rates = ContainersRates {
        memory_per_mib_month: None,
        task_per_task_month: None,
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 100, 25, true, 1, 1, 0, 45),
            ContainersPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            service_ev(true, 100, 100, true, 3, 1, 0, 45),
            ContainersPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn incomplete_or_stale_observation_windows_are_not_assessed() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    for check in [
        CheckId::UnderutilizedEcsMemory,
        CheckId::ExcessDesiredMinimum,
    ] {
        let mut short_window = service_ev(true, 100, 25, true, 3, 1, 0, 45);
        short_window.observation_started_at_ms += 86_400_000;
        assert_eq!(
            classify(check, short_window, policy, rates),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );

        let mut stale_window = service_ev(true, 100, 25, true, 3, 1, 0, 45);
        stale_window.assessment_observed_at_ms += 2 * 86_400_000;
        assert_eq!(
            classify(check, stale_window, policy, rates),
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
    }
}

#[test]
fn desired_minimum_must_hold_throughout_the_complete_schedule() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    let mut dropped_below_minimum = service_ev(true, 100, 100, true, 3, 1, 0, 45);
    dropped_below_minimum.minimum_maintained = false;
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            dropped_below_minimum,
            policy,
            rates,
        ),
        Classification::NotEligible
    );

    let below_minimum = service_ev(true, 100, 100, true, 0, 1, 0, 45);
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, below_minimum, policy, rates,),
        Classification::NotEligible
    );
}

#[test]
fn zero_minimum_scale_to_zero_service_is_priced_on_full_desired_count() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            service_ev(true, 100, 100, true, 3, 0, 0, 30),
            policy,
            rates,
        ),
        Classification::Priced {
            monthly_savings: 30
        }
    );
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            service_ev(true, 100, 100, true, 3, -1, 0, 30),
            policy,
            rates,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn missing_observation_is_not_assessed() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(false, 100, 90, true, 1, 1, 0, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            service_ev(true, 100, 100, false, 3, 1, 0, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn active_counterexamples_are_not_eligible() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    assert_eq!(
        classify(CheckId::UnderutilizedEcsMemory, cluster_ev(), policy, rates),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, cluster_ev(), policy, rates),
        Classification::NotEligible
    );
    let mut protected = service_ev(true, 100, 0, true, 10, 1, 0, 45);
    protected.protected = true;
    assert_eq!(
        classify(CheckId::UnderutilizedEcsMemory, protected, policy, rates),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, protected, policy, rates),
        Classification::NotEligible
    );
    let near_miss = service_ev(true, 1000, 251, true, 1, 1, 0, 45);
    assert_eq!(
        classify(CheckId::UnderutilizedEcsMemory, near_miss, policy, rates),
        Classification::NotEligible
    );
    let exactly_25_percent = service_ev(true, 1000, 250, true, 1, 1, 0, 45);
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            exactly_25_percent,
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 750
        }
    );
    let one_active_period = service_ev(true, 100, 100, true, 3, 1, 1, 45);
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            one_active_period,
            policy,
            rates
        ),
        Classification::NotEligible
    );
}

#[test]
fn exclusions_suppress_pricing() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 1000, 250, true, 1, 1, 0, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 750
        }
    );
    let mut headroom = service_ev(true, 1000, 250, true, 1, 1, 0, 45);
    headroom.oom_headroom_mib = 745;
    assert_eq!(
        classify(CheckId::UnderutilizedEcsMemory, headroom, policy, rates),
        Classification::BelowThreshold { monthly_cost: 5 }
    );
    let mut fully_excluded = service_ev(true, 1000, 250, true, 1, 1, 0, 45);
    fully_excluded.oom_headroom_mib = 1000;
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            fully_excluded,
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
    let mut floored = service_ev(true, 100, 100, true, 6, 2, 0, 45);
    floored.scaling_floor_tasks = 5;
    assert_eq!(
        classify(CheckId::ExcessDesiredMinimum, floored, policy, rates),
        Classification::BelowThreshold { monthly_cost: 10 }
    );
    let mut floor_at_desired = service_ev(true, 100, 100, true, 6, 2, 0, 45);
    floor_at_desired.deployment_floor_tasks = 6;
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            floor_at_desired,
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 0 }
    );
}

#[test]
fn retention_blocks_guidance_including_adjacent_and_invalid() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 100, 25, true, 1, 1, 0, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 100, 25, true, 1, 1, 0, 30),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 75
        }
    );
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            service_ev(true, 100, 100, true, 3, 1, 0, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 100, 90, true, 1, 1, 0, -1),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let bad_policy = ContainersPolicy {
        retention_days: -1,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 100, 90, true, 1, 1, 0, 30),
            bad_policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
    let zero_policy = ContainersPolicy {
        retention_days: 0,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(false, 100, 25, true, 1, 1, 0, 0),
            zero_policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn negative_or_overflowing_quantities_are_invalid() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1, 10);
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, -1, 0, true, 1, 1, 0, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(
            CheckId::ExcessDesiredMinimum,
            service_ev(true, 100, 100, true, -1, 1, 0, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_rate = ContainersRates {
        memory_per_mib_month: Some(-2),
        task_per_task_month: Some(10),
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 100, 25, true, 1, 1, 0, 45),
            policy,
            negative_rate
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let huge = ContainersRates {
        memory_per_mib_month: Some(i128::MAX),
        task_per_task_month: Some(10),
    };
    assert_eq!(
        classify(
            CheckId::UnderutilizedEcsMemory,
            service_ev(true, 100, 25, true, 1, 1, 0, 45),
            policy,
            huge
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn consumer_publishes_only_priced_and_never_republishes_after_rejection() {
    let valid = assess_containers(&request(
        vec![memory_input("svc-1", 10), desired_input("svc-2", 2)],
        ContainersRates::resolved(1, 10),
    ));
    let items = valid.items();
    let publication = valid.publication();
    let total = valid.priced_total_monthly_savings().expect("valid total");
    assert_eq!(items.len(), 2);
    assert_eq!(publication.len(), 2);
    assert_eq!(total, 30);
    assert!(
        publication
            .iter()
            .all(|r| matches!(r.classification, Classification::Priced { .. }))
    );

    let rejected = assess_containers(&request(
        vec![memory_input("svc-1", 10), desired_input("svc-2", 2)],
        ContainersRates {
            memory_per_mib_month: None,
            task_per_task_month: None,
        },
    ));
    assert!(!rejected.overflowed());
    let next_items = rejected.items();
    let next_publication = rejected.publication();
    let next_total = rejected
        .priced_total_monthly_savings()
        .expect("valid total");
    assert_eq!(next_total, 0);
    assert!(next_publication.is_empty());
    assert!(
        next_items.iter().all(
            |r| r.classification == Classification::NotAssessed(NotAssessedReason::MissingRate)
        )
    );

    let mixed = assess_containers(&request(
        vec![
            memory_input("svc-1", 10),
            ContainersInput {
                subject_id: "svc-2".to_string(),
                account_id: "123456789012".to_string(),
                region: "us-east-1".to_string(),
                check: CheckId::UnderutilizedEcsMemory,
                evidence: service_ev(false, 100, 90, true, 1, 1, 0, 45),
            },
            desired_input("svc-3", 1),
        ],
        ContainersRates::resolved(1, 10),
    ));
    let mixed_publication = mixed.publication();
    let publication_total = mixed.priced_total_monthly_savings().expect("valid total");
    assert!(
        mixed_publication
            .first()
            .is_some_and(|item| item.subject_id == "svc-1")
    );
    assert_eq!(publication_total, 10);

    let large_quantity = i128::MAX / 2 + 1;
    let overflow_inputs = vec![
        ContainersInput {
            subject_id: "svc-1".to_string(),
            account_id: "123456789012".to_string(),
            region: "us-east-1".to_string(),
            check: CheckId::UnderutilizedEcsMemory,
            evidence: service_ev(true, large_quantity, 0, true, 1, 1, 0, 45),
        },
        ContainersInput {
            subject_id: "svc-2".to_string(),
            account_id: "123456789012".to_string(),
            region: "us-east-1".to_string(),
            check: CheckId::UnderutilizedEcsMemory,
            evidence: service_ev(true, large_quantity, 0, true, 1, 1, 0, 45),
        },
    ];
    let mut overflow_request = request(overflow_inputs, ContainersRates::resolved(1, 1));
    overflow_request.policy.memory_threshold = 1;
    let overflow = assess_containers(&overflow_request);
    assert!(overflow.overflowed());
}

mod bridge_tests {
    use super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
        SectionStatus, ViewBuilder,
    };
    use crate::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv};
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use crate::waste::wcontainers06::bridge::{
        ClassifiedSubject, ProjectionError, recommendation_input,
    };
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    const RULE_MEMORY: &[u8] = b"containers.underutilized_ecs_memory";
    const RULE_DESIRED: &[u8] = b"containers.excess_desired_minimum";
    const SUBJECT_SCOPE: &[u8] = b"aws/123456789012/us-east-1/AWS::ECS::Service/svc-1";
    const SUBJECT: &[u8] = b"svc-1";
    const WRONG_SUBJECT: &[u8] = b"svc-other";
    const WRONG_RESOURCE_SCOPE: &[u8] = b"aws/123456789012/us-east-1/AWS::ECS::Service/svc-other";

    fn resource_key() -> ResourceKey {
        resource_key_for("123456789012", "us-east-1", "svc-1")
    }

    fn resource_key_for(account: &str, region: &str, id: &str) -> ResourceKey {
        ResourceKey {
            account: AccountId::parse(account).expect("valid account"),
            region: Region::parse(region).expect("valid region"),
            kind: Kind::parse("AWS::ECS::Service").expect("valid kind"),
            id: ResourceId::parse(id).expect("valid id"),
        }
    }

    fn container_finding(rule: &[u8], period: u64) -> Finding {
        container_finding_for(rule, period, SUBJECT)
    }

    fn container_finding_with_reference(rule: &[u8], period: u64, reference: [u8; 32]) -> Finding {
        let context =
            EvidenceContext::known(Eligibility::Eligible, SUBJECT_SCOPE).expect("valid scope");
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
        })
        .expect("valid envelope");
        let evidence_source = if rule == RULE_DESIRED {
            CheckId::ExcessDesiredMinimum.finding_source()
        } else {
            CheckId::UnderutilizedEcsMemory.finding_source()
        };
        Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: rule,
            rule_version: b"1",
            subject_key: SUBJECT,
            evidence_source,
            evidence_reference: EvidenceReference::from_bytes(reference),
            period,
            envelope,
        })
        .expect("valid finding")
    }

    fn container_finding_for(rule: &[u8], period: u64, subject: &[u8]) -> Finding {
        let scope = if subject == WRONG_SUBJECT {
            WRONG_RESOURCE_SCOPE
        } else {
            SUBJECT_SCOPE
        };
        let context = EvidenceContext::known(Eligibility::Eligible, scope).expect("valid scope");
        container_finding_with_context(rule, period, subject, context)
    }

    fn unknown_scope_finding(rule: &[u8], period: u64) -> Finding {
        container_finding_with_context(
            rule,
            period,
            SUBJECT,
            EvidenceContext::unknown_scope(Eligibility::Eligible),
        )
    }

    fn wrong_resource_scope_finding(rule: &[u8], period: u64) -> Finding {
        let context = EvidenceContext::known(Eligibility::Eligible, WRONG_RESOURCE_SCOPE)
            .expect("valid but mismatched scope");
        container_finding_with_context(rule, period, SUBJECT, context)
    }

    fn container_finding_with_context(
        rule: &[u8],
        period: u64,
        subject: &[u8],
        context: EvidenceContext,
    ) -> Finding {
        let evidence_source = if rule == RULE_DESIRED {
            CheckId::ExcessDesiredMinimum.finding_source()
        } else {
            CheckId::UnderutilizedEcsMemory.finding_source()
        };
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context,
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
        })
        .expect("valid envelope");
        Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: rule,
            rule_version: b"1",
            subject_key: subject,
            evidence_source,
            evidence_reference: fixture_evidence_reference(),
            period,
            envelope,
        })
        .expect("valid finding")
    }

    fn replaced_view_without_current_finding<'a>(
        finding: &'a Finding,
        key: &'a ResourceKey,
        source: &'a [u8],
    ) -> crate::evidence::view::AssessmentView<'a> {
        let coverage = [ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let mut builder = ViewBuilder::new();
        builder
            .add_section(SectionInput {
                id: "containers",
                status: SectionStatus::Partial,
                findings: &[finding],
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
                source_links: &[(key, source)],
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            })
            .expect("initial section publishes");
        builder
            .replace_section(SectionInput {
                id: "containers",
                status: SectionStatus::Complete,
                findings: &[],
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
                source_links: &[(key, source)],
                scope_explanations: &[],
                observed_at_ms: 1_735_689_601_000,
            })
            .expect("replacement section publishes");
        builder.finish()
    }

    fn view_for<'a>(
        finding: &'a Finding,
        key: &'a ResourceKey,
        source: &'a [u8],
        _status: SectionStatus,
    ) -> crate::evidence::view::AssessmentView<'a> {
        let status = SectionStatus::Partial;
        let coverage = [ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let mut builder = ViewBuilder::new();
        builder
            .add_section(SectionInput {
                id: "containers",
                status,
                findings: &[finding],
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
                source_links: &[(key, source)],
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            })
            .expect("valid section");
        builder.finish()
    }

    fn safe_report<'a>(view: &crate::evidence::view::AssessmentView<'a>) -> ShareSafeReport<'a> {
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
        share_view(view, &policy).expect("valid share-safe report")
    }

    fn public_batch_report(
        assessment: &ContainersAssessment,
        view: &crate::evidence::view::AssessmentView<'_>,
    ) -> super::bridge::ContainersSavingsReport {
        let safe = safe_report(view);
        super::bridge::containers_savings_report(assessment, view, &safe)
            .expect("public batch consumer composes report")
    }

    fn view_for_two<'a>(
        first: &'a Finding,
        second: &'a Finding,
        key: &'a ResourceKey,
    ) -> crate::evidence::view::AssessmentView<'a> {
        let first_source = first.evidence_source();
        let second_source = second.evidence_source();
        let first_coverage = [ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            first_source,
        )];
        let second_coverage = [ResourceCoverageEvidence::new(
            key,
            Eligibility::Eligible,
            true,
            second_source,
        )];
        let first_links = [(key, first_source)];
        let second_links = [(key, second_source)];
        let empty_scopes: [crate::evidence::view::ScopeOutcomeEvidence<'_>; 0] = [];
        let empty_explanations: [crate::evidence::view::ScopeExplanation<'_>; 0] = [];
        let mut builder = ViewBuilder::new();
        builder
            .add_section(SectionInput {
                id: "containers-memory",
                status: SectionStatus::Partial,
                findings: core::slice::from_ref(&first),
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &first_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &empty_scopes,
                source_links: &first_links,
                scope_explanations: &empty_explanations,
                observed_at_ms: 1_735_689_600_000,
            })
            .expect("valid memory section");
        builder
            .add_section(SectionInput {
                id: "containers-desired",
                status: SectionStatus::Partial,
                findings: core::slice::from_ref(&second),
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &second_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &empty_scopes,
                source_links: &second_links,
                scope_explanations: &empty_explanations,
                observed_at_ms: 1_735_689_600_000,
            })
            .expect("valid desired-minimum section");
        builder.finish()
    }

    fn memory_assessment() -> ContainersAssessment {
        assess_containers(&request(
            vec![memory_input("svc-1", 10)],
            ContainersRates::resolved(1, 10),
        ))
    }

    fn only_item(assessment: &ContainersAssessment) -> &ContainersResult {
        assert!(!assessment.overflowed(), "unexpected assessment overflow");
        assert_eq!(assessment.items().len(), 1);
        assessment.items().first().expect("one assessed item")
    }

    fn project(assessment: &ContainersAssessment, check: CheckId, amount: Option<&str>) -> String {
        let finding = container_finding(check.as_str().as_bytes(), 17);
        project_finding(assessment, &finding, amount)
    }

    fn project_finding(
        assessment: &ContainersAssessment,
        finding: &Finding,
        amount: Option<&str>,
    ) -> String {
        project_finding_for_key(assessment, finding, &resource_key(), amount)
    }

    fn project_finding_for_key(
        assessment: &ContainersAssessment,
        finding: &Finding,
        key: &ResourceKey,
        amount: Option<&str>,
    ) -> String {
        let source = finding.evidence_source();
        let view = view_for(finding, key, source, SectionStatus::Complete);
        let binding = view.findings().next().expect("section exposes its finding");
        let recommendation = match ClassifiedSubject::from_publication(assessment, binding) {
            Some(subject) => {
                recommendation_input(binding, &subject, amount, "USD", BillingPeriod::Monthly)
                    .expect("published result projects or is explicitly unpriced")
            }
            None => None,
        };
        let recommendations: Vec<_> = recommendation.into_iter().collect();
        let safe = safe_report(&view);
        encode_savings_csv(&view, &safe, &recommendations).expect("csv encodes")
    }

    fn deployed_cases() -> [(CheckId, ContainersInput, i128, &'static str); 2] {
        [
            (
                CheckId::UnderutilizedEcsMemory,
                memory_input("svc-1", 10),
                10,
                "0.10",
            ),
            (
                CheckId::ExcessDesiredMinimum,
                desired_input("svc-1", 2),
                20,
                "0.20",
            ),
        ]
    }

    #[test]
    fn deployed_examples_project_valid_rejected_then_recovered_per_id() {
        for (check, mut input, savings, amount) in deployed_cases() {
            if check == CheckId::ExcessDesiredMinimum {
                input.evidence.age_days = 30;
            }
            let evidence = input.evidence;
            let valid = assess_containers(&request(
                vec![input.clone()],
                ContainersRates::resolved(1, 10),
            ));
            assert_eq!(valid.publication().len(), 1);
            let published = valid.publication().first().expect("one published item");
            assert_eq!(published.check, check);
            assert_eq!(published.evidence, evidence);
            assert_eq!(
                published.classification,
                Classification::Priced {
                    monthly_savings: savings
                }
            );
            let expected =
                format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n");
            assert_eq!(project(&valid, check, Some(amount)), expected);

            let mut rejected_input = input.clone();
            match check {
                CheckId::UnderutilizedEcsMemory => {
                    rejected_input.evidence.memory_observed = false;
                }
                CheckId::ExcessDesiredMinimum => {
                    rejected_input.evidence.tasks_observed = false;
                }
            }
            let rejected = assess_containers(&request(
                vec![rejected_input],
                ContainersRates::resolved(1, 10),
            ));
            assert!(!rejected.overflowed());
            assert_eq!(rejected.priced_total_monthly_savings(), Some(0));
            assert!(rejected.publication().is_empty());
            let unknown = only_item(&rejected);
            assert_eq!(unknown.check, check);
            assert_eq!(
                unknown.classification,
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
            assert_eq!(project(&rejected, check, None), SAVINGS_CSV_HEADER);

            let recovered =
                assess_containers(&request(vec![input], ContainersRates::resolved(1, 10)));
            assert_eq!(project(&recovered, check, Some(amount)), expected);

            let wrong_finding = container_finding_for(check.as_str().as_bytes(), 17, WRONG_SUBJECT);
            let wrong_key = resource_key_for("123456789012", "us-east-1", "svc-other");
            let wrong_view = view_for(
                &wrong_finding,
                &wrong_key,
                wrong_finding.evidence_source(),
                SectionStatus::Complete,
            );
            let wrong_binding = wrong_view.findings().next().expect("view binds finding");
            assert!(ClassifiedSubject::from_publication(&recovered, wrong_binding).is_none());
            assert_eq!(
                project_finding_for_key(&recovered, &wrong_finding, &wrong_key, Some(amount)),
                SAVINGS_CSV_HEADER
            );
            assert_eq!(project(&recovered, check, Some(amount)), expected);
        }
    }

    #[test]
    fn unknown_scope_blocks_publication_and_known_scope_recovers() {
        let assessment = memory_assessment();
        let key = resource_key();
        let unknown_finding = unknown_scope_finding(RULE_MEMORY, 17);
        let unknown_view = view_for(
            &unknown_finding,
            &key,
            unknown_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let unknown_binding = unknown_view.findings().next().expect("view binds finding");
        assert!(ClassifiedSubject::from_publication(&assessment, unknown_binding).is_none());
        assert_eq!(
            project_finding(&assessment, &unknown_finding, Some("0.10")),
            SAVINGS_CSV_HEADER
        );

        let known_finding = container_finding(RULE_MEMORY, 17);
        assert_eq!(
            project_finding(&assessment, &known_finding, Some("0.10")),
            format!("{SAVINGS_CSV_HEADER}123456789012,0.10,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn public_batch_withholds_unknown_scope_and_recovers_each_id() {
        for (check, mut input, _, _) in deployed_cases() {
            if check == CheckId::ExcessDesiredMinimum {
                input.evidence.age_days = 30;
            }
            let expected_evidence = input.evidence;
            let assessment =
                assess_containers(&request(vec![input], ContainersRates::unresolved()));
            let finding = container_finding(check.as_str().as_bytes(), 17);
            let key = resource_key();
            let view = view_for(
                &finding,
                &key,
                finding.evidence_source(),
                SectionStatus::Complete,
            );
            let accepted = public_batch_report(&assessment, &view);
            let expected_csv = format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n");
            assert_eq!(accepted.csv(), expected_csv);
            assert_eq!(accepted.unpriced().len(), 1);
            assert_eq!(accepted.unpriced()[0].check(), check);
            assert_eq!(accepted.unpriced()[0].subject_id(), "svc-1");
            assert_eq!(
                accepted.unpriced()[0].reason(),
                NotAssessedReason::MissingRate
            );
            assert!(accepted.unknown_scope().is_empty());
            let item = only_item(&assessment);
            assert_eq!(item.check, check);
            assert_eq!(item.subject_id, "svc-1");
            assert_eq!(item.evidence, expected_evidence);

            let unknown = unknown_scope_finding(check.as_str().as_bytes(), 17);
            let unknown_view = view_for(
                &unknown,
                &key,
                unknown.evidence_source(),
                SectionStatus::Complete,
            );
            let rejected = public_batch_report(&assessment, &unknown_view);
            assert!(rejected.unpriced().is_empty());
            assert_eq!(rejected.unknown_scope().len(), 1);
            assert_eq!(rejected.unknown_scope()[0].check(), check);
            assert_eq!(rejected.unknown_scope()[0].subject_id(), "svc-1");
            assert_eq!(rejected.csv(), SAVINGS_CSV_HEADER);

            let recovered = public_batch_report(&assessment, &view);
            assert_eq!(recovered, accepted);
            assert_eq!(recovered.csv(), expected_csv);
        }
    }

    proptest::proptest! {
        #![proptest_config(proptest::test_runner::Config {
            cases: 24,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0xC06_2026),
            ..proptest::test_runner::Config::default()
        })]

        #[test]
        fn bounded_ecs_arithmetic_and_duplicate_inputs_preserve_public_id_rows(
            memory_mib in 1i128..=64,
            excess_tasks in 1i128..=8,
            duplicate_count in 1usize..=4,
        ) {
            let memory = memory_input("svc-1", memory_mib);
            let mut desired = desired_input("svc-1", excess_tasks);
            desired.evidence.age_days = 30;

            let expected_memory = if memory_mib >= 10 {
                Classification::Priced { monthly_savings: memory_mib }
            } else {
                Classification::BelowThreshold { monthly_cost: memory_mib }
            };
            let desired_cost = excess_tasks * 10;
            let expected_desired = if desired_cost >= 20 {
                Classification::Priced { monthly_savings: desired_cost }
            } else {
                Classification::BelowThreshold { monthly_cost: desired_cost }
            };

            let mut resolved_inputs = Vec::with_capacity(duplicate_count * 2);
            for _ in 0..duplicate_count {
                resolved_inputs.push(memory.clone());
                resolved_inputs.push(desired.clone());
            }
            let classified = assess_containers(&request(
                resolved_inputs,
                ContainersRates::resolved(1, 10),
            ));
            proptest::prop_assert_eq!(classified.items().len(), 2);
            let classifications: Vec<_> = classified
                .items()
                .iter()
                .map(|item| (item.check, item.classification))
                .collect();
            proptest::prop_assert_eq!(
                classifications,
                vec![
                    (CheckId::UnderutilizedEcsMemory, expected_memory),
                    (CheckId::ExcessDesiredMinimum, expected_desired),
                ]
            );
            proptest::prop_assert_eq!(
                classified
                    .items()
                    .iter()
                    .find(|item| item.check == CheckId::ExcessDesiredMinimum)
                    .map(|item| item.evidence.age_days),
                Some(30)
            );
            let expected_total = match expected_memory {
                Classification::Priced { monthly_savings } => monthly_savings,
                _ => 0,
            } + match expected_desired {
                Classification::Priced { monthly_savings } => monthly_savings,
                _ => 0,
            };
            proptest::prop_assert_eq!(
                classified.publication().len(),
                (if memory_mib >= 10 { 1 } else { 0 })
                    + (if desired_cost >= 20 { 1 } else { 0 })
            );
            proptest::prop_assert_eq!(
                classified.priced_total_monthly_savings(),
                Some(expected_total)
            );
            let expected_memory_csv = if memory_mib >= 10 {
                format!("{SAVINGS_CSV_HEADER}123456789012,0.{memory_mib:02},USD,monthly,known\r\n")
            } else {
                SAVINGS_CSV_HEADER.to_string()
            };
            let expected_desired_csv = if desired_cost >= 20 {
                format!("{SAVINGS_CSV_HEADER}123456789012,0.{desired_cost:02},USD,monthly,known\r\n")
            } else {
                SAVINGS_CSV_HEADER.to_string()
            };
            proptest::prop_assert_eq!(
                project(
                    &classified,
                    CheckId::UnderutilizedEcsMemory,
                    Some(&format!("0.{memory_mib:02}"))
                ),
                expected_memory_csv
            );
            proptest::prop_assert_eq!(
                project(
                    &classified,
                    CheckId::ExcessDesiredMinimum,
                    Some(&format!("0.{desired_cost:02}"))
                ),
                expected_desired_csv
            );

            let mut unresolved_inputs = Vec::with_capacity(duplicate_count * 2);
            for _ in 0..duplicate_count {
                unresolved_inputs.push(memory.clone());
                unresolved_inputs.push(desired.clone());
            }
            let unresolved = assess_containers(&request(
                unresolved_inputs,
                ContainersRates::unresolved(),
            ));
            let memory_finding = container_finding(RULE_MEMORY, 17);
            let desired_finding = container_finding(RULE_DESIRED, 17);
            let key = resource_key();
            let view = view_for_two(&memory_finding, &desired_finding, &key);
            let report = public_batch_report(&unresolved, &view);
            proptest::prop_assert_eq!(report.unpriced().len(), 2);
            proptest::prop_assert_eq!(
                report
                    .unpriced()
                    .iter()
                    .map(UnpricedContainersFinding::check)
                    .collect::<Vec<_>>(),
                vec![
                    CheckId::UnderutilizedEcsMemory,
                    CheckId::ExcessDesiredMinimum,
                ]
            );
            let only_expected_unpriced = report.unpriced().iter().all(|finding| {
                finding.subject_id() == "svc-1"
                    && finding.reason() == NotAssessedReason::MissingRate
            });
            proptest::prop_assert!(only_expected_unpriced);
            proptest::prop_assert_eq!(
                report.csv(),
                format!(
                    "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n123456789012,,USD,monthly,unknown\r\n"
                )
            );
            proptest::prop_assert!(report.unknown_scope().is_empty());

            let mut conflicting_memory = memory.clone();
            conflicting_memory.evidence.period = 18;
            let conflicting = assess_containers(&request(
                vec![conflicting_memory, memory, desired],
                ContainersRates::unresolved(),
            ));
            proptest::prop_assert_eq!(conflicting.items().len(), 2);
            let conflicting_classifications: Vec<_> = conflicting
                .items()
                .iter()
                .map(|item| (item.check, item.classification))
                .collect();
            proptest::prop_assert_eq!(
                conflicting_classifications,
                vec![
                    (
                        CheckId::UnderutilizedEcsMemory,
                        Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
                    ),
                    (
                        CheckId::ExcessDesiredMinimum,
                        Classification::NotAssessed(NotAssessedReason::MissingRate),
                    ),
                ]
            );
            let conflict_report = public_batch_report(&conflicting, &view);
            proptest::prop_assert_eq!(conflict_report.unpriced().len(), 1);
            proptest::prop_assert_eq!(
                conflict_report
                    .unpriced()
                    .iter()
                    .map(UnpricedContainersFinding::check)
                    .collect::<Vec<_>>(),
                vec![CheckId::ExcessDesiredMinimum]
            );
            proptest::prop_assert_eq!(
                conflict_report.csv(),
                format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
            );
        }
    }
    #[test]
    fn public_batch_reports_both_ids_without_inventing_rates_at_age_boundary() {
        let memory = memory_input("svc-1", 10);
        let mut desired = desired_input("svc-1", 2);
        desired.evidence.age_days = 30;
        let memory_evidence = memory.evidence;
        let desired_evidence = desired.evidence;
        let assessment = assess_containers(&request(
            vec![memory, desired],
            ContainersRates::unresolved(),
        ));
        let memory_finding = container_finding(RULE_MEMORY, 17);
        let desired_finding = container_finding(RULE_DESIRED, 17);
        let key = resource_key();
        let view = view_for_two(&memory_finding, &desired_finding, &key);
        let report = public_batch_report(&assessment, &view);

        assert_eq!(report.unpriced().len(), 2);
        assert_eq!(
            report.unpriced()[0].check(),
            CheckId::UnderutilizedEcsMemory
        );
        assert_eq!(report.unpriced()[1].check(), CheckId::ExcessDesiredMinimum);
        assert!(
            report
                .unpriced()
                .iter()
                .all(|item| item.subject_id() == "svc-1")
        );
        assert!(
            report
                .unpriced()
                .iter()
                .all(|item| item.reason() == NotAssessedReason::MissingRate)
        );
        assert_eq!(
            report.csv(),
            format!(
                "{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n123456789012,,USD,monthly,unknown\r\n"
            )
        );
        assert!(report.unknown_scope().is_empty());
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.items().len(), 2);
        assert_eq!(assessment.items()[0].check, CheckId::UnderutilizedEcsMemory);
        assert_eq!(assessment.items()[0].subject_id, "svc-1");
        assert_eq!(assessment.items()[0].evidence, memory_evidence);
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(assessment.items()[1].check, CheckId::ExcessDesiredMinimum);
        assert_eq!(assessment.items()[1].subject_id, "svc-1");
        assert_eq!(assessment.items()[1].evidence, desired_evidence);
        assert_eq!(
            assessment.items()[1].classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(assessment.items()[1].evidence.age_days, 30);
    }

    #[test]
    fn public_batch_rejects_missing_observation_after_success_and_recovers_each_id() {
        for (check, input, _, _) in deployed_cases() {
            let accepted_assessment =
                assess_containers(&request(vec![input.clone()], ContainersRates::unresolved()));
            let finding = container_finding(check.as_str().as_bytes(), 17);
            let key = resource_key();
            let valid_view = view_for(
                &finding,
                &key,
                finding.evidence_source(),
                SectionStatus::Complete,
            );
            let accepted = public_batch_report(&accepted_assessment, &valid_view);
            let expected = format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n");
            assert_eq!(accepted.csv(), expected);
            assert_eq!(accepted.unpriced().len(), 1);
            assert_eq!(accepted.unpriced()[0].check(), check);
            assert_eq!(accepted.unpriced()[0].subject_id(), "svc-1");
            assert_eq!(
                accepted.unpriced()[0].reason(),
                NotAssessedReason::MissingRate
            );

            let mut adverse_input = input;
            match check {
                CheckId::UnderutilizedEcsMemory => {
                    adverse_input.evidence.memory_observed = false;
                }
                CheckId::ExcessDesiredMinimum => {
                    adverse_input.evidence.tasks_observed = false;
                }
            }
            let adverse_assessment =
                assess_containers(&request(vec![adverse_input], ContainersRates::unresolved()));
            let adverse = public_batch_report(&adverse_assessment, &valid_view);
            assert_eq!(adverse.csv(), SAVINGS_CSV_HEADER);
            assert!(adverse.unpriced().is_empty());
            assert!(adverse.unknown_scope().is_empty());
            let item = only_item(&adverse_assessment);
            assert_eq!(item.check, check);
            assert_eq!(
                item.classification,
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );

            let recovered = public_batch_report(&accepted_assessment, &valid_view);
            assert_eq!(recovered, accepted);
            assert_eq!(recovered.csv(), expected);
            assert!(accepted_assessment.publication().is_empty());
            assert_eq!(accepted_assessment.items().len(), 1);
            assert_eq!(accepted_assessment.items()[0].check, check);
            assert_eq!(
                accepted_assessment.items()[0].classification,
                Classification::NotAssessed(NotAssessedReason::MissingRate)
            );
        }
    }

    #[test]
    fn same_service_check_across_periods_fails_closed_to_one_item() {
        let earlier = memory_input("svc-1", 10);
        let mut later = earlier.clone();
        later.evidence.period = 18;
        let assessment = assess_containers(&request(
            vec![earlier, later],
            ContainersRates::resolved(1, 10),
        ));
        assert!(!assessment.overflowed());
        assert_eq!(assessment.items().len(), 1);
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), Some(0));
        assert_eq!(
            assessment.items()[0].classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }

    #[test]
    fn public_batch_consumer_withholds_cross_period_conflict_once() {
        let first = memory_input("svc-1", 10);
        let mut second = first.clone();
        second.evidence.period = 18;
        let assessment = assess_containers(&request(
            vec![first, second],
            ContainersRates::resolved(1, 10),
        ));
        assert!(!assessment.overflowed());
        assert_eq!(assessment.items().len(), 1);
        assert!(assessment.publication().is_empty());
        assert_eq!(
            only_item(&assessment).classification,
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        let first_finding = container_finding(RULE_MEMORY, 17);
        let key = resource_key();
        let first_view = view_for(
            &first_finding,
            &key,
            first_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let first_report = public_batch_report(&assessment, &first_view);
        assert_eq!(first_report.csv(), SAVINGS_CSV_HEADER);
        assert!(first_report.unpriced().is_empty());
        assert!(first_report.unknown_scope().is_empty());

        for period in [17, 18] {
            let finding = container_finding(RULE_MEMORY, period);
            assert_eq!(
                project_finding(&assessment, &finding, Some("0.10")),
                SAVINGS_CSV_HEADER
            );
        }
        let finding = container_finding(RULE_DESIRED, 18);
        let next_key = resource_key();
        assert_eq!(
            project_finding(&assessment, &finding, Some("0.20")),
            SAVINGS_CSV_HEADER
        );
        let view = view_for(
            &finding,
            &next_key,
            finding.evidence_source(),
            SectionStatus::Complete,
        );
        let report = public_batch_report(&assessment, &view);
        assert_eq!(report.csv(), SAVINGS_CSV_HEADER);
        assert!(report.unpriced().is_empty());
        assert!(report.unknown_scope().is_empty());
    }

    #[test]
    fn public_batch_consumer_binds_period_and_recovers_matching_evidence() {
        let mut input = memory_input("svc-1", 10);
        input.evidence.period = 18;
        let assessment = assess_containers(&request(vec![input], ContainersRates::unresolved()));
        assert_eq!(only_item(&assessment).period, 18);
        assert_eq!(only_item(&assessment).evidence.period, 18);
        let key = resource_key();
        let mismatched_finding = container_finding(RULE_MEMORY, 17);
        let mismatched_view = view_for(
            &mismatched_finding,
            &key,
            mismatched_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let mismatched_binding = mismatched_view
            .findings()
            .next()
            .expect("view binds period-mismatched finding");
        assert!(ClassifiedSubject::from_publication(&assessment, mismatched_binding).is_none());
        let rejected = public_batch_report(&assessment, &mismatched_view);
        assert!(rejected.unpriced().is_empty());
        assert!(rejected.unknown_scope().is_empty());
        assert_eq!(rejected.csv(), SAVINGS_CSV_HEADER);

        let matching_finding = container_finding(RULE_MEMORY, 18);
        let matching_view = view_for(
            &matching_finding,
            &key,
            matching_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let matching_binding = matching_view
            .findings()
            .next()
            .expect("view binds matching finding");
        assert!(ClassifiedSubject::from_publication(&assessment, matching_binding).is_none());
        let recovered = public_batch_report(&assessment, &matching_view);
        assert_eq!(
            recovered.csv(),
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
        );
        assert_eq!(recovered.unpriced().len(), 1);
        assert_eq!(
            recovered.unpriced()[0].check(),
            CheckId::UnderutilizedEcsMemory
        );
        assert_eq!(recovered.unpriced()[0].subject_id(), "svc-1");
        assert_eq!(
            recovered.unpriced()[0].reason(),
            NotAssessedReason::MissingRate
        );
        assert!(recovered.unknown_scope().is_empty());
    }

    #[test]
    fn assessment_publication_is_read_only_and_rejects_foreign_evidence() {
        let assessment = memory_assessment();
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(assessment.priced_total_monthly_savings(), Some(10));
        assert!(!assessment.overflowed());

        let key = resource_key();
        let forged_reference = container_finding_with_reference(RULE_MEMORY, 17, [30; 32]);
        let view = view_for(
            &forged_reference,
            &key,
            forged_reference.evidence_source(),
            SectionStatus::Complete,
        );
        assert_eq!(
            public_batch_report(&assessment, &view).csv(),
            SAVINGS_CSV_HEADER
        );
    }

    #[test]
    fn public_bridge_rejects_a_different_evidence_reference_for_the_same_period() {
        let assessment = assess_containers(&request(
            vec![memory_input("svc-1", 10)],
            ContainersRates::unresolved(),
        ));
        let key = resource_key();
        let mismatched = container_finding_with_reference(RULE_MEMORY, 17, [30; 32]);
        let mismatched_view = view_for(
            &mismatched,
            &key,
            mismatched.evidence_source(),
            SectionStatus::Complete,
        );
        let binding = mismatched_view
            .findings()
            .next()
            .expect("finding is in view");
        assert!(ClassifiedSubject::from_publication(&assessment, binding).is_none());
        assert_eq!(
            public_batch_report(&assessment, &mismatched_view).csv(),
            SAVINGS_CSV_HEADER
        );

        let matching = container_finding(RULE_MEMORY, 17);
        let matching_view = view_for(
            &matching,
            &key,
            matching.evidence_source(),
            SectionStatus::Complete,
        );
        let matching_binding = matching_view
            .findings()
            .next()
            .expect("matching finding in view");
        assert!(ClassifiedSubject::from_publication(&assessment, matching_binding).is_none());
        let recovered = public_batch_report(&assessment, &matching_view);
        assert_eq!(
            recovered.csv(),
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
        );
        assert_eq!(recovered.unpriced().len(), 1);
        assert_eq!(
            recovered.unpriced()[0].check(),
            CheckId::UnderutilizedEcsMemory
        );
        assert_eq!(recovered.unpriced()[0].subject_id(), "svc-1");
        assert_eq!(
            recovered.unpriced()[0].reason(),
            NotAssessedReason::MissingRate
        );
    }

    #[test]
    fn public_batch_consumer_does_not_use_retired_findings() {
        let assessment = assess_containers(&request(
            vec![memory_input("svc-1", 10)],
            ContainersRates::unresolved(),
        ));
        let finding = container_finding(RULE_MEMORY, 17);
        let key = resource_key();
        let view = replaced_view_without_current_finding(&finding, &key, finding.evidence_source());
        assert!(
            view.sections()
                .iter()
                .all(|section| section.findings().is_empty())
        );
        assert_eq!(view.historical_sections().len(), 1);
        assert_eq!(view.historical_sections()[0].findings().len(), 1);

        let report = public_batch_report(&assessment, &view);
        assert!(report.unpriced().is_empty());
        assert!(report.unknown_scope().is_empty());
        assert_eq!(report.csv(), SAVINGS_CSV_HEADER);
    }

    #[test]
    fn public_batch_consumer_emits_only_missing_rate_unknown_coverage_and_recovers_scope() {
        for (check, input, _, _) in deployed_cases() {
            let assessment =
                assess_containers(&request(vec![input], ContainersRates::unresolved()));
            let finding = container_finding(check.as_str().as_bytes(), 17);
            let key = resource_key();
            let view = view_for(
                &finding,
                &key,
                finding.evidence_source(),
                SectionStatus::Complete,
            );
            let report = public_batch_report(&assessment, &view);
            assert_eq!(report.unpriced().len(), 1);
            assert_eq!(report.unpriced()[0].check(), check);
            assert_eq!(report.unpriced()[0].subject_id(), "svc-1");
            assert_eq!(
                report.unpriced()[0].reason(),
                NotAssessedReason::MissingRate
            );
            assert_eq!(
                report.csv(),
                format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
            );

            let unknown = unknown_scope_finding(check.as_str().as_bytes(), 17);
            let unknown_view = view_for(
                &unknown,
                &key,
                unknown.evidence_source(),
                SectionStatus::Complete,
            );
            let rejected = public_batch_report(&assessment, &unknown_view);
            assert!(rejected.unpriced().is_empty());
            assert_eq!(rejected.unknown_scope().len(), 1);
            assert_eq!(rejected.unknown_scope()[0].check(), check);
            assert_eq!(rejected.unknown_scope()[0].subject_id(), "svc-1");
            assert_eq!(rejected.csv(), SAVINGS_CSV_HEADER);

            let recovered = public_batch_report(&assessment, &view);
            assert_eq!(recovered, report);
            assert_eq!(recovered.csv(), report.csv());
        }
    }

    #[test]
    fn unpublished_classifications_have_no_csv_projection() {
        let below = assess_containers(&request(
            vec![memory_input("svc-1", 9)],
            ContainersRates::resolved(1, 10),
        ));
        let missing_rate = assess_containers(&request(
            vec![memory_input("svc-1", 10)],
            ContainersRates {
                memory_per_mib_month: None,
                task_per_task_month: None,
            },
        ));
        let cases = [
            (below, Classification::BelowThreshold { monthly_cost: 9 }),
            (
                missing_rate,
                Classification::NotAssessed(NotAssessedReason::MissingRate),
            ),
        ];
        for (assessment, expected) in cases {
            assert_eq!(only_item(&assessment).classification, expected);
            let finding = container_finding(RULE_MEMORY, 17);
            let key = resource_key();
            let source = finding.evidence_source();
            let view = view_for(&finding, &key, source, SectionStatus::Complete);
            let binding = view.findings().next().expect("view binds finding");
            assert!(ClassifiedSubject::from_publication(&assessment, binding).is_none());
            assert_eq!(
                project(&assessment, CheckId::UnderutilizedEcsMemory, Some("0.10")),
                SAVINGS_CSV_HEADER
            );
        }
    }

    #[test]
    fn active_counterexamples_publish_no_csv_row_for_either_id() {
        for (check, mut input, _, _) in deployed_cases() {
            input.evidence.protected = true;
            let rejected =
                assess_containers(&request(vec![input], ContainersRates::resolved(1, 10)));
            assert!(!rejected.overflowed());
            assert_eq!(rejected.priced_total_monthly_savings(), Some(0));
            assert!(rejected.publication().is_empty());
            let item = only_item(&rejected);
            assert_eq!(item.check, check);
            assert_eq!(item.classification, Classification::NotEligible);
            assert_eq!(project(&rejected, check, None), SAVINGS_CSV_HEADER);
        }
    }

    #[test]
    fn overflow_items_cannot_project_and_valid_assessment_recovers() {
        let large_quantity = i128::MAX / 2 + 1;
        let overflow_inputs = vec![
            ContainersInput {
                subject_id: "svc-1".to_string(),
                account_id: "123456789012".to_string(),
                region: "us-east-1".to_string(),
                check: CheckId::UnderutilizedEcsMemory,
                evidence: service_ev(true, large_quantity, 0, true, 1, 1, 0, 45),
            },
            ContainersInput {
                subject_id: "svc-2".to_string(),
                account_id: "123456789012".to_string(),
                region: "us-east-1".to_string(),
                check: CheckId::UnderutilizedEcsMemory,
                evidence: service_ev(true, large_quantity, 0, true, 1, 1, 0, 45),
            },
        ];
        let mut overflow_request = request(overflow_inputs, ContainersRates::resolved(1, 1));
        overflow_request.policy.memory_threshold = 1;
        let overflow = assess_containers(&overflow_request);
        assert!(
            overflow.overflowed(),
            "two priced inputs must overflow their aggregate"
        );
        let items = overflow.items();
        assert_eq!(items.len(), 2);
        assert!(
            items
                .iter()
                .all(|item| matches!(item.classification, Classification::Priced { .. }))
        );
        let finding = container_finding(RULE_MEMORY, 17);
        let key = resource_key();
        let source = finding.evidence_source();
        let view = view_for(&finding, &key, source, SectionStatus::Complete);
        let binding = view.findings().next().expect("view binds finding");
        assert!(ClassifiedSubject::from_publication(&overflow, binding).is_none());
        assert_eq!(
            project(&overflow, CheckId::UnderutilizedEcsMemory, Some("0.10")),
            SAVINGS_CSV_HEADER
        );

        let recovered = memory_assessment();
        assert_eq!(
            project(&recovered, CheckId::UnderutilizedEcsMemory, Some("0.10")),
            format!("{SAVINGS_CSV_HEADER}123456789012,0.10,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn provenance_mismatches_are_rejected_before_projection() {
        let assessment = memory_assessment();
        let finding = container_finding(RULE_MEMORY, 17);
        let key = resource_key();
        let source = finding.evidence_source();
        let view = view_for(&finding, &key, source, SectionStatus::Complete);
        let binding = view.findings().next().expect("section exposes its finding");
        let subject = ClassifiedSubject::from_publication(&assessment, binding)
            .expect("memory assessment publishes the finding identity");

        let wrong_finding = container_finding(RULE_DESIRED, 17);
        let wrong_view = view_for(
            &wrong_finding,
            &key,
            wrong_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let wrong_binding = wrong_view
            .findings()
            .next()
            .expect("section exposes its finding");
        assert!(ClassifiedSubject::from_publication(&assessment, wrong_binding).is_none());
        assert_eq!(
            project_finding(&assessment, &wrong_finding, Some("0.10")),
            SAVINGS_CSV_HEADER
        );
        let wrong_scope_finding = wrong_resource_scope_finding(RULE_MEMORY, 17);
        let wrong_scope_view = view_for(
            &wrong_scope_finding,
            &key,
            wrong_scope_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let wrong_scope_binding = wrong_scope_view
            .findings()
            .next()
            .expect("view binds finding");
        assert!(ClassifiedSubject::from_publication(&assessment, wrong_scope_binding).is_none());
        assert_eq!(
            project_finding(&assessment, &wrong_scope_finding, Some("0.10")),
            SAVINGS_CSV_HEADER
        );
        let unknown_finding = unknown_scope_finding(RULE_MEMORY, 17);
        let unknown_view = view_for(
            &unknown_finding,
            &key,
            unknown_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let unknown_binding = unknown_view.findings().next().expect("view binds finding");
        assert!(ClassifiedSubject::from_publication(&assessment, unknown_binding).is_none());
        assert_eq!(
            project_finding_for_key(&assessment, &unknown_finding, &key, Some("0.10")),
            SAVINGS_CSV_HEADER
        );
        let recovered = container_finding(RULE_MEMORY, 17);
        assert_eq!(
            project_finding(&assessment, &recovered, Some("0.10")),
            format!("{SAVINGS_CSV_HEADER}123456789012,0.10,USD,monthly,known\r\n")
        );
        let next_wrong_binding = wrong_view
            .findings()
            .next()
            .expect("section exposes its finding");
        let foreign_account_key = resource_key_for("999999999999", "us-east-1", "svc-1");
        let foreign_account_view = view_for(
            &finding,
            &foreign_account_key,
            finding.evidence_source(),
            SectionStatus::Complete,
        );
        let foreign_account_binding = foreign_account_view
            .findings()
            .next()
            .expect("section exposes its finding");
        assert!(
            ClassifiedSubject::from_publication(&assessment, foreign_account_binding).is_none()
        );
        assert_eq!(
            project_finding_for_key(&assessment, &finding, &foreign_account_key, Some("0.10"),),
            SAVINGS_CSV_HEADER
        );
        assert!(matches!(
            recommendation_input(
                foreign_account_binding,
                &subject,
                Some("0.10"),
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(ProjectionError::SubjectMismatch)
        ));

        let foreign_region_key = resource_key_for("123456789012", "us-west-2", "svc-1");
        let foreign_region_view = view_for(
            &finding,
            &foreign_region_key,
            finding.evidence_source(),
            SectionStatus::Complete,
        );
        let foreign_region_binding = foreign_region_view
            .findings()
            .next()
            .expect("section exposes its finding");
        assert!(ClassifiedSubject::from_publication(&assessment, foreign_region_binding).is_none());
        assert_eq!(
            project_finding_for_key(&assessment, &finding, &foreign_region_key, Some("0.10"),),
            SAVINGS_CSV_HEADER
        );
        assert!(matches!(
            recommendation_input(
                foreign_region_binding,
                &subject,
                Some("0.10"),
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(ProjectionError::SubjectMismatch)
        ));
        assert!(matches!(
            recommendation_input(
                next_wrong_binding,
                &subject,
                Some("0.10"),
                "USD",
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::RuleIdMismatch)
        ));
        let next_wrong_scope_finding = wrong_resource_scope_finding(RULE_MEMORY, 17);
        let next_wrong_scope_view = view_for(
            &next_wrong_scope_finding,
            &key,
            next_wrong_scope_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let next_wrong_scope_binding = next_wrong_scope_view
            .findings()
            .next()
            .expect("view binds finding");
        assert!(
            ClassifiedSubject::from_publication(&assessment, next_wrong_scope_binding).is_none()
        );
        let wrong_scope_recovery = recommendation_input(
            binding,
            &subject,
            Some("0.10"),
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("valid scope recovers")
        .expect("priced result remains available");
        let recommendations = [wrong_scope_recovery];
        let safe = safe_report(&view);
        assert_eq!(
            encode_savings_csv(&view, &safe, &recommendations).expect("csv encodes"),
            format!("{SAVINGS_CSV_HEADER}123456789012,0.10,USD,monthly,known\r\n")
        );

        let next_wrong_finding = container_finding(RULE_MEMORY, 18);
        let next_wrong_view = view_for(&next_wrong_finding, &key, source, SectionStatus::Complete);
        let invalid_binding = next_wrong_view
            .findings()
            .next()
            .expect("section exposes its finding");
        assert!(matches!(
            recommendation_input(
                invalid_binding,
                &subject,
                Some("0.10"),
                "USD",
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::PeriodMismatch)
        ));

        let wrong_key_finding = container_finding_for(RULE_MEMORY, 17, WRONG_SUBJECT);
        let wrong_key = resource_key_for("123456789012", "us-east-1", "svc-other");
        let wrong_key_view = view_for(
            &wrong_key_finding,
            &wrong_key,
            wrong_key_finding.evidence_source(),
            SectionStatus::Complete,
        );
        let findings_binding = wrong_key_view
            .findings()
            .next()
            .expect("section exposes its finding");
        assert!(matches!(
            recommendation_input(
                findings_binding,
                &subject,
                Some("0.10"),
                "USD",
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::SubjectMismatch)
        ));

        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("0.20"),
                "USD",
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::AmountMismatch)
        ));
        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("0.10"),
                "EUR",
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::CurrencyMismatch)
        ));
        let next_recovered = recommendation_input(
            binding,
            &subject,
            Some("0.10"),
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("USD projection recovers after rejecting a foreign currency")
        .expect("published savings has an amount");
        let next_recommendations = [next_recovered];
        let next_safe = safe_report(&view);
        assert_eq!(
            encode_savings_csv(&view, &next_safe, &next_recommendations).expect("csv encodes"),
            format!("{SAVINGS_CSV_HEADER}123456789012,0.10,USD,monthly,known\r\n")
        );
        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("0.10"),
                "USD",
                BillingPeriod::Hourly
            ),
            Err(ProjectionError::BillingPeriodMismatch)
        ));
        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("abc"),
                "USD",
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::UnparseablePrice)
        ));
        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("170141183460469231731687303715884105727"),
                "USD",
                BillingPeriod::Monthly
            ),
            Err(ProjectionError::UnparseablePrice)
        ));
    }

    #[test]
    fn amount_before_usd_monthly_order() {
        let assessment = memory_assessment();
        let finding = container_finding(RULE_MEMORY, 17);
        let key = resource_key();
        let source = finding.evidence_source();
        let view = view_for(&finding, &key, source, SectionStatus::Complete);
        let binding = view.findings().next().expect("section exposes its finding");
        let subject = ClassifiedSubject::from_publication(&assessment, binding)
            .expect("memory assessment publishes the finding identity");
        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("0.20"),
                "EUR",
                BillingPeriod::Annual
            ),
            Err(ProjectionError::AmountMismatch)
        ));
        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("0.10"),
                "EUR",
                BillingPeriod::Annual
            ),
            Err(ProjectionError::CurrencyMismatch)
        ));
        assert!(matches!(
            recommendation_input(
                binding,
                &subject,
                Some("0.10"),
                "USD",
                BillingPeriod::Annual
            ),
            Err(ProjectionError::BillingPeriodMismatch)
        ));
        assert!(matches!(
            recommendation_input(binding, &subject, None, "EUR", BillingPeriod::Annual),
            Ok(None)
        ));
    }
}
