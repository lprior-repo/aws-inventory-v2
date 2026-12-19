//! Bounded Kani checks for the two real EC2-05 decisions.
use super::{
    assess, AsgSignal, Evidence,     NotAssessedReason, Observation, Outcome, PolicyId,
    PriceEvidence, PriceUnit, ReservationSignal, SignalEvidence, SubjectId, SubjectKind,
};

fn reservation(units: i128, used: i128, rate: i128) -> Evidence {
    Evidence {
        subject_id: SubjectId(1),
        kind: SubjectKind::CapacityReservation,
        observation: Some(Observation { lookback_days: Some(14), dependency_scope_complete: true }),
        reservation: Some(ReservationSignal { reserved_units: Some(units), peak_used_units: Some(used) }),
        asg: None,
        price: Some(PriceEvidence { subject_id: SubjectId(1), policy_id: PolicyId::UnusedCapacityReservation, unit: PriceUnit::ReservationUnitMonth, monthly_rate_cents: rate }),
        exclusion: None,
    }
}

fn asg(minimum: i128, peak: i128, rate: i128) -> Evidence {
    Evidence {
        subject_id: SubjectId(2),
        kind: SubjectKind::AutoScalingGroup,
        observation: Some(Observation { lookback_days: Some(14), dependency_scope_complete: true }),
        reservation: None,
        asg: Some(AsgSignal { min_size: Some(minimum), peak_in_service: Some(peak) }),
        price: Some(PriceEvidence { subject_id: SubjectId(2), policy_id: PolicyId::OverprovisionedAsgFloor, unit: PriceUnit::InstanceMonth, monthly_rate_cents: rate }),
        exclusion: None,
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn reservation_threshold_and_active_counterexample() {
    let exact = assess(PolicyId::UnusedCapacityReservation, reservation(1, 0, 100));
    assert_eq!(exact.outcome, Outcome::Priced { evidence: SignalEvidence::UnusedReservation { reserved_units: 1, peak_used_units: 0, lookback_days: 14 }, excess_units: 1, price: PriceEvidence { subject_id: SubjectId(1), policy_id: PolicyId::UnusedCapacityReservation, unit: PriceUnit::ReservationUnitMonth, monthly_rate_cents: 100 }, monthly_component_cents: 100 });
    let below = assess(PolicyId::UnusedCapacityReservation, reservation(0, 0, 100));
    assert_eq!(below.outcome, Outcome::NotAssessed(super::NotAssessedReason::InvalidQuantity));
    let active = assess(PolicyId::UnusedCapacityReservation, reservation(4, 1, 100));
    assert_eq!(active.outcome, Outcome::NoMatch);
    kani::cover!(matches!(exact.outcome, Outcome::Priced { .. }));
    kani::cover!(matches!(active.outcome, Outcome::NoMatch));
}

#[kani::proof]
#[kani::unwind(4)]
fn asg_exact_threshold_and_below_threshold() {
    let exact = assess(PolicyId::OverprovisionedAsgFloor, asg(1, 0, 100));
    assert_eq!(exact.outcome, Outcome::Priced { evidence: SignalEvidence::OverprovisionedAsg { min_size: 1, peak_in_service: 0, lookback_days: 14 }, excess_units: 1, price: PriceEvidence { subject_id: SubjectId(2), policy_id: PolicyId::OverprovisionedAsgFloor, unit: PriceUnit::InstanceMonth, monthly_rate_cents: 100 }, monthly_component_cents: 100 });
    let equal = assess(PolicyId::OverprovisionedAsgFloor, asg(1, 1, 100));
    assert_eq!(equal.outcome, Outcome::NoMatch);
    kani::cover!(matches!(exact.outcome, Outcome::Priced { .. }));
    kani::cover!(matches!(equal.outcome, Outcome::NoMatch));
}

#[kani::proof]
#[kani::unwind(4)]
fn missing_dependency_scope_never_saves_after_valid_evidence() {
    let valid = assess(PolicyId::OverprovisionedAsgFloor, asg(2, 1, 100));
    assert!(matches!(valid.outcome, Outcome::Priced { .. }));
    let incomplete = Evidence {
        observation: Some(Observation { lookback_days: Some(14), dependency_scope_complete: false }),
        ..asg(2, 1, 100)
    };
    let rejected = assess(PolicyId::OverprovisionedAsgFloor, incomplete);
    assert_eq!(rejected.outcome, Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope));
    assert!(!matches!(rejected.outcome, Outcome::Priced { .. }));
    kani::cover!(matches!(valid.outcome, Outcome::Priced { .. }));
    kani::cover!(matches!(rejected.outcome, Outcome::NotAssessed(_)));
}

#[kani::proof]
#[kani::unwind(4)]
fn duplicate_evidence_and_both_cleanup_exclusions_are_safe() {
    let evidence = reservation(3, 0, 50);
    assert_eq!(assess(PolicyId::UnusedCapacityReservation, evidence),
        assess(PolicyId::UnusedCapacityReservation, evidence));
    for exclusion in [super::Exclusion::Protection, super::Exclusion::Retention] {
        let excluded = Evidence { exclusion: Some(exclusion), ..evidence };
        assert_eq!(assess(PolicyId::UnusedCapacityReservation, excluded).outcome,
            Outcome::Excluded(exclusion));
    }
    let asg_evidence = asg(3, 1, 50);
    for exclusion in [super::Exclusion::Protection, super::Exclusion::Retention] {
        let excluded = Evidence { exclusion: Some(exclusion), ..asg_evidence };
        assert_eq!(assess(PolicyId::OverprovisionedAsgFloor, excluded).outcome,
            Outcome::Excluded(exclusion));
    }
    kani::cover!(matches!(assess(PolicyId::UnusedCapacityReservation, evidence).outcome, Outcome::Priced { .. }));
    kani::cover!(matches!(assess(PolicyId::UnusedCapacityReservation, Evidence { exclusion: Some(super::Exclusion::Protection), ..evidence }).outcome, Outcome::Excluded(super::Exclusion::Protection)));
    kani::cover!(matches!(assess(PolicyId::UnusedCapacityReservation, Evidence { exclusion: Some(super::Exclusion::Retention), ..evidence }).outcome, Outcome::Excluded(super::Exclusion::Retention)));
    kani::cover!(matches!(assess(PolicyId::OverprovisionedAsgFloor, Evidence { exclusion: Some(super::Exclusion::Protection), ..asg_evidence }).outcome, Outcome::Excluded(super::Exclusion::Protection)));
    kani::cover!(matches!(assess(PolicyId::OverprovisionedAsgFloor, Evidence { exclusion: Some(super::Exclusion::Retention), ..asg_evidence }).outcome, Outcome::Excluded(super::Exclusion::Retention)));
}

#[kani::proof]
#[kani::unwind(4)]
fn missing_required_evidence_after_success_stays_unknown() {
    let valid = assess(PolicyId::UnusedCapacityReservation, reservation(2, 0, 100));
    assert!(matches!(valid.outcome, Outcome::Priced { .. }));
    let missing_signal = Evidence { reservation: None, ..reservation(2, 0, 100) };
    let missing_interval = Evidence { observation: None, ..reservation(2, 0, 100) };
    let incomplete_scope = Evidence {
        observation: Some(Observation { lookback_days: Some(14), dependency_scope_complete: false }),
        ..reservation(2, 0, 100)
    };
    assert_eq!(assess(PolicyId::UnusedCapacityReservation, missing_signal).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingSignal));
    assert_eq!(assess(PolicyId::UnusedCapacityReservation, missing_interval).outcome,
        Outcome::NotAssessed(NotAssessedReason::MissingObservation));
    assert_eq!(assess(PolicyId::UnusedCapacityReservation, incomplete_scope).outcome,
        Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope));
    kani::cover!(matches!(valid.outcome, Outcome::Priced { .. }));
    kani::cover!(matches!(assess(PolicyId::UnusedCapacityReservation, missing_signal).outcome, Outcome::NotAssessed(NotAssessedReason::MissingSignal)));
    kani::cover!(matches!(assess(PolicyId::UnusedCapacityReservation, missing_interval).outcome, Outcome::NotAssessed(NotAssessedReason::MissingObservation)));
    kani::cover!(matches!(assess(PolicyId::UnusedCapacityReservation, incomplete_scope).outcome, Outcome::NotAssessed(NotAssessedReason::IncompleteDependencyScope)));
}

