use super::super::{
    Eligibility, EvidenceContext, EvidenceProvenance, MAX_CONFIDENCE_PERMILLE, ObservationKey,
    StableId,
};
use super::{
    AmountBasis, BASIS_ABSENT, CoverageClass, DedupOutcome, EvidenceReference, FactError, Finding,
    FindingLog, NextAction, ObservationInput, ReasonCode, adjacent_target_and_neighbor_periods,
    bounded_log, known_context,
};

const MALFORMED_ABSENCE: FactError = FactError::EnvelopeInconsistent {
    coverage_class: CoverageClass::Fresh,
    reason_code: ReasonCode::None,
    basis_code: BASIS_ABSENT,
};

fn gross_observation(period: u64) -> ObservationInput<'static> {
    ObservationInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"source",
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        period,
        context: known_context(),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 900,
        amount_basis: AmountBasis::Gross { usd_micros: 100 },
    }
}

#[kani::proof]
#[kani::unwind(129)]
fn malformed_absence_revokes_only_adjacent_period() {
    let (target_period, neighbor_period) = adjacent_target_and_neighbor_periods();
    let mut log = bounded_log();
    let accepted = gross_observation(target_period);
    assert!(matches!(
        log.record_observation(accepted),
        Ok(DedupOutcome::Added)
    ));
    assert!(matches!(
        log.record_observation(ObservationInput {
            period: neighbor_period,
            ..accepted
        }),
        Ok(DedupOutcome::Added)
    ));
    let (target_key, neighbor_before) = match log.entries() {
        [target, neighbor]
            if target.period() == target_period && neighbor.period() == neighbor_period =>
        {
            (target.observation_key(), *neighbor)
        }
        _ => {
            assert!(false);
            return;
        }
    };

    let malformed_absence = ObservationInput {
        coverage_class: CoverageClass::Fresh,
        observed_at_ms: 2,
        reason_code: ReasonCode::None,
        amount_basis: AmountBasis::Absent,
        ..accepted
    };
    assert_eq!(
        log.record_observation(malformed_absence),
        Err(MALFORMED_ABSENCE)
    );
    assert!(matches!(
        log.entries(),
        [neighbor] if *neighbor == neighbor_before
    ));
    assert!(matches!(
        log.revoked.as_slice(),
        [revoked] if revoked.key == target_key && revoked.through == 2
    ));
    assert!(log.invalid_replays.is_empty());
    kani::cover!(target_period == 0 && neighbor_period == 1);
    kani::cover!(target_period == 1 && neighbor_period == 0);
    kani::cover!(target_period == u64::MAX - 1 && neighbor_period == u64::MAX);
    kani::cover!(target_period == u64::MAX && neighbor_period == u64::MAX - 1);
}

#[kani::proof]
#[kani::unwind(129)]
fn invalid_clock_absence_revokes_only_adjacent_period() {
    let (target_period, neighbor_period) = adjacent_target_and_neighbor_periods();
    let mut log = bounded_log();
    let accepted = gross_observation(target_period);
    assert!(matches!(
        log.record_observation(accepted),
        Ok(DedupOutcome::Added)
    ));
    assert!(matches!(
        log.record_observation(ObservationInput {
            period: neighbor_period,
            ..accepted
        }),
        Ok(DedupOutcome::Added)
    ));
    let (target_key, neighbor_before) = match log.entries() {
        [target, neighbor]
            if target.period() == target_period && neighbor.period() == neighbor_period =>
        {
            (target.observation_key(), *neighbor)
        }
        _ => {
            assert!(false);
            return;
        }
    };

    let invalid_time: u64 = kani::any();
    kani::assume(invalid_time > i64::MAX as u64);
    let invalid_clock_absence = ObservationInput {
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: invalid_time,
        confidence_permille: 0,
        amount_basis: AmountBasis::Absent,
        ..accepted
    };
    assert_eq!(
        log.record_observation(invalid_clock_absence),
        Err(FactError::InvalidObservationTime)
    );
    kani::cover!(invalid_time == (1u64 << 63));
    kani::cover!(invalid_time == u64::MAX);
    assert!(matches!(
        log.entries(),
        [neighbor] if *neighbor == neighbor_before
    ));
    assert!(matches!(
        log.revoked.as_slice(),
        [revoked] if revoked.key == target_key && revoked.through == 1
    ));
    assert!(matches!(
        log.invalid_replays.as_slice(),
        [(key, _)] if *key == target_key
    ));
    kani::cover!(target_period == 0 && neighbor_period == 1);
    kani::cover!(target_period == 1 && neighbor_period == 0);
    kani::cover!(target_period == u64::MAX - 1 && neighbor_period == u64::MAX);
    kani::cover!(target_period == u64::MAX && neighbor_period == u64::MAX - 1);
}

