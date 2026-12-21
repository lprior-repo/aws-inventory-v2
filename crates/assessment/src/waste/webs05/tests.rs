//! Per-ID unit tests for the webs05 EBS retention checks.
//!
//! One test set per registered check ID: stopped-instance retention
//! (`STOPPED`) and unclaimed Kubernetes disk (`UNCLAIMED`). These mirror the
//! cargo-native core in the parent module; the verus spec layer is exercised
//! separately in specs/verus/proofAiwebs05.rs.
use super::*;

const STOPPED: CheckId = CheckId::StoppedInstanceRetention;
const UNCLAIMED: CheckId = CheckId::UnclaimedKubernetesDisk;

fn stopped_evidence(observed: i128) -> Evidence {
    Evidence {
        resource_kind: ResourceKind::EbsVolume,
        instance_state: Some(InstanceState::Stopped),
        claim_state: None,
        observation_window_days: Some(90),
        observed_days: Some(observed),
        dependency_scope_complete: Some(true),
        protected: false,
        retained: false,
        provisioned_gib: Some(100),
        priced_gib: Some(100),
        rate_micros_per_gib_month: Some(5_000),
        rate_currency: Some(RateCurrency::Usd),
        price_scope_complete: true,
    }
}

fn unclaimed_evidence(observed: i128) -> Evidence {
    Evidence {
        claim_state: Some(ClaimState::Released),
        instance_state: None,
        observation_window_days: Some(30),
        ..stopped_evidence(observed)
    }
}

fn unbound_evidence(observed: i128) -> Evidence {
    Evidence {
        claim_state: Some(ClaimState::Unbound),
        ..unclaimed_evidence(observed)
    }
}

// ---- happy paths: one priced ID per satisfied signal ----

#[test]
fn stopped_priced_when_proven_days_meet_threshold() {
    // 100 GiB @5,000 micros = 500,000 micros/month, 30 days proven.
    let o = classify(STOPPED, stopped_evidence(30));
    assert_eq!(
        o,
        Outcome::Match {
            check: STOPPED,
            observed_days: 30,
            component: Component::Priced {
                monthly_micros: 500_000
            },
        }
    );
}

#[test]
fn released_claim_priced_only_by_unclaimed_check() {
    let o = classify(UNCLAIMED, unclaimed_evidence(14));
    assert_eq!(
        o,
        Outcome::Match {
            check: UNCLAIMED,
            observed_days: 14,
            component: Component::Priced {
                monthly_micros: 500_000
            },
        }
    );
}

#[test]
fn unbound_claim_matches_unclaimed_check() {
    let o = classify(UNCLAIMED, unbound_evidence(20));
    assert!(matches!(
        o,
        Outcome::Match {
            check: UNCLAIMED,
            ..
        }
    ));
}

// ---- threshold exactness on both sides, per rule ----

#[test]
fn stopped_threshold_one_below_is_near_miss() {
    assert_eq!(
        classify(STOPPED, stopped_evidence(29)),
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
}

#[test]
fn stopped_threshold_exact_equality_matches() {
    assert!(matches!(
        classify(STOPPED, stopped_evidence(30)),
        Outcome::Match { .. }
    ));
}

#[test]
fn unclaimed_threshold_one_below_is_near_miss() {
    assert_eq!(
        classify(UNCLAIMED, unclaimed_evidence(13)),
        Outcome::NoMatch(Exclusion::BelowThreshold)
    );
}

#[test]
fn unclaimed_threshold_one_above_matches() {
    assert!(matches!(
        classify(UNCLAIMED, unclaimed_evidence(15)),
        Outcome::Match { .. }
    ));
}

// ---- hygiene flag alone never claims billing ----

#[test]
fn stopped_hygiene_flag_without_rates_is_explicitly_unpriced() {
    let ev = Evidence {
        provisioned_gib: None,
        priced_gib: None,
        rate_micros_per_gib_month: None,
        price_scope_complete: false,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingQuantity),
        }
    );
}

#[test]
fn incomplete_price_scope_is_explicitly_unpriced() {
    let ev = Evidence {
        price_scope_complete: false,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingPriceScope),
        }
    );
}

