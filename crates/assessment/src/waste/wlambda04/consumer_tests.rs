use super::{
    CheckId, LambdaAssessment, LambdaBinding, LambdaInput, LambdaPolicy, LambdaRates,
    assess_lambda_bound, assess_lambda_savings_csv, lambda_recommendations, lambda_savings_input,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use crate::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv};
use crate::report::redaction::{RedactionPolicy, share_view};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

fn resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("account"),
        region: Region::parse("us-east-1").expect("region"),
        kind: Kind::parse("AWS::Lambda::Function").expect("kind"),
        id: ResourceId::parse("retry-fn").expect("function"),
    }
}

fn recursive_evidence() -> super::LambdaEvidence {
    super::LambdaEvidence {
        function_class: super::FunctionClass::DeployedFunction,
        retries_observed: false,
        retry_count: 0,
        recursion_observed: true,
        recursive_cycles: 500,
        retry_gb_seconds: None,
        recursive_gb_seconds: Some(12_000),
        lookback_days: Some(30),
        deployed_identity: Some(*resource().digest().as_bytes()),
    }
}

fn evidence() -> super::LambdaEvidence {
    super::LambdaEvidence {
        function_class: super::FunctionClass::DeployedFunction,
        retries_observed: true,
        retry_count: 1_000,
        recursion_observed: false,
        recursive_cycles: 0,
        retry_gb_seconds: Some(10_000),
        recursive_gb_seconds: None,
        lookback_days: Some(30),
        deployed_identity: Some(*resource().digest().as_bytes()),
    }
}

fn finding() -> Finding {
    finding_for(CheckId::HighRetrySpend)
}

fn finding_for(check: CheckId) -> Finding {
    let context = EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")
        .expect("evidence context");
    let envelope = Envelope::new(
        context,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1_000,
        AmountBasis::Gross { usd_micros: 1 },
    )
    .expect("envelope");
    Finding::new(
        check.as_str().as_bytes(),
        b"1",
        b"retry-fn",
        b"lambda:telemetry",
        EvidenceReference::from_bytes([2; 32]),
        30,
        envelope,
    )
    .expect("finding")
}

fn view<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> crate::evidence::view::AssessmentView<'a> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        b"cur://lambda",
    )];
    let links = [(key, b"lambda:telemetry" as &[u8])];
    let finding_resources = [FindingResourceBinding::new(finding, key)];
    let mut builder = ViewBuilder::new();
    builder
        .add_section_with_finding_resources(
            SectionInput {
                id: "lambda-waste",
                status: SectionStatus::Complete,
                findings: &[finding],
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
                source_links: &links,
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            },
            &finding_resources,
        )
        .expect("section");
    builder.finish()
}