fn only_finding(log: &FindingLog) -> &Finding {
    let [entry] = log.entries() else {
        panic!("expected one finding");
    };
    entry
}

fn assert_provenance(source: &EvidenceProvenance, expected: &ObservationInput<'_>) {
    assert_eq!(source.source(), expected.evidence_source);
    assert_eq!(source.evidence_reference(), expected.evidence_reference);
    let observed = source.observation();
    assert_eq!(observed.context(), expected.context);
    assert_eq!(observed.coverage_class(), expected.coverage_class);
    assert_eq!(observed.reason_code(), expected.reason_code);
    assert_eq!(observed.observed_at_ms(), expected.observed_at_ms);
    assert_eq!(observed.confidence_permille(), expected.confidence_permille);
    assert_eq!(observed.amount_basis(), expected.amount_basis);
}

fn assert_selection(
    entry: &Finding,
    key: ObservationKey,
    expected: &ObservationInput<'_>,
    action: NextAction,
) {
    assert_eq!(entry.observation_key(), key);
    assert_eq!(entry.period(), expected.period);
    let selected = entry.selected_provenance();
    assert_provenance(selected, expected);
    assert_eq!(entry.envelope(), selected.observation());
    assert_eq!(entry.envelope().next_action(), action);
}

fn assert_retained_absence(
    log: &FindingLog,
    key: ObservationKey,
    absence: &ObservationInput<'_>,
    action: NextAction,
) {
    let entry = only_finding(log);
    assert_eq!(entry.provenance().len(), 1);
    assert_selection(entry, key, absence, action);
}

fn assert_fresh_zero_recovery(
    log: &mut FindingLog,
    key: ObservationKey,
    absence: &ObservationInput<'_>,
    zero: ObservationInput<'_>,
    review: bool,
) {
    assert_eq!(
        log.record_observation(zero),
        Ok(DedupOutcome::Replaced {
            observation_key: key
        })
    );
    let entry = only_finding(log);
    let [_, secondary] = entry.provenance() else {
        panic!("expected the retained absence and the new zero");
    };
    let (selected, other, action) = if review {
        (absence, &zero, NextAction::ReviewRule)
    } else {
        (&zero, absence, NextAction::Assess)
    };
    assert_selection(entry, key, selected, action);
    assert_provenance(secondary, other);
}

