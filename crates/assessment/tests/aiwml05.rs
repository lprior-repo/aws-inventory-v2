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

// A green current view requires a Fresh/None finding with a KnownZero or Gross
// estimate. KnownZero supplies no nonzero price authority; the WML request still
// uses only WmlRates::unsupported(), so no amount can be projected from it.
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
    // Finding stable identity is independent of the evidence reference. Create
    // it with the public constructor, then capture the real payload reference.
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
        // The repeated component is authentic duplicate evidence, not a second
        // subject or a second recommendation.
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

    // Replaying the same accepted request is deterministic and does not turn
    // duplicate evidence or an unsupported rate into a savings claim.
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
    let states = [
        // valid -> adverse missing observation -> active counterexample -> recovery
        (
            valid,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(NotAssessedReason::MissingRate),
        ),
        (
            missing,
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(NotAssessedReason::MissingObservation),
        ),
        (active, Classification::NotEligible, None),
        (
            valid,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(NotAssessedReason::MissingRate),
        ),
    ];
    for (index, (evidence, expected, unpriced_reason)) in states.into_iter().enumerate() {
        let period = 17_u64
            .checked_add(u64::try_from(index)?)
            .ok_or("period overflow")?;
        let fixture = fixture(check, kind, subject, source, period, evidence)?;
        let keys = [fixture.key.clone()];
        let findings = [&fixture.finding];
        let view = view_for(&findings, &keys)?;
        let request = WmlRequest {
            inputs: vec![fixture.input.clone()],
            rates: WmlRates::unsupported(),
            policy: policy(),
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

        let current = current_recommendations(&view, &assessment);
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
        // The configured ceiling is 20; exact equality is an active counterexample.
        vector_ev(true, 20, 24, 14, 45),
    )
}
