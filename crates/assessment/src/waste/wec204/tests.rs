use super::*;
use crate::evidence::fact::EvidenceReference;

fn cfg() -> Wec204Config {
    Wec204Config {
        expiry_horizon_days: 30,
        required_lookback_days: 30,
    }
}

fn observation() -> ObservationEvidence {
    ObservationEvidence {
        lookback_days: Some(30),
        dependency_scope: Some(DependencyScope::AccountRegion),
    }
}

fn reserved() -> Wec204Evidence {
    Wec204Evidence {
        resource_kind: ResourceKind::ReservedCapacityReservation,
        reservation_term_days: Some(365),
        reservation_coverage_complete: Some(true),
        eligible_workload_forecast: Some(0),
        renewal_planned: Some(false),
        end_days_away: Some(10),
        instance_count: 1,
        host_allocated: None,
        host_compliance_exception: None,
        host_disaster_recovery_exception: None,
        running_instances: None,
        host_assignment_history_days: None,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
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
        host_allocated: Some(true),
        host_compliance_exception: Some(false),
        host_disaster_recovery_exception: Some(false),
        running_instances: Some(0),
        host_assignment_history_days: Some(30),
        end_days_away: None,
        instance_count: 1,
        reservation_term_days: None,
        reservation_coverage_complete: None,
        eligible_workload_forecast: None,
        renewal_planned: None,
        reserved_monthly_cents: None,
        on_demand_monthly_cents: None,
        hours_used_over_lookback: None,
        utilization_percent: None,
        utilization_lookback_days: None,
        host_monthly_cents: None,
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

fn assert_policy_metadata(policy: &Policy) {
    assert!(!policy.eligible_kind.is_empty());
    assert!(!policy.aws_source.is_empty());
    assert!(!policy.evidenced_signal.is_empty());
    assert!(!policy.signal_units.is_empty());
    assert!(!policy.amount_units.is_empty());
    assert!(!policy.remediation.is_empty());
    assert!(policy.lookback_days > 0);
    assert_eq!(
        policy.exclusions,
        [
            Exclusion::Protection,
            Exclusion::Retention,
            Exclusion::Compliance,
            Exclusion::DisasterRecovery,
            Exclusion::ReservedHost,
        ]
    );
    assert_eq!(policy.check.policy().check, policy.check);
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
        assert_policy_metadata(policy);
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
fn reservation_contract_predicates_produce_findings_only_for_zero_forecast_no_renewal_count_one() {
    let positive = reserved();
    assert_eq!(positive.instance_count, 1);
    assert_eq!(positive.eligible_workload_forecast, Some(0));
    assert_eq!(positive.renewal_planned, Some(false));
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, positive, cfg()),
        Classification::Finding(FindingReason::ExpiringReservedCapacity),
    );

    for near_miss in [
        Wec204Evidence {
            end_days_away: Some(31),
            ..positive
        },
        Wec204Evidence {
            instance_count: 2,
            ..positive
        },
        Wec204Evidence {
            eligible_workload_forecast: Some(1),
            ..positive
        },
        Wec204Evidence {
            renewal_planned: Some(true),
            ..positive
        },
    ] {
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, near_miss, cfg()),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
        );
    }

    for (missing, reason) in [
        (
            Wec204Evidence {
                eligible_workload_forecast: None,
                ..positive
            },
            NotAssessedReason::MissingWorkloadForecast,
        ),
        (
            Wec204Evidence {
                renewal_planned: None,
                ..positive
            },
            NotAssessedReason::MissingRenewalState,
        ),
        (
            Wec204Evidence {
                reservation_coverage_complete: None,
                ..positive
            },
            NotAssessedReason::MissingReservationCoverage,
        ),
    ] {
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, missing, cfg()),
            Classification::NotAssessed(reason),
        );
    }
}

