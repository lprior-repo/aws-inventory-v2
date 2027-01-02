use proptest::prelude::*;
const SECTION: &str = "containers_waste";

fn require<T>(value: Option<T>, message: &str) -> Result<T, TestCaseError> {
    value.ok_or_else(|| TestCaseError::fail(message.to_owned()))
}

fn require_ok<T, E: std::fmt::Debug>(
    value: Result<T, E>,
    message: &str,
) -> Result<T, TestCaseError> {
    value.map_err(|error| TestCaseError::fail(format!("{message}: {error:?}")))
}

fn node_group_key() -> Result<ResourceKey, TestCaseError> {
    resource_key("123456789012", "us-east-1", "AWS::EKS::Nodegroup", "ng-1")
        .map_err(|_| TestCaseError::fail("static node group test resource key is valid"))
}

fn pod_key() -> Result<ResourceKey, TestCaseError> {
    resource_key("123456789012", "us-east-1", "AWS::Kubernetes::Pod", "pod-1")
        .map_err(|_| TestCaseError::fail("static Kubernetes pod test resource key is valid"))
}

fn other_scope_pod_key() -> Result<ResourceKey, TestCaseError> {
    resource_key("210987654321", "us-west-2", "AWS::Kubernetes::Pod", "pod-1").map_err(|_| {
        TestCaseError::fail("static other-scope Kubernetes pod test resource key is valid")
    })
}

fn same_scope_pod_key() -> Result<ResourceKey, TestCaseError> {
    pod_key()
}

fn idle_evidence(non_system_pods: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::EksNodeGroup),
        provenance: Some(EvidenceProvenance::CompletePodPlacementHistory),
        desired_nodes: Some(3),
        max_non_system_pods_in_window: Some(non_system_pods),
        system_and_managed_pods_ignored: true,
        requested_cpu_millicores: None,
        p95_cpu_millicores: None,
        cpu_headroom_excluded: false,
        lookback_hours: Some(720),
        coverage_complete: true,
        cleanup_blocked: false,
    }
}

fn partially_covered_idle_evidence() -> ContainersEvidence {
    ContainersEvidence {
        coverage_complete: false,
        ..idle_evidence(0)
    }
}

fn pod_evidence_with_headroom_exclusion(observed_millicores: i128) -> ContainersEvidence {
    ContainersEvidence {
        cpu_headroom_excluded: true,
        ..pod_evidence(observed_millicores)
    }
}

fn pod_evidence(observed_millicores: i128) -> ContainersEvidence {
    ContainersEvidence {
        subject_kind: Some(SubjectKind::KubernetesPod),
        provenance: Some(EvidenceProvenance::CompletePodCpuTelemetry30d),
        desired_nodes: None,
        max_non_system_pods_in_window: None,
        system_and_managed_pods_ignored: false,
        requested_cpu_millicores: Some(5_000),
        p95_cpu_millicores: Some(observed_millicores),
        cpu_headroom_excluded: false,
        coverage_complete: true,
        lookback_hours: Some(720),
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
        evidence_source: b"eks:ListNodegroups+pod-placement:Complete30d;non-system-filter",
        evidence_reference: EvidenceReference::from_bytes([7; 32]),
        period,
        observed_at_ms: period * 1_000,
        threshold: 100,
        classification: classify(CheckId::IdleEksNodeGroup, evidence, 100),
        evidence,
    }
}

fn pod_observation<'a>(
    resource: &'a ResourceKey,
    evidence: ContainersEvidence,
    period: u64,
) -> ContainersObservation<'a> {
    ContainersObservation {
        check: ContainerCheck::LowRequestedCpu,
        resource,
        evidence_source: b"kubernetes:PodResources+metrics:CpuP95:Complete30d",
        evidence_reference: EvidenceReference::from_bytes([9; 32]),
        period,
        observed_at_ms: period * 1_000,
        threshold: 100,
        classification: classify(CheckId::LowRequestedCpu, evidence, 100),
        evidence,
    }
}

fn view(intake: &ContainersIntake) -> Result<ViewBuilder<'_>, TestCaseError> {
    intake
        .view()
        .map_err(|_| TestCaseError::fail("container test intake view is valid"))
}

