// Container consumer boundary tests. Measured waste is never treated as a
// monetary claim without an exact, dated published price offer. The currently
// published catalog has no supported EKS node-group or ECS service offer.

const SECTION: &str = "containers_waste";

fn node_group_key() -> ResourceKey {
    resource_key("123456789012", "us-east-1", "AWS::EKS::Nodegroup", "ng-1")
        .expect("valid node group key")
}

fn service_key() -> ResourceKey {
    resource_key("123456789012", "us-east-1", "AWS::ECS::Service", "service-1")
        .expect("valid ECS service key")
}

fn idle_evidence(utilization_pct: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CloudWatch),
        price_provenance: Some(PriceProvenance::NodeMonthlyCost),
        provisioned_nodes: Some(3),
        // Arithmetic fixture only; this is not a published monthly quote.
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
        // Arithmetic fixture only; this is not a published monthly quote.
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
    ContainersObservation {
        check: ContainerCheck::IdleEksNodeGroup,
        resource,
        evidence_source: b"cloudwatch:NodeGroupUtilization",
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        period,
        observed_at_ms: period * 1_000,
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
    ContainersObservation {
        check: ContainerCheck::LowRequestedCpu,
        resource,
        evidence_source: b"ecs:TaskDefinitionCpu+cloudwatch:ECSServiceCpuUtilizationAverage",
        evidence_reference: EvidenceReference::from_bytes([9; 32]),
        period,
        observed_at_ms: period * 1_000,
        threshold: 100,
        classification: classify(CheckId::LowRequestedCpu, evidence, 100),
        evidence,
    }
}

fn view(intake: &ContainersIntake) -> ViewBuilder<'_> {
    intake.view().expect("current container view")
}

#[test]
fn measured_idle_node_group_without_catalog_offer_is_not_assessed_for_savings() {
    let key = node_group_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, idle_evidence(2), 1), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake);
    let section = builder.section(SECTION).expect("unpriced result is retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(section.findings()[0].finding().rule_id(), IDLE_NODE_GROUP_RULE_ID);
    assert_eq!(section.findings()[0].finding().period(), 1);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
    let builder = view(&intake);
    let identity = ContainersFindingIdentity { check: ContainerCheck::IdleEksNodeGroup, resource: &key, period: 1 };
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
        Err(ContainersProjectionError::SectionNotCurrent),
    ));
}

#[test]
fn measured_low_cpu_service_without_catalog_offer_is_not_assessed_for_savings() {
    let key = service_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, service_evidence(2_000), 1), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake);
    let section = builder.section(SECTION).expect("unpriced result is retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(section.findings()[0].finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(section.findings()[0].finding().period(), 1);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
    let builder = view(&intake);
    let identity = ContainersFindingIdentity { check: ContainerCheck::LowRequestedCpu, resource: &key, period: 1 };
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
        Err(ContainersProjectionError::SectionNotCurrent),
    ));
}

