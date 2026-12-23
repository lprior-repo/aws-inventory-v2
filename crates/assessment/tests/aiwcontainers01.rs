use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, EvidenceReference, NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wcontainers01::intake::{
    ContainerCheck, ContainersFindingIdentity, ContainersIntake, ContainersIntakeError,
    ContainersIntakeOutcome, ContainersObservation, ContainersProjectionError,
    IDLE_NODE_GROUP_RULE_ID, LOW_REQUESTED_CPU_RULE_ID, current_savings_recommendation,
    record_containers_observation, resource_key,
};
use inventory_assessment::waste::wcontainers01::{
    Classification, ContainersEvidence, EvidenceProvenance, NotAssessedReason, SubjectKind,
    assess, policy,
};
use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};

const SECTION: &str = "containers-wcontainers01-public";
const PERIOD: u64 = 41;
const CURRENCY: &str = "USD";

fn idle_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(resource_key(
        "123456789012",
        "us-east-1",
        "AWS::EKS::Nodegroup",
        "ng-1",
    )?)
}

fn service_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(resource_key(
        "123456789012",
        "us-east-1",
        "AWS::ECS::Service",
        "service-1",
    )?)
}

fn idle_evidence(non_system_pods: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CompletePodPlacementHistory),
        desired_nodes: Some(3),
        max_non_system_pods_in_window: Some(non_system_pods),
        requested_cpu_millicores: None,
        p95_cpu_millicores: None,
        lookback_hours: Some(720),
        coverage_complete: true,
        cleanup_blocked: false,
    }
}

fn service_evidence(observed_millicores: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EcsService),
        provenance: Some(EvidenceProvenance::CompleteCpuTelemetry30d),
        desired_nodes: None,
        max_non_system_pods_in_window: None,
        requested_cpu_millicores: Some(5_000),
        p95_cpu_millicores: Some(observed_millicores),
        coverage_complete: true,
        lookback_hours: Some(720),
        cleanup_blocked: false,
    }
}

fn observation<'a>(
    check: ContainerCheck,
    resource: &'a ResourceKey,
    evidence: ContainersEvidence,
    period: u64,
    threshold: i128,
) -> ContainersObservation<'a> {
    let evidence_source: &'static [u8] = match check {
        ContainerCheck::IdleEksNodeGroup => b"eks:ListNodegroups+pod-placement:Complete30d;non-system-filter",
        ContainerCheck::LowRequestedCpu => b"cloudwatch:GetMetricData:ECSServiceCpuP95:Complete30d",
    };
    let evidence_reference = match check {
        ContainerCheck::IdleEksNodeGroup => EvidenceReference::from_bytes([7; 32]),
        ContainerCheck::LowRequestedCpu => EvidenceReference::from_bytes([9; 32]),
    };
    ContainersObservation {
        check,
        resource,
        evidence_source,
        evidence_reference,
        period,
        observed_at_ms: period * 1_000,
        threshold,
        classification: {
            assert_eq!(threshold, policy(check.check_id()).threshold_usd_micros);
            assess(check.check_id(), evidence)
        },
        evidence,
    }
}

#[derive(Clone, Copy)]
enum PublicState {
    Unavailable,
    Finding,
    NoFinding,
}

