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
    prices::p01::{Currency, Money, PriceDate, Rate, Unit},
    waste::wnetwork06::{
        AwsSource, Decision, DependencyScope, ExcludedReason, HOSTED_ZONE_LOOKBACK_MS,
        NetworkEvidence, NetworkKind, NetworkObservation, NetworkPrice, NetworkSignal,
        NoMatchReason, POLICIES, PolicyId, PriceProvenance, PricingUnit, RegionId, Remediation,
        SubjectId, UnknownReason, UnpricedReason, assess, assess_many, policy,
    },
};
use proptest::prelude::*;
use proptest::test_runner::Config as ProptestConfig;

const SUBJECT: SubjectId = SubjectId(42);
const REGION: RegionId = RegionId(7);
const RESOLVER_QUANTITY_SCALED: i128 = 1_000_000_000;
const RESOLVER_RATE_SCALED: i128 = 1_000_000_000;
const RESOLVER_AMOUNT_SCALED: i128 = 100_000_000;
type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

macro_rules! ensure {
    ($condition:expr, $($message:tt)+) => {{
        if !$condition {
            return Err(format!($($message)+).into());
        }
    }};
    ($condition:expr $(,)?) => {{
        if !$condition {
            return Err(format!("assertion failed: {}", stringify!($condition)).into());
        }
    }};
}

macro_rules! ensure_eq {
    ($actual:expr, $expected:expr, $($message:tt)+) => {{
        let actual = &$actual;
        let expected = &$expected;
        if actual != expected {
            return Err(format!($($message)+).into());
        }
    }};
    ($actual:expr, $expected:expr $(,)?) => {{
        let actual = &$actual;
        let expected = &$expected;
        if actual != expected {
            return Err(format!(
                "assertion failed: {:?} != {:?}",
                actual, expected
            )
            .into());
        }
    }};
}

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
        interval_ms: Some(match id {
            PolicyId::UnreferencedResolverEndpoint => 1,
            PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_LOOKBACK_MS,
        }),
        lookback_ms: match id {
            PolicyId::UnreferencedResolverEndpoint => None,
            PolicyId::UnusedPrivateHostedZone => Some(HOSTED_ZONE_LOOKBACK_MS),
        },
        dependency_scope: Some(dependency_scope),
        quantity_scaled: Some(match id {
            PolicyId::UnreferencedResolverEndpoint => RESOLVER_QUANTITY_SCALED,
            PolicyId::UnusedPrivateHostedZone => 0,
        }),
        signal: NetworkSignal::Candidate,
    }
}

fn price(observation: &NetworkObservation) -> TestResult<Option<NetworkPrice>> {
    if observation.policy_id == PolicyId::UnusedPrivateHostedZone {
        return Ok(None);
    }
    let evidence = observation.evidence;
    Ok(Some(NetworkPrice {
        subject: evidence.subject.ok_or("missing subject in test fixture")?,
        interval_ms: evidence
            .interval_ms
            .ok_or("missing interval in test fixture")?,
        source: evidence.source.ok_or("missing source in test fixture")?,
        provenance: Some(PriceProvenance::AwsPriceList),
        rate: Rate::new(
            Money::new(RESOLVER_RATE_SCALED, Currency::USD),
            Unit::Hours,
            PriceDate::new(2026, 1, 1)?,
        ),
    }))
}

fn observation(id: PolicyId) -> TestResult<NetworkObservation> {
    let mut result = NetworkObservation {
        policy_id: id,
        evidence: evidence(id),
        price: None,
    };
    result.price = price(&result)?;
    Ok(result)
}

fn ensure_no_savings(result: &inventory_assessment::waste::wnetwork06::Assessment) -> TestResult {
    ensure!(result.priced.is_none());
    Ok(())
}

fn price_mut(observation: &mut NetworkObservation) -> TestResult<&mut NetworkPrice> {
    observation
        .price
        .as_mut()
        .ok_or_else(|| "missing price in test fixture".into())
}

