use super::decision::{
    AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_INCREMENTAL, BASIS_KNOWN_ZERO, BASIS_UNCERTAIN,
    Identity, NextAction, amount_basis_code, basis_code_is_absent, basis_code_is_known_zero,
    estimate_is_absent, estimate_is_known_zero, finding_position, next_action, observation_key_eq,
};
use super::{
    CoverageClass, DedupOutcome, Eligibility, Envelope, EnvelopeInput, EvidenceContext,
    EvidenceReference, FactError, Field, Finding, FindingLog, LENGTH_PREFIX_BYTES,
    ObservationInput, ObservationKey, ReasonCode, frame_into,
};

mod adjacent;

fn any_coverage() -> CoverageClass {
    match kani::any::<u8>() {
        0 => CoverageClass::Fresh,
        1 => CoverageClass::Partial,
        2 => CoverageClass::Stale,
        3 => CoverageClass::Unreadable,
        _ => CoverageClass::NoCoverage,
    }
}

fn one_identity(period: u64, envelope: Envelope) -> Finding {
    Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"source",
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        period,
        envelope,
    })
    .unwrap()
}

fn bounded_log() -> FindingLog {
    FindingLog::new()
}

fn adjacent_target_and_neighbor_periods() -> (u64, u64) {
    let upper_pair = kani::any::<bool>();
    let target_is_upper = kani::any::<bool>();
    let (lower, upper) = if upper_pair {
        (u64::MAX - 1, u64::MAX)
    } else {
        (0, 1)
    };
    if target_is_upper {
        (upper, lower)
    } else {
        (lower, upper)
    }
}

fn known_context() -> EvidenceContext {
    EvidenceContext::known(Eligibility::Eligible, b"account").unwrap()
}

fn gross(amount: u64) -> Envelope {
    Envelope::new(&EnvelopeInput {
        context: known_context(),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 900,
        amount_basis: AmountBasis::Gross { usd_micros: amount },
    })
    .unwrap()
}

fn known_zero() -> Envelope {
    Envelope::new(&EnvelopeInput {
        context: known_context(),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 900,
        amount_basis: AmountBasis::KnownZero,
    })
    .unwrap()
}

fn absent() -> Envelope {
    Envelope::new(&EnvelopeInput {
        context: known_context(),
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: 1,
        confidence_permille: 0,
        amount_basis: AmountBasis::Absent,
    })
    .unwrap()
}

fn reason_for(coverage: CoverageClass) -> ReasonCode {
    match coverage {
        CoverageClass::NoCoverage => ReasonCode::FieldAbsent,
        CoverageClass::Unreadable => ReasonCode::SourceUnreadable,
        CoverageClass::Stale => ReasonCode::StaleWindow,
        CoverageClass::Partial => ReasonCode::PartialCoverage,
        CoverageClass::Fresh => ReasonCode::None,
    }
}

fn assert_next_action(envelope: Result<Envelope, FactError>, expected: NextAction) {
    match envelope {
        Ok(envelope) => assert_eq!(envelope.next_action(), expected),
        Err(_) => assert!(false),
    }
}