fn project_single_priced_csv<'a>(
    view: &'a AssessmentView<'a>,
    assessment: &LambdaAssessment,
    expected_check: CheckId,
    expected_amount: &str,
) -> String {
    assert_eq!(assessment.publication().len(), 1);
    let recommendations = lambda_recommendations(view, assessment);
    assert_eq!(recommendations.len(), 1);
    assert_eq!(recommendations[0].check, expected_check);
    let amount = recommendations[0]
        .monthly_amount_text()
        .expect("priced amount");
    assert_eq!(amount, expected_amount);
    assert!(matches!(
        lambda_savings_input(
            view,
            assessment,
            &recommendations[0],
            Some(&amount),
            "EUR",
            BillingPeriod::Monthly,
        ),
        Err(crate::report::csv::savings::SavingsInputError::InvalidCurrency)
    ));
    let savings = lambda_savings_input(
        view,
        assessment,
        &recommendations[0],
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("savings input")
    .expect("priced row");
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let report = share_view(view, &policy).expect("share-safe view");
    encode_savings_csv(view, &report, &[savings]).expect("CSV")
}

#[test]
fn public_constructor_returns_only_unobserved_bound_evidence() {
    for check in [CheckId::HighRetrySpend, CheckId::RecursiveInvocationCost] {
        let key = resource();
        let finding = finding_for(check);
        let view = view(&finding, &key);
        let finding_view = view.sections()[0].findings()[0];
        let evidence = super::LambdaEvidence::from_finding(check, finding_view)
            .expect("bound no-observation evidence");
        let wrong_check = match check {
            CheckId::HighRetrySpend => CheckId::RecursiveInvocationCost,
            CheckId::RecursiveInvocationCost => CheckId::HighRetrySpend,
        };
        assert!(matches!(
            super::LambdaEvidence::from_finding(wrong_check, finding_view),
            Err(super::LambdaEvidenceBindingError::WrongFindingRule)
        ));
        let assessment = assess_lambda_bound(
            &view,
            &[LambdaInput {
                check,
                resource: key,
                evidence,
                binding: LambdaBinding::from_finding(finding_view),
            }],
            LambdaPolicy::default_policy(),
            LambdaRates::unresolved(),
        );
        assert!(assessment.publication().is_empty());
        assert_eq!(assessment.priced_total_monthly_savings(), 0);
        assert!(matches!(
            assessment.items()[0].classification,
            super::Classification::NotEligible
        ));
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(24004),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_boundary_routes_each_check_to_its_own_quantity(retry_gb_seconds in 0_i128..20_001) {
        const RATE: i128 = 1_000;
        const THRESHOLD: i128 = 10_000_000;
        let recursion_gb_seconds = 20_000_i128
            .checked_sub(retry_gb_seconds)
            .expect("generated retry quantity is bounded by 20,000");

        for (check, expected_quantity) in [
            (CheckId::HighRetrySpend, retry_gb_seconds),
            (CheckId::RecursiveInvocationCost, recursion_gb_seconds),
        ] {
            let key = resource();
            let finding = finding_for(check);
            let view = view(&finding, &key);
            let finding_view = view.sections()[0].findings()[0];
            let input = LambdaInput {
                check,
                resource: key.clone(),
                evidence: super::LambdaEvidence {
                    function_class: super::FunctionClass::DeployedFunction,
                    retries_observed: true,
                    retry_count: 1,
                    recursion_observed: true,
                    recursive_cycles: 1,
                    retry_gb_seconds: Some(retry_gb_seconds),
                    recursive_gb_seconds: Some(recursion_gb_seconds),
                    lookback_days: Some(30),
                    deployed_identity: Some(*finding_view.resource().digest().as_bytes()),
                },
                binding: LambdaBinding::from_finding(finding_view),
            };
            let assessment = assess_lambda_bound(
                &view,
                &[input],
                LambdaPolicy::default_policy(),
                LambdaRates::resolved(RATE),
            );
            let cost = expected_quantity
                .checked_mul(RATE)
                .expect("generated quantity and rate fit i128");
            let expected = if cost > 0 && cost >= THRESHOLD {
                super::Classification::Priced { monthly_savings: cost }
            } else {
                super::Classification::BelowThreshold { monthly_cost: cost }
            };
            prop_assert_eq!(assessment.items().len(), 1);
            let Some(result) = assessment.items().first() else {
                prop_assert!(false, "single input must produce one assessment item");
                continue;
            };
            let result_check = result.input.check;
            let result_classification = result.classification;
            prop_assert_eq!(result_check, check);
            prop_assert_eq!(result_classification, expected);
            let expected_publication_count = if matches!(expected, super::Classification::Priced { .. }) {
                1
            } else {
                0
            };
            let expected_total = if expected_publication_count == 1 { cost } else { 0 };
            prop_assert_eq!(assessment.publication().len(), expected_publication_count);
            prop_assert_eq!(assessment.priced_total_monthly_savings(), expected_total);
        }
    }
}

#[test]
fn lambda_batch_to_csv_publishes_only_the_matching_priced_check_once() {
    for (check, evidence, amount) in [
        (CheckId::HighRetrySpend, evidence(), "10.000000"),
        (
            CheckId::RecursiveInvocationCost,
            recursive_evidence(),
            "12.000000",
        ),
    ] {
        let key = resource();
        let finding = finding_for(check);
        let view = view(&finding, &key);
        let finding_view = view.sections()[0].findings()[0];
        let input = LambdaInput {
            check,
            resource: key,
            evidence,
            binding: LambdaBinding::from_finding(finding_view),
        };
        let expected_evidence = input.evidence;
        let inputs = [input.clone(), input.clone()];
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let redaction = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
        let report = share_view(&view, &redaction).expect("share-safe report");
        let csv = assess_lambda_savings_csv(
            &view,
            &report,
            &inputs,
            LambdaPolicy::default_policy(),
            LambdaRates::resolved(1_000),
        )
        .expect("production savings projection");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n")
        );
        let assessment = assess_lambda_bound(
            &view,
            &inputs,
            LambdaPolicy::default_policy(),
            LambdaRates::resolved(1_000),
        );
        assert_eq!(assessment.publication().len(), 1);
        assert_eq!(assessment.publication()[0].input.check, check);
        assert_eq!(
            assessment.publication()[0].input.evidence,
            expected_evidence
        );
    }
}

#[test]
fn bound_result_reaches_savings_consumer_and_rejected_retry_cannot_reuse_it() {
    let key = resource();
    let finding = finding();
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let valid = LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: key.clone(),
        evidence: evidence(),
        binding: LambdaBinding::from_finding(finding_view),
    };
    let rates = LambdaRates::resolved(1_000);
    let accepted = assess_lambda_bound(
        &view,
        &[valid.clone()],
        LambdaPolicy::default_policy(),
        rates,
    );
    assert_eq!(accepted.publication().len(), 1);
    assert_eq!(accepted.priced_total_monthly_savings(), 10_000_000);
    let recommendations = lambda_recommendations(&view, &accepted);
    assert_eq!(recommendations.len(), 1);
    let amount = recommendations[0]
        .monthly_amount_text()
        .expect("priced amount");
    let savings = lambda_savings_input(
        &view,
        &accepted,
        &recommendations[0],
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("savings input")
    .expect("priced row");
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let report = share_view(&view, &policy).expect("share-safe view");
    let csv = encode_savings_csv(&view, &report, &[savings]).expect("CSV");
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,10.000000,USD,monthly,known\r\n")
    );

    let mut broken = valid.clone();
    broken.binding.period = 29;
    let rejected = assess_lambda_bound(&view, &[broken], LambdaPolicy::default_policy(), rates);
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert!(matches!(
        rejected.items()[0].classification,
        super::Classification::NotAssessed(_)
    ));
    let adverse_recommendations = lambda_recommendations(&view, &rejected);
    assert_eq!(adverse_recommendations.len(), 1);
    assert!(matches!(
        adverse_recommendations[0].outcome,
        super::SavingsOutcome::NotPriced { .. }
    ));
    assert!(
        lambda_savings_input(
            &view,
            &rejected,
            &adverse_recommendations[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("unpriced projection")
        .is_none()
    );

    let mut missing_lookback = valid.clone();
    missing_lookback.evidence.lookback_days = None;
    let missing_period = assess_lambda_bound(
        &view,
        &[missing_lookback],
        LambdaPolicy::default_policy(),
        rates,
    );
    assert!(missing_period.publication().is_empty());
    assert!(matches!(
        missing_period.items()[0].classification,
        super::Classification::NotAssessed(super::NotAssessedReason::MissingLookback)
    ));
    assert_eq!(missing_period.priced_total_monthly_savings(), 0);

    let recovered = assess_lambda_bound(
        &view,
        &[valid.clone()],
        LambdaPolicy::default_policy(),
        rates,
    );
    assert_eq!(recovered.publication().len(), 1);
    assert_eq!(recovered.priced_total_monthly_savings(), 10_000_000);
    let recovery_recommendations = lambda_recommendations(&view, &recovered);
    assert_eq!(recovery_recommendations.len(), 1);
    let recovered_amount = recovery_recommendations[0]
        .monthly_amount_text()
        .expect("recovered amount");
    let recovered_savings = lambda_savings_input(
        &view,
        &recovered,
        &recovery_recommendations[0],
        Some(&recovered_amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("recovered savings projection")
    .expect("recovered priced row");
    let recovery_report = share_view(&view, &policy).expect("recovery report");
    let recovery_csv =
        encode_savings_csv(&view, &recovery_report, &[recovered_savings]).expect("recovery CSV");
    assert_eq!(recovery_csv, csv);
}

#[test]
fn lambda_public_consumer_rejects_adverse_and_recovers_each_signal() {
    for (check, evidence, amount) in [
        (CheckId::HighRetrySpend, evidence(), "10.000000"),
        (
            CheckId::RecursiveInvocationCost,
            recursive_evidence(),
            "12.000000",
        ),
    ] {
        let key = resource();
        let finding = finding_for(check);
        let view = view(&finding, &key);
        let finding_view = view.sections()[0].findings()[0];
        let valid = LambdaInput {
            check,
            resource: key,
            evidence,
            binding: LambdaBinding::from_finding(finding_view),
        };
        let accounts: [AccountId; 0] = [];
        let resources: [ResourceId; 0] = [];
        let contacts: [&str; 0] = [];
        let redaction = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
        let report = share_view(&view, &redaction).expect("share-safe report");
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000);
        let valid_csv = assess_lambda_savings_csv(&view, &report, &[valid.clone()], policy, rates)
            .expect("valid CSV");
        let mut other_check = valid.clone();
        other_check.check = match check {
            CheckId::HighRetrySpend => CheckId::RecursiveInvocationCost,
            CheckId::RecursiveInvocationCost => CheckId::HighRetrySpend,
        };
        let isolated_csv =
            assess_lambda_savings_csv(&view, &report, &[valid.clone(), other_check], policy, rates)
                .expect("check-isolated CSV");
        assert_eq!(isolated_csv, valid_csv);
        assert_eq!(
            valid_csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n")
        );
        assert_eq!(
            assess_lambda_savings_csv(
                &view,
                &report,
                &[valid.clone()],
                policy,
                LambdaRates::unresolved(),
            )
            .expect("unresolved price index rate is not a savings claim"),
            SAVINGS_CSV_HEADER
        );

        let mut adverse = valid.clone();
        match check {
            CheckId::HighRetrySpend => adverse.evidence.retry_gb_seconds = None,
            CheckId::RecursiveInvocationCost => adverse.evidence.recursive_gb_seconds = None,
        }
        let adverse_csv = assess_lambda_savings_csv(&view, &report, &[adverse], policy, rates)
            .expect("adverse CSV with no stale row");
        assert_eq!(adverse_csv, SAVINGS_CSV_HEADER);

        let recovered_csv = assess_lambda_savings_csv(&view, &report, &[valid], policy, rates)
            .expect("recovered CSV");
        assert_eq!(recovered_csv, valid_csv);
        let repeated_csv = assess_lambda_savings_csv(
            &view,
            &report,
            &[valid.clone(), valid.clone()],
            policy,
            rates,
        )
        .expect("duplicate consumer CSV");
        assert_eq!(repeated_csv, valid_csv);
        let mut invalid_binding = valid.clone();
        invalid_binding.binding.period = invalid_binding.binding.period.saturating_add(1);
        let recovered_after_invalid = assess_lambda_savings_csv(
            &view,
            &report,
            &[invalid_binding, valid.clone()],
            policy,
            rates,
        )
        .expect("valid observation recovers after invalid-bound duplicate");
        assert_eq!(recovered_after_invalid, valid_csv);
        let retained_before_invalid = assess_lambda_savings_csv(
            &view,
            &report,
            &[valid.clone(), {
                let mut invalid_binding = valid.clone();
                invalid_binding.binding.period = invalid_binding.binding.period.saturating_add(1);
                invalid_binding
            }],
            policy,
            rates,
        )
        .expect("valid observation is retained before invalid-bound duplicate");
        assert_eq!(retained_before_invalid, valid_csv);
    }
}

#[test]
fn wrong_deployed_identity_is_rejected_then_authentic_duplicate_recovers() {
    for (check, check_evidence, amount) in [
        (CheckId::HighRetrySpend, evidence(), "10.000000"),
        (
            CheckId::RecursiveInvocationCost,
            recursive_evidence(),
            "12.000000",
        ),
    ] {
        let key = resource();
        let other_key = ResourceKey {
            id: ResourceId::parse("other-lambda").expect("other function"),
            ..key.clone()
        };
        let finding = finding_for(check);
        let view = view(&finding, &key);
        let finding_view = view.sections()[0].findings()[0];
        let mut mismatched = LambdaInput {
            check,
            resource: key.clone(),
            evidence: check_evidence,
            binding: LambdaBinding::from_finding(finding_view),
        };
        mismatched.evidence.deployed_identity = Some(*other_key.digest().as_bytes());
        let mut authentic = mismatched.clone();
        authentic.evidence.deployed_identity = Some(*key.digest().as_bytes());
        let policy = LambdaPolicy::default_policy();
        let rates = LambdaRates::resolved(1_000);
        let rejected = assess_lambda_bound(&view, &[mismatched.clone()], policy, rates);
        assert!(rejected.publication().is_empty());
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        assert!(matches!(
            rejected.items()[0].classification,
            super::Classification::NotAssessed(super::NotAssessedReason::InvalidIdentity)
        ));
        let rejected_report_policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let rejected_report =
            share_view(&view, &rejected_report_policy).expect("share-safe report");
        assert_eq!(
            assess_lambda_savings_csv(
                &view,
                &rejected_report,
                &[mismatched.clone()],
                policy,
                rates
            )
            .expect("mismatched identity CSV"),
            SAVINGS_CSV_HEADER
        );

        let recovered = assess_lambda_bound(&view, &[mismatched, authentic.clone()], policy, rates);
        assert_eq!(recovered.items().len(), 1);
        assert_eq!(recovered.items()[0].input.evidence, authentic.evidence);
        assert_eq!(
            recovered.items()[0].classification,
            super::Classification::Priced {
                monthly_savings: if check == CheckId::HighRetrySpend {
                    10_000_000
                } else {
                    12_000_000
                },
            }
        );
        assert_eq!(recovered.publication().len(), 1);
        let report_policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
        let report = share_view(&view, &report_policy).expect("share-safe report");
        let csv = assess_lambda_savings_csv(&view, &report, &[authentic.clone()], policy, rates)
            .expect("authentic CSV");
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,{amount},USD,monthly,known\r\n")
        );
        let recovered_csv =
            assess_lambda_savings_csv(&view, &report, &[mismatched, authentic], policy, rates)
                .expect("recovered duplicate CSV");
        assert_eq!(recovered_csv, csv);
    }
}

#[test]
fn recursion_result_reaches_savings_consumer_and_report() {
    let key = resource();
    let finding = finding_for(CheckId::RecursiveInvocationCost);
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let input = LambdaInput {
        check: CheckId::RecursiveInvocationCost,
        resource: key,
        evidence: recursive_evidence(),
        binding: LambdaBinding::from_finding(finding_view),
    };
    let assessment = assess_lambda_bound(
        &view,
        &[input],
        LambdaPolicy::default_policy(),
        LambdaRates::resolved(1_000),
    );
    assert_eq!(assessment.publication().len(), 1);
    assert_eq!(assessment.priced_total_monthly_savings(), 12_000_000);
    let recommendations = lambda_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 1);
    assert_eq!(recommendations[0].check, CheckId::RecursiveInvocationCost);
    let amount = recommendations[0]
        .monthly_amount_text()
        .expect("recursive amount");
    assert_eq!(amount, "12.000000");
    let savings = lambda_savings_input(
        &view,
        &assessment,
        &recommendations[0],
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )
    .expect("recursive savings input")
    .expect("priced recursive row");
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let report = share_view(&view, &policy).expect("share-safe recursive view");
    let csv = encode_savings_csv(&view, &report, &[savings]).expect("recursive CSV");
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,12.000000,USD,monthly,known\r\n")
    );
}

