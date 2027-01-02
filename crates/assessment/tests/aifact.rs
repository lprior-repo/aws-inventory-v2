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

use inventory_assessment::evidence::fact::{
    AmountBasis, BASIS_ABSENT, BASIS_GROSS, BASIS_INCREMENTAL, BASIS_KNOWN_ZERO, BASIS_UNCERTAIN,
    CoverageClass as Cov, DedupOutcome, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Field, Finding, FindingLog, MAX_LOG_ENTRIES, MAX_PROVENANCE_SOURCES,
    NextAction as Next, ObservationInput, ObservationKey, ReasonCode as Why, stable_digest,
};
use proptest::prelude::*;

#[path = "aifact/malformed_scope.rs"]
mod malformed_scope;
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
    Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: context()?,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: OBSERVED,
        confidence_permille: confidence,
        amount_basis: basis,
    })
}

fn env_with_context(
    context: EvidenceContext,
    coverage: Cov,
    reason: Why,
    confidence: u16,
    basis: AmountBasis,
) -> Result<Envelope, FactError> {
    Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: OBSERVED,
        confidence_permille: confidence,
        amount_basis: basis,
    })
}

fn coded(
    coverage: Cov,
    reason: Why,
    confidence: u16,
    code: u8,
    amount: u64,
) -> Result<Envelope, FactError> {
    Envelope::from_code(&inventory_assessment::evidence::fact::CodedEnvelopeInput {
        context: context()?,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: OBSERVED,
        confidence_permille: confidence,
        code,
        amount_micros: amount,
    })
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
    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period,
        envelope,
    })
}

fn identity(
    rule: &[u8],
    version: &[u8],
    subject: &[u8],
    source: &[u8],
) -> Result<Finding, FactError> {
    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: rule,
        rule_version: version,
        subject_key: subject,
        evidence_source: source,
        evidence_reference: evidence_reference(source),
        period: 7,
        envelope: fresh_gross(900)?,
    })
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
    let early = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: context()?,
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        observed_at_ms: 10,
        confidence_permille: 900,
        amount_basis: GROSS,
    })?;
    let late = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: context()?,
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        observed_at_ms: 20,
        confidence_permille: 900,
        amount_basis: GROSS,
    })?;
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
    let other_source = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cur",
        evidence_reference: evidence_reference(b"cur"),
        period: 42,
        envelope: fresh_gross(900)?,
    })?;
    eq(
        f.observation_key().stable_id(),
        other_source.observation_key().stable_id(),
        "observation key excludes provenance source",
    )?;
    eq(f.observation_key().period(), 42, "key carries period")
}

#[path = "aifact/ledger.rs"]
mod ledger;
#[path = "aifact/provenance.rs"]
mod provenance;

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
        let snapshot = *first_entry(&log)?;
        let key = snapshot.observation_key();
        eq(
            log.record_observation(observation)?,
            duplicate(key),
            "identical observation is duplicate through public API",
        )?;
        eq(log.entries(), &[snapshot][..], "duplicate changed full snapshot")?;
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
        let [first, second] = log.entries() else {
            return Err(TestCaseError::fail("expected exactly two distinct periods"));
        };
        eq(first.period(), period, "first period remains opaque")?;
        eq(second.period(), other, "second period remains opaque")?;
        ok(
            first.observation_key() != second.observation_key(),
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
