#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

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
    Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, SCOPE)?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::KnownZero,
    })
}

fn finding(
    check: CheckId,
    subject: &str,
    source: &str,
    evidence_reference: EvidenceReference,
    period: u64,
) -> Result<Finding, FactError> {
    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: subject.as_bytes(),
        evidence_source: source.as_bytes(),
        evidence_reference,
        period,
        envelope: view_envelope()?,
    })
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
    let invalid_evidence = WmlEvidence {
        quantity: -1,
        ..valid
    };
    let invalid_policy = WmlPolicy {
        retention_days: -1,
        ..policy()
    };
    let states = [
        (
            valid,
            policy(),
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        ),
        (retained, policy(), Classification::NotEligible),
        (
            boundary,
            policy(),
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        ),
        (
            WmlEvidence {
                age_days: 30,
                ..active
            },
            policy(),
            Classification::NotEligible,
        ),
        (
            WmlEvidence {
                age_days: 30,
                ..missing
            },
            policy(),
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
        ),
        (
            missing,
            policy(),
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
        ),
        (active, policy(), Classification::NotEligible),
        (
            invalid_evidence,
            policy(),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        ),
        (
            WmlEvidence {
                age_days: -1,
                ..valid
            },
            policy(),
            Classification::NotAssessed(NotAssessedReason::InvalidAge),
        ),
        (
            valid,
            if check == CheckId::UnusedInferenceComponent {
                WmlPolicy {
                    component_threshold: -1,
                    ..policy()
                }
            } else {
                WmlPolicy {
                    vector_threshold: -1,
                    ..policy()
                }
            },
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy),
        ),
        (
            valid,
            invalid_policy,
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy),
        ),
        (
            valid,
            policy(),
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        ),
    ];
    for (index, (evidence, case_policy, expected)) in states.into_iter().enumerate() {
        let period = 17_u64
            .checked_add(u64::try_from(index)?)
            .ok_or("period overflow")?;
        let case_fixture = fixture(check, kind, subject, source, period, evidence)?;
        let keys = [case_fixture.key.clone()];
        let findings = [&case_fixture.finding];
        let view = view_for(&findings, &keys)?;
        let request = WmlRequest {
            inputs: vec![case_fixture.input.clone()],
            rates: WmlRates::unsupported(),
            policy: case_policy,
        };
        let assessment = assess_wml(&view, &request);
        ensure_eq!(assessment.items().len(), 1);
        ensure_eq!(
            assessment
                .items()
                .first()
                .ok_or("assessment item missing")?
                .classification,
            expected
        );
        ensure!(assessment.publication().is_empty());
        ensure_eq!(assessment.priced_total_monthly_savings(), 0);
        if evidence.age_days == 29 {
            ensure!(current_recommendations(&view, &assessment).is_empty());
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
            let recovery_request = WmlRequest {
                inputs: vec![recovery_fixture.input.clone()],
                rates: WmlRates::unsupported(),
                policy: policy(),
            };
            let recovered = assess_wml(&recovery_view, &recovery_request);
            ensure_eq!(
                recovered
                    .items()
                    .first()
                    .ok_or("recovered assessment item missing")?
                    .classification,
                Classification::NotAssessed(NotAssessedReason::MissingRate)
            );
            let recovered_recommendations = current_recommendations(&recovery_view, &recovered);
            ensure_eq!(recovered_recommendations.len(), 1);
            ensure_eq!(
                recovered_recommendations
                    .first()
                    .ok_or("recovered recommendation missing")?
                    .outcome,
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::MissingRate,
                }
            );
        }
        let current = current_recommendations(&view, &assessment);
        if expected == Classification::NotEligible {
            ensure!(current.is_empty());
        } else {
            ensure_eq!(current.len(), 1);
            let recommendation = current.first().ok_or("unpriced recommendation missing")?;
            let reason = match expected {
                Classification::NotAssessed(reason) => reason,
                _ => return Err("unexpected classification".into()),
            };
            ensure_eq!(recommendation.check, check);
            ensure_eq!(recommendation.subject_id(), subject);
            ensure_eq!(
                recommendation.evidence_reference(),
                case_fixture.input.binding.evidence_reference
            );
            ensure_eq!(
                recommendation.evidence_period(),
                case_fixture.input.binding.period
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
        }
        ensure_eq!(assess_wml(&view, &request), assessment);
        ensure_eq!(current_recommendations(&view, &assessment), current);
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