#[kani::proof]
#[kani::unwind(4)]
fn accepted_envelopes_select_contract_actions() {
    assert_next_action(
        Envelope::new(&EnvelopeInput {
            context: known_context(),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            observed_at_ms: 1,
            confidence_permille: 500,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        }),
        NextAction::Assess,
    );
    assert_next_action(
        Envelope::new(&EnvelopeInput {
            context: known_context(),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::RuleVersionMismatch,
            observed_at_ms: 1,
            confidence_permille: 500,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        }),
        NextAction::ReviewRule,
    );
    assert_next_action(
        Envelope::new(&EnvelopeInput {
            context: known_context(),
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::SuppressionExpired,
            observed_at_ms: 1,
            confidence_permille: 500,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        }),
        NextAction::ReviewSuppression,
    );
    assert_next_action(
        Envelope::new(&EnvelopeInput {
            context: known_context(),
            coverage_class: CoverageClass::Stale,
            reason_code: ReasonCode::StaleWindow,
            observed_at_ms: 1,
            confidence_permille: 500,
            amount_basis: AmountBasis::Gross { usd_micros: 1 },
        }),
        NextAction::Refresh,
    );
    assert_next_action(
        Envelope::new(&EnvelopeInput {
            context: known_context(),
            coverage_class: CoverageClass::Partial,
            reason_code: ReasonCode::PartialCoverage,
            observed_at_ms: 1,
            confidence_permille: 500,
            amount_basis: AmountBasis::Incremental { usd_micros: 1 },
        }),
        NextAction::CollectMissing,
    );
    assert_next_action(
        Envelope::new(&EnvelopeInput {
            context: known_context(),
            coverage_class: CoverageClass::NoCoverage,
            reason_code: ReasonCode::FieldAbsent,
            observed_at_ms: 1,
            confidence_permille: 0,
            amount_basis: AmountBasis::Absent,
        }),
        NextAction::CollectMissing,
    );
    assert_next_action(
        Envelope::new(&EnvelopeInput {
            context: known_context(),
            coverage_class: CoverageClass::Unreadable,
            reason_code: ReasonCode::RuleVersionMismatch,
            observed_at_ms: 1,
            confidence_permille: 500,
            amount_basis: AmountBasis::Uncertain { usd_micros: 1 },
        }),
        NextAction::RestoreAccess,
    );
    kani::cover!(
        next_action(
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::KnownZero
        ) == NextAction::Assess,
        "assess action reachable"
    );
    kani::cover!(
        next_action(
            CoverageClass::Fresh,
            ReasonCode::RuleVersionMismatch,
            AmountBasis::KnownZero
        ) == NextAction::ReviewRule,
        "rule review action reachable"
    );
    kani::cover!(
        next_action(
            CoverageClass::Fresh,
            ReasonCode::SuppressionExpired,
            AmountBasis::KnownZero
        ) == NextAction::ReviewSuppression,
        "suppression review action reachable"
    );
    kani::cover!(
        next_action(
            CoverageClass::Unreadable,
            ReasonCode::RuleVersionMismatch,
            AmountBasis::Uncertain { usd_micros: 1 }
        ) == NextAction::RestoreAccess,
        "restore access priority reachable"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn finding_period_identity_checks_all_bytes_and_boundaries() {
    let a = Identity {
        rule: b"rule",
        version: b"v1",
        subject: b"subject",
        period: kani::any(),
    };
    let different_rule = kani::any::<bool>();
    let different_version = kani::any::<bool>();
    let different_subject = kani::any::<bool>();
    let b = Identity {
        rule: if different_rule { b"rulE" } else { a.rule },
        version: if different_version { b"v2" } else { a.version },
        subject: if different_subject {
            b"subjecT"
        } else {
            a.subject
        },
        period: kani::any(),
    };
    let same_identity = !different_rule && !different_version && !different_subject;
    let matched = super::decision::finding_matches(a, b);
    assert_eq!(matched, same_identity && a.period == b.period);
    assert_eq!(super::decision::finding_matches(b, a), matched);
    assert_eq!(
        observation_key_eq(same_identity, a.period, b.period),
        matched
    );
    kani::cover!(matched && a.period == 0);
    kani::cover!(matched && a.period == u64::MAX);
    kani::cover!(!matched && same_identity && a.period == 0 && b.period == 1);
    kani::cover!(!matched && same_identity && a.period == u64::MAX - 1 && b.period == u64::MAX);
    kani::cover!(!matched && same_identity && a.period == u64::MAX && b.period == 0);
    kani::cover!(
        !matched
            && different_rule
            && !different_version
            && !different_subject
            && a.period == b.period
    );
    kani::cover!(
        !matched
            && !different_rule
            && different_version
            && !different_subject
            && a.period == b.period
    );
    kani::cover!(
        !matched
            && !different_rule
            && !different_version
            && different_subject
            && a.period == b.period
    );
}

#[kani::proof]
#[kani::unwind(33)]
fn finding_lookup_requires_exact_identity_and_opaque_period() {
    let target_period: u64 = kani::any();
    let first_period = target_period.wrapping_add(2);
    let envelope = gross(100);
    let entries = [
        one_identity(first_period, envelope),
        one_identity(target_period, envelope),
    ];
    let period: u64 = kani::any();
    let same_rule = kani::any();
    let same_version = kani::any();
    let same_subject = kani::any();
    let incoming = lookup_identity(same_rule, same_version, same_subject, period);
    let position = finding_position(&entries, incoming);
    let same_fields = same_rule && same_version && same_subject;
    let expected = expected_lookup_position(same_fields, period, target_period, first_period);
    assert_eq!(position, expected);

    let miss = position.is_none();
    let exact_target_period = period == target_period;
    kani::cover!(miss && !same_rule && same_version && same_subject && exact_target_period);
    kani::cover!(miss && same_rule && !same_version && same_subject && exact_target_period);
    kani::cover!(miss && same_rule && same_version && !same_subject && exact_target_period);
    kani::cover!(position == Some(0));
    kani::cover!(position == Some(1) && target_period == 0);
    kani::cover!(position == Some(1) && target_period == u64::MAX);
    kani::cover!(miss && same_fields && target_period == 0 && period == 1);
    kani::cover!(miss && same_fields && target_period == u64::MAX - 1 && period == u64::MAX);
    kani::cover!(miss && same_fields && target_period == u64::MAX && period == 0);
    kani::cover!(miss && same_fields && target_period == 0 && period == u64::MAX);
}

fn lookup_identity(
    same_rule: bool,
    same_version: bool,
    same_subject: bool,
    period: u64,
) -> Identity<'static> {
    Identity {
        rule: if same_rule { b"rule" } else { b"rul2" },
        version: if same_version { b"v1" } else { b"v2" },
        subject: if same_subject { b"subject" } else { b"subjec2" },
        period,
    }
}

fn expected_lookup_position(
    same_fields: bool,
    period: u64,
    target_period: u64,
    first_period: u64,
) -> Option<usize> {
    if !same_fields {
        return None;
    }
    if period == target_period {
        return Some(1);
    }
    if period == first_period {
        return Some(0);
    }
    None
}

#[kani::proof]
#[kani::unwind(33)]
fn public_recording_preserves_opaque_u64_period_ids() {
    let first_period: u64 = kani::any();
    let second_period: u64 = kani::any();
    let mut log = FindingLog::new();
    let base = ObservationInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"source-a",
        evidence_reference: super::EvidenceReference::from_bytes([1; 32]),
        period: first_period,
        context: known_context(),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 900,
        amount_basis: AmountBasis::Gross { usd_micros: 100 },
    };
    assert!(matches!(
        log.record_observation(base),
        Ok(DedupOutcome::Added)
    ));
    let next = ObservationInput {
        evidence_source: b"source-b",
        evidence_reference: super::EvidenceReference::from_bytes([2; 32]),
        period: second_period,
        ..base
    };
    let outcome = log.record_observation(next);
    if first_period == second_period {
        assert!(matches!(outcome, Ok(DedupOutcome::Replaced { .. })));
        assert!(matches!(
            log.entries(),
            [entry] if entry.period() == first_period && entry.provenance().len() == 2
        ));
    } else {
        assert!(matches!(outcome, Ok(DedupOutcome::Added)));
        assert!(matches!(
            log.entries(),
            [first, second] if first.period() == first_period && second.period() == second_period
        ));
    }
    kani::cover!(first_period == second_period);
    kani::cover!(first_period.checked_add(1) == Some(second_period));
    kani::cover!(second_period.checked_add(1) == Some(first_period));
    kani::cover!(first_period == 0 && second_period == 1);
    kani::cover!(first_period == u64::MAX - 1 && second_period == u64::MAX);
    kani::cover!(first_period == u64::MAX && second_period == 0);
    kani::cover!(first_period == 0 && second_period == u64::MAX);
}

