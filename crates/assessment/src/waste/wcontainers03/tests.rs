use super::*;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn containers_resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
    let account = AccountId::parse("123456789012")?;
    let region = Region::parse("us-east-1")?;
    let kind = Kind::parse(kind)?;
    let id = ResourceId::parse(id)?;
    Ok(ResourceKey {
        account,
        region,
        kind,
        id,
    })
}

fn containers_binding(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    evidence_byte: u8,
    period: u64,
) -> ContainersBinding {
    ContainersBinding {
        resource: containers_resource(kind, subject).expect("valid containers resource"),
        source: source.to_string(),
        stable_id: consumer::containers_finding_version(
            check.as_str().as_bytes(),
            b"1",
            subject,
            source.as_bytes(),
            crate::evidence::fact::AmountBasis::Gross { usd_micros: 1 },
            evidence_byte,
            period,
        )
        .expect("valid containers stable identity")
        .stable_id(),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
    }
}

fn volume_ev(unattached: bool, quantity: i128, age_days: i128) -> ContainersEvidence {
    ContainersEvidence {
        resource_kind: ResourceKind::PersistentVolume,
        unattached,
        nodes_observed: true,
        node_count: 0,
        quantity,
        age_days,
    }
}

fn cluster_ev(
    nodes_observed: bool,
    node_count: i128,
    quantity: i128,
    age_days: i128,
) -> ContainersEvidence {
    ContainersEvidence {
        resource_kind: ResourceKind::EksCluster,
        unattached: false,
        nodes_observed,
        node_count,
        quantity,
        age_days,
    }
}

fn volume_input(subject: &str, quantity: i128) -> ContainersInput {
    ContainersInput {
        binding: containers_binding(
            CheckId::UnattachedVolume,
            "AWS::EC2::Volume",
            subject,
            "cur://containers",
            23,
            17,
        ),
        check: CheckId::UnattachedVolume,
        evidence: volume_ev(true, quantity, 45),
    }
}

fn cluster_input(subject: &str, quantity: i128) -> ContainersInput {
    ContainersInput {
        binding: containers_binding(
            CheckId::EmptyCluster,
            "AWS::EKS::Cluster",
            subject,
            "cur://containers",
            24,
            18,
        ),
        check: CheckId::EmptyCluster,
        evidence: cluster_ev(true, 0, quantity, 45),
    }
}

fn request(inputs: Vec<ContainersInput>, rates: ContainersRates) -> ContainersRequest {
    ContainersRequest {
        inputs,
        rates,
        policy: ContainersPolicy::default_policy(),
    }
}

fn assess_against(
    request: &ContainersRequest,
    authoritative: &[ContainersInput],
) -> ContainersAssessment {
    let findings = authoritative
        .iter()
        .map(|input| {
            consumer::containers_finding_for_input(input).expect("valid authoritative finding")
        })
        .collect::<Vec<_>>();
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = consumer::view_for(&finding_refs, &keys).expect("valid authoritative view");
    assess_containers(&view, request)
}

fn assess_authoritative(request: &ContainersRequest) -> ContainersAssessment {
    assess_against(request, &request.inputs)
}

#[test]
fn positive_volume_and_cluster_isolate_their_ids() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1);
    let vol = volume_ev(true, 10, 45);
    assert_eq!(
        classify(CheckId::UnattachedVolume, vol, policy, rates),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(CheckId::EmptyCluster, vol, policy, rates),
        Classification::NotEligible
    );
    let cl = cluster_ev(true, 0, 24, 45);
    assert_eq!(
        classify(CheckId::EmptyCluster, cl, policy, rates),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(CheckId::UnattachedVolume, cl, policy, rates),
        Classification::NotEligible
    );
    assert_eq!(
        CheckId::UnattachedVolume.as_str(),
        "wcontainers03.unattached_volume"
    );
    assert_eq!(
        CheckId::EmptyCluster.as_str(),
        "wcontainers03.empty_cluster"
    );
    assert_eq!(
        CheckId::UnattachedVolume.source_unit(),
        ("ec2:DescribeVolumes", "GiB-month")
    );
    assert_eq!(
        CheckId::EmptyCluster.source_unit(),
        ("eks:DescribeCluster+CloudWatch", "cluster-hour")
    );
}

