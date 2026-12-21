//! External consumer regressions for the two wcontainers01 checks.
//!
//! These scenarios use only the public policy, intake, evidence-view and
//! share-safe report APIs. The arithmetic rates are fixtures, not catalog
//! quotes: a positive Priced result remains explicitly unpriced when the
//! published catalog has no supported offer.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, EvidenceReference, NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::SectionStatus;
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wcontainers01::intake::{
    ContainerCheck, ContainersFindingIdentity, ContainersIntake, ContainersIntakeError,
    ContainersIntakeOutcome, ContainersObservation, ContainersProjectionError,
    IDLE_NODE_GROUP_RULE_ID, LOW_REQUESTED_CPU_RULE_ID, current_savings_recommendation,
    record_containers_observation, resource_key,
};
use inventory_assessment::waste::wcontainers01::{
    Classification, ContainersEvidence, EvidenceProvenance, NotAssessedReason, PriceProvenance,
    SubjectKind, classify,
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

fn idle_evidence(utilization_pct: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CloudWatch),
        price_provenance: Some(PriceProvenance::NodeMonthlyCost),
        provisioned_nodes: Some(3),
        node_monthly_cost: Some(100),
        observed_utilization_pct: Some(utilization_pct),
        requested_cpu_units: None,
        observed_avg_cpu_utilization_bp: None,
        cpu_rate_per_cpu_unit_month: None,
        lookback_hours: Some(24),
        cleanup_blocked: false,
    }
}

fn service_evidence(observed_bp: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EcsService),
        provenance: Some(EvidenceProvenance::TaskDefinitionAndCloudWatch),
        price_provenance: Some(PriceProvenance::CpuUnitMonth),
        provisioned_nodes: None,
        node_monthly_cost: None,
        observed_utilization_pct: None,
        requested_cpu_units: Some(500),
        observed_avg_cpu_utilization_bp: Some(observed_bp),
        cpu_rate_per_cpu_unit_month: Some(1),
        lookback_hours: Some(24),
        cleanup_blocked: false,
    }
}

/// Build an observation through the same public classifier used by intake.
/// No classification or amount is supplied independently by the fixture.
fn observation<'a>(
    check: ContainerCheck,
    resource: &'a ResourceKey,
    evidence: ContainersEvidence,
    period: u64,
    threshold: i128,
) -> ContainersObservation<'a> {
    let evidence_source: &'static [u8] = match check {
        ContainerCheck::IdleEksNodeGroup => b"cloudwatch:NodeGroupUtilization",
        ContainerCheck::LowRequestedCpu => {
            b"ecs:TaskDefinitionCpu+cloudwatch:ECSServiceCpuUtilizationAverage"
        }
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
        classification: classify(check.check_id(), evidence, threshold),
        evidence,
    }
}

#[derive(Clone, Copy)]
enum PublicState {
    Unavailable,
    KnownZero,
}

