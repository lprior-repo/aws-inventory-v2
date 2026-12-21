//! External-consumer coverage for the public Lambda policy and report boundary.
//!
//! `LambdaEvidence::from_finding` is the only production external constructor;
//! it deliberately records no telemetry observation. These tests exercise its
//! fail-closed unknown result and binding/projection behavior without
//! manufacturing a priced success. The pure public threshold decision is checked
//! at and immediately below the boundary for both policy IDs.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, FindingView, ResourceCoverageEvidence,
    ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wlambda04::{
    CheckId, Classification, LambdaAssessment, LambdaBinding, LambdaEvidence, LambdaInput,
    LambdaPolicy, LambdaRates, NotAssessedReason, assess_lambda_bound, assess_lambda_savings_csv,
    threshold_classification,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const PERIOD: u64 = 30;
const SOURCE: &[u8] = b"lambda://wlambda04/public-consumer";

fn deployed_resource(id: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse(id)?,
    })
}

fn finding_for(
    check: CheckId,
    key: &ResourceKey,
    evidence_reference: u8,
) -> Result<Finding, Box<dyn Error>> {
    let scope = format!("aws/123456789012/{}", key.id.as_str());
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT_MS,
        1000,
        AmountBasis::KnownZero,
    )?;
    Ok(Finding::new(
        check.as_str().as_bytes(),
        b"1",
        key.id.as_str().as_bytes(),
        SOURCE,
        EvidenceReference::from_bytes([evidence_reference; 32]),
        PERIOD,
        envelope,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let findings = [finding];
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let source_links = [(key, SOURCE)];
    let finding_resources = [FindingResourceBinding::new(finding, key)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "lambda-waste",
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
            observed_at_ms: OBSERVED_AT_MS,
        },
        &finding_resources,
    )?;
    Ok(builder.finish())
}

fn input_for(
    check: CheckId,
    key: &ResourceKey,
    finding: FindingView<'_>,
) -> Result<LambdaInput, Box<dyn Error>> {
    Ok(LambdaInput {
        check,
        resource: key.clone(),
        evidence: LambdaEvidence::from_finding(check, finding)?,
        binding: LambdaBinding::from_finding(finding),
    })
}

fn assert_unpriced_result(
    assessment: &LambdaAssessment,
    check: CheckId,
    key: &ResourceKey,
    expected: Classification,
) {
    assert_eq!(assessment.items().len(), 1);
    let item = &assessment.items()[0];
    assert_eq!(item.input.check, check);
    assert_eq!(&item.input.resource, key);
    assert_eq!(item.classification, expected);
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
}

fn public_csv(view: &AssessmentView<'_>, inputs: &[LambdaInput]) -> Result<String, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let redaction = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(view, &redaction)?;
    Ok(assess_lambda_savings_csv(
        view,
        &safe,
        inputs,
        LambdaPolicy::default_policy(),
        LambdaRates::unresolved(),
    )?)
}

fn exercise_public_sequence(check: CheckId, id: &str) -> Result<(), Box<dyn Error>> {
    let key = deployed_resource(id)?;
    let current = finding_for(check, &key, 7)?;
    let other = finding_for(check, &key, 8)?;
    let current_view = view_for(&current, &key)?;
    let other_view = view_for(&other, &key)?;
    let valid = input_for(
        check,
        &key,
        current_view
            .findings()
            .next()
            .ok_or("current finding missing")?,
    )?;
    let adverse = LambdaInput {
        check,
        resource: key.clone(),
        evidence: valid.evidence,
        binding: LambdaBinding::from_finding(
            other_view
                .findings()
                .next()
                .ok_or("other finding missing")?,
        ),
    };
    let policy = LambdaPolicy::default_policy();
    let rates = LambdaRates::unresolved();

    let accepted = assess_lambda_bound(&current_view, &[valid.clone()], policy, rates);
    assert_unpriced_result(
        &accepted,
        check,
        &key,
        Classification::NotAssessed(NotAssessedReason::MissingLookback),
    );

    let repeated = assess_lambda_bound(
        &current_view,
        &[valid.clone(), valid.clone()],
        policy,
        rates,
    );
    assert_eq!(repeated, accepted);
    assert_unpriced_result(
        &repeated,
        check,
        &key,
        Classification::NotAssessed(NotAssessedReason::MissingLookback),
    );
    assert_eq!(
        public_csv(&current_view, &[valid.clone(), valid.clone()])?,
        SAVINGS_CSV_HEADER
    );

    let rejected = assess_lambda_bound(&current_view, &[adverse.clone()], policy, rates);
    assert_unpriced_result(
        &rejected,
        check,
        &key,
        Classification::NotAssessed(NotAssessedReason::InvalidBinding),
    );
    assert_eq!(public_csv(&current_view, &[adverse])?, SAVINGS_CSV_HEADER);

    let recovered = assess_lambda_bound(&current_view, &[valid.clone()], policy, rates);
    assert_eq!(recovered, accepted);
    assert_unpriced_result(
        &recovered,
        check,
        &key,
        Classification::NotAssessed(NotAssessedReason::MissingLookback),
    );
    assert_eq!(public_csv(&current_view, &[valid])?, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn high_retry_public_consumers_preserve_fail_closed_sequence() -> Result<(), Box<dyn Error>> {
    exercise_public_sequence(CheckId::HighRetrySpend, "retry-fn")
}

#[test]
fn recursive_public_consumers_preserve_fail_closed_sequence() -> Result<(), Box<dyn Error>> {
    exercise_public_sequence(CheckId::RecursiveInvocationCost, "recursive-fn")
}

#[test]
fn public_threshold_boundary_covers_both_policy_ids() {
    let policy = LambdaPolicy::default_policy();
    for threshold in [policy.retry_threshold, policy.recursion_threshold] {
        assert_eq!(
            threshold_classification(threshold, threshold),
            Classification::Priced {
                monthly_savings: threshold,
            }
        );
        assert_eq!(
            threshold_classification(threshold - 1, threshold),
            Classification::BelowThreshold {
                monthly_cost: threshold - 1,
            }
        );
    }
}
