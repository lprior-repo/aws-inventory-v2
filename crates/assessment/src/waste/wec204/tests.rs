use super::*;
use crate::evidence::fact::EvidenceReference;

fn cfg() -> Wec204Config {
    Wec204Config {
        expiry_horizon_days: 30,
        savings_threshold_cents: 250,
        required_lookback_days: 14,
        idle_utilization_threshold_percent: 5,
    }
}

fn observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(14),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

fn reserved() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        end_days_away: Some(10),
        instance_count: 2,
        reserved_monthly_cents: Some(100),
        on_demand_monthly_cents: Some(300),
        hours_used_over_lookback: None,
        utilization_percent: None,
        utilization_lookback_days: None,
        host_monthly_cents: None,
        observation: observation(),
        exclusion: None,
    }
}

fn host() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::DedicatedHost,
        end_days_away: None,
        instance_count: 1,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: Some(0),
        utilization_percent: Some(0),
        utilization_lookback_days: Some(14),
        host_monthly_cents: Some(500),
        observation: observation(),
        exclusion: None,
    }
}

fn assert_unpriced(classified: &ClassifiedResource<'_>, expected: UnpricedReason) {
    match classified.publish() {
        Publication::Unpriced(unpriced) => {
            assert_eq!(unpriced.reason(), expected);
            assert_eq!(unpriced.subject(), classified.subject());
            assert_eq!(unpriced.period(), classified.period());
            assert_eq!(unpriced.check(), classified.check());
            assert_eq!(unpriced.evidence(), classified.evidence());
            assert_eq!(
                unpriced.evidence_reference(),
                classified.evidence_reference()
            );
        }
        Publication::Priced(row) => panic!("unexpected priced row: {row:?}"),
    }
}

#[test]
fn policy_table_has_separate_complete_stable_ids() {
    assert_eq!(POLICY_TABLE.len(), 2);
    assert_eq!(
        POLICY_TABLE[0].check.as_str(),
        "wec204.expiring_reserved_capacity"
    );
    assert_eq!(POLICY_TABLE[1].check.as_str(), "wec204.idle_dedicated_host");
    for policy in POLICY_TABLE {
        assert!(!policy.eligible_kind.is_empty());
        assert!(!policy.aws_source.is_empty());
        assert!(!policy.evidenced_signal.is_empty());
        assert!(!policy.signal_units.is_empty());
        assert!(!policy.amount_units.is_empty());
        assert!(!policy.remediation.is_empty());
        assert!(policy.threshold_cents > 0);
        assert!(policy.lookback_days > 0);
        assert_eq!(
            policy.exclusions,
            [Exclusion::Protection, Exclusion::Retention]
        );
        assert_eq!(policy.check.policy().check, policy.check);
    }
    assert_eq!(
        POLICY_TABLE[0].aws_source,
        RESERVED_CAPACITY_EVIDENCE_SOURCE
    );
    assert_eq!(
        POLICY_TABLE[1].aws_source,
        IDLE_DEDICATED_HOST_EVIDENCE_SOURCE
    );
}

#[test]
fn deployed_signals_preserve_identity_but_do_not_claim_unbound_savings() {
    let reserved_classified = ClassifiedResource::new(
        b"reservation-1",
        41,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    );
    assert_eq!(
        reserved_classified.classification(),
        Classification::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_unpriced(
        &reserved_classified,
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, reserved(), cfg()),
        Classification::NotEligible,
    );

    let host_classified = ClassifiedResource::new(
        b"host-1",
        42,
        CheckId::IdleDedicatedHost,
        host(),
        EvidenceReference::from_bytes([8; 32]),
        cfg(),
    );
    assert_eq!(
        host_classified.classification(),
        Classification::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_unpriced(
        &host_classified,
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, host(), cfg()),
        Classification::NotEligible,
    );
}