/// Check the evidence retained by the public intake and the two public
/// consumers: current savings projection and share-safe report projection.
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
        PublicState::KnownZero => (
            SectionStatus::Complete,
            AmountBasis::KnownZero,
            CoverageClass::Fresh,
            ReasonCode::None,
            "known_zero",
            NextAction::Assess,
        ),
    };
    assert_eq!(section.status(), status);
    assert_eq!(section.findings().len(), 1);
    let finding = section
        .findings()
        .first()
        .ok_or("current finding is missing")?;
    let (rule_id, source, reference) = match check {
        ContainerCheck::IdleEksNodeGroup => (
            IDLE_NODE_GROUP_RULE_ID,
            b"cloudwatch:NodeGroupUtilization" as &'static [u8],
            EvidenceReference::from_bytes([7; 32]),
        ),
        ContainerCheck::LowRequestedCpu => (
            LOW_REQUESTED_CPU_RULE_ID,
            b"ecs:TaskDefinitionCpu+cloudwatch:ECSServiceCpuUtilizationAverage" as &'static [u8],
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

    // Keep the projection borrow scoped before finishing the view for the
    // independent report consumer.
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
            PublicState::Unavailable => {
                assert!(matches!(
                    projection,
                    Err(ContainersProjectionError::SectionNotCurrent)
                ));
            }
            PublicState::KnownZero => {
                // A known-zero current finding has no monetary amount; it is
                // not converted into a synthetic priced recommendation.
                let recommendation = projection?;
                assert!(recommendation.amount().is_none());
                assert_eq!(recommendation.evidence_period(), period);
                drop(recommendation);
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

/// Exercise positive arithmetic with no catalog offer through repeat,
/// missing interval evidence, recovery, and an active counterexample, followed
/// by protected evidence that cannot advertise cleanup.
fn exercise_lifecycle(
    check: ContainerCheck,
    key: &ResourceKey,
    evidence: ContainersEvidence,
    active_evidence: ContainersEvidence,
) -> Result<(), Box<dyn Error>> {
    let mut intake = ContainersIntake::new();

    let valid = observation(check, key, evidence, PERIOD, 100);
    assert!(
        matches!(valid.classification, Classification::Priced { monthly_savings } if monthly_savings > 0)
    );
    assert_eq!(
        record_containers_observation(&mut intake, valid, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice)
    );
    assert_public_state(&intake, check, key, PERIOD, PublicState::Unavailable)?;
    assert_eq!(
        record_containers_observation(&mut intake, valid, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice)
    );
    assert_public_state(&intake, check, key, PERIOD, PublicState::Unavailable)?;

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
    assert_public_state(&intake, check, key, PERIOD + 1, PublicState::Unavailable)?;

    let recovered = observation(check, key, evidence, PERIOD + 2, 100);
    assert!(
        matches!(recovered.classification, Classification::Priced { monthly_savings } if monthly_savings > 0)
    );
    assert_eq!(
        record_containers_observation(&mut intake, recovered, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice)
    );
    assert_public_state(&intake, check, key, PERIOD + 2, PublicState::Unavailable)?;

    let active = observation(check, key, active_evidence, PERIOD + 3, 100);
    assert_eq!(active.classification, Classification::NoWaste);
    assert_eq!(
        record_containers_observation(&mut intake, active, SECTION),
        Ok(ContainersIntakeOutcome::Replaced)
    );
    assert_public_state(&intake, check, key, PERIOD + 3, PublicState::KnownZero)?;

    let protected_evidence = ContainersEvidence {
        cleanup_blocked: true,
        ..evidence
    };
    let protected = observation(check, key, protected_evidence, PERIOD + 4, 100);
    assert_eq!(protected.classification, Classification::Protected);
    assert_eq!(
        record_containers_observation(&mut intake, protected, SECTION),
        Ok(ContainersIntakeOutcome::Replaced)
    );
    assert_public_state(&intake, check, key, PERIOD + 4, PublicState::KnownZero)?;
    Ok(())
}

/// A missing required measurement and a removed catalog dependency scope each
/// retire the previous accepted result. Recovery remains current and the
/// unknown result never falls back to a known-zero publication.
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
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(&intake, check, key, 70, PublicState::KnownZero)?;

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
    assert_public_state(&intake, check, key, 71, PublicState::Unavailable)?;

    let recovered = observation(check, key, evidence, 72, 100);
    assert!(matches!(
        recovered.classification,
        Classification::Priced { .. }
    ));
    assert_eq!(
        record_containers_observation(&mut intake, recovered, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice)
    );
    assert_public_state(&intake, check, key, 72, PublicState::Unavailable)?;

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
    assert_public_state(&intake, check, key, 73, PublicState::Unavailable)?;
    Ok(())
}

/// Check both sides of the exact threshold through the public intake. The
/// exact-threshold positive result is deliberately unpriced; the other side
/// is an accepted known-zero result.
fn assert_threshold_boundary(
    check: ContainerCheck,
    key: &ResourceKey,
    evidence: ContainersEvidence,
    exact_threshold: i128,
    savings: i128,
) -> Result<(), Box<dyn Error>> {
    let at_threshold = observation(check, key, evidence, 50, exact_threshold);
    assert_eq!(
        at_threshold.classification,
        Classification::Priced {
            monthly_savings: savings
        }
    );
    let mut at_threshold_intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut at_threshold_intake, at_threshold, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice)
    );
    assert_public_state(
        &at_threshold_intake,
        check,
        key,
        50,
        PublicState::Unavailable,
    )?;

    let above_threshold = observation(check, key, evidence, 51, exact_threshold + 1);
    assert_eq!(
        above_threshold.classification,
        Classification::BelowThreshold {
            monthly_savings: savings
        }
    );
    let mut above_threshold_intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut above_threshold_intake, above_threshold, SECTION),
        Ok(ContainersIntakeOutcome::Published)
    );
    assert_public_state(
        &above_threshold_intake,
        check,
        key,
        51,
        PublicState::KnownZero,
    )?;
    Ok(())
}

