use super::{
    Cov, DedupOutcome, Eligibility, EvidenceContext, FactError, Field, FindingLog, GROSS, Next,
    OBSERVED, ObservationInput, ObservationKey, RULE, SOURCE, SUBJECT, TestError, TestResult,
    VERSION, Why, context, duplicate, eq, evidence_reference, fact_err, first_entry, ok,
};

const BAD_CONFIDENCE: u16 = 1_001;
const CONFIDENCE_ERROR: FactError = FactError::ConfidenceOutOfRange {
    value: BAD_CONFIDENCE,
};

fn gross_a() -> Result<ObservationInput<'static>, FactError> {
    Ok(ObservationInput {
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
    })
}

fn malformed_gross(
    prior: ObservationInput<'static>,
    context: EvidenceContext,
) -> ObservationInput<'static> {
    let source = b"cur";
    ObservationInput {
        context,
        evidence_source: source,
        evidence_reference: evidence_reference(source),
        observed_at_ms: OBSERVED + 1,
        confidence_permille: BAD_CONFIDENCE,
        ..prior
    }
}

fn assert_gross(
    log: &FindingLog,
    expected: &ObservationInput<'_>,
    key: ObservationKey,
) -> TestResult {
    let [stored] = log.entries() else {
        return Err(TestError::Check("exactly one gross finding is published"));
    };
    let [source] = stored.provenance() else {
        return Err(TestError::Check(
            "only the admitted source explains the gross",
        ));
    };
    let envelope = stored.envelope();
    eq(stored.observation_key(), key, "gross identity is unchanged")?;
    eq(
        (
            envelope.context(),
            envelope.coverage_class(),
            envelope.reason_code(),
            envelope.observed_at_ms(),
            envelope.confidence_permille(),
            envelope.amount_basis(),
            envelope.next_action(),
        ),
        (
            expected.context,
            Cov::Fresh,
            Why::None,
            expected.observed_at_ms,
            expected.confidence_permille,
            GROSS,
            Next::Assess,
        ),
        "gross envelope retains the admitted assessment",
    )?;
    eq(
        (source.source(), source.evidence_reference()),
        (expected.evidence_source, expected.evidence_reference),
        "exact admitted source and evidence reference",
    )?;
    eq(
        source.observation(),
        envelope,
        "source retains its admitted envelope",
    )
}

fn admit_gross(
    log: &mut FindingLog,
    prior: &ObservationInput<'_>,
) -> Result<ObservationKey, TestError> {
    eq(
        log.record_observation(*prior)?,
        DedupOutcome::Added,
        "initial gross is admitted",
    )?;
    let key = first_entry(log)?.observation_key();
    assert_gross(log, prior, key)?;
    Ok(key)
}

#[test]
fn malformed_gross_in_distinct_scope_revokes_until_strictly_newer_evidence() -> TestResult {
    let prior = gross_a()?;
    let scope_b = EvidenceContext::known(Eligibility::Eligible, b"aws/account-2")?;
    let malformed = malformed_gross(prior, scope_b);
    let corrected_at_cutoff = ObservationInput {
        confidence_permille: 1_000,
        ..malformed
    };
    let mut log = FindingLog::new();
    let key = admit_gross(&mut log, &prior)?;

    fact_err(
        log.record_observation(malformed),
        CONFIDENCE_ERROR,
        "gross from another scope exceeds the confidence limit",
    )?;
    ok(
        log.is_empty(),
        "mixed-scope rejection removes the assessment",
    )?;
    for stale in [prior, corrected_at_cutoff] {
        fact_err(
            log.record_observation(stale),
            FactError::RevokedObservation,
            "gross before or at the cutoff cannot restore assessment",
        )?;
        ok(log.is_empty(), "stale gross cannot publish a finding")?;
    }

    let recovered = ObservationInput {
        observed_at_ms: OBSERVED + 2,
        ..prior
    };
    eq(
        log.record_observation(recovered)?,
        DedupOutcome::Added,
        "strictly newer valid gross restores assessment",
    )?;
    assert_gross(&log, &recovered, key)?;
    fact_err(
        log.record_observation(malformed),
        CONFIDENCE_ERROR,
        "replayed mixed-scope gross is still malformed",
    )?;
    fact_err(
        log.record_observation(corrected_at_cutoff),
        FactError::RevokedObservation,
        "the cutoff still excludes corrected gross after recovery",
    )?;
    assert_gross(&log, &recovered, key)
}

#[test]
fn malformed_gross_in_same_scope_keeps_admitted_evidence() -> TestResult {
    let prior = gross_a()?;
    let malformed = malformed_gross(prior, prior.context);
    let mut log = FindingLog::new();
    let key = admit_gross(&mut log, &prior)?;

    fact_err(
        log.record_observation(malformed),
        CONFIDENCE_ERROR,
        "gross from the same scope exceeds the confidence limit",
    )?;
    assert_gross(&log, &prior, key)?;
    eq(
        log.record_observation(prior)?,
        duplicate(key),
        "same-scope rejection leaves the original observation replayable",
    )?;
    assert_gross(&log, &prior, key)
}

#[test]
fn bad_source_in_distinct_scope_cannot_revoke_admitted_evidence() -> TestResult {
    let prior = gross_a()?;
    let scope_b = EvidenceContext::known(Eligibility::Eligible, b"aws/account-2")?;
    let malformed = ObservationInput {
        evidence_source: b"",
        ..malformed_gross(prior, scope_b)
    };
    let mut log = FindingLog::new();
    let key = admit_gross(&mut log, &prior)?;

    fact_err(
        log.record_observation(malformed),
        CONFIDENCE_ERROR,
        "malformed envelope with an invalid source is rejected",
    )?;
    assert_gross(&log, &prior, key)?;
    fact_err(
        log.record_observation(ObservationInput {
            confidence_permille: 1_000,
            ..malformed
        }),
        FactError::EmptyField {
            field: Field::EvidenceSource,
        },
        "otherwise valid gross with an empty source is rejected",
    )?;
    assert_gross(&log, &prior, key)?;
    eq(
        log.record_observation(prior)?,
        duplicate(key),
        "invalid source cannot make the original observation stale",
    )?;
    assert_gross(&log, &prior, key)
}
