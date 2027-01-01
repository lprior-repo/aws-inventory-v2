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

use inventory_assessment::waste::wec205::{
    AsgSignal, Assessment, COMPLETE_30_DAY_COVERAGE, Evidence, Exclusion, NotAssessedReason,
    Observation, Outcome, PolicyId, ReportEvidence, ReportState, ReservationSignal, SignalEvidence,
    SubjectId, SubjectKind, UnpricedReason, assess, assess_all, consume_report, consume_subjects,
};

fn reservation() -> Evidence {
    Evidence {
        subject_id: SubjectId(101),
        kind: SubjectKind::CapacityReservation,
        observation: Some(Observation {
            lookback_days: Some(30),
            covered_days: Some(COMPLETE_30_DAY_COVERAGE),
            dependency_scope_complete: true,
        }),
        reservation: Some(ReservationSignal {
            reserved_units: Some(4),
            peak_used_units: Some(0),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        asg: None,
        exclusion: None,
    }
}

fn asg() -> Evidence {
    Evidence {
        subject_id: SubjectId(202),
        kind: SubjectKind::AutoScalingGroup,
        observation: Some(Observation {
            lookback_days: Some(30),
            covered_days: Some(COMPLETE_30_DAY_COVERAGE),
            dependency_scope_complete: true,
        }),
        reservation: None,
        asg: Some(AsgSignal {
            min_size: Some(6),
            peak_scheduled_demand: Some(2),
            schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            health_policy_complete: true,
            failover_reserve: Some(false),
        }),
        exclusion: None,
    }
}

#[test]
fn public_consumer_reports_only_matching_id_and_evidenced_excess() {
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, reservation()),
        Assessment {
            subject_id: SubjectId(101),
            id: PolicyId::UnusedCapacityReservation,
            outcome: Outcome::Unpriced {
                evidence: SignalEvidence::UnusedReservation {
                    reserved_units: 4,
                    peak_used_units: 0,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote
            },
        }
    );
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, reservation()).outcome,
        Outcome::NotEligible
    );
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, asg()),
        Assessment {
            subject_id: SubjectId(202),
            id: PolicyId::OverprovisionedAsgFloor,
            outcome: Outcome::Unpriced {
                evidence: SignalEvidence::OverprovisionedAsg {
                    min_size: 6,
                    peak_scheduled_demand: 2,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            },
        }
    );
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, asg()).outcome,
        Outcome::NotEligible
    );
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, reservation()).outcome,
        Outcome::Unpriced {
            evidence: SignalEvidence::UnusedReservation {
                reserved_units: 4,
                peak_used_units: 0,
                lookback_days: 30
            },
            excess_units: 4,
            reason: UnpricedReason::NoAuthoritativeQuote,
        }
    );
}

fn check_public_consumer_exact_lookback_boundary_for_both_ids() -> Result<(), String> {
    for (id, accepted) in [
        (PolicyId::UnusedCapacityReservation, reservation()),
        (PolicyId::OverprovisionedAsgFloor, asg()),
    ] {
        let short = Evidence {
            observation: Some(Observation {
                lookback_days: Some(29),
                covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                dependency_scope_complete: true,
            }),
            ..accepted
        };
        let short_row = consume_report(&[short])
            .rows()
            .iter()
            .find(|row| row.policy_id == id)
            .map(|row| {
                (
                    row.state,
                    row.not_assessed_reason,
                    row.signal,
                    row.excess_units,
                    row.unpriced_reason,
                )
            });
        if short_row
            != Some((
                ReportState::NotAssessed,
                Some(NotAssessedReason::ShortObservation),
                None,
                None,
                None,
            ))
        {
            return Err(format!(
                "short observation result mismatch for {id:?}: {short_row:?}"
            ));
        }

        let boundary = Evidence {
            observation: Some(Observation {
                lookback_days: Some(30),
                covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                dependency_scope_complete: true,
            }),
            ..accepted
        };
        let boundary_row = consume_report(&[boundary])
            .rows()
            .iter()
            .find(|row| row.policy_id == id)
            .map(|row| {
                (
                    row.state,
                    row.not_assessed_reason,
                    row.signal.is_some(),
                    row.excess_units,
                    row.unpriced_reason,
                )
            });
        if boundary_row
            != Some((
                ReportState::Unpriced,
                None,
                true,
                Some(4),
                Some(UnpricedReason::NoAuthoritativeQuote),
            ))
        {
            return Err(format!(
                "boundary observation result mismatch for {id:?}: {boundary_row:?}"
            ));
        }
    }
    Ok(())
}

#[test]
fn public_consumer_enforces_exact_lookback_boundary_for_both_ids() {
    let result = check_public_consumer_exact_lookback_boundary_for_both_ids();
    assert_eq!(result, Ok(()));
}