#[test]
fn deployed_idle_node_group_is_explicitly_unpriced() -> Result<(), Box<dyn Error>> {
    let key = idle_key()?;
    let evidence = idle_evidence(2);
    let measured = observation(ContainerCheck::IdleEksNodeGroup, &key, evidence, 1, 100);
    assert_eq!(
        measured.classification,
        Classification::Priced {
            monthly_savings: 300
        }
    );
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, measured, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice)
    );
    assert_public_state(
        &intake,
        ContainerCheck::IdleEksNodeGroup,
        &key,
        1,
        PublicState::Unavailable,
    )
}

#[test]
fn deployed_low_requested_cpu_is_explicitly_unpriced() -> Result<(), Box<dyn Error>> {
    let key = service_key()?;
    let evidence = service_evidence(2_000);
    let measured = observation(ContainerCheck::LowRequestedCpu, &key, evidence, 1, 100);
    assert_eq!(
        measured.classification,
        Classification::Priced {
            monthly_savings: 400
        }
    );
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, measured, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice)
    );
    assert_public_state(
        &intake,
        ContainerCheck::LowRequestedCpu,
        &key,
        1,
        PublicState::Unavailable,
    )
}

#[test]
fn idle_node_group_public_lifecycle() -> Result<(), Box<dyn Error>> {
    exercise_lifecycle(
        ContainerCheck::IdleEksNodeGroup,
        &idle_key()?,
        idle_evidence(2),
        idle_evidence(40),
    )
}

#[test]
fn low_requested_cpu_public_lifecycle() -> Result<(), Box<dyn Error>> {
    exercise_lifecycle(
        ContainerCheck::LowRequestedCpu,
        &service_key()?,
        service_evidence(2_000),
        service_evidence(10_000),
    )
}

#[test]
fn missing_measurements_and_dependency_scope_fail_closed_for_both_ids() -> Result<(), Box<dyn Error>>
{
    let idle_key = idle_key()?;
    let mut missing_node_count = idle_evidence(2);
    missing_node_count.provisioned_nodes = None;
    assert_missing_measurement_and_scope_fail_closed(
        ContainerCheck::IdleEksNodeGroup,
        &idle_key,
        idle_evidence(2),
        idle_evidence(40),
        missing_node_count,
        NotAssessedReason::MissingNodeCount,
    )?;

    let service_key = service_key()?;
    let mut missing_observed_cpu = service_evidence(2_000);
    missing_observed_cpu.observed_avg_cpu_utilization_bp = None;
    assert_missing_measurement_and_scope_fail_closed(
        ContainerCheck::LowRequestedCpu,
        &service_key,
        service_evidence(2_000),
        service_evidence(10_000),
        missing_observed_cpu,
        NotAssessedReason::MissingObservedCpu,
    )
}

#[test]
fn exact_threshold_boundaries_for_both_deployed_ids() -> Result<(), Box<dyn Error>> {
    assert_threshold_boundary(
        ContainerCheck::IdleEksNodeGroup,
        &idle_key()?,
        idle_evidence(2),
        300,
        300,
    )?;
    assert_threshold_boundary(
        ContainerCheck::LowRequestedCpu,
        &service_key()?,
        service_evidence(2_000),
        400,
        400,
    )
}

#[test]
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
            ..service_evidence(2_000)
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
