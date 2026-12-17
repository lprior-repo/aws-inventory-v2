use inventory_assessment::evidence::fact::{
    AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_INCREMENTAL, BASIS_KNOWN_ZERO, BASIS_UNCERTAIN,
    CoverageClass as Cov, DedupOutcome, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Field, Finding, FindingLog, MAX_LOG_ENTRIES, NextAction as Next, ObservationInput,
    ObservationKey, ReasonCode as Why, stable_digest,
};
use proptest::prelude::*;

#[path = "aifact/review.rs"]
mod review;
#[path = "aifact/revocation.rs"]
mod revocation;

#[derive(Debug, thiserror::Error)]
enum TestError {
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error("check failed: {0}")]
    Check(&'static str),
    #[error("index does not fit u64")]
    Index(#[from] std::num::TryFromIntError),
}

type TestResult = Result<(), TestError>;

const RULE: &[u8] = b"rule-aifact";
const VERSION: &[u8] = b"v1";
const SUBJECT: &[u8] = b"svc/payments";
const SOURCE: &[u8] = b"cost-explorer";
const OBSERVED: u64 = 1_700_000_000_000;

const GROSS: AmountBasis = AmountBasis::Gross { usd_micros: 100 };
const INCREMENTAL: AmountBasis = AmountBasis::Incremental { usd_micros: 100 };
const UNCERTAIN: AmountBasis = AmountBasis::Uncertain { usd_micros: 0 };
const ZERO: AmountBasis = AmountBasis::KnownZero;
const ABSENT: AmountBasis = AmountBasis::Absent;

fn ok(condition: bool, what: &'static str) -> TestResult {
    condition.then_some(()).ok_or(TestError::Check(what))
}

fn eq<T: PartialEq>(actual: T, expected: T, what: &'static str) -> TestResult {
    ok(actual == expected, what)
}

fn fact_err<T>(
    result: Result<T, FactError>,
    expected: FactError,
    what: &'static str,
) -> TestResult {
    let actual = result.err().ok_or(TestError::Check(what))?;
    eq(actual, expected, what)
}

fn context() -> Result<EvidenceContext, FactError> {
    EvidenceContext::known(Eligibility::Eligible, b"aws/account-1")
}

fn evidence_reference(source: &[u8]) -> EvidenceReference {
    let mut bytes = [0; 32];
    for (destination, source_byte) in bytes.iter_mut().zip(source.iter().copied()) {
        *destination = source_byte;
    }
    EvidenceReference::from_bytes(bytes)
}

fn env(
    coverage: Cov,
    reason: Why,
    confidence: u16,
    basis: AmountBasis,
) -> Result<Envelope, FactError> {
    Envelope::new(context()?, coverage, reason, OBSERVED, confidence, basis)
}

fn env_with_context(
    context: EvidenceContext,
    coverage: Cov,
    reason: Why,
    confidence: u16,
    basis: AmountBasis,
) -> Result<Envelope, FactError> {
    Envelope::new(context, coverage, reason, OBSERVED, confidence, basis)
}

fn coded(
    coverage: Cov,
    reason: Why,
    confidence: u16,
    code: u8,
    amount: u64,
) -> Result<Envelope, FactError> {
    Envelope::from_code(
        context()?,
        coverage,
        reason,
        OBSERVED,
        confidence,
        code,
        amount,
    )
}

fn fresh_gross(confidence: u16) -> Result<Envelope, FactError> {
    env(Cov::Fresh, Why::None, confidence, GROSS)
}

fn fresh_known_zero() -> Result<Envelope, FactError> {
    env(Cov::Fresh, Why::None, 900, ZERO)
}

fn absent() -> Result<Envelope, FactError> {
    env(Cov::NoCoverage, Why::FieldAbsent, 0, ABSENT)
}

fn finding(period: u64, envelope: Envelope) -> Result<Finding, FactError> {
    Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        SOURCE,
        evidence_reference(SOURCE),
        period,
        envelope,
    )
}

fn identity(
    rule: &[u8],
    version: &[u8],
    subject: &[u8],
    source: &[u8],
) -> Result<Finding, FactError> {
    Finding::new(
        rule,
        version,
        subject,
        source,
        evidence_reference(source),
        7,
        fresh_gross(900)?,
    )
}

fn finding_gross(period: u64, usd_micros: u64) -> Result<Finding, FactError> {
    let basis = AmountBasis::Gross { usd_micros };
    finding(period, env(Cov::Fresh, Why::None, 900, basis)?)
}

fn first_entry(log: &FindingLog) -> Result<&Finding, TestError> {
    log.entries()
        .first()
        .ok_or(TestError::Check("log holds an entry"))
}

fn added(log: &mut FindingLog, finding: &Finding, what: &'static str) -> TestResult {
    eq(log.record(finding)?, DedupOutcome::Added, what)
}

fn duplicate(key: ObservationKey) -> DedupOutcome {
    DedupOutcome::Duplicate {
        observation_key: key,
    }
}

fn replaced(key: ObservationKey) -> DedupOutcome {
    DedupOutcome::Replaced {
        observation_key: key,
    }
}

fn conflict(
    existing_code: u8,
    incoming_code: u8,
    existing_amount: u64,
    incoming_amount: u64,
) -> FactError {
    FactError::ConflictingObservation {
        existing_code,
        incoming_code,
        existing_amount,
        incoming_amount,
    }
}

#[test]
fn stable_id_is_deterministic_and_sensitive_to_each_identity_field() -> TestResult {
    let a = identity(RULE, VERSION, SUBJECT, SOURCE)?;
    let b = identity(RULE, VERSION, SUBJECT, SOURCE)?;
    eq(a.stable_id(), b.stable_id(), "same identity, same id")?;
    eq(
        a.observation_key(),
        b.observation_key(),
        "same identity and period",
    )?;
    let others = [
        identity(b"rule-other", VERSION, SUBJECT, SOURCE)?,
        identity(RULE, b"v2", SUBJECT, SOURCE)?,
        identity(RULE, VERSION, b"svc/billing", SOURCE)?,
        identity(RULE, VERSION, SUBJECT, b"cur")?,
    ];
    for (index, other) in others.iter().enumerate() {
        if index < 3 {
            ok(
                a.stable_id() != other.stable_id(),
                "rule, version, and subject change id",
            )?;
        } else {
            ok(
                a.stable_id() != other.stable_id(),
                "provenance fingerprint changes with source",
            )?;
            eq(
                a.observation_key(),
                other.observation_key(),
                "observation identity excludes provenance source",
            )?;
        }
    }
    Ok(())
}

