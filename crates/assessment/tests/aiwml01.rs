use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    FindingView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wml01::consumer::{
    ProjectionError, project_savings_batch, project_savings_row,
};
use inventory_assessment::waste::wml01::{
    CheckId, Classification, DependencyScope, ELIGIBLE_KIND, EndpointEvidence,
    MIN_LOOKBACK_MINUTES, MIN_OVERSIZED_SAVINGS_MICROS, NotAssessedReason, RateQuote, SignalSource,
    classify,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const RATE: i128 = 1_000;
const THRESHOLD: i128 = MIN_OVERSIZED_SAVINGS_MICROS;

fn evidence(invocations_per_minute: i128, hours: i128, instances: u64) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some([7; 32]),
        period: Some(7),
        kind: ELIGIBLE_KIND,
        source: Some(SignalSource::InvocationMeter),
        invocations_per_minute: Some(invocations_per_minute),
        lookback_minutes: Some(MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(hours),
        deployed_instances: Some(instances),
        instance_type_digest: Some([11; 32]),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: Some(DependencyScope::Complete),
    }
}

fn bound_evidence(
    finding: FindingView<'_>,
    invocations_per_minute: i128,
    hours: i128,
    instances: u64,
) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some(*finding.resource().digest().as_bytes()),
        period: Some(finding.finding().period()),
        ..evidence(invocations_per_minute, hours, instances)
    }
}

fn finding(
    check: CheckId,
    evidence_reference: [u8; 32],
) -> Result<Finding, Box<dyn std::error::Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross { usd_micros: 1 },
    )?;
    Ok(Finding::new(
        check.finding_rule_id(),
        b"2",
        b"ep-0abc1234",
        b"cloudwatch://invocations",
        EvidenceReference::from_bytes(evidence_reference),
        7,
        envelope,
    )?)
}

