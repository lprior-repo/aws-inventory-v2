use std::error::Error;

use proptest::prelude::*;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode, ResourceScope,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::BillingPeriod;
use inventory_assessment::waste::wlambda05::consumer::{
    LambdaInput, LambdaRequest, SavingsOutcome, assess_lambda, classify_batch,
    current_recommendations, priced_amount_text, recommendations, savings_input,
};
use inventory_assessment::waste::wlambda05::{
    AliasState, Architecture, CheckId, FunctionEvidence, LambdaPolicy, NotAssessedReason,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SOURCE: &[u8] = b"lambda://get-function-configuration+cur";
const SUBJECT: &[u8] = b"lambda-function-123";
const RULE: &[u8] = b"wlambda05.arch_price_delta";
const ALIAS_RULE: &[u8] = b"wlambda05.expired_test_alias";
const ALIAS_SOURCE: &[u8] = b"lambda://list-aliases";
const OBSERVED_AT: u64 = 1_735_689_600_000;
macro_rules! require {
    ($condition:expr, $($message:tt)+) => {{
        if !$condition {
            return Err(format!($($message)+).into());
        }
    }};
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("requirement failed: {}", stringify!($condition)).into());
        }
    }};
}

macro_rules! prop_require {
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(TestCaseError::fail(stringify!($condition)));
        }
    }};
}

macro_rules! require_eq {
    ($actual:expr, $expected:expr $(,)?) => {{
        let actual = &$actual;
        let expected = &$expected;
        if actual != expected {
            return Err(format!("expected {expected:?}, got {actual:?}").into());
        }
    }};
}

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Lambda::Function")?,
        id: ResourceId::parse("lambda-function-123")?,
    })
}

fn finding_with_context(
    rule: &[u8],
    source: &[u8],
    reference: u8,
    period: u64,
    context: EvidenceContext,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        OBSERVED_AT,
        1000,
        AmountBasis::Gross { usd_micros: 200 },
    )?;
    Ok(Finding::new(
        rule,
        b"1",
        SUBJECT,
        source,
        EvidenceReference::from_bytes([reference; 32]),
        period,
        envelope,
    )?)
}

fn finding(reference: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
    finding_with_context(
        RULE,
        SOURCE,
        reference,
        period,
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
    )
}

fn alias_finding(reference: u8, period: u64) -> Result<Finding, Box<dyn Error>> {
    finding_with_context(
        ALIAS_RULE,
        ALIAS_SOURCE,
        reference,
        period,
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
    )
}

fn view_for_findings<'a>(
    findings: &[&'a Finding],
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let _first = findings.first().ok_or("at least one finding is required")?;
    let status = if findings
        .iter()
        .any(|finding| matches!(finding.selected_context().scope(), ResourceScope::Unknown))
    {
        SectionStatus::Partial
    } else {
        SectionStatus::Complete
    };
    let coverage = findings
        .iter()
        .map(|finding| {
            ResourceCoverageEvidence::new(
                resource,
                Eligibility::Eligible,
                true,
                finding.evidence_source(),
            )
        })
        .collect::<Vec<_>>();
    let source_links = findings
        .iter()
        .map(|finding| (resource, finding.evidence_source()))
        .collect::<Vec<_>>();
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "lambda",
        status,
        findings,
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
        observed_at_ms: OBSERVED_AT,
    })?;
    Ok(builder.finish())
}

fn view_for<'a>(
    finding: &'a Finding,
    resource: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    view_for_findings(&[finding], resource)
}

fn arch_evidence() -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::X86_64,
        duration_gb_seconds: Some(200),
        requests: Some(10_000),
        arch_share_scaled: Some(10_000),
        alias_state: AliasState::Unobserved,
        alias_age_days: None,
    }
}

fn alias_evidence(state: AliasState, age: Option<i128>) -> FunctionEvidence {
    FunctionEvidence {
        architecture: Architecture::Arm64,
        duration_gb_seconds: None,
        requests: None,
        arch_share_scaled: None,
        alias_state: state,
        alias_age_days: age,
    }
}

fn request_for(
    finding: &Finding,
    resource: &ResourceKey,
    check: CheckId,
    evidence: FunctionEvidence,
) -> LambdaRequest {
    LambdaRequest {
        inputs: vec![LambdaInput {
            binding: inventory_assessment::waste::wlambda05::consumer::LambdaBinding {
                resource: resource.clone(),
                source: String::from_utf8_lossy(finding.evidence_source()).into_owned(),
                stable_id: finding.stable_id(),
                evidence_reference: finding.selected_provenance().evidence_reference(),
                period: finding.period(),
                observed_alias_state: AliasState::Unobserved,
                observed_alias_age_days: None,
            },
            check,
            evidence,
        }],
        policy: LambdaPolicy::default_policy(),
    }
}

fn request(finding: &Finding, resource: &ResourceKey) -> LambdaRequest {
    request_for(finding, resource, CheckId::ArchPriceDelta, arch_evidence())
}

fn alias_request(finding: &Finding, resource: &ResourceKey) -> LambdaRequest {
    alias_request_with_policy(finding, resource, LambdaPolicy::default_policy())
}