#[test]
fn stable_id_ignores_period_but_observation_key_keeps_it() -> TestResult {
    let base = finding(7, fresh_gross(900)?)?;
    let next = finding(8, fresh_gross(900)?)?;
    eq(
        base.stable_id(),
        next.stable_id(),
        "period not in stable id",
    )?;
    ok(
        base.observation_key() != next.observation_key(),
        "period separates keys",
    )?;
    eq(next.period(), 8, "period getter")
}

#[test]
fn rule_version_changes_stable_id_and_observation_key() -> TestResult {
    let v1 = identity(RULE, VERSION, SUBJECT, SOURCE)?;
    let v2 = identity(RULE, b"v2", SUBJECT, SOURCE)?;
    ok(
        v1.stable_id() != v2.stable_id(),
        "version changes stable id",
    )?;
    ok(
        v1.observation_key() != v2.observation_key(),
        "version changes key",
    )
}

#[test]
fn length_prefixes_separate_adjacent_fields() -> TestResult {
    let early = identity(b"ab", b"c", SUBJECT, SOURCE)?;
    let late = identity(b"a", b"bc", SUBJECT, SOURCE)?;
    ok(
        early.stable_id() != late.stable_id(),
        "byte moved across boundary changes id",
    )
}

#[test]
fn empty_field_rejected_per_field() -> TestResult {
    let empty: &[u8] = b"";
    let cases = [
        (empty, VERSION, SUBJECT, SOURCE, Field::RuleId),
        (RULE, empty, SUBJECT, SOURCE, Field::RuleVersion),
        (RULE, VERSION, empty, SOURCE, Field::SubjectKey),
        (RULE, VERSION, SUBJECT, empty, Field::EvidenceSource),
    ];
    for (rule, version, subject, source, field) in cases {
        fact_err(
            identity(rule, version, subject, source),
            FactError::EmptyField { field },
            "empty field rejected",
        )?;
    }
    let valid = identity(RULE, VERSION, SUBJECT, SOURCE)?;
    eq(valid.rule_id(), RULE, "rule id getter")?;
    eq(valid.rule_version(), VERSION, "rule version getter")?;
    eq(valid.subject_key(), SUBJECT, "subject getter")?;
    eq(valid.evidence_source(), SOURCE, "source getter")
}

#[test]
fn length_bounds_exact_accepted_and_one_over_rejected() -> TestResult {
    let exact = identity(&[b'r'; 256], &[b'v'; 64], &[b's'; 256], &[b'c'; 128])?;
    eq(exact.rule_id().len(), 256, "rule id at max kept")?;
    eq(exact.rule_version().len(), 64, "rule version at max kept")?;
    eq(exact.subject_key().len(), 256, "subject at max kept")?;
    eq(exact.evidence_source().len(), 128, "source at max kept")?;

    let over_rule = [b'r'; 257];
    let over_version = [b'v'; 65];
    let over_subject = [b's'; 257];
    let over_source = [b'c'; 129];
    let cases = [
        (
            &over_rule[..],
            VERSION,
            SUBJECT,
            SOURCE,
            Field::RuleId,
            257,
            256,
        ),
        (
            RULE,
            &over_version[..],
            SUBJECT,
            SOURCE,
            Field::RuleVersion,
            65,
            64,
        ),
        (
            RULE,
            VERSION,
            &over_subject[..],
            SOURCE,
            Field::SubjectKey,
            257,
            256,
        ),
        (
            RULE,
            VERSION,
            SUBJECT,
            &over_source[..],
            Field::EvidenceSource,
            129,
            128,
        ),
    ];
    for (rule, version, subject, source, field, len, max) in cases {
        fact_err(
            identity(rule, version, subject, source),
            FactError::FieldTooLong { field, len, max },
            "one byte over bound rejected",
        )?;
    }
    Ok(())
}

#[test]
fn confidence_upper_bound_is_inclusive() -> TestResult {
    eq(
        fresh_gross(1000)?.confidence_permille(),
        1000,
        "1000 accepted",
    )?;
    fact_err(
        fresh_gross(1001),
        FactError::ConfidenceOutOfRange { value: 1001 },
        "1001 rejected",
    )
}

#[test]
fn envelope_rejects_inconsistent_coverage_reason_and_basis() -> TestResult {
    ok(
        fresh_known_zero()?.estimate_is_known_zero(),
        "fresh known zero is known zero",
    )?;
    let rows = [
        (Cov::Fresh, Why::None, 900, ABSENT, BASIS_ABSENT),
        (Cov::Fresh, Why::None, 900, INCREMENTAL, BASIS_INCREMENTAL),
        (Cov::Stale, Why::StaleWindow, 400, ABSENT, BASIS_ABSENT),
        (Cov::Stale, Why::StaleWindow, 400, ZERO, BASIS_KNOWN_ZERO),
        (
            Cov::Partial,
            Why::PartialCoverage,
            700,
            ZERO,
            BASIS_KNOWN_ZERO,
        ),
        (
            Cov::Unreadable,
            Why::SourceUnreadable,
            500,
            GROSS,
            BASIS_GROSS,
        ),
        (Cov::NoCoverage, Why::FieldAbsent, 0, GROSS, BASIS_GROSS),
    ];
    for (coverage, reason, confidence, basis, code) in rows {
        fact_err(
            env(coverage, reason, confidence, basis),
            FactError::EnvelopeInconsistent {
                coverage_class: coverage,
                reason_code: reason,
                basis_code: code,
            },
            "inconsistent envelope rejected",
        )?;
    }
    fact_err(
        env(Cov::Unreadable, Why::SourceUnreadable, 1000, UNCERTAIN),
        FactError::ConfidenceOutOfRange { value: 1000 },
        "unreadable cannot claim full confidence",
    )?;

    let accepted = [
        (Cov::Stale, Why::StaleWindow, 400, GROSS, BASIS_GROSS),
        (
            Cov::Partial,
            Why::PartialCoverage,
            800,
            INCREMENTAL,
            BASIS_INCREMENTAL,
        ),
        (
            Cov::Unreadable,
            Why::SourceUnreadable,
            250,
            UNCERTAIN,
            BASIS_UNCERTAIN,
        ),
    ];
    for (coverage, reason, confidence, basis, code) in accepted {
        eq(
            env(coverage, reason, confidence, basis)?.amount_basis_code(),
            code,
            "basis code reported",
        )?;
    }
    Ok(())
}