#[test]
fn incomplete_placement_does_not_publish_a_finding_or_complete_coverage()
-> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let mut intake = ContainersIntake::new();
    let observation = idle_observation(&key, partially_covered_idle_evidence(), 1);
    assert_eq!(
        observation.classification,
        Classification::NotAssessed(NotAssessedReason::MissingPodPlacement)
    );
    assert!(matches!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingPodPlacement)
        ))
    ));
    assert!(intake.entries().is_empty());
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "incomplete placement section")?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert!(section.findings().is_empty());
    Ok(())
}

#[test]
fn measured_idle_node_group_without_catalog_offer_is_not_assessed_for_savings()
-> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(0), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "unpriced result is retained")?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert!(section.coverage_complete());
    assert!(!section.is_green());
    assert_eq!(section.findings().len(), 1);
    let finding = require(section.findings().first(), "finding exists")?;
    assert_eq!(
        finding.finding().envelope().coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(finding.finding().envelope().reason_code(), ReasonCode::None);
    assert_eq!(finding.finding().rule_id(), IDLE_NODE_GROUP_RULE_ID);
    assert_eq!(finding.finding().period(), 1);
    assert_eq!(
        finding.finding().envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    let identity = ContainersFindingIdentity {
        check: ContainerCheck::IdleEksNodeGroup,
        resource: &key,
        period: 1,
    };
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
        Ok(_),
    ));
    Ok(())
}

#[test]
fn unpriced_finding_amount_basis_before_usd_monthly() -> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(0), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let builder = view(&intake)?;
    let identity = ContainersFindingIdentity {
        check: ContainerCheck::IdleEksNodeGroup,
        resource: &key,
        period: 1,
    };
    let mut amount = String::new();
    assert!(current_savings_recommendation(&builder, &identity, SECTION, &mut amount, "EUR", BillingPeriod::Monthly).is_ok());
    assert!(current_savings_recommendation(&builder, &identity, SECTION, &mut amount, "USD", BillingPeriod::Annual).is_ok());
    assert!(current_savings_recommendation(&builder, &identity, SECTION, &mut amount, "USD", BillingPeriod::Monthly).is_ok());
    Ok(())
}

#[test]
fn measured_low_cpu_pod_without_catalog_offer_is_not_assessed_for_savings()
-> Result<(), TestCaseError> {
    let key = pod_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&key, pod_evidence(100), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "unpriced result is retained")?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert!(section.coverage_complete());
    assert!(!section.is_green());
    assert_eq!(section.findings().len(), 1);
    let finding = require(section.findings().first(), "finding exists")?;
    assert_eq!(
        finding.finding().envelope().coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(finding.finding().envelope().reason_code(), ReasonCode::None);
    assert_eq!(finding.finding().rule_id(), LOW_REQUESTED_CPU_RULE_ID);
    assert_eq!(finding.finding().period(), 1);
    assert_eq!(
        finding.finding().envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    let identity = ContainersFindingIdentity {
        check: ContainerCheck::LowRequestedCpu,
        resource: &key,
        period: 1,
    };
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
        Ok(_),
    ));
    Ok(())
}

#[test]
fn same_account_region_scope_is_shared_across_checks() -> Result<(), TestCaseError> {
    let first = node_group_key()?;
    let second = same_scope_pod_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&first, idle_evidence(0), 1),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&second, pod_evidence(100), 1),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(intake.entries().len(), 2);
    Ok(())
}
#[test]
fn different_scope_is_typed_error_for_mixed_observation_batch() -> Result<(), TestCaseError> {
    let first = node_group_key()?;
    let second = other_scope_pod_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&first, idle_evidence(0), 1),
            SECTION,
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&second, pod_evidence(100), 1),
            SECTION,
        ),
        Err(ContainersIntakeError::MixedScope),
    );
    assert_eq!(intake.entries().len(), 1);
    Ok(())
}

