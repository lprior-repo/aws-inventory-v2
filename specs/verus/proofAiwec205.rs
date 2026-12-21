#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wec205.rs"]
mod wec205;

use vstd::prelude::*;
use wec205::*;

verus! {

pub open spec fn reservation_evidence() -> Evidence {
    Evidence {
        subject_id: SubjectId(101),
        kind: SubjectKind::CapacityReservation,
        observation: Some(Observation { lookback_days: Some(30), dependency_scope_complete: true }),
        reservation: Some(ReservationSignal { reserved_units: Some(4), peak_used_units: Some(0) }),
        asg: None,
        exclusion: None,
    }
}

pub open spec fn asg_evidence() -> Evidence {
    Evidence {
        subject_id: SubjectId(202),
        kind: SubjectKind::AutoScalingGroup,
        observation: Some(Observation { lookback_days: Some(30), dependency_scope_complete: true }),
        reservation: None,
        asg: Some(AsgSignal { min_size: Some(6), peak_in_service: Some(2) }),
        exclusion: None,
    }
}

fn reservation_excess_reports_only_under_its_id() {
    assert(consume(PolicyId::UnusedCapacityReservation, reservation_evidence()) == Assessment {
        id: PolicyId::UnusedCapacityReservation,
        outcome: Outcome::Unpriced {
            evidence: SignalEvidence::UnusedReservation {
                reserved_units: 4,
                peak_used_units: 0,
                lookback_days: 30,
            },
            excess_units: 4,
            reason: UnpricedReason::NoAuthoritativeQuote,
        },
    });
    assert(consume(PolicyId::OverprovisionedAsgFloor, reservation_evidence()).outcome
        == Outcome::NotEligible);
}

fn asg_excess_reports_only_under_its_id() {
    assert(consume(PolicyId::OverprovisionedAsgFloor, asg_evidence()) == Assessment {
        id: PolicyId::OverprovisionedAsgFloor,
        outcome: Outcome::Unpriced {
            evidence: SignalEvidence::OverprovisionedAsg {
                min_size: 6,
                peak_in_service: 2,
                lookback_days: 30,
            },
            excess_units: 4,
            reason: UnpricedReason::NoAuthoritativeQuote,
        },
    });
    assert(consume(PolicyId::UnusedCapacityReservation, asg_evidence()).outcome
        == Outcome::NotEligible);
}

fn production_linked_reservation_scope_recovery_stays_unpriced_without_authoritative_quote() {
    let bad = Evidence {
        observation: Some(
            Observation { lookback_days: Some(30), dependency_scope_complete: false },
        ),
        ..reservation_evidence()
    };
    assert(consume(PolicyId::UnusedCapacityReservation, bad).outcome == Outcome::NotAssessed(
        NotAssessedReason::IncompleteDependencyScope,
    ));
    let recovered = consume(PolicyId::UnusedCapacityReservation, reservation_evidence());
    assert(recovered.outcome == Outcome::Unpriced {
        evidence: SignalEvidence::UnusedReservation {
            reserved_units: 4,
            peak_used_units: 0,
            lookback_days: 30,
        },
        excess_units: 4,
        reason: UnpricedReason::NoAuthoritativeQuote,
    });
    let bad_asg = Evidence {
        observation: Some(
            Observation { lookback_days: Some(30), dependency_scope_complete: false },
        ),
        ..asg_evidence()
    };
    assert(consume(PolicyId::OverprovisionedAsgFloor, bad_asg).outcome == Outcome::NotAssessed(
        NotAssessedReason::IncompleteDependencyScope,
    ));
    assert(consume(PolicyId::OverprovisionedAsgFloor, asg_evidence()).outcome == Outcome::Unpriced {
        evidence: SignalEvidence::OverprovisionedAsg {
            min_size: 6,
            peak_in_service: 2,
            lookback_days: 30,
        },
        excess_units: 4,
        reason: UnpricedReason::NoAuthoritativeQuote,
    });
}

fn incomplete_scope_remains_not_assessed_and_quote_is_unavailable() {
    let good = consume(PolicyId::UnusedCapacityReservation, reservation_evidence());
    assert(good.outcome == Outcome::Unpriced {
        evidence: SignalEvidence::UnusedReservation {
            reserved_units: 4,
            peak_used_units: 0,
            lookback_days: 30,
        },
        excess_units: 4,
        reason: UnpricedReason::NoAuthoritativeQuote,
    });
    let bad = Evidence {
        observation: Some(
            Observation { lookback_days: Some(30), dependency_scope_complete: false },
        ),
        ..reservation_evidence()
    };
    let rejected = consume(PolicyId::UnusedCapacityReservation, bad);
    assert(rejected.id == PolicyId::UnusedCapacityReservation);
    assert(rejected.outcome == Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope));
}

fn active_reservation_counterexample_never_matches() {
    let active = Evidence {
        reservation: Some(ReservationSignal { reserved_units: Some(4), peak_used_units: Some(1) }),
        ..reservation_evidence()
    };
    assert(consume(PolicyId::UnusedCapacityReservation, active).outcome == Outcome::NoMatch);
}

fn active_asg_counterexample_never_matches() {
    let active = Evidence {
        asg: Some(AsgSignal { min_size: Some(2), peak_in_service: Some(2) }),
        ..asg_evidence()
    };
    assert(consume(PolicyId::OverprovisionedAsgFloor, active).outcome == Outcome::NoMatch);
}

fn missing_signal_and_interval_never_become_priced() {
    let good = consume(PolicyId::OverprovisionedAsgFloor, asg_evidence());
    assert(good.outcome == Outcome::Unpriced {
        evidence: SignalEvidence::OverprovisionedAsg {
            min_size: 6,
            peak_in_service: 2,
            lookback_days: 30,
        },
        excess_units: 4,
        reason: UnpricedReason::NoAuthoritativeQuote,
    });
    let missing_signal = Evidence { asg: None, ..asg_evidence() };
    let missing_interval = Evidence { observation: None, ..asg_evidence() };
    let missing_scope = Evidence {
        observation: Some(
            Observation { lookback_days: Some(30), dependency_scope_complete: false },
        ),
        ..asg_evidence()
    };
    assert(consume(PolicyId::OverprovisionedAsgFloor, missing_signal).outcome
        == Outcome::NotAssessed(NotAssessedReason::MissingSignal));
    assert(consume(PolicyId::OverprovisionedAsgFloor, missing_interval).outcome
        == Outcome::NotAssessed(NotAssessedReason::MissingObservation));
    assert(consume(PolicyId::OverprovisionedAsgFloor, missing_scope).outcome
        == Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope));
}

} // verus!