fn assert_public_state(
    intake: &ContainersIntake,
    check: ContainerCheck,
    key: &ResourceKey,
    period: u64,
    expected: PublicState,
) -> Result<(), Box<dyn Error>> {
    let builder = intake.view()?;
    let section = builder
        .section(SECTION)
        .ok_or("container section is missing")?;
    let (status, basis, coverage, reason, safe_basis, next_action) = match expected {
        PublicState::Unavailable => (
            SectionStatus::Unavailable,
            AmountBasis::Absent,
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            "absent",
            NextAction::CollectMissing,
        ),
        PublicState::Finding => (
            SectionStatus::Complete,
            AmountBasis::Absent,
            CoverageClass::Fresh,
            ReasonCode::None,
            "absent",
            NextAction::Assess,
        ),
        PublicState::NoFinding => (
            SectionStatus::Complete,
            AmountBasis::Absent,
            CoverageClass::Fresh,
            ReasonCode::None,
            "absent",
            NextAction::Assess,
        ),
    };
    assert_eq!(section.status(), status);
    assert_eq!(section.findings().len(), u64::from(matches!(expected, PublicState::Finding)));
    if matches!(expected, PublicState::NoFinding) {
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let safe = share_view(
            &builder.finish(),
            &RedactionPolicy::new(&accounts, &resources, &contacts),
        )?;
        assert_eq!(safe.findings().count(), 0);
        return Ok(());
    }
    let finding = section
        .findings()
        .first()
        .ok_or("current finding is missing")?;
    let (rule_id, source, reference) = match check {
        ContainerCheck::IdleEksNodeGroup => (
            IDLE_NODE_GROUP_RULE_ID,
            b"eks:ListNodegroups+pod-placement:Complete30d;non-system-filter" as &'static [u8],
            EvidenceReference::from_bytes([7; 32]),
        ),
        ContainerCheck::LowRequestedCpu => (
            LOW_REQUESTED_CPU_RULE_ID,
            b"cloudwatch:GetMetricData:ECSServiceCpuP95:Complete30d" as &'static [u8],
            EvidenceReference::from_bytes([9; 32]),
        ),
    };
    assert_eq!(finding.resource(), key);
    assert_eq!(finding.finding().rule_id(), rule_id);
    assert_eq!(finding.finding().period(), period);
    assert_eq!(finding.finding().evidence_source(), source);
    assert_eq!(
        finding.finding().selected_provenance().evidence_reference(),
        reference
    );
    assert_eq!(finding.finding().envelope().amount_basis(), basis);
    assert_eq!(finding.coverage_class(), coverage);
    assert_eq!(finding.finding().envelope().reason_code(), reason);
    assert_eq!(finding.next_action(), next_action);

    {
        let identity = ContainersFindingIdentity {
            check,
            resource: key,
            period,
        };
        let mut amount = String::new();
        let projection = current_savings_recommendation(
            &builder,
            &identity,
            SECTION,
            &mut amount,
            CURRENCY,
            BillingPeriod::Monthly,
        );
        match expected {
            PublicState::Finding => {
                assert!(matches!(
                    projection,
                    Err(ContainersProjectionError::NoPricedAmount)
                ));
            }
            PublicState::NoFinding => {
                assert!(matches!(
                    projection,
                    Err(ContainersProjectionError::IdentityNotBound)
                ));
                assert!(amount.is_empty());
            }
        }
    }

    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let view = builder.finish();
    let safe = share_view(&view, &policy)?;
    let findings = safe.findings().collect::<Vec<_>>();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].amount_micros(), None);
    assert_eq!(findings[0].amount_basis(), Some(safe_basis));
    Ok(())
}