#[test]
fn unpriced_container_findings_keep_exact_public_identity() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let pod = pod_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(0), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&pod, pod_evidence(100), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );

    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "current unpriced section")?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert!(section.coverage_complete());
    assert!(!section.is_green());
    let report_view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let safe = require_ok(share_view(&report_view, &policy), "public report consumer")?;
    assert!(
        safe.sections().any(|item_section| {
            item_section.id() == Some(SECTION) && item_section.status() == Some("partial")
        })
    );

    let findings = safe.findings().collect::<Vec<_>>();
    assert_eq!(findings.len(), 2);
    for (kind, id, rule_id) in [
        ("AWS::EKS::Nodegroup", "ng-1", IDLE_NODE_GROUP_RULE_ID),
        ("AWS::Kubernetes::Pod", "pod-1", LOW_REQUESTED_CPU_RULE_ID),
    ] {
        let matches = findings
            .iter()
            .filter(|finding| {
                finding.resource_type() == Some(kind)
                    && finding.resource_id() == Some(id)
                    && finding.period() == Some(1)
                    && finding
                        .rule_id()
                        .and_then(|value| value.as_array())
                        .is_some_and(|bytes| {
                            bytes
                                .iter()
                                .filter_map(|byte| byte.as_u64())
                                .collect::<Vec<_>>()
                                == rule_id
                                    .iter()
                                    .map(|byte| u64::from(*byte))
                                    .collect::<Vec<_>>()
                        })
            })
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1, "one finding for {kind}/{id}");
        assert_eq!(
            require(matches.first(), "matching finding exists")?.amount_micros(),
            None
        );
    }

    let report: serde_json::Value = require_ok(
        serde_json::from_str(safe.json()),
        "share-safe report JSON is valid",
    )?;
    let report_sections = require(
        report.get("sections").and_then(serde_json::Value::as_array),
        "serialized report sections",
    )?;
    let report_section = require(
        report_sections
            .iter()
            .find(|item_section| item_section.get("id").and_then(serde_json::Value::as_str) == Some(SECTION)),
        "serialized container section",
    )?;
    let report_findings = require(
        report_section
            .get("findings")
            .and_then(serde_json::Value::as_array),
        "serialized report findings",
    )?;
    assert_eq!(report_findings.len(), 2);
    for (kind, id, rule_id) in [
        ("AWS::EKS::Nodegroup", "ng-1", IDLE_NODE_GROUP_RULE_ID),
        ("AWS::Kubernetes::Pod", "pod-1", LOW_REQUESTED_CPU_RULE_ID),
    ] {
        let matches = report_findings
            .iter()
            .filter(|finding| {
                finding
                    .get("resource")
                    .and_then(|resource| resource.get("kind"))
                    .and_then(serde_json::Value::as_str)
                    == Some(kind)
                    && finding
                        .get("resource")
                        .and_then(|resource| resource.get("id"))
                        .and_then(serde_json::Value::as_str)
                        == Some(id)
                    && finding.get("period").and_then(serde_json::Value::as_u64) == Some(1)
                    && finding
                        .get("rule_id")
                        .and_then(serde_json::Value::as_array)
                        .is_some_and(|bytes| {
                            bytes
                                .iter()
                                .filter_map(serde_json::Value::as_u64)
                                .collect::<Vec<_>>()
                                == rule_id
                                    .iter()
                                    .map(|byte| u64::from(*byte))
                                    .collect::<Vec<_>>()
                        })
            })
            .collect::<Vec<_>>();
        assert_eq!(matches.len(), 1, "one serialized finding for {kind}/{id}");
        let finding = require(matches.first(), "one serialized finding is available")?;
        assert!(finding.get("amount").is_none());
    }
    Ok(())
}
proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC01A_1E01),
        ..ProptestConfig::default()
    })]

    #[test]
    fn container_public_consumers_match_bounded_independent_oracle(
        idle in any::<bool>(),
        quantity in 1i128..20_001,
        utilization in 0i128..10_001,
        threshold in 1i128..20_001,
        duplicate in any::<bool>(),
    ) {
        let node_utilization = utilization;
        let pod_utilization = utilization.min(10_001);
        let (check, key, resource_id, signal) = if idle {
            let signal = node_utilization == 0;
            (
                ContainerCheck::IdleEksNodeGroup,
                node_group_key()?,
                "ng-1",
                signal,
            )
        } else {
            let signal = pod_utilization * 5 <= quantity;
            (
                ContainerCheck::LowRequestedCpu,
                pod_key()?,
                "pod-1",
                signal,
            )
        };
        let expected_classification = if signal {
            Classification::HygieneFinding
        } else {
            Classification::NoWaste
        };
        let expected_basis = AmountBasis::Uncertain { usd_micros: 0 };
        let expected_outcome = if signal {
            ContainersIntakeOutcome::Published
        } else {
            ContainersIntakeOutcome::NoFinding
        };

        let mut intake = ContainersIntake::new();
        let pod_template = pod_evidence(pod_utilization);
        let evidence = if idle {
            ContainersEvidence {
                desired_nodes: Some(quantity),
                ..idle_evidence(node_utilization)
            }
        } else {
            ContainersEvidence {
                requested_cpu_millicores: Some(quantity),
                ..pod_template
            }
        };
        let mut observation = if idle {
            idle_observation(&key, evidence, 41)
        } else {
            pod_observation(&key, evidence, 41)
        };
        observation.threshold = threshold;
        observation.classification = classify(observation.check.check_id(), evidence, threshold);
        prop_assert_eq!(observation.classification, expected_classification);
        let expected_result = Ok(expected_outcome);
        prop_assert_eq!(
            record_containers_observation(&mut intake, observation, SECTION),
            expected_result,
        );
        if duplicate {
            let repeated = Ok(ContainersIntakeOutcome::Duplicate);
            prop_assert_eq!(record_containers_observation(&mut intake, observation, SECTION), repeated);
        }

        let builder = match intake.view() {
            Ok(builder) => builder,
            Err(_) => return Err(TestCaseError::fail("recorded observation has a valid consumer view")),
        };
        let section = builder.section(SECTION).ok_or_else(|| {
            TestCaseError::fail("recorded observation has a public consumer section")
        })?;
        prop_assert_eq!(section.findings().len(), usize::from(signal));
        if !signal {
            prop_assert_eq!(section.status(), SectionStatus::Complete);
            let safe = match share_view(&builder.finish(), &RedactionPolicy::new(&[], &[], &[])) {
                Ok(safe) => safe,
                Err(_) => return Err(TestCaseError::fail("no-finding consumer view is valid")),
            };
            prop_assert_eq!(safe.findings().count(), 0);
            return Ok(());
        }
        let expected_id = if idle {
            IDLE_NODE_GROUP_RULE_ID
        } else {
            LOW_REQUESTED_CPU_RULE_ID
        };
        let finding = section.findings().first().ok_or_else(|| {
            TestCaseError::fail("single current finding is available")
        })?;
        prop_assert_eq!(finding.finding().rule_id(), expected_id);
        prop_assert_eq!(finding.resource(), &key);
        prop_assert_eq!(finding.finding().period(), 41);
        prop_assert_eq!(finding.finding().envelope().amount_basis(), expected_basis);
        prop_assert_eq!(section.status(), SectionStatus::Partial);
        let mut amount = String::new();
        let recommendation = current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity {
                check,
                resource: &key,
                period: 41,
            },
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        )?;
        prop_assert!(recommendation.amount().is_none());

        let safe = match share_view(&builder.finish(), &RedactionPolicy::new(&[], &[], &[])) {
            Ok(safe) => safe,
            Err(_) => return Err(TestCaseError::fail("share-safe consumer view is valid")),
        };
        let findings = safe.findings().collect::<Vec<_>>();
        prop_assert_eq!(findings.len(), 1);
        let next_finding = findings.first().ok_or_else(|| {
            TestCaseError::fail("single share-safe finding is available")
        })?;
        prop_assert_eq!(next_finding.resource_id(), Some(resource_id));
        prop_assert_eq!(next_finding.amount_micros(), None);
        let next_expected_id = if idle {
            IDLE_NODE_GROUP_RULE_ID
        } else {
            LOW_REQUESTED_CPU_RULE_ID
        };
        let rule_id = next_finding
            .rule_id()
            .and_then(|value| value.as_array())
            .map(|bytes| bytes.iter().filter_map(serde_json::Value::as_u64).collect::<Vec<_>>());
        prop_assert_eq!(
            rule_id,
            Some(next_expected_id.iter().map(|byte| u64::from(*byte)).collect()),
        );
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xC01A_1E02),
        ..ProptestConfig::default()
    })]

    #[test]
    fn container_recovery_sequence_starts_unpriced_then_missing_then_active(
        idle in any::<bool>(),
        quantity in 1i128..=100,
    ) {
        let key = if idle {
            node_group_key()?
        } else {
            pod_key()?
        };
        let check = if idle {
            ContainerCheck::IdleEksNodeGroup
        } else {
            ContainerCheck::LowRequestedCpu
        };
        let evidence = if idle {
            ContainersEvidence {
 desired_nodes: Some(quantity),
                ..idle_evidence(0)
            }
        } else {
            ContainersEvidence {
                requested_cpu_millicores: Some(quantity),
                ..pod_evidence(0)
            }
        };
        let mut intake = ContainersIntake::new();



        let mut initial = if idle {
            idle_observation(&key, evidence, 41)
        } else {
            pod_observation(&key, evidence, 41)
        };
        initial.threshold = 1;
        initial.classification = classify(check.check_id(), evidence, 1);
        prop_assert_eq!(initial.classification, Classification::HygieneFinding);
        prop_assert_eq!(
            record_containers_observation(&mut intake, initial, SECTION),
            Ok(ContainersIntakeOutcome::Published),
        );
        {
            let builder = view(&intake)?;
            let section = require(builder.section(SECTION), "initial unpriced section")?;
            prop_assert_eq!(section.status(), SectionStatus::Partial);
            prop_assert_eq!(
                require(section.findings().first(), "initial finding")?
                    .finding()
                    .envelope()
                    .amount_basis(),
                AmountBasis::Uncertain { usd_micros: 0 },
            );
        }



        let mut missing = evidence;
        missing.lookback_hours = None;
        let missing_observation = if idle {
            idle_observation(&key, missing, 42)
        } else {
            pod_observation(&key, missing, 42)
        };
        prop_assert_eq!(
            record_containers_observation(&mut intake, missing_observation, SECTION),
            Err(ContainersIntakeError::Unpublishable(
                Classification::NotAssessed(NotAssessedReason::MissingLookback)
            )),
        );
        {
            let builder = view(&intake)?;
            let section = require(builder.section(SECTION), "missing-evidence section")?;
            prop_assert_eq!(section.status(), SectionStatus::Unavailable);
            prop_assert!(section.findings().is_empty());
        }



        let recovered = if idle {
            idle_observation(&key, evidence, 43)
        } else {
            pod_observation(&key, evidence, 43)
        };
        prop_assert_eq!(
            record_containers_observation(&mut intake, recovered, SECTION),
            Ok(ContainersIntakeOutcome::Published),
        );
        {
            let builder = view(&intake)?;
            let section = require(builder.section(SECTION), "recovered-unpriced section")?;
            prop_assert_eq!(section.status(), SectionStatus::Partial);
            prop_assert_eq!(
                require(section.findings().first(), "recovered finding")?
                    .finding()
                    .envelope()
                    .amount_basis(),
                AmountBasis::Uncertain { usd_micros: 0 },
            );
        }



        let active_evidence = if idle {
            idle_evidence(1)
        } else {
            pod_evidence(1_005)
        };
        let mut active = if idle {
            idle_observation(&key, active_evidence, 44)
        } else {
            pod_observation(&key, active_evidence, 44)
        };
        active.threshold = 1;
        active.classification = classify(check.check_id(), active_evidence, 1);
        prop_assert_eq!(active.classification, Classification::NoWaste);
        prop_assert_eq!(
            record_containers_observation(&mut intake, active, SECTION),
            Ok(ContainersIntakeOutcome::NoFinding),
        );
        let builder = view(&intake)?;
        let section = require(builder.section(SECTION), "active counterexample section")?;
        prop_assert_eq!(section.status(), SectionStatus::Complete);
        prop_assert_eq!(section.findings().len(), 0);
        let safe = match share_view(&builder.finish(), &RedactionPolicy::new(&[], &[], &[])) {
            Ok(safe) => safe,
            Err(_) => return Err(TestCaseError::fail("active consumer view is valid")),
        };
        prop_assert_eq!(safe.findings().count(), 0);
    }
}