#[kani::proof]
#[kani::unwind(129)]
fn newer_malformed_absence_advances_retained_cutoff() {
    let (period, neighbor_period) = adjacent_target_and_neighbor_periods();
    let mut log = bounded_log();
    let gross = gross_observation(period);
    assert_eq!(log.record_observation(gross), Ok(DedupOutcome::Added));
    let entry = only_finding(&log);
    let key = entry.observation_key();
    assert_selection(entry, key, &gross, NextAction::Assess);

    let malformed = ObservationInput {
        amount_basis: AmountBasis::Absent,
        observed_at_ms: 2,
        ..gross
    };
    assert_eq!(log.record_observation(malformed), Err(MALFORMED_ABSENCE));
    assert!(log.entries().is_empty());
    let review = kani::any::<bool>();
    let (reason_code, action) = if review {
        (ReasonCode::RuleVersionMismatch, NextAction::ReviewRule)
    } else {
        (ReasonCode::FieldAbsent, NextAction::CollectMissing)
    };
    let absence = ObservationInput {
        coverage_class: CoverageClass::NoCoverage,
        reason_code,
        confidence_permille: 0,
        ..malformed
    };
    assert_eq!(log.record_observation(absence), Ok(DedupOutcome::Added));
    assert_retained_absence(&log, key, &absence, action);

    let newer = ObservationInput {
        observed_at_ms: 4,
        ..malformed
    };
    assert_eq!(log.record_observation(newer), Err(MALFORMED_ABSENCE));
    assert_eq!(
        log.record_observation(absence),
        Ok(DedupOutcome::Duplicate {
            observation_key: key
        })
    );
    assert_retained_absence(&log, key, &absence, action);
    let neighbor = ObservationInput {
        period: neighbor_period,
        observed_at_ms: 6,
        ..malformed
    };
    assert_eq!(log.record_observation(neighbor), Err(MALFORMED_ABSENCE));
    assert_retained_absence(&log, key, &absence, action);

    let zero = ObservationInput {
        amount_basis: AmountBasis::KnownZero,
        observed_at_ms: 5,
        ..gross
    };
    let candidate_kind = kani::any::<u8>();
    let candidate = match candidate_kind {
        0 => ObservationInput {
            observed_at_ms: 3,
            ..zero
        },
        1 => ObservationInput {
            observed_at_ms: 4,
            ..zero
        },
        2 => ObservationInput {
            observed_at_ms: 3,
            ..gross
        },
        _ => ObservationInput {
            confidence_permille: 1,
            ..absence
        },
    };
    assert_eq!(
        log.record_observation(candidate),
        Err(FactError::RevokedObservation)
    );
    assert_retained_absence(&log, key, &absence, action);
    assert_fresh_zero_recovery(&mut log, key, &absence, zero, review);
    kani::cover!(candidate_kind == 0 && !review);
    kani::cover!(candidate_kind == 0 && review);
    kani::cover!(candidate_kind == 1);
    kani::cover!(candidate_kind == 2);
    kani::cover!(candidate_kind >= 3);
}

fn seed_tombstone<'a>(
    log: &mut FindingLog,
    initial: ObservationInput<'a>,
) -> (ObservationKey, StableId, ObservationInput<'a>) {
    assert_eq!(log.record_observation(initial), Ok(DedupOutcome::Added));
    let entry = only_finding(log);
    let key = entry.observation_key();
    let stable_id = entry.stable_id();
    assert_selection(entry, key, &initial, NextAction::Assess);

    let malformed = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([2; 32]),
        observed_at_ms: 2,
        amount_basis: AmountBasis::Absent,
        ..initial
    };
    assert_eq!(log.record_observation(malformed), Err(MALFORMED_ABSENCE));
    assert!(log.entries().is_empty());
    (key, stable_id, malformed)
}

fn seed_ordinary_absence<'a>(
    log: &mut FindingLog,
    initial: ObservationInput<'a>,
) -> (ObservationKey, StableId, ObservationInput<'a>) {
    let (key, stable_id, malformed) = seed_tombstone(log, initial);
    let absence = ObservationInput {
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        confidence_permille: 0,
        ..malformed
    };
    assert_eq!(log.record_observation(absence), Ok(DedupOutcome::Added));
    assert_retained_absence(log, key, &absence, NextAction::CollectMissing);
    (key, stable_id, absence)
}

fn assert_recovered_snapshot(
    log: &FindingLog,
    key: ObservationKey,
    stable_id: StableId,
    fresh: &ObservationInput<'_>,
    retained: &[&ObservationInput<'_>],
) {
    let entry = only_finding(log);
    assert_selection(entry, key, fresh, NextAction::Assess);
    assert_eq!(entry.stable_id(), stable_id);
    assert_eq!(entry.rule_id(), fresh.rule_id);
    assert_eq!(entry.rule_version(), fresh.rule_version);
    assert_eq!(entry.subject_key(), fresh.subject_key);
    let [_, secondary @ ..] = entry.provenance() else {
        panic!("expected selected recovery provenance");
    };
    assert_eq!(secondary.len(), retained.len());
    for (source, &expected) in secondary.iter().zip(retained) {
        assert_provenance(source, expected);
    }
}

#[kani::proof]
#[kani::unwind(129)]
fn fresh_numeric_recovery_keeps_older_ordinary_absence_in_both_orders() {
    let mut log = bounded_log();
    let known_zero = kani::any::<bool>();
    let gross = gross_observation(0);
    let initial = ObservationInput {
        amount_basis: if known_zero {
            AmountBasis::KnownZero
        } else {
            gross.amount_basis
        },
        ..gross
    };
    let (key, stable_id, cutoff_absence) = seed_ordinary_absence(&mut log, initial);
    let older_absence = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        observed_at_ms: 3,
        ..cutoff_absence
    };
    let fresh = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([4; 32]),
        observed_at_ms: 5,
        ..initial
    };
    let fresh_first = kani::any::<bool>();
    let (first, second) = if fresh_first {
        (fresh, older_absence)
    } else {
        (older_absence, fresh)
    };
    let replaced = Ok(DedupOutcome::Replaced {
        observation_key: key,
    });
    assert_eq!(log.record_observation(first), replaced);
    assert_eq!(log.record_observation(second), replaced);
    assert_recovered_snapshot(
        &log,
        key,
        stable_id,
        &fresh,
        &[&cutoff_absence, &older_absence],
    );
    kani::cover!(fresh_first && known_zero);
    kani::cover!(!fresh_first && known_zero);
    kani::cover!(fresh_first && !known_zero);
    kani::cover!(!fresh_first && !known_zero);
}