#[test]
fn threshold_exact_and_either_side() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1);
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 9, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 9 }
    );
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 11, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 11
        }
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            cluster_ev(true, 0, 24, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 24
        }
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            cluster_ev(true, 0, 23, 45),
            policy,
            rates
        ),
        Classification::BelowThreshold { monthly_cost: 23 }
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            cluster_ev(true, 0, 25, 45),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 25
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
fn duplicate_evidence_yields_one_item_per_subject_and_id() {
    let inputs = vec![
        volume_input("vol-1", 10),
        volume_input("vol-1", 99),
        cluster_input("cl-1", 24),
        cluster_input("cl-1", 50),
        volume_input("vol-2", 10),
    ];
    let authoritative = vec![
        volume_input("vol-1", 10),
        cluster_input("cl-1", 24),
        volume_input("vol-2", 10),
    ];
    let assessment = assess_against(
        &request(inputs, ContainersRates::resolved(1)),
        &authoritative,
    );
    let results = assessment.items();
    assert_eq!(results.len(), 3);
    let v1 = results.iter().find(|r| {
        r.binding.resource.id.as_str() == "vol-1" && r.check == CheckId::UnattachedVolume
    });
    assert!(matches!(
        v1.map(|r| r.classification),
        Some(Classification::Priced {
            monthly_savings: 10
        })
    ));
    let c1 = results
        .iter()
        .find(|r| r.binding.resource.id.as_str() == "cl-1" && r.check == CheckId::EmptyCluster);
    assert!(matches!(
        c1.map(|r| r.classification),
        Some(Classification::Priced {
            monthly_savings: 24
        })
    ));
}

#[test]
fn missing_rate_is_not_assessed_with_no_savings() {
    let rates = ContainersRates {
        rate_per_unit: None,
    };
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 45),
            ContainersPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            cluster_ev(true, 0, 24, 45),
            ContainersPolicy::default_policy(),
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn missing_observation_is_not_assessed() {
    for age_days in [29, 45] {
        for node_count in [0, 1] {
            assert_eq!(
                classify(
                    CheckId::EmptyCluster,
                    cluster_ev(false, node_count, 24, age_days),
                    ContainersPolicy::default_policy(),
                    ContainersRates::resolved(1)
                ),
                Classification::NotAssessed(NotAssessedReason::MissingObservation)
            );
        }
    }
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 29),
            ContainersPolicy::default_policy(),
            ContainersRates {
                rate_per_unit: None
            }
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            cluster_ev(true, -1, 24, 29),
            ContainersPolicy::default_policy(),
            ContainersRates::resolved(1)
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidObservation)
    );
}

#[test]
fn active_counterexamples_are_not_eligible() {
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(false, 10, 45),
            ContainersPolicy::default_policy(),
            ContainersRates::resolved(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            cluster_ev(true, 3, 24, 45),
            ContainersPolicy::default_policy(),
            ContainersRates::resolved(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            volume_ev(true, 10, 45),
            ContainersPolicy::default_policy(),
            ContainersRates::resolved(1)
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            cluster_ev(true, 0, 24, 45),
            ContainersPolicy::default_policy(),
            ContainersRates::resolved(1)
        ),
        Classification::NotEligible
    );
}

#[test]
fn retention_blocks_guidance_including_adjacent_and_invalid() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1);
    // age 29 < retention 30 => blocked; adjacent age 30 => eligible.
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 30),
            policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
    assert_eq!(
        classify(
            CheckId::EmptyCluster,
            cluster_ev(true, 0, 24, 29),
            policy,
            rates
        ),
        Classification::NotEligible
    );
    // invalid adjacent values: negative age or negative retention.
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, -1),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidAge)
    );
    let bad_policy = ContainersPolicy {
        retention_days: -1,
        ..policy
    };
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 30),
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
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 0),
            zero_policy,
            rates
        ),
        Classification::Priced {
            monthly_savings: 10
        }
    );
}