#[test]
fn unavailable_unpriced_container_findings_keep_exact_public_identity() {
    let node = node_group_key();
    let service = service_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(2), 1), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&service, service_evidence(2_000), 1), SECTION),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );

    let builder = view(&intake);
    let section = builder.section(SECTION).expect("current unpriced section");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    let report_view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let safe = share_view(&report_view, &policy).expect("public report consumer");
    assert!(safe.sections().any(|section| {
        section.id() == Some(SECTION) && section.status() == Some("unavailable")
    }));

    let findings = safe.findings().collect::<Vec<_>>();
    assert_eq!(findings.len(), 2);
    for (kind, id, rule_id) in [
        ("AWS::EKS::Nodegroup", "ng-1", IDLE_NODE_GROUP_RULE_ID),
        ("AWS::ECS::Service", "service-1", LOW_REQUESTED_CPU_RULE_ID),
    ] {
        let matches = findings.iter().filter(|finding| {
            finding.resource_type() == Some(kind)
                && finding.resource_id() == Some(id)
                && finding.period() == Some(1)
                && finding.rule_id().and_then(|value| value.as_array()).is_some_and(|bytes| {
                    bytes.iter().filter_map(|byte| byte.as_u64()).collect::<Vec<_>>()
                        == rule_id.iter().map(|byte| u64::from(*byte)).collect::<Vec<_>>()
                })
        }).collect::<Vec<_>>();
        assert_eq!(matches.len(), 1, "one finding for {kind}/{id}");
        assert_eq!(matches[0].amount_basis(), Some("absent"));
        assert_eq!(matches[0].amount_micros(), None);
    }

    let report: serde_json::Value =
        serde_json::from_str(safe.json()).expect("share-safe report JSON is valid");
    let report_sections = report["sections"]
        .as_array()
        .expect("serialized report sections");
    let report_section = report_sections.iter().find(|section| section["id"] == SECTION)
        .expect("serialized container section");
    let report_findings = report_section["findings"]
        .as_array()
        .expect("serialized report findings");
    assert_eq!(report_findings.len(), 2);
    for (kind, id, rule_id) in [
        ("AWS::EKS::Nodegroup", "ng-1", IDLE_NODE_GROUP_RULE_ID),
        ("AWS::ECS::Service", "service-1", LOW_REQUESTED_CPU_RULE_ID),
    ] {
        let matches = report_findings.iter().filter(|finding| {
            finding["resource"]["kind"] == kind
                && finding["resource"]["id"] == id
                && finding["period"] == 1
                && finding["rule_id"].as_array().is_some_and(|bytes| {
                    bytes.iter().filter_map(serde_json::Value::as_u64).collect::<Vec<_>>()
                        == rule_id.iter().map(|byte| u64::from(*byte)).collect::<Vec<_>>()
                })
        }).collect::<Vec<_>>();
        assert_eq!(matches.len(), 1, "one serialized finding for {kind}/{id}");
        let amount_basis = &matches[0]["envelope"]["amount_basis"];
        assert_eq!(amount_basis["state"], "absent");
        assert!(amount_basis.get("usd_micros").is_none());
    }
}
#[test]
fn active_counterexamples_are_known_zero_not_price_claims() {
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
        let section = builder.section(section_id).expect("active evidence section");
        assert_eq!(section.status(), SectionStatus::Complete);
        assert_eq!(section.findings().len(), 1);
        assert_eq!(section.findings()[0].finding().rule_id(), rule_id);
        assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::KnownZero);
    }
}

#[test]
fn same_section_keeps_each_check_and_id_and_flows_through_report_consumers() {
    let node = node_group_key();
    let service = service_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 1), SECTION),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&service, service_evidence(10_000), 1), SECTION),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 1), SECTION),
        Ok(ContainersIntakeOutcome::Duplicate),
    );

    let builder = view(&intake);
    let section = builder.section(SECTION).expect("same-section findings");
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 2);
    let identities = [
        (IDLE_NODE_GROUP_RULE_ID, containers_subject_key(&node)),
        (LOW_REQUESTED_CPU_RULE_ID, containers_subject_key(&service)),
    ];
    for (rule_id, subject_key) in identities {
        let matching = section.findings().iter().filter(|item| {
            item.finding().rule_id() == rule_id && item.finding().subject_key() == subject_key
        }).collect::<Vec<_>>();
        assert_eq!(matching.len(), 1);
        assert_eq!(matching[0].finding().envelope().amount_basis(), AmountBasis::KnownZero);
    }

    let report_view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let safe = share_view(&report_view, &policy).expect("real share-report consumer");
    let json = safe.json();
    assert!(json.contains("wcontainers01.idle_eks_node_group"));
    assert!(json.contains("wcontainers01.low_requested_cpu"));
    let savings_csv = encode_savings_csv(&report_view, &safe, &[]).expect("real savings CSV consumer");
    assert_eq!(savings_csv, "account,amount,currency,period,coverage\\r\\n");
}