#[test]
fn removed_required_fields_are_unknown_with_explicit_unpriced_reasons() {
    let cases = [
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: None,
                    dependency_scope: Some(DependencyScope::AccountRegion),
                },
                ..reserved()
            },
            NotAssessedReason::MissingObservation,
        ),
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(14),
                    dependency_scope: None,
                },
                ..reserved()
            },
            NotAssessedReason::MissingDependencyScope,
        ),
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                end_days_away: None,
                ..reserved()
            },
            NotAssessedReason::MissingSignal,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: None,
                    dependency_scope: Some(DependencyScope::AccountRegion),
                },
                ..host()
            },
            NotAssessedReason::MissingObservation,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(14),
                    dependency_scope: None,
                },
                ..host()
            },
            NotAssessedReason::MissingDependencyScope,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                hours_used_over_lookback: None,
                ..host()
            },
            NotAssessedReason::MissingSignal,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                utilization_percent: None,
                ..host()
            },
            NotAssessedReason::MissingSignal,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                utilization_lookback_days: None,
                ..host()
            },
            NotAssessedReason::MissingSignal,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                utilization_lookback_days: Some(13),
                ..host()
            },
            NotAssessedReason::MismatchedObservationWindow,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                host_monthly_cents: None,
                ..host()
            },
            NotAssessedReason::UnpricedCost,
        ),
    ];
    for (index, (check, evidence, reason)) in cases.into_iter().enumerate() {
        let classified = ClassifiedResource::new(
            b"missing",
            index as u64,
            check,
            evidence,
            EvidenceReference::from_bytes([7; 32]),
            cfg(),
        );
        assert_eq!(
            classified.classification(),
            Classification::NotAssessed(reason),
            "control {index}",
        );
        assert_unpriced(&classified, UnpricedReason::NotAssessed(reason));
    }
}

#[test]
fn partial_or_invalid_observations_never_become_negative_or_zero() {
    let short = Wec204Evidence {
        observation: ObservationEvidence {
            lookback_days: Some(13),
            ..observation()
        },
        ..reserved()
    };
    let negative = Wec204Evidence {
        observation: ObservationEvidence {
            lookback_days: Some(-1),
            ..observation()
        },
        ..reserved()
    };
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, short, cfg()),
        Classification::NotAssessed(NotAssessedReason::ShortObservationWindow),
    );
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, negative, cfg()),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
    for invalid in [
        Wec204Config {
            required_lookback_days: -1,
            ..cfg()
        },
        Wec204Config {
            expiry_horizon_days: -1,
            ..cfg()
        },
        Wec204Config {
            savings_threshold_cents: 0,
            ..cfg()
        },
        Wec204Config {
            savings_threshold_cents: -1,
            ..cfg()
        },
        Wec204Config {
            idle_utilization_threshold_percent: -1,
            ..cfg()
        },
        Wec204Config {
            idle_utilization_threshold_percent: 101,
            ..cfg()
        },
    ] {
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, reserved(), invalid),
            Classification::NotAssessed(NotAssessedReason::InvalidConfig),
        );
    }
}