#[test]
fn dedicated_host_requires_explicit_compliance_and_dr_absence() {
    let positive = host();
    assert_eq!(positive.host_compliance_exception, Some(false));
    assert_eq!(positive.host_disaster_recovery_exception, Some(false));
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, positive, cfg()),
        Classification::Finding(FindingReason::IdleDedicatedHost),
    );
    for (missing, reason) in [
        (
            Wec204Evidence {
                host_compliance_exception: None,
                ..positive
            },
            NotAssessedReason::MissingComplianceExceptionState,
        ),
        (
            Wec204Evidence {
                host_disaster_recovery_exception: None,
                ..positive
            },
            NotAssessedReason::MissingDisasterRecoveryExceptionState,
        ),
    ] {
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, missing, cfg()),
            Classification::NotAssessed(reason),
        );
    }
    for (exception, expected) in [
        (
            Wec204Evidence {
                host_compliance_exception: Some(true),
                ..positive
            },
            Classification::Excluded(Exclusion::Compliance),
        ),
        (
            Wec204Evidence {
                host_disaster_recovery_exception: Some(true),
                ..positive
            },
            Classification::Excluded(Exclusion::DisasterRecovery),
        ),
    ] {
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, exception, cfg()),
            expected
        );
    }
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
        Classification::Finding(FindingReason::ExpiringReservedCapacity),
    );
    assert_unpriced(
        &reserved_classified,
        UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity),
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
        Classification::Finding(FindingReason::IdleDedicatedHost),
    );
    assert_unpriced(
        &host_classified,
        UnpricedReason::Finding(FindingReason::IdleDedicatedHost),
    );
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, host(), cfg()),
        Classification::NotEligible,
    );
}

type MissingFieldCase = (CheckId, Wec204Evidence, NotAssessedReason);

fn missing_reserved_observation_cases() -> [MissingFieldCase; 3] {
    [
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
                    lookback_days: Some(30),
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
    ]
}

fn missing_host_observation_cases() -> [MissingFieldCase; 2] {
    [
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
                    lookback_days: Some(30),
                    dependency_scope: None,
                },
                ..host()
            },
            NotAssessedReason::MissingDependencyScope,
        ),
    ]
}

fn missing_host_exception_cases() -> [MissingFieldCase; 3] {
    [
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                host_allocated: None,
                ..host()
            },
            NotAssessedReason::MissingSignal,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                host_compliance_exception: None,
                ..host()
            },
            NotAssessedReason::MissingComplianceExceptionState,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                host_disaster_recovery_exception: None,
                ..host()
            },
            NotAssessedReason::MissingDisasterRecoveryExceptionState,
        ),
    ]
}

fn missing_reserved_contract_cases() -> [MissingFieldCase; 4] {
    [
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                reservation_term_days: None,
                ..reserved()
            },
            NotAssessedReason::MissingTerm,
        ),
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                reservation_coverage_complete: None,
                ..reserved()
            },
            NotAssessedReason::MissingReservationCoverage,
        ),
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                eligible_workload_forecast: None,
                ..reserved()
            },
            NotAssessedReason::MissingWorkloadForecast,
        ),
        (
            CheckId::ExpiringReservedCapacity,
            Wec204Evidence {
                renewal_planned: None,
                ..reserved()
            },
            NotAssessedReason::MissingRenewalState,
        ),
    ]
}

fn missing_host_assignment_cases() -> [MissingFieldCase; 2] {
    [
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                running_instances: None,
                ..host()
            },
            NotAssessedReason::MissingAssignmentHistory,
        ),
        (
            CheckId::IdleDedicatedHost,
            Wec204Evidence {
                host_assignment_history_days: None,
                ..host()
            },
            NotAssessedReason::MissingAssignmentHistory,
        ),
    ]
}

fn missing_required_field_cases() -> impl Iterator<Item = MissingFieldCase> {
    missing_reserved_observation_cases()
        .into_iter()
        .chain(missing_host_observation_cases())
        .chain(missing_host_exception_cases())
        .chain(missing_reserved_contract_cases())
        .chain(missing_host_assignment_cases())
}

#[test]
fn removed_required_fields_are_unknown_with_explicit_unpriced_reasons() {
    for (index, (check, evidence, reason)) in missing_required_field_cases().into_iter().enumerate()
    {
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
    ] {
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, reserved(), invalid),
            Classification::NotAssessed(NotAssessedReason::InvalidConfig),
        );
    }
}