#[test]
fn non_usd_rate_stays_explicitly_unpriced() {
    let ev = Evidence {
        rate_currency: Some(RateCurrency::Other),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::UnsupportedCurrency),
        }
    );

    let ev = Evidence {
        rate_currency: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingCurrency),
        }
    );
}

#[test]
fn unresolved_rate_is_explicitly_unpriced_not_zero() {
    let ev = Evidence {
        rate_micros_per_gib_month: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::MissingRate),
        }
    );
}

#[test]
fn quantity_mismatch_never_prices_partial() {
    let ev = Evidence {
        priced_gib: Some(60),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::Match {
            check: STOPPED,
            observed_days: 40,
            component: Component::Unpriced(Unpriced::QuantityMismatch),
        }
    );
}

// ---- adverse: removed fields, windows and scope are unknown ----

#[test]
fn missing_instance_state_is_unknown_for_stopped_check() {
    let ev = Evidence {
        instance_state: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::MissingInstanceState)
    );
}

#[test]
fn missing_claim_state_is_unknown_for_unclaimed_check() {
    let ev = Evidence {
        claim_state: None,
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, ev),
        Outcome::NotAssessed(Unknown::MissingClaimState)
    );
}

#[test]
fn missing_window_is_unknown() {
    let ev = Evidence {
        observation_window_days: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::MissingObservationWindow)
    );
}

#[test]
fn missing_observations_are_unknown() {
    let ev = Evidence {
        observed_days: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::MissingObservations)
    );
}

#[test]
fn window_below_lookback_is_unknown() {
    let ev = Evidence {
        observation_window_days: Some(89),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::ShortLookback)
    );
    let ev = Evidence {
        observation_window_days: Some(29),
        ..unclaimed_evidence(14)
    };
    assert_eq!(
        classify(UNCLAIMED, ev),
        Outcome::NotAssessed(Unknown::ShortLookback)
    );
}

#[test]
fn missing_dependency_scope_is_unknown() {
    let ev = Evidence {
        dependency_scope_complete: None,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::MissingDependencyScope)
    );
}

#[test]
fn incomplete_dependency_scope_is_unknown() {
    let ev = Evidence {
        dependency_scope_complete: Some(false),
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, ev),
        Outcome::NotAssessed(Unknown::IncompleteDependencyScope)
    );
}

// ---- exclusions: no match, no guidance ----

#[test]
fn protection_blocks_cleanup_guidance() {
    let ev = Evidence {
        protected: true,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NoMatch(Exclusion::Protected)
    );
}

#[test]
fn retention_blocks_cleanup_guidance() {
    let ev = Evidence {
        retained: true,
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, ev),
        Outcome::NoMatch(Exclusion::Retained)
    );
}

#[test]
fn running_instance_is_active_counterexample() {
    let ev = Evidence {
        instance_state: Some(InstanceState::Running),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
}

#[test]
fn bound_claim_is_active_counterexample() {
    let ev = Evidence {
        claim_state: Some(ClaimState::Bound),
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, ev),
        Outcome::NoMatch(Exclusion::ActiveCounterexample)
    );
}

#[test]
fn adjacent_and_invalid_observations_fail_closed() {
    // Observations above the window are inconsistent, never trusted.
    let ev = Evidence {
        observation_window_days: Some(90),
        observed_days: Some(91),
        ..stopped_evidence(91)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::InconsistentObservation)
    );
    // Negative observations are invalid quantities.
    let ev = Evidence {
        observed_days: Some(-1),
        ..stopped_evidence(-1)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::InvalidQuantity)
    );
}

// ---- invalid pricing evidence is not a savings claim ----

#[test]
fn negative_quantity_is_invalid_not_priced() {
    let ev = Evidence {
        provisioned_gib: Some(-5),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::InvalidQuantity)
    );
}

