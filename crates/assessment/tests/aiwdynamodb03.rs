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

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{BillingPeriod, SavingsInputError};
use inventory_assessment::waste::wdynamodb03::{
    BillingMode, CheckId, Disposition, DynamoDbAssessment, DynamoDbBinding, DynamoDbEvidence,
    DynamoDbInput, DynamoDbRates, DynamoDbRequest, EconomicEffect, EconomicUnit, FindingClass,
    NoEconomicClaimReason, QuoteSource, SavingsOutcome, SavingsRecommendation, assess_dynamodb,
    priced_amount_text, recommendations, savings_input,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn evidence() -> DynamoDbEvidence {
    DynamoDbEvidence {
        deployed_table: true,
        billing_mode: BillingMode::Provisioned,
        scaling_policy_observed: true,
        demand_observed: true,
        trace_observed: true,
        min_capacity_observed: true,
        interval_hours: 720,
        min_rcu: 100,
        p95_rcu: 25,
        service_floor_rcu: 20,
        provisioned_request_units: 1_000,
        on_demand_request_units: 1_000,
        provisioned_quote_usd_micros: Some(12_000_000),
        on_demand_quote_usd_micros: Some(10_000_000),
        quote_source: QuoteSource::SyntheticFixture,
    }
}

#[test]
fn public_contract_vectors_are_observable() {
    let minimum = inventory_assessment::waste::wdynamodb03::evaluate(
        CheckId::AutoscalingMinimumPremium,
        evidence(),
        DynamoDbRates::unresolved(),
    );
    assert_eq!(
        minimum.disposition,
        Disposition::Finding(FindingClass::Waste)
    );
    assert_eq!(
        minimum.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
    );

    let billing = inventory_assessment::waste::wdynamodb03::evaluate(
        CheckId::ProvisionedVsOnDemand,
        evidence(),
        DynamoDbRates::unresolved(),
    );
    assert_eq!(
        billing.economic_effect,
        EconomicEffect::AvoidableSavings {
            quantity: 1_000,
            unit: EconomicUnit::RequestUnits,
            usd_micros: 2_000_000,
            period_days: 30,
            source: QuoteSource::SyntheticFixture,
        }
    );
}

const TABLE: &str = "shared-table";
const SOURCE: &str = "dynamodb://integration";
const PERIOD: u64 = 19;
const OBSERVED_AT_MS: u64 = 1_700_000_000_000;

fn table_key(account: &str) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::DynamoDB::Table")?,
        id: ResourceId::parse(TABLE)?,
    })
}

fn table_finding(check: CheckId, key: &ResourceKey) -> Result<Finding, Box<dyn Error>> {
    let scope = format!("aws/{}", key.account.as_str());
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: OBSERVED_AT_MS,
        confidence_permille: 1000,
        amount_basis: AmountBasis::Gross { usd_micros: 1 },
    })?;
    Ok(Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: TABLE.as_bytes(),
            evidence_source: SOURCE.as_bytes(),
            evidence_reference: EvidenceReference::from_bytes([41; 32]),
            period: PERIOD,
            envelope,
        },
    )?)
}

fn table_input(check: CheckId, key: &ResourceKey, finding: &Finding) -> DynamoDbInput {
    DynamoDbInput {
        binding: DynamoDbBinding {
            resource: key.clone(),
            source: SOURCE.to_owned(),
            stable_id: finding.stable_id(),
            evidence_reference: EvidenceReference::from_bytes([41; 32]),
            period: PERIOD,
        },
        check,
        evidence: evidence(),
    }
}

