#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbalancing04/decision.rs"]
mod decision;

use decision::*;
use vstd::prelude::*;

verus! {

fn interval() -> Interval {
    Interval {
        start_ms: 0,
        end_ms: 2_592_000_000,
        daily_buckets: 30,
        complete: true,
    }
}

fn classic_evidence() -> Evidence {
    Evidence {
        subject_present: true,
        evidence_id_present: true,
        provenance: Some(Provenance::ClassicElbAndDns),
        kind: Kind::Classic,
        environment: None::<Environment>,
        source: Some(AwsSource::ClassicElbAndDns),
        interval: Some(interval()),
        registered_targets: Some(0u64),
        dns_service_references: Some(0u64),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        schedule_off_hours_per_day: None,
        health_check_only: false,
        standby: false,
        ha_dr_exception: false,
        business_hours_exception: false,
        active_counterexample: false,
    }
}

fn offhours_evidence() -> Evidence {
    Evidence {
        subject_present: true,
        evidence_id_present: true,
        provenance: Some(Provenance::LoadBalancerAndSchedule),
        kind: Kind::Application,
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::AppOrNetworkElbAndSchedule),
        interval: Some(interval()),
        registered_targets: None::<u64>,
        dns_service_references: None::<u64>,
        dependency_scope: None::<DependencyScope>,
        protection: Protection::None,
        retention: Retention::None,
        schedule_off_hours_per_day: Some([12u8; 30]),
        health_check_only: false,
        standby: false,
        ha_dr_exception: false,
        business_hours_exception: false,
        active_counterexample: false,
    }
}

fn witness_contract_ids_and_windows() {
    assert(CheckId::OrphanedClassicLb.as_str() == "balancing.orphaned_classic_lb");
    assert(CheckId::NonprodOffHoursLb.as_str() == "balancing.nonprod_off_hours_lb");
    assert(policy(CheckId::OrphanedClassicLb).lookback_days == 30);
    assert(policy(CheckId::NonprodOffHoursLb).lookback_days == 30);
    assert(interval_matches(interval()));
}

fn witness_classic_requires_zero_targets_and_references() {
    let evidence = classic_evidence();
    assert(signal(CheckId::OrphanedClassicLb, &evidence) == Signal::Match);
    let target = Evidence { registered_targets: Some(1), ..evidence };
    assert(signal(CheckId::OrphanedClassicLb, &target) == Signal::NoMatch(NoMatchReason::RegisteredTargets));
    let reference = Evidence { dns_service_references: Some(1), ..evidence };
    assert(signal(CheckId::OrphanedClassicLb, &reference) == Signal::NoMatch(NoMatchReason::DependencyReferences));
}

fn witness_offhours_requires_each_day_at_least_twelve() {
    let evidence = offhours_evidence();
    assert(signal(CheckId::NonprodOffHoursLb, &evidence) == Signal::Match);
    let short = Evidence { schedule_off_hours_per_day: Some([11u8; 30]), ..evidence };
    assert(signal(CheckId::NonprodOffHoursLb, &short) == Signal::NoMatch(NoMatchReason::OffHoursBelowMinimum));
    let production = Evidence { environment: Some(Environment::Production), ..evidence };
    assert(signal(CheckId::NonprodOffHoursLb, &production) == Signal::NoMatch(NoMatchReason::WrongEnvironment));
}

fn witness_business_hours_exception_only_excludes_offhours_check() {
    let classic_business_hours = Evidence { business_hours_exception: true, ..classic_evidence() };
    assert(signal(CheckId::OrphanedClassicLb, &classic_business_hours) == Signal::Match);
    let offhours_business_hours = Evidence { business_hours_exception: true, ..offhours_evidence() };
    assert(signal(CheckId::NonprodOffHoursLb, &offhours_business_hours) == Signal::NoMatch(NoMatchReason::ExcludedRole));
}

fn witness_incomplete_protection_and_active_counterexample() {
    let evidence = classic_evidence();
    let missing = Evidence { dependency_scope: None, ..evidence };
    assert(signal(CheckId::OrphanedClassicLb, &missing) == Signal::Unknown(UnknownReason::MissingDependencyScope));
    let protected = Evidence { protection: Protection::Enabled, ..evidence };
    assert(signal(CheckId::OrphanedClassicLb, &protected) == Signal::Blocked(BlockedReason::Protection));
    let ha_dr = Evidence { ha_dr_exception: true, ..evidence };
    assert(signal(CheckId::OrphanedClassicLb, &ha_dr) == Signal::NoMatch(NoMatchReason::ExcludedRole));
    let active = Evidence { active_counterexample: true, ..evidence };
    assert(signal(CheckId::OrphanedClassicLb, &active) == Signal::NoMatch(NoMatchReason::ActiveCounterexample));
    let short_window = Interval { daily_buckets: 29, ..interval() };
    let incomplete_window = Evidence { interval: Some(short_window), ..evidence };
    assert(signal(CheckId::OrphanedClassicLb, &incomplete_window) == Signal::Unknown(UnknownReason::IncompleteInterval));
}

fn main() {
}

}
