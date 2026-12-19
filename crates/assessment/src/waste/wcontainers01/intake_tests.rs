// Container consumer boundary tests. Measured waste is never treated as a
// monetary claim without an exact, dated published price offer. The currently
// published catalog has no supported EKS node-group or ECS service offer.

const SECTION: &str = "containers_waste";

fn require<T>(value: Option<T>, message: &str) -> T {
    match value {
        Some(value) => value,
        None => panic!("{message}"),
    }
}

fn require_ok<T, E: std::fmt::Debug>(value: Result<T, E>, message: &str) -> T {
    match value {
        Ok(value) => value,
        Err(error) => panic!("{message}: {error:?}"),
    }
}

fn node_group_key() -> ResourceKey {
    require_ok(
        resource_key("123456789012", "us-east-1", "AWS::EKS::Nodegroup", "ng-1"),
        "valid node group key",
    )
}

fn service_key() -> ResourceKey {
    require_ok(
        resource_key("123456789012", "us-east-1", "AWS::ECS::Service", "service-1"),
        "valid ECS service key",
    )
}

fn idle_evidence(utilization_pct: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CloudWatch),
        price_provenance: Some(PriceProvenance::NodeMonthlyCost),
        provisioned_nodes: Some(3),
        // Deliberately only an untrusted fixture scalar, not a catalog quote.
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
        // Deliberately only an untrusted fixture scalar, not a catalog quote.
        cpu_rate_per_cpu_unit_month: Some(1),
        lookback_hours: Some(24),
        cleanup_blocked: false,
    }
}

fn idle_observation<'a>(
    resource: &'a ResourceKey,
    evidence: ContainersEvidence,
    period: u64,
) -> ContainersObservation<'a> {
    let observed_at_ms = require_ok(period.checked_mul(1_000).ok_or("timestamp overflow"), "bounded test timestamp");
    ContainersObservation {
        check: ContainerCheck::IdleEksNodeGroup,
        resource,
        evidence_source: b"cloudwatch:ContainerInsights:node_cpu_utilization",
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        period,
        observed_at_ms,
        threshold: 100,
        classification: classify(CheckId::IdleEksNodeGroup, evidence, 100),
        evidence,
    }
}

fn service_observation<'a>(
    resource: &'a ResourceKey,
    evidence: ContainersEvidence,
    period: u64,
) -> ContainersObservation<'a> {
    let observed_at_ms = require_ok(period.checked_mul(1_000).ok_or("timestamp overflow"), "bounded test timestamp");
    ContainersObservation {
        check: ContainerCheck::LowRequestedCpu,
        resource,
        evidence_source: b"ecs:TaskDefinition+cloudwatch:ECSServiceCpuUtilizationAverage",
        evidence_reference: EvidenceReference::from_bytes([9; 32]),
        period,
        observed_at_ms,
        threshold: 100,
        classification: classify(CheckId::LowRequestedCpu, evidence, 100),
        evidence,
    }
}

fn view(intake: &ContainersIntake) -> ViewBuilder<'_> {
    require_ok(intake.view(), "current container view")
}

#[test]
fn measured_idle_node_group_without_catalog_offer_is_not_assessed_for_savings() {
    let key = node_group_key();
    let mut intake = ContainersIntake::new();
    let foreign_key = require_ok(resource_key("999999999999", "us-east-1", "AWS::EKS::Nodegroup", "ng-1"), "valid foreign account key");
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, idle_evidence(2), 1), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "unpriced result is retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().rule_id(), IDLE_NODE_GROUP_RULE_ID);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().context().eligibility(), Eligibility::Eligible);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().coverage_class(), CoverageClass::Fresh);
    let builder = view(&intake);
    let identity = ContainersFindingIdentity { check: ContainerCheck::IdleEksNodeGroup, resource: &key, period: 1 };
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&foreign_key, ContainerCheck::IdleEksNodeGroup, 1),
            SECTION,
            &mut String::new(), "USD", BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::IdentityNotBound),
    ));
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&key, ContainerCheck::IdleEksNodeGroup, 2),
            SECTION,
            &mut String::new(), "USD", BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::IdentityNotBound),
    ));
    let mut amount = String::new();
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &identity,
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::NoPricedAmount),
    ));
}