#[kani::proof]
#[kani::unwind(33)]
fn public_recording_distinguishes_opaque_period_ids() {
    let first_period: u64 = kani::any();
    let second_period: u64 = kani::any();
    let first = one_identity(first_period, gross(100));
    let second = one_identity(second_period, gross(100));
    let same_period = first_period == second_period;
    assert_eq!(
        super::observation_keys_match(first.observation_key(), second.observation_key()),
        same_period
    );
    let mut log = FindingLog::new();
    assert!(matches!(log.record(&first), Ok(DedupOutcome::Added)));
    let result = log.record(&second);
    if same_period {
        assert!(matches!(
            result,
            Ok(DedupOutcome::Duplicate { observation_key })
                if observation_key == first.observation_key()
        ));
        assert!(matches!(log.entries(), [entry] if entry.period() == first_period));
    } else {
        assert!(matches!(result, Ok(DedupOutcome::Added)));
        assert!(matches!(
            log.entries(),
            [first, second]
                if first.period() == first_period && second.period() == second_period
        ));
    }
    kani::cover!(first_period == second_period);
    kani::cover!(first_period.checked_add(1) == Some(second_period));
    kani::cover!(second_period.checked_add(1) == Some(first_period));
    kani::cover!(first_period == 0 && second_period == 1);
    kani::cover!(first_period == u64::MAX - 1 && second_period == u64::MAX);
    kani::cover!(first_period == u64::MAX && second_period == 0);
    kani::cover!(first_period == 0 && second_period == u64::MAX);
}

#[kani::proof]
#[kani::unwind(33)]
fn constructed_periods_deduplicate_only_at_exact_period() {
    let first_period: u64 = kani::any();
    let second_period: u64 = kani::any();
    let envelope = gross(100);
    let first = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"source-a",
        evidence_reference: super::EvidenceReference::from_bytes([1; 32]),
        period: first_period,
        envelope,
    });
    let second = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"source-b",
        evidence_reference: super::EvidenceReference::from_bytes([2; 32]),
        period: second_period,
        envelope,
    });
    let (Ok(first), Ok(second)) = (first, second) else {
        assert!(false);
        return;
    };
    let mut log = FindingLog::new();
    assert!(matches!(log.record(&first), Ok(DedupOutcome::Added)));
    let outcome = log.record(&second);
    if first_period == second_period {
        assert!(matches!(outcome, Ok(DedupOutcome::Replaced { .. })));
        assert!(matches!(
            log.entries(),
            [entry] if entry.period() == first_period && entry.provenance().len() == 2
        ));
    } else {
        assert!(matches!(outcome, Ok(DedupOutcome::Added)));
        assert!(matches!(
            log.entries(),
            [first, second] if first.period() == first_period && second.period() == second_period
        ));
    }
    kani::cover!(first_period == second_period);
    kani::cover!(first_period.checked_add(1) == Some(second_period));
    kani::cover!(second_period.checked_add(1) == Some(first_period));
    kani::cover!(first_period == 0 && second_period == 1);
    kani::cover!(first_period == u64::MAX - 1 && second_period == u64::MAX);
    kani::cover!(first_period == u64::MAX && second_period == 0);
    kani::cover!(first_period == 0 && second_period == u64::MAX);
}

