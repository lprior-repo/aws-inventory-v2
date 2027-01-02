use super::*;

fn premium_evidence() -> DynamoDbEvidence {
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

fn billing_evidence() -> DynamoDbEvidence {
    premium_evidence()
}

fn no_economic(reason: NoEconomicClaimReason) -> EconomicEffect {
    EconomicEffect::NoEconomicClaim(reason)
}

#[test]
fn exact_check_ids_are_stable() {
    assert_eq!(
        CheckId::AutoscalingMinimumPremium.as_str(),
        "dynamodb.autoscaling_minimum_premium"
    );
    assert_eq!(
        CheckId::ProvisionedVsOnDemand.as_str(),
        "dynamodb.provisioned_vs_on_demand"
    );
}

#[test]
fn minimum_removes_only_capacity_above_scaled_demand_and_floor() {
    let result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        premium_evidence(),
        DynamoDbRates::unresolved(),
    );
    assert_eq!(
        result.disposition,
        Disposition::Finding(FindingClass::Waste)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::MissingPriceQuote)
    );

    let priced = evaluate(
        CheckId::AutoscalingMinimumPremium,
        premium_evidence(),
        DynamoDbRates::resolved(3),
    );
    assert_eq!(
        priced.economic_effect,
        EconomicEffect::AvoidableSavings {
            quantity: 68,
            unit: EconomicUnit::Rcu,
            usd_micros: 68 * 720 * 3,
            period_days: 30,
            source: QuoteSource::Catalog,
        }
    );
}

#[test]
fn minimum_zero_is_no_finding_and_boundary_is_one() {
    let mut no_removable = premium_evidence();
    no_removable.p95_rcu = 80;
    let result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        no_removable,
        DynamoDbRates::resolved(3),
    );
    assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::NoVerifiedOpportunity)
    );

    let mut boundary = premium_evidence();
    boundary.p95_rcu = 79;
    let next_result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        boundary,
        DynamoDbRates::unresolved(),
    );
    assert_eq!(
        next_result.disposition,
        Disposition::Finding(FindingClass::Waste)
    );
    assert_eq!(
        next_result.economic_effect,
        no_economic(NoEconomicClaimReason::MissingPriceQuote)
    );
}

#[test]
fn minimum_incomplete_demand_is_not_assessed() {
    let mut evidence = premium_evidence();
    evidence.demand_observed = false;
    let result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        evidence,
        DynamoDbRates::resolved(3),
    );
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingDemand)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn minimum_incomplete_observation_interval_is_not_assessed() {
    let mut evidence = premium_evidence();
    evidence.interval_hours = 24;
    let result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        evidence,
        DynamoDbRates::resolved(3),
    );
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn minimum_missing_scaling_policy_is_not_assessed() {
    let mut evidence = premium_evidence();
    evidence.scaling_policy_observed = false;
    let result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        evidence,
        DynamoDbRates::resolved(3),
    );
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingScalingPolicy)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn minimum_missing_min_capacity_is_not_assessed() {
    let mut evidence = premium_evidence();
    evidence.min_capacity_observed = false;
    let result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        evidence,
        DynamoDbRates::resolved(3),
    );
    assert_eq!(
        result.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingCapacity)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn minimum_positive_unpriced_capacity_is_finding_without_invented_savings() {
    let result = evaluate(
        CheckId::AutoscalingMinimumPremium,
        premium_evidence(),
        DynamoDbRates::unresolved(),
    );
    assert_eq!(
        result.disposition,
        Disposition::Finding(FindingClass::Waste)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::MissingPriceQuote)
    );
}

#[test]
fn synthetic_identical_trace_projects_two_dollars_over_thirty_days() {
    let result = evaluate(
        CheckId::ProvisionedVsOnDemand,
        billing_evidence(),
        DynamoDbRates::unresolved(),
    );
    assert_eq!(
        result.disposition,
        Disposition::Finding(FindingClass::Waste)
    );
    assert_eq!(
        result.economic_effect,
        EconomicEffect::AvoidableSavings {
            quantity: 1_000,
            unit: EconomicUnit::RequestUnits,
            usd_micros: 2_000_000,
            period_days: 30,
            source: QuoteSource::SyntheticFixture,
        }
    );
}

