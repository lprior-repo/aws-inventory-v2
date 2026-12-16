use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Envelope, FactError, Field, Finding, FindingLog,
    MAX_LOG_ENTRIES, ReasonCode, BASIS_ABSENT, BASIS_KNOWN_ZERO,
};

const PERIOD: u64 = 1_700_000_000_000;

fn envelope(basis: AmountBasis) -> Envelope {
    Envelope::new(
        CoverageClass::Fresh,
        ReasonCode::FieldAbsent,
        PERIOD,
        900,
        basis,
    )
    .unwrap()
}

fn finding(rule: &[u8], version: &[u8], subject: &[u8], source: &[u8], period: u64, basis: AmountBasis) -> Finding {
    Finding::new(rule, version, subject, source, period, envelope(basis)).unwrap()
}

#[test]
fn identical_observation_key_deduplicates() {
    let subject = b"arn:aws:lambda:us-east-1:111111111111:function:orders-api";
    let first = finding(b"lambda-idle-cpu", b"1", subject, b"compute-optimizer", PERIOD, AmountBasis::Absent);
    let repeat = finding(b"lambda-idle-cpu", b"1", subject, b"compute-optimizer", PERIOD, AmountBasis::Absent);
    let mut log = FindingLog::new();
    assert_eq!(log.record(&first).unwrap(), DedupOutcome::Added);
    assert_eq!(
        log.record(&repeat).unwrap(),
        DedupOutcome::Duplicate {
            observation_key: first.observation_key(),
        }
    );
    assert_eq!(log.len(), 1);
    assert_eq!(first.stable_id(), repeat.stable_id());
    assert_eq!(first.observation_key(), repeat.observation_key());
}

#[test]
fn distinct_periods_stay_separate_under_one_stable_id() {
    let max_period = u64::MAX;
    let base = finding(b"rule-a", b"2", b"subject-1", b"cost-hub", PERIOD, AmountBasis::Gross { usd_micros: 120_000_000 });
    let adjacent = finding(b"rule-a", b"2", b"subject-1", b"cost-hub", PERIOD + 1, AmountBasis::Gross { usd_micros: 45_500_000 });
    let max_boundary = finding(b"rule-a", b"2", b"subject-1", b"cost-hub", max_period, AmountBasis::KnownZero);
    let max_minus_one = finding(b"rule-a", b"2", b"subject-1", b"cost-hub", max_period - 1, AmountBasis::Uncertain { usd_micros: 1 });
    let mut log = FindingLog::new();
    assert_eq!(log.record(&base).unwrap(), DedupOutcome::Added);
    assert_eq!(log.record(&adjacent).unwrap(), DedupOutcome::Added);
    assert_eq!(log.record(&max_boundary).unwrap(), DedupOutcome::Added);
    assert_eq!(log.record(&max_minus_one).unwrap(), DedupOutcome::Added);
    assert_eq!(log.len(), 4);
    assert_eq!(base.stable_id(), adjacent.stable_id());
    assert_eq!(base.stable_id(), max_boundary.stable_id());
    assert_eq!(base.stable_id(), max_minus_one.stable_id());
    let periods: Vec<u64> = log.entries().iter().map(|entry| entry.observation_key().period()).collect();
    assert_eq!(periods, vec![PERIOD, PERIOD + 1, max_period, max_period - 1]);
}

#[test]
fn absent_estimate_never_becomes_zero() {
    let subject = b"subject-absent";
    let absent = finding(b"rule-b", b"1", subject, b"cloudwatch", PERIOD, AmountBasis::Absent);
    let zero = finding(b"rule-b", b"1", subject, b"cloudwatch", PERIOD, AmountBasis::KnownZero);
    assert!(absent.envelope().estimate_is_absent());
    assert!(!absent.envelope().estimate_is_known_zero());
    assert!(zero.envelope().estimate_is_known_zero());
    assert!(!zero.envelope().estimate_is_absent());
    assert_eq!(absent.envelope().amount_basis_code(), BASIS_ABSENT);
    assert_eq!(zero.envelope().amount_basis_code(), BASIS_KNOWN_ZERO);
    assert_ne!(
        absent.envelope().amount_basis_code(),
        zero.envelope().amount_basis_code()
    );
    let gross_zero_amount = finding(b"rule-b", b"1", subject, b"cloudwatch", PERIOD, AmountBasis::Gross { usd_micros: 0 });
    assert!(!gross_zero_amount.envelope().estimate_is_absent());
    assert!(!gross_zero_amount.envelope().estimate_is_known_zero());
    let mut log = FindingLog::new();
    assert_eq!(log.record(&absent).unwrap(), DedupOutcome::Added);
    assert_eq!(
        log.record(&zero).unwrap(),
        DedupOutcome::Duplicate {
            observation_key: absent.observation_key(),
        }
    );
    assert_eq!(log.entries()[0].envelope().amount_basis(), AmountBasis::Absent);
}