#[test]
fn measured_low_cpu_service_without_catalog_offer_is_not_assessed_for_savings() {
    let key = service_key();
    let mut intake = ContainersIntake::new();
    let foreign_key = require_ok(resource_key("999999999999", "us-east-1", "AWS::ECS::Service", "service-1"), "valid foreign account key");
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, service_evidence(2_000), 1), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "unpriced result is retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().context().eligibility(), Eligibility::Eligible);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().coverage_class(), CoverageClass::Fresh);
    let builder = view(&intake);
    let identity = ContainersFindingIdentity { check: ContainerCheck::LowRequestedCpu, resource: &key, period: 1 };
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&foreign_key, ContainerCheck::LowRequestedCpu, 1),
            SECTION,
            &mut String::new(), "USD", BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::IdentityNotBound),
    ));
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&key, ContainerCheck::LowRequestedCpu, 2),
            SECTION,
            &mut String::new(), "USD", BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::IdentityNotBound),
    ));
    let mut amount = String::new();
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &identity,
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::NoPricedAmount),
    ));
}

#[test]
fn missing_observed_ecs_cpu_is_retained_as_unavailable() {
    let key = service_key();
    let mut evidence = service_evidence(2_000);
    evidence.observed_avg_cpu_utilization_bp = None;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, evidence, 1),
            SECTION,
        ),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(
            NotAssessedReason::MissingObservedCpu,
        ))),
    );
    let section = require(view(&intake).section(SECTION), "missing telemetry retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
}

#[test]
fn unpriced_signal_replaces_stale_counterexample_and_active_evidence_recovers_zero() {
    let key = node_group_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, idle_evidence(40), 1), SECTION),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, idle_evidence(2), 2), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let section = require(view(&intake).section(SECTION), "signal supersedes stale zero");
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().context().eligibility(), Eligibility::Eligible);
    assert_eq!(section.status(), SectionStatus::Unavailable);

    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, idle_evidence(40), 3), SECTION),
        Ok(ContainersIntakeOutcome::Replaced),
    );
    let recovered = require(view(&intake).section(SECTION), "active counterexample supersedes signal");
    assert_eq!(recovered.findings().len(), 1);
    assert_eq!(require(recovered.findings().first(), "finding exists").finding().period(), 3);
    assert_eq!(require(recovered.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::KnownZero);
    assert_eq!(recovered.status(), SectionStatus::Complete);
}

#[test]
fn unpriced_signal_does_not_hide_a_distinct_active_counterexample() {
    let priced_signal = node_group_key();
    let active = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::EKS::Nodegroup",
        "ng-active",
    );
    let active = require_ok(active, "valid active resource key");
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&priced_signal, idle_evidence(2), 1),
            SECTION,
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&active, idle_evidence(40), 1),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "both identities retained");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 2);
    let signal = require(
        section
            .findings()
            .iter()
            .find(|item| item.resource() == &priced_signal),
        "signal identity retained",
    );
    assert_eq!(signal.finding().envelope().amount_basis(), AmountBasis::Absent);
    let counterexample = require(
        section
            .findings()
            .iter()
            .find(|item| item.resource() == &active),
        "active counterexample retained independently",
    );
    assert_eq!(
        counterexample.finding().envelope().amount_basis(),
        AmountBasis::KnownZero,
    );
}

#[test]
fn active_counterexamples_are_known_zero_not_price_claims() {
    // Active counterexamples are complete decisions with known-zero amounts;
    // they cannot be confused with measured signals lacking price authority.
    let node = node_group_key();
    let service = service_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 1), "idle"),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&service, service_evidence(10_000), 1), "cpu"),
        Ok(ContainersIntakeOutcome::Published),
    );
    for (section_id, rule_id) in [
        ("idle", IDLE_NODE_GROUP_RULE_ID),
        ("cpu", LOW_REQUESTED_CPU_RULE_ID),
    ] {
        let builder = view(&intake);
        let section = require(builder.section(section_id), "active evidence section");
        assert_eq!(section.status(), SectionStatus::Complete);
        assert_eq!(section.findings().len(), 1);
        assert_eq!(require(section.findings().first(), "finding exists").finding().rule_id(), rule_id);
        assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::KnownZero);
    }
}