#[test]
fn equal_quotes_have_no_positive_savings() {
    let mut evidence = billing_evidence();
    evidence.on_demand_quote_usd_micros = Some(12_000_000);
    let result = evaluate(
        CheckId::ProvisionedVsOnDemand,
        evidence,
        DynamoDbRates::unresolved(),
    );
    assert_eq!(
        result.disposition,
        Disposition::NoFinding(NoFindingReason::NoPositiveSavings)
    );
    assert_eq!(
        result.economic_effect,
        no_economic(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn missing_mode_trace_or_quote_is_not_assessed() {
    let mut mode = billing_evidence();
    mode.billing_mode = BillingMode::Unknown;
    assert_eq!(
        evaluate(
            CheckId::ProvisionedVsOnDemand,
            mode,
            DynamoDbRates::unresolved()
        )
        .disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingBillingMode)
    );

    let mut trace = billing_evidence();
    trace.trace_observed = false;
    assert_eq!(
        evaluate(
            CheckId::ProvisionedVsOnDemand,
            trace,
            DynamoDbRates::unresolved()
        )
        .disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingRequestTrace)
    );

    let mut quote = billing_evidence();
    quote.on_demand_quote_usd_micros = None;
    assert_eq!(
        evaluate(
            CheckId::ProvisionedVsOnDemand,
            quote,
            DynamoDbRates::unresolved()
        )
        .disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingQuote)
    );
}

#[test]
fn request_traces_must_be_identical() {
    let mut evidence = billing_evidence();
    evidence.on_demand_request_units = 999;
    assert_eq!(
        evaluate(
            CheckId::ProvisionedVsOnDemand,
            evidence,
            DynamoDbRates::unresolved()
        )
        .disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingComparableTrace)
    );
}

#[test]
fn checks_do_not_leak_irrelevant_evidence() {
    let mut premium = premium_evidence();
    premium.provisioned_request_units = -1;
    premium.provisioned_quote_usd_micros = Some(-1);
    assert_eq!(
        evaluate(
            CheckId::AutoscalingMinimumPremium,
            premium,
            DynamoDbRates::resolved(3)
        )
        .disposition,
        Disposition::Finding(FindingClass::Waste)
    );

    let mut billing = billing_evidence();
    billing.min_rcu = -1;
    billing.p95_rcu = -1;
    billing.service_floor_rcu = -1;
    assert_eq!(
        evaluate(
            CheckId::ProvisionedVsOnDemand,
            billing,
            DynamoDbRates::unresolved()
        )
        .disposition,
        Disposition::Finding(FindingClass::Waste)
    );
}