#[test]
fn recursion_repeated_accepted_case_has_stable_consumer_projection() {
    let key = resource();
    let finding = finding_for(CheckId::RecursiveInvocationCost);
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let input = LambdaInput {
        check: CheckId::RecursiveInvocationCost,
        resource: key,
        evidence: recursive_evidence(),
        binding: LambdaBinding::from_finding(finding_view),
    };
    let policy = LambdaPolicy::default_policy();
    let rates = LambdaRates::resolved(1_000);
    let first = assess_lambda_bound(&view, &[input.clone()], policy, rates);
    let second = assess_lambda_bound(&view, &[input], policy, rates);
    assert_eq!(first, second);
    let first_csv =
        project_single_priced_csv(&view, &first, CheckId::RecursiveInvocationCost, "12.000000");
    let second_csv = project_single_priced_csv(
        &view,
        &second,
        CheckId::RecursiveInvocationCost,
        "12.000000",
    );
    assert_eq!(first_csv, second_csv);
    assert_eq!(
        first_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,12.000000,USD,monthly,known\r\n")
    );
}

#[test]
fn recursion_adverse_after_valid_cannot_reuse_stale_result_then_recovers() {
    let key = resource();
    let finding = finding_for(CheckId::RecursiveInvocationCost);
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let valid = LambdaInput {
        check: CheckId::RecursiveInvocationCost,
        resource: key,
        evidence: recursive_evidence(),
        binding: LambdaBinding::from_finding(finding_view),
    };
    let policy = LambdaPolicy::default_policy();
    let rates = LambdaRates::resolved(1_000);
    let accepted = assess_lambda_bound(&view, &[valid.clone()], policy, rates);
    let accepted_csv = project_single_priced_csv(
        &view,
        &accepted,
        CheckId::RecursiveInvocationCost,
        "12.000000",
    );
    let accepted_recommendation = lambda_recommendations(&view, &accepted)[0].clone();
    let stale_amount = accepted_recommendation
        .monthly_amount_text()
        .expect("stale amount");

    let mut broken = valid.clone();
    broken.evidence.recursive_gb_seconds = None;
    let rejected = assess_lambda_bound(&view, &[broken], policy, rates);
    assert!(rejected.publication().is_empty());
    assert_eq!(rejected.priced_total_monthly_savings(), 0);
    assert!(matches!(
        rejected.items()[0].classification,
        super::Classification::NotAssessed(super::NotAssessedReason::MissingQuantity)
    ));
    let rejected_recommendations = lambda_recommendations(&view, &rejected);
    assert_eq!(rejected_recommendations.len(), 1);
    assert!(matches!(
        rejected_recommendations[0].outcome,
        super::SavingsOutcome::NotPriced {
            reason: super::NotAssessedReason::MissingQuantity
        }
    ));
    assert!(
        lambda_savings_input(
            &view,
            &rejected,
            &rejected_recommendations[0],
            None,
            "USD",
            BillingPeriod::Monthly,
        )
        .expect("unpriced projection")
        .is_none()
    );
    assert!(
        lambda_savings_input(
            &view,
            &rejected,
            &accepted_recommendation,
            Some(&stale_amount),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );

    let recovered = assess_lambda_bound(&view, &[valid], policy, rates);
    let recovered_csv = project_single_priced_csv(
        &view,
        &recovered,
        CheckId::RecursiveInvocationCost,
        "12.000000",
    );
    assert_eq!(recovered_csv, accepted_csv);
}

#[test]
fn duplicate_evidence_is_one_subject_check_publication() {
    let cases = [
        (CheckId::HighRetrySpend, evidence(), 10_000_000, "10.000000"),
        (
            CheckId::RecursiveInvocationCost,
            recursive_evidence(),
            12_000_000,
            "12.000000",
        ),
    ];
    for (check, check_evidence, expected_micros, expected_amount) in cases {
        let key = resource();
        let finding = finding_for(check);
        let view = view(&finding, &key);
        let finding_view = view.sections()[0].findings()[0];
        let input = LambdaInput {
            check,
            resource: key,
            evidence: check_evidence,
            binding: LambdaBinding::from_finding(finding_view),
        };
        let assessment = assess_lambda_bound(
            &view,
            &[input.clone(), input],
            LambdaPolicy::default_policy(),
            LambdaRates::resolved(1_000),
        );
        assert_eq!(assessment.items().len(), 1);
        assert_eq!(assessment.priced_total_monthly_savings(), expected_micros);
        let csv = project_single_priced_csv(&view, &assessment, check, expected_amount);
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,{expected_amount},USD,monthly,known\r\n")
        );
    }
}