#[test]
fn public_consumer_rejects_negative_lookback_and_incomplete_daily_coverage() {
    for id in [
        PolicyId::UnusedCapacityReservation,
        PolicyId::OverprovisionedAsgFloor,
    ] {
        let valid = match id {
            PolicyId::UnusedCapacityReservation => reservation(),
            PolicyId::OverprovisionedAsgFloor => asg(),
        };
        let negative = Evidence {
            observation: Some(Observation {
                lookback_days: Some(-1),
                ..valid.observation.unwrap()
            }),
            ..valid
        };
        assert_eq!(
            assess(id, negative).outcome,
            Outcome::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let row = consume_report(&[negative])
            .rows()
            .iter()
            .find(|row| row.policy_id == id)
            .copied();
        assert_eq!(
            row.map(|item_row| item_row.state),
            Some(ReportState::NotAssessed)
        );
        assert_eq!(
            row.and_then(|item_row| item_row.not_assessed_reason),
            Some(NotAssessedReason::InvalidQuantity)
        );
        assert_eq!(row.and_then(|item_row| item_row.signal), None);
        assert_eq!(row.and_then(|item_row| item_row.excess_units), None);

        let invalid_quantity = match id {
            PolicyId::UnusedCapacityReservation => [
                Evidence {
                    reservation: Some(ReservationSignal {
                        reserved_units: Some(0),
                        peak_used_units: Some(0),
                        ..valid.reservation.unwrap()
                    }),
                    ..valid
                },
                Evidence {
                    reservation: Some(ReservationSignal {
                        reserved_units: Some(1),
                        peak_used_units: Some(2),
                        ..valid.reservation.unwrap()
                    }),
                    ..valid
                },
            ],
            PolicyId::OverprovisionedAsgFloor => [
                Evidence {
                    asg: Some(AsgSignal {
                        min_size: Some(-1),
                        ..valid.asg.unwrap()
                    }),
                    ..valid
                },
                Evidence {
                    asg: Some(AsgSignal {
                        peak_scheduled_demand: Some(-1),
                        ..valid.asg.unwrap()
                    }),
                    ..valid
                },
            ],
        };
        for invalid in invalid_quantity {
            assert_eq!(
                assess(id, invalid).outcome,
                Outcome::NotAssessed(NotAssessedReason::InvalidQuantity)
            );
            let next_row = consume_report(&[invalid])
                .rows()
                .iter()
                .find(|item_row| item_row.policy_id == id)
                .copied();
            assert_eq!(
                next_row.map(|item_row| item_row.state),
                Some(ReportState::NotAssessed)
            );
            assert_eq!(
                next_row.and_then(|item_row| item_row.not_assessed_reason),
                Some(NotAssessedReason::InvalidQuantity)
            );
            assert_eq!(next_row.and_then(|item_row| item_row.signal), None);
            assert_eq!(next_row.and_then(|item_row| item_row.excess_units), None);
        }

        let partial = match id {
            PolicyId::UnusedCapacityReservation => Evidence {
                reservation: Some(ReservationSignal {
                    usage_coverage: Some(COMPLETE_30_DAY_COVERAGE - 1),
                    ..valid.reservation.unwrap()
                }),
                ..valid
            },
            PolicyId::OverprovisionedAsgFloor => Evidence {
                asg: Some(AsgSignal {
                    schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE - 1),
                    ..valid.asg.unwrap()
                }),
                ..valid
            },
        };
        assert_eq!(
            assess(id, partial).outcome,
            Outcome::NotAssessed(NotAssessedReason::ShortObservation)
        );
    }

    let missing_schedule = Evidence {
        asg: Some(AsgSignal {
            schedule_coverage: None,
            ..asg().asg.unwrap()
        }),
        ..asg()
    };
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, missing_schedule).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let missing_health = Evidence {
        asg: Some(AsgSignal {
            health_policy_complete: false,
            ..asg().asg.unwrap()
        }),
        ..asg()
    };
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, missing_health).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingHealthPolicy)
    );
    let failover = Evidence {
        asg: Some(AsgSignal {
            failover_reserve: Some(true),
            ..asg().asg.unwrap()
        }),
        ..asg()
    };
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, failover).outcome,
        Outcome::Excluded(Exclusion::FailoverReserve)
    );
}

#[test]
fn public_consumer_keeps_nonzero_reservation_usage_as_no_match() {
    let active = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(4),
            peak_used_units: Some(1),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, active).outcome,
        Outcome::NoMatch,
    );
}

#[test]
fn public_consumer_rejects_negative_quantities() {
    let zero_reserved = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(0),
            peak_used_units: Some(0),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, zero_reserved).outcome,
        Outcome::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
    let used_over_reserved = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(1),
            peak_used_units: Some(2),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, used_over_reserved).outcome,
        Outcome::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
    let negative_used = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(1),
            peak_used_units: Some(-1),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, negative_used).outcome,
        Outcome::NotAssessed(NotAssessedReason::InvalidQuantity),
    );

    let negative_peak = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(1),
            peak_scheduled_demand: Some(-1),
            schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            health_policy_complete: true,
            failover_reserve: Some(false),
        }),
        ..asg()
    };
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, negative_peak).outcome,
        Outcome::NotAssessed(NotAssessedReason::InvalidQuantity),
    );
}

