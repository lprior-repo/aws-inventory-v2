use super::*;
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn ml_resource(kind: &str, id: &str) -> Result<ResourceKey, Box<dyn std::error::Error>> {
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

fn ml_binding(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    evidence_byte: u8,
    period: u64,
) -> MlBinding {
    MlBinding {
        resource: ml_resource(kind, subject).expect("valid ML resource"),
        source: source.to_string(),
        stable_id: consumer::ml_finding_version(
            check.as_str().as_bytes(),
            b"1",
            subject,
            source.as_bytes(),
            crate::evidence::fact::AmountBasis::Gross { usd_micros: 1 },
            evidence_byte,
            period,
        )
        .expect("valid ML stable identity")
        .stable_id(),
        evidence_reference: EvidenceReference::from_bytes([evidence_byte; 32]),
        period,
    }
}

fn notebook_ev(unattached: bool, quantity: i128, age_days: i128) -> MlEvidence {
    MlEvidence {
        resource_kind: ResourceKind::NotebookInstance,
        unattached,
        artifact_age_observed: true,
        artifact_age_days: 0,
        artifact_active: false,
        quantity,
        age_days,
    }
}

fn artifact_ev(
    artifact_age_observed: bool,
    artifact_age_days: i128,
    quantity: i128,
    age_days: i128,
) -> MlEvidence {
    MlEvidence {
        resource_kind: ResourceKind::TrainingArtifact,
        unattached: false,
        artifact_age_observed,
        artifact_age_days,
        artifact_active: false,
        quantity,
        age_days,
    }
}

fn notebook_input(subject: &str, quantity: i128) -> MlInput {
    MlInput {
        binding: ml_binding(
            CheckId::UnattachedNotebookStorage,
            "AWS::SageMaker::NotebookInstance",
            subject,
            "cur://ml",
            23,
            17,
        ),
        check: CheckId::UnattachedNotebookStorage,
        evidence: notebook_ev(true, quantity, 45),
    }
}

fn artifact_input(subject: &str, quantity: i128) -> MlInput {
    MlInput {
        binding: ml_binding(
            CheckId::ExpiredTrainingArtifact,
            "AWS::SageMaker::TrainingJobArtifact",
            subject,
            "cur://ml",
            24,
            18,
        ),
        check: CheckId::ExpiredTrainingArtifact,
        evidence: artifact_ev(true, 90, quantity, 45),
    }
}

fn request(inputs: Vec<MlInput>, rates: MlRates) -> MlRequest {
    MlRequest {
        inputs,
        rates,
        policy: MlPolicy::default_policy(),
    }
}

fn assess_against(request: &MlRequest, authoritative: &[MlInput]) -> MlAssessment {
    let findings = authoritative
        .iter()
        .map(|input| consumer::ml_finding_for_input(input).expect("valid authoritative finding"))
        .collect::<Vec<_>>();
    let keys = authoritative
        .iter()
        .map(|input| input.binding.resource.clone())
        .collect::<Vec<_>>();
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let view = consumer::view_for(&finding_refs, &keys).expect("valid authoritative view");
    assess_ml(&view, request)
}

fn assess_authoritative(request: &MlRequest) -> MlAssessment {
    assess_against(request, &request.inputs)
}

#[test]
fn consumer_publishes_only_priced_and_never_republishes_after_rejection() {
    let valid = assess_authoritative(&request(
        vec![
            notebook_input("ml-notebook-1", 10),
            artifact_input("ml-artifact-1", 24),
        ],
        MlRates::resolved(1),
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
        vec![
            notebook_input("ml-notebook-1", 10),
            artifact_input("ml-artifact-1", 24),
        ],
        MlRates {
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
            notebook_input("ml-notebook-1", 10),
            MlInput {
                binding: ml_binding(
                    CheckId::UnattachedNotebookStorage,
                    "AWS::SageMaker::NotebookInstance",
                    "ml-notebook-2",
                    "cur://ml",
                    23,
                    17,
                ),
                check: CheckId::UnattachedNotebookStorage,
                evidence: notebook_ev(false, 10, 45),
            },
            artifact_input("ml-artifact-1", 5),
        ],
        MlRates::resolved(1),
    ));
    assert_eq!(mixed.publication().len(), 1);
    assert_eq!(
        mixed.publication()[0].binding.resource.id.as_str(),
        "ml-notebook-1"
    );
    assert_eq!(mixed.priced_total_monthly_savings(), 10);
}
#[cfg(test)]
mod classification {
    include!("classification.rs");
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

    fn ml_finding(
        rule_id: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        ml_finding_version(rule_id, b"1", subject, source, basis, evidence_byte, period)
    }

    pub(super) fn ml_finding_version(
        rule_id: &[u8],
        rule_version: &[u8],
        subject: &str,
        source: &[u8],
        basis: AmountBasis,
        evidence_byte: u8,
        period: u64,
    ) -> Result<Finding, FactError> {
        ml_finding_with_reference(
            rule_id,
            rule_version,
            subject,
            source,
            basis,
            EvidenceReference::from_bytes([evidence_byte; 32]),
            period,
        )
    }

    pub(super) fn ml_finding_for_input(input: &MlInput) -> Result<Finding, FactError> {
        ml_finding_with_reference(
            input.check.as_str().as_bytes(),
            b"1",
            input.binding.resource.id.as_str(),
            input.binding.source.as_bytes(),
            AmountBasis::Gross { usd_micros: 1 },
            input.binding.evidence_reference,
            input.binding.period,
        )
    }

    fn ml_finding_with_reference(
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
            .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, b"cur://ml"))
            .collect();
        let source_links: Vec<_> = keys.iter().map(|key| (key, b"cur://ml" as &[u8])).collect();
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
        put_section(&mut builder, "ml-waste", findings, keys, false)?;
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
        let resource_key = ml_resource(kind, subject).map_err(|error| error.to_string())?;
        let resource_finding = ml_finding(
            check.as_str().as_bytes(),
            subject,
            b"cur://ml",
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
            CheckId::UnattachedNotebookStorage => notebook_input(subject, quantity),
            CheckId::ExpiredTrainingArtifact => artifact_input(subject, quantity),
        };
        input.binding = ml_binding(check, kind, subject, "cur://ml", 23, 17);
        let assessment = assess_ml(
            &view,
            &request(
                vec![input],
                MlRates {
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
            CheckId::UnattachedNotebookStorage,
            "AWS::SageMaker::NotebookInstance",
            "ml-notebook-0abc1234",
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
    fn expired_training_artifact_projects_its_own_known_savings_row() {
        let csv = project_savings(
            CheckId::ExpiredTrainingArtifact,
            "AWS::SageMaker::TrainingJobArtifact",
            "ml-artifact-0abc1234",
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
            CheckId::UnattachedNotebookStorage,
            "AWS::SageMaker::NotebookInstance",
            "ml-notebook-0abc1234",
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
            CheckId::UnattachedNotebookStorage,
            "AWS::SageMaker::NotebookInstance",
            "ml-notebook-0abc1234",
            10,
            None,
            true,
        );
        assert!(rejected.is_err());
        // Recovery: resolving the rate projects the same subject again with
        // the same stable identity and a proven amount.
        let recovered = project_savings(
            CheckId::UnattachedNotebookStorage,
            "AWS::SageMaker::NotebookInstance",
            "ml-notebook-0abc1234",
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
        let volume_key = ml_resource("AWS::SageMaker::NotebookInstance", "ml-notebook-0abc1234")
            .expect("volume resource key");
        let volume_finding = ml_finding(
            CheckId::UnattachedNotebookStorage.as_str().as_bytes(),
            "ml-notebook-0abc1234",
            b"cur://ml",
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
        let volume_assessment = assess_ml(
            &volume_view,
            &request(
                vec![MlInput {
                    binding: ml_binding(
                        CheckId::UnattachedNotebookStorage,
                        "AWS::SageMaker::NotebookInstance",
                        "ml-notebook-0abc1234",
                        "cur://ml",
                        23,
                        17,
                    ),
                    check: CheckId::UnattachedNotebookStorage,
                    evidence: notebook_ev(true, 10, 0),
                }],
                MlRates {
                    rate_per_unit: None,
                },
            ),
        );
        let volume_recommendations = current_recommendations(&volume_view, &volume_assessment);
        assert_eq!(volume_recommendations.len(), 1);
        let volume = &volume_recommendations[0];
        assert_eq!(volume.subject_id(), "ml-notebook-0abc1234");
        assert_eq!(volume.check, CheckId::UnattachedNotebookStorage);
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

        let cluster_key = ml_resource(
            "AWS::SageMaker::TrainingJobArtifact",
            "ml-artifact-0abc1234",
        )
        .expect("cluster resource key");
        let cluster_finding = ml_finding(
            CheckId::ExpiredTrainingArtifact.as_str().as_bytes(),
            "ml-artifact-0abc1234",
            b"cur://ml",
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
        let cluster_assessment = assess_ml(
            &cluster_view,
            &request(
                vec![MlInput {
                    binding: ml_binding(
                        CheckId::ExpiredTrainingArtifact,
                        "AWS::SageMaker::TrainingJobArtifact",
                        "ml-artifact-0abc1234",
                        "cur://ml",
                        24,
                        18,
                    ),
                    check: CheckId::ExpiredTrainingArtifact,
                    evidence: artifact_ev(false, 0, 24, 0),
                }],
                MlRates::resolved(1),
            ),
        );
        let cluster_recommendations = current_recommendations(&cluster_view, &cluster_assessment);
        assert_eq!(cluster_recommendations.len(), 1);
        let cluster = &cluster_recommendations[0];
        assert_eq!(cluster.subject_id(), "ml-artifact-0abc1234");
        assert_eq!(cluster.check, CheckId::ExpiredTrainingArtifact);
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

        let active = assess_ml(
            &volume_view,
            &request(
                vec![MlInput {
                    binding: ml_binding(
                        CheckId::UnattachedNotebookStorage,
                        "AWS::SageMaker::NotebookInstance",
                        "ml-notebook-0abc1234",
                        "cur://ml",
                        23,
                        17,
                    ),
                    check: CheckId::UnattachedNotebookStorage,
                    evidence: notebook_ev(false, 10, 45),
                }],
                MlRates::resolved(1),
            ),
        );
        assert!(current_recommendations(&volume_view, &active).is_empty());
    }

    include!("consumer_security.rs");
}
