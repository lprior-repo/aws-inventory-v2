use super::decision::{
    AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_INCREMENTAL, BASIS_KNOWN_ZERO, BASIS_UNCERTAIN,
    NextAction, amount_basis_code, basis_code_is_absent, basis_code_is_known_zero,
    estimate_is_absent, estimate_is_known_zero, next_action, observation_key_eq,
};
use super::{
    CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Field, Finding, FindingLog, LENGTH_PREFIX_BYTES, ObservationInput, ReasonCode,
    frame_into, replace_envelope,
};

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
    Finding::new(
        b"rule",
        b"v1",
        b"subject",
        b"source",
        EvidenceReference::from_bytes([1; 32]),
        period,
        envelope,
    )
    .unwrap()
}

fn bounded_log() -> FindingLog {
    FindingLog::new()
}

fn known_context() -> EvidenceContext {
    EvidenceContext::known(Eligibility::Eligible, b"account").unwrap()
}

fn gross(amount: u64) -> Envelope {
    Envelope::new(
        known_context(),
        CoverageClass::Fresh,
        ReasonCode::None,
        1,
        900,
        AmountBasis::Gross { usd_micros: amount },
    )
    .unwrap()
}

fn known_zero() -> Envelope {
    Envelope::new(
        known_context(),
        CoverageClass::Fresh,
        ReasonCode::None,
        1,
        900,
        AmountBasis::KnownZero,
    )
    .unwrap()
}

fn absent() -> Envelope {
    Envelope::new(
        known_context(),
        CoverageClass::NoCoverage,
        ReasonCode::FieldAbsent,
        1,
        0,
        AmountBasis::Absent,
    )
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
        Envelope::new(
            known_context(),
            CoverageClass::Fresh,
            ReasonCode::None,
            1,
            500,
            AmountBasis::Gross { usd_micros: 1 },
        ),
        NextAction::Assess,
    );
    assert_next_action(
        Envelope::new(
            known_context(),
            CoverageClass::Fresh,
            ReasonCode::RuleVersionMismatch,
            1,
            500,
            AmountBasis::Gross { usd_micros: 1 },
        ),
        NextAction::ReviewRule,
    );
    assert_next_action(
        Envelope::new(
            known_context(),
            CoverageClass::Fresh,
            ReasonCode::SuppressionExpired,
            1,
            500,
            AmountBasis::Gross { usd_micros: 1 },
        ),
        NextAction::ReviewSuppression,
    );
    assert_next_action(
        Envelope::new(
            known_context(),
            CoverageClass::Stale,
            ReasonCode::StaleWindow,
            1,
            500,
            AmountBasis::Gross { usd_micros: 1 },
        ),
        NextAction::Refresh,
    );
    assert_next_action(
        Envelope::new(
            known_context(),
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            1,
            500,
            AmountBasis::Incremental { usd_micros: 1 },
        ),
        NextAction::CollectMissing,
    );
    assert_next_action(
        Envelope::new(
            known_context(),
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            1,
            0,
            AmountBasis::Absent,
        ),
        NextAction::CollectMissing,
    );
    assert_next_action(
        Envelope::new(
            known_context(),
            CoverageClass::Unreadable,
            ReasonCode::RuleVersionMismatch,
            1,
            500,
            AmountBasis::Uncertain { usd_micros: 1 },
        ),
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
#[kani::unwind(33)]
fn observation_periods_agree_with_the_record_lookup() {
    let a: u64 = kani::any();
    let b: u64 = kani::any();
    let left = super::ObservationKey {
        stable_id: kani::any(),
        period: a,
    };
    let right = super::ObservationKey {
        stable_id: kani::any(),
        period: b,
    };
    let stored = super::decision::Identity {
        rule: b"rule",
        version: b"v1",
        subject: b"subject",
        period: a,
    };
    let same_rule = kani::any();
    let same_version = kani::any();
    let same_subject = kani::any();
    let incoming = super::decision::Identity {
        rule: if same_rule { b"rule" } else { b"rul2" },
        version: if same_version { b"v1" } else { b"v2" },
        subject: if same_subject { b"subject" } else { b"subjec2" },
        period: b,
    };
    let matched = super::decision::finding_matches(stored, incoming);
    assert_eq!(matched, same_rule && same_version && same_subject && a == b);
    kani::cover!(!matched && !same_rule && same_version && same_subject && a == b);
    kani::cover!(!matched && same_rule && !same_version && same_subject && a == b);
    kani::cover!(!matched && same_rule && same_version && !same_subject && a == b);
    let key_match = super::observation_keys_match(left, right);
    assert_eq!(key_match, a == b && left.stable_id == right.stable_id);
    kani::cover!(key_match);
    kani::cover!(matched && !key_match);
    kani::cover!(a == 0 && b == 1 && left.stable_id == right.stable_id);
    kani::cover!(a == u64::MAX && b == u64::MAX - 1 && left.stable_id == right.stable_id);
    kani::cover!(a == u64::MAX && b == 0 && left.stable_id == right.stable_id);
}

#[kani::proof]
#[kani::unwind(33)]
fn public_recording_distinguishes_distinct_and_adjacent_periods() {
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
        assert!(matches!(log.entries(), [entry] if entry.provenance().len() == 2));
    } else {
        assert!(matches!(outcome, Ok(DedupOutcome::Added)));
        assert_eq!(log.len(), 2);
    }
    kani::cover!(first_period == second_period);
    kani::cover!(first_period.checked_add(1) == Some(second_period));
    kani::cover!(second_period.checked_add(1) == Some(first_period));
    kani::cover!(first_period == 0 && second_period == 1);
    kani::cover!(first_period == u64::MAX - 1 && second_period == u64::MAX);
    kani::cover!(first_period == u64::MAX && second_period == 0);
}