#[test]
fn duplicate_same_subject_report_rows_deduplicate_unit_evidence() {
    let report = consume_report(&[reservation(), reservation()]);
    assert_eq!(
        report.rows(),
        &[
            ReportEvidence {
                subject_id: SubjectId(101),
                policy_id: PolicyId::UnusedCapacityReservation,
                state: ReportState::Unpriced,
                signal: Some(SignalEvidence::UnusedReservation {
                    reserved_units: 4,
                    peak_used_units: 0,
                    lookback_days: 30,
                }),
                excess_units: Some(4),
                unpriced_reason: Some(UnpricedReason::NoAuthoritativeQuote),
                not_assessed_reason: None,
                exclusion: None,
            },
            ReportEvidence {
                subject_id: SubjectId(101),
                policy_id: PolicyId::OverprovisionedAsgFloor,
                state: ReportState::NotEligible,
                signal: None,
                excess_units: None,
                unpriced_reason: None,
                not_assessed_reason: None,
                exclusion: None,
            },
        ]
    );
}

#[test]
fn independent_unpriced_assessments_do_not_create_savings_authority() {
    let first = assess(PolicyId::UnusedCapacityReservation, reservation());
    let second = assess(PolicyId::UnusedCapacityReservation, reservation());
    let expected = Outcome::Unpriced {
        evidence: SignalEvidence::UnusedReservation {
            reserved_units: 4,
            peak_used_units: 0,
            lookback_days: 30,
        },
        excess_units: 4,
        reason: UnpricedReason::NoAuthoritativeQuote,
    };
    assert_eq!(first.outcome, expected);
    assert_eq!(second.outcome, expected);
}

