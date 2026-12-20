mod aiwnetwork06_verified;

use inventory_assessment::{
    prices::p01::{Money, PriceDate, Rate, Unit, Currency},
    waste::wnetwork06::{
        AwsSource, Decision, DependencyScope, ExcludedReason, NetworkEvidence, NetworkKind,
        NetworkObservation, NetworkPrice, NetworkSignal, NoMatchReason, PolicyId, PriceProvenance,
        PricingUnit, RegionId, Remediation, SubjectId, THRESHOLD_QUANTITY_SCALED, UnpricedReason,
        UnknownReason, LOOKBACK_MS, POLICIES, assess, assess_many, policy,
    },
};

const SUBJECT: SubjectId = SubjectId(42);
const REGION: RegionId = RegionId(7);

fn evidence(id: PolicyId) -> NetworkEvidence {
    let (kind, source, dependency_scope) = match id {
        PolicyId::UnreferencedResolverEndpoint => (
            NetworkKind::ResolverEndpoint,
            AwsSource::Route53Resolver,
            DependencyScope::ResolverRuleAndVpcAssociations,
        ),
        PolicyId::UnusedPrivateHostedZone => (
            NetworkKind::PrivateHostedZone,
            AwsSource::Route53HostedZones,
            DependencyScope::HostedZoneQueryLogsAndVpcAssociations,
        ),
    };
    NetworkEvidence {
        kind: Some(kind),
        subject: Some(SUBJECT),
        source: Some(source),
        region: Some(REGION),
        observed_at_ms: Some(1_700_000_000_000),
        interval_ms: Some(LOOKBACK_MS),
        lookback_ms: Some(LOOKBACK_MS),
        dependency_scope: Some(dependency_scope),
        quantity_scaled: Some(THRESHOLD_QUANTITY_SCALED),
        signal: NetworkSignal::Candidate,
    }
}

fn price(observation: &NetworkObservation) -> NetworkPrice {
    let evidence = observation.evidence;
    NetworkPrice {
        subject: evidence.subject.unwrap(),
        interval_ms: evidence.interval_ms.unwrap(),
        source: evidence.source.unwrap(),
        provenance: Some(PriceProvenance::AwsPriceList),
        rate: Rate::new(
            Money::new(THRESHOLD_QUANTITY_SCALED, Currency::USD),
            Unit::Hours,
            PriceDate::new(2026, 1, 1).unwrap(),
        ),
    }
}

fn observation(id: PolicyId) -> NetworkObservation {
    let mut result = NetworkObservation {
        policy_id: id,
        evidence: evidence(id),
        price: None,
    };
    result.price = Some(price(&result));
    result
}

fn assert_no_savings(result: &inventory_assessment::waste::wnetwork06::Assessment) {
    assert!(result.priced.is_none());
}

#[test]
fn deployed_examples_are_isolated_and_use_production_pricing() {
    let resolver = observation(PolicyId::UnreferencedResolverEndpoint);
    let zone = observation(PolicyId::UnusedPrivateHostedZone);
    for expected in [resolver, zone] {
        let isolated = assess_many(&[expected]);
        assert_eq!(isolated.len(), 1);
        assert_eq!(isolated[0].policy_id, expected.policy_id);
        assert_eq!(isolated[0].decision, Decision::Match);
        assert!(isolated[0].priced.is_some());
    }

    let results = assess_many(&[resolver, zone]);
    assert_eq!(results.len(), 2);
    for (result, expected) in results.iter().zip([resolver, zone]) {
        assert_eq!(result.policy_id, expected.policy_id);
        assert_eq!(result.decision, Decision::Match);
        assert_eq!(result.subject, Some(SUBJECT));
        let priced = result.priced.unwrap();
        assert_eq!(priced.subject, SUBJECT);
        assert_eq!(priced.interval_ms, LOOKBACK_MS);
        assert_eq!(priced.source, expected.evidence.source.unwrap());
        assert_eq!(priced.unit, Unit::Hours);
        assert_eq!(priced.quantity_scaled, THRESHOLD_QUANTITY_SCALED);
        assert_eq!(priced.provenance, PriceProvenance::AwsPriceList);
        assert_eq!(priced.amount.scaled_units(), THRESHOLD_QUANTITY_SCALED);
        assert_eq!(priced.amount.currency(), Currency::USD);
    }

    let mut wrong_kind = resolver;
    wrong_kind.evidence.kind = Some(NetworkKind::PrivateHostedZone);
    let rejected = assess(&wrong_kind);
    assert_eq!(rejected.decision, Decision::NoMatch);
    assert_eq!(rejected.no_match_reason, Some(NoMatchReason::KindMismatch));
    assert_no_savings(&rejected);
}

