use super::*;

fn interval() -> Interval {
    Interval {
        start_ms: 0,
        end_ms: 30 * 24 * 60 * 60 * 1000,
        daily_buckets: 30,
        complete: true,
    }
}

fn classic() -> Observation {
    Observation {
        check: CheckId::OrphanedClassicLb,
        subject: Some("classic-lb".into()),
        evidence_id: Some("classic-evidence".into()),
        provenance: Some(Provenance::ClassicElbAndDns),
        kind: Some(Kind::Classic),
        environment: None,
        source: Some(AwsSource::ClassicElbAndDns),
        interval: Some(interval()),
        registered_targets: Some(0),
        dns_service_references: Some(0),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        schedule_off_hours_per_day: None,
        health_check_only: false,
        standby: false,
        ha_dr_exception: false,
        business_hours_exception: false,
        active_counterexample: false,
    }
}

fn offhours() -> Observation {
    Observation {
        check: CheckId::NonprodOffHoursLb,
        subject: Some("application-lb".into()),
        evidence_id: Some("schedule-evidence".into()),
        provenance: Some(Provenance::LoadBalancerAndSchedule),
        kind: Some(Kind::Application),
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::AppOrNetworkElbAndSchedule),
        interval: Some(interval()),
        registered_targets: None,
        dns_service_references: None,
        dependency_scope: None,
        protection: Protection::None,
        retention: Retention::None,
        schedule_off_hours_per_day: Some([12; 30]),
        health_check_only: false,
        standby: false,
        ha_dr_exception: false,
        business_hours_exception: false,
        active_counterexample: false,
    }
}

#[test]
fn contract_ids_and_policy_use_complete_thirty_day_windows() {
    assert_eq!(
        CheckId::OrphanedClassicLb.as_str(),
        "balancing.orphaned_classic_lb"
    );
    assert_eq!(
        CheckId::NonprodOffHoursLb.as_str(),
        "balancing.nonprod_off_hours_lb"
    );
    assert_eq!(POLICIES.map(|policy| policy.lookback_days), [30, 30]);
    assert!(interval_matches(interval()));
    assert!(!interval_matches(Interval {
        daily_buckets: 29,
        ..interval()
    }));
    assert!(!interval_matches(Interval {
        complete: false,
        ..interval()
    }));
}

#[test]
fn classic_positive_requires_zero_targets_zero_references_and_complete_scope() {
    let mut evidence = core_evidence(&classic());
    assert_eq!(signal(CheckId::OrphanedClassicLb, &evidence), Signal::Match);
    evidence.registered_targets = Some(1);
    assert_eq!(
        signal(CheckId::OrphanedClassicLb, &evidence),
        Signal::NoMatch(NoMatchReason::RegisteredTargets)
    );
    evidence.registered_targets = Some(0);
    evidence.dns_service_references = Some(1);
    assert_eq!(
        signal(CheckId::OrphanedClassicLb, &evidence),
        Signal::NoMatch(NoMatchReason::DependencyReferences)
    );
    evidence.dns_service_references = Some(0);
    evidence.dependency_scope = Some(DependencyScope::Partial);
    assert_eq!(
        signal(CheckId::OrphanedClassicLb, &evidence),
        Signal::Unknown(UnknownReason::IncompleteDependencyScope)
    );
}

#[test]
fn offhours_requires_nonproduction_and_every_day_at_least_twelve_hours() {
    let mut evidence = core_evidence(&offhours());
    assert_eq!(signal(CheckId::NonprodOffHoursLb, &evidence), Signal::Match);
    let mut schedule = [12; 30];
    schedule[29] = 11;
    evidence.schedule_off_hours_per_day = Some(schedule);
    assert_eq!(
        signal(CheckId::NonprodOffHoursLb, &evidence),
        Signal::NoMatch(NoMatchReason::OffHoursBelowMinimum)
    );
    evidence.schedule_off_hours_per_day = Some([12; 30]);
    evidence.environment = Some(Environment::Production);
    assert_eq!(
        signal(CheckId::NonprodOffHoursLb, &evidence),
        Signal::NoMatch(NoMatchReason::WrongEnvironment)
    );
    evidence.environment = None;
    assert_eq!(
        signal(CheckId::NonprodOffHoursLb, &evidence),
        Signal::Unknown(UnknownReason::MissingEnvironment)
    );
    evidence.environment = Some(Environment::Nonproduction);
    evidence.schedule_off_hours_per_day = None;
    assert_eq!(
        signal(CheckId::NonprodOffHoursLb, &evidence),
        Signal::Unknown(UnknownReason::MissingSchedule)
    );
}