#[test]
fn evidence_scope_recovery_restores_only_unit_findings_without_quote_authority() {
    for (id, invalid, valid, expected_evidence) in [
        (
            PolicyId::UnusedCapacityReservation,
            Evidence {
                observation: Some(Observation {
                    lookback_days: Some(30),
                    covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                    dependency_scope_complete: false,
                }),
                ..reservation()
            },
            reservation(),
            SignalEvidence::UnusedReservation {
                reserved_units: 4,
                peak_used_units: 0,
                lookback_days: 30,
            },
        ),
        (
            PolicyId::OverprovisionedAsgFloor,
            Evidence {
                observation: Some(Observation {
                    lookback_days: Some(30),
                    covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                    dependency_scope_complete: false,
                }),
                ..asg()
            },
            asg(),
            SignalEvidence::OverprovisionedAsg {
                min_size: 6,
                peak_scheduled_demand: 2,
                lookback_days: 30,
            },
        ),
    ] {
        assert_eq!(
            assess(id, invalid).outcome,
            Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
        );
        assert_eq!(
            assess(id, valid).outcome,
            Outcome::Unpriced {
                evidence: expected_evidence,
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
    }
}

#[test]
fn rejected_call_after_unpriced_result_does_not_reuse_excess_as_savings() {
    let cases = [
        (
            0,
            PolicyId::UnusedCapacityReservation,
            reservation(),
            Evidence {
                reservation: Some(ReservationSignal {
                    reserved_units: Some(4),
                    peak_used_units: None,
                    usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                }),
                ..reservation()
            },
            Outcome::NotAssessed(NotAssessedReason::MissingSignal),
        ),
        (
            0,
            PolicyId::UnusedCapacityReservation,
            reservation(),
            Evidence {
                observation: None,
                ..reservation()
            },
            Outcome::NotAssessed(NotAssessedReason::MissingObservation),
        ),
        (
            0,
            PolicyId::UnusedCapacityReservation,
            reservation(),
            Evidence {
                observation: Some(Observation {
                    lookback_days: None,
                    covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                    dependency_scope_complete: true,
                }),
                ..reservation()
            },
            Outcome::NotAssessed(NotAssessedReason::MissingObservation),
        ),
        (
            0,
            PolicyId::UnusedCapacityReservation,
            reservation(),
            Evidence {
                observation: Some(Observation {
                    lookback_days: Some(30),
                    covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                    dependency_scope_complete: false,
                }),
                ..reservation()
            },
            Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        (
            0,
            PolicyId::UnusedCapacityReservation,
            reservation(),
            Evidence {
                reservation: Some(ReservationSignal {
                    reserved_units: Some(4),
                    peak_used_units: Some(1),
                    usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                }),
                ..reservation()
            },
            Outcome::NoMatch,
        ),
        (
            1,
            PolicyId::OverprovisionedAsgFloor,
            asg(),
            Evidence {
                asg: Some(AsgSignal {
                    min_size: None,
                    peak_scheduled_demand: Some(2),
                    schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                    health_policy_complete: true,
                    failover_reserve: Some(false),
                }),
                ..asg()
            },
            Outcome::NotAssessed(NotAssessedReason::MissingSignal),
        ),
        (
            1,
            PolicyId::OverprovisionedAsgFloor,
            asg(),
            Evidence {
                observation: None,
                ..asg()
            },
            Outcome::NotAssessed(NotAssessedReason::MissingObservation),
        ),
        (
            1,
            PolicyId::OverprovisionedAsgFloor,
            asg(),
            Evidence {
                observation: Some(Observation {
                    lookback_days: None,
                    covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                    dependency_scope_complete: true,
                }),
                ..asg()
            },
            Outcome::NotAssessed(NotAssessedReason::MissingObservation),
        ),
        (
            1,
            PolicyId::OverprovisionedAsgFloor,
            asg(),
            Evidence {
                observation: Some(Observation {
                    lookback_days: Some(30),
                    covered_days: Some(COMPLETE_30_DAY_COVERAGE),
                    dependency_scope_complete: false,
                }),
                ..asg()
            },
            Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope),
        ),
        (
            1,
            PolicyId::OverprovisionedAsgFloor,
            asg(),
            Evidence {
                asg: Some(AsgSignal {
                    min_size: Some(2),
                    peak_scheduled_demand: Some(2),
                    schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                    health_policy_complete: true,
                    failover_reserve: Some(false),
                }),
                ..asg()
            },
            Outcome::NoMatch,
        ),
    ];

    for (index, id, valid, rejected, expected) in cases {
        assert_eq!(
            assess(id, valid).outcome,
            Outcome::Unpriced {
                evidence: match id {
                    PolicyId::UnusedCapacityReservation => SignalEvidence::UnusedReservation {
                        reserved_units: 4,
                        peak_used_units: 0,
                        lookback_days: 30
                    },
                    PolicyId::OverprovisionedAsgFloor => SignalEvidence::OverprovisionedAsg {
                        min_size: 6,
                        peak_scheduled_demand: 2,
                        lookback_days: 30
                    },
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
        assert_eq!(
            assess(id, rejected),
            Assessment {
                subject_id: rejected.subject_id,
                id,
                outcome: expected
            }
        );

        let batch = consume_subjects(&[rejected]);
        let mut batch_results = batch.iter();
        let expected_assessment = match index {
            0 => batch_results.next(),
            1 => {
                assert_eq!(
                    batch_results.next().map(|assessment| assessment.outcome),
                    Some(Outcome::NotEligible)
                );
                batch_results.next()
            }
            _ => None,
        };
        assert_eq!(batch.len(), 2);
        assert_eq!(
            expected_assessment.copied(),
            Some(Assessment {
                subject_id: rejected.subject_id,
                id,
                outcome: expected
            })
        );
        assert_eq!(
            batch_results.next().map(|assessment| assessment.outcome),
            if index == 0 {
                Some(Outcome::NotEligible)
            } else {
                None
            }
        );
    }

    let [reservation_result, asg_result] = assess_all(Evidence {
        exclusion: Some(Exclusion::Retention),
        ..reservation()
    });
    assert_eq!(
        reservation_result.outcome,
        Outcome::Excluded(Exclusion::Retention)
    );
    assert_eq!(asg_result.outcome, Outcome::NotEligible);
}

#[test]
fn public_batch_report_projects_subject_policy_and_unit_only_evidence() {
    let report = consume_report(&[asg(), reservation(), reservation(), asg()]);
    assert_eq!(report.rows().len(), 4);
    let mut report_rows = report.rows().iter().copied();
    assert_eq!(
        report_rows.next(),
        Some(ReportEvidence {
            subject_id: SubjectId(101),
            policy_id: PolicyId::UnusedCapacityReservation,
            state: ReportState::Unpriced,
            signal: Some(SignalEvidence::UnusedReservation {
                reserved_units: 4,
                peak_used_units: 0,
                lookback_days: 30,
            }),
            excess_units: Some(4),
            unpriced_reason: Some(UnpricedReason::NoAuthoritativeQuote),
            not_assessed_reason: None,
            exclusion: None,
        })
    );
    assert_eq!(
        report_rows.next(),
        Some(ReportEvidence {
            subject_id: SubjectId(101),
            policy_id: PolicyId::OverprovisionedAsgFloor,
            state: ReportState::NotEligible,
            signal: None,
            excess_units: None,
            unpriced_reason: None,
            not_assessed_reason: None,
            exclusion: None,
        })
    );
    assert_eq!(
        report_rows.next(),
        Some(ReportEvidence {
            subject_id: SubjectId(202),
            policy_id: PolicyId::UnusedCapacityReservation,
            state: ReportState::NotEligible,
            signal: None,
            excess_units: None,
            unpriced_reason: None,
            not_assessed_reason: None,
            exclusion: None,
        })
    );
    assert_eq!(
        report_rows.next(),
        Some(ReportEvidence {
            subject_id: SubjectId(202),
            policy_id: PolicyId::OverprovisionedAsgFloor,
            state: ReportState::Unpriced,
            signal: Some(SignalEvidence::OverprovisionedAsg {
                min_size: 6,
                peak_scheduled_demand: 2,
                lookback_days: 30,
            }),
            excess_units: Some(4),
            unpriced_reason: Some(UnpricedReason::NoAuthoritativeQuote),
            not_assessed_reason: None,
            exclusion: None,
        })
    );

    let valid_asg = consume_report(&[asg()]);
    let incomplete_asg = Evidence {
        observation: Some(Observation {
            lookback_days: Some(30),
            covered_days: Some(COMPLETE_30_DAY_COVERAGE),
            dependency_scope_complete: false,
        }),
        ..asg()
    };
    let rejected_asg = consume_report(&[incomplete_asg]);
    let valid_asg_row = valid_asg.rows().get(1);
    assert_eq!(
        valid_asg_row.map(|row| row.state),
        Some(ReportState::Unpriced)
    );
    assert_eq!(valid_asg_row.and_then(|row| row.excess_units), Some(4));
    let rejected_asg_row = rejected_asg.rows().get(1);
    assert_eq!(
        rejected_asg_row.map(|row| row.subject_id),
        Some(SubjectId(202))
    );
    assert_eq!(
        rejected_asg_row.map(|row| row.policy_id),
        Some(PolicyId::OverprovisionedAsgFloor)
    );
    assert_eq!(
        rejected_asg_row.map(|row| row.state),
        Some(ReportState::NotAssessed)
    );
    assert_eq!(
        rejected_asg_row.and_then(|row| row.not_assessed_reason),
        Some(NotAssessedReason::IncompleteDependencyScope)
    );
    assert_eq!(rejected_asg_row.and_then(|row| row.signal), None);
    assert_eq!(rejected_asg_row.and_then(|row| row.excess_units), None);
    assert_eq!(rejected_asg_row.and_then(|row| row.unpriced_reason), None);
    let recovered_asg = consume_report(&[asg()]);
    let recovered_asg_row = recovered_asg.rows().get(1);
    assert_eq!(
        recovered_asg_row.map(|row| row.state),
        Some(ReportState::Unpriced)
    );
    assert_eq!(recovered_asg_row.and_then(|row| row.excess_units), Some(4));
    assert_eq!(
        recovered_asg_row.and_then(|row| row.not_assessed_reason),
        None
    );
    assert_eq!(
        recovered_asg_row.and_then(|row| row.unpriced_reason),
        Some(UnpricedReason::NoAuthoritativeQuote)
    );
    assert_eq!(
        recovered_asg_row.and_then(|row| row.signal),
        Some(SignalEvidence::OverprovisionedAsg {
            min_size: 6,
            peak_scheduled_demand: 2,
            lookback_days: 30,
        })
    );

    let valid = consume_report(&[reservation()]);
    let invalid = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(4),
            peak_used_units: None,
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    let rejected = consume_report(&[invalid]);
    let valid_reservation_row = valid.rows().first();
    assert_eq!(
        valid_reservation_row.map(|row| row.state),
        Some(ReportState::Unpriced)
    );
    assert_eq!(
        valid_reservation_row.and_then(|row| row.excess_units),
        Some(4)
    );
    let rejected_reservation_row = rejected.rows().first();
    assert_eq!(
        rejected_reservation_row.map(|row| row.subject_id),
        Some(SubjectId(101))
    );
    assert_eq!(
        rejected_reservation_row.map(|row| row.policy_id),
        Some(PolicyId::UnusedCapacityReservation)
    );
    assert_eq!(
        rejected_reservation_row.map(|row| row.state),
        Some(ReportState::NotAssessed)
    );
    assert_eq!(
        rejected_reservation_row.and_then(|row| row.not_assessed_reason),
        Some(NotAssessedReason::MissingSignal)
    );
    assert_eq!(rejected_reservation_row.and_then(|row| row.exclusion), None);
    assert_eq!(rejected_reservation_row.and_then(|row| row.signal), None);
    assert_eq!(
        rejected_reservation_row.and_then(|row| row.excess_units),
        None
    );
    assert_eq!(
        rejected_reservation_row.and_then(|row| row.unpriced_reason),
        None
    );

    let recovered = consume_report(&[reservation()]);
    assert_eq!(
        recovered.rows().first(),
        Some(&ReportEvidence {
            subject_id: SubjectId(101),
            policy_id: PolicyId::UnusedCapacityReservation,
            state: ReportState::Unpriced,
            signal: Some(SignalEvidence::UnusedReservation {
                reserved_units: 4,
                peak_used_units: 0,
                lookback_days: 30,
            }),
            excess_units: Some(4),
            unpriced_reason: Some(UnpricedReason::NoAuthoritativeQuote),
            not_assessed_reason: None,
            exclusion: None,
        })
    );

    let conflict = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(5),
            peak_used_units: Some(0),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    let conflicted = consume_report(&[reservation(), conflict]);
    let conflicted_reservation_row = conflicted.rows().first();
    assert_eq!(
        conflicted_reservation_row.map(|row| row.subject_id),
        Some(SubjectId(101))
    );
    assert_eq!(
        conflicted_reservation_row.map(|row| row.policy_id),
        Some(PolicyId::UnusedCapacityReservation)
    );
    assert_eq!(
        conflicted_reservation_row.map(|row| row.state),
        Some(ReportState::NotAssessed)
    );
    assert_eq!(
        conflicted_reservation_row.and_then(|row| row.not_assessed_reason),
        Some(NotAssessedReason::ConflictingEvidence)
    );
    assert_eq!(conflicted_reservation_row.and_then(|row| row.signal), None);
    assert_eq!(
        conflicted_reservation_row.and_then(|row| row.excess_units),
        None
    );
    assert_eq!(
        conflicted_reservation_row.and_then(|row| row.unpriced_reason),
        None
    );
}

#[test]
fn public_batch_report_preserves_exclusion_reason() {
    let excluded = Evidence {
        exclusion: Some(Exclusion::Retention),
        ..reservation()
    };
    let report = consume_report(&[excluded]);
    let excluded_row = report.rows().first();
    assert_eq!(
        excluded_row.map(|row| row.state),
        Some(ReportState::Excluded)
    );
    assert_eq!(
        excluded_row.and_then(|row| row.exclusion),
        Some(Exclusion::Retention)
    );
    assert_eq!(excluded_row.and_then(|row| row.not_assessed_reason), None);
    assert_eq!(excluded_row.and_then(|row| row.signal), None);
    assert_eq!(excluded_row.and_then(|row| row.excess_units), None);
}

#[test]
fn public_consumer_protection_and_retention_preserve_each_policy_and_recover() {
    for (id, evidence, expected_signal) in [
        (
            PolicyId::UnusedCapacityReservation,
            reservation(),
            SignalEvidence::UnusedReservation {
                reserved_units: 4,
                peak_used_units: 0,
                lookback_days: 30,
            },
        ),
        (
            PolicyId::OverprovisionedAsgFloor,
            asg(),
            SignalEvidence::OverprovisionedAsg {
                min_size: 6,
                peak_scheduled_demand: 2,
                lookback_days: 30,
            },
        ),
    ] {
        let accepted = assess(id, evidence);
        assert_eq!(accepted.id, id);
        assert_eq!(
            accepted.outcome,
            Outcome::Unpriced {
                evidence: expected_signal,
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );

        for exclusion in [Exclusion::Protection, Exclusion::Retention] {
            let controlled = Evidence {
                exclusion: Some(exclusion),
                ..evidence
            };
            let excluded = assess(id, controlled);
            assert_eq!(excluded.subject_id, evidence.subject_id);
            assert_eq!(excluded.id, id);
            assert_eq!(excluded.outcome, Outcome::Excluded(exclusion));

            let excluded_row = consume_report(&[controlled])
                .rows()
                .iter()
                .find(|row| row.policy_id == id)
                .map(|row| {
                    (
                        row.subject_id,
                        row.policy_id,
                        row.state,
                        row.signal,
                        row.excess_units,
                        row.unpriced_reason,
                        row.not_assessed_reason,
                        row.exclusion,
                    )
                });
            assert_eq!(
                excluded_row,
                Some((
                    evidence.subject_id,
                    id,
                    ReportState::Excluded,
                    None,
                    None,
                    None,
                    None,
                    Some(exclusion),
                ))
            );

            let recovered = assess(id, evidence);
            assert_eq!(recovered, accepted);
            let recovered_row = consume_report(&[evidence])
                .rows()
                .iter()
                .find(|row| row.policy_id == id)
                .map(|row| {
                    (
                        row.state,
                        row.signal,
                        row.excess_units,
                        row.unpriced_reason,
                        row.exclusion,
                    )
                });
            assert_eq!(
                recovered_row,
                Some((
                    ReportState::Unpriced,
                    Some(expected_signal),
                    Some(4),
                    Some(UnpricedReason::NoAuthoritativeQuote),
                    None,
                ))
            );
        }
    }
}

#[test]
fn active_reservation_and_asg_counterexamples_do_not_match() {
    let active_reservation = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(4),
            peak_used_units: Some(1),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    assert_eq!(
        assess(PolicyId::UnusedCapacityReservation, active_reservation).outcome,
        Outcome::NoMatch
    );
    let active_reservation_row = consume_report(&[active_reservation])
        .rows()
        .iter()
        .find(|row| row.policy_id == PolicyId::UnusedCapacityReservation)
        .copied();
    assert_eq!(
        active_reservation_row,
        Some(ReportEvidence {
            subject_id: SubjectId(101),
            policy_id: PolicyId::UnusedCapacityReservation,
            state: ReportState::NoMatch,
            signal: None,
            excess_units: None,
            unpriced_reason: None,
            not_assessed_reason: None,
            exclusion: None,
        })
    );

    let active_asg = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(4),
            peak_scheduled_demand: Some(3),
            schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            health_policy_complete: true,
            failover_reserve: Some(false),
        }),
        ..asg()
    };
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, active_asg).outcome,
        Outcome::NoMatch
    );
    let active_asg_row = consume_report(&[active_asg])
        .rows()
        .iter()
        .find(|row| row.policy_id == PolicyId::OverprovisionedAsgFloor)
        .copied();
    assert_eq!(
        active_asg_row,
        Some(ReportEvidence {
            subject_id: SubjectId(202),
            policy_id: PolicyId::OverprovisionedAsgFloor,
            state: ReportState::NoMatch,
            signal: None,
            excess_units: None,
            unpriced_reason: None,
            not_assessed_reason: None,
            exclusion: None,
        })
    );

    let demand_above_floor = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(3),
            peak_scheduled_demand: Some(3),
            schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            health_policy_complete: true,
            failover_reserve: Some(false),
        }),
        ..asg()
    };
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, demand_above_floor).outcome,
        Outcome::NoMatch
    );
    let scheduled_demand_three = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(4),
            peak_scheduled_demand: Some(3),
            schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            health_policy_complete: true,
            failover_reserve: Some(false),
        }),
        ..asg()
    };
    assert_eq!(
        assess(PolicyId::OverprovisionedAsgFloor, scheduled_demand_three).outcome,
        Outcome::NoMatch
    );
}