fn exercise_lifecycle(
    check: ContainerCheck,
    key: &ResourceKey,
    evidence: ContainersEvidence,
    active_evidence: ContainersEvidence,
) -> Result<(), Box<dyn Error>> {
    let mut intake = ContainersIntake::new();
    let valid = observation(check, key, evidence, PERIOD, 100);
    assert!(
        valid.classification == Classification::HygieneFinding
    );
    assert_eq!(
        record_containers_observation(&mut intake, valid, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(&intake, check, key, PERIOD, PublicState::Finding)?;
    assert_eq!(
        record_containers_observation(&mut intake, valid, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(&intake, check, key, PERIOD, PublicState::Finding)?;

    let mut missing_interval = evidence;
    missing_interval.lookback_hours = None;
    let adverse = observation(check, key, missing_interval, PERIOD + 1, 100);
    assert_eq!(
        adverse.classification,
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    assert_eq!(
        record_containers_observation(&mut intake, adverse, SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        ))
    );
    assert_public_state(&intake, check, key, PERIOD + 1, PublicState::NoFinding)?;

    let recovered = observation(check, key, evidence, PERIOD + 2, 100);
    assert_eq!(recovered.classification, Classification::HygieneFinding);
    assert_eq!(
        record_containers_observation(&mut intake, recovered, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(&intake, check, key, PERIOD + 2, PublicState::Finding)?;

    let active = observation(check, key, active_evidence, PERIOD + 3, 0);
    assert_eq!(active.classification, Classification::NoWaste);
        assert_eq!(
            record_containers_observation(&mut intake, active, SECTION),
            Ok(ContainersIntakeOutcome::Replaced)
        );
    assert_public_state(&intake, check, key, PERIOD + 3, PublicState::NoFinding)?;

    let protected_evidence = ContainersEvidence {
        cleanup_blocked: true,
        ..evidence
    };
    let protected = observation(check, key, protected_evidence, PERIOD + 4, 0);
    assert_eq!(protected.classification, Classification::Protected);
    assert_eq!(
        record_containers_observation(&mut intake, protected, SECTION),
        Ok(ContainersIntakeOutcome::Replaced)
    );
    assert_public_state(&intake, check, key, PERIOD + 4, PublicState::Finding)?;
    Ok(())
}

fn assert_missing_measurement_and_scope_fail_closed(
    check: ContainerCheck,
    key: &ResourceKey,
    evidence: ContainersEvidence,
    active_evidence: ContainersEvidence,
    missing_field_evidence: ContainersEvidence,
    missing_field_reason: NotAssessedReason,
) -> Result<(), Box<dyn Error>> {
    let mut intake = ContainersIntake::new();
    let baseline = observation(check, key, active_evidence, 70, 100);
    assert_eq!(baseline.classification, Classification::NoWaste);
    assert_eq!(
        record_containers_observation(&mut intake, baseline, SECTION),
        Ok(ContainersIntakeOutcome::NoFinding)
    );
    assert_public_state(&intake, check, key, 70, PublicState::NoFinding)?;

    let missing_field = observation(check, key, missing_field_evidence, 71, 100);
    assert_eq!(
        missing_field.classification,
        Classification::NotAssessed(missing_field_reason)
    );
    assert_eq!(
        record_containers_observation(&mut intake, missing_field, SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(missing_field_reason)
        ))
    );
    assert_public_state(&intake, check, key, 71, PublicState::NoFinding)?;

    let recovered = observation(check, key, evidence, 72, 100);
    assert_eq!(recovered.classification, Classification::HygieneFinding);
    assert_eq!(
        record_containers_observation(&mut intake, recovered, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(&intake, check, key, 72, PublicState::Finding)?;

    let mut missing_scope_evidence = active_evidence;
    missing_scope_evidence.subject_kind = None;
    let missing_scope = observation(check, key, missing_scope_evidence, 73, 100);
    assert_eq!(
        missing_scope.classification,
        Classification::NotAssessed(NotAssessedReason::MissingSubjectKind)
    );
    assert_eq!(
        record_containers_observation(&mut intake, missing_scope, SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingSubjectKind)
        ))
    );
    assert_public_state(&intake, check, key, 73, PublicState::NoFinding)?;
    Ok(())
}

fn assert_policy_boundary(
    check: ContainerCheck,
    key: &ResourceKey,
    boundary_evidence: ContainersEvidence,
    expected: Classification,
    near_miss_evidence: ContainersEvidence,
) -> Result<(), Box<dyn Error>> {
    let boundary = observation(check, key, boundary_evidence, 50, 0);
    assert_eq!(boundary.classification, expected);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, boundary, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(
        &intake,
        check,
        key,
        50,
        PublicState::Finding,
    )?;
    let near_miss = observation(check, key, near_miss_evidence, 51, 0);
    assert_eq!(near_miss.classification, Classification::NoWaste);
    let mut near_miss_intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut near_miss_intake, near_miss, SECTION),
        Ok(ContainersIntakeOutcome::NoFinding)
    );
    assert_public_state(
        &near_miss_intake,
        check,
        key,
        51,
        PublicState::NoFinding,
    )?;
    Ok(())
}

#[test]
fn missing_evidence_invalidates_prior_success_in_every_section() -> Result<(), Box<dyn Error>> {
    let key = idle_key()?;
    let mut intake = ContainersIntake::new();
    let valid = observation(
        ContainerCheck::IdleEksNodeGroup,
        &key,
        idle_evidence(1),
        80,
        0,
    );
    assert_eq!(valid.classification, Classification::NoWaste);
    assert_eq!(
        record_containers_observation(&mut intake, valid, "section-a"),
        Ok(ContainersIntakeOutcome::NoFinding)
    );
    assert_eq!(
        record_containers_observation(&mut intake, valid, "section-a"),
        Ok(ContainersIntakeOutcome::Duplicate)
    );
    let initial = intake.view()?;
    let section_a = initial
        .section("section-a")
        .ok_or("initial section A missing")?;
    assert_eq!(section_a.status(), SectionStatus::Complete);

    let mut missing_interval = idle_evidence(40);
    missing_interval.lookback_hours = None;
    let adverse = observation(
        ContainerCheck::IdleEksNodeGroup,
        &key,
        missing_interval,
        81,
        100,
    );
    assert_eq!(
        adverse.classification,
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    );
    assert_eq!(
        record_containers_observation(&mut intake, adverse, "section-b"),
        Err(ContainersIntakeError::Unpublishable(adverse.classification))
    );

    let current = intake.view()?;
    let section_a = current
        .section("section-a")
        .ok_or("invalidated section A missing")?;
    assert_eq!(section_a.status(), SectionStatus::Unavailable);
    assert!(section_a.findings().is_empty());
    assert_eq!(section_a.resource_coverage().len(), 1);
    assert_eq!(
        section_a.resource_coverage()[0].eligibility(),
        Eligibility::Unknown
    );
    let section_b = current
        .section("section-b")
        .ok_or("invalidated section B missing")?;
    assert_eq!(section_b.status(), SectionStatus::Unavailable);
    assert_eq!(section_b.findings().len(), 1);
    let finding = section_b
        .findings()
        .first()
        .ok_or("current unknown absent")?;
    assert_eq!(finding.finding().period(), 81);
    assert_eq!(
        finding.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(
        finding.finding().envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    Ok(())
}

#[test]
fn duplicate_observation_across_sections_keeps_one_current_finding() -> Result<(), Box<dyn Error>> {
    let key = idle_key()?;
    let valid = observation(
        ContainerCheck::IdleEksNodeGroup,
        &key,
        idle_evidence(1),
        80,
        0,
    );
    assert_eq!(valid.classification, Classification::NoWaste);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, valid, "section-a"),
        Ok(ContainersIntakeOutcome::NoFinding)
    );
    assert_eq!(
        record_containers_observation(&mut intake, valid, "section-b"),
        Ok(ContainersIntakeOutcome::Duplicate)
    );
    assert_eq!(
        record_containers_observation(&mut intake, valid, "section-b"),
        Ok(ContainersIntakeOutcome::Duplicate)
    );
    assert_eq!(intake.entries().len(), 1);

    let builder = intake.view()?;
    let section_a = builder.section("section-a").ok_or("section A missing")?;
    let section_b = builder.section("section-b").ok_or("section B missing")?;
    assert!(section_a.findings().is_empty());
    assert_eq!(section_b.findings().len(), 1);
    assert_eq!(section_a.resource_coverage().len(), 1);
    assert_eq!(section_b.resource_coverage().len(), 1);
    assert_eq!(
        section_a.resource_coverage()[0].eligibility(),
        Eligibility::Eligible
    );
    assert_eq!(
        section_b.resource_coverage()[0].eligibility(),
        Eligibility::Eligible
    );
    assert_eq!(
        section_a.status(),
        SectionStatus::Complete,
        "prior section coverage is retained without duplicating its finding"
    );
    assert_eq!(section_b.status(), SectionStatus::Complete);
    Ok(())
}
#[test]
fn deployed_idle_node_group_is_explicitly_unpriced() -> Result<(), Box<dyn Error>> {
    let key = idle_key()?;
    let evidence = idle_evidence(0);
    let measured = observation(ContainerCheck::IdleEksNodeGroup, &key, evidence, 1, 0);
    assert_eq!(measured.classification, Classification::HygieneFinding);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, measured, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(
        &intake,
        ContainerCheck::IdleEksNodeGroup,
        &key,
        1,
        PublicState::Finding,
    )
}

#[test]
fn deployed_low_requested_cpu_is_explicitly_unpriced() -> Result<(), Box<dyn Error>> {
    let key = service_key()?;
    let evidence = service_evidence(100);
    let measured = observation(ContainerCheck::LowRequestedCpu, &key, evidence, 1, 0);
    assert_eq!(measured.classification, Classification::HygieneFinding);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, measured, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(
        &intake,
        ContainerCheck::LowRequestedCpu,
        &key,
        1,
        PublicState::Finding,
    )
}

#[test]
fn idle_node_group_public_lifecycle() -> Result<(), Box<dyn Error>> {
    exercise_lifecycle(
        ContainerCheck::IdleEksNodeGroup,
        &idle_key()?,
        idle_evidence(0),
        idle_evidence(1),
    )
}

#[test]
fn low_requested_cpu_public_lifecycle() -> Result<(), Box<dyn Error>> {
    exercise_lifecycle(
        ContainerCheck::LowRequestedCpu,
        &service_key()?,
        service_evidence(800),
        service_evidence(804),
    )
}

#[test]
fn missing_measurements_and_dependency_scope_fail_closed_for_both_ids() -> Result<(), Box<dyn Error>>
{
    let idle_key = idle_key()?;
    let mut missing_node_count = idle_evidence(2);
    missing_node_count.desired_nodes = None;
    assert_missing_measurement_and_scope_fail_closed(
        ContainerCheck::IdleEksNodeGroup,
        &idle_key,
        idle_evidence(2),
        idle_evidence(1),
        missing_node_count,
        NotAssessedReason::MissingDesiredNodes,
    )?;

    let service_key = service_key()?;
    let mut missing_observed_cpu = service_evidence(100);
    missing_observed_cpu.p95_cpu_millicores = None;
    assert_missing_measurement_and_scope_fail_closed(
        ContainerCheck::LowRequestedCpu,
        &service_key,
        service_evidence(1_000),
        service_evidence(1_005),
        missing_observed_cpu,
        NotAssessedReason::MissingObservedCpu,
    )
}

#[test]
fn exact_policy_boundaries_for_both_deployed_ids() -> Result<(), Box<dyn Error>> {

    assert_eq!(
        classify(CheckId::LowRequestedCpu, service_evidence(1_000), 0),
        Classification::HygieneFinding
    );
    assert_eq!(
        classify(CheckId::LowRequestedCpu, service_evidence(1_005), 0),
        Classification::NoWaste
    );
    assert_policy_boundary(
        ContainerCheck::IdleEksNodeGroup,
        &idle_key()?,
        idle_evidence(0),
        Classification::HygieneFinding,
        idle_evidence(1),
    )?;
    assert_policy_boundary(
        ContainerCheck::LowRequestedCpu,
        &service_key()?,
        service_evidence(1_000),
        Classification::HygieneFinding,
        service_evidence(1_005),
    )
}

fn duplicate_evidence_keeps_one_item_per_subject_and_rule() -> Result<(), Box<dyn Error>> {
    let idle_key = idle_key()?;
    let service_key = service_key()?;
    let idle = observation(
        ContainerCheck::IdleEksNodeGroup,
        &idle_key,
        ContainersEvidence {
            cleanup_blocked: true,
            ..idle_evidence(2)
        },
        60,
        100,
    );
    let service = observation(
        ContainerCheck::LowRequestedCpu,
        &service_key,
        ContainersEvidence {
            cleanup_blocked: true,
            ..service_evidence(100)
        },
        60,
        100,
    );
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_eq!(
        record_containers_observation(&mut intake, service, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_eq!(
        record_containers_observation(&mut intake, idle, SECTION),
        Ok(ContainersIntakeOutcome::Duplicate)
    );
    assert_eq!(
        record_containers_observation(&mut intake, service, SECTION),
        Ok(ContainersIntakeOutcome::Duplicate)
    );

    let builder = intake.view()?;
    let section = builder
        .section(SECTION)
        .ok_or("container section is missing")?;
    assert_eq!(section.findings().len(), 2);
    assert_eq!(
        section
            .findings()
            .iter()
            .filter(|finding| {
                finding.resource() == &idle_key
                    && finding.finding().rule_id() == IDLE_NODE_GROUP_RULE_ID
            })
            .count(),
        1
    );
    assert_eq!(
        section
            .findings()
            .iter()
            .filter(|finding| {
                finding.resource() == &service_key
                    && finding.finding().rule_id() == LOW_REQUESTED_CPU_RULE_ID
            })
            .count(),
        1
    );
    Ok(())
}

#[test]
fn scoped_subject_separates_same_local_id_across_accounts() -> Result<(), Box<dyn Error>> {
    let first = idle_key()?;
    let second = resource_key("210987654321", "us-east-1", "AWS::EKS::Nodegroup", "ng-1")?;
    let absent = resource_key("999999999999", "us-east-1", "AWS::EKS::Nodegroup", "ng-1")?;
    assert_eq!(first.region, second.region);
    assert_eq!(first.kind, second.kind);
    assert_eq!(first.id, second.id);
    assert_ne!(first.digest(), second.digest());

    let mut intake = ContainersIntake::new();
    for resource in [&first, &second] {
        assert_eq!(
            record_containers_observation(
                &mut intake,
                observation(
                    ContainerCheck::IdleEksNodeGroup,
                    resource,
                    idle_evidence(1),
                    PERIOD,
                    100,
                ),
                SECTION,
            ),
            Ok(ContainersIntakeOutcome::Published),
        );
    }
    let builder = intake.view()?;
    let section = builder
        .section(SECTION)
        .ok_or("scoped findings are retained")?;
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 2);
    for resource in [&first, &second] {
        let bound = section
            .findings()
            .iter()
            .filter(|finding| finding.resource() == resource)
            .collect::<Vec<_>>();
        assert_eq!(bound.len(), 1);
        assert_eq!(
            bound[0].finding().subject_key(),
            resource.id.as_str().as_bytes()
        );
    }
    let mut amount = String::new();
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity {
                check: ContainerCheck::IdleEksNodeGroup,
                resource: &absent,
                period: PERIOD,
            },
            SECTION,
            &mut amount,
            CURRENCY,
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::IdentityNotBound),
    ));
    assert!(amount.is_empty());
    let safe = share_view(&builder.finish(), &RedactionPolicy::new(&[], &[], &[]))?;
    let findings = safe.findings().collect::<Vec<_>>();
    assert_eq!(findings.len(), 2);
    assert!(
        findings
            .iter()
            .all(|finding| finding.amount_micros().is_none())
    );
    Ok(())
}

#[test]
fn mismatched_scoped_binding_is_rejected_for_same_local_id() -> Result<(), Box<dyn Error>> {
    let resource = idle_key()?;
    let wrong_account = resource_key("210987654321", "us-east-1", "AWS::EKS::Nodegroup", "ng-1")?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            observation(
                ContainerCheck::IdleEksNodeGroup,
                &resource,
                idle_evidence(1),
                PERIOD,
                100,
            ),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let finding = intake
        .entries()
        .iter()
        .find(|finding| finding.rule_id() == IDLE_NODE_GROUP_RULE_ID && finding.period() == PERIOD)
        .ok_or("public intake retains its current finding")?;
    let findings = [finding];
    let source = finding.evidence_source();
    let coverage = [ResourceCoverageEvidence::new(
        &wrong_account,
        Eligibility::Eligible,
        true,
        source,
    )];
    let links = [(&wrong_account, source)];
    let input = SectionInput {
        id: "mismatched-container-binding",
        status: SectionStatus::Complete,
        findings: &findings,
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
        source_links: &links,
        scope_explanations: &[],
        observed_at_ms: PERIOD * 1_000,
    };
    let mut builder = ViewBuilder::new();
    assert_eq!(
        builder.add_section_with_finding_resources(
            input,
            &[FindingResourceBinding::new_scoped(&finding, &wrong_account)],
        ),
        Err(ViewError::FindingWithoutEvidence),
    );
    assert!(builder.finish().sections().is_empty());
    Ok(())
}
