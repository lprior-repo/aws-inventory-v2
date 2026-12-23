#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbalancing04/decision.rs"]
mod decision;

use decision::*;
use vstd::prelude::*;

verus! {

fn interval() -> (result: Interval)
    ensures result.start_ms == 0,
        result.end_ms == 2_592_000_000,
        result.daily_buckets == 30,
        result.complete
{
    Interval {
        start_ms: 0,
        end_ms: 2_592_000_000,
        daily_buckets: 30,
        complete: true,
    }
}

fn classic_evidence() -> (result: Evidence)
    ensures result.subject_present,
        result.evidence_id_present,
        result.provenance == Some(Provenance::ClassicElbAndDns),
        result.kind == Kind::Classic,
        result.source == Some(AwsSource::ClassicElbAndDns),
        result.interval.is_some(),
        result.interval.unwrap().start_ms == 0,
        result.interval.unwrap().end_ms == 2_592_000_000,
        result.interval.unwrap().daily_buckets == 30,
        result.interval.unwrap().complete,
        result.registered_targets == Some(0u64),
        result.dns_service_references == Some(0u64),
        result.dependency_scope == Some(DependencyScope::Complete),
        result.protection == Protection::None,
        result.retention == Retention::None,
        !result.health_check_only,
        !result.standby,
        !result.ha_dr_exception,
        !result.business_hours_exception,
        !result.active_counterexample
{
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

fn offhours_evidence() -> (result: Evidence)
    ensures result.subject_present,
        result.evidence_id_present,
        result.provenance == Some(Provenance::LoadBalancerAndSchedule),
        result.kind == Kind::Application,
        result.environment == Some(Environment::Nonproduction),
        result.source == Some(AwsSource::AppOrNetworkElbAndSchedule),
        result.interval.is_some(),
        result.interval.unwrap().start_ms == 0,
        result.interval.unwrap().end_ms == 2_592_000_000,
        result.interval.unwrap().daily_buckets == 30,
        result.interval.unwrap().complete,
        result.schedule_off_hours_per_day.is_some(),
        forall|day: int| 0 <= day < 30 ==> result.schedule_off_hours_per_day.unwrap()[day] == 12,
        result.protection == Protection::None,
        result.retention == Retention::None,
        !result.health_check_only,
        !result.standby,
        !result.ha_dr_exception,
        !result.business_hours_exception,
        !result.active_counterexample
{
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

proof fn witness_contract_ids_and_windows() {
    assert(policy_spec(CheckId::OrphanedClassicLb).lookback_days == 30);
    assert(policy_spec(CheckId::NonprodOffHoursLb).lookback_days == 30);
    assert(interval_matches_spec(Interval {
        start_ms: 0,
        end_ms: 2_592_000_000,
        daily_buckets: 30,
        complete: true,
    }));
}

fn witness_classic_requires_zero_targets_and_references() {
    let evidence = classic_evidence();
    proof! { reveal(signal_spec); reveal(interval_matches_spec); reveal(schedule_qualifies_spec); reveal(policy_spec); }
    assert(signal_spec(CheckId::OrphanedClassicLb, evidence) == Signal::Match);
    let target = Evidence { registered_targets: Some(1), ..evidence };
    assert(signal_spec(CheckId::OrphanedClassicLb, target) == Signal::NoMatch(NoMatchReason::RegisteredTargets));
    let reference = Evidence { dns_service_references: Some(1), ..evidence };
    assert(signal_spec(CheckId::OrphanedClassicLb, reference) == Signal::NoMatch(NoMatchReason::DependencyReferences));
}

fn witness_offhours_requires_each_day_at_least_twelve() {
    let evidence = offhours_evidence();
    proof! { reveal(signal_spec); reveal(interval_matches_spec); reveal(schedule_qualifies_spec); reveal(policy_spec); }
    assert(signal_spec(CheckId::NonprodOffHoursLb, evidence) == Signal::Match);
    let short = Evidence { schedule_off_hours_per_day: Some([11u8; 30]), ..evidence };
    assert(short.schedule_off_hours_per_day.unwrap()[0] == 11);
    assert(!schedule_qualifies_spec(short.schedule_off_hours_per_day.unwrap())) by {
        assert(!(12 <= short.schedule_off_hours_per_day.unwrap()[0] && short.schedule_off_hours_per_day.unwrap()[0] <= 24));
        assert(0 <= 0 < 30);
    }
    assert(signal_spec(CheckId::NonprodOffHoursLb, short) == Signal::NoMatch(NoMatchReason::OffHoursBelowMinimum));
    let production = Evidence { environment: Some(Environment::Production), ..evidence };
    assert(signal_spec(CheckId::NonprodOffHoursLb, production) == Signal::NoMatch(NoMatchReason::WrongEnvironment));
}

fn witness_business_hours_exception_only_excludes_offhours_check() {
    proof! { reveal(signal_spec); reveal(interval_matches_spec); reveal(schedule_qualifies_spec); reveal(policy_spec); }
    let classic_business_hours = Evidence { business_hours_exception: true, ..classic_evidence() };
    assert(signal_spec(CheckId::OrphanedClassicLb, classic_business_hours) == Signal::Match);
    let offhours_business_hours = Evidence { business_hours_exception: true, ..offhours_evidence() };
    assert(signal_spec(CheckId::NonprodOffHoursLb, offhours_business_hours) == Signal::NoMatch(NoMatchReason::ExcludedRole));
}

fn witness_incomplete_protection_and_active_counterexample() {
    proof! { reveal(signal_spec); reveal(interval_matches_spec); reveal(schedule_qualifies_spec); reveal(policy_spec); }
    let evidence = classic_evidence();
    let missing_provenance = Evidence { provenance: None, ..evidence };
    assert(missing_provenance.provenance.is_none());
    assert(signal_spec(CheckId::OrphanedClassicLb, missing_provenance) == Signal::Unknown(UnknownReason::MissingProvenance));
    let missing = Evidence { dependency_scope: None, ..evidence };
    assert(signal_spec(CheckId::OrphanedClassicLb, missing) == Signal::Unknown(UnknownReason::MissingDependencyScope));
    let protected = Evidence { protection: Protection::Enabled, ..evidence };
    assert(signal_spec(CheckId::OrphanedClassicLb, protected) == Signal::Blocked(BlockedReason::Protection));
    let ha_dr = Evidence { ha_dr_exception: true, ..evidence };
    assert(signal_spec(CheckId::OrphanedClassicLb, ha_dr) == Signal::NoMatch(NoMatchReason::ExcludedRole));
    let active = Evidence { active_counterexample: true, ..evidence };
    assert(signal_spec(CheckId::OrphanedClassicLb, active) == Signal::NoMatch(NoMatchReason::ActiveCounterexample));
    let short_window = Interval { daily_buckets: 29, ..interval() };
    let incomplete_window = Evidence { interval: Some(short_window), ..evidence };
    assert(signal_spec(CheckId::OrphanedClassicLb, incomplete_window) == Signal::Unknown(UnknownReason::IncompleteInterval));
}

fn main() {
}

}