#[test]
fn active_counterexamples_are_unpriced_hygiene_not_savings_claims() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let pod = pod_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(0), 1),
            "idle"
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&pod, pod_evidence(100), 1),
            "cpu"
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    for (section_id, rule_id) in [
        ("idle", IDLE_NODE_GROUP_RULE_ID),
        ("cpu", LOW_REQUESTED_CPU_RULE_ID),
    ] {
        let builder = view(&intake)?;
        let section = require(builder.section(section_id), "active evidence section")?;
        assert_eq!(section.status(), SectionStatus::Partial);
        assert_eq!(section.findings().len(), 1);
        assert_eq!(
            require(section.findings().first(), "finding exists")?
                .finding()
                .rule_id(),
            rule_id
        );
        assert_eq!(
            require(section.findings().first(), "finding exists")?
                .finding()
                .envelope()
                .amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
    }
    Ok(())
}

#[test]
fn same_section_keeps_each_check_and_id_and_flows_through_report_consumers()
-> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let pod = pod_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(0), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&pod, pod_evidence(100), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(0), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Duplicate),
    );

    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "same-section findings")?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 2);
    let identities = [
        (IDLE_NODE_GROUP_RULE_ID, node.id.as_str().as_bytes()),
        (LOW_REQUESTED_CPU_RULE_ID, pod.id.as_str().as_bytes()),
    ];
    for (rule_id, subject_key) in identities {
        let matching = section
            .findings()
            .iter()
            .filter(|item| {
                item.finding().rule_id() == rule_id && item.finding().subject_key() == subject_key
            })
            .collect::<Vec<_>>();
        assert_eq!(matching.len(), 1);
        assert_eq!(
            require(matching.first(), "matching identity exists")?
                .finding()
                .envelope()
                .amount_basis(),
            AmountBasis::Uncertain { usd_micros: 0 }
        );
    }

    let report_view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let safe = require_ok(
        share_view(&report_view, &policy),
        "real share-report consumer",
    )?;
    assert_eq!(safe.findings().count(), 2);
    let savings_csv = require_ok(
        encode_savings_csv(&report_view, &safe, &[]),
        "real savings CSV consumer",
    )?;
    assert_eq!(savings_csv, "account,amount,currency,period,coverage\r\n");
    Ok(())
}