#[test]
fn inactive_retry_signal_does_not_surface_as_a_recommendation() {
    let key = resource();
    let finding = finding();
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let mut inactive = evidence();
    inactive.retries_observed = false;
    let input = LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: key,
        evidence: inactive,
        binding: LambdaBinding::from_finding(finding_view),
    };
    let assessment = assess_lambda_bound(
        &view,
        &[input],
        LambdaPolicy::default_policy(),
        LambdaRates::resolved(1_000),
    );
    assert!(matches!(
        assessment.items()[0].classification,
        super::Classification::NotEligible
    ));
    assert!(assessment.publication().is_empty());
    assert!(lambda_recommendations(&view, &assessment).is_empty());
}

#[test]
fn deployed_function_invalid_period_overrides_retention_not_eligible() {
    let key = resource();
    let finding = finding();
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let mut input = LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: key,
        evidence: evidence(),
        binding: LambdaBinding::from_finding(finding_view),
    };
    input.evidence.lookback_days = Some(7);
    let assessment = assess_lambda_bound(
        &view,
        &[input],
        LambdaPolicy::default_policy(),
        LambdaRates::resolved(1_000),
    );
    assert!(matches!(
        assessment.items()[0].classification,
        super::Classification::NotAssessed(super::NotAssessedReason::InvalidPeriod)
    ));
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    let recommendations = lambda_recommendations(&view, &assessment);
    assert_eq!(recommendations.len(), 1);
    assert!(matches!(
        recommendations[0].outcome,
        super::SavingsOutcome::NotPriced { .. }
    ));
}