#[test]
fn active_counterexamples_and_adjacent_invalid_values_do_not_match() {
    for hours in [1, 2, 14, i128::MAX] {
        let active = Wec204Evidence {
            hours_used_over_lookback: Some(hours),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, active, cfg()),
            Classification::NotEligible,
        );
    }
    for hours in [-1, i128::MIN] {
        let invalid = Wec204Evidence {
            hours_used_over_lookback: Some(hours),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, invalid, cfg()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        );
    }
    for utilization in [6, 100, i128::MAX] {
        let active = Wec204Evidence {
            utilization_percent: Some(utilization),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, active, cfg()),
            if utilization <= 100 {
                Classification::NotEligible
            } else {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            },
        );
    }
    let threshold = Wec204Evidence {
        utilization_percent: Some(5),
        ..host()
    };
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, threshold, cfg()),
        Classification::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    for utilization in [-1, i128::MIN] {
        let invalid = Wec204Evidence {
            utilization_percent: Some(utilization),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, invalid, cfg()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        );
    }
    let horizon = Wec204Evidence {
        end_days_away: Some(30),
        ..reserved()
    };
    let horizon_classified = ClassifiedResource::new(
        b"reservation-at-horizon",
        104,
        CheckId::ExpiringReservedCapacity,
        horizon,
        EvidenceReference::from_bytes([104; 32]),
        cfg(),
    );
    assert_eq!(
        horizon_classified.classification(),
        Classification::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_unpriced(
        &horizon_classified,
        UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, horizon, cfg()),
        Classification::NotAssessed(NotAssessedReason::UnpricedCost),
    );
    for days in [31, 32, i128::MAX] {
        let active = Wec204Evidence {
            end_days_away: Some(days),
            ..reserved()
        };
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, active, cfg()),
            Classification::NotEligible,
        );
    }
    for days in [-1, i128::MIN] {
        let invalid = Wec204Evidence {
            end_days_away: Some(days),
            ..reserved()
        };
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, invalid, cfg()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        );
    }
    for check in [
        CheckId::ExpiringReservedCapacity,
        CheckId::IdleDedicatedHost,
    ] {
        let base = if check == CheckId::ExpiringReservedCapacity {
            reserved()
        } else {
            host()
        };
        let no_instances = Wec204Evidence {
            instance_count: 0,
            ..base
        };
        assert_eq!(
            classify(check, no_instances, cfg()),
            Classification::NotEligible
        );
        for count in [-1, i128::MIN] {
            let invalid_count = Wec204Evidence {
                instance_count: count,
                ..base
            };
            assert_eq!(
                classify(check, invalid_count, cfg()),
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
            );
        }
    }
}

#[test]
fn every_matching_signal_stays_unpriced_regardless_of_unbound_cost_values() {
    let threshold_cases = [0, 249, 250, 251, i128::MAX];
    for (reserved_rate, on_demand_rate) in
        threshold_cases
            .into_iter()
            .zip([0, 249, 250, 251, i128::MAX])
    {
        let evidence = Wec204Evidence {
            reserved_monthly_cents: Some(reserved_rate),
            on_demand_monthly_cents: Some(on_demand_rate),
            ..reserved()
        };
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, evidence, cfg()),
            Classification::NotAssessed(NotAssessedReason::UnpricedCost),
        );
    }
    for host_rate in [0, 249, 250, 251, i128::MAX] {
        let evidence = Wec204Evidence {
            host_monthly_cents: Some(host_rate),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, evidence, cfg()),
            Classification::NotAssessed(NotAssessedReason::UnpricedCost),
        );
    }
    let missing_reservation_price = Wec204Evidence {
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        ..reserved()
    };
    let missing_host_price = Wec204Evidence {
        host_monthly_cents: None,
        ..host()
    };
    for (check, unpriced, recovered) in [
        (
            CheckId::ExpiringReservedCapacity,
            missing_reservation_price,
            Wec204Evidence {
                reserved_monthly_cents: Some(1),
                on_demand_monthly_cents: Some(2),
                ..missing_reservation_price
            },
        ),
        (
            CheckId::IdleDedicatedHost,
            missing_host_price,
            Wec204Evidence {
                host_monthly_cents: Some(i128::MAX),
                ..missing_host_price
            },
        ),
    ] {
        assert_eq!(
            classify(check, unpriced, cfg()),
            Classification::NotAssessed(NotAssessedReason::UnpricedCost),
        );
        assert_eq!(
            classify(check, recovered, cfg()),
            Classification::NotAssessed(NotAssessedReason::UnpricedCost),
            "restoring an unbound legacy scalar does not establish price authority",
        );
    }
}

#[test]
fn protection_and_retention_block_cleanup_guidance_for_both_ids() {
    for exclusion in [Exclusion::Protection, Exclusion::Retention] {
        let protected = Wec204Evidence {
            exclusion: Some(exclusion),
            ..reserved()
        };
        let retained = Wec204Evidence {
            exclusion: Some(exclusion),
            ..host()
        };
        let reserved = ClassifiedResource::new(
            b"reserved-exclusion",
            50,
            CheckId::ExpiringReservedCapacity,
            protected,
            EvidenceReference::from_bytes([7; 32]),
            cfg(),
        );
        let host = ClassifiedResource::new(
            b"host-exclusion",
            51,
            CheckId::IdleDedicatedHost,
            retained,
            EvidenceReference::from_bytes([7; 32]),
            cfg(),
        );
        assert_eq!(
            reserved.classification(),
            Classification::Excluded(exclusion)
        );
        assert_eq!(host.classification(), Classification::Excluded(exclusion));
        assert_unpriced(&reserved, UnpricedReason::Excluded(exclusion));
        assert_unpriced(&host, UnpricedReason::Excluded(exclusion));
    }
}