#[test]
fn public_batch_consumer_rejects_other_and_conflicting_observations() {
    let other = Evidence {
        kind: SubjectKind::Other,
        ..reservation()
    };
    for id in [
        PolicyId::UnusedCapacityReservation,
        PolicyId::OverprovisionedAsgFloor,
    ] {
        assert_eq!(assess(id, other).outcome, Outcome::NotEligible);
    }
    let both_types_same_subject = [
        reservation(),
        Evidence {
            subject_id: SubjectId(101),
            ..asg()
        },
    ];
    let mixed = consume_subjects(&both_types_same_subject);
    assert_eq!(mixed.len(), 2);
    assert_eq!(mixed[0].id, PolicyId::UnusedCapacityReservation);
    assert_eq!(
        mixed[0].outcome,
        assess(PolicyId::UnusedCapacityReservation, reservation()).outcome
    );
    assert_eq!(mixed[1].id, PolicyId::OverprovisionedAsgFloor);
    assert_eq!(
        mixed[1].outcome,
        assess(PolicyId::OverprovisionedAsgFloor, asg()).outcome
    );
    let other_rows = consume_subjects(&[other]);
    assert_eq!(other_rows.len(), 2);
    assert!(
        other_rows
            .iter()
            .all(|row| row.outcome == Outcome::NotEligible)
    );
    let other_report = consume_report(&[other]);
    assert!(other_report.rows().iter().all(|row| {
        row.state == ReportState::NotEligible && row.signal.is_none() && row.excess_units.is_none()
    }));
    let mut sorted_other = other_report.rows().to_vec();
    sorted_other.sort_by_key(|row| row.policy_id.as_str());
    assert!(sorted_other.iter().all(|row| {
        row.subject_id == other.subject_id
            && row.state == ReportState::NotEligible
            && row.signal.is_none()
            && row.excess_units.is_none()
    }));

    let short_observation = Evidence {
        observation: Some(Observation {
            lookback_days: Some(29),
            ..reservation().observation.unwrap()
        }),
        ..reservation()
    };
    for rows in [
        [reservation(), short_observation],
        [short_observation, reservation()],
    ] {
        let outcomes = consume_subjects(&rows);
        assert_eq!(
            outcomes[0].outcome,
            Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }
    let protected = Evidence {
        exclusion: Some(Exclusion::Protection),
        ..reservation()
    };
    for rows in [[reservation(), protected], [protected, reservation()]] {
        let outcomes = consume_subjects(&rows);
        assert_eq!(
            outcomes[0].outcome,
            Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }
    let incomplete_scope = Evidence {
        observation: Some(Observation {
            dependency_scope_complete: false,
            ..reservation().observation.unwrap()
        }),
        ..reservation()
    };
    for rows in [
        [reservation(), incomplete_scope],
        [incomplete_scope, reservation()],
    ] {
        let outcomes = consume_subjects(&rows);
        assert_eq!(
            outcomes[0].outcome,
            Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }
}

#[test]
fn public_batch_consumer_emits_one_result_per_subject_and_policy_and_withholds_conflicts() {
    let rows = [reservation(), reservation(), asg(), asg()];
    let results = consume_subjects(&rows);
    assert_eq!(results.len(), 4);
    assert_eq!(
        results
            .first()
            .zip(results.get(1))
            .map(|(first, second)| (first.id, second.id)),
        Some((
            PolicyId::UnusedCapacityReservation,
            PolicyId::OverprovisionedAsgFloor
        ))
    );
    assert_eq!(
        results
            .get(2)
            .zip(results.get(3))
            .map(|(third, fourth)| (third.id, fourth.id)),
        Some((
            PolicyId::UnusedCapacityReservation,
            PolicyId::OverprovisionedAsgFloor
        ))
    );
    assert_eq!(
        results.first().map(|assessment| assessment.outcome),
        Some(Outcome::Unpriced {
            evidence: SignalEvidence::UnusedReservation {
                reserved_units: 4,
                peak_used_units: 0,
                lookback_days: 30
            },
            excess_units: 4,
            reason: UnpricedReason::NoAuthoritativeQuote,
        })
    );
    assert_eq!(
        results.get(1).map(|assessment| assessment.outcome),
        Some(Outcome::NotEligible)
    );
    assert_eq!(
        results.get(2).map(|assessment| assessment.outcome),
        Some(Outcome::NotEligible)
    );
    assert_eq!(
        results.get(3).map(|assessment| assessment.outcome),
        Some(Outcome::Unpriced {
            evidence: SignalEvidence::OverprovisionedAsg {
                min_size: 6,
                peak_scheduled_demand: 2,
                lookback_days: 30
            },
            excess_units: 4,
            reason: UnpricedReason::NoAuthoritativeQuote,
        })
    );

    let conflict = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(3),
            peak_used_units: Some(0),
            usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
        }),
        ..reservation()
    };
    for current_rows in [[reservation(), conflict], [conflict, reservation()]] {
        let next_results = consume_subjects(&current_rows);
        assert_eq!(
            next_results.as_slice(),
            &[
                Assessment {
                    subject_id: SubjectId(101),
                    id: PolicyId::UnusedCapacityReservation,
                    outcome: Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence),
                },
                Assessment {
                    subject_id: SubjectId(101),
                    id: PolicyId::OverprovisionedAsgFloor,
                    outcome: Outcome::NotEligible,
                },
            ]
        );
    }

    let asg_conflict = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(7),
            peak_scheduled_demand: Some(2),
            schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            health_policy_complete: true,
            failover_reserve: Some(false),
        }),
        ..asg()
    };
    for current_rows in [[asg(), asg_conflict], [asg_conflict, asg()]] {
        let next_results = consume_subjects(&current_rows);
        assert_eq!(
            next_results.as_slice(),
            &[
                Assessment {
                    subject_id: SubjectId(202),
                    id: PolicyId::UnusedCapacityReservation,
                    outcome: Outcome::NotEligible,
                },
                Assessment {
                    subject_id: SubjectId(202),
                    id: PolicyId::OverprovisionedAsgFloor,
                    outcome: Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence),
                },
            ]
        );
    }
}