#[test]
fn isolated_examples_have_policy_bound_pricing() -> TestResult {
    let resolver = observation(PolicyId::UnreferencedResolverEndpoint)?;
    let zone = observation(PolicyId::UnusedPrivateHostedZone)?;
    let isolated = assess_many(&[resolver]);
    let [resolver_result] = isolated.as_slice() else {
        return Err("expected exactly one resolver assessment".into());
    };
    ensure_eq!(
        resolver_result.policy_id,
        PolicyId::UnreferencedResolverEndpoint
    );
    ensure_eq!(resolver_result.decision, Decision::Match);
    ensure!(resolver_result.priced.is_some());

    let isolated_zone = assess_many(&[zone]);
    let [zone_result] = isolated_zone.as_slice() else {
        return Err("expected exactly one hosted-zone assessment".into());
    };
    ensure_eq!(zone_result.policy_id, PolicyId::UnusedPrivateHostedZone);
    ensure_eq!(zone_result.decision, Decision::Match);
    ensure!(zone_result.evidence.is_some());
    ensure_eq!(zone_result.priced, None);
    ensure_eq!(
        zone_result.unpriced_reason,
        Some(UnpricedReason::MissingPrice)
    );

    let results = assess_many(&[resolver, zone]);
    ensure_eq!(results.len(), 2);
    let [resolver_result, zone_result] = results.as_slice() else {
        return Err("expected resolver and hosted-zone assessments".into());
    };
    ensure_eq!(
        resolver_result.policy_id,
        PolicyId::UnreferencedResolverEndpoint
    );
    ensure_eq!(resolver_result.decision, Decision::Match);
    ensure_eq!(resolver_result.subject, Some(SUBJECT));
    let priced = resolver_result
        .priced
        .ok_or("missing resolver priced component")?;
    ensure_eq!(priced.subject, SUBJECT);
    ensure_eq!(priced.interval_ms, 1);
    ensure_eq!(
        priced.source,
        resolver.evidence.source.ok_or("missing fixture source")?
    );
    ensure_eq!(priced.unit, Unit::Hours);
    ensure_eq!(priced.quantity_scaled, RESOLVER_QUANTITY_SCALED);
    ensure_eq!(priced.provenance, PriceProvenance::AwsPriceList);
    ensure_eq!(priced.amount.scaled_units(), RESOLVER_AMOUNT_SCALED);
    ensure_eq!(priced.amount.currency(), Currency::USD);
    ensure_eq!(zone_result.policy_id, PolicyId::UnusedPrivateHostedZone);
    ensure_eq!(zone_result.decision, Decision::Match);
    ensure!(zone_result.evidence.is_some());
    ensure!(zone_result.priced.is_none());
    ensure_eq!(
        zone_result.unpriced_reason,
        Some(UnpricedReason::MissingPrice)
    );

    let mut wrong_kind = resolver;
    wrong_kind.evidence.kind = Some(NetworkKind::PrivateHostedZone);
    let rejected = assess(&wrong_kind);
    ensure_eq!(rejected.decision, Decision::NoMatch);
    ensure_eq!(rejected.no_match_reason, Some(NoMatchReason::KindMismatch));
    ensure_no_savings(&rejected)?;
    Ok(())
}