fn reject_malformed_absence(
    log: &mut FindingLog,
    observed_at_ms: u64,
) -> ObservationInput<'static> {
    let success = ObservationInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"source",
        evidence_reference: super::EvidenceReference::from_bytes([1; 32]),
        period: 7,
        context: known_context(),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 900,
        amount_basis: AmountBasis::Gross { usd_micros: 100 },
    };
    assert!(matches!(
        log.record_observation(success),
        Ok(DedupOutcome::Added)
    ));
    let rejected = ObservationInput {
        observed_at_ms,
        amount_basis: AmountBasis::Absent,
        ..success
    };
    assert_eq!(
        log.record_observation(rejected),
        Err(FactError::EnvelopeInconsistent {
            coverage_class: CoverageClass::Fresh,
            reason_code: ReasonCode::None,
            basis_code: BASIS_ABSENT,
        })
    );
    assert!(log.entries().is_empty());
    rejected
}

#[kani::proof]
#[kani::unwind(33)]
fn absent_admission_rejection_revokes_prior_result() {
    let mut log = FindingLog::new();
    reject_malformed_absence(&mut log, 1);
    kani::cover!(log.is_empty());
}

#[kani::proof]
#[kani::unwind(129)]
fn cross_scope_stale_review_reselects_cutoff_absence_in_both_orders() {
    let mut log = FindingLog::new();
    let rejected = reject_malformed_absence(&mut log, 2);
    let cutoff = ObservationInput {
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        confidence_permille: 0,
        ..rejected
    };
    assert_eq!(log.record_observation(cutoff), Ok(DedupOutcome::Added));
    let [entry] = log.entries() else {
        panic!("expected the retained cutoff absence");
    };
    let key = entry.observation_key();
    let absence_id = entry.stable_id();
    let fresh = ObservationInput {
        evidence_reference: EvidenceReference::from_bytes([2; 32]),
        observed_at_ms: 5,
        amount_basis: AmountBasis::Gross { usd_micros: 100 },
        ..rejected
    };
    let review = ObservationInput {
        evidence_source: b"source-b",
        evidence_reference: EvidenceReference::from_bytes([3; 32]),
        context: EvidenceContext::known(Eligibility::Eligible, b"account-b").unwrap(),
        coverage_class: CoverageClass::Stale,
        reason_code: ReasonCode::SuppressionExpired,
        confidence_permille: 400,
        ..fresh
    };
    let fresh_first = kani::any::<bool>();
    let (first, second, interim_action) = if fresh_first {
        (fresh, review, NextAction::Assess)
    } else {
        (review, fresh, NextAction::ResolveScope)
    };
    let replaced = Ok(DedupOutcome::Replaced {
        observation_key: key,
    });
    assert_eq!(log.record_observation(first), replaced);
    assert!(matches!(
        log.entries(),
        [entry] if entry.envelope().next_action() == interim_action
    ));
    assert_eq!(log.record_observation(second), replaced);
    assert_scoped_review_snapshot(&log, key, absence_id, [&cutoff, &fresh, &review]);
    assert_eq!(
        log.record_observation(review),
        Ok(DedupOutcome::Duplicate {
            observation_key: key
        })
    );
    assert_scoped_review_snapshot(&log, key, absence_id, [&cutoff, &fresh, &review]);
    kani::cover!(fresh_first, "fresh recovery before stale review");
    kani::cover!(!fresh_first, "stale review before fresh recovery");
}

