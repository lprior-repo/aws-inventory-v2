use super::*;
use crate::evidence::fact::EvidenceReference;

type ControlRow = (Wec204Evidence, [Classification; 5]);

fn na(reason: NotAssessedReason) -> Classification {
    Classification::NotAssessed(reason)
}

fn control(
    evidence: Wec204Evidence,
    default_config: Classification,
    higher_threshold: Classification,
    zero_horizon: Classification,
    longer_lookback: Classification,
) -> ControlRow {
    (
        evidence,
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

fn configs() -> [Wec204Config; 5] {
    [
        cfg(),
        Wec204Config {
            savings_threshold_cents: 400,
            ..cfg()
        },
        Wec204Config {
            expiry_horizon_days: 0,
            ..cfg()
        },
        Wec204Config {
            required_lookback_days: 15,
            ..cfg()
        },
        Wec204Config {
            savings_threshold_cents: 0,
            ..cfg()
        },
    ]
}

fn reserved_controls() -> [ControlRow; 16] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    let missing_scope = na(NotAssessedReason::MissingDependencyScope);
    let not_eligible = Classification::NotEligible;
    [
        control(
            reserved(),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                end_days_away: None,
                ..reserved()
            },
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            short,
        ),
        control(
            Wec204Evidence {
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
            Wec204Evidence {
                observation: ObservationEvidence {
                    dependency_scope: None,
                    ..observation()
                },
                ..reserved()
            },
            missing_scope,
            missing_scope,
            missing_scope,
            short,
        ),
        control(
            Wec204Evidence {
                end_days_away: Some(31),
                ..reserved()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                resource_kind: ResourceKind::Instance,
                ..reserved()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                exclusion: Some(Exclusion::Protection),
                ..reserved()
            },
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            short,
        ),
        control(
            Wec204Evidence {
                exclusion: Some(Exclusion::Retention),
                ..reserved()
            },
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            short,
        ),
        control(
            reserved(),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            not_eligible,
            short,
        ),
        control(
            reserved(),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                end_days_away: Some(-1),
                ..reserved()
            },
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            short,
        ),
        control(
            Wec204Evidence {
                reserved_monthly_cents: Some(-1),
                on_demand_monthly_cents: Some(i128::MAX),
                ..reserved()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                instance_count: 0,
                ..reserved()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                instance_count: 1,
                on_demand_monthly_cents: Some(350),
                ..reserved()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                instance_count: 1,
                on_demand_monthly_cents: Some(349),
                ..reserved()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                reserved_monthly_cents: Some(0),
                on_demand_monthly_cents: Some(i128::MAX),
                ..reserved()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            not_eligible,
            short,
        ),
    ]
}

fn host_controls() -> [ControlRow; 16] {
    let short = na(NotAssessedReason::ShortObservationWindow);
    let missing_scope = na(NotAssessedReason::MissingDependencyScope);
    let not_eligible = Classification::NotEligible;
    [
        control(
            host(),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            short,
        ),
        control(
            Wec204Evidence {
                hours_used_over_lookback: None,
                ..host()
            },
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            na(NotAssessedReason::MissingSignal),
            short,
        ),
        control(
            Wec204Evidence {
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
            Wec204Evidence {
                observation: ObservationEvidence {
                    dependency_scope: None,
                    ..observation()
                },
                ..host()
            },
            missing_scope,
            missing_scope,
            missing_scope,
            short,
        ),
        control(
            Wec204Evidence {
                hours_used_over_lookback: Some(1),
                ..host()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                resource_kind: ResourceKind::Instance,
                ..host()
            },
            not_eligible,
            not_eligible,
            not_eligible,
            short,
        ),
        control(
            Wec204Evidence {
                exclusion: Some(Exclusion::Protection),
                ..host()
            },
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            Classification::Excluded(Exclusion::Protection),
            short,
        ),
        control(
            Wec204Evidence {
                exclusion: Some(Exclusion::Retention),
                ..host()
            },
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            Classification::Excluded(Exclusion::Retention),
            short,
        ),
        control(
            Wec204Evidence {
                host_monthly_cents: None,
                ..host()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            short,
        ),
        control(
            Wec204Evidence {
                hours_used_over_lookback: Some(-1),
                ..host()
            },
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            na(NotAssessedReason::InvalidQuantity),
            short,
        ),
        control(
            Wec204Evidence {
                host_monthly_cents: Some(i128::MAX),
                ..host()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            short,
        ),
        control(
            Wec204Evidence {
                host_monthly_cents: Some(-1),
                ..host()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            short,
        ),
        control(
            Wec204Evidence {
                host_monthly_cents: Some(250),
                ..host()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            short,
        ),
        control(
            Wec204Evidence {
                host_monthly_cents: Some(249),
                ..host()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            short,
        ),
        control(
            Wec204Evidence {
                host_monthly_cents: Some(400),
                ..host()
            },
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            na(NotAssessedReason::UnpricedCost),
            short,
        ),
        control(
            Wec204Evidence {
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

fn expected_unpriced(classification: Classification) -> UnpricedReason {
    match classification {
        Classification::NotAssessed(reason) => UnpricedReason::NotAssessed(reason),
        Classification::BelowThreshold { delta } => UnpricedReason::BelowThreshold { delta },
        Classification::NotEligible => UnpricedReason::NotEligible,
        Classification::Excluded(exclusion) => UnpricedReason::Excluded(exclusion),
        Classification::Priced { .. } => panic!("priced control has no unpriced reason"),
    }
}

fn exercise_controls(check: CheckId, rows: [ControlRow; 16], period_base: u64) -> usize {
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
                (Publication::Priced(row), Classification::Priced { monthly_savings }) => {
                    assert_eq!(row.subject(), subject.as_bytes());
                    assert_eq!(row.period(), period);
                    assert_eq!(row.check(), check);
                    assert_eq!(row.evidence(), evidence);
                    assert_eq!(row.evidence_reference(), classified.evidence_reference());
                    assert_eq!(row.monthly_savings(), monthly_savings);
                }
                (Publication::Unpriced(row), Classification::Priced { .. }) => {
                    panic!(
                        "priced control {check:?}/{evidence_index}/{config_index} was unpriced: {row:?}"
                    );
                }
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
fn all_160_independent_positive_near_miss_and_insufficient_evidence_controls() {
    let reserved_count = exercise_controls(
        CheckId::ExpiringReservedCapacity,
        reserved_controls(),
        10_000,
    );
    let host_count = exercise_controls(CheckId::IdleDedicatedHost, host_controls(), 20_000);
    assert_eq!(reserved_count, 80);
    assert_eq!(host_count, 80);
    assert_eq!(reserved_count + host_count, 160);
}