#[test]
fn policy_table_binds_kind_source_units_lookback_and_remediation() -> TestResult {
    ensure_eq!(POLICIES.len(), 2);
    for id in [
        PolicyId::UnreferencedResolverEndpoint,
        PolicyId::UnusedPrivateHostedZone,
    ] {
        let policy = policy(id);
        ensure_eq!(policy.id, id);
        ensure_eq!(policy.unit, PricingUnit::Hours);
        ensure_eq!(policy.candidate_signal, NetworkSignal::Candidate);
        ensure_eq!(policy.protection_signal, NetworkSignal::Protected);
        ensure_eq!(policy.retention_signal, NetworkSignal::Retained);
        ensure_eq!(
            policy.required_lookback_ms,
            match id {
                PolicyId::UnreferencedResolverEndpoint => 0,
                PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_LOOKBACK_MS,
            }
        );
        let result = assess(&observation(id)?);
        let evidence = result.evidence.ok_or("missing positive evidence")?;
        ensure_eq!(evidence.kind, policy.kind);
        ensure_eq!(evidence.source, policy.source);
        ensure_eq!(evidence.dependency_scope, policy.dependency_scope);
        let expected_remediation = match id {
            PolicyId::UnreferencedResolverEndpoint => {
                Remediation::ReviewDependenciesThenRemoveEndpoint
            }
            PolicyId::UnusedPrivateHostedZone => {
                Remediation::ReviewDependenciesThenRemoveHostedZone
            }
        };
        ensure_eq!(result.remediation, expected_remediation);
    }
    Ok(())
}

#[test]
fn usage_quantity_and_protection_boundaries() -> TestResult {
    for id in [
        PolicyId::UnreferencedResolverEndpoint,
        PolicyId::UnusedPrivateHostedZone,
    ] {
        let mut zero_usage = observation(id)?;
        zero_usage.evidence.quantity_scaled = Some(0);
        ensure_eq!(assess(&zero_usage).decision, Decision::Match);

        let mut negative_usage = observation(id)?;
        negative_usage.evidence.quantity_scaled = Some(-1);
        ensure_eq!(
            assess(&negative_usage).unknown_reason,
            Some(UnknownReason::InvalidObservation)
        );

        let mut short = observation(id)?;
        short.evidence.interval_ms = Some(match id {
            PolicyId::UnreferencedResolverEndpoint => 0,
            PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_LOOKBACK_MS - 1,
        });
        ensure_eq!(assess(&short).decision, Decision::Unknown);
        ensure_no_savings(&assess(&short))?;

        for signal in [
            NetworkSignal::Protected,
            NetworkSignal::Retained,
            NetworkSignal::SharedDependency,
            NetworkSignal::DisasterRecovery,
        ] {
            let mut blocked = observation(id)?;
            blocked.evidence.signal = signal;
            let result = assess(&blocked);
            ensure_eq!(result.decision, Decision::Excluded);
            ensure_eq!(result.remediation, Remediation::NoneBlocked);
            ensure!(matches!(
                result.excluded_reason,
                Some(
                    ExcludedReason::Protection
                        | ExcludedReason::Retention
                        | ExcludedReason::SharedDependency
                        | ExcludedReason::DisasterRecovery
                )
            ));
            ensure_no_savings(&result)?;
        }
    }
    Ok(())
}

#[test]
fn hosted_zone_never_takes_an_hourly_quote() -> TestResult {
    let mut zone = observation(PolicyId::UnusedPrivateHostedZone)?;
    let evidence = zone.evidence;
    zone.price = Some(NetworkPrice {
        subject: evidence.subject.ok_or("missing subject in test fixture")?,
        interval_ms: evidence
            .interval_ms
            .ok_or("missing interval in test fixture")?,
        source: evidence.source.ok_or("missing source in test fixture")?,
        provenance: Some(PriceProvenance::AwsPriceList),
        rate: Rate::new(
            Money::new(RESOLVER_RATE_SCALED, Currency::USD),
            Unit::Hours,
            PriceDate::new(2026, 1, 1)?,
        ),
    });
    let result = assess(&zone);
    ensure_eq!(result.decision, Decision::Match);
    ensure_eq!(result.unpriced_reason, Some(UnpricedReason::MissingPrice));
    ensure_no_savings(&result)
}

