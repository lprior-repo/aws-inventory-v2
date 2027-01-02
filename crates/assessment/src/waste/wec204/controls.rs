use super::*;
use crate::evidence::fact::EvidenceReference;

type ControlRow = (Wec204Evidence, [Classification; 5]);

fn na(reason: NotAssessedReason) -> Classification {
    Classification::NotAssessed(reason)
}

fn control(
    evidence: &Wec204Evidence,
    default_config: Classification,
    higher_threshold: Classification,
    zero_horizon: Classification,
    longer_lookback: Classification,
) -> ControlRow {
    (
        *evidence,
        [
            default_config,
            higher_threshold,
            zero_horizon,
            longer_lookback,
            na(NotAssessedReason::InvalidConfig),
        ],
    )
}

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

fn configs() -> [Wec204Config; 5] {
    [
        cfg(),
        cfg(),
        Wec204Config {
            expiry_horizon_days: 0,
            ..cfg()
        },
        Wec204Config {
            required_lookback_days: 31,
            ..cfg()
        },
        Wec204Config {
            required_lookback_days: -1,
            ..cfg()
        },
    ]
}

fn reserved_contract_controls() -> [ControlRow; 4] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    let missing_scope = na(NotAssessedReason::MissingDependencyScope);
    [
        control(
            &reserved(),
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
        control(
            &Wec204Evidence {
                end_days_away: None,
                ..reserved()
            },
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            short,
        ),
        control(
            &Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(13),
                    ..observation()
                },
                ..reserved()
            },
            short,
            short,
            short,
            short,
        ),
        control(
            &Wec204Evidence {
                observation: ObservationEvidence {
                    dependency_scope: None,
                    ..observation()
                },
                ..reserved()
            },
            missing_scope,
            missing_scope,
            missing_scope,
            missing_scope,
        ),
    ]
}