#[kani::proof]
#[kani::unwind(4)]
fn invalid_and_adjacent_reservation_values_fail_closed() {
    assert_eq!(assess(PolicyId::UnusedCapacityReservation, reservation(1, 0, 100)).outcome,
        Outcome::Priced { evidence: SignalEvidence::UnusedReservation { reserved_units: 1, peak_used_units: 0, lookback_days: 14 }, excess_units: 1, price: PriceEvidence { subject_id: SubjectId(1), policy_id: PolicyId::UnusedCapacityReservation, unit: PriceUnit::ReservationUnitMonth, monthly_rate_cents: 100 }, monthly_component_cents: 100 });
    for (reserved, used) in [(0, 0), (-1, 0), (1, -1), (1, 2)] {
        assert_eq!(assess(PolicyId::UnusedCapacityReservation, reservation(reserved, used, 100)).outcome,
            Outcome::NotAssessed(NotAssessedReason::InvalidQuantity));
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn asg_adjacent_and_invalid_values_fail_closed() {
    let at_threshold = assess(PolicyId::OverprovisionedAsgFloor, asg(2, 1, 100));
    assert_eq!(at_threshold.outcome, Outcome::Priced {
        evidence: SignalEvidence::OverprovisionedAsg { min_size: 2, peak_in_service: 1, lookback_days: 14 },
        excess_units: 1,
        price: PriceEvidence { subject_id: SubjectId(2), policy_id: PolicyId::OverprovisionedAsgFloor, unit: PriceUnit::InstanceMonth, monthly_rate_cents: 100 },
        monthly_component_cents: 100,
    });
    let one_below = assess(PolicyId::OverprovisionedAsgFloor, asg(1, 1, 100));
    assert_eq!(one_below.outcome, Outcome::NoMatch);
    for (minimum, peak) in [(-1, 0), (1, -1)] {
        assert_eq!(assess(PolicyId::OverprovisionedAsgFloor, asg(minimum, peak, 100)).outcome,
            Outcome::NotAssessed(NotAssessedReason::InvalidQuantity));
    }
    kani::cover!(matches!(at_threshold.outcome, Outcome::Priced { .. }));
    kani::cover!(matches!(one_below.outcome, Outcome::NoMatch));
}
