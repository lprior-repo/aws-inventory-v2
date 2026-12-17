use super::*;

fn revocation_observation(
    observed_at_ms: u64,
    coverage_class: Cov,
    reason_code: Why,
    amount_basis: AmountBasis,
) -> Result<ObservationInput<'static>, FactError> {
    Ok(ObservationInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period: 1,
        context: context()?,
        coverage_class,
        reason_code,
        observed_at_ms,
        confidence_permille: if amount_basis == ZERO { 900 } else { 0 },
        amount_basis,
    })
}

fn known_zero_at(observed_at_ms: u64) -> Result<ObservationInput<'static>, FactError> {
    revocation_observation(observed_at_ms, Cov::Fresh, Why::None, ZERO)
}

fn absent_at(observed_at_ms: u64) -> Result<ObservationInput<'static>, FactError> {
    revocation_observation(observed_at_ms, Cov::NoCoverage, Why::FieldAbsent, ABSENT)
}

#[test]
fn provenance_capacity_revokes_until_a_strictly_newer_verified_observation(
) -> TestResult {
    let mut log = FindingLog::new();
    eq(
        log.record_observation(known_zero_at(1)?)?,
        DedupOutcome::Added,
        "first verified zero is published",
    )?;
    let key = first_entry(&log)?.observation_key();
    for observed_at_ms in 2..=8 {
        eq(
            log.record_observation(known_zero_at(observed_at_ms)?)?,
            replaced(key),
            "distinct timestamp is retained as provenance",
        )?;
    }
    eq(
        first_entry(&log)?.provenance().len(),
        8,
        "eight distinct observations fill provenance",
    )?;
    eq(
        first_entry(&log)?.envelope().amount_basis(),
        ZERO,
        "verified zero is initially assessable",
    )?;

    fact_err(
        log.record_observation(absent_at(9)?),
        FactError::ProvenanceFull { capacity: 8 },
        "valid adverse evidence fails at provenance capacity",
    )?;
    ok(log.is_empty(), "capacity failure revokes publication")?;

    for observed_at_ms in [1, 8, 9] {
        fact_err(
            log.record_observation(known_zero_at(observed_at_ms)?),
            FactError::RevokedObservation,
            "stale or equal-time zero cannot restore a revoked result",
        )?;
        ok(log.is_empty(), "rejected replay publishes nothing")?;
    }

    eq(
        log.record_observation(known_zero_at(10)?)?,
        DedupOutcome::Added,
        "strictly newer verified zero recovers",
    )?;
    let recovered = first_entry(&log)?;
    eq(recovered.period(), 1, "recovered finding retains its period")?;
    eq(
        recovered.envelope().observed_at_ms(),
        10,
        "recovery stores the newer observation",
    )?;
    eq(
        recovered.envelope().amount_basis(),
        ZERO,
        "recovery remains known zero",
    )?;
    eq(
        recovered.envelope().next_action(),
        Next::Assess,
        "new verified zero restores assessment",
    )
}

#[test]
fn malformed_adverse_evidence_revokes_until_newer_verified_observation() -> TestResult {
    let mut log = FindingLog::new();
    eq(
        log.record_observation(known_zero_at(1)?)?,
        DedupOutcome::Added,
        "initial verified zero is published",
    )?;

    let malformed_absent = revocation_observation(9, Cov::Fresh, Why::None, ABSENT)?;
    fact_err(
        log.record_observation(malformed_absent),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            basis_code: BASIS_ABSENT,
        },
        "malformed adverse evidence is rejected",
    )?;
    ok(log.is_empty(), "malformed adverse evidence revokes publication")?;

    fact_err(
        log.record_observation(known_zero_at(9)?),
        FactError::RevokedObservation,
        "same-time zero cannot reassess after malformed adverse evidence",
    )?;
    ok(log.is_empty(), "stale zero publishes nothing")?;

    eq(
        log.record_observation(known_zero_at(10)?)?,
        DedupOutcome::Added,
        "newer verified zero recovers after malformed evidence",
    )?;
    let recovered = first_entry(&log)?;
    eq(
        recovered.envelope().observed_at_ms(),
        10,
        "only the newer observation is published",
    )?;
    eq(
        recovered.envelope().amount_basis(),
        ZERO,
        "recovered amount is verified zero",
    )?;
    eq(
        recovered.envelope().next_action(),
        Next::Assess,
        "newer verified evidence permits assessment",
    )
}
