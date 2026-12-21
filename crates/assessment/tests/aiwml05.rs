use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::wml05::{
    CheckId, Classification, NotAssessedReason, ResourceKind, SavingsOutcome, WmlBinding,
    WmlEvidence, WmlInput, WmlPolicy, WmlRates, WmlRequest, assess_wml, current_recommendations,
    priced_amount_text, recommendations, savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const SCOPE: &[u8] = b"aws/123456789012";

type TestError = Box<dyn std::error::Error>;
type TestResult<T> = Result<T, TestError>;

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {{
        let (left, right) = (&$left, &$right);
        if left != right {
            return Err(format!(
                "assertion failed: {} == {} (left: {left:?}, right: {right:?})",
                stringify!($left),
                stringify!($right),
            )
            .into());
        }
    }};
}

macro_rules! ensure {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    }};
}

fn resource(kind: &str, id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

fn policy() -> WmlPolicy {
    WmlPolicy {
        component_threshold: 10,
        vector_threshold: 24,
        min_lookback_days: 14,
        retention_days: 30,
        overprovision_ceiling_pct: 20,
    }
}

fn component_ev(
    invocations_observed: bool,
    invocation_count: i128,
    quantity: i128,
    lookback_days: i128,
    age_days: i128,
) -> WmlEvidence {
    WmlEvidence {
        resource_kind: ResourceKind::InferenceComponent,
        invocations_observed,
        invocation_count,
        utilization_observed: false,
        utilization_pct: 0,
        quantity,
        lookback_days,
        age_days,
    }
}

fn vector_ev(
    utilization_observed: bool,
    utilization_pct: i128,
    quantity: i128,
    lookback_days: i128,
    age_days: i128,
) -> WmlEvidence {
    WmlEvidence {
        resource_kind: ResourceKind::VectorIndex,
        invocations_observed: false,
        invocation_count: 0,
        utilization_observed,
        utilization_pct,
        quantity,
        lookback_days,
        age_days,
    }
}

fn view_envelope() -> Result<Envelope, FactError> {
    Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, SCOPE)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::KnownZero,
    )
}

fn finding(
    check: CheckId,
    subject: &str,
    source: &str,
    evidence_reference: EvidenceReference,
    period: u64,
) -> Result<Finding, FactError> {
    Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject.as_bytes(),
        source.as_bytes(),
        evidence_reference,
        period,
        view_envelope()?,
    )
}

struct Fixture {
    input: WmlInput,
    finding: Finding,
    key: ResourceKey,
}

fn fixture(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    period: u64,
    evidence: WmlEvidence,
) -> TestResult<Fixture> {
    let key = resource(kind, subject)?;
    let placeholder = EvidenceReference::from_bytes([0; 32]);
    let stable_id = finding(check, subject, source, placeholder, period)?.stable_id();
    let input = WmlInput::from_captured(
        WmlBinding {
            resource: key.clone(),
            source: source.to_owned(),
            stable_id,
            evidence_reference: placeholder,
            period,
        },
        check,
        evidence,
    );
    let finding = finding(
        check,
        subject,
        source,
        input.binding.evidence_reference,
        period,
    )?;
    Ok(Fixture {
        input,
        finding,
        key,
    })
}

fn view_for<'a>(
    findings: &'a [&'a Finding],
    keys: &'a [ResourceKey],
) -> TestResult<AssessmentView<'a>> {
    let coverage: Vec<_> = findings
        .iter()
        .zip(keys.iter())
        .map(|(finding, key)| {
            ResourceCoverageEvidence::new(
                key,
                Eligibility::Eligible,
                true,
                finding.evidence_source(),
            )
        })
        .collect();
    let source_links: Vec<_> = findings
        .iter()
        .zip(keys.iter())
        .map(|(finding, key)| (key, finding.evidence_source()))
        .collect();
    let finding_resources: Vec<_> = findings
        .iter()
        .copied()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect();
    let count = u32::try_from(findings.len())?;
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wml-waste",
            status: SectionStatus::Complete,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: count,
                observed: count,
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
            observed_at_ms: OBSERVED_AT_MS,
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