#[test]
fn missing_observation_after_success_replaces_only_that_identity() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let pod = pod_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(0), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&pod, pod_evidence(100), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let mut missing = idle_evidence(0);
    missing.lookback_hours = None;
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&node, missing, 2), SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        )),
    );
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "partial results retained")?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);
    assert!(section.findings().iter().all(|item| {
        item.finding().rule_id() == LOW_REQUESTED_CPU_RULE_ID && item.finding().period() == 1
    }));
    assert!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity {
                resource: &node,
                check: ContainerCheck::IdleEksNodeGroup,
                period: 1,
            },
            SECTION,
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly
        )
        .is_err()
    );
    Ok(())
}

#[test]
fn missing_lookback_is_recorded_unavailable_with_no_savings() -> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let mut evidence = idle_evidence(0);
    evidence.lookback_hours = None;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, idle_observation(&key, evidence, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        )),
    );
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "unknown result retained")?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert!(section.findings().is_empty());
    Ok(())
}

#[test]
fn excluded_pod_headroom_is_not_published() -> Result<(), TestCaseError> {
    let key = pod_key()?;
    let evidence = pod_evidence_with_headroom_exclusion(100);
    assert_eq!(
        classify(CheckId::LowRequestedCpu, evidence, 100),
        Classification::NotEligible
    );
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, pod_observation(&key, evidence, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotEligible
        ))
    );
    assert!(intake.entries().is_empty());
    Ok(())
}
#[test]
fn missing_pod_dependency_scope_is_unknown_for_only_its_subject() -> Result<(), TestCaseError> {
    let key = pod_key()?;
    let mut evidence = pod_evidence(100);
    evidence.subject_kind = None;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, pod_observation(&key, evidence, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingSubjectKind)
        )),
    );
    let builder = view(&intake)?;
    let section = require(
        builder.section(SECTION),
        "missing dependency scope retained",
    )?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert!(section.findings().is_empty());
    Ok(())
}

