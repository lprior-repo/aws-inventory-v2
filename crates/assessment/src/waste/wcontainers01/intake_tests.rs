// Container consumer boundary tests. Measured waste is never treated as a
// monetary claim without an exact, dated published price offer. The currently
// published catalog has no supported EKS node-group or ECS service offer.

use proptest::prelude::*;
const SECTION: &str = "containers_waste";

fn require<T>(value: Option<T>, message: &str) -> Result<T, TestCaseError> {
    value.ok_or_else(|| TestCaseError::fail(message))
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

fn service_key() -> Result<ResourceKey, TestCaseError> {
    resource_key(
        "123456789012",
        "us-east-1",
        "AWS::ECS::Service",
        "service-1",
    )
    .map_err(|_| TestCaseError::fail("static ECS service test resource key is valid"))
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

fn view(intake: &ContainersIntake) -> Result<ViewBuilder<'_>, TestCaseError> {
    intake
        .view()
        .map_err(|_| TestCaseError::fail("container test intake view is valid"))
}

#[test]
fn measured_idle_node_group_without_catalog_offer_is_not_assessed_for_savings() -> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(2), 1),
            SECTION
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "unpriced result is retained")?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().rule_id(),
        IDLE_NODE_GROUP_RULE_ID
    );
    assert_eq!(require(section.findings().first(), "finding exists")?.finding().period(), 1);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    let builder = view(&intake)?;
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
        Err(ContainersProjectionError::SectionNotCurrent),
    ));
    Ok(())
}

#[test]
fn measured_low_cpu_service_without_catalog_offer_is_not_assessed_for_savings() -> Result<(), TestCaseError> {
    let key = service_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, service_evidence(2_000), 1),
            SECTION
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "unpriced result is retained")?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().rule_id(),
        LOW_REQUESTED_CPU_RULE_ID
    );
    assert_eq!(require(section.findings().first(), "finding exists")?.finding().period(), 1);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    let builder = view(&intake)?;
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
        Err(ContainersProjectionError::SectionNotCurrent),
    ));
    Ok(())
}