#[test]
fn hosted_zone_price_must_bind_to_its_evidence() -> TestResult {
    for control in 0..4 {
        let mut item = observation(PolicyId::UnusedPrivateHostedZone)?;
        let evidence = item.evidence;
        item.price = Some(NetworkPrice {
            subject: evidence.subject.ok_or("missing subject in test fixture")?,
            interval_ms: evidence
                .interval_ms
                .ok_or("missing interval in test fixture")?,
            source: evidence.source.ok_or("missing source in test fixture")?,
            provenance: Some(PriceProvenance::AwsPriceList),
            rate: Rate::new(
                Money::new(RESOLVER_RATE_SCALED, Currency::USD),
                Unit::Hours,
                PriceDate::new(2026, 1, 1)?,
            ),
        });
        let price = price_mut(&mut item)?;
        match control {
            0 => price.subject = SubjectId(999_999),
            1 => price.interval_ms += 1,
            2 => price.source = AwsSource::Route53Resolver,
            _ => price.rate = Rate::new(price.rate.amount(), Unit::GBMonth, price.rate.rate_date()),
        }
        let result = assess(&item);
        ensure_eq!(result.decision, Decision::Unknown);
        ensure_eq!(result.unknown_reason, Some(UnknownReason::ConflictingPrice));
        ensure_no_savings(&result)?;
    }
    Ok(())
}

#[test]
fn zero_observation_time_is_unknown_for_each_policy() -> TestResult {
    for id in [
        PolicyId::UnreferencedResolverEndpoint,
        PolicyId::UnusedPrivateHostedZone,
    ] {
        let mut zero_time = observation(id)?;
        zero_time.evidence.observed_at_ms = Some(0);
        let rejected = assess(&zero_time);
        ensure_eq!(rejected.decision, Decision::Unknown);
        ensure_eq!(
            rejected.unknown_reason,
            Some(UnknownReason::InvalidObservation)
        );
        ensure_no_savings(&rejected)?;

        let recovered = assess(&observation(id)?);
        ensure_eq!(recovered.decision, Decision::Match);
    }
    Ok(())
}