#[test]
fn missing_evidence_exclusions_and_protection_never_create_findings() {
    let mut observation = classic();
    observation.dependency_scope = None;
    assert_eq!(
        assess(&observation).decision,
        Decision::Unknown(UnknownReason::MissingDependencyScope)
    );
    observation = classic();
    observation.health_check_only = true;
    assert_eq!(
        assess(&observation).decision,
        Decision::NoMatch(NoMatchReason::ExcludedRole)
    );
    observation.health_check_only = false;
    observation.protection = Protection::Enabled;
    assert_eq!(
        assess(&observation).decision,
        Decision::Blocked(BlockedReason::Protection)
    );
}

#[test]
fn business_hours_exception_is_not_an_orphaned_classic_lb_exclusion() {
    let mut observation = classic();
    observation.business_hours_exception = true;
    assert_eq!(assess(&observation).decision, Decision::Match);
}

#[test]
fn ha_dr_and_business_hours_exclusions_apply_to_offhours_findings() {
    for excluded in [
        Observation {
            ha_dr_exception: true,
            ..offhours()
        },
        Observation {
            business_hours_exception: true,
            ..offhours()
        },
    ] {
        assert_eq!(
            assess(&excluded).decision,
            Decision::NoMatch(NoMatchReason::ExcludedRole)
        );
        assert!(assess(&excluded).item.is_none());
    }
}

#[test]
fn pack_deduplicates_and_recovers_after_incomplete_evidence() {
    let observation = classic();
    let pack = assess_pack(&[observation.clone(), observation.clone()]).unwrap();
    assert_eq!(pack.exact_duplicates, 1);
    assert_eq!(pack.assessments.len(), 1);
    assert_eq!(pack.items().count(), 1);
    let item = pack.items().next();
    assert_eq!(
        item.map(|item_item| item_item.economic_effect),
        Some(EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::HygieneOnly
        ))
    );
    let mut incomplete = observation.clone();
    incomplete.dns_service_references = None;
    assert_eq!(
        assess(&incomplete).decision,
        Decision::Unknown(UnknownReason::MissingDnsServiceReferences)
    );
    assert_eq!(assess(&observation).decision, Decision::Match);
    let missing_interval = Observation {
        interval: None,
        ..observation.clone()
    };
    assert_eq!(
        assess(&missing_interval).decision,
        Decision::Unknown(UnknownReason::MissingInterval)
    );
    let retained = Observation {
        retention: Retention::Enabled,
        ..observation.clone()
    };
    assert_eq!(
        assess(&retained).decision,
        Decision::Blocked(BlockedReason::Retention)
    );
}

#[test]
fn same_subject_identity_conflict_publishes_no_items_in_either_order() {
    let first = classic();
    let mut second = classic();
    second.registered_targets = Some(1);

    assert!(assess(&first).is_match());
    assert!(!assess(&second).is_match());
    let forward = assess_pack(&[first.clone(), second.clone()]).unwrap();
    let reverse = assess_pack(&[second, first.clone()]).unwrap();
    assert_eq!(forward, reverse);
    assert_eq!(forward.assessments.len(), 1);
    assert_eq!(
        forward.assessments[0].decision,
        Decision::Unknown(UnknownReason::ConflictingEvidence)
    );
    assert_eq!(forward.items().count(), 0);
}

#[test]
fn cross_check_shared_evidence_rejects_both_before_items_publish() {
    let first = classic();
    let mut second = offhours();
    second.subject = first.subject.clone();
    second.evidence_id = first.evidence_id.clone();

    assert!(assess(&first).is_match());
    assert!(assess(&second).is_match());
    for observations in [
        vec![first.clone(), second.clone()],
        vec![second.clone(), first.clone()],
    ] {
        let pack = assess_pack(&observations).unwrap();
        assert_eq!(pack.assessments.len(), 2);
        assert!(pack.assessments.iter().all(|assessment| {
            matches!(
                assessment.decision,
                Decision::Unknown(UnknownReason::ConflictingEvidence)
            ) && assessment.item.is_none()
        }));
        assert_eq!(pack.items().count(), 0);
    }

    let recovered = assess_pack(&[first]).unwrap();
    assert_eq!(recovered.items().count(), 1);
}

#[test]
fn reused_evidence_identity_cannot_double_count_across_subjects_or_ids() {
    let first = classic();
    let mut cross_id = offhours();
    cross_id.evidence_id = first.evidence_id.clone();
    let mut cross_subject = classic();
    cross_subject.subject = Some("classic-lb-replica".into());

    for second in [cross_id, cross_subject] {
        assert!(assess(&first).is_match());
        assert!(assess(&second).is_match());
        let forward = assess_pack(&[first.clone(), second.clone()]).unwrap();
        let reverse = assess_pack(&[second, first.clone()]).unwrap();
        assert_eq!(forward, reverse);
        assert_eq!(forward.items().count(), 0);
        assert_eq!(forward.assessments.len(), 2);
        assert!(forward.assessments.iter().all(|assessment| {
            matches!(
                assessment.decision,
                Decision::Unknown(UnknownReason::ConflictingEvidence)
            )
        }));
    }
}