#[kani::proof]
#[kani::unwind(33)]
fn public_key_match_and_record_bridge() {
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
        assert!(matches!(result, Ok(DedupOutcome::Duplicate { .. })));
        assert_eq!(log.len(), 1);
    } else {
        assert!(matches!(result, Ok(DedupOutcome::Added)));
        assert_eq!(log.len(), 2);
    }
    kani::cover!(first_period == second_period);
    kani::cover!(first_period.checked_add(1) == Some(second_period));
    kani::cover!(first_period == 0 && second_period == 1);
    kani::cover!(first_period == u64::MAX - 1 && second_period == u64::MAX);
}

#[kani::proof]
#[kani::unwind(33)]
fn constructed_periods_deduplicate_only_at_exact_period() {
    let first_period: u64 = kani::any();
    let second_period: u64 = kani::any();
    let envelope = gross(100);
    let first = Finding::new(
        b"rule",
        b"v1",
        b"subject",
        b"source-a",
        super::EvidenceReference::from_bytes([1; 32]),
        first_period,
        envelope,
    );
    let second = Finding::new(
        b"rule",
        b"v1",
        b"subject",
        b"source-b",
        super::EvidenceReference::from_bytes([2; 32]),
        second_period,
        envelope,
    );
    let (Ok(first), Ok(second)) = (first, second) else {
        assert!(false);
        return;
    };
    let mut log = FindingLog::new();
    assert!(matches!(log.record(&first), Ok(DedupOutcome::Added)));
    let outcome = log.record(&second);
    if first_period == second_period {
        assert!(matches!(outcome, Ok(DedupOutcome::Replaced { .. })));
        assert!(matches!(log.entries(), [entry] if entry.provenance().len() == 2));
    } else {
        assert!(matches!(outcome, Ok(DedupOutcome::Added)));
        assert_eq!(log.len(), 2);
    }
    kani::cover!(first_period == second_period);
    kani::cover!(first_period.checked_add(1) == Some(second_period));
    kani::cover!(second_period.checked_add(1) == Some(first_period));
    kani::cover!(first_period == 0 && second_period == 1);
    kani::cover!(first_period == u64::MAX - 1 && second_period == u64::MAX);
    kani::cover!(first_period == u64::MAX && second_period == 0);
}

