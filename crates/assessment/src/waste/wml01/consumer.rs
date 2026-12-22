use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::redaction::ShareSafeReport;

use super::decision::{CheckId, Classification, EndpointEvidence, RateQuote, classify};

pub const MAX_SAVINGS_RECOMMENDATIONS: usize =
    crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule does not match the selected waste check")]
    FindingRuleMismatch,
    #[error("evidence does not bind to the current finding subject and period")]
    EvidenceBindingMismatch,
    #[error("classifier did not produce a priced result: {0:?}")]
    NotPriced(Classification),
    #[error("an authoritative SageMaker on-demand price binding is unavailable")]
    MissingPriceAuthority,
    #[error("duplicate subject/check binding in batch")]
    DuplicateBinding,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyRows,
    #[error("bounded allocation failed")]
    AllocationFailed,
}

fn current_ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let ordinal = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
            && candidate.finding().period() == requested.finding().period()
            && candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                == requested
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
    })?;
    u32::try_from(ordinal).ok()
}

fn validate_finding(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
) -> Result<(), ProjectionError> {
    let ordinal = current_ordinal(view, finding).ok_or(ProjectionError::NotCurrentFinding)?;
    if finding.finding().rule_id() != check.finding_rule_id() {
        return Err(ProjectionError::FindingRuleMismatch);
    }
    if !safe_report.finding_matches(
        ordinal,
        finding.finding(),
        finding.resource(),
        finding.rank(),
    ) {
        return Err(ProjectionError::NotCurrentFinding);
    }
    Ok(())
}

fn validate_evidence_binding(
    finding: FindingView<'_>,
    evidence: EndpointEvidence,
) -> Result<(), ProjectionError> {
    if evidence
        .deployed_digest
        .is_some_and(|digest| digest != *finding.resource().digest().as_bytes())
        || evidence
            .period
            .is_some_and(|period| period != finding.finding().period())
    {
        return Err(ProjectionError::EvidenceBindingMismatch);
    }
    Ok(())
}

fn require_priced(classification: Classification) -> Result<(), ProjectionError> {
    match classification {
        Classification::Priced { .. } => Ok(()),
        other => Err(ProjectionError::NotPriced(other)),
    }
}

pub fn project_savings_row(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: EndpointEvidence,
    rate: RateQuote,
    threshold: i128,
) -> Result<String, ProjectionError> {
    validate_finding(check, view, safe_report, finding)?;
    validate_evidence_binding(finding, evidence)?;
    let classification = classify(check, &evidence, rate, threshold);
    require_priced(classification)?;
    Err(ProjectionError::MissingPriceAuthority)
}

pub fn project_savings_batch(
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    rows: &[(CheckId, FindingView<'_>, EndpointEvidence, RateQuote, i128)],
) -> Result<String, ProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ProjectionError::TooManyRows);
    }
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| ProjectionError::AllocationFailed)?;
    for (check, finding, evidence, _, _) in rows {
        validate_finding(*check, view, safe_report, *finding)?;
        validate_evidence_binding(*finding, *evidence)?;
        let binding = (*check, *finding.resource().digest().as_bytes());
        if seen.contains(&binding) {
            return Err(ProjectionError::DuplicateBinding);
        }
        seen.push(binding);
    }
    for (check, _, evidence, rate, threshold) in rows {
        let classification = classify(*check, evidence, *rate, *threshold);
        require_priced(classification)?;
    }
    if rows.is_empty() {
        return Ok(crate::report::csv::savings::SAVINGS_CSV_HEADER.to_owned());
    }
    Err(ProjectionError::MissingPriceAuthority)
}