#[test]
fn adverse_and_forged_price_values_never_publish_savings() {
    for forged in [-1, 0, 1, 250, i128::MAX] {
        let reservation = Wec204Evidence {
            reserved_monthly_cents: Some(forged),
            on_demand_monthly_cents: Some(i128::MAX),
            ..reserved()
        };
        let host_evidence = Wec204Evidence {
            host_monthly_cents: Some(forged),
            ..host()
        };
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, reservation, cfg()),
            Classification::NotAssessed(NotAssessedReason::UnpricedCost),
        );
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, host_evidence, cfg()),
            Classification::NotAssessed(NotAssessedReason::UnpricedCost),
        );
    }
}

#[test]
fn duplicate_evidence_is_one_item_and_conflicts_publish_nothing() {
    let valid = ClassifiedResource::new(
        b"duplicate",
        60,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    let accepted = intake_publications(&[valid, valid]).expect("exact retry dedupes");
    assert_eq!(accepted, vec![valid]);
    let other_reference = ClassifiedResource::new(
        b"duplicate",
        60,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        EvidenceReference::from_bytes([8; 32]),
        cfg(),
    )
    .publish();
    assert_eq!(
        intake_publications(&[valid, other_reference]),
        Err(IntakeError::ConflictingPublication),
    );

    let missing = ClassifiedResource::new(
        b"duplicate",
        60,
        CheckId::ExpiringReservedCapacity,
        Wec204Evidence {
            end_days_away: None,
            ..reserved()
        },
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    assert_eq!(
        intake_publications(&[valid, missing]),
        Err(IntakeError::ConflictingPublication),
    );
    assert_eq!(
        intake_publications(&[valid]).expect("valid first case"),
        vec![valid]
    );

    let other_period = ClassifiedResource::new(
        b"duplicate",
        61,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    let accepted_periods = intake_publications(&[valid, other_period])
        .expect("distinct observation periods remain distinct");
    assert_eq!(accepted_periods, vec![valid, other_period]);
    for (publication, period) in accepted_periods.iter().zip([60, 61]) {
        let Publication::Unpriced(row) = publication else {
            panic!("unbound price evidence became a priced publication");
        };
        assert_eq!(row.subject(), b"duplicate");
        assert_eq!(row.period(), period);
        assert_eq!(row.check(), CheckId::ExpiringReservedCapacity);
        assert_eq!(
            row.reason(),
            UnpricedReason::NotAssessed(NotAssessedReason::UnpricedCost)
        );
    }

    let other_id = ClassifiedResource::new(
        b"duplicate",
        60,
        CheckId::IdleDedicatedHost,
        host(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    assert_eq!(
        intake_publications(&[valid, other_id])
            .expect("distinct IDs")
            .len(),
        2
    );

    let host = ClassifiedResource::new(
        b"duplicate-host",
        62,
        CheckId::IdleDedicatedHost,
        host(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    )
    .publish();
    assert_eq!(
        intake_publications(&[host, host]).expect("host retry dedupes"),
        vec![host]
    );
}

#[test]
fn missing_resource_identity_is_unknown_and_unpriced_for_both_ids() {
    for (check, evidence) in [
        (CheckId::ExpiringReservedCapacity, reserved()),
        (CheckId::IdleDedicatedHost, host()),
    ] {
        let classified = ClassifiedResource::new(
            b"",
            63,
            check,
            evidence,
            EvidenceReference::from_bytes([7; 32]),
            cfg(),
        );
        assert_eq!(
            classified.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingResourceIdentity),
        );
        assert_unpriced(
            &classified,
            UnpricedReason::NotAssessed(NotAssessedReason::MissingResourceIdentity),
        );
    }
}