#[test]
fn policy_table_binds_kind_source_units_threshold_lookback_and_remediation() {
    assert_eq!(POLICIES.len(), 2);
    for id in [PolicyId::UnreferencedResolverEndpoint, PolicyId::UnusedPrivateHostedZone] {
        let policy = policy(id);
        assert_eq!(policy.id, id);
        assert_eq!(policy.unit, PricingUnit::Hours);
        assert_eq!(policy.candidate_signal, NetworkSignal::Candidate);
        assert_eq!(policy.protection_signal, NetworkSignal::Protected);
        assert_eq!(policy.retention_signal, NetworkSignal::Retained);
        assert_eq!(policy.threshold_quantity_scaled, THRESHOLD_QUANTITY_SCALED);
        assert_eq!(policy.lookback_ms, LOOKBACK_MS);
        let result = assess(&observation(id));
        assert_eq!(result.evidence.unwrap().kind, policy.kind);
        assert_eq!(result.evidence.unwrap().source, policy.source);
        assert_eq!(result.evidence.unwrap().dependency_scope, policy.dependency_scope);
        let expected_remediation = match id {
            PolicyId::UnreferencedResolverEndpoint => Remediation::ReviewDependenciesThenRemoveEndpoint,
            PolicyId::UnusedPrivateHostedZone => Remediation::ReviewDependenciesThenRemoveHostedZone,
        };
        assert_eq!(result.remediation, expected_remediation);
    }
}

#[test]
fn exact_thresholds_and_protection_boundaries() {
    for id in [PolicyId::UnreferencedResolverEndpoint, PolicyId::UnusedPrivateHostedZone] {
        let mut below = observation(id);
        below.evidence.quantity_scaled = Some(THRESHOLD_QUANTITY_SCALED - 1);
        let result = assess(&below);
        assert_eq!(result.no_match_reason, Some(NoMatchReason::BelowThreshold));
        assert_no_savings(&result);

        let mut exact = observation(id);
        exact.evidence.quantity_scaled = Some(THRESHOLD_QUANTITY_SCALED);
        assert_eq!(assess(&exact).decision, Decision::Match);
        exact.evidence.quantity_scaled = Some(THRESHOLD_QUANTITY_SCALED + 1);
        assert_eq!(assess(&exact).decision, Decision::Match);

        let mut short = observation(id);
        short.evidence.interval_ms = Some(LOOKBACK_MS - 1);
        assert_eq!(assess(&short).no_match_reason, Some(NoMatchReason::BelowThreshold));

        for signal in [NetworkSignal::Protected, NetworkSignal::Retained] {
            let mut blocked = observation(id);
            blocked.evidence.signal = signal;
            let result = assess(&blocked);
            assert_eq!(result.decision, Decision::Excluded);
            assert_eq!(result.remediation, Remediation::NoneBlocked);
            assert!(matches!(result.excluded_reason, Some(ExcludedReason::Protection | ExcludedReason::Retention)));
            assert_no_savings(&result);
        }
    }
}

#[test]
fn duplicates_conflicts_reordering_and_recovery_are_deterministic() {
    for id in [PolicyId::UnreferencedResolverEndpoint, PolicyId::UnusedPrivateHostedZone] {
        let valid = observation(id);
        let duplicates = assess_many(&[valid, valid]);
        assert_eq!(duplicates.len(), 1);
        assert_eq!(duplicates[0].decision, Decision::Match);

        let mut conflict = valid;
        conflict.evidence.region = Some(RegionId(99));
        for observations in [&[valid, conflict][..], &[conflict, valid][..]] {
            let results = assess_many(observations);
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].decision, Decision::Unknown);
            assert_eq!(results[0].unknown_reason, Some(UnknownReason::ConflictingEvidence));
            assert_no_savings(&results[0]);
        }

        let other_id = if id == PolicyId::UnreferencedResolverEndpoint {
            PolicyId::UnusedPrivateHostedZone
        } else {
            PolicyId::UnreferencedResolverEndpoint
        };
        let other = observation(other_id);
        assert_eq!(assess_many(&[valid, other]), assess_many(&[other, valid]));

        let before = assess_many(&[valid]);
        for (rejected, expected) in [
            (
                NetworkEvidence {
                    kind: None,
                    ..valid.evidence
                },
                UnknownReason::MissingRequiredField,
            ),
            (
                NetworkEvidence {
                    interval_ms: None,
                    ..valid.evidence
                },
                UnknownReason::MissingObservationInterval,
            ),
            (
                NetworkEvidence {
                    dependency_scope: None,
                    ..valid.evidence
                },
                UnknownReason::MissingDependencyScope,
            ),
        ] {
            assert_eq!(assess_many(&[valid]), before);
            let mut removed = valid;
            removed.evidence = rejected;
            let during = assess_many(&[removed]);
            assert_eq!(during.len(), 1);
            assert_eq!(during[0].decision, Decision::Unknown);
            assert_eq!(during[0].unknown_reason, Some(expected));
            assert_no_savings(&during[0]);
            assert_ne!(during, before);
            assert_eq!(assess_many(&[valid]), before);
        }

        let mut active = valid;
        active.evidence.signal = NetworkSignal::Active;
        assert_eq!(assess_many(&[valid]), before);
        let rejected = assess_many(&[active]);
        assert_eq!(rejected.len(), 1);
        assert_eq!(rejected[0].decision, Decision::NoMatch);
        assert_eq!(rejected[0].no_match_reason, Some(NoMatchReason::ActiveCounterexample));
        assert_no_savings(&rejected[0]);
        assert_eq!(assess_many(&[valid]), before);
    }
}