#[test]
fn same_section_retains_each_distinct_consumer_identity() {
    let node = node_group_key();
    let other_node = require_ok(resource_key("123456789012", "us-east-1", "AWS::EKS::Nodegroup", "ng-2"), "valid second node group key");
    let service = service_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 1), SECTION), Ok(ContainersIntakeOutcome::Published));
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&other_node, idle_evidence(40), 1), SECTION), Ok(ContainersIntakeOutcome::Published));
    assert_eq!(record_containers_observation(&mut intake, service_observation(&service, service_evidence(10_000), 1), SECTION), Ok(ContainersIntakeOutcome::Published));
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 1), SECTION), Ok(ContainersIntakeOutcome::Duplicate));

    let mut missing = idle_evidence(2);
    missing.lookback_hours = None;
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&node, missing, 2), SECTION), Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingLookback))));
    let section = require(view(&intake).section(SECTION), "all findings remain inspectable");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 3);
    assert!(section.findings().iter().any(|item| item.finding().rule_id() == IDLE_NODE_GROUP_RULE_ID && item.resource() == &node && item.finding().envelope().amount_basis() == AmountBasis::Absent));
    assert!(section.findings().iter().any(|item| item.finding().rule_id() == IDLE_NODE_GROUP_RULE_ID && item.resource() == &other_node && item.finding().envelope().amount_basis() == AmountBasis::KnownZero));
    assert!(section.findings().iter().any(|item| item.finding().rule_id() == LOW_REQUESTED_CPU_RULE_ID && item.resource() == &service && item.finding().envelope().amount_basis() == AmountBasis::KnownZero));
}

#[test]
fn stale_scope_and_lookback_marks_only_the_affected_container_unknown() {
    let node = node_group_key();
    let other_node = require_ok(resource_key("123456789012", "us-east-1", "AWS::EKS::Nodegroup", "ng-2"), "valid second node group key");
    let service = service_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 1), SECTION), Ok(ContainersIntakeOutcome::Published));
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&other_node, idle_evidence(40), 1), SECTION), Ok(ContainersIntakeOutcome::Published));
    assert_eq!(record_containers_observation(&mut intake, service_observation(&service, service_evidence(10_000), 1), SECTION), Ok(ContainersIntakeOutcome::Published));
    let mut missing = idle_evidence(2);
    missing.lookback_hours = None;
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&node, missing, 2), SECTION), Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingLookback))));

    let section = require(view(&intake).section(SECTION), "partial section remains inspectable");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 3);
    let node_finding = require(section.findings().iter().find(|item| item.finding().rule_id() == IDLE_NODE_GROUP_RULE_ID && item.resource() == &node), "affected identity retained");
    assert_eq!(node_finding.finding().period(), 2);
    assert_eq!(node_finding.finding().envelope().amount_basis(), AmountBasis::Absent);
    let cpu_finding = require(section.findings().iter().find(|item| item.finding().rule_id() == LOW_REQUESTED_CPU_RULE_ID), "unrelated identity retained");
    assert_eq!(cpu_finding.finding().period(), 1);
    assert_eq!(cpu_finding.finding().envelope().amount_basis(), AmountBasis::KnownZero);
}

#[test]
fn all_unknown_subjects_make_section_unavailable_not_partial() {
    let node = node_group_key();
    let service = service_key();
    let mut intake = ContainersIntake::new();
    let mut missing_node = idle_evidence(2);
    missing_node.lookback_hours = None;
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&node, missing_node, 1), SECTION), Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingLookback))));
    let mut missing_service = service_evidence(2_000);
    missing_service.lookback_hours = None;
    assert_eq!(record_containers_observation(&mut intake, service_observation(&service, missing_service, 1), SECTION), Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingLookback))));

    let section = require(view(&intake).section(SECTION), "unknown results remain represented");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 2);
    assert!(section.findings().iter().all(|item| item.finding().envelope().amount_basis() == AmountBasis::Absent));
}

#[test]
fn missing_lookback_is_recorded_unavailable_with_no_savings() {
    let key = node_group_key();
    let mut evidence = idle_evidence(2);
    evidence.lookback_hours = None;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, evidence, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingLookback))),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "unknown result retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
}

#[test]
fn missing_service_dependency_scope_is_unknown_for_only_its_subject() {
    let key = service_key();
    let mut evidence = service_evidence(2_000);
    evidence.subject_kind = None;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, evidence, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingSubjectKind))),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "missing dependency scope retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
}