#[test]
fn stable_check_ids_are_distinct() {
    assert_eq!(
        IDLE_NODE_GROUP_RULE_ID,
        b"wcontainers01.idle_eks_node_group"
    );
    assert_eq!(
        LOW_REQUESTED_CPU_RULE_ID,
        b"wcontainers01.low_requested_cpu"
    );
}

#[test]
fn complete_measurement_recovery_still_cannot_publish_fixture_rate() -> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let mut intake = ContainersIntake::new();
    let mut missing = idle_evidence(0);
    missing.lookback_hours = None;
    assert!(matches!(
        record_containers_observation(&mut intake, idle_observation(&key, missing, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(_)),
    ));
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(0), 2),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let builder = view(&intake)?;
    let section = require(
        builder.section(SECTION),
        "recovered observation remains unpriced",
    )?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        require(section.findings().first(), "finding exists")?
            .finding()
            .period(),
        2
    );
    assert_eq!(
        require(section.findings().first(), "finding exists")?
            .finding()
            .envelope()
            .amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity {
                resource: &key,
                check: ContainerCheck::IdleEksNodeGroup,
                period: 2,
            },
            SECTION,
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_ok()
    );
    Ok(())
}

#[test]
fn low_cpu_measurement_recovery_stays_unpriced_for_its_exact_pod_identity()
-> Result<(), TestCaseError> {
    let key = pod_key()?;
    let mut intake = ContainersIntake::new();
    let mut missing = pod_evidence(100);
    missing.lookback_hours = None;
    assert_eq!(
        record_containers_observation(&mut intake, pod_observation(&key, missing, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingLookback,)
        )),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            pod_observation(&key, pod_evidence(100), 2),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let builder = view(&intake)?;
    let section = require(
        builder.section(SECTION),
        "recovered pod result remains visible",
    )?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        require(section.findings().first(), "finding exists")?
            .finding()
            .rule_id(),
        LOW_REQUESTED_CPU_RULE_ID
    );
    assert_eq!(
        require(section.findings().first(), "finding exists")?
            .finding()
            .period(),
        2
    );
    assert_eq!(
        require(section.findings().first(), "finding exists")?
            .finding()
            .envelope()
            .amount_basis(),
        AmountBasis::Uncertain { usd_micros: 0 }
    );
    assert!(matches!(
        current_savings_recommendation(
            &builder,
            &ContainersFindingIdentity {
                resource: &key,
                check: ContainerCheck::LowRequestedCpu,
                period: 2,
            },
            SECTION,
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Ok(_),
    ));
    Ok(())
}