fn waste_view<'data>(
    findings: &[&'data Finding],
    keys: &[&'data ResourceKey],
) -> Result<AssessmentView<'data>, Box<dyn Error>> {
    let coverage = keys
        .iter()
        .map(|key| {
            ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, SOURCE.as_bytes())
        })
        .collect::<Vec<_>>();
    let source_links = keys
        .iter()
        .map(|key| (*key, SOURCE.as_bytes()))
        .collect::<Vec<_>>();
    let bindings = findings
        .iter()
        .zip(keys.iter())
        .map(|(finding, key)| FindingResourceBinding::new(finding, key))
        .collect::<Vec<_>>();
    let eligible = u32::try_from(keys.len())?;
    let section = SectionInput {
        id: "dynamodb-waste",
        status: SectionStatus::Complete,
        findings,
        eligible_resources: ResourceDenominator::Known {
            eligible,
            observed: eligible,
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
    };
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(section, &bindings)?;
    Ok(builder.finish())
}

fn priced_assessment(
    view: &AssessmentView<'_>,
    check: CheckId,
    key: &ResourceKey,
    finding: &Finding,
) -> DynamoDbAssessment {
    let input = table_input(check, key, finding);
    assess_dynamodb(
        view,
        &DynamoDbRequest {
            inputs: vec![input],
            rates: DynamoDbRates::unresolved(),
        },
    )
}

fn assert_priced_savings_input(
    view: &AssessmentView<'_>,
    assessment: &DynamoDbAssessment,
    recommendation: &SavingsRecommendation<'_>,
) -> Result<String, Box<dyn Error>> {
    let amount = priced_amount_text(recommendation).ok_or("expected priced amount")?;
    let input = savings_input(
        view,
        assessment,
        recommendation,
        Some(&amount),
        "USD",
        BillingPeriod::Monthly,
    )?
    .ok_or("expected USD monthly savings input")?;
    assert_eq!(
        input.amount().map(|value| value.as_str()),
        Some(amount.as_str())
    );
    assert_eq!(input.currency().as_str(), "USD");
    assert_eq!(input.billing_period(), BillingPeriod::Monthly);
    Ok(amount)
}

fn assert_invalid_currency_precedes_period(
    view: &AssessmentView<'_>,
    assessment: &DynamoDbAssessment,
    recommendation: &SavingsRecommendation<'_>,
    amount: &str,
) {
    assert!(matches!(
        savings_input(
            view,
            assessment,
            recommendation,
            Some(amount),
            "EUR",
            BillingPeriod::Monthly
        ),
        Err(SavingsInputError::InvalidCurrency)
    ));
    assert!(matches!(
        savings_input(
            view,
            assessment,
            recommendation,
            Some(amount),
            "EUR",
            BillingPeriod::Annual
        ),
        Err(SavingsInputError::InvalidCurrency)
    ));
    assert!(matches!(
        savings_input(
            view,
            assessment,
            recommendation,
            Some("3.00"),
            "EUR",
            BillingPeriod::Annual
        ),
        Err(SavingsInputError::InvalidAmount)
    ));
}

fn assert_unsupported_periods(
    view: &AssessmentView<'_>,
    assessment: &DynamoDbAssessment,
    recommendation: &SavingsRecommendation<'_>,
    amount: &str,
) {
    for period in [
        BillingPeriod::Hourly,
        BillingPeriod::Daily,
        BillingPeriod::Weekly,
        BillingPeriod::Quarterly,
        BillingPeriod::Annual,
    ] {
        assert!(matches!(
            savings_input(
                view,
                assessment,
                recommendation,
                Some(amount),
                "USD",
                period
            ),
            Err(SavingsInputError::InvalidAmount)
        ));
    }
}

#[test]
fn priced_savings_input_uses_real_public_recommendation_path() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ProvisionedVsOnDemand;
    let key = table_key("123456789012")?;
    let finding = table_finding(check, &key)?;
    let view = waste_view(&[&finding], &[&key])?;
    let assessment = priced_assessment(&view, check, &key, &finding);
    let recommendations = recommendations(&view, &assessment);
    let [recommendation] = recommendations.as_slice() else {
        return Err("expected one priced recommendation".into());
    };
    let amount = assert_priced_savings_input(&view, &assessment, recommendation)?;
    assert_invalid_currency_precedes_period(&view, &assessment, recommendation, &amount);
    assert_unsupported_periods(&view, &assessment, recommendation, &amount);
    Ok(())
}