#[test]
fn basis_codes_round_trip_through_from_code() -> TestResult {
    let absent_env = coded(Cov::NoCoverage, Why::FieldAbsent, 900, BASIS_ABSENT, 0)?;
    ok(absent_env.estimate_is_absent(), "absent code yields absent")?;
    ok(
        !absent_env.estimate_is_known_zero(),
        "absent code never known zero",
    )?;
    eq(
        absent_env.amount_basis_code(),
        BASIS_ABSENT,
        "absent code round trip",
    )?;

    let zero_env = coded(Cov::Fresh, Why::None, 900, BASIS_KNOWN_ZERO, 0)?;
    ok(
        zero_env.estimate_is_known_zero(),
        "zero code yields known zero",
    )?;
    ok(!zero_env.estimate_is_absent(), "zero code never absent")?;
    eq(
        zero_env.amount_basis_code(),
        BASIS_KNOWN_ZERO,
        "zero code round trip",
    )?;

    let gross_env = coded(Cov::Fresh, Why::None, 900, BASIS_GROSS, 123_456)?;
    let gross = AmountBasis::Gross {
        usd_micros: 123_456,
    };
    eq(gross_env.amount_basis(), gross, "gross amount preserved")?;

    let incremental_env = coded(
        Cov::Partial,
        Why::PartialCoverage,
        800,
        BASIS_INCREMENTAL,
        7_890,
    )?;
    let incremental = AmountBasis::Incremental { usd_micros: 7_890 };
    eq(
        incremental_env.amount_basis(),
        incremental,
        "incremental amount preserved",
    )?;

    let uncertain_env = coded(
        Cov::Unreadable,
        Why::SourceUnreadable,
        300,
        BASIS_UNCERTAIN,
        42,
    )?;
    let uncertain = AmountBasis::Uncertain { usd_micros: 42 };
    eq(
        uncertain_env.amount_basis(),
        uncertain,
        "uncertain amount preserved",
    )
}

#[test]
fn from_code_rejects_unknown_and_mismatched_basis_codes() -> TestResult {
    let cases = [
        (Cov::Fresh, Why::None, 900, 9, 0),
        (Cov::NoCoverage, Why::FieldAbsent, 900, BASIS_ABSENT, 500),
        (Cov::Fresh, Why::None, 900, BASIS_KNOWN_ZERO, 500),
        (Cov::Stale, Why::StaleWindow, 900, BASIS_KNOWN_ZERO, 0),
        (Cov::Partial, Why::PartialCoverage, 900, BASIS_KNOWN_ZERO, 0),
        (Cov::Fresh, Why::None, 900, BASIS_ABSENT, 0),
    ];
    for (coverage, reason, confidence, code, amount) in cases {
        fact_err(
            coded(coverage, reason, confidence, code, amount),
            FactError::BasisCodeConflict { code },
            "mismatched basis code rejected",
        )?;
    }
    Ok(())
}

#[test]
fn independent_observations_keep_identity_when_confidence_changes() -> TestResult {
    let original = finding(7, fresh_gross(800)?)?;
    let weak = env(Cov::Unreadable, Why::SourceUnreadable, 250, UNCERTAIN)?;
    let swapped = finding(7, weak)?;
    eq(
        swapped.envelope().coverage_class(),
        Cov::Unreadable,
        "replaced coverage",
    )?;
    eq(
        swapped.envelope().confidence_permille(),
        250,
        "replaced confidence",
    )?;
    eq(
        swapped.stable_id(),
        original.stable_id(),
        "swap keeps stable id",
    )?;
    eq(
        swapped.observation_key(),
        original.observation_key(),
        "swap keeps observation key",
    )
}

#[test]
fn absent_never_becomes_known_zero() -> TestResult {
    let absent_env = absent()?;
    ok(absent_env.estimate_is_absent(), "absent envelope is absent")?;
    ok(
        !absent_env.estimate_is_known_zero(),
        "absent envelope is not known zero",
    )?;
    let zero_env = fresh_known_zero()?;
    ok(
        zero_env.estimate_is_known_zero(),
        "zero envelope is known zero",
    )?;
    ok(
        !zero_env.estimate_is_absent(),
        "zero envelope is not absent",
    )?;
    ok(
        absent_env.amount_basis_code() != zero_env.amount_basis_code(),
        "absent and known zero have distinct basis codes",
    )
}

#[test]
fn observation_timestamps_use_order_independent_earliest_time() -> TestResult {
    let early = Envelope::new(context()?, Cov::Fresh, Why::None, 10, 900, GROSS)?;
    let late = Envelope::new(context()?, Cov::Fresh, Why::None, 20, 900, GROSS)?;
    for (first, second) in [(early, late), (late, early)] {
        let mut log = FindingLog::new();
        added(&mut log, &finding(7, first)?, "first timestamp recorded")?;
        log.record(&finding(7, second)?)?;
        eq(
            first_entry(&log)?.envelope().observed_at_ms(),
            10,
            "earliest timestamp retained independent of arrival order",
        )?;
    }
    Ok(())
}

#[test]
fn absent_remains_a_non_successful_observation_after_replacement() -> TestResult {
    let mut log = FindingLog::new();
    let success = finding(7, fresh_gross(900)?)?;
    added(&mut log, &success, "valid finding recorded")?;
    let missing = finding(7, absent()?)?;
    eq(
        log.record(&missing)?,
        replaced(success.observation_key()),
        "missing estimate replaces prior assessment",
    )?;
    let stored = first_entry(&log)?;
    eq(
        stored.envelope().amount_basis(),
        ABSENT,
        "missing estimate remains absent",
    )?;
    eq(
        stored.envelope().next_action(),
        Next::CollectMissing,
        "missing estimate requires collection rather than assessment",
    )
}

#[test]
fn observation_key_matches_stable_digest() -> TestResult {
    let f = finding(42, fresh_gross(900)?)?;
    let expected = stable_digest(RULE, VERSION, SUBJECT, SOURCE)?;
    eq(
        *f.stable_id().as_bytes(),
        expected,
        "stable id is the identity digest",
    )?;
    let other_source = Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        b"cur",
        evidence_reference(b"cur"),
        42,
        fresh_gross(900)?,
    )?;
    eq(
        f.observation_key().stable_id(),
        other_source.observation_key().stable_id(),
        "observation key excludes provenance source",
    )?;
    eq(f.observation_key().period(), 42, "key carries period")
}