fn assert_scoped_review_snapshot(
    log: &FindingLog,
    key: super::ObservationKey,
    absence_id: super::StableId,
    expected: [&ObservationInput<'_>; 3],
) {
    let [entry] = log.entries() else {
        panic!("expected one finding after scoped recovery");
    };
    assert_eq!(entry.observation_key(), key);
    assert_eq!(entry.stable_id(), absence_id);
    assert_eq!(entry.evidence_source(), expected[0].evidence_source);
    let published = entry.envelope();
    assert_eq!(
        published.context(),
        EvidenceContext::unknown_scope(Eligibility::Eligible)
    );
    assert_eq!(published.next_action(), NextAction::ResolveScope);
    assert_eq!(published.amount_basis(), AmountBasis::Absent);
    assert_eq!(published.coverage_class(), CoverageClass::NoCoverage);
    assert_eq!(published.reason_code(), ReasonCode::FieldAbsent);
    assert_eq!(published.observed_at_ms(), expected[0].observed_at_ms);
    assert_eq!(
        published.confidence_permille(),
        expected[0].confidence_permille
    );
    assert_eq!(entry.provenance().len(), expected.len());
    for (actual, expected) in entry.provenance().iter().zip(expected) {
        assert_eq!(actual.source(), expected.evidence_source);
        assert_eq!(actual.evidence_reference(), expected.evidence_reference);
        let observation = actual.observation();
        assert_eq!(observation.context(), expected.context);
        assert_eq!(observation.amount_basis(), expected.amount_basis);
        assert_eq!(observation.coverage_class(), expected.coverage_class);
        assert_eq!(observation.reason_code(), expected.reason_code);
        assert_eq!(observation.observed_at_ms(), expected.observed_at_ms);
        assert_eq!(
            observation.confidence_permille(),
            expected.confidence_permille
        );
    }
}

#[kani::proof]
#[kani::unwind(33)]
fn invalid_clock_absence_replay_preserves_recovered_success() {
    let mut log = bounded_log();
    let accepted = ObservationInput {
        rule_id: b"rule",
        rule_version: b"v1",
        subject_key: b"subject",
        evidence_source: b"source",
        evidence_reference: EvidenceReference::from_bytes([1; 32]),
        period: u64::MAX,
        context: known_context(),
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms: 1,
        confidence_permille: 900,
        amount_basis: AmountBasis::Gross { usd_micros: 100 },
    };
    assert!(matches!(
        log.record_observation(accepted),
        Ok(DedupOutcome::Added)
    ));

    let rejected = ObservationInput {
        evidence_source: b"source",
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: u64::MAX,
        confidence_permille: 0,
        amount_basis: AmountBasis::Absent,
        ..accepted
    };
    assert_eq!(
        log.record_observation(rejected),
        Err(FactError::InvalidObservationTime)
    );
    assert!(log.is_empty());
    assert!(matches!(
        log.revoked.as_slice(),
        [revoked] if revoked.key.period == u64::MAX && revoked.through == 1
    ));
    assert_eq!(log.invalid_replays.len(), 1);

    let recovery = ObservationInput {
        observed_at_ms: 2,
        ..accepted
    };
    assert!(matches!(
        log.record_observation(recovery),
        Ok(DedupOutcome::Added)
    ));
    assert!(log.revoked.is_empty());
    assert!(matches!(
        log.entries(),
        [entry] if entry.period() == u64::MAX
            && entry.envelope().observed_at_ms() == 2
            && matches!(entry.envelope().amount_basis(), AmountBasis::Gross { usd_micros: 100 })
            && entry.provenance().len() == 1
    ));

    assert_eq!(
        log.record_observation(rejected),
        Err(FactError::InvalidObservationTime)
    );
    assert!(matches!(
        log.entries(),
        [entry] if entry.period() == u64::MAX
            && entry.envelope().observed_at_ms() == 2
            && matches!(entry.envelope().amount_basis(), AmountBasis::Gross { usd_micros: 100 })
            && entry.provenance().len() == 1
    ));
    assert!(log.revoked.is_empty());
    assert_eq!(log.invalid_replays.len(), 1);
    kani::cover!(log.len() == 1);
}

#[kani::proof]
#[kani::unwind(33)]
fn distinct_periods_never_collapse() {
    let period: u64 = kani::any();
    let first = one_identity(period, gross(100));
    let second = one_identity(period.wrapping_add(1), gross(100));
    let mut log = bounded_log();
    assert!(matches!(log.record(&first), Ok(DedupOutcome::Added)));
    assert!(matches!(log.record(&second), Ok(DedupOutcome::Added)));
    assert!(matches!(
        log.record(&first),
        Ok(DedupOutcome::Duplicate { observation_key }) if observation_key == first.observation_key()
    ));
    assert_eq!(log.len(), 2);
    assert!(
        matches!(log.entries(), [a, b] if a.period() == period && b.period() == second.period())
    );
    let same = observation_key_eq(true, period, period);
    assert!(same);
    let adjacent = observation_key_eq(true, period, period.wrapping_add(1));
    assert!(!adjacent);
    let max_boundary = observation_key_eq(true, u64::MAX, u64::MAX - 1);
    assert!(!max_boundary);
    let zero_boundary = observation_key_eq(true, 0, 1);
    assert!(!zero_boundary);
    let digest_diff = observation_key_eq(false, period, period);
    assert!(!digest_diff);
    let both_false = observation_key_eq(false, u64::MAX, u64::MAX);
    assert!(!both_false);
    kani::cover!(same, "identical observation key deduplicates");
    kani::cover!(!adjacent, "adjacent periods stay separate");
    kani::cover!(period == u64::MAX, "max period boundary");
    kani::cover!(period == 0, "zero period boundary");
    kani::cover!(period == u64::MAX - 1, "max-minus-one boundary");
}

#[kani::proof]
fn absent_estimate_never_presents_as_zero() {
    let absent_code = amount_basis_code(AmountBasis::Absent);
    let zero_code = amount_basis_code(AmountBasis::KnownZero);
    assert!(basis_code_is_absent(absent_code));
    assert!(!basis_code_is_known_zero(absent_code));
    assert!(!basis_code_is_absent(zero_code));
    assert!(basis_code_is_known_zero(zero_code));
    assert_ne!(absent_code, zero_code);
    let gross_zero_code = amount_basis_code(AmountBasis::Gross { usd_micros: 0 });
    assert!(!basis_code_is_absent(gross_zero_code));
    assert!(!basis_code_is_known_zero(gross_zero_code));
    assert!(estimate_is_absent(AmountBasis::Absent));
    assert!(!estimate_is_known_zero(AmountBasis::Absent));
    assert!(estimate_is_known_zero(AmountBasis::KnownZero));
    assert!(!estimate_is_absent(AmountBasis::KnownZero));
    let code: u8 = kani::any();
    assert_eq!(basis_code_is_absent(code), code == BASIS_ABSENT);
    assert_eq!(basis_code_is_known_zero(code), code == BASIS_KNOWN_ZERO);
    kani::cover!(code == BASIS_ABSENT, "absent code domain hit");
    kani::cover!(code == BASIS_KNOWN_ZERO, "known-zero code domain hit");
    kani::cover!(code == BASIS_GROSS, "gross code domain hit");
    kani::cover!(
        absent_code == BASIS_ABSENT,
        "absent basis maps to absent code"
    );
}

#[kani::proof]
#[kani::unwind(25)]
fn length_delimited_framing_has_no_boundary_confusion() {
    let len_a: u8 = kani::any();
    let len_b: u8 = kani::any();
    kani::assume(len_a <= 16);
    kani::assume(len_b <= 16);
    let field_a: [u8; 16] = kani::any();
    let field_b: [u8; 16] = kani::any();
    let mut stream_a = [0u8; 24];
    let mut stream_b = [0u8; 24];
    let a = frame_into(
        &mut stream_a,
        &field_a[..usize::from(len_a)],
        Field::SubjectKey,
    );
    let b = frame_into(
        &mut stream_b,
        &field_b[..usize::from(len_b)],
        Field::SubjectKey,
    );
    let empty = Err(FactError::EmptyField {
        field: Field::SubjectKey,
    });
    assert_eq!(a == empty, len_a == 0);
    assert_eq!(b == empty, len_b == 0);
    kani::cover!(len_a == 0 && b.is_ok(), "empty field rejected");
    let (Ok(written_a), Ok(written_b)) = (a, b) else {
        assert!(len_a == 0 || len_b == 0);
        return;
    };
    assert_eq!(written_a, LENGTH_PREFIX_BYTES + usize::from(len_a));
    assert_eq!(written_b, LENGTH_PREFIX_BYTES + usize::from(len_b));
    if stream_a[..8] == stream_b[..8] {
        assert_eq!(len_a, len_b);
    }
    if len_a != len_b {
        assert_ne!(stream_a[..8], stream_b[..8]);
    }
    if written_a == written_b && stream_a[..written_a] == stream_b[..written_b] {
        assert_eq!(len_a, len_b);
    }
    kani::cover!(
        len_a == len_b && stream_a[..written_a] == stream_b[..written_b],
        "identical framed streams dedup"
    );
    kani::cover!(len_a != len_b, "distinct lengths stay distinct");
    kani::cover!(len_a == 16, "max assumed length boundary");
}

#[kani::proof]
#[kani::unwind(8)]
fn from_code_basis_gate_matrix() {
    let code = kani::any::<u8>();
    let coverage = any_coverage();
    let amount: u64 = kani::any();
    let confidence = kani::any::<u16>() % 1000;
    let result = Envelope::from_code(&super::CodedEnvelopeInput {
        context: known_context(),
        coverage_class: coverage,
        reason_code: reason_for(coverage),
        observed_at_ms: 1_700_000_000_000,
        confidence_permille: confidence,
        code,
        amount_micros: amount,
    });

    assert_from_code_basis_gate(code, coverage, amount, result);
    kani::cover!(code == 5 && result.is_err());
    kani::cover!(code == 255 && result.is_err());
    kani::cover!(matches!(result, Ok(_)), "from_code success reachable");
    kani::cover!(
        matches!(result, Err(FactError::BasisCodeConflict { .. })),
        "basis code conflict reachable"
    );
    kani::cover!(
        matches!(result, Err(FactError::EnvelopeInconsistent { .. })),
        "envelope inconsistency reachable"
    );
    kani::cover!(code == BASIS_ABSENT, "absent selector covered");
    kani::cover!(
        code == BASIS_ABSENT
            && coverage == CoverageClass::NoCoverage
            && amount == 0
            && matches!(result, Ok(envelope) if envelope.amount_basis() == AmountBasis::Absent),
        "coded absence yields an absent estimate"
    );
    kani::cover!(code == BASIS_KNOWN_ZERO, "known-zero selector covered");
    kani::cover!(code == BASIS_GROSS, "gross selector covered");
    kani::cover!(code == BASIS_INCREMENTAL, "incremental selector covered");
    kani::cover!(code == BASIS_UNCERTAIN, "uncertain selector covered");
    kani::cover!(amount == 0, "zero amount boundary covered");
    kani::cover!(amount == u64::MAX, "max amount boundary covered");
}

fn assert_from_code_basis_gate(
    code: u8,
    coverage: CoverageClass,
    amount: u64,
    result: Result<Envelope, FactError>,
) {
    match code {
        BASIS_ABSENT => assert_absent_gate(coverage, amount, result),
        BASIS_KNOWN_ZERO => assert_known_zero_gate(coverage, amount, result),
        BASIS_GROSS => assert_gross_gate(coverage, result),
        BASIS_INCREMENTAL => assert_incremental_gate(coverage, result),
        BASIS_UNCERTAIN => assert_uncertain_gate(coverage, result),
        _ => assert_eq!(result, Err(FactError::BasisCodeConflict { code })),
    }
}

fn assert_absent_gate(coverage: CoverageClass, amount: u64, result: Result<Envelope, FactError>) {
    if coverage != CoverageClass::NoCoverage || amount != 0 {
        assert_eq!(
            result,
            Err(FactError::BasisCodeConflict { code: BASIS_ABSENT })
        );
        return;
    }
    assert_eq!(
        result.map(|envelope| envelope.amount_basis()),
        Ok(AmountBasis::Absent)
    );
}

fn assert_known_zero_gate(
    coverage: CoverageClass,
    amount: u64,
    result: Result<Envelope, FactError>,
) {
    if coverage != CoverageClass::Fresh || amount != 0 {
        assert!(matches!(
            result,
            Err(FactError::BasisCodeConflict {
                code: BASIS_KNOWN_ZERO
            })
        ));
        return;
    }
    assert!(matches!(result, Ok(_)));
}

fn assert_gross_gate(coverage: CoverageClass, result: Result<Envelope, FactError>) {
    match coverage {
        CoverageClass::NoCoverage | CoverageClass::Unreadable => {
            assert!(matches!(
                result,
                Err(FactError::EnvelopeInconsistent {
                    basis_code: BASIS_GROSS,
                    ..
                })
            ));
        }
        _ => assert!(matches!(result, Ok(_))),
    }
}

fn assert_incremental_gate(coverage: CoverageClass, result: Result<Envelope, FactError>) {
    if coverage != CoverageClass::Partial {
        assert!(matches!(
            result,
            Err(FactError::EnvelopeInconsistent {
                basis_code: BASIS_INCREMENTAL,
                ..
            })
        ));
        return;
    }
    assert!(matches!(result, Ok(_)));
}

fn assert_uncertain_gate(coverage: CoverageClass, result: Result<Envelope, FactError>) {
    if coverage == CoverageClass::NoCoverage {
        assert!(matches!(
            result,
            Err(FactError::EnvelopeInconsistent {
                basis_code: BASIS_UNCERTAIN,
                ..
            })
        ));
        return;
    }
    assert!(matches!(result, Ok(_)));
}

#[kani::proof]
#[kani::unwind(33)]
fn record_transition_matrix() {
    let mut log = bounded_log();
    let first = one_identity(7, gross(100));
    assert!(matches!(log.record(&first), Ok(DedupOutcome::Added)));
    let code = kani::any::<u8>();
    let amount = kani::any::<u64>();
    let coverage = any_coverage();
    let confidence = kani::any::<u16>() % 1001;
    let incoming = Envelope::from_code(&super::CodedEnvelopeInput {
        context: known_context(),
        coverage_class: coverage,
        reason_code: reason_for(coverage),
        observed_at_ms: 1,
        confidence_permille: confidence,
        code,
        amount_micros: amount,
    });
    kani::cover!(incoming.is_err());
    let Ok(env) = incoming else { return };
    let result = log.record(&one_identity(7, env));
    let conflict = code != BASIS_ABSENT && (code != BASIS_GROSS || amount != 100);
    let adverse = coverage != CoverageClass::Fresh || confidence < 900;
    let key = first.observation_key();
    if conflict {
        let error = FactError::ConflictingObservation {
            existing_code: BASIS_GROSS,
            incoming_code: code,
            existing_amount: 100,
            incoming_amount: amount,
        };
        assert!(result == Err(error));
    }
    if !conflict {
        assert_record_outcome(&log, result, adverse, confidence, env, key);
    }
    let state = RecordState {
        log: &log,
        first: &first,
        conflict,
        adverse,
        coverage,
        code,
        amount,
        env,
        key,
    };
    assert_record_log_state(&state);
    kani::cover!(code == BASIS_ABSENT && !conflict && adverse);
    kani::cover!(code == BASIS_KNOWN_ZERO && conflict);
    kani::cover!(code == BASIS_GROSS && !conflict && !adverse);
    kani::cover!(code == BASIS_GROSS && !conflict && adverse);
    kani::cover!(code == BASIS_INCREMENTAL && conflict);
    kani::cover!(code == BASIS_UNCERTAIN && conflict);
    kani::cover!(amount == 0 && conflict);
    kani::cover!(amount == 100 && !conflict);
    kani::cover!(amount == u64::MAX && conflict);
}

fn assert_record_outcome(
    log: &FindingLog,
    result: Result<DedupOutcome, FactError>,
    adverse: bool,
    confidence: u16,
    env: Envelope,
    key: ObservationKey,
) {
    if adverse {
        assert!(
            result
                == Ok(DedupOutcome::Replaced {
                    observation_key: key
                })
        );
        return;
    }
    assert_consistent_outcome(log, result, confidence, env, key);
}

fn assert_consistent_outcome(
    log: &FindingLog,
    result: Result<DedupOutcome, FactError>,
    confidence: u16,
    env: Envelope,
    key: ObservationKey,
) {
    if confidence == 900 {
        assert!(
            result
                == Ok(DedupOutcome::Duplicate {
                    observation_key: key
                })
        );
        return;
    }
    assert!(
        result
            == Ok(DedupOutcome::Replaced {
                observation_key: key
            })
    );
    assert!(
        matches!(log.entries(), [entry] if matches!(entry.provenance(), [_, secondary] if *secondary.observation() == env))
    );
}

struct RecordState<'a> {
    log: &'a FindingLog,
    first: &'a Finding,
    conflict: bool,
    adverse: bool,
    coverage: CoverageClass,
    code: u8,
    amount: u64,
    env: Envelope,
    key: ObservationKey,
}

