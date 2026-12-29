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

use inventory_assessment::{
    prices::p01::{DecimalScaled, Unit, UsageQuantity},
    waste::wec208::{
        CheckId, CoverageScope, Cur2UsageEvidence, EconomicEffect, Evidence, NoEconomicClaimReason,
        NotAssessedReason, Outcome, REQUIRED_LOOKBACK_HOURS, assess, assess_all,
    },
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

type TestResult<T> = Result<T, Box<dyn std::error::Error>>;

fn resource() -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Instance")?,
        id: ResourceId::parse("i-0abc1234")?,
    })
}

fn evidence<'a>(resource: &'a ResourceKey, usage_scaled_hours: i128) -> TestResult<Evidence<'a>> {
    Ok(Evidence {
        resource,
        subject_key: resource.id.as_str(),
        active_plan: Some(true),
        coverage_scope: CoverageScope::Unscoped,
        eligible_usage: Some(Cur2UsageEvidence {
            resource,
            period: 202612,
            eligible_hours: UsageQuantity::new(
                Unit::Hours,
                DecimalScaled::from_scaled(usage_scaled_hours),
            )?,
            cur_complete: Some(true),
            attributed_amortized_plan_charge_usd_micros: None,
        }),
        coverage_period: Some(202612),
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
        future_workload_owner: Some(false),
        exclusion: None,
    })
}

#[test]
fn deployed_ec2_unscoped_zero_usage_flags_without_savings_and_positive_usage_does_not()
-> TestResult<()> {
    let resource = resource()?;
    let zero = evidence(&resource, 0)?;
    let results = assess_all(&zero);
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id, CheckId::UnscopedSavingsPlanCoverage);
    assert_eq!(
        results[0].outcome,
        Outcome::Finding(EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::FixedCommitmentNotAvoidable
        ))
    );
    let positive = evidence(&resource, 1)?;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &positive),
        Outcome::NoFinding(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    Ok(())
}

#[test]
fn exact_cur_cost_is_incurred_cost_only_and_never_avoidable_savings() -> TestResult<()> {
    let resource = resource()?;
    let mut input = evidence(&resource, 0)?;
    input
        .eligible_usage
        .as_mut()
        .ok_or("expected usage fixture")?
        .attributed_amortized_plan_charge_usd_micros = Some(720_000);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::Finding(EconomicEffect::IncurredCost {
            usd_micros: 720_000
        })
    );
    Ok(())
}

#[test]
fn incomplete_cur_coverage_and_missing_owner_remain_unknown() -> TestResult<()> {
    let resource = resource()?;
    let mut input = evidence(&resource, 0)?;
    input
        .eligible_usage
        .as_mut()
        .ok_or("expected usage fixture")?
        .cur_complete = Some(false);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::IncompleteCurCoverage)
    );
    input = evidence(&resource, 0)?;
    input.coverage_scope = CoverageScope::Unknown;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::MissingCoverageScope)
    );
    input = evidence(&resource, 0)?;
    input.future_workload_owner = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &input),
        Outcome::NotAssessed(NotAssessedReason::MissingWorkloadOwnership)
    );
    Ok(())
}