#[test]
fn unavailable_unpriced_container_findings_keep_exact_public_identity() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let service = service_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(2), 1),
            SECTION
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&service, service_evidence(2_000), 1),
            SECTION
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );

    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "current unpriced section")?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    let report_view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let safe = require_ok(share_view(&report_view, &policy), "public report consumer")?;
    assert!(safe.sections().any(|section| {
        section.id() == Some(SECTION) && section.status() == Some("unavailable")
    }));

    let findings = safe.findings().collect::<Vec<_>>();
    assert_eq!(findings.len(), 2);
    for (kind, id, rule_id) in [
        ("AWS::EKS::Nodegroup", "ng-1", IDLE_NODE_GROUP_RULE_ID),
        ("AWS::ECS::Service", "service-1", LOW_REQUESTED_CPU_RULE_ID),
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
        assert_eq!(require(matches.first(), "matching finding exists")?.amount_basis(), Some("absent"));
        assert_eq!(require(matches.first(), "matching finding exists")?.amount_micros(), None);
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
            .find(|section| section.get("id").and_then(serde_json::Value::as_str) == Some(SECTION)),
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
        ("AWS::ECS::Service", "service-1", LOW_REQUESTED_CPU_RULE_ID),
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
        let amount_basis = require(
            finding
                .get("envelope")
                .and_then(|envelope| envelope.get("amount_basis")),
            "serialized finding has an amount basis",
        )?;
        assert_eq!(
            amount_basis
                .get("state")
                .and_then(serde_json::Value::as_str),
            Some("absent")
        );
        assert!(amount_basis.get("usd_micros").is_none());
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
        quantity in 0i128..20_001,
        utilization in 0i128..10_001,
        threshold in 1i128..20_001,
        duplicate in any::<bool>(),
    ) {
        // Independently calculate integer USD-micros for bounded fixtures.
        // These fixture rates are not quotes; supported container offers are
        // absent, so even a positive computed amount must remain unpriced.
        let node_utilization = utilization % 101;
        let service_utilization = utilization.min(10_000);
        let (check, key, resource_id, signal, expected) = if idle {
            let signal = node_utilization <= 5;
            let expected = if signal {
                quantity.checked_mul(100).ok_or_else(|| {
                    TestCaseError::fail("bounded node-group oracle multiplication overflow")
                })?
            } else {
                0
            };
            (
                ContainerCheck::IdleEksNodeGroup,
                node_group_key()?,
                "ng-1",
                signal,
                expected,
            )
        } else {
            let signal = quantity > 0 && service_utilization < 10_000;
            let remaining = 10_000i128.checked_sub(service_utilization).ok_or_else(|| {
                TestCaseError::fail("bounded ECS utilization subtraction underflow")
            })?;
            let numerator = quantity.checked_mul(remaining).ok_or_else(|| {
                TestCaseError::fail("bounded ECS oracle multiplication overflow")
            })?;
            let expected = numerator.checked_div(10_000).ok_or_else(|| {
                TestCaseError::fail("ECS oracle divisor is nonzero")
            })?;
            (
                ContainerCheck::LowRequestedCpu,
                service_key()?,
                "service-1",
                signal,
                expected,
            )
        };
        let expected_classification = if !signal {
            Classification::NoWaste
        } else if expected > 0 && expected >= threshold {
            Classification::Priced {
                monthly_savings: expected,
            }
        } else {
            Classification::BelowThreshold {
                monthly_savings: expected,
            }
        };
        let amount_is_unpriced = matches!(
            expected_classification,
            Classification::Priced { .. }
        );
        let expected_basis = if amount_is_unpriced {
            AmountBasis::Absent
        } else {
            AmountBasis::KnownZero
        };

        let mut intake = ContainersIntake::new();
        let evidence = if idle {
            ContainersEvidence {
                provisioned_nodes: Some(quantity),
                ..idle_evidence(node_utilization)
            }
        } else {
            ContainersEvidence {
                requested_cpu_units: Some(quantity),
                ..service_evidence(service_utilization)
            }
        };
        let mut observation = if idle {
            idle_observation(&key, evidence, 41)
        } else {
            service_observation(&key, evidence, 41)
        };
        observation.threshold = threshold;
        observation.classification = classify(observation.check.check_id(), evidence, threshold);
        prop_assert_eq!(observation.classification, expected_classification);
        let expected_result = if amount_is_unpriced {
            Err(ContainersIntakeError::UnsupportedCatalogPrice)
        } else {
            Ok(ContainersIntakeOutcome::Published)
        };
        prop_assert_eq!(
            record_containers_observation(&mut intake, observation, SECTION),
            expected_result,
        );
        if duplicate {
            let repeated = if amount_is_unpriced {
                Err(ContainersIntakeError::UnsupportedCatalogPrice)
            } else {
                Ok(ContainersIntakeOutcome::Duplicate)
            };
            prop_assert_eq!(record_containers_observation(&mut intake, observation, SECTION), repeated);
        }

        let builder = match intake.view() {
            Ok(builder) => builder,
            Err(_) => return Err(TestCaseError::fail("recorded observation has a valid consumer view")),
        };
        let section = builder.section(SECTION).ok_or_else(|| {
            TestCaseError::fail("recorded observation has a public consumer section")
        })?;
        prop_assert_eq!(section.findings().len(), 1);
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
        if amount_is_unpriced {
            prop_assert_eq!(section.status(), SectionStatus::Unavailable);
            prop_assert!(matches!(
                current_savings_recommendation(
                    &builder,
                    &ContainersFindingIdentity {
                        check,
                        resource: &key,
                        period: 41,
                    },
                    SECTION,
                    &mut String::new(),
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(ContainersProjectionError::SectionNotCurrent),
            ));
        } else {
            prop_assert_eq!(section.status(), SectionStatus::Complete);
            prop_assert!(matches!(
                current_savings_recommendation(
                    &builder,
                    &ContainersFindingIdentity {
                        check,
                        resource: &key,
                        period: 41,
                    },
                    SECTION,
                    &mut String::new(),
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(ContainersProjectionError::NoPricedAmount),
            ));
        }

        let safe = match share_view(&builder.finish(), &RedactionPolicy::new(&[], &[], &[])) {
            Ok(safe) => safe,
            Err(_) => return Err(TestCaseError::fail("share-safe consumer view is valid")),
        };
        let findings = safe.findings().collect::<Vec<_>>();
        prop_assert_eq!(findings.len(), 1);
        let finding = findings.first().ok_or_else(|| {
            TestCaseError::fail("single share-safe finding is available")
        })?;
        prop_assert_eq!(finding.resource_id(), Some(resource_id));
        prop_assert_eq!(finding.amount_micros(), None);
        prop_assert_eq!(
            finding.amount_basis(),
            Some(if expected_basis == AmountBasis::Absent {
                "absent"
            } else {
                "known_zero"
            }),
        );
        let expected_id = if idle {
            IDLE_NODE_GROUP_RULE_ID
        } else {
            LOW_REQUESTED_CPU_RULE_ID
        };
        let rule_id = finding
            .rule_id()
            .and_then(|value| value.as_array())
            .map(|bytes| bytes.iter().filter_map(serde_json::Value::as_u64).collect::<Vec<_>>());
        prop_assert_eq!(
            rule_id,
            Some(expected_id.iter().map(|byte| u64::from(*byte)).collect()),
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
            service_key()?
        };
        let check = if idle {
            ContainerCheck::IdleEksNodeGroup
        } else {
            ContainerCheck::LowRequestedCpu
        };
        let evidence = if idle {
            ContainersEvidence {
                provisioned_nodes: Some(quantity),
                ..idle_evidence(2)
            }
        } else {
            ContainersEvidence {
                requested_cpu_units: Some(quantity),
                ..service_evidence(0)
            }
        };
        let mut intake = ContainersIntake::new();

        // A positive arithmetic classification must remain unpriced without a
        // supported catalog offer; it must never become a monetary claim.
        let mut initial = if idle {
            idle_observation(&key, evidence, 41)
        } else {
            service_observation(&key, evidence, 41)
        };
        initial.threshold = 1;
        initial.classification = classify(check.check_id(), evidence, 1);
        prop_assert!(matches!(
            initial.classification,
            Classification::Priced { monthly_savings } if monthly_savings > 0
        ));
        prop_assert_eq!(
            record_containers_observation(&mut intake, initial, SECTION),
            Err(ContainersIntakeError::UnsupportedCatalogPrice),
        );
        {
            let builder = view(&intake)?;
            let section = require(builder.section(SECTION), "initial unpriced section")?;
            prop_assert_eq!(section.status(), SectionStatus::Unavailable);
            prop_assert_eq!(
                require(section.findings().first(), "initial finding")?
                    .finding()
                    .envelope()
                    .amount_basis(),
                AmountBasis::Absent,
            );
        }

        // Missing lookback evidence is a separate unknown observation, not a
        // zero or a fallback to the caller's arithmetic rate.
        let mut missing = evidence;
        missing.lookback_hours = None;
        let missing_observation = if idle {
            idle_observation(&key, missing, 42)
        } else {
            service_observation(&key, missing, 42)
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
            prop_assert_eq!(
                require(section.findings().first(), "missing finding")?
                    .finding()
                    .envelope()
                    .amount_basis(),
                AmountBasis::Absent,
            );
        }

        // Restoring valid measurements recovers the same per-resource result,
        // but the unsupported offer still prevents a priced publication.
        let recovered = if idle {
            idle_observation(&key, evidence, 43)
        } else {
            service_observation(&key, evidence, 43)
        };
        prop_assert_eq!(
            record_containers_observation(&mut intake, recovered, SECTION),
            Err(ContainersIntakeError::UnsupportedCatalogPrice),
        );
        {
            let builder = view(&intake)?;
            let section = require(builder.section(SECTION), "recovered-unpriced section")?;
            prop_assert_eq!(section.status(), SectionStatus::Unavailable);
            prop_assert_eq!(
                require(section.findings().first(), "recovered finding")?
                    .finding()
                    .envelope()
                    .amount_basis(),
                AmountBasis::Absent,
            );
        }

        // The active counterexample is the known-zero recovery path for the
        // same check/resource identity, not a savings recommendation.
        let active_evidence = if idle {
            idle_evidence(40)
        } else {
            service_evidence(10_000)
        };
        let mut active = if idle {
            idle_observation(&key, active_evidence, 44)
        } else {
            service_observation(&key, active_evidence, 44)
        };
        active.threshold = 1;
        active.classification = classify(check.check_id(), active_evidence, 1);
        prop_assert_eq!(active.classification, Classification::NoWaste);
        prop_assert_eq!(
            record_containers_observation(&mut intake, active, SECTION),
            Ok(ContainersIntakeOutcome::Replaced),
        );
        let builder = view(&intake)?;
        let section = require(builder.section(SECTION), "active counterexample section")?;
        prop_assert_eq!(section.status(), SectionStatus::Complete);
        let finding = require(section.findings().first(), "active finding")?;
        prop_assert_eq!(finding.finding().period(), 44);
        prop_assert_eq!(finding.resource(), &key);
        prop_assert_eq!(
            finding.finding().envelope().amount_basis(),
            AmountBasis::KnownZero,
        );
    }
}

#[test]
fn active_counterexamples_are_known_zero_not_price_claims() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let service = service_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(40), 1),
            "idle"
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&service, service_evidence(10_000), 1),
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
        assert_eq!(section.status(), SectionStatus::Complete);
        assert_eq!(section.findings().len(), 1);
        assert_eq!(require(section.findings().first(), "finding exists")?.finding().rule_id(), rule_id);
        assert_eq!(
            require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
            AmountBasis::KnownZero
        );
    }
    Ok(())
}