fn assert_record_log_state(state: &RecordState<'_>) {
    if rejected_record(state.conflict, state.coverage, state.code) {
        assert!(state.log.is_empty());
        kani::cover!(
            state.coverage == CoverageClass::Fresh
                && state.code == BASIS_UNCERTAIN
                && state.amount == 0
        );
        kani::cover!(state.coverage == CoverageClass::Partial && state.code == BASIS_INCREMENTAL);
        return;
    }
    assert_retained_record(state);
}

fn rejected_record(conflict: bool, coverage: CoverageClass, code: u8) -> bool {
    conflict && (coverage != CoverageClass::Fresh || code == BASIS_UNCERTAIN)
}

fn assert_retained_record(state: &RecordState<'_>) {
    if !state.conflict && state.adverse {
        assert!(matches!(
            state.log.entries(),
            [entry] if *entry.envelope() == state.env && entry.observation_key() == state.key
        ));
        return;
    }
    assert!(matches!(
        state.log.entries(),
        [entry] if *entry.envelope() == *state.first.envelope()
            && entry.observation_key() == state.key
    ));
}

#[kani::proof]
#[kani::unwind(33)]
fn adverse_success_sequence() {
    let mut log = bounded_log();
    let first = one_identity(7, gross(100));
    let absent = one_identity(7, absent());
    let key = first.observation_key();
    let duplicate = Ok(DedupOutcome::Duplicate {
        observation_key: key,
    });
    assert!(matches!(log.record(&first), Ok(DedupOutcome::Added)));
    assert!(log.record(&first) == duplicate);
    assert!(
        log.record(&absent)
            == Ok(DedupOutcome::Replaced {
                observation_key: key
            })
    );
    assert!(log.record(&absent) == duplicate);
    assert!(log.record(&first) == duplicate);
    assert!(
        matches!(log.entries(), [entry] if entry.envelope().estimate_is_absent() && !entry.envelope().estimate_is_known_zero() && entry.provenance().len() == 2)
    );
    assert!(log.record(&first) == duplicate);
    kani::cover!(log.len() == 1);
}