#[test]
fn adverse_explanation_retains_its_own_provenance_on_replay() -> TestResult {
    let original = Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        b"cost-explorer",
        evidence_reference(b"cost-explorer"),
        7,
        Envelope::new(context()?, Cov::Fresh, Why::None, 10, 900, GROSS)?,
    )?;
    for adverse in [
        Envelope::new(context()?, Cov::NoCoverage, Why::FieldAbsent, 20, 0, ABSENT)?,
        Envelope::new(
            context()?,
            Cov::Fresh,
            Why::RuleVersionMismatch,
            20,
            900,
            GROSS,
        )?,
        Envelope::new(
            EvidenceContext::unknown_scope(Eligibility::Eligible),
            Cov::Fresh,
            Why::None,
            20,
            900,
            GROSS,
        )?,
    ] {
        let cur = Finding::new(
            RULE,
            VERSION,
            SUBJECT,
            b"cur",
            evidence_reference(b"cur"),
            7,
            adverse,
        )?;
        for (first, second) in [(&original, &cur), (&cur, &original)] {
            let mut log = FindingLog::new();
            added(&mut log, first, "first observation")?;
            let key = first.observation_key();
            eq(log.record(second)?, replaced(key), "merge provenance")?;
            let merged = *first_entry(&log)?;
            eq(
                merged.envelope(),
                &adverse,
                "reason and timestamp stay together",
            )?;
            eq(
                merged.selected_context(),
                adverse.context(),
                "original context",
            )?;
            eq(merged.evidence_source(), b"cur", "adverse source")?;
            eq(
                merged.selected_provenance().evidence_reference(),
                evidence_reference(b"cur"),
                "adverse reference",
            )?;
            eq(
                merged.stable_id(),
                cur.stable_id(),
                "source-specific fingerprint",
            )?;
            for replay in [first, second] {
                eq(log.record(replay)?, duplicate(key), "exact replay")?;
                eq(
                    first_entry(&log)?,
                    &merged,
                    "replay does not change attribution",
                )?;
            }
        }
    }
    Ok(())
}

#[test]
fn eligibility_review_retains_the_contributing_secondary_reference() -> TestResult {
    let eligible = context()?;
    let default = EvidenceContext::known(Eligibility::DefaultResource, b"aws/account-1")?;
    for primary in [
        env(Cov::Stale, Why::StaleWindow, 400, GROSS)?,
        fresh_gross(400)?,
    ] {
        for (cur, inventory, expected) in [
            (default, eligible, b"cur".as_slice()),
            (eligible, default, b"inventory".as_slice()),
        ] {
            let mut log = FindingLog::new();
            for (source, envelope) in [
                (SOURCE, primary),
                (
                    b"cur",
                    env_with_context(cur, Cov::Fresh, Why::None, 900, GROSS)?,
                ),
                (
                    b"inventory",
                    env_with_context(inventory, Cov::Fresh, Why::None, 900, GROSS)?,
                ),
            ] {
                let observation = Finding::new(
                    RULE,
                    VERSION,
                    SUBJECT,
                    source,
                    evidence_reference(source),
                    7,
                    envelope,
                )?;
                log.record(&observation)?;
            }
            let merged = first_entry(&log)?;
            eq(
                merged.evidence_source(),
                SOURCE,
                "primary explanation changed",
            )?;
            eq(
                merged.envelope().next_action(),
                Next::ReviewEligibility,
                "default status lost",
            )?;
            let mut reasons = merged
                .provenance()
                .iter()
                .filter(|entry| entry.context() == &default);
            let reason = reasons
                .next()
                .ok_or(TestError::Check("default source lost"))?;
            eq(
                reason.source(),
                expected,
                "eligibility attributed to wrong source",
            )?;
            eq(
                reason.evidence_reference(),
                evidence_reference(expected),
                "eligibility reference changed",
            )?;
            ok(
                reasons.next().is_none(),
                "eligibility assigned to multiple sources",
            )?;
        }
    }
    Ok(())
}

#[test]
fn source_differences_deduplicate_and_retain_provenance() -> TestResult {
    let mut log = FindingLog::new();
    let first = identity(RULE, VERSION, SUBJECT, b"cost-explorer")?;
    let second = identity(RULE, VERSION, SUBJECT, b"cur")?;
    ok(
        first.stable_id() != second.stable_id(),
        "provenance fingerprints remain source-specific",
    )?;
    eq(
        first.observation_key(),
        second.observation_key(),
        "observation keys deduplicate across evidence sources",
    )?;
    added(&mut log, &first, "first source added")?;
    eq(
        log.record(&second)?,
        replaced(first.observation_key()),
        "second source merges into same finding",
    )?;
    eq(log.len(), 1, "cross-source replay remains one finding")?;
    let stored = first_entry(&log)?;
    eq(
        stored.provenance().len(),
        2,
        "both provenance records retained",
    )?;
    eq(
        stored.provenance()[0].source(),
        b"cost-explorer",
        "first source kept",
    )?;
    eq(
        stored.provenance()[1].source(),
        b"cur",
        "second source kept",
    )?;
    eq(
        stored.provenance()[0].evidence_reference(),
        evidence_reference(b"cost-explorer"),
        "first source reference retained",
    )?;
    eq(
        stored.provenance()[1].evidence_reference(),
        evidence_reference(b"cur"),
        "second source reference retained",
    )
}