#[test]
fn preserves_160_independent_positive_near_miss_and_insufficient_controls() {
    let mut controls = 0;
    for id in [PolicyId::UnreferencedResolverEndpoint, PolicyId::UnusedPrivateHostedZone] {
        for control in 0..80 {
            let mut item = observation(id);
            item.evidence.subject = Some(SubjectId(1_000 + control));
            item.price = item.price.map(|mut price| {
                price.subject = item.evidence.subject.unwrap();
                price
            });
            match control {
                0..=11 => {
                    item.evidence.quantity_scaled = Some(
                        THRESHOLD_QUANTITY_SCALED + i128::from(control) * 1_000_000_000,
                    );
                    item.evidence.interval_ms = Some(LOOKBACK_MS + control);
                    item.price.as_mut().unwrap().interval_ms = LOOKBACK_MS + control;
                    let result = assess(&item);
                    assert_eq!(result.decision, Decision::Match, "control {id:?} {control}");
                    assert!(result.priced.is_some(), "control {id:?} {control}");
                }
                12 => {
                    item.price.as_mut().unwrap().rate = Rate::new(
                        Money::new(0, Currency::USD), Unit::Hours, PriceDate::new(2026, 1, 1).unwrap());
                    let result = assess(&item);
                    assert_eq!(result.decision, Decision::Match);
                    assert_eq!(result.priced.unwrap().amount.scaled_units(), 0);
                }
                13 => {
                    item.price = None;
                    let result = assess(&item);
                    assert_eq!(result.unpriced_reason, Some(UnpricedReason::MissingPrice));
                    assert_no_savings(&result);
                }
                14 => {
                    item.price.as_mut().unwrap().provenance = None;
                    let result = assess(&item);
                    assert_eq!(result.unpriced_reason, Some(UnpricedReason::MissingProvenance));
                    assert_no_savings(&result);
                }
                15 => {
                    item.evidence.signal = NetworkSignal::Active;
                    let result = assess(&item);
                    assert_eq!(result.no_match_reason, Some(NoMatchReason::ActiveCounterexample));
                    assert_no_savings(&result);
                }
                16 | 17 => {
                    item.evidence.signal = if control == 16 { NetworkSignal::Protected } else { NetworkSignal::Retained };
                    let result = assess(&item);
                    assert_eq!(result.decision, Decision::Excluded);
                    assert_eq!(result.remediation, Remediation::NoneBlocked);
                    assert_no_savings(&result);
                }
                18 => {
                    item.evidence.kind = Some(match id {
                        PolicyId::UnreferencedResolverEndpoint => NetworkKind::PrivateHostedZone,
                        PolicyId::UnusedPrivateHostedZone => NetworkKind::ResolverEndpoint,
                    });
                    assert_eq!(assess(&item).no_match_reason, Some(NoMatchReason::KindMismatch));
                }
                19 => {
                    item.evidence.source = Some(match id {
                        PolicyId::UnreferencedResolverEndpoint => AwsSource::Route53HostedZones,
                        PolicyId::UnusedPrivateHostedZone => AwsSource::Route53Resolver,
                    });
                    assert_eq!(assess(&item).no_match_reason, Some(NoMatchReason::SourceMismatch));
                }
                20 => {
                    item.evidence.quantity_scaled = Some(THRESHOLD_QUANTITY_SCALED - 1);
                    assert_eq!(assess(&item).no_match_reason, Some(NoMatchReason::BelowThreshold));
                }
                21 => {
                    item.evidence.interval_ms = Some(LOOKBACK_MS - 1);
                    assert_eq!(assess(&item).no_match_reason, Some(NoMatchReason::BelowThreshold));
                }
                22 => {
                    item.evidence.lookback_ms = Some(LOOKBACK_MS - 1);
                    assert_eq!(assess(&item).no_match_reason, Some(NoMatchReason::BelowThreshold));
                }
                23..=26 => {
                    let price = item.price.as_mut().unwrap();
                    match control {
                        23 => price.subject = SubjectId(999_999),
                        24 => price.interval_ms += 1,
                        25 => price.source = match id {
                            PolicyId::UnreferencedResolverEndpoint => AwsSource::Route53HostedZones,
                            PolicyId::UnusedPrivateHostedZone => AwsSource::Route53Resolver,
                        },
                        _ => price.rate = Rate::new(price.rate.amount(), Unit::GBMonth, price.rate.rate_date()),
                    }
                    let result = assess(&item);
                    assert_eq!(result.decision, Decision::Unknown);
                    assert_eq!(result.unknown_reason, Some(UnknownReason::ConflictingPrice));
                    assert_no_savings(&result);
                }
                27 => {
                    item.price.as_mut().unwrap().rate = Rate::new(
                        Money::new(-1, Currency::USD), Unit::Hours, PriceDate::new(2026, 1, 1).unwrap());
                    let result = assess(&item);
                    assert_eq!(result.unpriced_reason, Some(UnpricedReason::InvalidPrice));
                    assert_no_savings(&result);
                }
                28 => {
                    item.evidence.signal = NetworkSignal::Unknown;
                    assert_eq!(assess(&item).decision, Decision::Unknown);
                }
                29 => {
                    item.evidence.dependency_scope = Some(match id {
                        PolicyId::UnreferencedResolverEndpoint => DependencyScope::HostedZoneQueryLogsAndVpcAssociations,
                        PolicyId::UnusedPrivateHostedZone => DependencyScope::ResolverRuleAndVpcAssociations,
                    });
                    assert_eq!(assess(&item).unknown_reason, Some(UnknownReason::InvalidObservation));
                }
                30 => {
                    item.evidence.interval_ms = Some(0);
                    assert_eq!(assess(&item).unknown_reason, Some(UnknownReason::InvalidObservation));
                }
                31 => {
                    item.evidence.lookback_ms = Some(0);
                    assert_eq!(assess(&item).unknown_reason, Some(UnknownReason::InvalidObservation));
                }
                32 => {
                    item.evidence.quantity_scaled = Some(-1);
                    assert_eq!(assess(&item).unknown_reason, Some(UnknownReason::InvalidObservation));
                }
                33 => {
                    item.evidence.interval_ms = Some(LOOKBACK_MS + 1);
                    item.price.as_mut().unwrap().interval_ms = LOOKBACK_MS + 1;
                    assert_eq!(assess(&item).decision, Decision::Match);
                }
                34 => {
                    item.evidence.quantity_scaled = Some(THRESHOLD_QUANTITY_SCALED + 1);
                    assert_eq!(assess(&item).decision, Decision::Match);
                }
                35..=79 => {
                    let index = control - 35;
                    let variant = index / 9;
                    item.evidence.region = Some(RegionId(100 + variant));
                    item.evidence.observed_at_ms = Some(1_700_000_000_000 + variant);
                    let expected = match index % 9 {
                        0 => { item.evidence.kind = None; UnknownReason::MissingRequiredField }
                        1 => { item.evidence.subject = None; UnknownReason::MissingRequiredField }
                        2 => { item.evidence.source = None; UnknownReason::MissingRequiredField }
                        3 => { item.evidence.region = None; UnknownReason::MissingRequiredField }
                        4 => { item.evidence.observed_at_ms = None; UnknownReason::MissingRequiredField }
                        5 => { item.evidence.interval_ms = None; UnknownReason::MissingObservationInterval }
                        6 => { item.evidence.lookback_ms = None; UnknownReason::MissingObservationInterval }
                        7 => { item.evidence.dependency_scope = None; UnknownReason::MissingDependencyScope }
                        _ => { item.evidence.quantity_scaled = None; UnknownReason::MissingRequiredField }
                    };
                    let result = assess(&item);
                    assert_eq!(result.decision, Decision::Unknown, "control {id:?} {control}");
                    assert_eq!(result.unknown_reason, Some(expected), "control {id:?} {control}");
                    assert_no_savings(&result);
                }
                _ => unreachable!(),
            }
            controls += 1;
        }
    }
    assert_eq!(controls, 160);
}