#[test]
fn same_section_keeps_each_check_and_id_and_flows_through_report_consumers() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let service = service_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(40), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&service, service_evidence(10_000), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(40), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Duplicate),
    );

    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "same-section findings")?;
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 2);
    let identities = [
        (IDLE_NODE_GROUP_RULE_ID, containers_subject_key(&node)),
        (LOW_REQUESTED_CPU_RULE_ID, containers_subject_key(&service)),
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
            require(matching.first(), "matching identity exists")?.finding().envelope().amount_basis(),
            AmountBasis::KnownZero
        );
    }

    let report_view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]);
    let safe = require_ok(share_view(&report_view, &policy), "real share-report consumer")?;
    let json = safe.json();
    assert!(json.contains("wcontainers01.idle_eks_node_group"));
    assert!(json.contains("wcontainers01.low_requested_cpu"));
    let savings_csv = require_ok(
        encode_savings_csv(&report_view, &safe, &[]),
        "real savings CSV consumer",
    )?;
    assert_eq!(savings_csv, "account,amount,currency,period,coverage\\r\\n");
    Ok(())
}

#[test]
fn missing_observation_after_success_replaces_only_that_identity() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let service = service_key()?;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&node, idle_evidence(40), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&service, service_evidence(10_000), 1),
            SECTION
        ),
        Ok(ContainersIntakeOutcome::Published),
    );
    let mut missing = idle_evidence(2);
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
    assert_eq!(section.findings().len(), 2);
    let node_finding = require(
        section
            .findings()
            .iter()
            .find(|item| item.finding().rule_id() == IDLE_NODE_GROUP_RULE_ID),
        "node identity",
    )?;
    assert_eq!(node_finding.finding().period(), 2);
    assert_eq!(
        node_finding.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    assert!(
        section
            .findings()
            .iter()
            .any(|item| item.finding().rule_id() == LOW_REQUESTED_CPU_RULE_ID
                && item.finding().period() == 1)
    );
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
    let mut evidence = idle_evidence(2);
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
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    Ok(())
}

