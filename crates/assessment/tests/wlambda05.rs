use std::error::Error;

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
    AliasState, Architecture, CheckId, FunctionEvidence, LambdaPolicy, LambdaRates,
    NotAssessedReason,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const SOURCE: &[u8] = b"lambda://get-function-configuration+cur";
const SUBJECT: &[u8] = b"lambda-function-123";
const RULE: &[u8] = b"wlambda05.arch_price_delta";
const ALIAS_RULE: &[u8] = b"wlambda05.expired_test_alias";
const ALIAS_SOURCE: &[u8] = b"lambda://list-aliases";
const OBSERVED_AT: u64 = 1_735_689_600_000;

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
            },
            check,
            evidence,
        }],
        rates: LambdaRates {
            x86_rate_per_gb_second: Some(3),
            arm_rate_per_gb_second: Some(2),
        },
        policy: LambdaPolicy::default_policy(),
    }
}

fn request(finding: &Finding, resource: &ResourceKey) -> LambdaRequest {
    request_for(finding, resource, CheckId::ArchPriceDelta, arch_evidence())
}

fn alias_request(finding: &Finding, resource: &ResourceKey) -> LambdaRequest {
    alias_request_with_policy(finding, resource, LambdaPolicy::default_policy())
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
        alias_evidence(AliasState::ExpiredTest, Some(45)),
    );
    request.policy = policy;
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
    assert_eq!(initial_recommendations.len(), 1);
    assert_eq!(
        initial_recommendations[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 200,
        }
    );
    assert_eq!(
        priced_amount_text(&initial_recommendations[0]).as_deref(),
        Some("0.000200")
    );
    assert!(
        savings_input(
            &initial_view,
            &initial_assessment,
            &initial_recommendations[0],
            Some("0.000200"),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    assert_eq!(
        priced_amount_text(&initial_recommendations[0]).as_deref(),
        Some("0.000200")
    );
    assert!(matches!(
        savings_input(
            &initial_view,
            &initial_assessment,
            &initial_recommendations[0],
            Some("0.000200"),
            "EUR",
            BillingPeriod::Monthly,
        ),
        Err(inventory_assessment::report::csv::savings::SavingsInputError::InvalidCurrency)
    ));
    let recovered_input = savings_input(
        &initial_view,
        &initial_assessment,
        &initial_recommendations[0],
        Some("0.000200"),
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("valid USD savings input was not recovered")?;
    assert_eq!(
        recovered_input.amount().map(|amount| amount.as_str()),
        Some("0.000200")
    );
    assert_eq!(recovered_input.currency().as_str(), "USD");

    let replaced = finding(2, 18)?;
    let replaced_view = view_for(&replaced, &resource)?;
    // Reusing the successful assessment with a replaced current observation
    // cannot emit a recommendation or reach the savings report projection.
    assert!(recommendations(&replaced_view, &initial_assessment).is_empty());
    assert!(current_recommendations(&replaced_view, &initial_assessment).is_empty());

    let recovered_assessment = assess_lambda(&replaced_view, &request(&replaced, &resource));
    let recovered_recommendations = current_recommendations(&replaced_view, &recovered_assessment);
    assert_eq!(recovered_recommendations.len(), 1);
    assert_eq!(
        recovered_recommendations[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 200,
        }
    );
    assert!(
        savings_input(
            &replaced_view,
            &recovered_assessment,
            &recovered_recommendations[0],
            Some("0.000200"),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    Ok(())
}

#[test]
fn missing_pricing_input_is_explicit_and_never_published() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let evidence = finding(4, 20)?;
    let view = view_for(&evidence, &resource)?;
    let mut unknown_request = request(&evidence, &resource);
    unknown_request.rates.arm_rate_per_gb_second = None;
    let assessment = assess_lambda(&view, &unknown_request);
    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 1);
    assert_eq!(
        projected[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingRate,
        }
    );
    assert_eq!(priced_amount_text(&projected[0]), None);
    assert!(
        savings_input(
            &view,
            &assessment,
            &projected[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    unknown_request.inputs[0].evidence.duration_gb_seconds = None;
    unknown_request.rates.arm_rate_per_gb_second = Some(2);
    let missing_duration = assess_lambda(&view, &unknown_request);
    let missing_duration_projection = current_recommendations(&view, &missing_duration);
    assert_eq!(missing_duration_projection.len(), 1);
    assert_eq!(
        missing_duration_projection[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingDuration,
        }
    );
    assert!(priced_amount_text(&missing_duration_projection[0]).is_none());
    assert!(
        savings_input(
            &view,
            &missing_duration,
            &missing_duration_projection[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_threshold_boundaries_are_table_driven() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    for (reference, duration, expected_outcome, expected_amount) in [
        (10_u8, 99_i128, SavingsOutcome::BelowThreshold, None),
        (
            11,
            100,
            SavingsOutcome::Priced {
                monthly_savings_micros: 100,
            },
            Some("0.000100"),
        ),
        (
            12,
            101,
            SavingsOutcome::Priced {
                monthly_savings_micros: 101,
            },
            Some("0.000101"),
        ),
    ] {
        let evidence = finding(reference, 40 + u64::from(reference))?;
        let view = view_for(&evidence, &resource)?;
        let mut request = request(&evidence, &resource);
        request.inputs[0].evidence.duration_gb_seconds = Some(duration);
        let assessment = assess_lambda(&view, &request);
        let projected = current_recommendations(&view, &assessment);

        assert_eq!(projected.len(), 1);
        assert_eq!(projected[0].check_id().as_bytes(), RULE);
        assert_eq!(projected[0].rule_id(), RULE);
        assert_eq!(projected[0].evidence_period(), evidence.period());
        assert_eq!(
            projected[0].evidence_reference(),
            evidence.selected_provenance().evidence_reference()
        );
        assert_eq!(projected[0].outcome, expected_outcome);
        assert_eq!(
            priced_amount_text(&projected[0]).as_deref(),
            expected_amount
        );
        let published = savings_input(
            &view,
            &assessment,
            &projected[0],
            expected_amount,
            "USD",
            BillingPeriod::Monthly,
        )?;
        assert_eq!(published.is_some(), expected_amount.is_some());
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
    inputs.push(alias_request.inputs[0].clone());
    let duplicates = inputs.clone();
    inputs.extend(duplicates);

    let view = view_for_findings(&[&arch_finding, &alias_finding], &resource)?;
    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs,
            rates: arch_request.rates,
            policy: arch_request.policy,
        },
    );
    assert_eq!(assessment.items().len(), 2);
    assert_eq!(
        assessment.items()[0].classification,
        inventory_assessment::waste::wlambda05::Classification::Priced {
            monthly_savings: 200,
        }
    );
    assert_eq!(assessment.items()[1].check, CheckId::ExpiredTestAlias);
    assert_eq!(assessment.items()[1].binding.resource, resource);
    assert_eq!(
        assessment.items()[1].classification,
        inventory_assessment::waste::wlambda05::Classification::BelowThreshold { monthly_cost: 0 }
    );

    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 2);
    assert_eq!(projected[0].check_id().as_bytes(), RULE);
    assert_eq!(
        projected[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 200,
        }
    );
    assert_eq!(projected[1].check_id().as_bytes(), ALIAS_RULE);
    assert_eq!(
        projected[1].evidence_reference(),
        alias_finding.selected_provenance().evidence_reference()
    );
    assert_eq!(projected[1].evidence_period(), alias_finding.period());
    assert_eq!(projected[1].subject_id(), "lambda-function-123");
    assert_eq!(projected[1].outcome, SavingsOutcome::BelowThreshold);
    assert_eq!(priced_amount_text(&projected[1]), None);
    Ok(())
}

#[test]
fn valid_duplicate_recovers_after_invalid_observation_binding() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = finding(25, 65)?;
    let view = view_for(&finding, &resource)?;
    let valid = request(&finding, &resource).inputs[0].clone();
    let mut invalid = valid.clone();
    invalid.binding.evidence_reference =
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([99; 32]);

    let results = classify_batch(
        &view,
        &[invalid, valid],
        LambdaPolicy::default_policy(),
        LambdaRates::resolved(3, 2),
    );
    assert_eq!(results.len(), 1);
    assert_eq!(
        results[0].classification,
        inventory_assessment::waste::wlambda05::Classification::Priced {
            monthly_savings: 200,
        }
    );
    let assessment = assess_lambda(
        &view,
        &LambdaRequest {
            inputs: vec![invalid, valid],
            rates: LambdaRates::resolved(3, 2),
            policy: LambdaPolicy::default_policy(),
        },
    );
    assert_eq!(assessment.items().len(), 1);
    let projected = current_recommendations(&view, &assessment);
    assert_eq!(projected.len(), 1);
    assert_eq!(projected[0].check_id().as_bytes(), RULE);
    assert_eq!(
        projected[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 200,
        }
    );
    assert!(
        savings_input(
            &view,
            &assessment,
            &projected[0],
            Some("0.000200"),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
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
    assert_eq!(
        initial[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 200,
        }
    );

    let mut invalid_request = valid_request.clone();
    invalid_request.inputs[0].binding.evidence_reference =
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([98; 32]);
    let rejected = assess_lambda(&view, &invalid_request);
    assert_eq!(
        rejected.items()[0].classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::InvalidBinding,
        )
    );
    assert!(current_recommendations(&view, &rejected).is_empty());

    let recovered = assess_lambda(&view, &valid_request);
    let recommendation = current_recommendations(&view, &recovered);
    assert_eq!(recommendation.len(), 1);
    assert_eq!(
        recommendation[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 200,
        }
    );
    assert!(
        savings_input(
            &view,
            &recovered,
            &recommendation[0],
            Some("0.000200"),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
    );
    Ok(())
}

#[test]
fn consumer_alias_policy_threshold_rejects_then_recovers() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let finding = alias_finding(32, 72)?;
    let view = view_for(&finding, &resource)?;
    let policy = LambdaPolicy {
        alias_threshold: 46,
        ..LambdaPolicy::default_policy()
    };

    let near_request = alias_request_with_policy(&finding, &resource, policy);
    let near_assessment = assess_lambda(&view, &near_request);
    assert!(current_recommendations(&view, &near_assessment).is_empty());

    let valid_assessment = assess_lambda(&view, &alias_request(&finding, &resource));
    let valid_recommendations = current_recommendations(&view, &valid_assessment);
    assert_eq!(valid_recommendations.len(), 1);
    assert_eq!(
        valid_recommendations[0].outcome,
        SavingsOutcome::BelowThreshold
    );
    assert!(
        savings_input(
            &view,
            &valid_assessment,
            &valid_recommendations[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let mut missing_age_request = near_request.clone();
    missing_age_request.inputs[0].evidence = alias_evidence(AliasState::ExpiredTest, None);
    let missing_age_assessment = assess_lambda(&view, &missing_age_request);
    assert_eq!(
        missing_age_assessment.items()[0].classification,
        inventory_assessment::waste::wlambda05::Classification::NotAssessed(
            NotAssessedReason::MissingAliasAge,
        )
    );
    let missing_age_recommendations = current_recommendations(&view, &missing_age_assessment);
    assert_eq!(missing_age_recommendations.len(), 1);
    assert_eq!(
        missing_age_recommendations[0].outcome,
        SavingsOutcome::NotPriced {
            reason: NotAssessedReason::MissingAliasAge,
        }
    );
    assert!(
        savings_input(
            &view,
            &missing_age_assessment,
            &missing_age_recommendations[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let mut eligible_request = near_request;
    eligible_request.inputs[0].evidence.alias_age_days = Some(46);
    let eligible_assessment = assess_lambda(&view, &eligible_request);
    let eligible = current_recommendations(&view, &eligible_assessment);
    assert_eq!(eligible.len(), 1);
    assert_eq!(eligible[0].check_id().as_bytes(), ALIAS_RULE);
    assert_eq!(eligible[0].outcome, SavingsOutcome::BelowThreshold);
    assert_eq!(priced_amount_text(&eligible[0]), None);
    assert!(
        savings_input(
            &view,
            &eligible_assessment,
            &eligible[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn consumer_alias_happy_active_and_stale_recovery_are_isolated() -> Result<(), Box<dyn Error>> {
    let resource = resource_key()?;
    let initial = alias_finding(30, 70)?;
    let initial_view = view_for(&initial, &resource)?;
    let initial_assessment = assess_lambda(&initial_view, &alias_request(&initial, &resource));
    let initial_projected = current_recommendations(&initial_view, &initial_assessment);

    assert_eq!(initial_projected.len(), 1);
    assert_eq!(initial_projected[0].check_id().as_bytes(), ALIAS_RULE);
    assert_eq!(initial_projected[0].rule_id(), ALIAS_RULE);
    assert_eq!(initial_projected[0].evidence_period(), initial.period());
    assert_eq!(
        initial_projected[0].evidence_reference(),
        initial.selected_provenance().evidence_reference()
    );
    assert_eq!(initial_projected[0].outcome, SavingsOutcome::BelowThreshold);
    assert_eq!(priced_amount_text(&initial_projected[0]), None);
    assert!(
        savings_input(
            &initial_view,
            &initial_assessment,
            &initial_projected[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
    );

    let mut active_request = alias_request_with_policy(
        &initial,
        &resource,
        LambdaPolicy {
            alias_threshold: 45,
            ..LambdaPolicy::default_policy()
        },
    );
    active_request.inputs[0].evidence = alias_evidence(AliasState::Active, Some(44));
    let active_assessment = assess_lambda(&initial_view, &active_request);
    assert!(current_recommendations(&initial_view, &active_assessment).is_empty());
    assert!(
        savings_input(
            &initial_view,
            &active_assessment,
            &initial_projected[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );

    let replaced = alias_finding(31, 71)?;
    let replaced_view = view_for(&replaced, &resource)?;
    assert!(recommendations(&replaced_view, &initial_assessment).is_empty());
    assert!(current_recommendations(&replaced_view, &initial_assessment).is_empty());

    let recovered_assessment = assess_lambda(&replaced_view, &alias_request(&replaced, &resource));
    let recovered = current_recommendations(&replaced_view, &recovered_assessment);
    assert_eq!(recovered.len(), 1);
    assert_eq!(recovered[0].check_id().as_bytes(), ALIAS_RULE);
    assert_eq!(recovered[0].outcome, SavingsOutcome::BelowThreshold);
    assert_eq!(priced_amount_text(&recovered[0]), None);
    assert!(
        savings_input(
            &replaced_view,
            &recovered_assessment,
            &recovered[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_none()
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
    assert_eq!(
        valid_projected[0].outcome,
        SavingsOutcome::Priced {
            monthly_savings_micros: 200,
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
    assert!(current_recommendations(&unknown_view, &assessment).is_empty());

    let recovered = current_recommendations(&valid_view, &assessment);
    assert_eq!(recovered.len(), 1);
    assert!(
        savings_input(
            &valid_view,
            &assessment,
            &recovered[0],
            Some("0.000200"),
            "USD",
            BillingPeriod::Monthly,
        )?
        .is_some()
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
                assert!(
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
            assert!(
                projected.is_empty(),
                "scope conflict published for {check:?} with known_first={known_first}"
            );
        }
    }
    Ok(())
}
