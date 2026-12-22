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
    expected_evidence: LambdaEvidence,
    expected: &Classification,
) -> Result<(), Box<dyn Error>> {
    let Some(item) = assessment.items().first() else {
        return Err("assessment has no result".into());
    };
    if assessment.items().len() != 1
        || item.input.check != check
        || &item.input.resource != key
        || item.input.evidence != expected_evidence
        || &item.classification != expected
        || !assessment.publication().is_empty()
        || assessment.priced_total_monthly_savings() != 0
    {
        return Err("assessment did not preserve the expected unpriced result".into());
    }
    Ok(())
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

fn exercise_unobserved_binding_sequence(check: CheckId, id: &str) -> Result<(), Box<dyn Error>> {
    let key = deployed_resource(id)?;
    let finding = finding_for(check, &key, 7)?;
    let adverse_finding = finding_for(check, &key, 8)?;
    let current_view = view_for(&finding, &key)?;
    let adverse_view = view_for(&adverse_finding, &key)?;
    let finding_view = current_view
        .findings()
        .next()
        .ok_or("current finding missing")?;
    let bound_unobserved = input_for(check, &key, finding_view)?;
    let adverse = LambdaInput {
        check,
        resource: key.clone(),
        evidence: bound_unobserved.evidence,
        binding: LambdaBinding::from_finding(
            adverse_view
                .findings()
                .next()
                .ok_or("adverse finding missing")?,
        ),
    };
    let rates = LambdaRates::unresolved();
    let expected_missing_observation =
        Classification::NotAssessed(NotAssessedReason::MissingObservation);
    let initially_unpriced = assess_lambda_bound(
        &current_view,
        std::slice::from_ref(&bound_unobserved),
        LambdaPolicy::default_policy(),
        rates,
    );
    assert_unpriced_result(
        &initially_unpriced,
        check,
        &key,
        bound_unobserved.evidence,
        &expected_missing_observation,
    )?;
    let repeated = assess_lambda_bound(
        &current_view,
        &[bound_unobserved.clone(), bound_unobserved.clone()],
        LambdaPolicy::default_policy(),
        rates,
    );
    if repeated != initially_unpriced {
        return Err("duplicate evidence changed the assessment result".into());
    }
    assert_unpriced_result(
        &repeated,
        check,
        &key,
        bound_unobserved.evidence,
        &expected_missing_observation,
    )?;
    if public_csv(
        &current_view,
        &[bound_unobserved.clone(), bound_unobserved.clone()],
    )? != SAVINGS_CSV_HEADER
    {
        return Err("duplicate unobserved evidence produced public CSV rows".into());
    }

    let rejected = assess_lambda_bound(
        &current_view,
        std::slice::from_ref(&adverse),
        LambdaPolicy::default_policy(),
        rates,
    );
    assert_unpriced_result(
        &rejected,
        check,
        &key,
        bound_unobserved.evidence,
        &Classification::NotAssessed(NotAssessedReason::InvalidBinding),
    )?;
    if public_csv(&current_view, std::slice::from_ref(&adverse))? != SAVINGS_CSV_HEADER {
        return Err("invalid binding produced public CSV rows".into());
    }
    if public_csv(&current_view, &[bound_unobserved.clone(), adverse.clone()])?
        != SAVINGS_CSV_HEADER
    {
        return Err("adverse binding produced public CSV rows".into());
    }

    let recovery = assess_lambda_bound(
        &current_view,
        std::slice::from_ref(&bound_unobserved),
        LambdaPolicy::default_policy(),
        rates,
    );
    if recovery != initially_unpriced {
        return Err("assessment failed to recover after adverse binding".into());
    }
    assert_unpriced_result(
        &recovery,
        check,
        &key,
        bound_unobserved.evidence,
        &expected_missing_observation,
    )?;
    if public_csv(&current_view, std::slice::from_ref(&bound_unobserved))? != SAVINGS_CSV_HEADER {
        return Err("recovered unobserved evidence produced public CSV rows".into());
    }
    Ok(())
}

#[test]
fn high_retry_public_consumers_preserve_unobserved_fail_closed_sequence()
-> Result<(), Box<dyn Error>> {
    exercise_unobserved_binding_sequence(CheckId::HighRetrySpend, "retry-fn")
}

#[test]
fn recursive_public_consumers_preserve_unobserved_fail_closed_sequence()
-> Result<(), Box<dyn Error>> {
    exercise_unobserved_binding_sequence(CheckId::RecursiveInvocationCost, "recursive-fn")
}
