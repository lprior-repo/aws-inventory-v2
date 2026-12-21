use inventory_assessment::prices::p01::{Currency, Money, PriceDate, Rate, Unit};
use inventory_assessment::waste::wbalancing04::{
    Assessment, AwsSource, BlockedReason, CheckId, Decision, DependencyScope, Environment,
    Interval, Kind, NoMatchReason, Observation, PriceRequest, PricedComponent, Protection,
    Provenance, Retention, UnknownReason, UnpricedReason, assess, assess_pack, policy,
};

const SCALE: i128 = inventory_assessment::waste::wbalancing04::DECIMAL_SCALE;

fn caller_rate() -> PriceRequest {
    PriceRequest::Rate(Rate::new(
        Money::new(2_500_000_000, Currency::USD),
        Unit::Hours,
        PriceDate::new(2026, 1, 15).unwrap(),
    ))
}

fn interval(days: i64, buckets: u32) -> Interval {
    Interval {
        start_ms: 1_000,
        end_ms: 1_000 + days * 24 * 60 * 60 * 1000,
        buckets,
        complete: true,
    }
}

fn orphan() -> Observation {
    Observation {
        check: CheckId::OrphanedClassicBalancer,
        subject: Some("classic-integration".into()),
        evidence_id: Some("classic-evidence-integration".into()),
        provenance: Some(Provenance::ClassicElbAndCloudWatch),
        kind: Some(Kind::Classic),
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::ClassicElbAndCloudWatch),
        interval: Some(interval(14, 14 * 24)),
        requests_per_hour: Some(0),
        healthy_targets: Some(0),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_requests: Some(0),
        active_counterexample: false,
    }
}

fn offhours() -> Observation {
    Observation {
        check: CheckId::NonproductionOffHoursLb,
        subject: Some("application-integration".into()),
        evidence_id: Some("application-evidence-integration".into()),
        provenance: Some(Provenance::LoadBalancerAndCloudWatch),
        kind: Some(Kind::Application),
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::AppOrNetworkElbAndCloudWatch),
        interval: Some(interval(30, 30 * 8)),
        requests_per_hour: Some(5 * SCALE),
        healthy_targets: Some(2),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_requests: Some(5 * SCALE),
        active_counterexample: false,
    }
}

fn assert_unpriced(assessment: &Assessment, observation: &Observation) {
    assert_eq!(assessment.check, observation.check);
    assert!(matches!(
        assessment.decision,
        Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved))
    ));
    let item = assessment.item.as_ref().unwrap();
    assert_eq!(item.check, observation.check);
    assert_eq!(item.id, observation.check.as_str());
    assert_eq!(item.subject, observation.subject.as_deref().unwrap());
    assert_eq!(
        item.evidence_id,
        observation.evidence_id.as_deref().unwrap()
    );
    assert_eq!(item.amount(), None);
}

#[test]
fn public_consumer_recovers_after_each_adverse_input_for_both_ids() {
    for observation in [orphan(), offhours()] {
        let first = assess(&observation, caller_rate());
        let repeated = assess(&observation, caller_rate());
        assert_eq!(first, repeated);
        assert_unpriced(&first, &observation);

        let mut missing_evidence = observation.clone();
        missing_evidence.evidence_id = None;
        let mut missing_interval = observation.clone();
        missing_interval.interval = None;
        let mut missing_dependency = observation.clone();
        missing_dependency.dependency_scope = None;
        let mut active = observation.clone();
        active.active_counterexample = true;

        for (adverse, expected) in [
            (
                missing_evidence,
                Decision::Unknown(UnknownReason::MissingEvidenceId),
            ),
            (
                missing_interval,
                Decision::Unknown(UnknownReason::MissingInterval),
            ),
            (
                missing_dependency,
                Decision::Unknown(UnknownReason::MissingDependencyScope),
            ),
            (
                active,
                Decision::NoMatch(NoMatchReason::ActiveCounterexample),
            ),
        ] {
            let rejected = assess(&adverse, caller_rate());
            assert_eq!(rejected.check, adverse.check);
            assert_eq!(rejected.decision, expected);
            assert!(rejected.item.is_none());
            assert_eq!(assess(&observation, caller_rate()), first);
        }
    }
}

#[test]
fn public_threshold_and_duplicate_pack_boundary_is_observable() {
    for observation in [orphan(), offhours()] {
        let threshold = policy(observation.check).threshold_requests_per_hour;
        let mut requests = vec![threshold, threshold + 1];
        if threshold > 0 {
            requests.push(threshold - 1);
        }
        for request in requests {
            let mut boundary = observation.clone();
            boundary.requests_per_hour = Some(request);
            boundary.off_hours_requests = Some(request);
            let result = assess(&boundary, caller_rate());
            if request <= threshold {
                assert_unpriced(&result, &boundary);
            } else {
                assert_eq!(
                    result.decision,
                    Decision::NoMatch(NoMatchReason::AboveThreshold)
                );
                assert!(result.item.is_none());
            }
        }

        let pack = assess_pack(&[observation.clone(), observation.clone()], caller_rate()).unwrap();
        assert_eq!(pack.exact_duplicates, 1);
        assert_eq!(pack.assessments.len(), 1);
        assert_eq!(pack.items().count(), 1);
        assert!(pack.priced_totals().unwrap().is_empty());
        let item = pack.items().next().unwrap();
        assert_eq!(item.check, observation.check);
        assert_eq!(
            item.evidence_id,
            observation.evidence_id.as_deref().unwrap()
        );
        assert_eq!(item.amount(), None);
    }
}

#[test]
fn public_protection_and_retention_block_cleanup_for_both_ids() {
    for observation in [orphan(), offhours()] {
        for (protection, retention, reason) in [
            (
                Protection::Enabled,
                Retention::None,
                BlockedReason::Protection,
            ),
            (
                Protection::None,
                Retention::Enabled,
                BlockedReason::Retention,
            ),
        ] {
            let mut blocked_input = observation.clone();
            blocked_input.protection = protection;
            blocked_input.retention = retention;
            let blocked = assess(&blocked_input, caller_rate());
            assert_eq!(blocked.check, observation.check);
            assert_eq!(blocked.decision, Decision::Blocked(reason));
            let item = blocked.item.as_ref().unwrap();
            assert_eq!(item.remediation, None);
            assert_eq!(item.amount(), None);
        }
    }
}