#[test]
fn invalid_and_overflowing_quantities_are_not_assessed() {
    let mut negative = premium_evidence();
    negative.p95_rcu = -1;
    assert_eq!(
        evaluate(
            CheckId::AutoscalingMinimumPremium,
            negative,
            DynamoDbRates::resolved(3)
        )
        .disposition,
        Disposition::NotAssessed(NotAssessedReason::InvalidEvidence)
    );

    let mut overflow = premium_evidence();
    overflow.p95_rcu = i128::MAX;
    assert_eq!(
        evaluate(
            CheckId::AutoscalingMinimumPremium,
            overflow,
            DynamoDbRates::resolved(3)
        )
        .disposition,
        Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn on_demand_capacity_has_no_provisioned_premium() {
    let mut evidence = premium_evidence();
    evidence.billing_mode = BillingMode::OnDemand;
    assert_eq!(
        evaluate(
            CheckId::AutoscalingMinimumPremium,
            evidence,
            DynamoDbRates::resolved(3)
        )
        .disposition,
        Disposition::NoFinding(NoFindingReason::NotProvisioned)
    );
}

#[test]
fn consumer_rejects_then_recovers_same_subject_without_stale_csv() {
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
        ReasonCode,
    };
    use crate::evidence::view::{
        ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
        SectionStatus, ViewBuilder,
    };
    use crate::report::redaction::{RedactionPolicy, share_view};
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

    for (check, mut adverse) in [
        (CheckId::AutoscalingMinimumPremium, premium_evidence()),
        (CheckId::ProvisionedVsOnDemand, billing_evidence()),
    ] {
        let account = AccountId::parse("123456789012").unwrap();
        let region = Region::parse("us-east-1").unwrap();
        let kind = Kind::parse("AWS::DynamoDB::Table").unwrap();
        let id = ResourceId::parse("table-consumer-recovery").unwrap();
        let resource = ResourceKey {
            account,
            region,
            kind,
            id,
        };
        let evidence_byte = match check {
            CheckId::AutoscalingMinimumPremium => 31,
            CheckId::ProvisionedVsOnDemand => 32,
        };
        let source: &[u8] = b"cur://dynamodb";
        let reference = EvidenceReference::from_bytes([evidence_byte; 32]);
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context: EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012").unwrap(),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: 1000,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        })
        .unwrap();
        let finding = crate::evidence::fact::Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: resource.id.as_str().as_bytes(),
            evidence_source: source,
            evidence_reference: reference,
            period: 30,
            envelope,
        })
        .unwrap();
        let findings = [&finding];
        let finding_refs: Vec<_> = findings.iter().copied().collect();
        let coverage = [ResourceCoverageEvidence::new(
            &resource,
            Eligibility::Eligible,
            true,
            source,
        )];
        let source_links = [(&resource, source)];
        let mut builder = ViewBuilder::new();
        builder
            .add_section(SectionInput {
                id: "dynamodb-consumer-recovery",
                status: SectionStatus::Partial,
                findings: &finding_refs,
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
            })
            .unwrap();
        let view = builder.finish();
        let safe = share_view(
            &view,
            &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
        )
        .unwrap();
        let binding = DynamoDbBinding {
            resource: resource.clone(),
            source: String::from_utf8(source.to_vec()).unwrap(),
            stable_id: finding.stable_id(),
            evidence_reference: reference,
            period: 30,
        };
        let input = DynamoDbInput {
            binding,
            check,
            evidence: adverse,
        };
        let request_for = |next_input| DynamoDbRequest {
            inputs: vec![next_input],
            rates: DynamoDbRates::resolved(1),
        };

        let valid = assess_dynamodb(&view, &request_for(input.clone()));
        assert_eq!(valid.publication().len(), 1);
        let valid_csv = project_savings_csv(
            &view,
            &safe,
            &valid,
            "USD",
            crate::report::csv::savings::BillingPeriod::Monthly,
        )
        .unwrap();
        assert!(valid_csv.contains(",known\r\n"));

        match check {
            CheckId::AutoscalingMinimumPremium => adverse.demand_observed = false,
            CheckId::ProvisionedVsOnDemand => adverse.trace_observed = false,
        }
        let rejected = assess_dynamodb(
            &view,
            &request_for(DynamoDbInput {
                evidence: adverse,
                ..input.clone()
            }),
        );
        assert!(rejected.publication().is_empty());
        assert_eq!(rejected.priced_total_monthly_savings(), 0);
        assert!(matches!(
            project_savings_csv(
                &view,
                &safe,
                &rejected,
                "USD",
                crate::report::csv::savings::BillingPeriod::Monthly
            ),
            Err(DynamoDbSavingsProjectionError::NotPriced(_))
        ));

        let recovered = assess_dynamodb(&view, &request_for(input));
        assert_eq!(recovered, valid);
        assert_eq!(
            project_savings_csv(
                &view,
                &safe,
                &recovered,
                "USD",
                crate::report::csv::savings::BillingPeriod::Monthly
            )
            .unwrap(),
            valid_csv,
        );
    }
}