#[test]
fn no_catalog_quote_is_unavailable_for_both_distinct_check_ids() {
    assert!(!has_supported_monthly_offer(CheckId::IdleEksNodeGroup));
    assert!(!has_supported_monthly_offer(CheckId::LowRequestedCpu));
    assert_eq!(IDLE_NODE_GROUP_RULE_ID, b"wcontainers01.idle_eks_node_group");
    assert_eq!(LOW_REQUESTED_CPU_RULE_ID, b"wcontainers01.low_requested_cpu");
}

#[test]
fn complete_measurement_recovery_is_preserved_but_stays_unpriced() {
    let key = node_group_key();
    let mut intake = ContainersIntake::new();
    let mut missing = idle_evidence(2);
    missing.lookback_hours = None;
    assert!(matches!(
        record_containers_observation(&mut intake, idle_observation(&key, missing, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(_)),
    ));
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, idle_evidence(2), 2), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "recovered observation remains unpriced");
    // Retained factual telemetry is inspectable, but it is not assessed coverage.
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().context().eligibility(), Eligibility::Eligible);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().coverage_class(), CoverageClass::Fresh);
    assert!(current_savings_recommendation(
        &builder,
        &ContainersFindingIdentity::new(&key, ContainerCheck::IdleEksNodeGroup, 2),
        SECTION,
        &mut String::new(),
        "USD",
        BillingPeriod::Monthly,
    ).is_err());
}

#[test]
fn partial_section_still_projects_a_distinct_assessed_consumer_identity() {
    // Per-ID projection ignores section-wide Partial/Unavailable status but
    // still rejects an identity without a matching finding or priced amount.
    let unavailable_node = node_group_key();
    let assessed_node = require_ok(resource_key("123456789012", "us-east-1", "AWS::EKS::Nodegroup", "ng-2"), "valid second node group key");
    let mut intake = ContainersIntake::new();
    let mut missing = idle_evidence(2);
    missing.lookback_hours = None;
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&unavailable_node, missing, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingLookback))),
    );
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&assessed_node, idle_evidence(40), 1), SECTION),
        Ok(ContainersIntakeOutcome::Published),
    );

    let builder = view(&intake);
    let section = require(builder.section(SECTION), "section contains both subject outcomes");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 2);
    let assessed_identity = ContainersFindingIdentity::new(&assessed_node, ContainerCheck::IdleEksNodeGroup, 1);
    let mut amount = String::new();
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &assessed_identity,
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::NoPricedAmount),
    ));
    assert!(amount.is_empty());

    // Wrong subject and stale period are consumer-visible non-matches, even
    // though this partial section contains findings for both scopes.
    let other_account = require_ok(resource_key("999999999999", "us-east-1", "AWS::EKS::Nodegroup", "ng-2"), "valid foreign account key");
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&other_account, ContainerCheck::IdleEksNodeGroup, 1),
            SECTION,
            &mut String::new(), "USD", BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::IdentityNotBound),
    ));
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&assessed_node, ContainerCheck::IdleEksNodeGroup, 2),
            SECTION,
            &mut String::new(), "USD", BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::IdentityNotBound),
    ));
}

#[test]
fn ecs_measurement_recovery_is_preserved_but_stays_unpriced() {
    let key = service_key();
    let mut intake = ContainersIntake::new();
    let mut missing = service_evidence(2_000);
    missing.lookback_hours = None;
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, missing, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(
            NotAssessedReason::MissingLookback,
        ))),
    );
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, service_evidence(2_000), 2), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "recovered ECS result remains visible");
    // Retained factual telemetry is inspectable, but it is not assessed coverage.
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().context().eligibility(), Eligibility::Eligible);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().coverage_class(), CoverageClass::Fresh);
    assert!(current_savings_recommendation(
        &builder,
        &ContainersFindingIdentity::new(&key, ContainerCheck::LowRequestedCpu, 2),
        SECTION,
        &mut String::new(),
        "USD",
        BillingPeriod::Monthly,
    ).is_err());
}