#[test]
fn equal_timestamp_sources_choose_the_same_lexical_winner() -> TestResult {
    let envelope = Envelope::new(context()?, Cov::Fresh, Why::None, OBSERVED, 900, GROSS)?;
    let cost_explorer = Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        b"cost-explorer",
        evidence_reference(b"cost-explorer"),
        7,
        envelope,
    )?;
    let cur = Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        b"cur",
        evidence_reference(b"cur"),
        7,
        envelope,
    )?;
    let expected_digest = stable_digest(RULE, VERSION, SUBJECT, b"cost-explorer")?;

    for (first, second) in [(&cost_explorer, &cur), (&cur, &cost_explorer)] {
        let mut log = FindingLog::new();
        added(&mut log, first, "first source added")?;
        eq(
            log.record(second)?,
            replaced(first.observation_key()),
            "equal observation merges provenance",
        )?;

        let stored = first_entry(&log)?;
        eq(
            stored.evidence_source(),
            b"cost-explorer",
            "lexically smaller source wins",
        )?;
        eq(
            *stored.stable_id().as_bytes(),
            expected_digest,
            "winner digest follows selected source",
        )?;
        eq(
            stored.selected_provenance().source(),
            b"cost-explorer",
            "selected provenance source is canonical",
        )?;
        eq(
            stored.selected_provenance().evidence_reference(),
            evidence_reference(b"cost-explorer"),
            "selected reference follows canonical source",
        )?;
        eq(
            stored.envelope(),
            &envelope,
            "equal envelope remains unchanged",
        )?;
        eq(stored.provenance().len(), 2, "both sources are retained")?;
        ok(
            stored.provenance().iter().any(|source| {
                source.source() == b"cost-explorer"
                    && source.evidence_reference() == evidence_reference(b"cost-explorer")
            }),
            "cost-explorer provenance remains present",
        )?;
        ok(
            stored.provenance().iter().any(|source| {
                source.source() == b"cur"
                    && source.evidence_reference() == evidence_reference(b"cur")
            }),
            "CUR provenance remains present",
        )?;
    }
    Ok(())
}

#[test]
fn eight_provenance_sources_are_stored_and_ninth_is_rejected() -> TestResult {
    let sources: [&[u8]; 9] = [
        b"source-0",
        b"source-1",
        b"source-2",
        b"source-3",
        b"source-4",
        b"source-5",
        b"source-6",
        b"source-7",
        b"source-8",
    ];
    let envelope = fresh_gross(900)?;
    let first = Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        sources[0],
        evidence_reference(sources[0]),
        7,
        envelope,
    )?;
    let mut log = FindingLog::new();
    added(&mut log, &first, "first provenance source added")?;
    for source in sources.iter().copied().skip(1).take(7) {
        let next = Finding::new(
            RULE,
            VERSION,
            SUBJECT,
            source,
            evidence_reference(source),
            7,
            envelope,
        )?;
        eq(
            log.record(&next)?,
            replaced(first.observation_key()),
            "provenance source merged",
        )?;
    }
    let before_ninth = {
        let stored = first_entry(&log)?;
        eq(stored.provenance().len(), 8, "eight sources fit")?;
        for (source, provenance) in sources.iter().copied().take(8).zip(stored.provenance()) {
            eq(provenance.source(), source, "stored source retained")?;
            eq(
                provenance.evidence_reference(),
                evidence_reference(source),
                "stored reference retained",
            )?;
        }
        *stored
    };
    let ninth = Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        sources[8],
        evidence_reference(sources[8]),
        7,
        envelope,
    )?;
    fact_err(
        log.record(&ninth),
        FactError::ProvenanceFull { capacity: 8 },
        "ninth provenance source rejected",
    )?;
    eq(log.len(), 1, "rejected provenance leaves one finding")?;
    eq(
        first_entry(&log)?,
        &before_ninth,
        "rejected provenance leaves stored finding unchanged",
    )
}

#[test]
fn evidence_context_survives_and_blocks_unverified_assessment() -> TestResult {
    let eligible = context()?;
    let unknown_scope = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let default_resource = EvidenceContext::known(Eligibility::DefaultResource, b"aws/account-1")?;
    let fresh_zero = |context| env_with_context(context, Cov::Fresh, Why::None, 900, ZERO);
    let eligible_envelope = fresh_zero(eligible)?;
    eq(
        eligible_envelope.next_action(),
        Next::Assess,
        "known eligible zero can assess",
    )?;
    fact_err(
        fresh_zero(unknown_scope),
        FactError::UnverifiedKnownZero,
        "unknown scope cannot establish known zero",
    )?;
    fact_err(
        fresh_zero(default_resource),
        FactError::UnverifiedKnownZero,
        "default resource cannot establish known zero",
    )?;

    let unknown_gross = env_with_context(unknown_scope, Cov::Fresh, Why::None, 900, GROSS)?;
    eq(
        unknown_gross.next_action(),
        Next::ResolveScope,
        "unknown scope cannot assess",
    )?;
    let default_gross = env_with_context(default_resource, Cov::Fresh, Why::None, 900, GROSS)?;
    eq(
        default_gross.next_action(),
        Next::ReviewEligibility,
        "default resource cannot assess",
    )?;

    let mut log = FindingLog::new();
    let eligible_finding = finding(7, fresh_gross(900)?)?;
    added(&mut log, &eligible_finding, "eligible evidence recorded")?;
    let unknown_finding = finding(7, unknown_gross)?;
    eq(
        log.record(&unknown_finding)?,
        replaced(eligible_finding.observation_key()),
        "degraded scope supersedes assessment",
    )?;
    eq(
        first_entry(&log)?.envelope().context(),
        unknown_scope,
        "unknown scope preserved in finding",
    )?;
    eq(
        first_entry(&log)?.envelope().next_action(),
        Next::ResolveScope,
        "unknown scope stays non-assessing after dedup",
    )
}

#[test]
fn incompatible_zero_evidence_cannot_leave_an_assessment() -> TestResult {
    let mut log = FindingLog::new();
    let prior = finding(7, env(Cov::Fresh, Why::None, 900, ZERO)?)?;
    added(&mut log, &prior, "known zero")?;
    let other = EvidenceContext::known(Eligibility::Eligible, b"aws/account-2")?;
    let incompatible = finding(
        7,
        env_with_context(other, Cov::Fresh, Why::None, 900, ZERO)?,
    )?;
    fact_err(
        log.record(&incompatible),
        FactError::UnverifiedKnownZero,
        "different scopes cannot verify zero",
    )?;
    ok(log.is_empty(), "incompatible scopes revoke verified zero")?;
    added(&mut log, &prior, "known zero restored")?;
    let unknown = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let incoming = finding(
        7,
        env_with_context(unknown, Cov::Fresh, Why::None, 900, GROSS)?,
    )?;
    fact_err(
        log.record(&incoming),
        conflict(BASIS_KNOWN_ZERO, BASIS_GROSS, 0, 100),
        "unknown gross cannot silently replace zero",
    )?;
    ok(
        log.is_empty(),
        "conflicting unknown observation revokes prior zero",
    )
}