#[test]
fn wrong_source_is_rejected_without_mutating_the_consumer() -> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let evidence = idle_evidence(0);
    let mut observation = idle_observation(&key, evidence, 1);
    observation.evidence_source = b"foreign:source";
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, observation, SECTION),
        Err(ContainersIntakeError::EvidenceSourceMismatch),
    );
    assert!(intake.entries().is_empty());
    let builder = view(&intake)?;
    assert!(builder.section(SECTION).is_none());
    Ok(())
}

#[test]
fn moving_resource_observation_replaces_old_section_coverage() -> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(0), 1),
            "old"
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(0), 1),
            "new"
        ),
        Ok(ContainersIntakeOutcome::Duplicate),
    );
    let builder = view(&intake)?;
    assert!(builder.section("old").is_none());
    let section = require(builder.section("new"), "moved observation remains visible")?;
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);
    let finding = require(section.findings().first(), "moved finding is present")?;
    assert_eq!(finding.finding().period(), 1);
    assert_eq!(finding.resource(), &key);
    Ok(())
}

#[test]
fn wrong_resource_kind_is_rejected_before_any_finding_is_written() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let evidence = pod_evidence(100);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, pod_observation(&node, evidence, 1), SECTION),
        Err(ContainersIntakeError::SubjectKindMismatch),
    );
    assert!(intake.entries().is_empty());
    Ok(())
}

#[test]
fn rule_ids_remain_distinct_and_stable() {
    assert_eq!(
        IDLE_NODE_GROUP_RULE_ID,
        b"wcontainers01.idle_eks_node_group"
    );
    assert_eq!(
        LOW_REQUESTED_CPU_RULE_ID,
        b"wcontainers01.low_requested_cpu"
    );
    assert_eq!(RULE_VERSION, b"1");
}