#[test]
fn low_cpu_missing_after_active_evidence_recovery_and_duplicate_keep_current_identity() {
    let key = service_key();
    let mut intake = ContainersIntake::new();

    // Establish a valid active counterexample first; an unknown later sample
    // must retire this identity rather than leave its known-zero result stale.
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, service_evidence(10_000), 1),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let initial = require(view(&intake).section(SECTION), "initial low-CPU finding");
    assert_eq!(initial.status(), SectionStatus::Complete);
    assert_eq!(initial.findings().len(), 1);
    assert_eq!(require(initial.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::KnownZero);

    let mut missing = service_evidence(2_000);
    missing.lookback_hours = None;
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, missing, 2),
            SECTION,
        ),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(
            NotAssessedReason::MissingLookback,
        ))),
    );
    let unavailable = require(view(&intake).section(SECTION), "missing interval replaces prior result");
    assert_eq!(unavailable.status(), SectionStatus::Unavailable);
    assert_eq!(unavailable.findings().len(), 1);
    assert_eq!(require(unavailable.findings().first(), "finding exists").finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(require(unavailable.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(unavailable.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);

    // Recovery on a complete active sample removes the stale unknown and is
    // idempotent at the intake boundary, with exactly one current finding.
    let recovered = service_observation(&key, service_evidence(10_000), 3);
    assert_eq!(
        record_containers_observation(&mut intake, recovered, SECTION),
        Ok(ContainersIntakeOutcome::Replaced),
    );
    assert_eq!(
        record_containers_observation(&mut intake, recovered, SECTION),
        Ok(ContainersIntakeOutcome::Duplicate),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "recovery remains current after duplicate");
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 3);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::KnownZero);
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&key, ContainerCheck::LowRequestedCpu, 3),
            SECTION,
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::NoPricedAmount),
    ));

    // The actual report consumer also exposes only the recovered finding; no
    // stale missing interval or fictitious price enters the public artifact.
    let safe = require_ok(
        share_view(&builder.finish(), &RedactionPolicy::new(&[], &[], &[])),
        "share-safe consumer accepts recovered evidence",
    );
    let findings = safe.findings().collect::<Vec<_>>();
    assert_eq!(findings.len(), 1);
    assert_eq!(require(findings.first(), "public finding exists").resource_id(), Some("service-1"));
    assert_eq!(
        require(findings.first(), "public finding exists")
            .rule_id()
            .and_then(|value| value.as_array())
            .map(|bytes| bytes.iter().filter_map(serde_json::Value::as_u64).collect::<Vec<_>>()),
        Some(
            LOW_REQUESTED_CPU_RULE_ID
                .iter()
                .map(|byte| u64::from(*byte))
                .collect(),
        ),
    );
    assert_eq!(require(findings.first(), "public finding exists").amount_basis(), Some("known-zero"));
    assert_eq!(require(findings.first(), "public finding exists").amount_micros(), None);
}

#[test]
fn protected_low_cpu_signal_suppresses_cleanup_and_unpriced_savings_guidance() {
    let key = service_key();
    let mut evidence = service_evidence(2_000);
    evidence.cleanup_blocked = true;
    let observation = service_observation(&key, evidence, 1);
    assert_eq!(observation.classification, Classification::Protected);

    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "protected signal remains visible");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().context().eligibility(), Eligibility::Eligible);
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&key, ContainerCheck::LowRequestedCpu, 1),
            SECTION,
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::NoPricedAmount),
    ));
}

#[test]
fn foreign_hourly_ec2_rate_is_not_accepted_for_monthly_container_savings() {
    let key = service_key();
    let mut observation = service_observation(&key, service_evidence(2_000), 1);
    observation.evidence_source = b"ecs:TaskDefinition+cloudwatch:ECSServiceCpuUtilizationAverage+EC2:USD/hour";
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::EvidenceSourceMismatch),
    );
    assert!(intake.entries().is_empty());
    assert!(view(&intake).section(SECTION).is_none());

    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, service_evidence(2_000), 2),
            SECTION,
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let section = require(view(&intake).section(SECTION), "telemetry recovery retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
}

#[test]
fn foreign_container_price_source_is_rejected_for_ecs_too() {
    let key = service_key();
    let mut observation = service_observation(&key, service_evidence(2_000), 1);
    observation.evidence_source = b"foreign-offer:caller-supplied-monthly-usd";
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::EvidenceSourceMismatch),
    );
    assert!(intake.entries().is_empty());
    assert!(view(&intake).section(SECTION).is_none());

    // A fresh, correctly scoped measurement is retained after the rejected
    // source, but remains not-assessed because no exact ECS offer is cataloged.
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, service_evidence(2_000), 2),
            SECTION,
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let section = require(view(&intake).section(SECTION), "fresh service evidence retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
}

