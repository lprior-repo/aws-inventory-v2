use inventory_assessment::waste::wbalancing04::{
    AwsSource, BlockedReason, CheckId, Decision, DependencyScope, Environment, Interval, Kind,
    NoMatchReason, Observation, Protection, Provenance, Retention, UnknownReason, assess,
    assess_pack,
};

fn interval() -> Interval {
    Interval {
        start_ms: 0,
        end_ms: 30 * 24 * 60 * 60 * 1000,
        daily_buckets: 30,
        complete: true,
    }
}

fn classic() -> Observation {
    Observation {
        check: CheckId::OrphanedClassicLb,
        subject: Some("classic-integration".into()),
        evidence_id: Some("classic-evidence-integration".into()),
        provenance: Some(Provenance::ClassicElbAndDns),
        kind: Some(Kind::Classic),
        environment: None,
        source: Some(AwsSource::ClassicElbAndDns),
        interval: Some(interval()),
        registered_targets: Some(0),
        dns_service_references: Some(0),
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

fn offhours() -> Observation {
    Observation {
        check: CheckId::NonprodOffHoursLb,
        subject: Some("application-integration".into()),
        evidence_id: Some("schedule-evidence-integration".into()),
        provenance: Some(Provenance::LoadBalancerAndSchedule),
        kind: Some(Kind::Application),
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::AppOrNetworkElbAndSchedule),
        interval: Some(interval()),
        registered_targets: None,
        dns_service_references: None,
        dependency_scope: None,
        protection: Protection::None,
        retention: Retention::None,
        schedule_off_hours_per_day: Some([12; 30]),
        health_check_only: false,
        standby: false,
        ha_dr_exception: false,
        business_hours_exception: false,
        active_counterexample: false,
    }
}

#[test]
fn public_consumer_applies_both_contract_predicates_and_exclusions() {
    for observation in [classic(), offhours()] {
        assert_eq!(assess(&observation).decision, Decision::Match);
        let accepted_pack = assess_pack(std::slice::from_ref(&observation));
        assert_eq!(
            accepted_pack.as_ref().map(|pack| pack.assessments.len()),
            Ok(1)
        );
        assert_eq!(
            accepted_pack.as_ref().map(|pack| pack.items().count()),
            Ok(1)
        );
        assert_eq!(
            accepted_pack
                .as_ref()
                .ok()
                .and_then(|pack| pack.items().next())
                .map(|item| item.economic_effect),
            Some(
                inventory_assessment::waste::wbalancing04::EconomicEffect::NoEconomicClaim(
                    inventory_assessment::waste::wbalancing04::NoEconomicClaimReason::HygieneOnly
                )
            )
        );
    }

    let mut short_interval = classic();
    short_interval.interval = Some(Interval {
        end_ms: 29 * 24 * 60 * 60 * 1000,
        daily_buckets: 29,
        ..interval()
    });
    assert_eq!(
        assess(&short_interval).decision,
        Decision::Unknown(UnknownReason::IncompleteInterval)
    );

    let mut active_classic = classic();
    active_classic.registered_targets = Some(1);
    assert_eq!(
        assess(&active_classic).decision,
        Decision::NoMatch(NoMatchReason::RegisteredTargets)
    );
    let mut referenced = classic();
    referenced.dns_service_references = Some(1);
    assert_eq!(
        assess(&referenced).decision,
        Decision::NoMatch(NoMatchReason::DependencyReferences)
    );
    let mut production = offhours();
    production.environment = Some(Environment::Production);
    assert_eq!(
        assess(&production).decision,
        Decision::NoMatch(NoMatchReason::WrongEnvironment)
    );
    let mut short_schedule = offhours();
    let mut schedule = [12; 30];
    schedule[29] = 11;
    short_schedule.schedule_off_hours_per_day = Some(schedule);
    assert_eq!(
        assess(&short_schedule).decision,
        Decision::NoMatch(NoMatchReason::OffHoursBelowMinimum)
    );
}

#[test]
fn incomplete_coverage_is_unknown_and_recovery_does_not_reuse_stale_decision() {
    let valid = classic();
    let mut incomplete = valid.clone();
    incomplete.dependency_scope = Some(DependencyScope::Partial);
    let rejected = assess(&incomplete);
    assert_eq!(
        rejected.decision,
        Decision::Unknown(UnknownReason::IncompleteDependencyScope)
    );
    assert!(rejected.item.is_none());
    assert_eq!(assess(&valid).decision, Decision::Match);
}

#[test]
fn protection_and_health_check_exception_are_not_reclaimable_findings() {
    let mut protected = classic();
    protected.protection = Protection::Enabled;
    assert_eq!(
        assess(&protected).decision,
        Decision::Blocked(BlockedReason::Protection)
    );
    let mut health_check = classic();
    health_check.health_check_only = true;
    assert_eq!(
        assess(&health_check).decision,
        Decision::NoMatch(NoMatchReason::ExcludedRole)
    );
    let mut standby = offhours();
    standby.standby = true;
    assert_eq!(
        assess(&standby).decision,
        Decision::NoMatch(NoMatchReason::ExcludedRole)
    );
    let mut ha_dr = offhours();
    ha_dr.ha_dr_exception = true;
    assert_eq!(
        assess(&ha_dr).decision,
        Decision::NoMatch(NoMatchReason::ExcludedRole)
    );
    let mut business_hours = offhours();
    business_hours.business_hours_exception = true;
    assert_eq!(
        assess(&business_hours).decision,
        Decision::NoMatch(NoMatchReason::ExcludedRole)
    );
}

#[test]
fn canonical_ids_flow_through_public_pack_without_pricing_schedule_capacity() {
    for (observation, expected_id) in [
        (classic(), "balancing.orphaned_classic_lb"),
        (offhours(), "balancing.nonprod_off_hours_lb"),
    ] {
        let assessment = assess(&observation);
        assert_eq!(assessment.check, observation.check);
        assert_eq!(
            assessment.item.as_ref().map(|item| item.id),
            Some(expected_id)
        );
        if observation.check == CheckId::NonprodOffHoursLb {
            assert_eq!(assessment.item.as_ref().map(|item| item.economic_effect), Some(inventory_assessment::waste::wbalancing04::EconomicEffect::NoEconomicClaim(inventory_assessment::waste::wbalancing04::NoEconomicClaimReason::HygieneOnly)));
        }
        let pack = assess_pack(&[observation.clone(), observation]);
        assert_eq!(pack.as_ref().map(|pack| pack.exact_duplicates), Ok(1));
        assert_eq!(pack.as_ref().map(|pack| pack.items().count()), Ok(1));
        assert_eq!(
            pack.as_ref()
                .ok()
                .and_then(|pack| pack.items().next())
                .map(|item| item.economic_effect),
            Some(
                inventory_assessment::waste::wbalancing04::EconomicEffect::NoEconomicClaim(
                    inventory_assessment::waste::wbalancing04::NoEconomicClaimReason::HygieneOnly
                )
            )
        );
    }
}