#[test]
fn unpriced_recommendation_has_no_savings_input() -> Result<(), Box<dyn Error>> {
    let check = CheckId::ProvisionedVsOnDemand;
    let key = table_key("123456789012")?;
    let finding = table_finding(check, &key)?;
    let view = waste_view(&[&finding], &[&key])?;
    let mut input = table_input(check, &key, &finding);
    input.evidence.provisioned_quote_usd_micros = None;
    let assessment = assess_dynamodb(
        &view,
        &DynamoDbRequest {
            inputs: vec![input],
            rates: DynamoDbRates::unresolved(),
        },
    );
    let recommendations = recommendations(&view, &assessment);
    let [recommendation] = recommendations.as_slice() else {
        return Err("expected one unpriced recommendation".into());
    };
    assert!(matches!(
        recommendation.outcome,
        SavingsOutcome::NotPriced(_)
    ));
    assert!(
        savings_input(
            &view,
            &assessment,
            recommendation,
            None,
            "EUR",
            BillingPeriod::Annual,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn same_local_table_name_in_distinct_accounts_keeps_full_resource_bindings()
-> Result<(), Box<dyn Error>> {
    let check = CheckId::ProvisionedVsOnDemand;
    let first_key = table_key("123456789012")?;
    let second_key = table_key("210987654321")?;
    let first_finding = table_finding(check, &first_key)?;
    let second_finding = table_finding(check, &second_key)?;
    assert_ne!(first_finding, second_finding);

    let findings = [&first_finding, &second_finding];
    let coverage = [
        ResourceCoverageEvidence::new(&first_key, Eligibility::Eligible, true, SOURCE.as_bytes()),
        ResourceCoverageEvidence::new(&second_key, Eligibility::Eligible, true, SOURCE.as_bytes()),
    ];
    let source_links = [
        (&first_key, SOURCE.as_bytes()),
        (&second_key, SOURCE.as_bytes()),
    ];
    let bindings = [
        FindingResourceBinding::new(&first_finding, &first_key),
        FindingResourceBinding::new(&second_finding, &second_key),
    ];
    let section = SectionInput {
        id: "dynamodb-waste",
        status: SectionStatus::Complete,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 2,
            observed: 2,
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
    };
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(section, &bindings)?;
    let view = builder.finish();

    let first = table_input(check, &first_key, &first_finding);
    let second = table_input(check, &second_key, &second_finding);
    let request = DynamoDbRequest {
        inputs: vec![first.clone(), second.clone(), first, second],
        rates: DynamoDbRates::unresolved(),
    };
    let assessment = assess_dynamodb(&view, &request);
    assert_eq!(assessment.items().len(), 2);
    for key in [&first_key, &second_key] {
        assert!(
            assessment
                .items()
                .iter()
                .any(|item| &item.binding.resource == key)
        );
    }
    let savings = recommendations(&view, &assessment);
    assert_eq!(savings.len(), 2);
    for (key, finding) in [(&first_key, &first_finding), (&second_key, &second_finding)] {
        let matching: Vec<_> = savings
            .iter()
            .filter(|recommendation| recommendation.finding.resource() == key)
            .collect();
        let [recommendation] = matching.as_slice() else {
            return Err("expected one recommendation per account binding".into());
        };
        assert!(recommendation.finding.finding() == finding);
        let amount = assert_priced_savings_input(&view, &assessment, recommendation)?;
        assert_invalid_currency_precedes_period(&view, &assessment, recommendation, &amount);
        assert_unsupported_periods(&view, &assessment, recommendation, &amount);
        assert_eq!(
            recommendation.outcome,
            SavingsOutcome::Priced {
                usd_micros: 2_000_000,
                period_days: 30,
            }
        );
    }
    Ok(())
}