#[test]
fn wrong_offer_source_is_rejected_without_mutating_the_consumer() {
    let key = node_group_key();
    let mut intake = ContainersIntake::new();

    // Establish a current, measurement-only counterexample first. A foreign
    // monthly USD label must neither replace it nor publish a guessed quote.
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(40), 1),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let mut forged = idle_observation(&key, idle_evidence(2), 2);
    forged.evidence_source = b"foreign-offer:caller-supplied-monthly-usd";
    assert_eq!(
        record_containers_observation(&mut intake, forged, SECTION),
        Err(ContainersIntakeError::EvidenceSourceMismatch),
    );
    let unchanged = require(view(&intake).section(SECTION), "rejected quote leaves current counterexample");
    assert_eq!(unchanged.status(), SectionStatus::Complete);
    assert_eq!(unchanged.findings().len(), 1);
    assert_eq!(require(unchanged.findings().first(), "current finding exists").finding().period(), 1);
    assert_eq!(require(unchanged.findings().first(), "current finding exists").finding().envelope().amount_basis(), AmountBasis::KnownZero);

    // Correctly scoped low-utilization telemetry is retained, but cannot be
    // priced without an exact catalog offer. Active telemetry then recovers
    // the same identity to an assessed known-zero counterexample.
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(2), 3),
            SECTION,
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let unpriced = require(view(&intake).section(SECTION), "valid telemetry recovery is preserved unpriced");
    assert_eq!(unpriced.status(), SectionStatus::Unavailable);
    assert_eq!(unpriced.findings().len(), 1);
    assert_eq!(require(unpriced.findings().first(), "unpriced finding exists").finding().period(), 3);
    assert_eq!(require(unpriced.findings().first(), "unpriced finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);

    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(40), 4),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Replaced),
    );
    let recovered = require(view(&intake).section(SECTION), "active counterexample recovers same identity");
    assert_eq!(recovered.status(), SectionStatus::Complete);
    assert_eq!(recovered.findings().len(), 1);
    assert_eq!(require(recovered.findings().first(), "recovered finding exists").finding().period(), 4);
    assert_eq!(require(recovered.findings().first(), "recovered finding exists").finding().envelope().amount_basis(), AmountBasis::KnownZero);
}

#[test]
fn wrong_price_kind_is_not_assessed_and_does_not_fall_back_to_rate() {
    let key = service_key();
    let mut evidence = service_evidence(2_000);
    evidence.price_provenance = Some(PriceProvenance::NodeMonthlyCost);
    let mut intake = ContainersIntake::new();
    let mut observation = service_observation(&key, evidence, 1);
    observation.evidence_source = b"ecs-task-definition+cloudwatch+ec2-hourly-usd";
    assert_eq!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::EvidenceSourceMismatch),
    );
    assert!(intake.entries().is_empty());
    observation.evidence_source = b"ecs:TaskDefinition+cloudwatch:ECSServiceCpuUtilizationAverage";
    assert_eq!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::InvalidPriceProvenance))),
    );
    let builder = view(&intake);
    let section = require(builder.section(SECTION), "invalid quote scope retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, service_evidence(2_000), 2),
            SECTION,
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let recovered = require(view(&intake).section(SECTION), "correctly typed evidence recovered");
    assert_eq!(recovered.status(), SectionStatus::Unavailable);
    assert_eq!(recovered.findings().len(), 1);
    assert_eq!(require(recovered.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(recovered.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    assert!(current_savings_recommendation(
        &view(&intake),
        &ContainersFindingIdentity::new(&key, ContainerCheck::LowRequestedCpu, 2),
        SECTION,
        &mut String::new(),
        "USD",
        BillingPeriod::Monthly,
    ).is_err());
}

#[test]
fn wrong_resource_kind_is_rejected_before_any_finding_is_written() {
    let node = node_group_key();
    let evidence = service_evidence(2_000);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&node, evidence, 1), SECTION),
        Err(ContainersIntakeError::SubjectKindMismatch),
    );
    assert!(intake.entries().is_empty());
}