#[test]
fn other_function_class_preserves_not_eligible_with_invalid_binding() {
    let key = resource();
    let finding = finding();
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let mut input = LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: key,
        evidence: evidence(),
        binding: LambdaBinding::from_finding(finding_view),
    };
    input.evidence.function_class = super::FunctionClass::Other;
    input.binding.period = 29;
    let assessment = assess_lambda_bound(
        &view,
        &[input],
        LambdaPolicy::default_policy(),
        LambdaRates::resolved(1_000),
    );
    assert!(matches!(
        assessment.items()[0].classification,
        super::Classification::NotEligible
    ));
    assert!(assessment.publication().is_empty());
    assert_eq!(assessment.priced_total_monthly_savings(), 0);
    assert!(lambda_recommendations(&view, &assessment).is_empty());
}

#[test]
fn stale_assessment_cannot_project_when_observation_is_now_unbound() {
    let key = resource();
    let finding = finding();
    let view = view(&finding, &key);
    let finding_view = view.sections()[0].findings()[0];
    let accepted_input = LambdaInput {
        check: CheckId::HighRetrySpend,
        resource: key,
        evidence: evidence(),
        binding: LambdaBinding::from_finding(finding_view),
    };
    let policy = LambdaPolicy::default_policy();
    let rates = LambdaRates::resolved(1_000);
    let accepted = assess_lambda_bound(&view, &[accepted_input.clone()], policy, rates);
    let accepted_recommendation = lambda_recommendations(&view, &accepted)[0].clone();
    let mut changed_evidence = evidence();
    changed_evidence.retry_gb_seconds = None;
    let rejected = assess_lambda_bound(
        &view,
        &[LambdaInput {
            evidence: changed_evidence,
            ..accepted_input
        }],
        policy,
        rates,
    );
    let amount = accepted_recommendation
        .monthly_amount_text()
        .expect("old amount");
    assert!(
        lambda_savings_input(
            &view,
            &rejected,
            &accepted_recommendation,
            Some(&amount),
            "USD",
            BillingPeriod::Monthly,
        )
        .is_err()
    );
}