#[test]
fn duplicates_conflicts_reordering_and_recovery_are_deterministic() -> TestResult {
    for id in [
        PolicyId::UnreferencedResolverEndpoint,
        PolicyId::UnusedPrivateHostedZone,
    ] {
        let valid = observation(id)?;
        let duplicates = assess_many(&[valid, valid]);
        let [duplicate] = duplicates.as_slice() else {
            return Err("expected one deduplicated assessment".into());
        };
        ensure_eq!(duplicate.decision, Decision::Match);

        let mut conflict = valid;
        conflict.evidence.region = Some(RegionId(99));
        for observations in [[valid, conflict], [conflict, valid]] {
            let results = assess_many(&observations);
            let [result] = results.as_slice() else {
                return Err("expected one conflicting assessment".into());
            };
            ensure_eq!(result.decision, Decision::Unknown);
            ensure_eq!(
                result.unknown_reason,
                Some(UnknownReason::ConflictingEvidence)
            );
            ensure_no_savings(result)?;
        }

        let other_id = if id == PolicyId::UnreferencedResolverEndpoint {
            PolicyId::UnusedPrivateHostedZone
        } else {
            PolicyId::UnreferencedResolverEndpoint
        };
        let other = observation(other_id)?;
        ensure_eq!(assess_many(&[valid, other]), assess_many(&[other, valid]));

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
            ensure_eq!(assess_many(&[valid]), before);
            let mut removed = valid;
            removed.evidence = rejected;
            let during = assess_many(&[removed]);
            let [result] = during.as_slice() else {
                return Err("expected one assessment after invalid evidence".into());
            };
            ensure_eq!(result.decision, Decision::Unknown);
            ensure_eq!(result.unknown_reason, Some(expected));
            ensure_no_savings(result)?;
            ensure!(
                during != before,
                "adverse assessment must differ from valid result"
            );
            ensure_eq!(assess_many(&[valid]), before);
        }

        let mut active = valid;
        active.evidence.signal = NetworkSignal::Active;
        ensure_eq!(assess_many(&[valid]), before);
        let rejected = assess_many(&[active]);
        let [result] = rejected.as_slice() else {
            return Err("expected one assessment after active evidence".into());
        };
        ensure_eq!(result.decision, Decision::NoMatch);
        ensure_eq!(
            result.no_match_reason,
            Some(NoMatchReason::DependencyObserved)
        );
        ensure_no_savings(result)?;
        ensure_eq!(assess_many(&[valid]), before);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA106_2026),
        ..ProptestConfig::default()
    })]
    #[test]
    fn public_batch_deduplicates_or_conflicts_per_policy_and_subject(
        resolver_variants in prop::collection::vec(0_u8..=1, 1..=8),
        hosted_zone_variants in prop::collection::vec(0_u8..=1, 1..=8),
    ) {
        let cases = [
            (
                PolicyId::UnreferencedResolverEndpoint,
                resolver_variants,
            ),
            (PolicyId::UnusedPrivateHostedZone, hosted_zone_variants),
        ];
        let mut observations = Vec::new();
        let mut has_conflict = Vec::new();
        for (id, variants) in cases {
            let conflict = variants.contains(&0) && variants.contains(&1);
            has_conflict.push(conflict);
            for variant in variants {
                let mut item = observation(id)
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                if variant == 1 {
                    item.evidence.region = Some(RegionId(99));
                }
                observations.push(item);
            }
        }

        let results = assess_many(&observations);
        prop_assert_eq!(results.len(), 2);
        for (id, has_conflict) in [
            PolicyId::UnreferencedResolverEndpoint,
            PolicyId::UnusedPrivateHostedZone,
        ]
        .into_iter()
        .zip(has_conflict)
        {
            let Some(result) = results.iter().find(|result| result.policy_id == id) else {
                return Err(TestCaseError::fail(format!("missing result for {id:?}")));
            };
            prop_assert_eq!(result.subject, Some(SUBJECT));
            if has_conflict {
                prop_assert_eq!(result.decision, Decision::Unknown);
                prop_assert_eq!(
                    result.unknown_reason,
                    Some(UnknownReason::ConflictingEvidence)
                );
                prop_assert!(result.priced.is_none());
            } else {
                prop_assert_eq!(result.decision, Decision::Match);
                let expected_quantity = match id {
                    PolicyId::UnreferencedResolverEndpoint => RESOLVER_QUANTITY_SCALED,
                    PolicyId::UnusedPrivateHostedZone => 0,
                };
                prop_assert_eq!(
                    result.evidence.map(|evidence| evidence.quantity_scaled),
                    Some(expected_quantity)
                );
                if id == PolicyId::UnreferencedResolverEndpoint {
                    prop_assert_eq!(
                        result.priced.map(|priced| priced.amount.scaled_units()),
                        Some(RESOLVER_AMOUNT_SCALED),
                    );
                } else {
                    prop_assert!(result.priced.is_none());
                    prop_assert_eq!(result.unpriced_reason, Some(UnpricedReason::MissingPrice));
                }
            }
        }

        observations.reverse();
        prop_assert_eq!(assess_many(&observations), results);
    }
}

#[test]
fn cost_and_usage_report_quote_is_not_published() -> TestResult {
    let mut item = observation(PolicyId::UnreferencedResolverEndpoint)?;
    price_mut(&mut item)?.provenance = Some(PriceProvenance::CostAndUsageReport);
    let result = assess(&item);
    ensure_eq!(result.decision, Decision::Match);
    ensure!(
        result.evidence.is_some(),
        "matched evidence must be retained"
    );
    ensure_eq!(
        result.unpriced_reason,
        Some(UnpricedReason::UnadmittedProvenance)
    );
    ensure_no_savings(&result)?;
    Ok(())
}

#[test]
fn hosted_zone_without_associations_or_queries_still_matches() -> TestResult {
    let mut item = observation(PolicyId::UnusedPrivateHostedZone)?;
    item.evidence.quantity_scaled = Some(0);
    let result = assess(&item);
    ensure_eq!(result.decision, Decision::Match);
    ensure_eq!(result.unpriced_reason, Some(UnpricedReason::MissingPrice));
    Ok(())
}