#[test]
fn price_classification_quote_dependency_is_explicit() {
    assert!(super::classification_requires_monthly_offer(Classification::Priced { monthly_savings: 1 }));
    assert!(super::classification_requires_monthly_offer(Classification::BelowThreshold { monthly_savings: 0 }));
    assert!(super::classification_requires_monthly_offer(Classification::Protected));
    assert!(!super::classification_requires_monthly_offer(Classification::NoWaste));
    assert!(!super::classification_requires_monthly_offer(Classification::NotEligible));
    assert!(!super::classification_requires_monthly_offer(Classification::NotAssessed(NotAssessedReason::MissingLookback)));
    for check in [CheckId::IdleEksNodeGroup, CheckId::LowRequestedCpu] {
        assert!(super::requires_unavailable_monthly_offer(
            check,
            Classification::Priced { monthly_savings: 1 },
        ));
        assert!(super::requires_unavailable_monthly_offer(
            check,
            Classification::BelowThreshold { monthly_savings: 0 },
        ));
        assert!(super::requires_unavailable_monthly_offer(
            check,
            Classification::Protected,
        ));
        assert!(!super::requires_unavailable_monthly_offer(check, Classification::NoWaste));
        assert!(!super::requires_unavailable_monthly_offer(check, Classification::NotEligible));
        assert!(!super::requires_unavailable_monthly_offer(
            check,
            Classification::NotAssessed(NotAssessedReason::MissingLookback),
        ));
    }
}

#[test]
fn price_dependent_zero_and_protected_results_are_not_claimed_without_quotes() {
    let node = node_group_key();
    let mut intake = ContainersIntake::new();

    // Below-threshold depends on multiplying by the caller's unverified node
    // price just as much as a positive savings result does.
    let mut below = idle_observation(&node, idle_evidence(2), 1);
    below.threshold = 301;
    below.classification = classify(below.check.check_id(), below.evidence, below.threshold);
    assert_eq!(below.classification, Classification::BelowThreshold { monthly_savings: 300 });
    assert_eq!(record_containers_observation(&mut intake, below, SECTION), Err(ContainersIntakeError::UnsupportedCatalogPrice));

    // Protection cannot turn an unverified quote-derived threshold amount into
    // a known-zero or fully assessed result either.
    let mut protected_evidence = idle_evidence(2);
    protected_evidence.cleanup_blocked = true;
    let mut protected = idle_observation(&node, protected_evidence, 2);
    assert_eq!(protected.classification, Classification::Protected);
    assert_eq!(record_containers_observation(&mut intake, protected, SECTION), Err(ContainersIntakeError::UnsupportedCatalogPrice));

    let section = require(view(&intake).section(SECTION), "both telemetry outcomes are retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists").finding().period(), 2);
    assert_eq!(require(section.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::Absent);
    let identity = ContainersFindingIdentity::new(&node, ContainerCheck::IdleEksNodeGroup, 2);
    assert!(matches!(
        current_savings_recommendation(
            &view(&intake), &identity, SECTION, &mut String::new(), "USD", BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::NoPricedAmount),
    ));

    // Fresh measurement-only counterevidence needs no quote and replaces the
    // same subject's unpriced result with an explicitly known-zero outcome.
    assert_eq!(record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 3), SECTION), Ok(ContainersIntakeOutcome::Replaced));
    let recovered = require(view(&intake).section(SECTION), "active measurement supersedes unpriced result");
    assert_eq!(recovered.status(), SectionStatus::Complete);
    assert_eq!(recovered.findings().len(), 1);
    assert_eq!(require(recovered.findings().first(), "finding exists").finding().period(), 3);
    assert_eq!(require(recovered.findings().first(), "finding exists").finding().envelope().amount_basis(), AmountBasis::KnownZero);
}

#[test]
fn savings_projection_requires_usd_monthly_and_clears_stale_amount() {
    let key = node_group_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, idle_evidence(40), 1), SECTION),
        Ok(ContainersIntakeOutcome::Published),
    );
    let identity = ContainersFindingIdentity::new(&key, ContainerCheck::IdleEksNodeGroup, 1);
    let builder = view(&intake);
    let mut amount = String::from("stale");
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &identity,
            SECTION,
            &mut amount,
            "EUR",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::InvalidCurrency),
    ));
    assert!(amount.is_empty());
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &identity,
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Hourly,
        ),
        Err(ContainersProjectionError::InvalidBillingPeriod),
    ));
    assert!(amount.is_empty());
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &identity,
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::NoPricedAmount),
    ));
    assert!(amount.is_empty());
}

#[test]
fn rule_ids_remain_distinct_and_stable() {
    assert_eq!(IDLE_NODE_GROUP_RULE_ID, b"wcontainers01.idle_eks_node_group");
    assert_eq!(LOW_REQUESTED_CPU_RULE_ID, b"wcontainers01.low_requested_cpu");
    assert_eq!(RULE_VERSION, b"1");
}