#[test]
fn length_delimited_stable_id_has_no_boundary_confusion() {
    let ab_c = finding(b"ab", b"c", b"subject", b"source", 7, AmountBasis::Absent);
    let a_bc = finding(b"a", b"bc", b"subject", b"source", 7, AmountBasis::Absent);
    assert_ne!(ab_c.stable_id(), a_bc.stable_id());
    let subject_first = finding(b"rule-x", b"1", b"subject-key", b"source-value", 7, AmountBasis::Absent);
    let swapped = finding(b"rule-x", b"1", b"source-value", b"subject-key", 7, AmountBasis::Absent);
    assert_ne!(subject_first.stable_id(), swapped.stable_id());
    let deterministic = finding(b"ab", b"c", b"subject", b"source", 7, AmountBasis::Absent);
    assert_eq!(ab_c.stable_id(), deterministic.stable_id());
}

#[test]
fn field_bounds_accept_max_and_reject_over_and_empty() {
    let max_rule = vec![b'r'; 256];
    let max_subject = vec![b's'; 256];
    let max_source = vec![b'e'; 128];
    let ok = Finding::new(&max_rule, b"1", &max_subject, &max_source, 1, envelope(AmountBasis::KnownZero));
    assert!(ok.is_ok());
    let long_rule = vec![b'r'; 257];
    assert_eq!(
        Finding::new(&long_rule, b"1", b"subj", b"src", 1, envelope(AmountBasis::Absent)),
        Err(FactError::FieldTooLong {
            field: Field::RuleId,
            len: 257,
            max: 256,
        })
    );
    let long_version = vec![b'v'; 65];
    assert_eq!(
        Finding::new(b"rule", &long_version, b"subj", b"src", 1, envelope(AmountBasis::Absent)),
        Err(FactError::FieldTooLong {
            field: Field::RuleVersion,
            len: 65,
            max: 64,
        })
    );
    let long_source = vec![b'e'; 129];
    assert_eq!(
        Finding::new(b"rule", b"1", b"subj", &long_source, 1, envelope(AmountBasis::Absent)),
        Err(FactError::FieldTooLong {
            field: Field::EvidenceSource,
            len: 129,
            max: 128,
        })
    );
    assert_eq!(
        Finding::new(b"rule", b"1", b"", b"src", 1, envelope(AmountBasis::Absent)),
        Err(FactError::EmptyField {
            field: Field::SubjectKey,
        })
    );
    assert_eq!(
        Finding::new(b"", b"1", b"subj", b"src", 1, envelope(AmountBasis::Absent)),
        Err(FactError::EmptyField {
            field: Field::RuleId,
        })
    );
    assert_eq!(
        Envelope::new(CoverageClass::Fresh, ReasonCode::FieldAbsent, PERIOD, 1001, AmountBasis::Absent),
        Err(FactError::ConfidenceOutOfRange { value: 1001 })
    );
    assert!(Envelope::new(CoverageClass::Fresh, ReasonCode::FieldAbsent, PERIOD, 1000, AmountBasis::Absent).is_ok());
}

#[test]
fn rejection_after_success_leaves_no_stale_state() {
    let good = finding(b"rule-c", b"1", b"subject-c", b"source-c", 42, AmountBasis::KnownZero);
    let mut log = FindingLog::new();
    assert_eq!(log.record(&good).unwrap(), DedupOutcome::Added);
    assert_eq!(
        Finding::new(b"rule-c", b"1", b"", b"source-c", 43, envelope(AmountBasis::Absent)),
        Err(FactError::EmptyField {
            field: Field::SubjectKey,
        })
    );
    assert_eq!(log.len(), 1);
    assert_eq!(log.entries()[0].observation_key().period(), 42);
    let mut full_log = FindingLog::new();
    for period in 0..MAX_LOG_ENTRIES as u64 {
        let entry = finding(b"rule-d", b"1", b"subject-d", b"source-d", period, AmountBasis::Absent);
        assert_eq!(full_log.record(&entry).unwrap(), DedupOutcome::Added);
    }
    assert_eq!(full_log.len(), MAX_LOG_ENTRIES);
    let overflow = finding(b"rule-d", b"1", b"subject-d", b"source-d", MAX_LOG_ENTRIES as u64, AmountBasis::Absent);
    assert_eq!(
        full_log.record(&overflow),
        Err(FactError::LogFull {
            capacity: MAX_LOG_ENTRIES,
        })
    );
    assert_eq!(full_log.len(), MAX_LOG_ENTRIES);
}

#[test]
fn envelope_mutation_preserves_identity_and_dedup() {
    let original = finding(
        b"rule-e",
        b"1",
        b"subject-e",
        b"source-e",
        99,
        AmountBasis::Uncertain { usd_micros: 45_500_000 },
    );
    let mutated = original.clone().with_envelope(Envelope::new(
        CoverageClass::Stale,
        ReasonCode::SuppressionExpired,
        PERIOD + 5,
        100,
        AmountBasis::Gross { usd_micros: 120_000_000 },
    ).unwrap());
    assert_eq!(mutated.stable_id(), original.stable_id());
    assert_eq!(mutated.observation_key(), original.observation_key());
    let mut log = FindingLog::new();
    assert_eq!(log.record(&original).unwrap(), DedupOutcome::Added);
    assert_eq!(
        log.record(&mutated).unwrap(),
        DedupOutcome::Duplicate {
            observation_key: original.observation_key(),
        }
    );
    assert_eq!(log.len(), 1);
    assert_eq!(
        log.entries()[0].envelope().amount_basis(),
        AmountBasis::Uncertain { usd_micros: 45_500_000 }
    );
}