#[kani::proof]
#[kani::unwind(129)]
fn newer_zero_stays_selected_across_ordinary_absence_reordering() {
    let mut log = bounded_log();
    let initial = ObservationInput {
        amount_basis: AmountBasis::KnownZero,
        ..gross_observation(0)
    };
    let (key, stable_id, cutoff_absence) = seed_ordinary_absence(&mut log, initial);
    let older_zero = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        observed_at_ms: 3,
        ..initial
    };
    let ordinary_absence = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([4; 32]),
        observed_at_ms: 4,
        ..cutoff_absence
    };
    let newer_zero = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([5; 32]),
        observed_at_ms: 5,
        ..initial
    };
    let newer_first = kani::any::<bool>();
    let (first, last) = if newer_first {
        (newer_zero, older_zero)
    } else {
        (older_zero, newer_zero)
    };
    let replaced = Ok(DedupOutcome::Replaced {
        observation_key: key,
    });
    assert_eq!(log.record_observation(first), replaced);
    assert_eq!(log.record_observation(ordinary_absence), replaced);
    let (selected, action) = if newer_first {
        (&newer_zero, NextAction::Assess)
    } else {
        (&ordinary_absence, NextAction::CollectMissing)
    };
    assert_selection(only_finding(&log), key, selected, action);
    assert_eq!(log.record_observation(last), replaced);
    let retained = [&cutoff_absence, &older_zero, &ordinary_absence];
    assert_recovered_snapshot(&log, key, stable_id, &newer_zero, &retained);
    assert_eq!(
        log.record_observation(ordinary_absence),
        Ok(DedupOutcome::Duplicate {
            observation_key: key,
        })
    );
    assert_recovered_snapshot(&log, key, stable_id, &newer_zero, &retained);
    kani::cover!(newer_first);
    kani::cover!(!newer_first);
}

#[kani::proof]
#[kani::unwind(129)]
fn equal_nonzero_gross_recovery_prefers_fresh_without_cutoff_absence() {
    let mut log = bounded_log();
    let usd_micros = kani::any::<u64>();
    kani::assume(usd_micros != 0);
    let initial = ObservationInput {
        amount_basis: AmountBasis::Gross { usd_micros },
        ..gross_observation(0)
    };
    let (key, stable_id, _) = seed_tombstone(&mut log, initial);
    let stale = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        coverage_class: CoverageClass::Stale,
        reason_code: ReasonCode::StaleWindow,
        observed_at_ms: 3,
        ..initial
    };
    let fresh = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([4; 32]),
        observed_at_ms: 4,
        ..initial
    };
    let stale_first = kani::any::<bool>();
    let (first, second) = if stale_first {
        (&stale, &fresh)
    } else {
        (&fresh, &stale)
    };
    assert_eq!(log.record_observation(*first), Ok(DedupOutcome::Added));
    assert_eq!(
        log.record_observation(*second),
        Ok(DedupOutcome::Replaced {
            observation_key: key
        })
    );
    let assert_snapshot = |log: &FindingLog| {
        assert_recovered_snapshot(log, key, stable_id, &fresh, &[&stale]);
        assert_eq!(only_finding(log).revoked_through, Some(2));
    };
    assert_snapshot(&log);
    for replay in [first, second] {
        assert_eq!(
            log.record_observation(*replay),
            Ok(DedupOutcome::Duplicate {
                observation_key: key
            })
        );
        assert_snapshot(&log);
    }
    kani::cover!(stale_first && usd_micros == 1);
    kani::cover!(!stale_first && usd_micros == 1);
    kani::cover!(stale_first && usd_micros == u64::MAX);
    kani::cover!(!stale_first && usd_micros == u64::MAX);
}