#[cfg(test)]
mod tests {
    use super::super::decision::{CheckId, Classification, EndpointEvidence, NotAssessedReason};
    use super::{
        MAX_SAVINGS_RECOMMENDATIONS, ProjectionError, project_savings_batch, project_savings_row,
    };
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        Finding, ReasonCode,
    };
    use crate::evidence::view::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
        SectionStatus, ViewBuilder,
    };
    use crate::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
    use proptest::prelude::*;
    use proptest::test_runner::{Config, RngSeed, TestRunner};
    use std::error::Error;

    #[test]
    fn priced_unbound_quotes_are_explicitly_unpriced_at_the_report_boundary()
    -> Result<(), Box<dyn Error>> {
        let account = AccountId::parse("123456789012")?;
        let key = ResourceKey {
            account: account.clone(),
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::SageMaker::Endpoint")?,
            id: ResourceId::parse("ep-0abc1234")?,
        };
        let source = b"cloudwatch://invocations";
        let envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?;
        let finding = Finding::new(
            CheckId::IdleEndpoint.finding_rule_id(),
            b"2",
            b"ep-0abc1234",
            source,
            EvidenceReference::from_bytes([17; 32]),
            7,
            envelope,
        )?;
        let oversized_envelope = Envelope::new(
            EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            CoverageClass::Fresh,
            ReasonCode::None,
            1_735_689_600_000,
            1000,
            AmountBasis::Gross { usd_micros: 1 },
        )?;
        let oversized_finding = Finding::new(
            CheckId::OversizedInferenceMinimum.finding_rule_id(),
            b"3",
            b"ep-0abc1234",
            source,
            EvidenceReference::from_bytes([18; 32]),
            7,
            oversized_envelope,
        )?;
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            Eligibility::Eligible,
            true,
            source,
        )];
        let findings = [&finding, &oversized_finding];
        let source_links = [(&key, source.as_slice())];
        let mut builder = ViewBuilder::new();
        builder.add_section(SectionInput {
            id: "wml01",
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
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        })?;
        let view = builder.finish();
        let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let safe: ShareSafeReport<'_> = share_view(&view, &policy)?;
        let current = view
            .findings()
            .find(|candidate| {
                candidate.finding().rule_id() == CheckId::IdleEndpoint.finding_rule_id()
            })
            .ok_or("idle fixture finding absent")?;
        let oversized = view
            .findings()
            .find(|candidate| {
                candidate.finding().rule_id()
                    == CheckId::OversizedInferenceMinimum.finding_rule_id()
            })
            .ok_or("oversized fixture finding absent")?;
        let evidence = EndpointEvidence {
            deployed_digest: Some(*current.resource().digest().as_bytes()),
            period: Some(7),
            kind: "AWS::SageMaker::Endpoint",
            source: Some(super::super::decision::SignalSource::InvocationMeter),
            invocations_per_minute: Some(0),
            lookback_minutes: Some(super::super::decision::MIN_LOOKBACK_MINUTES),
            instance_hours_per_instance: Some(168),
            deployed_instances: Some(2),
            instance_type_digest: Some([11; 32]),
            instance_line_observed: true,
            protection_blocks_cleanup: false,
            dependency_scope: Some(super::super::decision::DependencyScope::Complete),
        };
        let unbound_rate = super::super::decision::RateQuote::unbound(Some(1_000));
        assert_eq!(
            super::super::decision::classify(
                CheckId::IdleEndpoint,
                &evidence,
                unbound_rate,
                336_000
            ),
            Classification::Priced {
                period_savings_micros: 336_000
            },
        );
        assert_eq!(
            project_savings_row(
                CheckId::IdleEndpoint,
                &view,
                &safe,
                current,
                evidence,
                unbound_rate,
                336_000,
            ),
            Err(ProjectionError::MissingPriceAuthority),
        );
        let unbound = super::super::decision::RateQuote::unbound(Some(1_000));
        let rejected = EndpointEvidence {
            invocations_per_minute: Some(1),
            ..evidence
        };
        assert!(matches!(
            project_savings_row(
                CheckId::IdleEndpoint,
                &view,
                &safe,
                current,
                rejected,
                unbound,
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotEligible)),
        ));
        assert_eq!(
            project_savings_row(
                CheckId::IdleEndpoint,
                &view,
                &safe,
                current,
                evidence,
                unbound,
                336_000,
            ),
            Err(ProjectionError::MissingPriceAuthority),
        );
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                current,
                evidence,
                super::super::decision::RateQuote::unbound(Some(1_000)),
                336_000,
            ),
            Err(ProjectionError::FindingRuleMismatch),
        );
        let mut wrong_subject = evidence;
        wrong_subject.deployed_digest = Some([99; 32]);
        assert_eq!(
            project_savings_row(
                CheckId::IdleEndpoint,
                &view,
                &safe,
                current,
                wrong_subject,
                super::super::decision::RateQuote::unbound(Some(1_000)),
                336_000,
            ),
            Err(ProjectionError::EvidenceBindingMismatch),
        );
        let mut wrong_period = evidence;
        wrong_period.period = Some(8);
        assert_eq!(
            project_savings_row(
                CheckId::IdleEndpoint,
                &view,
                &safe,
                current,
                wrong_period,
                super::super::decision::RateQuote::unbound(Some(1_000)),
                336_000,
            ),
            Err(ProjectionError::EvidenceBindingMismatch),
        );
        assert_eq!(
            project_savings_batch(
                &view,
                &safe,
                &[(
                    CheckId::IdleEndpoint,
                    current,
                    evidence,
                    unbound_rate,
                    336_000,
                )],
            ),
            Err(ProjectionError::MissingPriceAuthority),
        );
        let cross_check_evidence = EndpointEvidence {
            invocations_per_minute: Some(0),
            deployed_instances: Some(3),
            ..evidence
        };
        let priced_oversized_evidence = EndpointEvidence {
            invocations_per_minute: Some(5),
            deployed_instances: Some(3),
            ..evidence
        };
        assert_eq!(
            project_savings_batch(
                &view,
                &safe,
                &[
                    (
                        CheckId::IdleEndpoint,
                        current,
                        evidence,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000,
                    ),
                    (
                        CheckId::OversizedInferenceMinimum,
                        oversized,
                        cross_check_evidence,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000,
                    ),
                ],
            ),
            Err(ProjectionError::NotPriced(Classification::NotEligible)),
        );
        let high_rate = super::super::decision::RateQuote::unbound(Some(2_000));
        let oversized_evidence = EndpointEvidence {
            invocations_per_minute: Some(5),
            deployed_instances: Some(2),
            ..evidence
        };
        let oversized_rejected = EndpointEvidence {
            invocations_per_minute: Some(11),
            ..oversized_evidence
        };
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                oversized_rejected,
                high_rate,
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotEligible)),
        );
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                oversized_evidence,
                high_rate,
                336_000,
            ),
            Err(ProjectionError::MissingPriceAuthority),
        );
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                oversized_evidence,
                high_rate,
                336_000,
            ),
            Err(ProjectionError::MissingPriceAuthority),
        );
        let overflowing_oversized = EndpointEvidence {
            instance_hours_per_instance: Some(2),
            ..oversized_evidence
        };
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                overflowing_oversized,
                super::super::decision::RateQuote::unbound(Some(i128::MAX)),
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotAssessed(
                NotAssessedReason::ArithmeticOverflow,
            ))),
        );
        let missing_oversized_instance_type = EndpointEvidence {
            instance_type_digest: None,
            ..oversized_evidence
        };
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                missing_oversized_instance_type,
                high_rate,
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotAssessed(
                super::super::decision::NotAssessedReason::MissingInstanceType,
            ))),
        );
        let missing_oversized_meter_scope = EndpointEvidence {
            source: None,
            ..oversized_evidence
        };
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                missing_oversized_meter_scope,
                high_rate,
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotAssessed(
                super::super::decision::NotAssessedReason::MissingMeterObservations,
            ))),
        );
        let missing_oversized_instance_line = EndpointEvidence {
            instance_line_observed: false,
            ..oversized_evidence
        };
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                missing_oversized_instance_line,
                high_rate,
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotAssessed(
                super::super::decision::NotAssessedReason::MissingInstanceLine,
            ))),
        );
        let missing_oversized_dependency_scope = EndpointEvidence {
            dependency_scope: None,
            ..oversized_evidence
        };
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                missing_oversized_dependency_scope,
                high_rate,
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotAssessed(
                super::super::decision::NotAssessedReason::MissingDependencyScope,
            ))),
        );
        assert_eq!(
            project_savings_row(
                CheckId::OversizedInferenceMinimum,
                &view,
                &safe,
                oversized,
                EndpointEvidence {
                    instance_line_observed: false,
                    ..oversized_evidence
                },
                high_rate,
                336_000,
            ),
            Err(ProjectionError::NotPriced(Classification::NotAssessed(
                super::super::decision::NotAssessedReason::MissingInstanceLine,
            ))),
        );
        assert_eq!(
            project_savings_batch(
                &view,
                &safe,
                &[
                    (
                        CheckId::IdleEndpoint,
                        current,
                        evidence,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000,
                    ),
                    (
                        CheckId::IdleEndpoint,
                        current,
                        evidence,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000,
                    ),
                ],
            ),
            Err(ProjectionError::DuplicateBinding),
        );
        assert_eq!(
            project_savings_batch(
                &view,
                &safe,
                &[
                    (
                        CheckId::OversizedInferenceMinimum,
                        oversized,
                        oversized_evidence,
                        high_rate,
                        336_000,
                    ),
                    (
                        CheckId::OversizedInferenceMinimum,
                        oversized,
                        oversized_evidence,
                        high_rate,
                        336_000,
                    ),
                ],
            ),
            Err(ProjectionError::DuplicateBinding),
        );
        assert_eq!(
            project_savings_batch(
                &view,
                &safe,
                &[
                    (
                        CheckId::IdleEndpoint,
                        current,
                        evidence,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000,
                    ),
                    (
                        CheckId::OversizedInferenceMinimum,
                        oversized,
                        priced_oversized_evidence,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000,
                    ),
                ],
            ),
            Err(ProjectionError::MissingPriceAuthority),
        );
        let active = EndpointEvidence {
            invocations_per_minute: Some(11),
            ..evidence
        };
        assert!(matches!(
            project_savings_batch(
                &view,
                &safe,
                &[
                    (
                        CheckId::IdleEndpoint,
                        current,
                        evidence,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000
                    ),
                    (
                        CheckId::OversizedInferenceMinimum,
                        oversized,
                        active,
                        super::super::decision::RateQuote::unbound(Some(1_000)),
                        336_000
                    ),
                ],
            ),
            Err(ProjectionError::NotPriced(Classification::NotEligible)),
        ));
        assert_eq!(
            project_savings_row(
                CheckId::IdleEndpoint,
                &view,
                &safe,
                current,
                evidence,
                unbound,
                336_000,
            ),
            Err(ProjectionError::MissingPriceAuthority),
        );
        let cases = (0u8..2, 0i128..170, 0i128..12, 1u64..4);
        let mut runner = TestRunner::new(Config {
            cases: 64,
            rng_seed: RngSeed::Fixed(22_120_01),
            ..Config::default()
        });
        runner.run(&cases, |(policy, hours, invocations, instances)| {
            let (check, finding) = if policy == 0 {
                (CheckId::IdleEndpoint, current)
            } else {
                (CheckId::OversizedInferenceMinimum, oversized)
            };
            let sample = EndpointEvidence {
                invocations_per_minute: Some(invocations),
                instance_hours_per_instance: Some(hours),
                deployed_instances: Some(instances),
                ..evidence
            };
            let expected = if hours > 168 {
                Err(ProjectionError::NotPriced(Classification::NotAssessed(
                    NotAssessedReason::InvalidQuantity,
                )))
            } else {
                let qualifying = match check {
                    CheckId::IdleEndpoint => invocations == 0,
                    CheckId::OversizedInferenceMinimum => {
                        (1..=10).contains(&invocations) && instances > 1
                    }
                };
                if !qualifying {
                    Err(ProjectionError::NotPriced(Classification::NotEligible))
                } else {
                    let reducible_instances = match check {
                        CheckId::IdleEndpoint => Some(instances),
                        CheckId::OversizedInferenceMinimum => instances.checked_sub(1),
                    };
                    let savings = reducible_instances
                        .and_then(|count| hours.checked_mul(i128::from(count)))
                        .and_then(|value| value.checked_mul(1_000));
                    match savings {
                        Some(amount) if amount > 0 && amount >= 336_000 => {
                            Err(ProjectionError::MissingPriceAuthority)
                        }
                        Some(_) => Err(ProjectionError::NotPriced(Classification::BelowThreshold)),
                        None => Err(ProjectionError::NotPriced(Classification::NotAssessed(
                            NotAssessedReason::ArithmeticOverflow,
                        ))),
                    }
                }
            };
            prop_assert_eq!(
                project_savings_row(
                    check,
                    &view,
                    &safe,
                    finding,
                    sample,
                    super::super::decision::RateQuote::unbound(Some(1_000)),
                    336_000
                ),
                expected,
            );
            Ok(())
        })?;
        assert_eq!(
            project_savings_batch(&view, &safe, &[]),
            Ok(crate::report::csv::savings::SAVINGS_CSV_HEADER.to_owned()),
        );
        let row = (
            CheckId::IdleEndpoint,
            current,
            evidence,
            unbound_rate,
            336_000,
        );
        let too_many_rows = vec![row; MAX_SAVINGS_RECOMMENDATIONS + 1];
        assert_eq!(
            project_savings_batch(&view, &safe, &too_many_rows),
            Err(ProjectionError::TooManyRows),
        );
        Ok(())
    }
}