fn assert_reserved_counterexamples(positive: &Wec204Evidence) {
    assert_eq!(positive.instance_count, 1);
    assert_eq!(positive.eligible_workload_forecast, Some(0));
    assert_eq!(positive.renewal_planned, Some(false));
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, *positive, cfg()),
        Classification::Finding(FindingReason::ExpiringReservedCapacity),
    );
    for near_miss in [
        Wec204Evidence {
            instance_count: 2,
            ..*positive
        },
        Wec204Evidence {
            eligible_workload_forecast: Some(1),
            ..*positive
        },
        Wec204Evidence {
            renewal_planned: Some(true),
            ..*positive
        },
    ] {
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, near_miss, cfg()),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
        );
    }
    for (missing, reason) in [
        (
            Wec204Evidence {
                eligible_workload_forecast: None,
                ..*positive
            },
            NotAssessedReason::MissingWorkloadForecast,
        ),
        (
            Wec204Evidence {
                renewal_planned: None,
                ..*positive
            },
            NotAssessedReason::MissingRenewalState,
        ),
    ] {
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, missing, cfg()),
            Classification::NotAssessed(reason),
        );
    }
}

fn assert_host_signal_boundaries(positive_host: &Wec204Evidence) {
    for (missing, reason) in [
        (
            Wec204Evidence {
                host_compliance_exception: None,
                ..*positive_host
            },
            NotAssessedReason::MissingComplianceExceptionState,
        ),
        (
            Wec204Evidence {
                host_disaster_recovery_exception: None,
                ..*positive_host
            },
            NotAssessedReason::MissingDisasterRecoveryExceptionState,
        ),
    ] {
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, missing, cfg()),
            Classification::NotAssessed(reason),
        );
    }
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, *positive_host, cfg()),
        Classification::Finding(FindingReason::IdleDedicatedHost),
    );
    for running in [1, 2, 14, i128::MAX] {
        let active = Wec204Evidence {
            running_instances: Some(running),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, active, cfg()),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
        );
    }
    for running in [-1, i128::MIN] {
        let invalid = Wec204Evidence {
            running_instances: Some(running),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, invalid, cfg()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        );
    }
    for days in [-1, i128::MIN] {
        let invalid = Wec204Evidence {
            host_assignment_history_days: Some(days),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, invalid, cfg()),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        );
    }
    assert_host_utilization_maximum();
    assert_host_assignment_history_boundaries();
    assert_host_utilization_thresholds();
}

fn assert_host_utilization_maximum() {
    let utilization_only = Wec204Evidence {
        utilization_percent: Some(i128::MAX),
        ..host()
    };
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, utilization_only, cfg()),
        Classification::Finding(FindingReason::IdleDedicatedHost),
    );
}

fn assert_host_utilization_thresholds() {
    let threshold = Wec204Evidence {
        utilization_percent: Some(5),
        ..host()
    };
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, threshold, cfg()),
        Classification::Finding(FindingReason::IdleDedicatedHost),
    );
    let invalid_utilization_only = Wec204Evidence {
        utilization_percent: Some(i128::MIN),
        ..host()
    };
    assert_eq!(
        classify(CheckId::IdleDedicatedHost, invalid_utilization_only, cfg()),
        Classification::Finding(FindingReason::IdleDedicatedHost),
    );
}

fn assert_host_assignment_history_boundaries() {
    for (history_days, expected) in [
        (
            29,
            Classification::NotAssessed(NotAssessedReason::ShortObservationWindow),
        ),
        (
            30,
            Classification::Finding(FindingReason::IdleDedicatedHost),
        ),
        (
            i128::MAX,
            Classification::Finding(FindingReason::IdleDedicatedHost),
        ),
    ] {
        let evidence = Wec204Evidence {
            host_assignment_history_days: Some(history_days),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, evidence, cfg()),
            expected
        );
    }
}