#[kani::proof]
#[kani::unwind(129)]
fn exact_retained_stale_gross_replay_preserves_recovered_snapshot() {
    let mut log = bounded_log();
    let usd_micros = kani::any::<u64>();
    let initial = ObservationInput {
        amount_basis: AmountBasis::Gross { usd_micros },
        ..gross_observation(0)
    };
    let (key, stable_id, cutoff_absence) = seed_ordinary_absence(&mut log, initial);
    let stale = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        coverage_class: CoverageClass::Stale,
        reason_code: ReasonCode::StaleWindow,
        observed_at_ms: 3,
        ..initial
    };
    let fresh = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([4; 32]),
        observed_at_ms: 4,
        ..initial
    };
    let replaced = Ok(DedupOutcome::Replaced {
        observation_key: key,
    });
    assert_eq!(log.record_observation(stale), replaced);
    assert_eq!(log.record_observation(fresh), replaced);
    let retained = [&cutoff_absence, &stale];
    assert_recovered_snapshot(&log, key, stable_id, &fresh, &retained);
    assert_eq!(
        log.record_observation(stale),
        Ok(DedupOutcome::Duplicate {
            observation_key: key,
        })
    );
    assert_recovered_snapshot(&log, key, stable_id, &fresh, &retained);
    kani::cover!(usd_micros == 0);
    kani::cover!(usd_micros == 100);
    kani::cover!(usd_micros == u64::MAX);
}

fn assert_stale_gross_rejected(
    log: &mut FindingLog,
    gross: ObservationInput<'_>,
    observed_at_ms: u64,
) {
    assert_eq!(
        log.record_observation(ObservationInput {
            observed_at_ms,
            ..gross
        }),
        Err(FactError::RevokedObservation)
    );
    assert!(log.entries().is_empty());
}

#[kani::proof]
#[kani::unwind(129)]
fn malformed_gross_scope_change_advances_tombstone_cutoff() {
    let mut log = bounded_log();
    let gross = gross_observation(0);
    assert_eq!(log.record_observation(gross), Ok(DedupOutcome::Added));
    let entry = only_finding(&log);
    let key = entry.observation_key();
    assert_selection(entry, key, &gross, NextAction::Assess);

    let scope_b = EvidenceContext::known(Eligibility::Eligible, b"account-b").unwrap();
    let confidence_permille = MAX_CONFIDENCE_PERMILLE + 1;
    let error = FactError::ConfidenceOutOfRange {
        value: confidence_permille,
    };
    let malformed = ObservationInput {
        context: scope_b,
        observed_at_ms: 2,
        confidence_permille,
        ..gross
    };
    assert_eq!(log.record_observation(malformed), Err(error));
    assert!(log.entries().is_empty());

    let cross_scope = kani::any::<bool>();
    let context = if cross_scope { scope_b } else { gross.context };
    let rejected = ObservationInput {
        context,
        observed_at_ms: 4,
        ..malformed
    };
    assert_eq!(log.record_observation(rejected), Err(error));
    assert!(log.entries().is_empty());

    let observed_at_ms = if cross_scope {
        assert_stale_gross_rejected(&mut log, gross, 3);
        assert_stale_gross_rejected(&mut log, gross, 4);
        5
    } else {
        assert_stale_gross_rejected(&mut log, gross, 2);
        3
    };
    let recovery = ObservationInput {
        observed_at_ms,
        ..gross
    };
    assert_eq!(log.record_observation(recovery), Ok(DedupOutcome::Added));
    let entry = only_finding(&log);
    assert_selection(entry, key, &recovery, NextAction::Assess);
    assert_eq!(entry.provenance().len(), 1);
    kani::cover!(cross_scope);
    kani::cover!(!cross_scope);
}