#[test]
fn missing_observation_after_success_replaces_only_that_identity() {
    let node = node_group_key();
    let service = service_key();
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&node, idle_evidence(40), 1), SECTION),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&service, service_evidence(10_000), 1), SECTION),
        Ok(ContainersIntakeOutcome::Published),
    );
    let mut missing = idle_evidence(2);
    missing.lookback_hours = None;
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&node, missing, 2), SECTION),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::MissingLookback))),
    );
    let builder = view(&intake);
    let section = builder.section(SECTION).expect("partial results retained");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 2);
    let node_finding = section.findings().iter().find(|item| item.finding().rule_id() == IDLE_NODE_GROUP_RULE_ID).expect("node identity");
    assert_eq!(node_finding.finding().period(), 2);
    assert_eq!(node_finding.finding().envelope().amount_basis(), AmountBasis::Absent);
    assert!(section.findings().iter().any(|item| item.finding().rule_id() == LOW_REQUESTED_CPU_RULE_ID && item.finding().period() == 1));
    assert!(current_savings_recommendation(&builder, &ContainersFindingIdentity::new(&node, ContainerCheck::IdleEksNodeGroup, 1), SECTION, &mut String::new(), "USD", BillingPeriod::Monthly).is_err());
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
    let section = builder.section(SECTION).expect("unknown result retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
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
    let section = builder.section(SECTION).expect("missing dependency scope retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
}

#[test]
fn no_catalog_quote_is_unavailable_for_both_distinct_check_ids() {
    assert!(!has_supported_monthly_offer(CheckId::IdleEksNodeGroup));
    assert!(!has_supported_monthly_offer(CheckId::LowRequestedCpu));
    assert_eq!(IDLE_NODE_GROUP_RULE_ID, b"wcontainers01.idle_eks_node_group");
    assert_eq!(LOW_REQUESTED_CPU_RULE_ID, b"wcontainers01.low_requested_cpu");
}

#[test]
fn complete_measurement_recovery_still_cannot_publish_fixture_rate() {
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
    let section = builder.section(SECTION).expect("recovered observation remains unpriced");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(section.findings()[0].finding().period(), 2);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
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
fn low_cpu_measurement_recovery_stays_unpriced_for_its_exact_identity() {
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
    let section = builder.section(SECTION).expect("recovered service result remains visible");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(section.findings()[0].finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(section.findings()[0].finding().period(), 2);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity::new(&key, ContainerCheck::LowRequestedCpu, 2),
            SECTION,
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(ContainersProjectionError::SectionNotCurrent),
    ));
}

#[test]
fn wrong_offer_source_is_rejected_without_mutating_the_consumer() {
    let key = node_group_key();
    let evidence = idle_evidence(2);
    let mut observation = idle_observation(&key, evidence, 1);
    observation.evidence_source = b"foreign-offer:caller-supplied-monthly-usd";
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::EvidenceSourceMismatch),
    );
    assert!(intake.entries().is_empty());
    let builder = view(&intake);
    assert!(builder.section(SECTION).is_none());
}

#[test]
fn wrong_price_kind_is_not_assessed_and_does_not_fall_back_to_rate() {
    let key = service_key();
    let mut evidence = service_evidence(2_000);
    evidence.price_provenance = Some(PriceProvenance::NodeMonthlyCost);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, evidence, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(Classification::NotAssessed(NotAssessedReason::InvalidPriceProvenance))),
    );
    let builder = view(&intake);
    let section = builder.section(SECTION).expect("invalid quote scope retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings()[0].finding().envelope().amount_basis(), AmountBasis::Absent);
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
fn rule_ids_remain_distinct_and_stable() {
    assert_eq!(IDLE_NODE_GROUP_RULE_ID, b"wcontainers01.idle_eks_node_group");
    assert_eq!(LOW_REQUESTED_CPU_RULE_ID, b"wcontainers01.low_requested_cpu");
    assert_eq!(RULE_VERSION, b"1");
}
