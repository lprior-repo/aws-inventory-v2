use super::*;
use crate::prices::p01::{DecimalScaled, Unit};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};

fn resource() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account fixture"),
        region: Region::parse("us-east-1").expect("valid region fixture"),
        kind: Kind::parse("AWS::EC2::Instance").expect("valid kind fixture"),
        id: ResourceId::parse("i-0abc1234").expect("valid resource fixture"),
    }
}

fn evidence<'a>(resource: &'a ResourceKey, hours: i128) -> Evidence<'a> {
    Evidence {
        resource,
        subject_key: resource.id.as_str(),
        active_plan: Some(true),
        coverage_scope: CoverageScope::Unscoped,
        eligible_usage: Some(Cur2UsageEvidence {
            resource,
            period: 202612,
            eligible_hours: UsageQuantity::new(
                Unit::Hours,
                DecimalScaled::from_scaled(hours),
            )
            .expect("valid usage fixture"),
            cur_complete: Some(true),
            attributed_amortized_plan_charge_usd_micros: None,
        }),
        coverage_period: Some(202612),
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
        future_workload_owner: Some(false),
        exclusion: None,
    }
}

#[test]
fn zero_usage_is_the_only_finding_and_any_positive_usage_is_a_near_miss() {
    let resource = resource();
    let zero = evidence(&resource, 0);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &zero),
        Outcome::Finding(EconomicEffect::NoEconomicClaim(
            NoEconomicClaimReason::FixedCommitmentNotAvoidable,
        ))
    );
    let positive = evidence(&resource, 1);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &positive),
        Outcome::NoFinding(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn incomplete_scope_usage_window_and_ownership_are_not_assessed() {
    let resource = resource();
    let mut evidence = evidence(&resource, 0);
    evidence.coverage_scope = CoverageScope::Unknown;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::MissingCoverageScope)
    );
    evidence = evidence(&resource, 0);
    evidence.lookback_hours = Some(719);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::IncompleteLookback)
    );
    evidence = evidence(&resource, 0);
    evidence.eligible_usage = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::MissingEligibleUsage)
    );
    evidence = evidence(&resource, 0);
    evidence.eligible_usage.as_mut().unwrap().cur_complete = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::MissingCurCoverage)
    );
    evidence = evidence(&resource, 0);
    evidence.eligible_usage.as_mut().unwrap().cur_complete = Some(false);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::IncompleteCurCoverage)
    );
    evidence = evidence(&resource, 0);
    evidence.future_workload_owner = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::MissingWorkloadOwnership)
    );
}

#[test]
fn active_plan_and_protection_boundaries_are_explicit() {
    let resource = resource();
    let mut evidence = evidence(&resource, 0);
    evidence.active_plan = None;
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::MissingPlanStatus)
    );
    evidence = evidence(&resource, 0);
    evidence.exclusion = Some(Exclusion::Protection);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::Protected)
    );
    evidence.exclusion = Some(Exclusion::Retention);
    assert_eq!(
        assess(CheckId::UnscopedSavingsPlanCoverage, &evidence),
        Outcome::NotAssessed(NotAssessedReason::Retained)
    );
}