#[test]
fn hosted_zone_with_one_association_or_query_is_not_a_match() -> TestResult {
    let mut item = observation(PolicyId::UnusedPrivateHostedZone)?;
    item.evidence.quantity_scaled = Some(1);
    let result = assess(&item);
    ensure_eq!(result.decision, Decision::NoMatch);
    ensure_eq!(
        result.no_match_reason,
        Some(NoMatchReason::DependencyObserved)
    );
    ensure_no_savings(&result)?;
    Ok(())
}

#[test]
fn preserves_160_independent_positive_near_miss_and_insufficient_controls() -> TestResult {
    let mut controls = 0;
    for id in [
        PolicyId::UnreferencedResolverEndpoint,
        PolicyId::UnusedPrivateHostedZone,
    ] {
        for control in 0..80 {
            let mut item = observation(id)?;
            item.evidence.subject = Some(SubjectId(1_000 + control));
            let subject = item.evidence.subject.ok_or("missing fixture subject")?;
            item.price = item.price.map(|mut price| {
                price.subject = subject;
                price
            });
            match control {
                0..=11 => {
                    let interval = match id {
                        PolicyId::UnreferencedResolverEndpoint => 1 + control,
                        PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_LOOKBACK_MS + control,
                    };
                    item.evidence.interval_ms = Some(interval);
                    if let Some(price) = item.price.as_mut() {
                        price.interval_ms = interval;
                    }
                    if id == PolicyId::UnusedPrivateHostedZone {
                        item.evidence.quantity_scaled = Some(0);
                        let result = assess(&item);
                        ensure_eq!(result.decision, Decision::Match, "control {id:?} {control}");
                        ensure_eq!(
                            result.unpriced_reason,
                            Some(UnpricedReason::MissingPrice),
                            "control {id:?} {control}"
                        );
                        ensure_no_savings(&result)?;

                        item.evidence.quantity_scaled = Some(1 + i128::from(control));
                        let in_use = assess(&item);
                        ensure_eq!(
                            in_use.decision,
                            Decision::NoMatch,
                            "control {id:?} {control}"
                        );
                        ensure_eq!(
                            in_use.no_match_reason,
                            Some(NoMatchReason::DependencyObserved),
                            "control {id:?} {control}"
                        );
                        ensure_no_savings(&in_use)?;
                    } else {
                        item.evidence.quantity_scaled =
                            Some(RESOLVER_QUANTITY_SCALED + i128::from(control) * 1_000_000_000);
                        let result = assess(&item);
                        ensure_eq!(result.decision, Decision::Match, "control {id:?} {control}");
                        ensure!(result.priced.is_some(), "control {id:?} {control}");
                    }
                }
                12 => {
                    if id == PolicyId::UnreferencedResolverEndpoint {
                        price_mut(&mut item)?.rate = Rate::new(
                            Money::new(0, Currency::USD),
                            Unit::Hours,
                            PriceDate::new(2026, 1, 1)?,
                        );
                        let result = assess(&item);
                        ensure_eq!(result.decision, Decision::Match);
                        ensure_eq!(
                            result
                                .priced
                                .ok_or("missing zero-price result")?
                                .amount
                                .scaled_units(),
                            0
                        );
                    } else {
                        ensure_eq!(
                            assess(&item).unpriced_reason,
                            Some(UnpricedReason::MissingPrice)
                        );
                    }
                }
                13 => {
                    item.price = None;
                    let result = assess(&item);
                    ensure_eq!(result.unpriced_reason, Some(UnpricedReason::MissingPrice));
                    ensure_no_savings(&result)?;
                }
                14 => {
                    if id == PolicyId::UnreferencedResolverEndpoint {
                        price_mut(&mut item)?.provenance = None;
                        let result = assess(&item);
                        ensure_eq!(
                            result.unpriced_reason,
                            Some(UnpricedReason::MissingProvenance)
                        );
                        ensure_no_savings(&result)?;
                    } else {
                        ensure_eq!(
                            assess(&item).unpriced_reason,
                            Some(UnpricedReason::MissingPrice)
                        );
                    }
                }
                15 => {
                    item.evidence.signal = NetworkSignal::Active;
                    let result = assess(&item);
                    ensure_eq!(
                        result.no_match_reason,
                        Some(NoMatchReason::DependencyObserved)
                    );
                    ensure_no_savings(&result)?;
                }
                16 | 17 => {
                    item.evidence.signal = if control == 16 {
                        NetworkSignal::Protected
                    } else {
                        NetworkSignal::Retained
                    };
                    let result = assess(&item);
                    ensure_eq!(result.decision, Decision::Excluded);
                    ensure_eq!(result.remediation, Remediation::NoneBlocked);
                    ensure_no_savings(&result)?;
                }
                18 => {
                    item.evidence.kind = Some(match id {
                        PolicyId::UnreferencedResolverEndpoint => NetworkKind::PrivateHostedZone,
                        PolicyId::UnusedPrivateHostedZone => NetworkKind::ResolverEndpoint,
                    });
                    ensure_eq!(
                        assess(&item).no_match_reason,
                        Some(NoMatchReason::KindMismatch)
                    );
                }
                19 => {
                    item.evidence.source = Some(match id {
                        PolicyId::UnreferencedResolverEndpoint => AwsSource::Route53HostedZones,
                        PolicyId::UnusedPrivateHostedZone => AwsSource::Route53Resolver,
                    });
                    ensure_eq!(
                        assess(&item).no_match_reason,
                        Some(NoMatchReason::SourceMismatch)
                    );
                }
                20 => {
                    item.evidence.quantity_scaled = Some(0);
                    ensure_eq!(assess(&item).decision, Decision::Match);
                }
                21 => {
                    item.evidence.interval_ms = Some(0);
                    ensure_eq!(
                        assess(&item).unknown_reason,
                        Some(UnknownReason::InvalidObservation)
                    );
                }
                22 => {
                    item.evidence.lookback_ms = Some(0);
                    if id == PolicyId::UnreferencedResolverEndpoint {
                        ensure_eq!(assess(&item).decision, Decision::Match);
                    } else {
                        ensure_eq!(assess(&item).decision, Decision::Unknown);
                    }
                }
                23..=26 => {
                    if item.price.is_some() {
                        let price = price_mut(&mut item)?;
                        match control {
                            23 => price.subject = SubjectId(999_999),
                            24 => price.interval_ms += 1,
                            25 => price.source = AwsSource::Route53HostedZones,
                            _ => {
                                price.rate = Rate::new(
                                    price.rate.amount(),
                                    Unit::GBMonth,
                                    price.rate.rate_date(),
                                )
                            }
                        }
                        let result = assess(&item);
                        ensure_eq!(result.decision, Decision::Unknown);
                        ensure_eq!(result.unknown_reason, Some(UnknownReason::ConflictingPrice));
                        ensure_no_savings(&result)?;
                    } else {
                        let result = assess(&item);
                        ensure_eq!(result.decision, Decision::Match);
                        ensure_eq!(result.unpriced_reason, Some(UnpricedReason::MissingPrice));
                    }
                }
                27 => {
                    if item.price.is_some() {
                        price_mut(&mut item)?.rate = Rate::new(
                            Money::new(-1, Currency::USD),
                            Unit::Hours,
                            PriceDate::new(2026, 1, 1)?,
                        );
                        let result = assess(&item);
                        ensure_eq!(result.unpriced_reason, Some(UnpricedReason::InvalidPrice));
                        ensure_no_savings(&result)?;
                    } else {
                        ensure_eq!(
                            assess(&item).unpriced_reason,
                            Some(UnpricedReason::MissingPrice)
                        );
                    }
                }
                28 => {
                    item.evidence.signal = NetworkSignal::Unknown;
                    ensure_eq!(assess(&item).decision, Decision::Unknown);
                }
                29 => {
                    item.evidence.dependency_scope = Some(match id {
                        PolicyId::UnreferencedResolverEndpoint => {
                            DependencyScope::HostedZoneQueryLogsAndVpcAssociations
                        }
                        PolicyId::UnusedPrivateHostedZone => {
                            DependencyScope::ResolverRuleAndVpcAssociations
                        }
                    });
                    ensure_eq!(
                        assess(&item).unknown_reason,
                        Some(UnknownReason::InvalidObservation)
                    );
                }
                30 => {
                    item.evidence.interval_ms = Some(0);
                    ensure_eq!(
                        assess(&item).unknown_reason,
                        Some(UnknownReason::InvalidObservation)
                    );
                }
                31 => {
                    item.evidence.lookback_ms = Some(0);
                    if id == PolicyId::UnreferencedResolverEndpoint {
                        ensure_eq!(assess(&item).decision, Decision::Match);
                    } else {
                        ensure_eq!(assess(&item).decision, Decision::Unknown);
                    }
                }
                32 => {
                    item.evidence.quantity_scaled = Some(-1);
                    ensure_eq!(
                        assess(&item).unknown_reason,
                        Some(UnknownReason::InvalidObservation)
                    );
                }
                33 => {
                    let interval = match id {
                        PolicyId::UnreferencedResolverEndpoint => 2,
                        PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_LOOKBACK_MS + 1,
                    };
                    item.evidence.interval_ms = Some(interval);
                    if let Some(price) = item.price.as_mut() {
                        price.interval_ms = interval;
                    }
                    ensure_eq!(assess(&item).decision, Decision::Match);
                }
                34 => {
                    item.evidence.quantity_scaled = Some(0);
                    ensure_eq!(assess(&item).decision, Decision::Match);
                }
                35..=79 => {
                    let index = control - 35;
                    let variant = index / 9;
                    item.evidence.region = Some(RegionId(100 + variant));
                    item.evidence.observed_at_ms = Some(1_700_000_000_000 + variant);
                    let expected = match index % 9 {
                        0 => {
                            item.evidence.kind = None;
                            UnknownReason::MissingRequiredField
                        }
                        1 => {
                            item.evidence.subject = None;
                            UnknownReason::MissingRequiredField
                        }
                        2 => {
                            item.evidence.source = None;
                            UnknownReason::MissingRequiredField
                        }
                        3 => {
                            item.evidence.region = None;
                            UnknownReason::MissingRequiredField
                        }
                        4 => {
                            item.evidence.observed_at_ms = None;
                            UnknownReason::MissingRequiredField
                        }
                        5 => {
                            item.evidence.interval_ms = None;
                            UnknownReason::MissingObservationInterval
                        }
                        6 => {
                            if id == PolicyId::UnusedPrivateHostedZone {
                                item.evidence.lookback_ms = None;
                            } else {
                                item.evidence.interval_ms = None;
                            }
                            UnknownReason::MissingObservationInterval
                        }
                        7 => {
                            item.evidence.dependency_scope = None;
                            UnknownReason::MissingDependencyScope
                        }
                        _ => {
                            item.evidence.quantity_scaled = None;
                            UnknownReason::MissingRequiredField
                        }
                    };
                    let result = assess(&item);
                    ensure_eq!(
                        result.decision,
                        Decision::Unknown,
                        "control {id:?} {control}"
                    );
                    ensure_eq!(
                        result.unknown_reason,
                        Some(expected),
                        "control {id:?} {control}"
                    );
                    ensure_no_savings(&result)?;
                }
                _ => return Err(format!("unsupported control {control}").into()),
            }
            controls += 1;
        }
    }
    ensure_eq!(controls, 160);
    Ok(())
}