fn set_alias_evidence(input: &mut LambdaInput, state: AliasState, age: Option<i128>) {
    input.evidence.alias_state = state;
    input.evidence.alias_age_days = age;
    input.binding.observed_alias_state = state;
    input.binding.observed_alias_age_days = age;
}

fn set_unbound_alias_evidence(input: &mut LambdaInput, state: AliasState, age: Option<i128>) {
    input.evidence.alias_state = state;
    input.evidence.alias_age_days = age;
}

fn alias_request_with_policy(
    finding: &Finding,
    resource: &ResourceKey,
    policy: LambdaPolicy,
) -> LambdaRequest {
    let mut request = request_for(
        finding,
        resource,
        CheckId::ExpiredTestAlias,
        alias_evidence(AliasState::ExpiredTest, None),
    );
    request.policy = policy;
    if let Some(input) = request.inputs.first_mut() {
        input.binding.observed_alias_state = AliasState::ExpiredTest;
    }
    request
}
#[test]
fn current_evidence_binding_rejects_replaced_observation_then_recovers()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let initial = finding(1, 17)?;
    let initial_view = view_for(&initial, &resource)?;
    let initial_assessment = assess_lambda(&initial_view, &request(&initial, &resource));
    let initial_recommendations = current_recommendations(&initial_view, &initial_assessment);
    require_eq!(initial_recommendations.len(), 1);
    let initial_recommendation = initial_recommendations
        .first()
        .ok_or_else(|| std::io::Error::other("initial recommendation is missing"))?;
    require_eq!(
        initial_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require_eq!(priced_amount_text(initial_recommendation).as_deref(), None);
    require!(
        savings_input(
            &initial_view,
            &initial_assessment,
            initial_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    let replaced = finding(2, 18)?;
    let replaced_view = view_for(&replaced, &resource)?;
    require!(recommendations(&replaced_view, &initial_assessment).is_empty());
    require!(current_recommendations(&replaced_view, &initial_assessment).is_empty());

    let recovered_assessment = assess_lambda(&replaced_view, &request(&replaced, &resource));
    let recovered_recommendations = current_recommendations(&replaced_view, &recovered_assessment);
    require_eq!(recovered_recommendations.len(), 1);
    let recovered_recommendation = recovered_recommendations
        .first()
        .ok_or_else(|| std::io::Error::other("recovered recommendation is missing"))?;
    require_eq!(
        recovered_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require!(
        savings_input(
            &replaced_view,
            &recovered_assessment,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

fn assert_at<T>(values: &[T], index: usize) -> Result<&T, Box<dyn Error>> {
    values
        .get(index)
        .ok_or_else(|| std::io::Error::other(format!("expected item at index {index}")).into())
}

fn assert_at_mut<T>(values: &mut [T], index: usize) -> Result<&mut T, Box<dyn Error>> {
    values
        .get_mut(index)
        .ok_or_else(|| std::io::Error::other(format!("expected item at index {index}")).into())
}

#[test]
fn missing_pricing_input_is_explicit_and_never_published() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let evidence = finding(4, 20)?;
    let view = view_for(&evidence, &resource)?;
    let mut unknown_request = request(&evidence, &resource);
    let assessment = assess_lambda(&view, &unknown_request);
    let assessed = assessment
        .items()
        .first()
        .ok_or_else(|| std::io::Error::other("assessment result is missing"))?;
    require_eq!(assessed.evidence.duration_gb_seconds, Some(200));
    require_eq!(assessed.evidence.requests, Some(10_000));
    require_eq!(assessed.evidence.arch_share_scaled, Some(10_000));
    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 1);
    let recommendation = assert_at(&projected, 0)?;
    assert_eq!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    assert_eq!(priced_amount_text(assert_at(&projected, 0)?), None);
    require!(
        savings_input(
            &view,
            &assessment,
            assert_at(&projected, 0)?,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    assert_at_mut(&mut unknown_request.inputs, 0)?
        .evidence
        .duration_gb_seconds = None;
    let missing_duration = assess_lambda(&view, &unknown_request);
    let missing_duration_projection = current_recommendations(&view, &missing_duration);
    assert_eq!(missing_duration_projection.len(), 1);
    let missing_duration_recommendation = assert_at(&missing_duration_projection, 0)?;
    assert_eq!(
        missing_duration_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingDuration,
        }
    );
    require!(priced_amount_text(missing_duration_recommendation).is_none());
    require!(
        savings_input(
            &view,
            &missing_duration,
            missing_duration_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_missing_invalid_and_policy_reasons_keep_precedence() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let arch_finding = finding(35, 75)?;
    let arch_view = view_for(&arch_finding, &resource)?;
    let base = request(&arch_finding, &resource);
    let cases = [
        (
            None,
            Some(-1),
            Some(10_001),
            -1,
            NotAssessedReason::MissingDuration,
        ),
        (
            Some(200),
            None,
            Some(10_001),
            -1,
            NotAssessedReason::MissingRequests,
        ),
        (
            Some(200),
            Some(10_000),
            None,
            -1,
            NotAssessedReason::MissingArchShare,
        ),
        (
            Some(-2),
            Some(10_000),
            Some(10_000),
            -1,
            NotAssessedReason::InvalidQuantity,
        ),
        (
            Some(200),
            Some(10_000),
            Some(10_000),
            -1,
            NotAssessedReason::InvalidPolicy,
        ),
    ];
    for (duration, requests, share, threshold, reason) in cases {
        let mut request = base.clone();
        let input = assert_at_mut(&mut request.inputs, 0)?;
        input.evidence.duration_gb_seconds = duration;
        input.evidence.requests = requests;
        input.evidence.arch_share_scaled = share;
        request.policy.arch_threshold = threshold;
        let assessment = assess_lambda(&arch_view, &request);
        require_eq!(
            assert_at(assessment.items(), 0)?.classification,
            inventory_assessment::waste::wlambda05::Classification::NotAssessed(reason)
        );
        let projected = current_recommendations(&arch_view, &assessment);
        require_eq!(projected.len(), 1);
        require_eq!(projected[0].outcome, SavingsOutcome::NotPriced { reason });
        require!(
            savings_input(
                &arch_view,
                &assessment,
                &projected[0],
                None,
                "USD",
                BillingPeriod::Monthly,
            )?
            .is_none()
        );
    }

    let alias_finding = alias_finding(36, 76)?;
    let alias_view = view_for(&alias_finding, &resource)?;
    for age in [None, Some(-2)] {
        let mut policy = LambdaPolicy::default_policy();
        policy.alias_threshold = -1;
        let mut request = alias_request_with_policy(&alias_finding, &resource, policy);
        set_alias_evidence(
            assert_at_mut(&mut request.inputs, 0)?,
            AliasState::ExpiredTest,
            age,
        );
        let assessment = assess_lambda(&alias_view, &request);
        require_eq!(
            assert_at(assessment.items(), 0)?.classification,
            inventory_assessment::waste::wlambda05::Classification::NotAssessed(if age.is_none() {
                NotAssessedReason::MissingAliasAge
            } else {
                NotAssessedReason::InvalidQuantity
            },)
        );
        let recommendations = current_recommendations(&alias_view, &assessment);
        require_eq!(recommendations.len(), 1);
        let recommendation = assert_at(&recommendations, 0)?;
        require_eq!(
            recommendation.outcome,
            SavingsOutcome::NotPriced {
                reason: if age.is_none() {
                    NotAssessedReason::MissingAliasAge
                } else {
                    NotAssessedReason::InvalidQuantity
                }
            }
        );
        require!(
            savings_input(
                &alias_view,
                &assessment,
                recommendation,
                None,
                "USD",
                BillingPeriod::Monthly,
            )?
            .is_none()
        );
    }
    Ok(())
}

#[test]
fn consumer_supported_duration_without_rates_never_publishes() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    for (reference, duration, period) in [(11_u8, 100_i128, 51_u64), (12, 101, 52)] {
        let evidence = finding(reference, period)?;
        let view = view_for(&evidence, &resource)?;
        let mut request = request(&evidence, &resource);
        assert_at_mut(&mut request.inputs, 0)?
            .evidence
            .duration_gb_seconds = Some(duration);
        let assessment = assess_lambda(&view, &request);
        let assessed = assert_at(assessment.items(), 0)?;
        assert_eq!(assessed.evidence.duration_gb_seconds, Some(duration));
        let projected = current_recommendations(&view, &assessment);

        assert_eq!(projected.len(), 1);
        let recommendation = assert_at(&projected, 0)?;
        assert_eq!(recommendation.check_id().as_bytes(), RULE);
        assert_eq!(recommendation.rule_id(), RULE);
        assert_eq!(recommendation.evidence_period(), evidence.period());
        assert_eq!(
            recommendation.evidence_reference(),
            evidence.selected_provenance().evidence_reference()
        );
        assert_eq!(
            recommendation.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::MissingRate,
            }
        );
        assert_eq!(priced_amount_text(recommendation), None);
        let published = savings_input(
            &view,
            &assessment,
            recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?;
        require!(published.is_none());
    }
    Ok(())
}

#[test]
fn duplicate_classify_batch_collapses_per_subject_and_id() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let arch_finding = finding(20, 60)?;
    let alias_finding = alias_finding(21, 61)?;
    let arch_request = request(&arch_finding, &resource);
    let alias_request = alias_request(&alias_finding, &resource);
    let mut inputs = arch_request.inputs.clone();
    inputs.push(assert_at(&alias_request.inputs, 0)?.clone());
    let mut distinct_arch_duplicate = assert_at(&arch_request.inputs, 0)?.clone();
    distinct_arch_duplicate.evidence.duration_gb_seconds = Some(201);
    inputs.push(distinct_arch_duplicate);
    let duplicates = inputs.clone();
    inputs.extend(duplicates);

    let view = view_for_findings(&[&arch_finding, &alias_finding], &resource)?;
    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs,
            policy: arch_request.policy,
        },
    );
    assert_eq!(assessment.items().len(), 2);
    let arch_result = assert_at(assessment.items(), 0)?;
    let alias_result = assert_at(assessment.items(), 1)?;
    assert_eq!(arch_result.evidence.duration_gb_seconds, Some(200));
    assert_eq!(arch_result.binding.resource, resource);
    assert_eq!(
        arch_result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingRate,
        )
    );
    assert_eq!(alias_result.check, CheckId::ExpiredTestAlias);
    assert_eq!(alias_result.binding.resource, resource);
    assert_eq!(
        alias_result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );

    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 2);
    let arch_recommendation = assert_at(&projected, 0)?;
    assert_eq!(arch_recommendation.check_id().as_bytes(), RULE);
    let alias_recommendation = assert_at(&projected, 1)?;
    assert_eq!(alias_recommendation.check_id().as_bytes(), ALIAS_RULE);
    assert_eq!(
        alias_recommendation.subject_id(),
        alias_finding.subject_id()
    );
    assert_eq!(alias_recommendation.finding.resource(), &resource);
    assert_eq!(
        alias_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );
    assert_eq!(
        arch_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    Ok(())
}

#[test]
fn mismatched_active_alias_duplicate_recovers_to_observed_expired_alias()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(38, 78)?;
    let view = view_for(&finding, &resource)?;
    let mut valid = assert_at(&alias_request(&finding, &resource).inputs, 0)?.clone();
    set_alias_evidence(&mut valid, AliasState::ExpiredTest, Some(45));

    let mut active = valid.clone();
    set_unbound_alias_evidence(&mut active, AliasState::Active, Some(45));

    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs: vec![active.clone(), valid.clone()],
            policy: LambdaPolicy {
                alias_threshold: 45,
                retention_days: 30,
                ..LambdaPolicy::default_policy()
            },
        },
    );
    assert_eq!(assessment.items().len(), 1);
    let result = assert_at(assessment.items(), 0)?;
    assert_eq!(result.check, CheckId::ExpiredTestAlias);
    assert_eq!(result.binding.resource, resource);
    assert_eq!(result.evidence.alias_state, AliasState::ExpiredTest);
    assert_eq!(result.evidence.alias_age_days, Some(45));
    assert_eq!(
        result.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    let recommendations = current_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 1);
    assert_eq!(
        assert_at(&recommendations, 0)?.finding.resource(),
        &resource
    );
    assert_eq!(
        assert_at(&recommendations, 0)?.outcome,
        SavingsOutcome::BelowThreshold
    );
    Ok(())
}