#[kani::proof]
#[kani::unwind(33)]
fn known_zero_vs_numeric_both_orders_including_zero_amount() {
    let amount = kani::any::<u64>();
    let numeric = gross(amount);
    let zero = known_zero();
    let reverse = kani::any::<bool>();
    let (first, second, existing_amount, incoming_amount) = if reverse {
        (numeric, zero, amount, 0)
    } else {
        (zero, numeric, 0, amount)
    };
    let error = FactError::ConflictingObservation {
        existing_code: if reverse {
            BASIS_GROSS
        } else {
            BASIS_KNOWN_ZERO
        },
        incoming_code: if reverse {
            BASIS_KNOWN_ZERO
        } else {
            BASIS_GROSS
        },
        existing_amount,
        incoming_amount,
    };
    let mut conflict_log = FindingLog::new();
    let first_finding = one_identity(7, first);
    let second_finding = one_identity(7, second);
    assert!(matches!(
        conflict_log.record(&first_finding),
        Ok(DedupOutcome::Added)
    ));
    assert!(matches!(
        conflict_log.record(&second_finding),
        Err(observed) if observed == error
    ));
    let mut duplicate_log = FindingLog::new();
    let same_finding = one_identity(7, first);
    assert!(matches!(
        duplicate_log.record(&same_finding),
        Ok(DedupOutcome::Added)
    ));
    assert!(matches!(
        duplicate_log.record(&same_finding),
        Ok(DedupOutcome::Duplicate { .. })
    ));
    kani::cover!(reverse && amount == 0);
    kani::cover!(!reverse && amount == 0);
    kani::cover!(reverse && amount == u64::MAX);
    kani::cover!(!reverse && amount == u64::MAX);
    kani::cover!(reverse && amount == 500);
    kani::cover!(!reverse && amount == 500);
}