fn assert_reservation_expiry_boundaries() {
    for days in [0, 30] {
        let evidence = Wec204Evidence {
            end_days_away: Some(days),
            ..reserved()
        };
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, evidence, cfg()),
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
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
        Classification::Finding(FindingReason::ExpiringReservedCapacity),
    );
    assert_unpriced(
        &horizon_classified,
        UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity),
    );
    assert_eq!(
        classify(CheckId::ExpiringReservedCapacity, horizon, cfg()),
        Classification::Finding(FindingReason::ExpiringReservedCapacity),
    );
    for days in [31, 32, i128::MAX] {
        let active = Wec204Evidence {
            end_days_away: Some(days),
            ..reserved()
        };
        assert_eq!(
            classify(CheckId::ExpiringReservedCapacity, active, cfg()),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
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
}

fn assert_instance_count_boundaries() {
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
fn active_counterexamples_and_adjacent_invalid_values_do_not_match() {
    assert_reserved_counterexamples(&reserved());
    assert_host_signal_boundaries(&host());
    assert_reservation_expiry_boundaries();
    assert_instance_count_boundaries();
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
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
        );
    }
    for host_rate in [0, 249, 250, 251, i128::MAX] {
        let evidence = Wec204Evidence {
            host_monthly_cents: Some(host_rate),
            ..host()
        };
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, evidence, cfg()),
            Classification::Finding(FindingReason::IdleDedicatedHost),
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
        let expected = match check {
            CheckId::ExpiringReservedCapacity => {
                Classification::Finding(FindingReason::ExpiringReservedCapacity)
            }
            CheckId::IdleDedicatedHost => Classification::Finding(FindingReason::IdleDedicatedHost),
        };
        assert_eq!(classify(check, unpriced, cfg()), expected);
        assert_eq!(
            classify(check, recovered, cfg()),
            expected,
            "restoring an unbound legacy scalar does not establish price authority",
        );
    }
}

#[test]
fn protection_and_retention_block_cleanup_guidance_for_both_ids() {
    for exclusion in [
        Exclusion::Protection,
        Exclusion::Retention,
        Exclusion::ReservedHost,
    ] {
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
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
        );
        assert_eq!(
            classify(CheckId::IdleDedicatedHost, host_evidence, cfg()),
            Classification::Finding(FindingReason::IdleDedicatedHost),
        );
    }
}

fn duplicate_publication(
    subject: &'static [u8],
    period: u64,
    check: CheckId,
    evidence: &Wec204Evidence,
    reference: u8,
) -> Publication<'static> {
    ClassifiedResource::new(
        subject,
        period,
        check,
        *evidence,
        EvidenceReference::from_bytes([reference; 32]),
        cfg(),
    )
    .publish()
}

fn duplicate_reserved(period: u64) -> Publication<'static> {
    duplicate_publication(
        b"duplicate",
        period,
        CheckId::ExpiringReservedCapacity,
        &reserved(),
        7,
    )
}

fn assert_reserved_period_publication(publication: &Publication<'_>, period: u64) {
    let Publication::Unpriced(row) = publication else {
        panic!("unbound price evidence became a priced publication");
    };
    assert_eq!(row.subject(), b"duplicate");
    assert_eq!(row.period(), period);
    assert_eq!(row.check(), CheckId::ExpiringReservedCapacity);
    assert_eq!(
        row.reason(),
        UnpricedReason::Finding(FindingReason::ExpiringReservedCapacity)
    );
}

#[test]
fn duplicate_evidence_is_one_item_and_conflicts_publish_nothing() {
    let valid = duplicate_reserved(60);
    let accepted = intake_publications(&[valid, valid]).expect("exact retry dedupes");
    assert_eq!(accepted, vec![valid]);
    let other_reference = duplicate_publication(
        b"duplicate",
        60,
        CheckId::ExpiringReservedCapacity,
        &reserved(),
        8,
    );
    assert_eq!(
        intake_publications(&[valid, other_reference]),
        Err(IntakeError::ConflictingPublication),
    );

    let missing = duplicate_publication(
        b"duplicate",
        60,
        CheckId::ExpiringReservedCapacity,
        &Wec204Evidence {
            end_days_away: None,
            ..reserved()
        },
        7,
    );
    assert_eq!(
        intake_publications(&[valid, missing]),
        Err(IntakeError::ConflictingPublication),
    );
    assert_eq!(
        intake_publications(&[valid]).expect("valid first case"),
        vec![valid]
    );

    let other_period = duplicate_reserved(61);
    let accepted_periods = intake_publications(&[valid, other_period])
        .expect("distinct observation periods remain distinct");
    assert_eq!(accepted_periods, vec![valid, other_period]);
    for (publication, period) in accepted_periods.iter().zip([60, 61]) {
        assert_reserved_period_publication(publication, period);
    }

    let other_id = duplicate_publication(b"duplicate", 60, CheckId::IdleDedicatedHost, &host(), 7);
    assert_eq!(
        intake_publications(&[valid, other_id])
            .expect("distinct IDs")
            .len(),
        2
    );

    let host = duplicate_publication(
        b"duplicate-host",
        62,
        CheckId::IdleDedicatedHost,
        &host(),
        7,
    );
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