#[test]
fn rejected_conflicting_absent_after_success_revokes_publication() -> TestResult {
    let mut log = FindingLog::new();
    let success = ObservationInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period: 11,
        context: context()?,
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        observed_at_ms: OBSERVED,
        confidence_permille: 900,
        amount_basis: GROSS,
    };
    eq(
        log.record_observation(success)?,
        DedupOutcome::Added,
        "valid assessment published",
    )?;
    let adjacent = ObservationInput {
        period: 12,
        ..success
    };
    eq(
        log.record_observation(adjacent)?,
        DedupOutcome::Added,
        "adjacent assessment",
    )?;
    let invalid_absent = ObservationInput {
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        amount_basis: ABSENT,
        ..success
    };
    fact_err(
        log.record_observation(invalid_absent),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            basis_code: BASIS_ABSENT,
        },
        "absent estimate without no-coverage evidence rejected",
    )?;
    eq(log.len(), 1, "only the affected period is revoked")?;
    eq(first_entry(&log)?.period(), 12, "adjacent period survives")?;
    eq(
        first_entry(&log)?.envelope().next_action(),
        Next::Assess,
        "adjacent assessment retained",
    )
}

#[test]
fn rejected_known_zero_after_success_does_not_publish_partial_finding() -> TestResult {
    let mut log = FindingLog::new();
    let success = ObservationInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period: 7,
        context: context()?,
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        observed_at_ms: OBSERVED,
        confidence_permille: 900,
        amount_basis: GROSS,
    };
    eq(
        log.record_observation(success)?,
        DedupOutcome::Added,
        "valid observation enters the consuming boundary",
    )?;
    let unknown_scope = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let rejected = ObservationInput {
        context: unknown_scope,
        amount_basis: ZERO,
        ..success
    };
    fact_err(
        log.record_observation(rejected),
        FactError::UnverifiedKnownZero,
        "unknown-scope zero is rejected at admission",
    )?;
    eq(log.len(), 0, "rejected observation removes stale success")?;
    ok(log.is_empty(), "no current result is published")
}

#[test]
fn dedup_added_then_duplicate() -> TestResult {
    let mut log = FindingLog::new();
    let first = finding(7, fresh_gross(900)?)?;
    added(&mut log, &first, "first observation added")?;
    let again = finding(7, fresh_gross(900)?)?;
    eq(
        log.record(&again)?,
        duplicate(first.observation_key()),
        "identical is duplicate",
    )?;
    eq(log.len(), 1, "duplicate does not grow log")?;
    eq(
        first_entry(&log)?.observation_key(),
        first.observation_key(),
        "stored entry is first",
    )
}

#[test]
fn adverse_envelope_replaces_earlier_weaker() -> TestResult {
    let mut log = FindingLog::new();
    let success = finding(7, fresh_gross(1000)?)?;
    added(&mut log, &success, "success added")?;

    let adverse = finding(7, absent()?)?;
    eq(
        log.record(&adverse)?,
        replaced(success.observation_key()),
        "absent replaces success",
    )?;
    eq(
        first_entry(&log)?.envelope().coverage_class(),
        Cov::NoCoverage,
        "stored is adverse",
    )?;
    eq(
        log.record(&adverse)?,
        duplicate(success.observation_key()),
        "repeated adverse is duplicate",
    )?;
    let fresh = finding(7, fresh_gross(1000)?)?;
    eq(
        log.record(&fresh)?,
        duplicate(success.observation_key()),
        "less adverse does not replace",
    )?;

    let mut confidence_log = FindingLog::new();
    let base = finding(7, fresh_gross(1000)?)?;
    added(&mut confidence_log, &base, "base added")?;
    let lower = finding(7, fresh_gross(500)?)?;
    eq(
        confidence_log.record(&lower)?,
        replaced(base.observation_key()),
        "lower confidence replaces",
    )?;
    eq(
        first_entry(&confidence_log)?
            .envelope()
            .confidence_permille(),
        500,
        "stored is replacement",
    )
}

#[test]
fn conflicting_amounts_same_key_are_typed_errors() -> TestResult {
    let mut log = FindingLog::new();
    added(&mut log, &finding_gross(7, 100)?, "first gross added")?;
    fact_err(
        log.record(&finding_gross(7, 200)?),
        conflict(BASIS_GROSS, BASIS_GROSS, 100, 200),
        "different gross amounts conflict",
    )?;

    let mut incremental_log = FindingLog::new();
    added(
        &mut incremental_log,
        &finding_gross(7, 100)?,
        "gross base added",
    )?;
    let incremental = finding(
        7,
        env(Cov::Partial, Why::PartialCoverage, 800, INCREMENTAL)?,
    )?;
    fact_err(
        incremental_log.record(&incremental),
        conflict(BASIS_GROSS, BASIS_INCREMENTAL, 100, 100),
        "gross and incremental conflict",
    )?;
    ok(
        incremental_log.is_empty(),
        "partial conflict revokes prior assessment",
    )
}

#[test]
fn known_zero_vs_nonzero_conflicts_both_orders() -> TestResult {
    let mut zero_then_gross = FindingLog::new();
    added(
        &mut zero_then_gross,
        &finding(7, fresh_known_zero()?)?,
        "known zero added",
    )?;
    fact_err(
        zero_then_gross.record(&finding_gross(7, 500)?),
        conflict(BASIS_KNOWN_ZERO, BASIS_GROSS, 0, 500),
        "known zero then gross conflicts",
    )?;

    let mut gross_then_zero = FindingLog::new();
    added(&mut gross_then_zero, &finding_gross(7, 500)?, "gross added")?;
    fact_err(
        gross_then_zero.record(&finding(7, fresh_known_zero()?)?),
        conflict(BASIS_GROSS, BASIS_KNOWN_ZERO, 500, 0),
        "gross then known zero conflicts",
    )?;

    let mut zero_twice = FindingLog::new();
    let zero = finding(7, fresh_known_zero()?)?;
    added(&mut zero_twice, &zero, "known zero added")?;
    let zero_again = finding(7, fresh_known_zero()?)?;
    eq(
        zero_twice.record(&zero_again)?,
        duplicate(zero.observation_key()),
        "known zero twice duplicate",
    )?;

    let mut gross_zero_first = FindingLog::new();
    added(
        &mut gross_zero_first,
        &finding_gross(7, 0)?,
        "gross zero added",
    )?;
    fact_err(
        gross_zero_first.record(&finding(7, fresh_known_zero()?)?),
        conflict(BASIS_GROSS, BASIS_KNOWN_ZERO, 0, 0),
        "gross zero then known zero conflicts",
    )?;

    let mut known_zero_first = FindingLog::new();
    added(
        &mut known_zero_first,
        &finding(7, fresh_known_zero()?)?,
        "known zero added",
    )?;
    fact_err(
        known_zero_first.record(&finding_gross(7, 0)?),
        conflict(BASIS_KNOWN_ZERO, BASIS_GROSS, 0, 0),
        "known zero then gross zero conflicts",
    )
}