#[test]
fn missing_service_dependency_scope_is_unknown_for_only_its_subject() -> Result<(), TestCaseError> {
    let key = service_key()?;
    let mut evidence = service_evidence(2_000);
    evidence.subject_kind = None;
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, evidence, 1), SECTION),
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
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    Ok(())
}

#[test]
fn no_catalog_quote_is_unavailable_for_both_distinct_check_ids() {
    assert!(!has_supported_monthly_offer(CheckId::IdleEksNodeGroup));
    assert!(!has_supported_monthly_offer(CheckId::LowRequestedCpu));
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
    let mut missing = idle_evidence(2);
    missing.lookback_hours = None;
    assert!(matches!(
        record_containers_observation(&mut intake, idle_observation(&key, missing, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(_)),
    ));
    assert_eq!(
        record_containers_observation(
            &mut intake,
            idle_observation(&key, idle_evidence(2), 2),
            SECTION
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake)?;
    let section = require(
        builder.section(SECTION),
        "recovered observation remains unpriced",
    )?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(require(section.findings().first(), "finding exists")?.finding().period(), 2);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
        AmountBasis::Absent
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
        .is_err()
    );
    Ok(())
}

#[test]
fn low_cpu_measurement_recovery_stays_unpriced_for_its_exact_identity() -> Result<(), TestCaseError> {
    let key = service_key()?;
    let mut intake = ContainersIntake::new();
    let mut missing = service_evidence(2_000);
    missing.lookback_hours = None;
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, missing, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::MissingLookback,)
        )),
    );
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&key, service_evidence(2_000), 2),
            SECTION
        ),
        Err(ContainersIntakeError::UnsupportedCatalogPrice),
    );
    let builder = view(&intake)?;
    let section = require(
        builder.section(SECTION),
        "recovered service result remains visible",
    )?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().rule_id(),
        LOW_REQUESTED_CPU_RULE_ID
    );
    assert_eq!(require(section.findings().first(), "finding exists")?.finding().period(), 2);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
        AmountBasis::Absent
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
        Err(ContainersProjectionError::SectionNotCurrent),
    ));
    Ok(())
}

