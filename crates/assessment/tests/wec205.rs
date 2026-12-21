//! Consumer-boundary regressions for the public EC2-05 assessment API.

use inventory_assessment::waste::wec205::{
    AsgSignal, Assessment, Evidence, Exclusion, NotAssessedReason, Observation, Outcome, PolicyId,
    ReservationSignal, SignalEvidence, SubjectId, SubjectKind, UnpricedReason, assess_all, consume,
    consume_subjects,
};

fn reservation() -> Evidence {
    Evidence {
        subject_id: SubjectId(101),
        kind: SubjectKind::CapacityReservation,
        observation: Some(Observation {
            lookback_days: Some(30),
            dependency_scope_complete: true,
        }),
        reservation: Some(ReservationSignal {
            reserved_units: Some(4),
            peak_used_units: Some(0),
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
            dependency_scope_complete: true,
        }),
        reservation: None,
        asg: Some(AsgSignal {
            min_size: Some(6),
            peak_in_service: Some(2),
        }),
        exclusion: None,
    }
}

#[test]
fn public_consumer_reports_only_matching_id_and_evidenced_excess() {
    assert_eq!(
        consume(PolicyId::UnusedCapacityReservation, reservation()),
        Assessment {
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
        consume(PolicyId::OverprovisionedAsgFloor, reservation()).outcome,
        Outcome::NotEligible
    );
    assert_eq!(
        consume(PolicyId::OverprovisionedAsgFloor, asg()),
        Assessment {
            id: PolicyId::OverprovisionedAsgFloor,
            outcome: Outcome::Unpriced {
                evidence: SignalEvidence::OverprovisionedAsg {
                    min_size: 6,
                    peak_in_service: 2,
                    lookback_days: 30
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            },
        }
    );
    assert_eq!(
        consume(PolicyId::UnusedCapacityReservation, asg()).outcome,
        Outcome::NotEligible
    );
    assert_eq!(
        consume(PolicyId::UnusedCapacityReservation, reservation()).outcome,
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

#[test]
fn both_policy_scope_failures_recover_only_to_unpriced_without_quote_authority() {
    for (id, invalid, valid, expected_evidence) in [
        (
            PolicyId::UnusedCapacityReservation,
            Evidence {
                observation: Some(Observation {
                    lookback_days: Some(30),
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
                    dependency_scope_complete: false,
                }),
                ..asg()
            },
            asg(),
            SignalEvidence::OverprovisionedAsg {
                min_size: 6,
                peak_in_service: 2,
                lookback_days: 30,
            },
        ),
    ] {
        assert_eq!(
            consume(id, invalid).outcome,
            Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope)
        );
        assert_eq!(
            consume(id, valid).outcome,
            Outcome::Unpriced {
                evidence: expected_evidence,
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
    }
}

#[test]
fn rejected_call_after_unpriced_result_does_not_reuse_savings() {
    let cases = [
        (
            0,
            PolicyId::UnusedCapacityReservation,
            reservation(),
            Evidence {
                reservation: Some(ReservationSignal {
                    reserved_units: Some(4),
                    peak_used_units: None,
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
                    peak_in_service: Some(2),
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
                    peak_in_service: Some(2),
                }),
                ..asg()
            },
            Outcome::NoMatch,
        ),
    ];

    for (index, id, valid, rejected, expected) in cases {
        assert_eq!(
            consume(id, valid).outcome,
            Outcome::Unpriced {
                evidence: match id {
                    PolicyId::UnusedCapacityReservation => SignalEvidence::UnusedReservation {
                        reserved_units: 4,
                        peak_used_units: 0,
                        lookback_days: 30
                    },
                    PolicyId::OverprovisionedAsgFloor => SignalEvidence::OverprovisionedAsg {
                        min_size: 6,
                        peak_in_service: 2,
                        lookback_days: 30
                    },
                },
                excess_units: 4,
                reason: UnpricedReason::NoAuthoritativeQuote,
            }
        );
        assert_eq!(
            consume(id, rejected),
            Assessment {
                id,
                outcome: expected
            }
        );

        let batch = consume_subjects(&[rejected]);
        assert_eq!(batch.len(), 2);
        assert_eq!(
            batch[index],
            Assessment {
                id,
                outcome: expected
            }
        );
        assert_eq!(batch[1 - index].outcome, Outcome::NotEligible);
    }

    let all = assess_all(Evidence {
        exclusion: Some(Exclusion::Retention),
        ..reservation()
    });
    assert_eq!(all[0].outcome, Outcome::Excluded(Exclusion::Retention));
    assert_eq!(all[1].outcome, Outcome::NotEligible);
}

#[test]
fn active_reservation_and_asg_counterexamples_do_not_match() {
    let active_reservation = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(4),
            peak_used_units: Some(1),
        }),
        ..reservation()
    };
    assert_eq!(
        consume(PolicyId::UnusedCapacityReservation, active_reservation).outcome,
        Outcome::NoMatch
    );

    let active_asg = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(2),
            peak_in_service: Some(2),
        }),
        ..asg()
    };
    assert_eq!(
        consume(PolicyId::OverprovisionedAsgFloor, active_asg).outcome,
        Outcome::NoMatch
    );

    let demand_above_floor = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(2),
            peak_in_service: Some(3),
        }),
        ..asg()
    };
    assert_eq!(
        consume(PolicyId::OverprovisionedAsgFloor, demand_above_floor).outcome,
        Outcome::NoMatch
    );
}

#[test]
fn batch_consumer_emits_one_result_per_subject_and_policy_and_withholds_conflicts() {
    let rows = [reservation(), reservation(), asg(), asg()];
    let results = consume_subjects(&rows);
    assert_eq!(results.len(), 4);
    assert_eq!(
        (results[0].id, results[1].id),
        (
            PolicyId::UnusedCapacityReservation,
            PolicyId::OverprovisionedAsgFloor
        )
    );
    assert_eq!(
        (results[2].id, results[3].id),
        (
            PolicyId::UnusedCapacityReservation,
            PolicyId::OverprovisionedAsgFloor
        )
    );
    assert_eq!(
        results[0].outcome,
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
    assert_eq!(results[1].outcome, Outcome::NotEligible);
    assert_eq!(results[2].outcome, Outcome::NotEligible);
    assert_eq!(
        results[3].outcome,
        Outcome::Unpriced {
            evidence: SignalEvidence::OverprovisionedAsg {
                min_size: 6,
                peak_in_service: 2,
                lookback_days: 30
            },
            excess_units: 4,
            reason: UnpricedReason::NoAuthoritativeQuote,
        }
    );

    let conflict = Evidence {
        reservation: Some(ReservationSignal {
            reserved_units: Some(3),
            peak_used_units: Some(0),
        }),
        ..reservation()
    };
    for rows in [[reservation(), conflict], [conflict, reservation()]] {
        let results = consume_subjects(&rows);
        assert_eq!(results.len(), 2);
        assert_eq!(
            results[0].outcome,
            Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
        assert_eq!(results[1].outcome, Outcome::NotEligible);
    }

    let asg_conflict = Evidence {
        asg: Some(AsgSignal {
            min_size: Some(7),
            peak_in_service: Some(2),
        }),
        ..asg()
    };
    for rows in [[asg(), asg_conflict], [asg_conflict, asg()]] {
        let results = consume_subjects(&rows);
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].outcome, Outcome::NotEligible);
        assert_eq!(
            results[1].outcome,
            Outcome::NotAssessed(NotAssessedReason::ConflictingEvidence)
        );
    }
}