#[test]
fn rejected_conflict_does_not_change_stored_entries() -> TestResult {
    let mut log = FindingLog::new();
    added(&mut log, &finding_gross(7, 100)?, "first key added")?;
    added(&mut log, &finding_gross(8, 300)?, "second key added")?;
    fact_err(
        log.record(&finding_gross(7, 200)?),
        conflict(BASIS_GROSS, BASIS_GROSS, 100, 200),
        "conflict on first key rejected",
    )?;
    eq(log.len(), 2, "rejected record leaves size")?;
    eq(
        first_entry(&log)?.envelope().amount_basis(),
        AmountBasis::Gross { usd_micros: 100 },
        "rejected record leaves amount",
    )
}

#[test]
fn period_subject_version_separation() -> TestResult {
    let base = identity(RULE, VERSION, SUBJECT, SOURCE)?;
    let next_period = finding(8, fresh_gross(900)?)?;
    let other_subject = identity(RULE, VERSION, b"svc/other", SOURCE)?;
    let other_version = identity(RULE, b"v2", SUBJECT, SOURCE)?;
    let other_rule = identity(b"rule-other", VERSION, SUBJECT, SOURCE)?;
    ok(
        base.observation_key() != next_period.observation_key(),
        "adjacent periods distinct",
    )?;
    ok(
        base.observation_key() != other_subject.observation_key(),
        "subject separates keys",
    )?;
    ok(
        base.observation_key() != other_version.observation_key(),
        "version separates keys",
    )?;
    ok(
        base.observation_key() != other_rule.observation_key(),
        "rule separates keys",
    )?;

    let mut log = FindingLog::new();
    added(&mut log, &base, "base added")?;
    added(&mut log, &next_period, "next period added")?;
    added(&mut log, &other_subject, "other subject added")?;
    added(&mut log, &other_version, "other version added")?;
    added(&mut log, &other_rule, "other rule added")?;
    eq(log.len(), 5, "five distinct keys stored")?;
    eq(
        log.entries()[0].rule_id(),
        RULE,
        "original rule remains stored",
    )?;
    eq(
        log.entries()[4].rule_id(),
        b"rule-other",
        "different rule remains separately stored",
    )
}

#[test]
fn smallest_and_largest_period_ids_are_admitted_through_public_api() -> TestResult {
    let periods = [0, u64::MAX - 1, u64::MAX];
    let observation = ObservationInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period: periods[0],
        context: context()?,
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        observed_at_ms: OBSERVED,
        confidence_permille: 900,
        amount_basis: GROSS,
    };
    let mut log = FindingLog::new();
    for period in periods {
        eq(
            log.record_observation(ObservationInput {
                period,
                ..observation
            })?,
            DedupOutcome::Added,
            "arbitrary distinct period admitted through public API",
        )?;
    }
    eq(log.len(), periods.len(), "all arbitrary periods stored")?;
    for (entry, period) in log.entries().iter().zip(periods) {
        eq(
            entry.period(),
            period,
            "stored period remains opaque and exact",
        )?;
    }
    Ok(())
}

#[test]
fn absent_first_is_never_replaced_by_known_zero() -> TestResult {
    let mut log = FindingLog::new();
    let absent_observation = finding(7, absent()?)?;
    added(&mut log, &absent_observation, "absent added")?;
    let zero = finding(7, fresh_known_zero()?)?;
    eq(
        log.record(&zero)?,
        replaced(absent_observation.observation_key()),
        "zero retained as secondary evidence",
    )?;
    ok(
        first_entry(&log)?.envelope().estimate_is_absent(),
        "stored estimate stays absent",
    )
}

#[test]
fn full_log_dedups_before_capacity() -> TestResult {
    let mut log = FindingLog::new();
    for index in 0..MAX_LOG_ENTRIES {
        let index = u64::try_from(index)?;
        let subject = index.to_be_bytes();
        let observation = Finding::new(
            RULE,
            VERSION,
            &subject,
            SOURCE,
            evidence_reference(SOURCE),
            index,
            fresh_gross(500)?,
        )?;
        added(&mut log, &observation, "distinct keys fill log")?;
    }
    eq(log.len(), MAX_LOG_ENTRIES, "log at capacity")?;

    let subject = 500u64.to_be_bytes();
    let existing = Finding::new(
        RULE,
        VERSION,
        &subject,
        SOURCE,
        evidence_reference(SOURCE),
        500,
        fresh_gross(500)?,
    )?;
    eq(
        log.record(&existing)?,
        duplicate(existing.observation_key()),
        "full log dedups",
    )?;
    eq(
        log.len(),
        MAX_LOG_ENTRIES,
        "duplicate at capacity leaves size",
    )?;

    let subject = 999_999u64.to_be_bytes();
    let fresh_key = Finding::new(
        RULE,
        VERSION,
        &subject,
        SOURCE,
        evidence_reference(SOURCE),
        999_999,
        fresh_gross(500)?,
    )?;
    fact_err(
        log.record(&fresh_key),
        FactError::LogFull {
            capacity: MAX_LOG_ENTRIES,
        },
        "new key at capacity rejected",
    )
}