#[kani::proof]
#[kani::unwind(33)]
fn known_zero_conflict_preserves_record_and_duplicate_key() {
    let mut log = bounded_log();
    let amount = kani::any::<u64>();
    let first = one_identity(7, known_zero());
    let second = one_identity(7, gross(amount));
    let reverse = kani::any::<bool>();
    let (existing, incoming) = if reverse {
        (&second, &first)
    } else {
        (&first, &second)
    };
    assert!(matches!(log.record(existing), Ok(DedupOutcome::Added)));
    assert!(
        matches!(log.record(incoming), Err(FactError::ConflictingObservation {
        existing_code, incoming_code, existing_amount, incoming_amount,
    }) if existing_code == if reverse { BASIS_GROSS } else { BASIS_KNOWN_ZERO }
        && incoming_code == if reverse { BASIS_KNOWN_ZERO } else { BASIS_GROSS }
        && existing_amount == if reverse { amount } else { 0 }
        && incoming_amount == if reverse { 0 } else { amount })
    );
    assert!(
        matches!(log.record(existing), Ok(DedupOutcome::Duplicate { observation_key })
        if observation_key == existing.observation_key())
    );
    assert!(matches!(log.entries(), [entry] if entry.envelope() == existing.envelope()));
    kani::cover!(reverse && amount == 0);
    kani::cover!(!reverse && amount == 0);
    kani::cover!(reverse && amount == u64::MAX);
    kani::cover!(!reverse && amount == u64::MAX);
}