#[test]
fn negative_or_overflowing_quantities_are_invalid() {
    let policy = ContainersPolicy::default_policy();
    let rates = ContainersRates::resolved(1);
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, -1, 45),
            policy,
            rates
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_rate = ContainersRates {
        rate_per_unit: Some(-2),
    };
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 10, 45),
            policy,
            negative_rate
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let huge = ContainersRates {
        rate_per_unit: Some(i128::MAX),
    };
    assert_eq!(
        classify(
            CheckId::UnattachedVolume,
            volume_ev(true, 2, 45),
            policy,
            huge
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn consumer_publishes_only_priced_and_never_republishes_after_rejection() {
    let valid = assess_authoritative(&request(
        vec![volume_input("vol-1", 10), cluster_input("cl-1", 24)],
        ContainersRates::resolved(1),
    ));
    assert_eq!(valid.items().len(), 2);
    assert_eq!(valid.publication().len(), 2);
    assert_eq!(valid.priced_total_monthly_savings(), 34);
    assert!(
        valid
            .publication()
            .iter()
            .all(|r| matches!(r.classification, Classification::Priced { .. }))
    );

    let rejected = assess_authoritative(&request(
        vec![volume_input("vol-1", 10), cluster_input("cl-1", 24)],
        ContainersRates {
            rate_per_unit: None,
        },
    ));
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert!(rejected.publication().is_empty());
    assert!(
        rejected.items().iter().all(
            |r| r.classification == Classification::NotAssessed(NotAssessedReason::MissingRate)
        )
    );

    let mixed = assess_authoritative(&request(
        vec![
            volume_input("vol-1", 10),
            ContainersInput {
                binding: containers_binding(
                    CheckId::UnattachedVolume,
                    "AWS::EC2::Volume",
                    "vol-2",
                    "cur://containers",
                    23,
                    17,
                ),
                check: CheckId::UnattachedVolume,
                evidence: volume_ev(false, 10, 45),
            },
            cluster_input("cl-1", 5),
        ],
        ContainersRates::resolved(1),
    ));
    assert_eq!(mixed.publication().len(), 1);
    assert_eq!(mixed.publication()[0].binding.resource.id.as_str(), "vol-1");
    assert_eq!(mixed.priced_total_monthly_savings(), 10);
}
#[cfg(test)]
mod consumer {
    use super::*;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        FactError, Finding, ReasonCode,
    };
    use crate::evidence::view::{
        AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
        ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
    };
    use crate::report::csv::savings::{
        BillingPeriod, SAVINGS_CSV_HEADER, SavingsInputError, UNKNOWN_SAVINGS_COVERAGE,
        encode_savings_csv,
    };
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    fn containers_finding(
        rule_id: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        containers_finding_version(rule_id, b"1", subject, source, basis, evidence_byte, period)
    }

    pub(super) fn containers_finding_version(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        containers_finding_with_reference(
            rule_id,
            rule_version,
            subject,
            source,
            basis,
            EvidenceReference::from_bytes([evidence_byte; 32]),
            period,
        )
    }

    pub(super) fn containers_finding_for_input(
        input: &ContainersInput,
    ) -> Result<Finding, FactError> {
        containers_finding_with_reference(
            input.check.as_str().as_bytes(),
            b"1",
            input.binding.resource.id.as_str(),
            input.binding.source.as_bytes(),
            AmountBasis::Gross { usd_micros: 1 },
            input.binding.evidence_reference,
            input.binding.period,
        )
    }

    fn containers_finding_with_reference(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_reference: EvidenceReference,
        period: u64,
    ) -> Result<Finding, FactError> {
        let scope = b"aws/123456789012";
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, scope)?,
            if basis == AmountBasis::Absent {
                CoverageClass::NoCoverage
            } else {
                CoverageClass::Fresh
            },
            if basis == AmountBasis::Absent {
                ReasonCode::FieldAbsent
            } else {
                ReasonCode::None
            },
            1_735_689_600_000,
            1000,
            basis,
        )?;
        Finding::new(
            rule_id,
            rule_version,
            subject.as_bytes(),
            source,
            evidence_reference,
            period,
            envelope,
        )
    }

    fn put_section<'a>(
        builder: &mut ViewBuilder<'a>,
        id: &'a str,
        findings: &[&'a Finding],
        keys: &'a [ResourceKey],
        replace: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let coverage: Vec<ResourceCoverageEvidence> = keys
            .iter()
            .map(|key| {
                ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, b"cur://containers")
            })
            .collect();
        let source_links: Vec<_> = keys
            .iter()
            .map(|key| (key, b"cur://containers" as &[u8]))
            .collect();
        // Bare subject IDs are not unique across resource kinds. Bind each
        // finding to its full resource key instead of using ambiguous fallback.
        let finding_resources: Vec<_> = findings
            .iter()
            .copied()
            .zip(keys.iter())
            .map(|(finding, key)| FindingResourceBinding::new(finding, key))
            .collect();
        let input = SectionInput {
            id,
            status: SectionStatus::Complete,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
                observed: u32::try_from(findings.len()).map_err(|_| FactError::AllocationFailed)?,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        };
        if replace {
            builder.replace_section_with_finding_resources(input, &finding_resources)?;
        } else {
            builder.add_section_with_finding_resources(input, &finding_resources)?;
        }
        Ok(())
    }

    pub(super) fn view_for<'a>(
        findings: &'a [&'a Finding],
        keys: &'a [ResourceKey],
    ) -> Result<AssessmentView<'a>, Box<dyn std::error::Error>> {
        let mut builder = ViewBuilder::new();
        put_section(&mut builder, "containers-waste", findings, keys, false)?;
        Ok(builder.finish())
    }

    fn safe_report_with_consent<'view, 'data>(
        view: &'view AssessmentView<'data>,
        cost_consent: bool,
    ) -> Result<ShareSafeReport<'data>, Box<dyn std::error::Error>> {
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
        if cost_consent {
            policy = policy.with_cost_consent();
        }
        Ok(share_view(view, &policy)?)
    }

    /// Drive the full public path: pure assessment -> view findings ->
    /// `recommendations` -> `savings_input` -> `encode_savings_csv`.
    /// Returns the CSV, or the error string on the expected failure branch.
    fn project_savings(
        check: CheckId,
        kind: &str,
        subject: &str,
        quantity: i128,
        rate: Option<i128>,
        cost_consent: bool,
    ) -> Result<String, String> {
        let resource_key = containers_resource(kind, subject).map_err(|error| error.to_string())?;
        let resource_finding = containers_finding(
            check.as_str().as_bytes(),
            subject,
            b"cur://containers",
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            23,
            17,
        )
        .map_err(|error| error.to_string())?;
        let keys = [resource_key];
        let findings = [&resource_finding];
        let view = view_for(&findings, &keys).map_err(|error| error.to_string())?;
        let mut input = match check {
            CheckId::UnattachedVolume => volume_input(subject, quantity),
            CheckId::EmptyCluster => cluster_input(subject, quantity),
        };
        input.binding = containers_binding(check, kind, subject, "cur://containers", 23, 17);
        let assessment = assess_containers(
            &view,
            &request(
                vec![input],
                ContainersRates {
                    rate_per_unit: rate,
                },
            ),
        );
        let mut recommendations = recommendations(&view, &assessment);
        let current = current_recommendations(&view, &assessment);
        assert_eq!(recommendations.len(), current.len());
        let Some(recommendation) = recommendations.pop() else {
            return Err("no recommendation produced".to_string());
        };
        let amount_text = priced_amount_text(&recommendation);
        let input = savings_input(
            &view,
            &assessment,
            &recommendation,
            amount_text.as_deref(),
            "USD",
            BillingPeriod::Monthly,
        )
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "no priced savings row produced".to_string())?;
        let safe =
            safe_report_with_consent(&view, cost_consent).map_err(|error| error.to_string())?;
        encode_savings_csv(&view, &safe, &[input]).map_err(|error| error.to_string())
    }

    #[test]
    fn priced_subject_projects_a_known_savings_row() {
        let csv = project_savings(
            CheckId::UnattachedVolume,
            "AWS::EC2::Volume",
            "vol-0abc1234",
            10,
            Some(1),
            true,
        )
        .expect("priced subject projects");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,0.000010,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn empty_cluster_projects_its_own_known_savings_row() {
        let csv = project_savings(
            CheckId::EmptyCluster,
            "AWS::EKS::Cluster",
            "cl-0abc1234",
            24,
            Some(1),
            true,
        )
        .expect("priced cluster projects");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,0.000024,USD,monthly,known\r\n")
        );
    }

    #[test]
    fn amount_is_withheld_and_coverage_unknown_without_cost_consent() {
        let csv = project_savings(
            CheckId::UnattachedVolume,
            "AWS::EC2::Volume",
            "vol-0abc1234",
            10,
            Some(1),
            false,
        )
        .expect("projection without consent");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        assert!(!csv.contains(",0,"));
    }

    #[test]
    fn rejected_subject_projects_nothing_and_recovery_projects_again() {
        // Rejected: the rate is unresolved, so nothing is priced and no
        // recommendation exists to project — never an amount, never a zero.
        let rejected = project_savings(
            CheckId::UnattachedVolume,
            "AWS::EC2::Volume",
            "vol-0abc1234",
            10,
            None,
            true,
        );
        assert!(rejected.is_err());
        // Recovery: resolving the rate projects the same subject again with
        // the same stable identity and a proven amount.
        let recovered = project_savings(
            CheckId::UnattachedVolume,
            "AWS::EC2::Volume",
            "vol-0abc1234",
            10,
            Some(1),
            true,
        )
        .expect("recovered projection");
        assert!(recovered.contains("0.000010"));
        assert!(!recovered.contains(",0,"));
    }

    #[test]
    fn unpriced_consumer_results_keep_id_evidence_and_explicit_reasons() {
        let volume_key =
            containers_resource("AWS::EC2::Volume", "vol-0abc1234").expect("volume resource key");
        let volume_finding = containers_finding(
            CheckId::UnattachedVolume.as_str().as_bytes(),
            "vol-0abc1234",
            b"cur://containers",
            AmountBasis::Gross {
                usd_micros: 10_000_000,
            },
            23,
            17,
        )
        .expect("volume finding");
        let volume_keys = [volume_key];
        let volume_findings = [&volume_finding];
        let volume_view = view_for(&volume_findings, &volume_keys).expect("volume view");
        let volume_assessment = assess_containers(
            &volume_view,
            &request(
                vec![ContainersInput {
                    binding: containers_binding(
                        CheckId::UnattachedVolume,
                        "AWS::EC2::Volume",
                        "vol-0abc1234",
                        "cur://containers",
                        23,
                        17,
                    ),
                    check: CheckId::UnattachedVolume,
                    evidence: volume_ev(true, 10, 0),
                }],
                ContainersRates {
                    rate_per_unit: None,
                },
            ),
        );
        let volume_recommendations = current_recommendations(&volume_view, &volume_assessment);
        assert_eq!(volume_recommendations.len(), 1);
        let volume = &volume_recommendations[0];
        assert_eq!(volume.subject_id(), "vol-0abc1234");
        assert_eq!(volume.check, CheckId::UnattachedVolume);
        assert_eq!(
            volume.evidence_reference(),
            EvidenceReference::from_bytes([23; 32])
        );
        assert_eq!(volume.evidence_period(), 17);
        assert_eq!(
            volume.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate,
            }
        );
        assert_eq!(volume.priced_monthly_savings_micros(), None);
        assert!(
            savings_input(
                &volume_view,
                &volume_assessment,
                volume,
                None,
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("unpriced volume is not an error")
            .is_none()
        );

        let cluster_key =
            containers_resource("AWS::EKS::Cluster", "cl-0abc1234").expect("cluster resource key");
        let cluster_finding = containers_finding(
            CheckId::EmptyCluster.as_str().as_bytes(),
            "cl-0abc1234",
            b"cur://containers",
            AmountBasis::Gross {
                usd_micros: 24_000_000,
            },
            24,
            18,
        )
        .expect("cluster finding");
        let cluster_keys = [cluster_key];
        let cluster_findings = [&cluster_finding];
        let cluster_view = view_for(&cluster_findings, &cluster_keys).expect("cluster view");
        let cluster_assessment = assess_containers(
            &cluster_view,
            &request(
                vec![ContainersInput {
                    binding: containers_binding(
                        CheckId::EmptyCluster,
                        "AWS::EKS::Cluster",
                        "cl-0abc1234",
                        "cur://containers",
                        24,
                        18,
                    ),
                    check: CheckId::EmptyCluster,
                    evidence: cluster_ev(false, 0, 24, 0),
                }],
                ContainersRates::resolved(1),
            ),
        );
        let cluster_recommendations = current_recommendations(&cluster_view, &cluster_assessment);
        assert_eq!(cluster_recommendations.len(), 1);
        let cluster = &cluster_recommendations[0];
        assert_eq!(cluster.subject_id(), "cl-0abc1234");
        assert_eq!(cluster.check, CheckId::EmptyCluster);
        assert_eq!(
            cluster.evidence_reference(),
            EvidenceReference::from_bytes([24; 32])
        );
        assert_eq!(cluster.evidence_period(), 18);
        assert_eq!(
            cluster.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingObservation,
            }
        );
        assert!(
            savings_input(
                &cluster_view,
                &cluster_assessment,
                cluster,
                None,
                "USD",
                BillingPeriod::Monthly,
            )
            .expect("unpriced cluster is not an error")
            .is_none()
        );

        let active = assess_containers(
            &volume_view,
            &request(
                vec![ContainersInput {
                    binding: containers_binding(
                        CheckId::UnattachedVolume,
                        "AWS::EC2::Volume",
                        "vol-0abc1234",
                        "cur://containers",
                        23,
                        17,
                    ),
                    check: CheckId::UnattachedVolume,
                    evidence: volume_ev(false, 10, 45),
                }],
                ContainersRates::resolved(1),
            ),
        );
        assert!(current_recommendations(&volume_view, &active).is_empty());
    }

    include!("consumer_security.rs");
}