fn reserved_eligibility_controls() -> [ControlRow; 6] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    let not_eligible = Classification::NotEligible;
    [
        control(
            &Wec204Evidence {
                end_days_away: Some(31),
                ..reserved()
            },
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
        control(
            &Wec204Evidence {
                instance_count: 2,
                ..reserved()
            },
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
        control(
            &Wec204Evidence {
                resource_kind: ResourceKind::Instance,
                ..reserved()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            &Wec204Evidence {
                exclusion: Some(Exclusion::Protection),
                ..reserved()
            },
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            short,
        ),
        control(
            &Wec204Evidence {
                exclusion: Some(Exclusion::Retention),
                ..reserved()
            },
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            short,
        ),
        control(
            &Wec204Evidence {
                eligible_workload_forecast: Some(1),
                ..reserved()
            },
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
    ]
}

fn reserved_required_field_controls() -> [ControlRow; 5] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    [
        control(
            &Wec204Evidence {
                eligible_workload_forecast: None,
                ..reserved()
            },
            na(NotAssessedReason::MissingWorkloadForecast),
            na(NotAssessedReason::MissingWorkloadForecast),
            na(NotAssessedReason::MissingWorkloadForecast),
            short,
        ),
        control(
            &Wec204Evidence {
                renewal_planned: Some(true),
                ..reserved()
            },
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
        control(
            &Wec204Evidence {
                reservation_term_days: None,
                ..reserved()
            },
            na(NotAssessedReason::MissingTerm),
            na(NotAssessedReason::MissingTerm),
            na(NotAssessedReason::MissingTerm),
            short,
        ),
        control(
            &Wec204Evidence {
                reservation_coverage_complete: None,
                ..reserved()
            },
            na(NotAssessedReason::MissingReservationCoverage),
            na(NotAssessedReason::MissingReservationCoverage),
            na(NotAssessedReason::MissingReservationCoverage),
            short,
        ),
        control(
            &Wec204Evidence {
                reservation_coverage_complete: Some(false),
                ..reserved()
            },
            na(NotAssessedReason::MissingReservationCoverage),
            na(NotAssessedReason::MissingReservationCoverage),
            na(NotAssessedReason::MissingReservationCoverage),
            short,
        ),
    ]
}

fn reserved_invalid_value_controls() -> [ControlRow; 4] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    let not_eligible = Classification::NotEligible;
    [
        control(
            &Wec204Evidence {
                reservation_term_days: Some(-1),
                ..reserved()
            },
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            short,
        ),
        control(
            &Wec204Evidence {
                eligible_workload_forecast: Some(-1),
                ..reserved()
            },
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            short,
        ),
        control(
            &Wec204Evidence {
                instance_count: 0,
                ..reserved()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            &Wec204Evidence {
                end_days_away: Some(31),
                ..reserved()
            },
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
    ]
}

fn reserved_price_controls() -> [ControlRow; 2] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    [
        control(
            &Wec204Evidence {
                instance_count: 1,
                on_demand_monthly_cents: Some(349),
                ..reserved()
            },
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
        control(
            &Wec204Evidence {
                reserved_monthly_cents: Some(0),
                on_demand_monthly_cents: Some(i128::MAX),
                ..reserved()
            },
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
            Classification::Finding(FindingReason::ExpiringReservedCapacity),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
    ]
}

fn reserved_controls() -> impl Iterator<Item = ControlRow> {
    reserved_contract_controls()
        .into_iter()
        .chain(reserved_eligibility_controls())
        .chain(reserved_required_field_controls())
        .chain(reserved_invalid_value_controls())
        .chain(reserved_price_controls())
}

fn host_required_and_exclusion_controls() -> [ControlRow; 6] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    [
        control(
            &Wec204Evidence {
                host_allocated: None,
                ..host()
            },
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            short,
        ),
        control(
            &Wec204Evidence {
                host_compliance_exception: None,
                ..host()
            },
            na(NotAssessedReason::MissingComplianceExceptionState),
            na(NotAssessedReason::MissingComplianceExceptionState),
            na(NotAssessedReason::MissingComplianceExceptionState),
            short,
        ),
        control(
            &Wec204Evidence {
                host_disaster_recovery_exception: None,
                ..host()
            },
            na(NotAssessedReason::MissingDisasterRecoveryExceptionState),
            na(NotAssessedReason::MissingDisasterRecoveryExceptionState),
            na(NotAssessedReason::MissingDisasterRecoveryExceptionState),
            short,
        ),
        control(
            &Wec204Evidence {
                exclusion: Some(Exclusion::Compliance),
                ..host()
            },
            Classification::Excluded(Exclusion::Compliance),
            Classification::Excluded(Exclusion::Compliance),
            Classification::Excluded(Exclusion::Compliance),
            short,
        ),
        control(
            &Wec204Evidence {
                host_compliance_exception: Some(true),
                ..host()
            },
            Classification::Excluded(Exclusion::Compliance),
            Classification::Excluded(Exclusion::Compliance),
            Classification::Excluded(Exclusion::Compliance),
            short,
        ),
        control(
            &Wec204Evidence {
                host_disaster_recovery_exception: Some(true),
                ..host()
            },
            Classification::Excluded(Exclusion::DisasterRecovery),
            Classification::Excluded(Exclusion::DisasterRecovery),
            Classification::Excluded(Exclusion::DisasterRecovery),
            short,
        ),
    ]
}

fn host_allocation_controls() -> [ControlRow; 6] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    [
        control(
            &Wec204Evidence {
                host_allocated: Some(false),
                ..host()
            },
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
        control(
            &Wec204Evidence {
                running_instances: Some(-1),
                ..host()
            },
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            short,
        ),
        control(
            &Wec204Evidence {
                host_disaster_recovery_exception: None,
                ..host()
            },
            na(NotAssessedReason::MissingDisasterRecoveryExceptionState),
            na(NotAssessedReason::MissingDisasterRecoveryExceptionState),
            na(NotAssessedReason::MissingDisasterRecoveryExceptionState),
            short,
        ),
        control(
            &host(),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
        control(
            &host(),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
        control(
            &Wec204Evidence {
                host_assignment_history_days: None,
                ..host()
            },
            na(NotAssessedReason::MissingAssignmentHistory),
            na(NotAssessedReason::MissingAssignmentHistory),
            na(NotAssessedReason::MissingAssignmentHistory),
            short,
        ),
    ]
}

fn host_observation_and_eligibility_controls() -> [ControlRow; 6] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    let missing_scope = na(NotAssessedReason::MissingDependencyScope);
    let not_eligible = Classification::NotEligible;
    [
        control(
            &Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(13),
                    ..observation()
                },
                ..host()
            },
            short,
            short,
            short,
            short,
        ),
        control(
            &Wec204Evidence {
                observation: ObservationEvidence {
                    dependency_scope: None,
                    ..observation()
                },
                ..host()
            },
            missing_scope,
            missing_scope,
            missing_scope,
            missing_scope,
        ),
        control(
            &Wec204Evidence {
                running_instances: Some(1),
                ..host()
            },
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            Classification::NoFinding(NoFindingReason::PredicateFalse),
            short,
        ),
        control(
            &Wec204Evidence {
                resource_kind: ResourceKind::Instance,
                ..host()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            &Wec204Evidence {
                exclusion: Some(Exclusion::Protection),
                ..host()
            },
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            short,
        ),
        control(
            &Wec204Evidence {
                exclusion: Some(Exclusion::Retention),
                ..host()
            },
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            short,
        ),
    ]
}

fn host_price_controls() -> [ControlRow; 6] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    [
        control(
            &Wec204Evidence {
                host_monthly_cents: None,
                ..host()
            },
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
        control(
            &Wec204Evidence {
                host_monthly_cents: Some(i128::MAX),
                ..host()
            },
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
        control(
            &Wec204Evidence {
                host_monthly_cents: Some(-1),
                ..host()
            },
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
        control(
            &Wec204Evidence {
                host_monthly_cents: Some(250),
                ..host()
            },
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
        control(
            &Wec204Evidence {
                host_monthly_cents: Some(249),
                ..host()
            },
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
        control(
            &Wec204Evidence {
                host_monthly_cents: Some(400),
                ..host()
            },
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            Classification::Finding(FindingReason::IdleDedicatedHost),
            short,
        ),
    ]
}

fn host_boundary_controls() -> [ControlRow; 2] {
    [
        control(
            &Wec204Evidence {
                host_assignment_history_days: Some(29),
                ..host()
            },
            na(NotAssessedReason::ShortObservationWindow),
            na(NotAssessedReason::ShortObservationWindow),
            na(NotAssessedReason::ShortObservationWindow),
            na(NotAssessedReason::ShortObservationWindow),
        ),
        control(
            &Wec204Evidence {
                observation: ObservationEvidence {
                    lookback_days: Some(-1),
                    ..observation()
                },
                ..host()
            },
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
        ),
    ]
}

fn host_controls() -> impl Iterator<Item = ControlRow> {
    host_required_and_exclusion_controls()
        .into_iter()
        .chain(host_allocation_controls())
        .chain(host_observation_and_eligibility_controls())
        .chain(host_price_controls())
        .chain(host_boundary_controls())
}

fn expected_unpriced(classification: Classification) -> UnpricedReason {
    match classification {
        Classification::NotAssessed(reason) => UnpricedReason::NotAssessed(reason),
        Classification::NoFinding(reason) => UnpricedReason::NoFinding(reason),
        Classification::Finding(reason) => UnpricedReason::Finding(reason),
        Classification::NotEligible => UnpricedReason::NotEligible,
        Classification::Excluded(exclusion) => UnpricedReason::Excluded(exclusion),
    }
}

fn exercise_controls(
    check: CheckId,
    rows: impl IntoIterator<Item = ControlRow>,
    period_base: u64,
) -> usize {
    let mut count = 0usize;
    for (evidence_index, (evidence, expectations)) in rows.into_iter().enumerate() {
        for (config_index, (config, expected)) in
            configs().into_iter().zip(expectations).enumerate()
        {
            assert_eq!(
                classify(check, evidence, config),
                expected,
                "classification control {check:?}/{evidence_index}/{config_index}",
            );
            let subject = format!("control-{check:?}-{evidence_index}-{config_index}");
            let period = period_base + u64::try_from(count).expect("control count fits u64");
            let classified = ClassifiedResource::new(
                subject.as_bytes(),
                period,
                check,
                evidence,
                EvidenceReference::from_bytes([7; 32]),
                config,
            );
            assert_eq!(classified.classification(), expected);
            match (classified.publish(), expected) {
                (Publication::Priced(row), _) => {
                    panic!(
                        "unpriced control {check:?}/{evidence_index}/{config_index} was priced: {row:?}"
                    );
                }
                (Publication::Unpriced(row), _) => {
                    assert_eq!(row.subject(), subject.as_bytes());
                    assert_eq!(row.period(), period);
                    assert_eq!(row.check(), check);
                    assert_eq!(row.evidence(), evidence);
                    assert_eq!(row.evidence_reference(), classified.evidence_reference());
                    assert_eq!(row.reason(), expected_unpriced(expected));
                }
            }
            count += 1;
        }
    }
    count
}

#[test]
fn all_215_independent_positive_near_miss_and_insufficient_evidence_controls() {
    let reserved_count = exercise_controls(
        CheckId::ExpiringReservedCapacity,
        reserved_controls(),
        10_000,
    );
    let host_count = exercise_controls(CheckId::IdleDedicatedHost, host_controls(), 20_000);
    assert_eq!(reserved_count, 105);
    assert_eq!(host_count, 130);
    assert_eq!(reserved_count + host_count, 235);
}