#[test]
fn negative_rate_is_invalid_not_priced() {
    let ev = Evidence {
        rate_micros_per_gib_month: Some(-1),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::InvalidRate)
    );
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let ev = Evidence {
        provisioned_gib: Some(i128::MAX),
        priced_gib: Some(i128::MAX),
        rate_micros_per_gib_month: Some(i128::MAX),
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NotAssessed(Unknown::ArithmeticOverflow)
    );

    let ev = Evidence {
        provisioned_gib: Some(i128::MAX),
        priced_gib: Some(i128::MAX),
        rate_micros_per_gib_month: Some(i128::MAX),
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, ev),
        Outcome::NotAssessed(Unknown::ArithmeticOverflow)
    );
}

// ---- ID isolation and no double counting ----

#[test]
fn wrong_kind_never_matches_either_check() {
    let ev = Evidence {
        resource_kind: ResourceKind::Snapshot,
        ..stopped_evidence(40)
    };
    assert_eq!(
        classify(STOPPED, ev),
        Outcome::NoMatch(Exclusion::WrongKind)
    );
    let ev = Evidence {
        resource_kind: ResourceKind::Snapshot,
        ..unclaimed_evidence(20)
    };
    assert_eq!(
        classify(UNCLAIMED, ev),
        Outcome::NoMatch(Exclusion::WrongKind)
    );
}

#[test]
fn each_volume_matches_exactly_one_id() {
    let stopped = stopped_evidence(40);
    let a = classify(STOPPED, stopped);
    let b = classify(UNCLAIMED, stopped);
    assert!(matches!(
        a,
        Outcome::Match {
            check: CheckId::StoppedInstanceRetention,
            ..
        }
    ));
    // The stopped fixture carries no claim evidence: the other ID is
    // unknown, not a second match.
    assert_eq!(b, Outcome::NotAssessed(Unknown::MissingClaimState));
    let unclaimed = unclaimed_evidence(20);
    let a = classify(STOPPED, unclaimed);
    let b = classify(UNCLAIMED, unclaimed);
    assert_eq!(a, Outcome::NotAssessed(Unknown::MissingInstanceState));
    assert!(matches!(
        b,
        Outcome::Match {
            check: CheckId::UnclaimedKubernetesDisk,
            ..
        }
    ));
}

#[test]
fn duplicate_evidence_is_idempotent() {
    let ev = stopped_evidence(40);
    let first = classify(STOPPED, ev);
    let second = classify(STOPPED, ev);
    assert_eq!(first, second);
}

#[test]
fn rejected_case_after_success_leaves_no_stale_savings() {
    let first = classify(STOPPED, stopped_evidence(40));
    assert!(matches!(
        first,
        Outcome::Match {
            component: Component::Priced { .. },
            ..
        }
    ));
    let mut adverse = stopped_evidence(40);
    adverse.dependency_scope_complete = None;
    let second = classify(STOPPED, adverse);
    assert_eq!(
        second,
        Outcome::NotAssessed(Unknown::MissingDependencyScope)
    );
    let mut active = stopped_evidence(40);
    active.instance_state = Some(InstanceState::Running);
    let third = classify(STOPPED, active);
    assert_eq!(third, Outcome::NoMatch(Exclusion::ActiveCounterexample));
}

// ---- rule table and stable IDs ----

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::StoppedInstanceRetention.as_str(),
        "webs05.stopped_instance_retention"
    );
    assert_eq!(
        CheckId::UnclaimedKubernetesDisk.as_str(),
        "webs05.unclaimed_kubernetes_disk"
    );
}

#[test]
fn rule_table_describes_each_id() {
    assert_eq!(rule(STOPPED).threshold_days, 30);
    assert_eq!(rule(STOPPED).lookback_days, 90);
    assert_eq!(rule(STOPPED).unit, "GiB-month");
    assert_eq!(rule(UNCLAIMED).threshold_days, 14);
    assert_eq!(rule(UNCLAIMED).lookback_days, 30);
    assert_eq!(rule(UNCLAIMED).unit, "GiB-month");
    assert_eq!(RULES.len(), 2);
    assert_eq!(RULES[0].id, STOPPED.as_str());
    assert_eq!(RULES[1].id, UNCLAIMED.as_str());
    assert_ne!(RULES[0].id, RULES[1].id);
}
