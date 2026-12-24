use inventory_assessment::waste::wdynamodb03::{
    BillingMode, CheckId, Disposition, DynamoDbEvidence, DynamoDbRates, EconomicEffect,
    EconomicUnit, FindingClass, NoEconomicClaimReason, QuoteSource,
};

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