#[test]
fn public_unsupported_rates_preserve_ids_duplicates_and_unpriced_projection() -> TestResult<()> {
    let component = fixture(
        CheckId::UnusedInferenceComponent,
        "AWS::SageMaker::InferenceComponent",
        "ic-public",
        "cw://sagemaker",
        17,
        component_ev(true, 0, 10, 14, 45),
    )?;
    let vector = fixture(
        CheckId::OverprovisionedVectorCapacity,
        "AWS::OpenSearch::Index",
        "vi-public",
        "cw://vectors",
        18,
        vector_ev(true, 5, 24, 14, 45),
    )?;
    let keys = [component.key.clone(), vector.key.clone()];
    let findings = [&component.finding, &vector.finding];
    let view = view_for(&findings, &keys)?;
    let request = WmlRequest {
        inputs: vec![
            component.input.clone(),
            vector.input.clone(),
            component.input.clone(),
        ],
        rates: WmlRates::unsupported(),
        policy: policy(),
    };
    let assessment = assess_wml(&view, &request);

    ensure_eq!(assessment.items().len(), 2);
    ensure!(assessment.publication().is_empty());
    ensure_eq!(assessment.priced_total_monthly_savings(), 0);
    for (check, subject, expected) in [
        (CheckId::UnusedInferenceComponent, "ic-public", &component),
        (CheckId::OverprovisionedVectorCapacity, "vi-public", &vector),
    ] {
        ensure_eq!(
            assessment
                .items()
                .iter()
                .filter(|item| item.check == check)
                .count(),
            1
        );
        let item = assessment
            .items()
            .iter()
            .find(|item| item.check == check)
            .ok_or("deployed check ID missing")?;
        ensure_eq!(item.binding.resource.id.as_str(), subject);
        ensure_eq!(
            item.binding.evidence_reference,
            expected.input.binding.evidence_reference
        );
        ensure_eq!(
            item.classification,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    let current = current_recommendations(&view, &assessment);
    ensure_eq!(current.len(), 2);
    ensure_eq!(recommendations(&view, &assessment), current);
    for recommendation in &current {
        let expected = match recommendation.check {
            CheckId::UnusedInferenceComponent => &component,
            CheckId::OverprovisionedVectorCapacity => &vector,
        };
        ensure_eq!(
            recommendation.subject_id(),
            expected.input.binding.resource.id.as_str()
        );
        ensure_eq!(
            recommendation.rule_id(),
            recommendation.check.as_str().as_bytes()
        );
        ensure_eq!(
            recommendation.evidence_reference(),
            expected.input.binding.evidence_reference
        );
        ensure_eq!(
            recommendation.evidence_period(),
            expected.input.binding.period
        );
        ensure_eq!(
            recommendation.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate,
            }
        );
        ensure_eq!(recommendation.priced_monthly_savings_micros(), None);
        ensure!(priced_amount_text(recommendation).is_none());
        ensure!(
            savings_input(
                &view,
                &assessment,
                recommendation,
                None,
                "USD",
                BillingPeriod::Monthly,
            )?
            .is_none()
        );
    }

    let repeated = assess_wml(&view, &request);
    ensure_eq!(repeated, assessment);
    ensure_eq!(current_recommendations(&view, &repeated), current);
    Ok(())
}

fn exercise_transitions(
    check: CheckId,
    kind: &str,
    subject: &str,
    source: &str,
    valid: WmlEvidence,
    missing: WmlEvidence,
    active: WmlEvidence,
) -> TestResult<()> {
    let retained = WmlEvidence {
        age_days: 29,
        ..valid
    };
    let boundary = WmlEvidence {
        age_days: 30,
        ..valid
    };
    let states = [
        (
            valid,
            WmlRates::test_rate(1),
            Classification::Priced {
                monthly_savings: if check == CheckId::UnusedInferenceComponent {
                    10
                } else {
                    24
                },
            },
            None,
        ),
        (
            valid,
            WmlRates::unsupported(),
            Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(NotAssessedReason::MissingRate),
        ),
        (
            valid,
            WmlRates::test_rate(-1),
            Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(NotAssessedReason::InvalidRate),
        ),
        (
            valid,
            WmlRates::test_rate(i128::MAX),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(NotAssessedReason::ArithmeticOverflow),
        ),
        (
            retained,
            WmlRates::unsupported(),
            Classification::NotEligible,
            None,
        ),
        (
            retained,
            WmlRates::test_rate(-1),
            Classification::NotEligible,
            None,
        ),
        (
            retained,
            WmlRates::test_rate(i128::MAX),
            Classification::NotEligible,
            None,
        ),
        (
            boundary,
            WmlRates::unsupported(),
            Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(NotAssessedReason::MissingRate),
        ),
        (
            boundary,
            WmlRates::test_rate(1),
            Classification::Priced {
                monthly_savings: if check == CheckId::UnusedInferenceComponent {
                    10
                } else {
                    24
                },
            },
            None,
        ),
        (
            boundary,
            WmlRates::test_rate(-1),
            Classification::NotAssessed(NotAssessedReason::InvalidRate),
            Some(NotAssessedReason::InvalidRate),
        ),
        (
            boundary,
            WmlRates::test_rate(i128::MAX),
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
            Some(NotAssessedReason::ArithmeticOverflow),
        ),
        (
            missing,
            WmlRates::unsupported(),
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(NotAssessedReason::MissingObservation),
        ),
        (
            active,
            WmlRates::unsupported(),
            Classification::NotEligible,
            None,
        ),
        (
            valid,
            WmlRates::test_rate(1),
            Classification::Priced {
                monthly_savings: if check == CheckId::UnusedInferenceComponent {
                    10
                } else {
                    24
                },
            },
            None,
        ),
    ];
    for (index, (evidence, rates, expected, unpriced_reason)) in states.into_iter().enumerate() {
        let period = 17_u64
            .checked_add(u64::try_from(index)?)
            .ok_or("period overflow")?;
        let fixture = fixture(check, kind, subject, source, period, evidence)?;
        let keys = [fixture.key.clone()];
        let findings = [&fixture.finding];
        let view = view_for(&findings, &keys)?;
        let request = WmlRequest {
            inputs: vec![fixture.input.clone()],
            rates,
            policy: policy(),
        };
        if evidence.age_days == 29 {
            let recovery_fixture = fixture(
                check,
                kind,
                subject,
                source,
                period.checked_add(1).ok_or("period overflow")?,
                WmlEvidence {
                    age_days: 30,
                    ..evidence
                },
            )?;
            let recovery_keys = [recovery_fixture.key.clone()];
            let recovery_findings = [&recovery_fixture.finding];
            let recovery_view = view_for(&recovery_findings, &recovery_keys)?;
            let recovered = assess_wml(
                &recovery_view,
                &WmlRequest {
                    inputs: vec![recovery_fixture.input.clone()],
                    rates: WmlRates::test_rate(1),
                    policy: policy(),
                },
            );
            ensure_eq!(
                recovered
                    .items()
                    .first()
                    .ok_or("recovered item missing")?
                    .classification,
                Classification::Priced {
                    monthly_savings: if check == CheckId::UnusedInferenceComponent {
                        10
                    } else {
                        24
                    }
                }
            );
            ensure_eq!(recovered.publication().len(), 1);
            let recovered_recommendation = current_recommendations(&recovery_view, &recovered)
                .into_iter()
                .next()
                .ok_or("recovered recommendation missing")?;
            ensure!(
                savings_input(
                    &recovery_view,
                    &recovered,
                    &recovered_recommendation,
                    priced_amount_text(&recovered_recommendation).as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )?
                .is_some()
            );
        }
        let prior_recommendation = if evidence.age_days == 29
            || (evidence.age_days == 30
                && (expected == Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    || expected
                        == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)))
        {
            let mut prior_policy = policy();
            prior_policy.retention_days = 0;
            let prior_rates = WmlRates::test_rate(1);
            let prior_assessment = assess_wml(
                &view,
                &WmlRequest {
                    inputs: vec![fixture.input.clone()],
                    rates: prior_rates,
                    policy: prior_policy,
                },
            );
            Some(
                current_recommendations(&view, &prior_assessment)
                    .into_iter()
                    .next()
                    .ok_or("prior priced recommendation missing")?,
            )
        } else {
            None
        };
        let assessment = assess_wml(&view, &request);
        ensure_eq!(assessment.items().len(), 1);
        if let Some(prior_recommendation) = prior_recommendation.as_ref() {
            ensure_eq!(
                savings_input(
                    &view,
                    &assessment,
                    prior_recommendation,
                    Some(if check == CheckId::UnusedInferenceComponent {
                        "0.000010"
                    } else {
                        "0.000024"
                    }),
                    "USD",
                    BillingPeriod::Monthly,
                ),
                Err(inventory_assessment::report::csv::savings::SavingsInputError::InvalidAmount)
            );
        }
        ensure_eq!(
            assessment
                .items()
                .first()
                .ok_or("assessment item missing")?
                .classification,
            expected
        );
        if evidence.age_days == 29 {
            ensure!(current_recommendations(&view, &assessment).is_empty());
            ensure!(assessment.publication().is_empty());
            ensure_eq!(assessment.priced_total_monthly_savings(), 0);
        }
        if expected == Classification::NotAssessed(NotAssessedReason::InvalidRate)
            || expected == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        {
            ensure!(assessment.publication().is_empty());
            ensure_eq!(assessment.priced_total_monthly_savings(), 0);
        }
        let current = current_recommendations(&view, &assessment);
        if let Classification::Priced { monthly_savings } = expected {
            ensure_eq!(assessment.publication().len(), 1);
            ensure_eq!(assessment.priced_total_monthly_savings(), monthly_savings);
            ensure_eq!(current.len(), 1);
            let recommendation = current.first().ok_or("priced recommendation missing")?;
            let amount = priced_amount_text(recommendation);
            let expected_amount = if monthly_savings == 10 {
                "0.000010"
            } else {
                "0.000024"
            };
            ensure_eq!(amount.as_deref(), Some(expected_amount));
            ensure!(
                savings_input(
                    &view,
                    &assessment,
                    recommendation,
                    amount.as_deref(),
                    "USD",
                    BillingPeriod::Monthly,
                )?
                .is_some()
            );
        } else {
            ensure!(assessment.publication().is_empty());
            ensure_eq!(assessment.priced_total_monthly_savings(), 0);
        }
        if let Some(reason) = unpriced_reason {
            ensure_eq!(current.len(), 1);
            let recommendation = current.first().ok_or("unpriced recommendation missing")?;
            ensure_eq!(recommendation.check, check);
            ensure_eq!(recommendation.subject_id(), subject);
            ensure_eq!(
                recommendation.evidence_reference(),
                fixture.input.binding.evidence_reference
            );
            ensure_eq!(
                recommendation.evidence_period(),
                fixture.input.binding.period
            );
            ensure_eq!(recommendation.outcome, SavingsOutcome::NotPriced { reason });
            ensure_eq!(recommendation.priced_monthly_savings_micros(), None);
            ensure!(priced_amount_text(recommendation).is_none());
            ensure!(
                savings_input(
                    &view,
                    &assessment,
                    recommendation,
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                )?
                .is_none()
            );
        } else {
            ensure!(current.is_empty());
            ensure!(assessment.publication().is_empty());
            ensure_eq!(assessment.priced_total_monthly_savings(), 0);
        }
    }
    Ok(())
}

#[test]
fn component_public_transitions_do_not_reuse_results() -> TestResult<()> {
    exercise_transitions(
        CheckId::UnusedInferenceComponent,
        "AWS::SageMaker::InferenceComponent",
        "ic-transition",
        "cw://sagemaker",
        component_ev(true, 0, 10, 14, 45),
        component_ev(false, 0, 10, 14, 45),
        component_ev(true, 1, 10, 14, 45),
    )
}

#[test]
fn vector_public_transitions_do_not_reuse_results() -> TestResult<()> {
    exercise_transitions(
        CheckId::OverprovisionedVectorCapacity,
        "AWS::OpenSearch::Index",
        "vi-transition",
        "cw://vectors",
        vector_ev(true, 5, 24, 14, 45),
        vector_ev(false, 5, 24, 14, 45),
        vector_ev(true, 20, 24, 14, 45),
    )
}