#[test]
fn shared_evidence_preserves_individual_rejections_in_both_orders() {
    let eligible = classic();
    let mut active = offhours();
    active.evidence_id = eligible.evidence_id.clone();
    active.active_counterexample = true;
    let mut unknown = active.clone();
    unknown.active_counterexample = false;
    unknown.interval = None;

    for (rejected, expected) in [
        (
            active,
            Decision::NoMatch(NoMatchReason::ActiveCounterexample),
        ),
        (unknown, Decision::Unknown(UnknownReason::MissingInterval)),
    ] {
        assert_eq!(assess(&rejected).decision, expected);
        let forward = assess_pack(&[eligible.clone(), rejected.clone()]).unwrap();
        let reverse = assess_pack(&[rejected.clone(), eligible.clone()]).unwrap();
        assert_eq!(forward, reverse);
        assert_eq!(forward.assessments.len(), 2);
        let eligible_result = forward
            .assessments
            .iter()
            .find(|assessment| assessment.check == eligible.check)
            .unwrap();
        let rejected_result = forward
            .assessments
            .iter()
            .find(|assessment| assessment.check == rejected.check)
            .unwrap();
        assert!(matches!(
            eligible_result.decision,
            Decision::Unknown(UnknownReason::ConflictingEvidence)
        ));
        assert_eq!(rejected_result.decision, expected);
        assert!(eligible_result.item.is_none());
        assert!(rejected_result.item.is_none());
    }
}

fn resource_key(id: &str) -> inventory_core::inventory::ResourceKey {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account"),
        region: Region::parse("us-east-1").expect("valid region"),
        kind: Kind::parse("aws::elasticloadbalancing::classic").expect("valid kind"),
        id: ResourceId::parse(id).expect("valid resource id"),
    }
}

#[test]
fn scoped_log_records_only_matching_resource_and_deduplicates() {
    use crate::evidence::fact::{DedupOutcome, EvidenceReference, STABLE_ID_BYTES};
    use inventory_core::inventory::{AccountId, Region};

    let account = AccountId::parse("123456789012").expect("valid account");
    let region = Region::parse("us-east-1").expect("valid region");
    let mut log = BalancingLog::new(account, region);
    let resource = resource_key("classic-lb");
    let reference = EvidenceReference::from_bytes([7; STABLE_ID_BYTES]);

    assert_eq!(
        log.record(&resource, &classic(), reference),
        Ok(Some(DedupOutcome::Added))
    );
    assert!(matches!(
        log.record(&resource, &classic(), reference),
        Ok(Some(DedupOutcome::Duplicate { .. }))
    ));
    assert_eq!(log.len(), 1);
    assert_eq!(log.findings()[0].subject_key(), b"classic-lb");
    assert_eq!(
        log.findings()[0].rule_id(),
        b"balancing.orphaned_classic_lb"
    );
}

#[test]
fn scoped_log_rejects_mixed_account_region_and_resource_identity() {
    use crate::evidence::fact::{EvidenceReference, STABLE_ID_BYTES};
    use inventory_core::inventory::{AccountId, Region};

    let account = AccountId::parse("123456789012").expect("valid account");
    let region = Region::parse("us-east-1").expect("valid region");
    let mut log = BalancingLog::new(account, region);
    let reference = EvidenceReference::from_bytes([9; STABLE_ID_BYTES]);
    let resource = resource_key("classic-lb");

    let other_account = inventory_core::inventory::ResourceKey {
        account: AccountId::parse("210987654321").expect("valid account"),
        ..resource.clone()
    };
    assert_eq!(
        log.record(&other_account, &classic(), reference),
        Err(LogError::MixedAccount)
    );
    let other_region = inventory_core::inventory::ResourceKey {
        region: Region::parse("us-west-2").expect("valid region"),
        ..resource.clone()
    };
    assert_eq!(
        log.record(&other_region, &classic(), reference),
        Err(LogError::MixedRegion)
    );
    let mut mismatched = classic();
    mismatched.subject = Some("different-lb".into());
    assert_eq!(
        log.record(&resource, &mismatched, reference),
        Err(LogError::ResourceMismatch)
    );
    let mut unknown = classic();
    unknown.dependency_scope = None;
    assert_eq!(log.record(&resource, &unknown, reference), Ok(None));
    assert!(log.is_empty());
}