#[test]
fn next_action_maps_every_coverage_and_reason_path() -> TestResult {
    let cases = [
        (Cov::Fresh, Why::None, GROSS, 900, Next::Assess),
        (Cov::Fresh, Why::None, ZERO, 900, Next::Assess),
        (
            Cov::Fresh,
            Why::RuleVersionMismatch,
            GROSS,
            900,
            Next::ReviewRule,
        ),
        (
            Cov::Fresh,
            Why::SuppressionExpired,
            GROSS,
            900,
            Next::ReviewSuppression,
        ),
        (Cov::Stale, Why::StaleWindow, GROSS, 400, Next::Refresh),
        (
            Cov::Stale,
            Why::RuleVersionMismatch,
            GROSS,
            400,
            Next::ReviewRule,
        ),
        (
            Cov::Stale,
            Why::SuppressionExpired,
            GROSS,
            400,
            Next::ReviewSuppression,
        ),
        (
            Cov::Partial,
            Why::PartialCoverage,
            INCREMENTAL,
            800,
            Next::CollectMissing,
        ),
        (
            Cov::Partial,
            Why::RuleVersionMismatch,
            INCREMENTAL,
            800,
            Next::ReviewRule,
        ),
        (
            Cov::Partial,
            Why::SuppressionExpired,
            INCREMENTAL,
            800,
            Next::ReviewSuppression,
        ),
        (
            Cov::NoCoverage,
            Why::FieldAbsent,
            ABSENT,
            0,
            Next::CollectMissing,
        ),
        (
            Cov::NoCoverage,
            Why::RuleVersionMismatch,
            ABSENT,
            0,
            Next::ReviewRule,
        ),
        (
            Cov::NoCoverage,
            Why::SuppressionExpired,
            ABSENT,
            0,
            Next::ReviewSuppression,
        ),
        (
            Cov::Unreadable,
            Why::SourceUnreadable,
            UNCERTAIN,
            250,
            Next::RestoreAccess,
        ),
        (
            Cov::Unreadable,
            Why::RuleVersionMismatch,
            UNCERTAIN,
            250,
            Next::RestoreAccess,
        ),
        (
            Cov::Unreadable,
            Why::SuppressionExpired,
            UNCERTAIN,
            250,
            Next::RestoreAccess,
        ),
    ];
    for (coverage, reason, basis, confidence, expected) in cases {
        eq(
            env(coverage, reason, confidence, basis)?.next_action(),
            expected,
            "next_action path",
        )?;
    }
    Ok(())
}

#[test]
fn review_reasons_are_constructible_only_on_allowed_coverage() -> TestResult {
    ok(
        env(Cov::Fresh, Why::RuleVersionMismatch, 900, GROSS).is_ok(),
        "mismatch on fresh",
    )?;
    ok(
        env(Cov::NoCoverage, Why::SuppressionExpired, 0, ABSENT).is_ok(),
        "expiry on absent",
    )?;
    fact_err(
        env(Cov::Fresh, Why::RuleVersionMismatch, 900, ABSENT),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::RuleVersionMismatch,
            basis_code: BASIS_ABSENT,
        },
        "absent basis on fresh inconsistent",
    )
}

proptest! {
    #[test]
    fn stable_id_ignores_period_while_observation_key_tracks_it(
        period in any::<u64>(),
        other in any::<u64>(),
    ) {
        let a = finding(period, fresh_gross(900)?)?;
        let b = finding(other, fresh_gross(900)?)?;
        eq(a.stable_id(), b.stable_id(), "stable id ignores period")?;
        eq(a.observation_key() == b.observation_key(), period == other, "key equality is period equality")?;
    }

    #[test]
    fn recording_the_same_observation_twice_is_a_duplicate(period in any::<u64>()) {
        let mut log = FindingLog::new();
        let observation = ObservationInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: SOURCE,
            evidence_reference: evidence_reference(SOURCE),
            period,
            context: context()?,
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            observed_at_ms: OBSERVED,
            confidence_permille: 900,
            amount_basis: GROSS,
        };
        eq(
            log.record_observation(observation)?,
            DedupOutcome::Added,
            "first observation added through public API",
        )?;
        let key = first_entry(&log)?.observation_key();
        eq(
            log.record_observation(observation)?,
            duplicate(key),
            "identical observation is duplicate through public API",
        )?;
        eq(log.len(), 1, "duplicate does not grow log")?;
    }

    #[test]
    fn arbitrary_distinct_periods_are_admitted_through_public_api(period in any::<u64>()) {
        let other = period.wrapping_add(1);
        let observation = ObservationInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: SOURCE,
            evidence_reference: evidence_reference(SOURCE),
            period,
            context: context()?,
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            observed_at_ms: OBSERVED,
            confidence_permille: 900,
            amount_basis: GROSS,
        };
        let mut log = FindingLog::new();
        eq(
            log.record_observation(observation)?,
            DedupOutcome::Added,
            "first arbitrary period admitted",
        )?;
        eq(
            log.record_observation(ObservationInput { period: other, ..observation })?,
            DedupOutcome::Added,
            "second distinct arbitrary period admitted",
        )?;
        eq(log.len(), 2, "both distinct periods stored")?;
        eq(log.entries()[0].period(), period, "first period remains opaque")?;
        eq(log.entries()[1].period(), other, "second period remains opaque")?;
        ok(
            log.entries()[0].observation_key() != log.entries()[1].observation_key(),
            "distinct periods remain distinct stored keys",
        )?;
    }

    #[test]
    fn lower_confidence_replaces_higher_but_not_the_reverse(
        higher in 0u16..=1000,
        lower in 0u16..=1000,
    ) {
        prop_assume!(higher > lower);
        let strong = finding(7, fresh_gross(higher)?)?;
        let weak = finding(7, fresh_gross(lower)?)?;

        let mut forward = FindingLog::new();
        added(&mut forward, &strong, "stronger added")?;
        eq(forward.record(&weak)?, replaced(strong.observation_key()), "weaker replaces")?;
        eq(first_entry(&forward)?.envelope().confidence_permille(), lower, "stored is weaker")?;

        let mut reverse = FindingLog::new();
        added(&mut reverse, &weak, "weaker added")?;
        eq(reverse.record(&strong)?, replaced(weak.observation_key()), "both confidence observations retained")?;
        eq(first_entry(&reverse)?.provenance(), first_entry(&forward)?.provenance(), "confidence provenance lost")?;
        eq(first_entry(&reverse)?.envelope().confidence_permille(), lower, "stored stays weaker")?;
    }

    #[test]
    fn next_action_is_fixed_by_path_not_confidence(confidence in 0u16..=999) {
        let fresh = env(Cov::Fresh, Why::None, confidence, GROSS)?;
        eq(fresh.next_action(), Next::Assess, "fresh is assessed at any confidence")?;
        let unreadable = env(Cov::Unreadable, Why::SourceUnreadable, confidence, UNCERTAIN)?;
        eq(unreadable.next_action(), Next::RestoreAccess, "unreadable needs access")?;
    }
}