#[test]
fn public_classifier_isolates_ids_and_preserves_recovery() {
    let rate = RateQuote::unbound(Some(RATE));
    let idle = evidence(0, 168, 2);
    let oversized = evidence(5, 168, 3);
    let priced = Classification::Priced {
        period_savings_micros: 336_000,
    };

    assert_eq!(
        classify(CheckId::IdleEndpoint, &idle, rate, THRESHOLD),
        priced
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &oversized,
            rate,
            THRESHOLD,
        ),
        priced
    );
    assert_eq!(
        classify(CheckId::OversizedInferenceMinimum, &idle, rate, THRESHOLD),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::IdleEndpoint, &oversized, rate, THRESHOLD),
        Classification::NotEligible
    );

    for (check, valid, active_invocations) in [
        (CheckId::IdleEndpoint, idle, 1),
        (CheckId::OversizedInferenceMinimum, oversized, 11),
    ] {
        let first = classify(check, &valid, rate, THRESHOLD);
        assert_eq!(first, priced);
        assert_eq!(classify(check, &valid, rate, THRESHOLD), first);
        assert_eq!(
            classify(check, &valid, rate, THRESHOLD - 1),
            first,
            "the exact threshold remains priced after lowering the caller threshold"
        );
        assert_eq!(
            classify(check, &valid, rate, THRESHOLD + 1),
            Classification::BelowThreshold
        );

        let missing_field = EndpointEvidence {
            instance_type_digest: None,
            ..valid
        };
        assert_eq!(
            classify(check, &missing_field, rate, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingInstanceType)
        );
        let missing_interval = EndpointEvidence {
            lookback_minutes: None,
            ..valid
        };
        assert_eq!(
            classify(check, &missing_interval, rate, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
        let missing_scope = EndpointEvidence {
            dependency_scope: None,
            ..valid
        };
        assert_eq!(
            classify(check, &missing_scope, rate, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        let active = EndpointEvidence {
            invocations_per_minute: Some(active_invocations),
            ..valid
        };
        assert_eq!(
            classify(check, &active, rate, THRESHOLD),
            Classification::NotEligible
        );
        let protected = EndpointEvidence {
            protection_blocks_cleanup: true,
            ..valid
        };
        assert_eq!(
            classify(check, &protected, rate, THRESHOLD),
            Classification::NotEligible
        );

        assert_eq!(classify(check, &valid, rate, THRESHOLD), first);
    }

    assert_eq!(
        classify(
            CheckId::IdleEndpoint,
            &evidence(0, 2, 1),
            RateQuote::unbound(Some(i128::MAX)),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &evidence(5, 2, 2),
            RateQuote::unbound(Some(i128::MAX)),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn public_projection_rejects_reachable_overflow_without_partial_publication() {
    macro_rules! fixture {
        ($result:expr) => {{
            let result = $result;
            match result {
                Ok(value) => value,
                Err(error) => panic!("fixture construction failed: {error}"),
            }
        }};
    }
    let account = fixture!(AccountId::parse("123456789012"));
    let key = ResourceKey {
        account,
        region: fixture!(Region::parse("us-east-1")),
        kind: fixture!(Kind::parse(ELIGIBLE_KIND)),
        id: fixture!(ResourceId::parse("ep-0abc1234")),
    };
    let source = b"cloudwatch://invocations";
    let idle_finding = fixture!(finding(CheckId::IdleEndpoint, [17; 32]));
    let oversized_finding = fixture!(finding(CheckId::OversizedInferenceMinimum, [18; 32]));
    let coverage = [ResourceCoverageEvidence::new(
        &key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let findings = [&idle_finding, &oversized_finding];
    let source_links = [(&key, source.as_slice())];
    let mut builder = ViewBuilder::new();
    let section = builder.add_section(SectionInput {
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
    });
    assert!(section.is_ok());
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = fixture!(share_view(&view, &policy));
    let current = view
        .findings()
        .find(|candidate| candidate.finding().rule_id() == CheckId::IdleEndpoint.finding_rule_id());
    let current = current.expect("idle fixture finding absent");
    let oversized = view.findings().find(|candidate| {
        candidate.finding().rule_id() == CheckId::OversizedInferenceMinimum.finding_rule_id()
    });
    let oversized = oversized.expect("oversized fixture finding absent");
    let foreign_finding = fixture!(finding(CheckId::IdleEndpoint, [19; 32]));
    let foreign_findings = [&foreign_finding];
    let mut foreign_builder = ViewBuilder::new();
    fixture!(foreign_builder.add_section(SectionInput {
        id: "wml01-foreign",
        status: SectionStatus::Complete,
        findings: &foreign_findings,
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
    }));
    let foreign_view = foreign_builder.finish();
    let foreign = foreign_view
        .findings()
        .next()
        .expect("foreign fixture finding absent");
    let idle_valid = bound_evidence(current, 0, 168, 2);
    assert_eq!(
        project_savings_row(
            CheckId::IdleEndpoint,
            &view,
            &safe,
            foreign,
            bound_evidence(foreign, 0, 168, 2),
            RateQuote::unbound(Some(RATE)),
            THRESHOLD,
        ),
        Err(ProjectionError::NotCurrentFinding)
    );
    let oversized_valid = bound_evidence(oversized, 5, 168, 3);
    let rate = RateQuote::unbound(Some(RATE));

    for (check, current_finding, valid) in [
        (CheckId::IdleEndpoint, current, idle_valid),
        (
            CheckId::OversizedInferenceMinimum,
            oversized,
            oversized_valid,
        ),
    ] {
        assert_eq!(
            classify(check, &valid, rate, THRESHOLD),
            Classification::Priced {
                period_savings_micros: 336_000,
            }
        );
        assert_eq!(
            project_savings_row(check, &view, &safe, current_finding, valid, rate, THRESHOLD,),
            Err(ProjectionError::MissingPriceAuthority)
        );
        assert_eq!(
            project_savings_row(check, &view, &safe, current_finding, valid, rate, THRESHOLD,),
            Err(ProjectionError::MissingPriceAuthority)
        );

        let adverse = [
            (
                EndpointEvidence {
                    instance_type_digest: None,
                    ..valid
                },
                NotAssessedReason::MissingInstanceType,
            ),
            (
                EndpointEvidence {
                    lookback_minutes: None,
                    ..valid
                },
                NotAssessedReason::MissingLookback,
            ),
            (
                EndpointEvidence {
                    dependency_scope: None,
                    ..valid
                },
                NotAssessedReason::MissingDependencyScope,
            ),
        ];
        for (rejected, reason) in adverse {
            assert_eq!(
                project_savings_row(
                    check,
                    &view,
                    &safe,
                    current_finding,
                    rejected,
                    rate,
                    THRESHOLD,
                ),
                Err(ProjectionError::NotPriced(Classification::NotAssessed(
                    reason
                )))
            );
        }

        let active_invocations = match check {
            CheckId::IdleEndpoint => 1,
            CheckId::OversizedInferenceMinimum => 11,
        };
        let active = EndpointEvidence {
            invocations_per_minute: Some(active_invocations),
            ..valid
        };
        assert_eq!(
            project_savings_row(
                check,
                &view,
                &safe,
                current_finding,
                active,
                rate,
                THRESHOLD,
            ),
            Err(ProjectionError::NotPriced(Classification::NotEligible))
        );
        let protected = EndpointEvidence {
            protection_blocks_cleanup: true,
            ..valid
        };
        assert_eq!(
            project_savings_row(
                check,
                &view,
                &safe,
                current_finding,
                protected,
                rate,
                THRESHOLD,
            ),
            Err(ProjectionError::NotPriced(Classification::NotEligible))
        );

        let overflow = match check {
            CheckId::IdleEndpoint => EndpointEvidence {
                invocations_per_minute: Some(0),
                instance_hours_per_instance: Some(2),
                deployed_instances: Some(1),
                ..valid
            },
            CheckId::OversizedInferenceMinimum => EndpointEvidence {
                invocations_per_minute: Some(5),
                instance_hours_per_instance: Some(2),
                deployed_instances: Some(2),
                ..valid
            },
        };
        assert_eq!(
            project_savings_row(
                check,
                &view,
                &safe,
                current_finding,
                overflow,
                RateQuote::unbound(Some(i128::MAX)),
                THRESHOLD,
            ),
            Err(ProjectionError::NotPriced(Classification::NotAssessed(
                NotAssessedReason::ArithmeticOverflow
            )))
        );

        assert_eq!(
            project_savings_row(check, &view, &safe, current_finding, valid, rate, THRESHOLD,),
            Err(ProjectionError::MissingPriceAuthority)
        );
    }

    assert_eq!(
        project_savings_row(
            CheckId::OversizedInferenceMinimum,
            &view,
            &safe,
            current,
            idle_valid,
            rate,
            THRESHOLD,
        ),
        Err(ProjectionError::FindingRuleMismatch)
    );
    assert_eq!(
        project_savings_row(
            CheckId::IdleEndpoint,
            &view,
            &safe,
            oversized,
            oversized_valid,
            rate,
            THRESHOLD,
        ),
        Err(ProjectionError::FindingRuleMismatch)
    );
    assert_eq!(
        project_savings_batch(
            &view,
            &safe,
            &[(
                CheckId::OversizedInferenceMinimum,
                current,
                idle_valid,
                rate,
                THRESHOLD
            ),],
        ),
        Err(ProjectionError::FindingRuleMismatch)
    );
    assert_eq!(
        project_savings_batch(
            &view,
            &safe,
            &[(
                CheckId::IdleEndpoint,
                oversized,
                oversized_valid,
                rate,
                THRESHOLD
            ),],
        ),
        Err(ProjectionError::FindingRuleMismatch)
    );
    let wrong_subject = EndpointEvidence {
        deployed_digest: Some([99; 32]),
        ..idle_valid
    };
    assert_eq!(
        project_savings_row(
            CheckId::IdleEndpoint,
            &view,
            &safe,
            current,
            wrong_subject,
            rate,
            THRESHOLD,
        ),
        Err(ProjectionError::EvidenceBindingMismatch)
    );

    let overflow_oversized = EndpointEvidence {
        invocations_per_minute: Some(5),
        instance_hours_per_instance: Some(2),
        deployed_instances: Some(2),
        ..oversized_valid
    };
    assert_eq!(
        project_savings_batch(
            &view,
            &safe,
            &[
                (CheckId::IdleEndpoint, current, idle_valid, rate, THRESHOLD,),
                (
                    CheckId::OversizedInferenceMinimum,
                    oversized,
                    overflow_oversized,
                    RateQuote::unbound(Some(i128::MAX)),
                    THRESHOLD,
                ),
            ],
        ),
        Err(ProjectionError::NotPriced(Classification::NotAssessed(
            NotAssessedReason::ArithmeticOverflow
        )))
    );

    for (check, current_finding, valid) in [
        (CheckId::IdleEndpoint, current, idle_valid),
        (
            CheckId::OversizedInferenceMinimum,
            oversized,
            oversized_valid,
        ),
    ] {
        assert_eq!(
            project_savings_batch(
                &view,
                &safe,
                &[
                    (check, current_finding, valid, rate, THRESHOLD),
                    (check, current_finding, valid, rate, THRESHOLD),
                ],
            ),
            Err(ProjectionError::DuplicateBinding)
        );
    }

    assert_eq!(
        classify(CheckId::IdleEndpoint, &idle_valid, rate, THRESHOLD),
        Classification::Priced {
            period_savings_micros: 336_000
        }
    );
    assert_eq!(
        classify(
            CheckId::OversizedInferenceMinimum,
            &oversized_valid,
            rate,
            THRESHOLD,
        ),
        Classification::Priced {
            period_savings_micros: 336_000
        }
    );
    assert_eq!(
        project_savings_batch(
            &view,
            &safe,
            &[
                (CheckId::IdleEndpoint, current, idle_valid, rate, THRESHOLD,),
                (
                    CheckId::OversizedInferenceMinimum,
                    oversized,
                    oversized_valid,
                    rate,
                    THRESHOLD,
                ),
            ],
        ),
        Err(ProjectionError::MissingPriceAuthority)
    );
}