#[kani::proof]
#[kani::unwind(33)]
fn absent_admission_rejection_revokes_prior_result() {
    let mut log = FindingLog::new();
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
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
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
    kani::cover!(log.is_empty());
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
    let result = Envelope::from_code(
        known_context(),
        coverage,
        reason_for(coverage),
        1_700_000_000_000,
        confidence,
        code,
        amount,
    );

    match code {
        BASIS_ABSENT => {
            if coverage != CoverageClass::NoCoverage {
                assert!(matches!(
                    result,
                    Err(FactError::BasisCodeConflict { code: BASIS_ABSENT })
                ));
            } else if amount != 0 {
                assert!(matches!(
                    result,
                    Err(FactError::BasisCodeConflict { code: BASIS_ABSENT })
                ));
            } else {
                assert!(matches!(result, Ok(_)));
            }
        }
        BASIS_KNOWN_ZERO => {
            if coverage != CoverageClass::Fresh {
                assert!(matches!(
                    result,
                    Err(FactError::BasisCodeConflict {
                        code: BASIS_KNOWN_ZERO
                    })
                ));
            } else if amount != 0 {
                assert!(matches!(
                    result,
                    Err(FactError::BasisCodeConflict {
                        code: BASIS_KNOWN_ZERO
                    })
                ));
            } else {
                assert!(matches!(result, Ok(_)));
            }
        }
        BASIS_GROSS => match coverage {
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
        },
        BASIS_INCREMENTAL => {
            if coverage != CoverageClass::Partial {
                assert!(matches!(
                    result,
                    Err(FactError::EnvelopeInconsistent {
                        basis_code: BASIS_INCREMENTAL,
                        ..
                    })
                ));
            } else {
                assert!(matches!(result, Ok(_)));
            }
        }
        BASIS_UNCERTAIN => {
            if coverage == CoverageClass::NoCoverage {
                assert!(matches!(
                    result,
                    Err(FactError::EnvelopeInconsistent {
                        basis_code: BASIS_UNCERTAIN,
                        ..
                    })
                ));
            } else {
                assert!(matches!(result, Ok(_)));
            }
        }
        _ => assert_eq!(result, Err(FactError::BasisCodeConflict { code })),
    }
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
    kani::cover!(code == BASIS_KNOWN_ZERO, "known-zero selector covered");
    kani::cover!(code == BASIS_GROSS, "gross selector covered");
    kani::cover!(code == BASIS_INCREMENTAL, "incremental selector covered");
    kani::cover!(code == BASIS_UNCERTAIN, "uncertain selector covered");
    kani::cover!(amount == 0, "zero amount boundary covered");
    kani::cover!(amount == u64::MAX, "max amount boundary covered");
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
    let incoming = Envelope::from_code(
        known_context(),
        coverage,
        reason_for(coverage),
        1,
        confidence,
        code,
        amount,
    );
    kani::cover!(incoming.is_err());
    let Ok(env) = incoming else { return };
    let transition = replace_envelope(first.envelope(), &env);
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
        assert!(transition == Err(error));
        assert!(result == Err(error));
    } else if adverse {
        assert!(transition == Ok(true));
        assert!(
            result
                == Ok(DedupOutcome::Replaced {
                    observation_key: key
                })
        );
    } else {
        assert!(transition == Ok(false));
        if confidence == 900 {
            assert!(
                result
                    == Ok(DedupOutcome::Duplicate {
                        observation_key: key
                    })
            );
        } else {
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
    }
    if conflict && (coverage != CoverageClass::Fresh || code == BASIS_UNCERTAIN) {
        assert!(log.is_empty());
        kani::cover!(coverage == CoverageClass::Fresh && code == BASIS_UNCERTAIN && amount == 0);
        kani::cover!(coverage == CoverageClass::Partial && code == BASIS_INCREMENTAL);
    } else {
        let expected = if !conflict && adverse {
            env
        } else {
            *first.envelope()
        };
        assert!(
            matches!(log.entries(), [entry] if *entry.envelope() == expected && entry.observation_key() == key)
        );
    }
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
        matches!(log.entries(), [entry] if entry.envelope().estimate_is_absent() && !entry.envelope().estimate_is_known_zero())
    );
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