#[test]
fn wrong_offer_source_is_rejected_without_mutating_the_consumer() -> Result<(), TestCaseError> {
    let key = node_group_key()?;
    let evidence = idle_evidence(2);
    let mut observation = idle_observation(&key, evidence, 1);
    observation.evidence_source = b"foreign-offer:caller-supplied-monthly-usd";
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
fn wrong_price_kind_is_not_assessed_and_does_not_fall_back_to_rate() -> Result<(), TestCaseError> {
    let key = service_key()?;
    let mut evidence = service_evidence(2_000);
    evidence.price_provenance = Some(PriceProvenance::NodeMonthlyCost);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(&mut intake, service_observation(&key, evidence, 1), SECTION),
        Err(ContainersIntakeError::Unpublishable(
            Classification::NotAssessed(NotAssessedReason::InvalidPriceProvenance)
        )),
    );
    let builder = view(&intake)?;
    let section = require(builder.section(SECTION), "invalid quote scope retained")?;
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(
        require(section.findings().first(), "finding exists")?.finding().envelope().amount_basis(),
        AmountBasis::Absent
    );
    Ok(())
}

#[test]
fn wrong_resource_kind_is_rejected_before_any_finding_is_written() -> Result<(), TestCaseError> {
    let node = node_group_key()?;
    let evidence = service_evidence(2_000);
    let mut intake = ContainersIntake::new();
    assert_eq!(
        record_containers_observation(
            &mut intake,
            service_observation(&node, evidence, 1),
            SECTION
        ),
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
