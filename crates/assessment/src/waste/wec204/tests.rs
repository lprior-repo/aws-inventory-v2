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
    assert_ne!(
        POLICY_TABLE[0].check.as_str(),
        POLICY_TABLE[1].check.as_str()
    );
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
    assert!(
        POLICY_TABLE[0]
            .aws_source
            .contains("DescribeReservedInstances")
    );
    assert!(
        POLICY_TABLE[1]
            .aws_source
            .contains("DescribeDedicatedHosts")
    );
    assert!(POLICY_TABLE[1].aws_source.contains("CloudWatch"));
}

#[test]
fn each_deployed_example_isolates_only_its_id_and_actual_amount() {
    let reserved = ClassifiedResource::new(
        b"reservation-1",
        41,
        CheckId::ExpiringReservedCapacity,
        reserved(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    );
    let Publication::Priced(row) = reserved.publish() else {
        panic!("reserved capacity was not priced");
    };
    assert_eq!(row.check(), CheckId::ExpiringReservedCapacity);
    assert_eq!(row.subject(), b"reservation-1");
    assert_eq!(row.period(), 41);
    assert_eq!(row.evidence(), reserved());
    assert_eq!(row.monthly_savings(), 400);
    assert_eq!(recommendation_amount(&row), Some(400));
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, reserved(), cfg()),
        Classification::NotEligible,
    );

    let host = ClassifiedResource::new(
        b"host-1",
        42,
        CheckId::IdleDedicatedHost,
        host(),
        EvidenceReference::from_bytes([7; 32]),
        cfg(),
    );
    let Publication::Priced(row) = host.publish() else {
        panic!("dedicated host was not priced");
    };
    assert_eq!(row.check(), CheckId::IdleDedicatedHost);
    assert_eq!(row.subject(), b"host-1");
    assert_eq!(row.period(), 42);
    assert_eq!(row.evidence(), host());
    assert_eq!(row.monthly_savings(), 500);
    assert_eq!(recommendation_amount(&row), Some(500));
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
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                reserved_monthly_cents: None,
                ..reserved()
            },
            NotAssessedReason::MissingReservedCost,
        ),
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                on_demand_monthly_cents: None,
                ..reserved()
            },
            NotAssessedReason::MissingOnDemandCost,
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
            NotAssessedReason::MissingHostCost,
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
        Classification::Priced {
            monthly_savings: 500
        },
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
fn exact_threshold_either_side_is_deterministic_for_both_ids() {
    for (delta, expected) in [
        (249, Classification::BelowThreshold { delta: 249 }),
        (
            250,
            Classification::Priced {
                monthly_savings: 250,
            },
        ),
        (
            251,
            Classification::Priced {
                monthly_savings: 251,
            },
        ),
        (0, Classification::BelowThreshold { delta: 0 }),
        (-1, Classification::BelowThreshold { delta: -1 }),
    ] {
        assert_eq!(threshold_classification(delta, 250), expected);
    }

    let at = Wec204Evidence {
        reserved_monthly_cents: Some(100),
        on_demand_monthly_cents: Some(225),
        instance_count: 2,
        ..reserved()
    };
    let below = Wec204Evidence {
        on_demand_monthly_cents: Some(224),
        ..at
    };
    let above = Wec204Evidence {
        on_demand_monthly_cents: Some(226),
        ..at
    };
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, at, cfg()),
        Classification::Priced {
            monthly_savings: 250
        },
    );
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, below, cfg()),
        Classification::BelowThreshold { delta: 248 },
    );
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, above, cfg()),
        Classification::Priced {
            monthly_savings: 252
        },
    );

    let host_below = Wec204Evidence {
        host_monthly_cents: Some(249),
        ..host()
    };
    let host_at = Wec204Evidence {
        host_monthly_cents: Some(250),
        ..host()
    };
    let host_above = Wec204Evidence {
        host_monthly_cents: Some(251),
        ..host()
    };
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, host_below, cfg()),
        Classification::BelowThreshold { delta: 249 },
    );
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, host_at, cfg()),
        Classification::Priced {
            monthly_savings: 250
        },
    );
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, host_above, cfg()),
        Classification::Priced {
            monthly_savings: 251
        },
    );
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
fn invalid_costs_and_arithmetic_overflow_are_not_assessed() {
    for (evidence, reason) in [
        (
            Wec204Evidence {
                reserved_monthly_cents: Some(-1),
                ..reserved()
            },
            NotAssessedReason::InvalidCost,
        ),
        (
            Wec204Evidence {
                on_demand_monthly_cents: Some(-1),
                ..reserved()
            },
            NotAssessedReason::InvalidCost,
        ),
        (
            Wec204Evidence {
                reserved_monthly_cents: Some(0),
                on_demand_monthly_cents: Some(i128::MAX),
                instance_count: 2,
                ..reserved()
            },
            NotAssessedReason::ArithmeticOverflow,
        ),
        (
            Wec204Evidence {
                reserved_monthly_cents: Some(i128::MAX),
                on_demand_monthly_cents: Some(0),
                instance_count: 2,
                ..reserved()
            },
            NotAssessedReason::ArithmeticOverflow,
        ),
    ] {
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, evidence, cfg()),
            Classification::NotAssessed(reason),
        );
    }
    let invalid_host = Wec204Evidence {
        host_monthly_cents: Some(-1),
        ..host()
    };
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, invalid_host, cfg()),
        Classification::NotAssessed(NotAssessedReason::InvalidCost),
    );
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
    let Publication::Priced(first) = accepted_periods[0] else {
        panic!("first period was not priced");
    };
    let Publication::Priced(second) = accepted_periods[1] else {
        panic!("second period was not priced");
    };
    assert_eq!(
        (
            first.subject(),
            first.period(),
            first.check(),
            first.monthly_savings()
        ),
        (
            b"duplicate".as_slice(),
            60,
            CheckId::ExpiringReservedCapacity,
            400
        )
    );
    assert_eq!(
        (
            second.subject(),
            second.period(),
            second.check(),
            second.monthly_savings()
        ),
        (
            b"duplicate".as_slice(),
            61,
            CheckId::ExpiringReservedCapacity,
            400
        )
    );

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