#[test]
fn valid_duplicate_recovers_after_invalid_observation_binding() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(25, 65)?;
    let view = view_for(&finding, &resource)?;
    let valid = assert_at(&request(&finding, &resource).inputs, 0)?.clone();
    let mut invalid = valid.clone();
    invalid.binding.evidence_reference =
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([99; 32]);

    let results = classify_batch(
        &view,
        &[invalid.clone(), valid.clone()],
        LambdaPolicy::default_policy(),
    );
    assert_eq!(results.len(), 1);
    let result = assert_at(&results, 0)?;
    assert_eq!(
        result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingRate,
        )
    );
    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs: vec![invalid, valid],
            policy: LambdaPolicy::default_policy(),
        },
    );
    assert_eq!(assessment.items().len(), 1);
    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 1);
    let recommendation = assert_at(&projected, 0)?;
    assert_eq!(recommendation.check_id().as_bytes(), RULE);
    assert_eq!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require!(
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
    Ok(())
}

#[test]
fn consumer_rejects_invalid_observation_then_recovers() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let evidence = finding(26, 66)?;
    let view = view_for(&evidence, &resource)?;
    let valid_request = request(&evidence, &resource);
    let successful = assess_lambda(&view, &valid_request);
    let initial = current_recommendations(&view, &successful);
    assert_eq!(initial.len(), 1);
    let initial_recommendation = assert_at(&initial, 0)?;
    assert_eq!(
        initial_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );

    let mut invalid_request = valid_request.clone();
    assert_at_mut(&mut invalid_request.inputs, 0)?
        .binding
        .evidence_reference =
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([98; 32]);
    let rejected = assess_lambda(&view, &invalid_request);
    let rejected_result = assert_at(rejected.items(), 0)?;
    assert_eq!(
        rejected_result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    require!(current_recommendations(&view, &rejected).is_empty());

    let mut invalid_policy_request = valid_request.clone();
    invalid_policy_request.policy.arch_threshold = -1;
    let invalid_policy_assessment = assess_lambda(&view, &invalid_policy_request);
    assert_eq!(
        assert_at(invalid_policy_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidPolicy,
        )
    );
    assert!(current_recommendations(&view, &invalid_policy_assessment).is_empty());

    let recovered = assess_lambda(&view, &valid_request);
    let recommendation = current_recommendations(&view, &recovered);
    assert_eq!(recommendation.len(), 1);
    let recovered_recommendation = assert_at(&recommendation, 0)?;
    assert_eq!(
        recovered_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    require!(
        savings_input(
            &view,
            &recovered,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_alias_policy_classification_requires_verified_finding_data()
-> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(32, 72)?;
    let view = view_for(&finding, &resource)?;
    let policy = LambdaPolicy {
        alias_threshold: 46,
        ..LambdaPolicy::default_policy()
    };

    let near_request = alias_request_with_policy(&finding, &resource, policy);
    let near_assessment = assess_lambda(&view, &near_request);
    assert_eq!(
        assert_at(near_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let near_recommendations = current_recommendations(&view, &near_assessment);
    require_eq!(near_recommendations.len(), 1);
    let near_recommendation = assert_at(&near_recommendations, 0)?;
    require_eq!(
        near_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );
    require!(
        savings_input(
            &view,
            &near_assessment,
            near_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let valid_assessment = assess_lambda(&view, &alias_request(&finding, &resource));
    assert_eq!(
        assert_at(valid_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let valid_recommendations = current_recommendations(&view, &valid_assessment);
    require_eq!(valid_recommendations.len(), 1);
    let valid_recommendation = assert_at(&valid_recommendations, 0)?;
    require_eq!(valid_recommendation.check_id().as_bytes(), ALIAS_RULE);
    require_eq!(valid_recommendation.subject_id(), "lambda-function-123");
    require_eq!(
        valid_recommendation.evidence_reference(),
        EvidenceReference::from_bytes([32; 32])
    );
    require_eq!(valid_recommendation.evidence_period(), 72);
    require_eq!(
        valid_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );
    require!(
        savings_input(
            &view,
            &valid_assessment,
            valid_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let mut missing_age_request = near_request.clone();
    set_alias_evidence(
        assert_at_mut(&mut missing_age_request.inputs, 0)?,
        AliasState::ExpiredTest,
        None,
    );
    let missing_age_assessment = assess_lambda(&view, &missing_age_request);
    assert_eq!(
        assert_at(missing_age_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let missing_age_recommendations = current_recommendations(&view, &missing_age_assessment);
    require_eq!(missing_age_recommendations.len(), 1);
    let missing_age_recommendation = assert_at(&missing_age_recommendations, 0)?;
    require_eq!(
        missing_age_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );
    require_eq!(missing_age_recommendation.finding.resource(), &resource);
    require!(
        savings_input(
            &view,
            &missing_age_assessment,
            missing_age_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    let mut recovered_request = near_request.clone();
    set_alias_evidence(
        assert_at_mut(&mut recovered_request.inputs, 0)?,
        AliasState::ExpiredTest,
        None,
    );
    let recovered_assessment = assess_lambda(&view, &recovered_request);
    assert_eq!(
        assert_at(recovered_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let recovered_recommendations = current_recommendations(&view, &recovered_assessment);
    require_eq!(recovered_recommendations.len(), 1);
    let recovered_recommendation = assert_at(&recovered_recommendations, 0)?;
    require_eq!(
        recovered_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );
    require!(
        savings_input(
            &view,
            &recovered_assessment,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let mut eligible_request = near_request;
    set_alias_evidence(
        assert_at_mut(&mut eligible_request.inputs, 0)?,
        AliasState::ExpiredTest,
        Some(46),
    );
    let eligible_assessment = assess_lambda(&view, &eligible_request);
    assert_eq!(
        assert_at(eligible_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    let eligible = current_recommendations(&view, &eligible_assessment);
    require_eq!(eligible.len(), 1);
    require_eq!(
        assert_at(&eligible, 0)?.outcome,
        SavingsOutcome::BelowThreshold
    );
    set_alias_evidence(
        assert_at_mut(&mut eligible_request.inputs, 0)?,
        AliasState::ExpiredTest,
        None,
    );
    let recovered_assessment = assess_lambda(&view, &eligible_request);
    require_eq!(
        assert_at(recovered_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let recovered = current_recommendations(&view, &recovered_assessment);
    require_eq!(recovered.len(), 1);
    let recovered_recommendation = assert_at(&recovered, 0)?;
    require_eq!(
        recovered_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );
    require!(
        savings_input(
            &view,
            &recovered_assessment,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_alias_threshold_edges_require_matching_observation() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(33, 73)?;
    let view = view_for(&finding, &resource)?;
    let policy = LambdaPolicy {
        alias_threshold: 45,
        retention_days: 30,
        ..LambdaPolicy::default_policy()
    };

    for age in [45_i128, 44, 46] {
        let mut request = alias_request_with_policy(&finding, &resource, policy);
        let input = request
            .inputs
            .first_mut()
            .ok_or_else(|| std::io::Error::other("alias request is missing its input"))?;
        input.evidence.alias_state = AliasState::ExpiredTest;
        input.evidence.alias_age_days = Some(age);
        let forged = assess_lambda(&view, &request);
        require_eq!(
            assert_at(forged.items(), 0)?.classification,
            inventory_assessment::waste::wlambda05::Classification::NotAssessed(
                NotAssessedReason::InvalidBinding,
            )
        );
        let forged_recommendations = current_recommendations(&view, &forged);
        require_eq!(forged_recommendations.len(), 1);
        require_eq!(
            assert_at(&forged_recommendations, 0)?.outcome,
            SavingsOutcome::NotPriced {
                reason: NotAssessedReason::InvalidBinding,
            }
        );
        set_alias_evidence(
            assert_at_mut(&mut request.inputs, 0)?,
            AliasState::ExpiredTest,
            Some(age),
        );
        let assessment = assess_lambda(&view, &request);
        let result = assert_at(assessment.items(), 0)?;
        require_eq!(assessment.items().len(), 1);
        require_eq!(result.check, CheckId::ExpiredTestAlias);
        require_eq!(result.evidence.alias_age_days, Some(age));
        let expected = if age < policy.alias_threshold || age < policy.retention_days {
            inventory_assessment::waste::wlambda05::Classification::NotEligible
        } else {
            inventory_assessment::waste::wlambda05::Classification::BelowThreshold {
                monthly_cost: 0,
            }
        };
        require_eq!(result.classification, expected);
        let recommendations = current_recommendations(&view, &assessment);
        if age < policy.alias_threshold || age < policy.retention_days {
            require!(recommendations.is_empty());
        } else {
            require_eq!(recommendations.len(), 1);
            require_eq!(
                assert_at(&recommendations, 0)?.outcome,
                SavingsOutcome::BelowThreshold
            );
        }
    }
    Ok(())
}

#[test]
fn consumer_alias_retention_edges_require_matching_observation() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(37, 77)?;
    let view = view_for(&finding, &resource)?;
    let policy = LambdaPolicy {
        alias_threshold: 1,
        retention_days: 30,
        ..LambdaPolicy::default_policy()
    };
    let mut request = alias_request_with_policy(&finding, &resource, policy);
    set_unbound_alias_evidence(
        assert_at_mut(&mut request.inputs, 0)?,
        AliasState::ExpiredTest,
        Some(30),
    );
    let forged = assess_lambda(&view, &request);
    assert_eq!(
        assert_at(forged.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    require_eq!(current_recommendations(&view, &forged).len(), 1);
    require_eq!(
        assert_at(&current_recommendations(&view, &forged), 0)?.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidBinding,
        }
    );
    set_alias_evidence(
        assert_at_mut(&mut request.inputs, 0)?,
        AliasState::ExpiredTest,
        Some(29),
    );

    let protected = assess_lambda(&view, &request);
    require_eq!(protected.items().len(), 1);
    let protected_result = assert_at(protected.items(), 0)?;
    require_eq!(protected_result.check, CheckId::ExpiredTestAlias);
    require_eq!(protected_result.evidence.alias_age_days, Some(29));
    require_eq!(
        protected_result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotEligible
    );
    require!(current_recommendations(&view, &protected).is_empty());

    set_alias_evidence(
        assert_at_mut(&mut request.inputs, 0)?,
        AliasState::ExpiredTest,
        Some(30),
    );
    let recovered = assess_lambda(&view, &request);
    require_eq!(recovered.items().len(), 1);
    let recovered_result = assert_at(recovered.items(), 0)?;
    require_eq!(recovered_result.check, CheckId::ExpiredTestAlias);
    require_eq!(recovered_result.evidence.alias_age_days, Some(30));
    require_eq!(
        recovered_result.classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );
    let recommendations = current_recommendations(&view, &recovered);
    require_eq!(recommendations.len(), 1);
    require_eq!(
        assert_at(&recommendations, 0)?.outcome,
        SavingsOutcome::BelowThreshold
    );
    Ok(())
}

#[test]
fn consumer_arch_negative_policy_is_unpriced_for_its_own_id() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(34, 74)?;
    let view = view_for(&finding, &resource)?;
    let mut request = request(&finding, &resource);
    request.policy.arch_threshold = -1;

    let assessment = assess_lambda(&view, &request);
    require_eq!(assessment.items().len(), 1);
    let result = assessment
        .items()
        .first()
        .ok_or_else(|| std::io::Error::other("architecture assessment is missing its result"))?;
    require_eq!(result.check, CheckId::ArchPriceDelta);
    require_eq!(
        result.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidPolicy,
        )
    );
    let recommendations = current_recommendations(&view, &assessment);
    require_eq!(recommendations.len(), 1);
    let recommendation = recommendations
        .first()
        .ok_or_else(|| std::io::Error::other("architecture recommendation is missing"))?;
    require_eq!(recommendation.check_id().as_bytes(), RULE);
    require_eq!(recommendation.rule_id(), RULE);
    require_eq!(
        recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidPolicy,
        }
    );
    require_eq!(priced_amount_text(recommendation), None);
    if savings_input(
        &view,
        &assessment,
        recommendation,
        None,
        "USD",
        BillingPeriod::Monthly,
    )?
    .is_some()
    {
        return Err(std::io::Error::other("invalid policy published savings").into());
    }
    Ok(())
}

proptest! {
        #![proptest_config(ProptestConfig {
            cases: 24,
            rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_05_4762),
            ..ProptestConfig::default()
        })]

        #[test]
    fn generated_public_lambda_ids_preserve_unpriced_and_hygiene_outcomes(
            (
                reference,
                duration,
                requests,
                share,
                alias_age,
                arch_threshold,
                alias_threshold,
                retention_days,
            ) in (
                1_u8..=250,
                1_i128..=1_000,
                0_i128..=100_000,
                0_i128..=10_000,
                0_i128..=100,
                0_i128..=100,
                0_i128..=100,
                0_i128..=100,
            ),
        ) {
            let resource = resource_key().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let arch_period = 100_u64
                .checked_add(u64::from(reference))
                .ok_or_else(|| TestCaseError::fail("architecture period overflow"))?;
            let alias_period = 200_u64
                .checked_add(u64::from(reference))
                .ok_or_else(|| TestCaseError::fail("alias period overflow"))?;
            let arch_finding = finding(reference, arch_period)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let alias_finding = alias_finding(reference, alias_period)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let view = view_for_findings(&[&arch_finding, &alias_finding], &resource)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let policy = LambdaPolicy {
                arch_threshold,
                alias_threshold,
                retention_days,
            };

            let mut arch_request = request(&arch_finding, &resource);
            arch_request.policy = policy;
            let Some(arch_input) = arch_request.inputs.first_mut() else {
                return Err(TestCaseError::fail("architecture request input is missing"));
            };
            arch_input.evidence.duration_gb_seconds = Some(duration);
            arch_input.evidence.requests = Some(requests);
            arch_input.evidence.arch_share_scaled = Some(share);
            let arch_assessment = assess_lambda(&view, &arch_request);
            prop_assert_eq!(arch_assessment.items().len(), 1);
            let Some(arch_result) = arch_assessment.items().first() else {
                return Err(TestCaseError::fail("architecture assessment result is missing"));
            };
            prop_assert_eq!(
                arch_result.check,
                CheckId::ArchPriceDelta,
            );
            prop_assert_eq!(
                arch_result.evidence.duration_gb_seconds,
                Some(duration),
            );
            prop_assert_eq!(
                arch_result.evidence.requests,
                Some(requests),
            );
            prop_assert_eq!(
                arch_result.evidence.arch_share_scaled,
                Some(share),
            );
            prop_assert_eq!(
                arch_result.classification,
                inventory_assessment::waste::wlambda05::Classification::NotAssessed(
                    NotAssessedReason::MissingRate,
                ),
            );
            let arch_recommendations = current_recommendations(&view, &arch_assessment);
            prop_assert_eq!(arch_recommendations.len(), 1);
            let Some(arch_recommendation) = arch_recommendations.first() else {
                return Err(TestCaseError::fail("architecture recommendation is missing"));
            };
            prop_assert_eq!(arch_recommendation.check_id().as_bytes(), RULE);
            prop_assert_eq!(arch_recommendation.rule_id(), RULE);
            prop_assert_eq!(
                arch_recommendation.evidence_period(),
                arch_finding.period(),
            );
            prop_assert_eq!(
                arch_recommendation.evidence_reference(),
                arch_finding.selected_provenance().evidence_reference(),
            );
            prop_assert_eq!(
                arch_recommendation.outcome,
                SavingsOutcome::NotPriced {
                    reason: NotAssessedReason::MissingRate,
                },
            );
            prop_assert_eq!(priced_amount_text(arch_recommendation), None);
            prop_require!(
                savings_input(
                    &view,
                    &arch_assessment,
                    arch_recommendation,
                    None,
                    "USD",
                    BillingPeriod::Monthly,
                )
                .map_err(|error| TestCaseError::fail(error.to_string()))?
                .is_none()
            );

            let mut alias_request = alias_request_with_policy(&alias_finding, &resource, policy);
            let Some(alias_input) = alias_request.inputs.first_mut() else {
                return Err(TestCaseError::fail("alias request input is missing"));
            };
            set_alias_evidence(alias_input, AliasState::ExpiredTest, Some(alias_age));
            let alias_assessment = assess_lambda(&view, &alias_request);
            prop_assert_eq!(alias_assessment.items().len(), 1);
            let Some(alias_result) = alias_assessment.items().first() else {
                return Err(TestCaseError::fail("alias assessment result is missing"));
            };
            prop_assert_eq!(
                alias_result.check,
                CheckId::ExpiredTestAlias,
            );
            prop_assert_eq!(
                alias_result.evidence.alias_age_days,
                Some(alias_age),
            );
            let expected_alias_classification = if alias_age < alias_threshold || alias_age < retention_days {
                inventory_assessment::waste::wlambda05::Classification::NotEligible
            } else {
                inventory_assessment::waste::wlambda05::Classification::BelowThreshold {
                    monthly_cost: 0,
                }
            };
            prop_assert_eq!(alias_result.classification, expected_alias_classification);
            let alias_recommendations = current_recommendations(&view, &alias_assessment);
            let expected_recommendation_count = if matches!(
                expected_alias_classification,
                inventory_assessment::waste::wlambda05::Classification::NotEligible
            ) {
                0
            } else {
                1
            };
            prop_assert_eq!(alias_recommendations.len(), expected_recommendation_count);
            if expected_recommendation_count == 0 {
                prop_assert!(alias_recommendations.is_empty());
            } else {
                let Some(alias_recommendation) = alias_recommendations.first() else {
                    return Err(TestCaseError::fail("alias recommendation is missing"));
                };
                prop_assert_eq!(alias_recommendation.check_id().as_bytes(), ALIAS_RULE);
                prop_assert_eq!(alias_recommendation.subject_id(), "lambda-function-123");
                prop_assert_eq!(alias_recommendation.rule_id(), ALIAS_RULE);
                prop_assert_eq!(alias_recommendation.evidence_period(), alias_finding.period());
                prop_assert_eq!(
                    alias_recommendation.evidence_reference(),
                    alias_finding.selected_provenance().evidence_reference(),
                );
                prop_assert_eq!(alias_recommendation.outcome, SavingsOutcome::BelowThreshold);
                prop_assert_eq!(priced_amount_text(alias_recommendation), None);
                prop_require!(
                    savings_input(
                        &view,
                        &alias_assessment,
                        alias_recommendation,
                        None,
                        "USD",
                        BillingPeriod::Monthly,
                    )
                    .map_err(|error| TestCaseError::fail(error.to_string()))?
                    .is_none()
                );
            }
        }
}

#[test]
fn consumer_alias_binding_is_verified_before_guidance() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let initial = alias_finding(30, 70)?;
    let initial_view = view_for(&initial, &resource)?;
    let initial_assessment = assess_lambda(&initial_view, &alias_request(&initial, &resource));
    assert_eq!(
        assert_at(initial_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let initial_recommendations = current_recommendations(&initial_view, &initial_assessment);
    assert_eq!(initial_recommendations.len(), 1);
    assert_eq!(
        assert_at(&initial_recommendations, 0)?.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );

    let mut mismatched_request =
        alias_request_with_policy(&initial, &resource, LambdaPolicy::default_policy());
    set_unbound_alias_evidence(
        assert_at_mut(&mut mismatched_request.inputs, 0)?,
        AliasState::ExpiredTest,
        Some(46),
    );
    let mismatched_assessment = assess_lambda(&initial_view, &mismatched_request);
    assert_eq!(
        assert_at(mismatched_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    let mismatched_recommendations = current_recommendations(&initial_view, &mismatched_assessment);
    assert_eq!(mismatched_recommendations.len(), 1);
    assert_eq!(
        assert_at(&mismatched_recommendations, 0)?.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::InvalidBinding
        }
    );

    let mut active_request = alias_request_with_policy(
        &initial,
        &resource,
        LambdaPolicy {
            alias_threshold: 45,
            ..LambdaPolicy::default_policy()
        },
    );
    set_unbound_alias_evidence(
        assert_at_mut(&mut active_request.inputs, 0)?,
        AliasState::Active,
        Some(44),
    );
    let active_assessment = assess_lambda(&initial_view, &active_request);
    assert_eq!(
        assert_at(active_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotEligible
    );
    assert!(current_recommendations(&initial_view, &active_assessment).is_empty());

    let replaced = alias_finding(31, 71)?;
    let replaced_view = view_for(&replaced, &resource)?;
    require!(recommendations(&replaced_view, &initial_assessment).is_empty());
    require!(current_recommendations(&replaced_view, &initial_assessment).is_empty());

    let mut recovered_request =
        alias_request_with_policy(&replaced, &resource, LambdaPolicy::default_policy());
    set_alias_evidence(
        assert_at_mut(&mut recovered_request.inputs, 0)?,
        AliasState::ExpiredTest,
        None,
    );
    let recovered_assessment = assess_lambda(&replaced_view, &recovered_request);
    assert_eq!(
        assert_at(recovered_assessment.items(), 0)?.classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let recovered_recommendations = current_recommendations(&replaced_view, &recovered_assessment);
    assert_eq!(recovered_recommendations.len(), 1);
    assert_eq!(
        assert_at(&recovered_recommendations, 0)?.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge
        }
    );
    Ok(())
}

#[test]
fn consumer_unknown_dependency_scope_rejects_then_recovers() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let valid = finding(40, 80)?;
    let valid_view = view_for(&valid, &resource)?;
    let assessment = assess_lambda(&valid_view, &request(&valid, &resource));
    let valid_projected = current_recommendations(&valid_view, &assessment);
    assert_eq!(valid_projected.len(), 1);
    let valid_recommendation = assert_at(&valid_projected, 0)?;
    assert_eq!(
        valid_recommendation.outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );

    let unknown = finding_with_context(
        RULE,
        SOURCE,
        40,
        80,
        EvidenceContext::unknown_scope(Eligibility::Eligible),
    )?;
    let unknown_view = view_for(&unknown, &resource)?;
    require!(current_recommendations(&unknown_view, &assessment).is_empty());

    let recovered = current_recommendations(&valid_view, &assessment);
    assert_eq!(recovered.len(), 1);
    let recovered_recommendation = assert_at(&recovered, 0)?;
    require!(
        savings_input(
            &valid_view,
            &assessment,
            recovered_recommendation,
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_scope_conflicts_reject_in_both_orders_for_both_ids() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    for check in [CheckId::ArchPriceDelta, CheckId::ExpiredTestAlias] {
        let (rule, source, evidence) = match check {
            CheckId::ArchPriceDelta => (RULE, SOURCE, arch_evidence()),
            CheckId::ExpiredTestAlias => (
                ALIAS_RULE,
                ALIAS_SOURCE,
                alias_evidence(AliasState::ExpiredTest, Some(45)),
            ),
        };
        for known_first in [true, false] {
            let (known_period, unknown_period) = if known_first { (80, 81) } else { (81, 80) };
            let known = finding_with_context(
                rule,
                source,
                50,
                known_period,
                EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
            )?;
            let unknown = finding_with_context(
                rule,
                source,
                51,
                unknown_period,
                EvidenceContext::unknown_scope(Eligibility::Eligible),
            )?;
            let findings: [&Finding; 2] = if known_first {
                [&known, &unknown]
            } else {
                [&unknown, &known]
            };
            let view = view_for_findings(&findings, &resource)?;
            let assessment = assess_lambda(&view, &request_for(&known, &resource, check, evidence));
            let projected = current_recommendations(&view, &assessment);

            for recommendation in &projected {
                let amount = priced_amount_text(recommendation);
                require!(
                    savings_input(
                        &view,
                        &assessment,
                        recommendation,
                        amount.as_deref(),
                        "USD",
                        BillingPeriod::Monthly,
                    )?
                    .is_none()
                );
            }
            require!(
                projected.is_empty(),
                "scope conflict published for {check:?} with known_first={known_first}"
            );
        }
    }
    Ok(())
}