proptest::proptest! {
    #![proptest_config(proptest::test_runner::Config {
        cases: 96,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1EC_0205),
        ..proptest::test_runner::Config::default()
    })]

    #[test]
    fn bounded_policy_inputs_match_independent_oracle_and_batch_order(
        left in -64_i128..=64,
        right in -64_i128..=64,
    ) {
        let reservation_outcome = |reserved: i128, used: i128| {
            if reserved <= 0 || used < 0 || used > reserved {
                Outcome::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if used != 0 {
                Outcome::NoMatch
            } else {
                Outcome::Unpriced {
                    evidence: SignalEvidence::UnusedReservation {
                        reserved_units: reserved,
                        peak_used_units: used,
                        lookback_days: 30,
                    },
                    excess_units: reserved,
                    reason: UnpricedReason::NoAuthoritativeQuote,
                }
            }
        };
        let asg_outcome = |min_size: i128, peak: i128| {
            if min_size < 0 || peak < 0 {
                Outcome::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if min_size < 4 || peak > 2 {
                Outcome::NoMatch
            } else {
                match min_size.checked_sub(peak) {
                    Some(excess_units) => Outcome::Unpriced {
                        evidence: SignalEvidence::OverprovisionedAsg {
                            min_size,
                            peak_scheduled_demand: peak,
                            lookback_days: 30,
                        },
                        excess_units,
                        reason: UnpricedReason::NoAuthoritativeQuote,
                    },
                    None => Outcome::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                }
            }
        };

        let reservation_left = Evidence {
            subject_id: SubjectId(101),
            reservation: Some(ReservationSignal {
                reserved_units: Some(left),
                peak_used_units: Some(right),
                usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            }),
            ..reservation()
        };
        let reservation_right = Evidence {
            subject_id: SubjectId(102),
            reservation: Some(ReservationSignal {
                reserved_units: Some(right),
                peak_used_units: Some(left),
                usage_coverage: Some(COMPLETE_30_DAY_COVERAGE),
            }),
            ..reservation()
        };
        let asg_left = Evidence {
            subject_id: SubjectId(201),
            asg: Some(AsgSignal {
                min_size: Some(left),
                peak_scheduled_demand: Some(right),
                schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                health_policy_complete: true,
                failover_reserve: Some(false),
            }),
            ..asg()
        };
        let asg_right = Evidence {
            subject_id: SubjectId(202),
            asg: Some(AsgSignal {
                min_size: Some(right),
                peak_scheduled_demand: Some(left),
                schedule_coverage: Some(COMPLETE_30_DAY_COVERAGE),
                health_policy_complete: true,
                failover_reserve: Some(false),
            }),
            ..asg()
        };

        let reservation_left_outcome = reservation_outcome(left, right);
        let reservation_right_outcome = reservation_outcome(right, left);
        let asg_left_outcome = asg_outcome(left, right);
        let asg_right_outcome = asg_outcome(right, left);
        proptest::prop_assert_eq!(
            assess(PolicyId::UnusedCapacityReservation, reservation_left).outcome,
            reservation_left_outcome,
        );
        proptest::prop_assert_eq!(
            assess(PolicyId::UnusedCapacityReservation, reservation_right).outcome,
            reservation_right_outcome,
        );
        proptest::prop_assert_eq!(
            assess(PolicyId::OverprovisionedAsgFloor, asg_left).outcome,
            asg_left_outcome,
        );
        proptest::prop_assert_eq!(
            assess(PolicyId::OverprovisionedAsgFloor, asg_right).outcome,
            asg_right_outcome,
        );

        let rows = [reservation_left, reservation_right, asg_left, asg_right];
        let reversed = [asg_right, asg_left, reservation_right, reservation_left];
        let expected = vec![
            Assessment { subject_id: SubjectId(101), id: PolicyId::UnusedCapacityReservation, outcome: reservation_left_outcome },
            Assessment { subject_id: SubjectId(101), id: PolicyId::OverprovisionedAsgFloor, outcome: Outcome::NotEligible },
            Assessment { subject_id: SubjectId(102), id: PolicyId::UnusedCapacityReservation, outcome: reservation_right_outcome },
            Assessment { subject_id: SubjectId(102), id: PolicyId::OverprovisionedAsgFloor, outcome: Outcome::NotEligible },
            Assessment { subject_id: SubjectId(201), id: PolicyId::UnusedCapacityReservation, outcome: Outcome::NotEligible },
            Assessment { subject_id: SubjectId(201), id: PolicyId::OverprovisionedAsgFloor, outcome: asg_left_outcome },
            Assessment { subject_id: SubjectId(202), id: PolicyId::UnusedCapacityReservation, outcome: Outcome::NotEligible },
            Assessment { subject_id: SubjectId(202), id: PolicyId::OverprovisionedAsgFloor, outcome: asg_right_outcome },
        ];
        proptest::prop_assert_eq!(&consume_subjects(&rows), &expected);
        proptest::prop_assert_eq!(&consume_subjects(&reversed), &expected);
    }
}
