use super::*;

#[path = "revocation/recovery_order.rs"]
mod recovery_order;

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

fn exact_replay_preserves_snapshot(
    log: &mut FindingLog,
    replay: ObservationInput<'static>,
    expected: Finding,
) -> TestResult {
    eq(
        log.record_observation(replay)?,
        duplicate(expected.observation_key()),
        "exact provenance replay deduplicates",
    )?;
    eq(
        log.entries(),
        &[expected][..],
        "exact replay preserves snapshot",
    )
}

fn exact_provenance_is_retained(
    finding: &Finding,
    input: ObservationInput<'_>,
    what: &'static str,
) -> TestResult {
    let Some(source) = finding.provenance().iter().find(|source| {
        source.source() == input.evidence_source
            && source.evidence_reference() == input.evidence_reference
            && source.context() == &input.context
            && source.observation().observed_at_ms() == input.observed_at_ms
    }) else {
        return Err(TestError::Check(what));
    };
    let observation = source.observation();
    eq(observation.coverage_class(), input.coverage_class, what)?;
    eq(observation.reason_code(), input.reason_code, what)?;
    eq(
        observation.confidence_permille(),
        input.confidence_permille,
        what,
    )?;
    eq(observation.amount_basis(), input.amount_basis, what)
}

#[test]
fn provenance_capacity_revokes_until_a_strictly_newer_verified_observation() -> TestResult {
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
    eq(
        recovered.period(),
        1,
        "recovered finding retains its period",
    )?;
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
fn repeated_malformed_scope_evidence_advances_the_tombstone_cutoff() -> TestResult {
    let scope_a = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let scope_b = EvidenceContext::known(Eligibility::Eligible, b"aws/account-b")?;
    let scope_a_gross = ObservationInput {
        context: scope_a,
        amount_basis: GROSS,
        ..known_zero_at(1)?
    };
    let mut log = FindingLog::new();
    eq(
        log.record_observation(scope_a_gross)?,
        DedupOutcome::Added,
        "eligible scope-a gross is admitted",
    )?;
    let key = first_entry(&log)?.observation_key();

    let malformed_at_two = ObservationInput {
        context: scope_b,
        observed_at_ms: 2,
        confidence_permille: 1_001,
        amount_basis: GROSS,
        ..scope_a_gross
    };
    fact_err(
        log.record_observation(malformed_at_two),
        FactError::ConfidenceOutOfRange { value: 1_001 },
        "malformed scope-b gross revokes scope-a publication",
    )?;
    ok(
        log.is_empty(),
        "malformed scope-b gross tombstones the finding",
    )?;

    let malformed_at_four = ObservationInput {
        observed_at_ms: 4,
        ..malformed_at_two
    };
    fact_err(
        log.record_observation(malformed_at_four),
        FactError::ConfidenceOutOfRange { value: 1_001 },
        "repeated malformed scope-b gross advances the tombstone cutoff",
    )?;
    for observed_at_ms in [3, 4] {
        fact_err(
            log.record_observation(ObservationInput {
                observed_at_ms,
                ..scope_a_gross
            }),
            FactError::RevokedObservation,
            "scope-a gross at or below the latest malformed cutoff is rejected",
        )?;
        ok(log.is_empty(), "stale scope-a gross remains unpublished")?;
    }

    let recovery = ObservationInput {
        observed_at_ms: 5,
        ..scope_a_gross
    };
    eq(
        log.record_observation(recovery)?,
        DedupOutcome::Added,
        "strictly newer eligible scope-a gross recovers the finding",
    )?;
    let recovered = *first_entry(&log)?;
    eq(
        recovered.observation_key(),
        key,
        "recovery preserves finding identity",
    )?;
    eq(
        recovered.envelope().context(),
        scope_a,
        "recovery retains eligible scope-a context",
    )?;
    eq(
        recovered.envelope().amount_basis(),
        GROSS,
        "recovery retains the exact admitted gross amount basis",
    )?;
    eq(
        recovered.envelope().observed_at_ms(),
        5,
        "recovery retains the strictly newer timestamp",
    )?;
    eq(
        recovered.envelope().next_action(),
        Next::Assess,
        "recovered gross is assessable",
    )?;
    exact_replay_preserves_snapshot(&mut log, recovery, recovered)
}

#[test]
fn unobserved_region_invalidates_an_assessment_even_after_replay()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_assessment::iac::cloudformation_coverage::{
        PaginationOutcome, StackListEvidence, classify_stack_coverage,
    };
    use inventory_core::inventory::Region;
    let region = Region::parse("us-east-1")?;
    let complete = classify_stack_coverage(
        &region,
        StackListEvidence::Succeeded {
            pagination: PaginationOutcome::Exhausted,
            pages: 1,
            stacks: &[],
        },
    );
    let missing = classify_stack_coverage(&region, StackListEvidence::NotRequested);
    let success = ObservationInput {
        coverage_class: complete.coverage_class(),
        reason_code: complete.reason_code(),
        subject_key: region.as_str().as_bytes(),
        ..known_zero_at(1)?
    };
    let absence = ObservationInput {
        observed_at_ms: 2,
        coverage_class: missing.coverage_class(),
        reason_code: missing.reason_code(),
        amount_basis: ABSENT,
        ..success
    };
    let mut log = FindingLog::new();
    assert_eq!(log.record_observation(success)?, DedupOutcome::Added);
    let key = first_entry(&log)?.observation_key();
    assert_eq!(log.record_observation(success)?, duplicate(key));
    assert_eq!(first_entry(&log)?.envelope().next_action(), Next::Assess);
    assert_eq!(log.record_observation(absence)?, replaced(key));
    let retained_absence = *first_entry(&log)?;
    assert_eq!(log.record_observation(success)?, duplicate(key));
    assert_eq!(log.entries(), &[retained_absence]);
    assert_eq!(retained_absence.envelope().amount_basis(), ABSENT);
    assert_eq!(
        retained_absence.envelope().next_action(),
        Next::CollectMissing
    );
    assert_eq!(retained_absence.envelope().observed_at_ms(), 2);

    let mut log = FindingLog::new();
    assert_eq!(log.record_observation(success)?, DedupOutcome::Added);
    assert_eq!(first_entry(&log)?.envelope().next_action(), Next::Assess);
    let recovered_key = first_entry(&log)?.observation_key();
    let rejected_absence = ObservationInput {
        observed_at_ms: u64::MAX,
        ..absence
    };
    fact_err(
        log.record_observation(rejected_absence),
        FactError::InvalidObservationTime,
        "invalid CloudFormation absence is rejected after a successful assessment",
    )?;
    ok(
        log.is_empty(),
        "rejected CloudFormation absence revokes stale successful publication",
    )?;

    let recovered_success = ObservationInput {
        observed_at_ms: 4,
        ..success
    };
    eq(
        log.record_observation(recovered_success)?,
        DedupOutcome::Added,
        "newer CloudFormation success restores assessment",
    )?;
    let recovered_snapshot = *first_entry(&log)?;
    assert_eq!(recovered_snapshot.observation_key(), recovered_key);
    assert_eq!(recovered_snapshot.envelope().amount_basis(), ZERO);
    assert_eq!(recovered_snapshot.envelope().observed_at_ms(), 4);
    assert_eq!(recovered_snapshot.envelope().next_action(), Next::Assess);
    fact_err(
        log.record_observation(rejected_absence),
        FactError::InvalidObservationTime,
        "replayed rejected CloudFormation absence remains invalid",
    )?;
    eq(
        log.entries(),
        &[recovered_snapshot][..],
        "rejected replay preserves the complete recovered snapshot",
    )?;
    Ok(())
}

#[test]
fn maximum_representable_observation_time_is_accepted() -> TestResult {
    let timestamp = i64::MAX.unsigned_abs();
    let mut log = FindingLog::new();
    eq(
        log.record_observation(known_zero_at(timestamp)?)?,
        DedupOutcome::Added,
        "largest representable timestamp is accepted",
    )?;
    eq(
        first_entry(&log)?.envelope().observed_at_ms(),
        timestamp,
        "accepted timestamp is preserved",
    )
}

#[test]
fn invalid_time_on_verified_zero_preserves_the_prior_assessment() -> TestResult {
    let mut log = FindingLog::new();
    log.record_observation(known_zero_at(1)?)?;
    let before = *first_entry(&log)?;
    fact_err(
        log.record_observation(known_zero_at(u64::MAX)?),
        FactError::InvalidObservationTime,
        "invalid time is rejected before publishing a verified zero",
    )?;
    assert_eq!(log.entries(), &[before]);
    assert_eq!(first_entry(&log)?.envelope().next_action(), Next::Assess);
    Ok(())
}

#[test]
fn invalid_adverse_clock_cannot_permanently_revoke_an_identity() -> TestResult {
    for timestamp in [i64::MAX.unsigned_abs() + 1, u64::MAX] {
        let mut log = FindingLog::new();
        log.record_observation(known_zero_at(5)?)?;
        for _ in 0..2 {
            fact_err(
                log.record_observation(absent_at(timestamp)?),
                FactError::InvalidObservationTime,
                "invalid observation timestamp",
            )?;
            ok(log.is_empty(), "invalid absence cannot leave a stale zero")?;
        }
        fact_err(
            log.record_observation(known_zero_at(5)?),
            FactError::RevokedObservation,
            "invalid clock still invalidates prior evidence",
        )?;
        log.record_observation(known_zero_at(6)?)?;
        fact_err(
            log.record_observation(known_zero_at(5)?),
            FactError::RevokedObservation,
            "recovery cannot re-admit pre-revocation evidence",
        )?;
        eq(
            first_entry(&log)?.envelope().observed_at_ms(),
            6,
            "only newer evidence survives",
        )?;
        fact_err(
            log.record_observation(absent_at(timestamp)?),
            FactError::InvalidObservationTime,
            "replayed invalid clock is rejected after recovery",
        )?;
        let recovered = first_entry(&log)?;
        eq(
            recovered.envelope().observed_at_ms(),
            6,
            "invalid-clock replay preserves recovered evidence",
        )?;
        eq(
            recovered.envelope().amount_basis(),
            ZERO,
            "invalid-clock replay does not replace the verified amount",
        )?;
        eq(
            recovered.envelope().next_action(),
            Next::Assess,
            "invalid-clock replay preserves successful assessment",
        )?;
    }
    Ok(())
}

#[test]
fn opaque_adjacent_periods_keep_invalid_clock_revocation_isolated() -> TestResult {
    let target_period = u64::MAX;
    let neighbor_period = u64::MAX - 1;
    let target_observation = ObservationInput {
        period: target_period,
        ..known_zero_at(7)?
    };
    let neighbor_observation = ObservationInput {
        period: neighbor_period,
        ..known_zero_at(3)?
    };
    let mut log = FindingLog::new();
    eq(
        log.record_observation(target_observation)?,
        DedupOutcome::Added,
        "maximum opaque period is accepted",
    )?;
    eq(
        log.record_observation(neighbor_observation)?,
        DedupOutcome::Added,
        "adjacent maximum-minus-one period remains distinct",
    )?;
    let neighbor = *log
        .entries()
        .iter()
        .find(|entry| entry.period() == neighbor_period)
        .ok_or(TestError::Check("maximum-minus-one period was not stored"))?;
    eq(neighbor.envelope().observed_at_ms(), 3, "neighbor clock")?;
    eq(
        first_entry(&log)?.period(),
        target_period,
        "maximum period retains its opaque value",
    )?;
    eq(
        first_entry(&log)?.envelope().observed_at_ms(),
        7,
        "target clock differs from the neighbor clock",
    )?;

    let invalid_absence = ObservationInput {
        period: target_period,
        ..absent_at(u64::MAX)?
    };
    fact_err(
        log.record_observation(invalid_absence),
        FactError::InvalidObservationTime,
        "invalid clock revokes only the maximum period",
    )?;
    eq(
        log.entries(),
        &[neighbor][..],
        "neighbor survives initial revocation",
    )?;

    fact_err(
        log.record_observation(invalid_absence),
        FactError::InvalidObservationTime,
        "identical invalid-clock replay remains invalid",
    )?;
    eq(
        log.entries(),
        &[neighbor][..],
        "invalid replay leaves neighbor unchanged",
    )?;

    fact_err(
        log.record_observation(target_observation),
        FactError::RevokedObservation,
        "same-cutoff observation cannot recover the maximum period",
    )?;
    eq(
        log.entries(),
        &[neighbor][..],
        "same-cutoff rejection leaves neighbor unchanged",
    )?;

    let recovery = ObservationInput {
        period: target_period,
        ..known_zero_at(8)?
    };
    eq(
        log.record_observation(recovery)?,
        DedupOutcome::Added,
        "higher fresh clock recovers the maximum period",
    )?;
    let recovered = *log
        .entries()
        .iter()
        .find(|entry| entry.period() == target_period)
        .ok_or(TestError::Check("maximum period did not recover"))?;
    eq(recovered.envelope().observed_at_ms(), 8, "recovery clock")?;
    eq(
        recovered.envelope().amount_basis(),
        ZERO,
        "recovery stays verified zero",
    )?;
    eq(
        recovered.envelope().next_action(),
        Next::Assess,
        "recovery is assessable",
    )?;

    fact_err(
        log.record_observation(invalid_absence),
        FactError::InvalidObservationTime,
        "invalid-clock replay remains invalid after recovery",
    )?;
    eq(
        log.entries(),
        &[neighbor, recovered][..],
        "invalid replay preserves recovery and the adjacent neighbor",
    )
}

#[test]
fn aggregate_and_recovered_snapshots_are_not_raw_observations() -> TestResult {
    let mut source = FindingLog::new();
    let mut destination = FindingLog::new();
    destination.record_observation(known_zero_at(5)?)?;
    let initial = *first_entry(&destination)?;
    source.record_observation(known_zero_at(1)?)?;
    source.record_observation(known_zero_at(2)?)?;
    fact_err(
        destination.record(first_entry(&source)?),
        FactError::AggregateObservation,
        "merged snapshot cannot import secondary observations",
    )?;
    let malformed = revocation_observation(9, Cov::Fresh, Why::None, ABSENT)?;
    ok(source.record_observation(malformed).is_err(), "bad absence")?;
    source.record_observation(known_zero_at(10)?)?;
    fact_err(
        destination.record(first_entry(&source)?),
        FactError::AggregateObservation,
        "import cannot discard a recovered snapshot watermark",
    )?;
    eq(
        first_entry(&destination)?,
        &initial,
        "invalid imports did not merge",
    )?;
    source.record_observation(known_zero_at(11)?)?;
    eq(
        first_entry(&source)?.envelope().observed_at_ms(),
        11,
        "newer fresh observation advances recovery",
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
    let key = first_entry(&log)?.observation_key();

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
    ok(
        log.is_empty(),
        "malformed adverse evidence revokes publication",
    )?;

    eq(
        log.record_observation(known_zero_at(11)?)?,
        DedupOutcome::Added,
        "newer verified zero recovers after malformed evidence",
    )?;
    let recovered = *first_entry(&log)?;
    eq(
        recovered.observation_key(),
        key,
        "recovery preserves the finding identity",
    )?;
    fact_err(
        log.record_observation(malformed_absent),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            basis_code: BASIS_ABSENT,
        },
        "identical malformed absence replay is rejected",
    )?;
    eq(
        log.entries(),
        &[recovered][..],
        "identical malformed replay preserves the complete recovery snapshot",
    )?;

    fact_err(
        log.record_observation(known_zero_at(9)?),
        FactError::RevokedObservation,
        "an observation at the revocation cutoff cannot recover",
    )?;
    eq(
        log.entries(),
        &[recovered][..],
        "cutoff-equal rejection preserves the recovered snapshot",
    )?;
    eq(
        log.record_observation(known_zero_at(11)?)?,
        duplicate(key),
        "exact recovery observation deduplicates",
    )?;
    eq(
        log.entries(),
        &[recovered][..],
        "exact recovery duplicate preserves the complete snapshot",
    )?;

    eq(
        log.record_observation(known_zero_at(10)?)?,
        replaced(key),
        "an earlier observation above the cutoff updates the retained history",
    )?;
    let replaced = first_entry(&log)?;
    eq(
        replaced.observation_key(),
        key,
        "earlier allowed observation preserves the finding identity",
    )?;
    eq(
        replaced.envelope().observed_at_ms(),
        11,
        "earlier observation cannot displace a newer recovery",
    )?;
    eq(
        replaced.provenance().len(),
        2,
        "recovery and earlier allowed observation remain in provenance",
    )?;
    ok(
        replaced
            .provenance()
            .iter()
            .any(|source| source.observation().observed_at_ms() == 11),
        "recovery observation remains in provenance",
    )?;
    ok(
        replaced
            .provenance()
            .iter()
            .any(|source| source.observation().observed_at_ms() == 10),
        "earlier allowed observation remains in provenance",
    )?;
    eq(
        replaced.envelope().amount_basis(),
        ZERO,
        "earlier allowed observation retains verified zero",
    )?;
    eq(
        replaced.envelope().next_action(),
        Next::Assess,
        "earlier allowed observation remains assessable",
    )
}

#[test]
fn cross_scope_review_reselects_retained_absence_and_preserves_recovery_evidence() -> TestResult {
    let scope_a = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let scope_b = EvidenceContext::known(Eligibility::Eligible, b"aws/account-b")?;
    let initial_zero = ObservationInput {
        context: scope_a,
        ..known_zero_at(1)?
    };
    let malformed_absence = ObservationInput {
        context: scope_a,
        ..revocation_observation(2, Cov::Fresh, Why::None, ABSENT)?
    };
    let valid_absence = ObservationInput {
        context: scope_a,
        ..absent_at(2)?
    };
    let recovered_zero = ObservationInput {
        context: scope_a,
        ..known_zero_at(3)?
    };
    let unverified_incoming = ObservationInput {
        evidence_source: b"scope-b",
        evidence_reference: evidence_reference(b"scope-b"),
        context: scope_b,
        reason_code: Why::RuleVersionMismatch,
        ..known_zero_at(4)?
    };
    let mut log = FindingLog::new();

    eq(
        log.record_observation(initial_zero)?,
        DedupOutcome::Added,
        "initial scope-a zero is published",
    )?;
    let key = first_entry(&log)?.observation_key();
    fact_err(
        log.record_observation(malformed_absence),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            basis_code: BASIS_ABSENT,
        },
        "malformed absence revokes the initial zero",
    )?;
    ok(log.is_empty(), "malformed absence removes the publication")?;

    eq(
        log.record_observation(valid_absence)?,
        DedupOutcome::Added,
        "valid absence at the cutoff is retained",
    )?;
    let absence = *first_entry(&log)?;
    eq(
        absence.observation_key(),
        key,
        "absence preserves finding identity",
    )?;
    eq(
        absence.envelope().amount_basis(),
        ABSENT,
        "absence is not presented as an amount",
    )?;
    exact_provenance_is_retained(&absence, valid_absence, "exact cutoff absence provenance")?;
    exact_replay_preserves_snapshot(&mut log, valid_absence, absence)?;

    eq(
        log.record_observation(recovered_zero)?,
        replaced(key),
        "strictly newer zero recovers the finding",
    )?;
    let recovered = *first_entry(&log)?;
    eq(
        recovered.envelope().observed_at_ms(),
        3,
        "recovery time is exact",
    )?;
    eq(
        recovered.envelope().amount_basis(),
        ZERO,
        "recovery remains a verified zero",
    )?;
    eq(
        recovered.envelope().next_action(),
        Next::Assess,
        "recovered zero is assessable",
    )?;
    eq(
        recovered.provenance().len(),
        2,
        "absence and recovery are retained",
    )?;
    exact_provenance_is_retained(&recovered, valid_absence, "recovered absence provenance")?;
    exact_provenance_is_retained(&recovered, recovered_zero, "exact recovery provenance")?;

    eq(
        log.record_observation(unverified_incoming)?,
        replaced(key),
        "conflicting scopes must not publish the recovered zero",
    )?;
    let retained = *first_entry(&log)?;
    eq(
        retained.stable_id(),
        absence.stable_id(),
        "retained absence identity",
    )?;
    eq(
        retained.envelope().observed_at_ms(),
        2,
        "retained absence time",
    )?;
    eq(
        retained.envelope().amount_basis(),
        ABSENT,
        "scope conflict is not zero",
    )?;
    eq(
        retained.envelope().next_action(),
        Next::ResolveScope,
        "resolve conflicting scope",
    )?;
    eq(
        retained.selected_context(),
        scope_a,
        "original absence scope",
    )?;
    eq(
        retained.provenance().len(),
        3,
        "all observations are retained",
    )?;
    for input in [valid_absence, recovered_zero, unverified_incoming] {
        exact_provenance_is_retained(&retained, input, "scope conflict provenance")?;
        exact_replay_preserves_snapshot(&mut log, input, retained)?;
    }
    Ok(())
}

#[test]
fn stale_gross_replay_preserves_fresh_recovery_snapshot_and_provenance() -> TestResult {
    let initial_gross = ObservationInput {
        amount_basis: GROSS,
        ..known_zero_at(1)?
    };
    let malformed_absence = revocation_observation(2, Cov::Fresh, Why::None, ABSENT)?;
    let valid_absence = absent_at(2)?;
    let stale_gross = ObservationInput {
        coverage_class: Cov::Stale,
        reason_code: Why::StaleWindow,
        amount_basis: GROSS,
        ..known_zero_at(3)?
    };
    let fresh_recovery = ObservationInput {
        amount_basis: GROSS,
        ..known_zero_at(4)?
    };
    let mut expected_snapshot = None;
    for ordering in [[stale_gross, fresh_recovery], [fresh_recovery, stale_gross]] {
        let mut log = FindingLog::new();
        eq(
            log.record_observation(initial_gross)?,
            DedupOutcome::Added,
            "initial gross assessment is recorded",
        )?;
        let key = first_entry(&log)?.observation_key();
        fact_err(
            log.record_observation(malformed_absence),
            FactError::EnvelopeInconsistent {
                coverage_class: Cov::Fresh,
                reason_code: Why::None,
                basis_code: BASIS_ABSENT,
            },
            "malformed absence revokes the initial gross assessment",
        )?;
        ok(
            log.is_empty(),
            "malformed absence removes the published finding",
        )?;
        eq(
            log.record_observation(valid_absence)?,
            DedupOutcome::Added,
            "valid field absence is retained at the revocation cutoff",
        )?;
        for observation in ordering {
            eq(
                log.record_observation(observation)?,
                replaced(key),
                "stale gross and fresh recovery evidence are both retained",
            )?;
        }

        let recovered = *first_entry(&log)?;
        eq(
            recovered.observation_key(),
            key,
            "recovery preserves identity",
        )?;
        eq(
            recovered.envelope().observed_at_ms(),
            4,
            "fresh recovery remains selected",
        )?;
        eq(
            recovered.envelope().coverage_class(),
            Cov::Fresh,
            "selected recovery is fresh",
        )?;
        eq(
            recovered.envelope().reason_code(),
            Why::None,
            "selected recovery has no adverse reason",
        )?;
        eq(
            recovered.envelope().confidence_permille(),
            900,
            "selected recovery retains confidence",
        )?;
        eq(
            recovered.envelope().amount_basis(),
            GROSS,
            "selected recovery retains the exact gross amount",
        )?;
        eq(
            recovered.envelope().context(),
            context()?,
            "selected recovery retains its eligible scope",
        )?;
        eq(
            recovered.envelope().next_action(),
            Next::Assess,
            "fresh recovery remains assessable",
        )?;
        eq(
            recovered.provenance().len(),
            3,
            "all three observations remain",
        )?;
        exact_provenance_is_retained(&recovered, valid_absence, "valid absence provenance")?;
        exact_provenance_is_retained(&recovered, stale_gross, "stale gross provenance")?;
        exact_provenance_is_retained(&recovered, fresh_recovery, "fresh recovery provenance")?;
        eq(
            recovered
                .selected_provenance()
                .observation()
                .observed_at_ms(),
            4,
            "selected provenance identifies the fresh recovery",
        )?;

        let replay = log.record_observation(stale_gross)?;
        ok(
            replay == duplicate(key) && log.entries() == &[recovered][..],
            "stale replay is a duplicate and preserves the complete recovered snapshot",
        )?;
        if let Some(expected) = expected_snapshot {
            eq(
                recovered,
                expected,
                "both recovery orders produce the identical complete snapshot",
            )?;
        } else {
            expected_snapshot = Some(recovered);
        }
    }
    Ok(())
}

#[test]
fn field_absence_and_newer_zero_are_order_independent_after_revocation() -> TestResult {
    let malformed_absence = revocation_observation(2, Cov::Fresh, Why::None, ABSENT)?;
    let valid_absence = absent_at(2)?;
    let later_absence = absent_at(3)?;
    let recovered_zero = known_zero_at(5)?;
    let mut expected_snapshot = None;

    for observations in [
        [later_absence, recovered_zero],
        [recovered_zero, later_absence],
    ] {
        let mut log = FindingLog::new();
        eq(
            log.record_observation(known_zero_at(1)?)?,
            DedupOutcome::Added,
            "initial verified zero is recorded",
        )?;
        let key = first_entry(&log)?.observation_key();
        fact_err(
            log.record_observation(malformed_absence),
            FactError::EnvelopeInconsistent {
                coverage_class: Cov::Fresh,
                reason_code: Why::None,
                basis_code: BASIS_ABSENT,
            },
            "malformed absence revokes the initial zero",
        )?;
        ok(
            log.is_empty(),
            "malformed absence removes the initial finding",
        )?;
        eq(
            log.record_observation(valid_absence)?,
            DedupOutcome::Added,
            "valid absence is retained at the revocation cutoff",
        )?;
        for observation in observations {
            eq(
                log.record_observation(observation)?,
                replaced(key),
                "distinct post-revocation evidence is retained",
            )?;
        }

        let snapshot = *first_entry(&log)?;
        eq(
            snapshot.observation_key(),
            key,
            "recovery preserves identity",
        )?;
        eq(
            snapshot.envelope().observed_at_ms(),
            5,
            "newer verified zero stays selected",
        )?;
        eq(
            snapshot.envelope().coverage_class(),
            Cov::Fresh,
            "selected zero has fresh coverage",
        )?;
        eq(
            snapshot.envelope().reason_code(),
            Why::None,
            "selected zero has no adverse reason",
        )?;
        eq(
            snapshot.envelope().confidence_permille(),
            900,
            "selected zero retains confidence",
        )?;
        eq(
            snapshot.envelope().amount_basis(),
            ZERO,
            "field absence never becomes an amount",
        )?;
        eq(
            snapshot.envelope().context(),
            context()?,
            "selected zero retains its eligible scope",
        )?;
        eq(
            snapshot.envelope().next_action(),
            Next::Assess,
            "newer verified zero remains assessable",
        )?;
        eq(
            snapshot.provenance().len(),
            3,
            "all absence and recovery evidence remains",
        )?;
        exact_provenance_is_retained(&snapshot, valid_absence, "cutoff absence provenance")?;
        exact_provenance_is_retained(&snapshot, later_absence, "later absence provenance")?;
        exact_provenance_is_retained(&snapshot, recovered_zero, "recovery provenance")?;
        eq(
            snapshot
                .selected_provenance()
                .observation()
                .observed_at_ms(),
            5,
            "selected provenance identifies the newer zero",
        )?;
        if let Some(expected) = expected_snapshot {
            eq(
                snapshot,
                expected,
                "both arrival orders produce the identical complete snapshot",
            )?;
        } else {
            expected_snapshot = Some(snapshot);
        }
    }
    Ok(())
}

#[test]
fn malformed_absence_at_newer_time_advances_cutoff_without_clearing_sticky_review() -> TestResult {
    let mut log = FindingLog::new();

    eq(
        log.record_observation(known_zero_at(1)?)?,
        DedupOutcome::Added,
        "initial verified zero is published",
    )?;
    let key = first_entry(&log)?.observation_key();

    let malformed_at_two = revocation_observation(2, Cov::Fresh, Why::None, ABSENT)?;
    fact_err(
        log.record_observation(malformed_at_two),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            basis_code: BASIS_ABSENT,
        },
        "malformed absence degrades the successful assessment",
    )?;
    ok(log.is_empty(), "malformed absence revokes publication")?;

    let review_absence =
        revocation_observation(2, Cov::NoCoverage, Why::RuleVersionMismatch, ABSENT)?;
    eq(
        log.record_observation(review_absence)?,
        DedupOutcome::Added,
        "same-time review absence is retained after degradation",
    )?;
    let degraded = *first_entry(&log)?;
    eq(
        degraded.envelope().amount_basis(),
        ABSENT,
        "degraded evidence remains absent",
    )?;
    eq(
        degraded.envelope().reason_code(),
        Why::RuleVersionMismatch,
        "degraded evidence requires rule review",
    )?;
    eq(
        degraded.envelope().next_action(),
        Next::ReviewRule,
        "degraded evidence retains its review action",
    )?;
    exact_provenance_is_retained(&degraded, review_absence, "degraded rule-review provenance")?;

    let malformed_at_four = revocation_observation(4, Cov::Fresh, Why::None, ABSENT)?;
    fact_err(
        log.record_observation(malformed_at_four),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            basis_code: BASIS_ABSENT,
        },
        "newer malformed absence is rejected while review evidence is retained",
    )?;
    eq(
        log.len(),
        1,
        "malformed absence retains the degraded finding",
    )?;
    eq(
        first_entry(&log)?.observation_key(),
        key,
        "malformed absence retains the degraded identity",
    )?;
    eq(
        first_entry(&log)?.envelope(),
        degraded.envelope(),
        "malformed absence retains the sticky review envelope",
    )?;
    eq(
        first_entry(&log)?.provenance(),
        degraded.provenance(),
        "malformed absence retains the degraded evidence provenance",
    )?;
    let after_cutoff = *first_entry(&log)?;
    exact_replay_preserves_snapshot(&mut log, review_absence, after_cutoff)?;
    fact_err(
        log.record_observation(revocation_observation(
            2,
            Cov::NoCoverage,
            Why::FieldAbsent,
            ABSENT,
        )?),
        FactError::RevokedObservation,
        "same-time absence with a different reason is not a replay",
    )?;
    fact_err(
        log.record_observation(known_zero_at(3)?),
        FactError::RevokedObservation,
        "zero below the newer malformed-absence cutoff is rejected",
    )?;
    eq(
        first_entry(&log)?.observation_key(),
        key,
        "stale zero rejection preserves the degraded identity",
    )?;
    eq(
        first_entry(&log)?.envelope(),
        degraded.envelope(),
        "stale zero rejection preserves the sticky review envelope",
    )?;
    eq(
        first_entry(&log)?.provenance(),
        degraded.provenance(),
        "stale zero rejection preserves the degraded evidence provenance",
    )?;

    let recovery = known_zero_at(5)?;
    eq(
        log.record_observation(recovery)?,
        replaced(key),
        "strictly newer zero is retained as recovery evidence",
    )?;
    let recovered = *first_entry(&log)?;
    eq(
        recovered.observation_key(),
        key,
        "recovery preserves the finding identity",
    )?;
    eq(
        recovered.envelope().observed_at_ms(),
        2,
        "review evidence remains selected after recovery",
    )?;
    eq(
        recovered.envelope().amount_basis(),
        ABSENT,
        "recovery does not turn absence into an amount",
    )?;
    eq(
        recovered.envelope().reason_code(),
        Why::RuleVersionMismatch,
        "recovery preserves the sticky review reason",
    )?;
    eq(
        recovered.envelope().next_action(),
        Next::ReviewRule,
        "recovery does not publish an assessment before rule review",
    )?;
    ok(
        recovered.provenance().iter().any(|source| {
            source.observation().observed_at_ms() == 5
                && source.observation().amount_basis() == ZERO
        }),
        "new verified zero is retained as secondary provenance",
    )?;
    eq(
        recovered
            .selected_provenance()
            .observation()
            .observed_at_ms(),
        2,
        "selected provenance remains the review absence",
    )?;
    exact_provenance_is_retained(
        &recovered,
        review_absence,
        "recovery preserves exact sticky rule-review provenance",
    )?;
    exact_provenance_is_retained(
        &recovered,
        recovery,
        "recovery preserves exact verified-zero provenance",
    )?;
    exact_replay_preserves_snapshot(&mut log, recovery, recovered)
}

#[test]
fn invalid_clock_with_empty_source_does_not_revoke_or_mutate() -> TestResult {
    let mut log = FindingLog::new();
    log.record_observation(known_zero_at(5)?)?;
    let original = *first_entry(&log)?;
    let invalid_absence = ObservationInput {
        evidence_source: b"",
        observed_at_ms: u64::MAX,
        coverage_class: Cov::NoCoverage,
        reason_code: Why::FieldAbsent,
        confidence_permille: 0,
        amount_basis: ABSENT,
        ..known_zero_at(5)?
    };

    fact_err(
        log.record_observation(invalid_absence),
        FactError::InvalidObservationTime,
        "empty-source invalid clock is rejected",
    )?;
    eq(
        log.len(),
        1,
        "invalid evidence leaves the assessment published",
    )?;
    eq(
        first_entry(&log)?,
        &original,
        "invalid evidence does not mutate the finding",
    )?;
    fact_err(
        log.record_observation(absent_at(u64::MAX)?),
        FactError::InvalidObservationTime,
        "valid-source invalid clock remains eligible to revoke",
    )?;
    ok(
        log.is_empty(),
        "empty-source rejection did not suppress the valid absence",
    )
}

#[test]
fn full_log_distinct_revocations_recover_without_exceeding_capacity() -> TestResult {
    let mut log = FindingLog::new();
    for period in 1..=MAX_LOG_ENTRIES {
        let period = u64::try_from(period)?;
        log.record_observation(ObservationInput {
            period,
            ..known_zero_at(period)?
        })?;
    }
    eq(
        log.len(),
        MAX_LOG_ENTRIES,
        "log reaches its bounded capacity",
    )?;
    let original_key = first_entry(&log)?.observation_key();
    let second_key = log
        .entries()
        .get(1)
        .ok_or(TestError::Check("second finding was not stored"))?
        .observation_key();
    let unrelated_key = log
        .entries()
        .get(2)
        .ok_or(TestError::Check("unrelated finding was not stored"))?
        .observation_key();

    let first_invalid = ObservationInput {
        period: 1,
        ..absent_at(u64::MAX)?
    };
    fact_err(
        log.record_observation(first_invalid),
        FactError::InvalidObservationTime,
        "invalid-clock absence revokes its matching finding",
    )?;
    let second_invalid = ObservationInput {
        period: 2,
        ..absent_at(u64::MAX)?
    };
    fact_err(
        log.record_observation(second_invalid),
        FactError::InvalidObservationTime,
        "a distinct invalid-clock identity is also revoked",
    )?;
    for invalid in [first_invalid, second_invalid] {
        fact_err(
            log.record_observation(invalid),
            FactError::InvalidObservationTime,
            "repeated invalid-clock fingerprints do not change revocation state",
        )?;
    }
    eq(
        log.len(),
        MAX_LOG_ENTRIES - 2,
        "two distinct identities are revoked without releasing their capacity",
    )?;
    let new_period = u64::try_from(MAX_LOG_ENTRIES + 1)?;
    fact_err(
        log.record_observation(ObservationInput {
            period: new_period,
            ..known_zero_at(new_period)?
        }),
        FactError::LogFull {
            capacity: MAX_LOG_ENTRIES,
        },
        "distinct revoked identities occupy capacity and reject a new key",
    )?;
    eq(
        log.len(),
        MAX_LOG_ENTRIES - 2,
        "new-key rejection preserves active-entry count",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.observation_key() == unrelated_key)
            .map(|entry| entry.envelope().amount_basis()),
        Some(ZERO),
        "new-key rejection preserves an unrelated assessment",
    )?;
    for (index, entry) in log.entries().iter().enumerate() {
        let expected_period = u64::try_from(index + 3)?;
        let expected = Finding::new(
            RULE,
            VERSION,
            SUBJECT,
            SOURCE,
            evidence_reference(SOURCE),
            expected_period,
            Envelope::new(
                context()?,
                Cov::Fresh,
                Why::None,
                expected_period,
                900,
                ZERO,
            )?,
        )?;
        eq(
            entry,
            &expected,
            "new-key rejection preserves every active finding snapshot",
        )?;
    }
    eq(
        log.record_observation(ObservationInput {
            period: 1,
            observed_at_ms: 2,
            ..known_zero_at(2)?
        })?,
        DedupOutcome::Added,
        "newer evidence recovers the first revoked identity at full capacity",
    )?;
    let recovered = *log
        .entries()
        .iter()
        .find(|entry| entry.observation_key() == original_key)
        .ok_or(TestError::Check("period one did not recover"))?;
    eq(
        recovered.envelope().observed_at_ms(),
        2,
        "recovered observation time",
    )?;
    fact_err(
        log.record_observation(first_invalid),
        FactError::InvalidObservationTime,
        "replayed invalid clock remains rejected after recovery",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.observation_key() == original_key),
        Some(&recovered),
        "invalid-clock replay preserves the entire recovered assessment",
    )?;
    let second_recovery = ObservationInput {
        period: 2,
        observed_at_ms: 3,
        ..known_zero_at(3)?
    };
    eq(
        log.record_observation(second_recovery)?,
        DedupOutcome::Added,
        "strictly newer evidence recovers the second revoked identity",
    )?;
    eq(
        log.len(),
        MAX_LOG_ENTRIES,
        "recovering both tombstones retains exactly the original key count",
    )?;
    let second_recovered = *log
        .entries()
        .iter()
        .find(|entry| entry.observation_key() == second_key)
        .ok_or(TestError::Check("period two did not recover"))?;
    eq(
        second_recovered.envelope().observed_at_ms(),
        3,
        "second identity retains its strictly newer recovery",
    )?;
    fact_err(
        log.record_observation(second_invalid),
        FactError::InvalidObservationTime,
        "repeated fingerprint after recovery preserves the second identity",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.observation_key() == second_key),
        Some(&second_recovered),
        "repeated fingerprint leaves the second recovered snapshot unchanged",
    )?;
    fact_err(
        log.record_observation(ObservationInput {
            period: new_period,
            ..known_zero_at(new_period)?
        }),
        FactError::LogFull {
            capacity: MAX_LOG_ENTRIES,
        },
        "recovery does not release capacity for an additional identity",
    )?;
    eq(
        log.record_observation(ObservationInput {
            period: 3,
            observed_at_ms: 3,
            ..known_zero_at(3)?
        })?,
        duplicate(unrelated_key),
        "unrelated existing evidence still deduplicates",
    )?;
    eq(
        log.len(),
        MAX_LOG_ENTRIES,
        "distinct revocations, replay and recovery preserve capacity",
    )
}

#[test]
fn distinct_source_and_scope_frames_revoke_but_an_exact_replay_preserves_recovery() -> TestResult {
    let short = ObservationInput {
        period: 8,
        evidence_source: b"a",
        evidence_reference: EvidenceReference::from_bytes([0; 32]),
        context: EvidenceContext::known(Eligibility::Eligible, &[0, 0, 0, 0, 0, 0, 0, 1])?,
        ..absent_at(u64::MAX)?
    };
    let mut reference = [0; 32];
    reference[22] = 8;
    let long = ObservationInput {
        evidence_source: b"a\0\0\0\0\0\0\0\0\0\0",
        evidence_reference: EvidenceReference::from_bytes(reference),
        context: EvidenceContext::unknown_scope(Eligibility::Eligible),
        ..short
    };
    let mut log = FindingLog::new();
    log.record_observation(ObservationInput {
        period: 8,
        ..known_zero_at(1)?
    })?;
    for (adverse, time) in [(short, 2), (long, 3)] {
        fact_err(
            log.record_observation(adverse),
            FactError::InvalidObservationTime,
            "new malformed observation",
        )?;
        ok(
            log.is_empty(),
            "distinct adverse evidence revokes the current assessment",
        )?;
        log.record_observation(ObservationInput {
            period: 8,
            ..known_zero_at(time)?
        })?;
        let restored = *first_entry(&log)?;
        fact_err(
            log.record_observation(adverse),
            FactError::InvalidObservationTime,
            "exact invalid replay",
        )?;
        eq(
            log.entries(),
            &[restored][..],
            "exact replay preserves newer evidence",
        )?;
    }
    Ok(())
}

#[test]
fn saturated_clock_history_fails_closed_only_for_the_affected_identity() -> TestResult {
    let mut log = FindingLog::new();
    log.record_observation(known_zero_at(1)?)?;
    let key = first_entry(&log)?.observation_key();
    let other = ObservationInput {
        period: 2,
        ..known_zero_at(1)?
    };
    log.record_observation(other)?;
    let other_key = log
        .entries()
        .get(1)
        .ok_or(TestError::Check("missing period two"))?
        .observation_key();
    for i in 0..8 {
        fact_err(
            log.record_observation(absent_at(u64::MAX - i)?),
            FactError::InvalidObservationTime,
            "tracked invalid clock",
        )?;
        eq(log.len(), 1, "only the unaffected period survives")?;
        log.record_observation(known_zero_at(i + 2)?)?;
    }
    let untracked = absent_at(u64::MAX - 8)?;
    for recovered_at in [10, 11] {
        fact_err(
            log.record_observation(untracked),
            FactError::ProvenanceFull { capacity: 8 },
            "untracked absence is never ignored",
        )?;
        ok(
            !log.entries()
                .iter()
                .any(|entry| entry.observation_key() == key),
            "saturation revokes the assessment",
        )?;
        eq(
            log.record_observation(other)?,
            duplicate(other_key),
            "other period remains usable",
        )?;
        fact_err(
            log.record_observation(known_zero_at(recovered_at - 1)?),
            FactError::RevokedObservation,
            "equal watermark is not recovery",
        )?;
        eq(
            log.record_observation(known_zero_at(recovered_at)?)?,
            DedupOutcome::Added,
            "newer verified observations can recover even at saturation",
        )?;
        fact_err(
            log.record_observation(absent_at(u64::MAX)?),
            FactError::InvalidObservationTime,
            "first tracked absence remains recognized",
        )?;
        eq(
            log.len(),
            2,
            "tracked replay never revokes recovered evidence",
        )?;
    }

    let neighbor_absence = ObservationInput {
        period: 2,
        ..absent_at(u64::MAX)?
    };
    fact_err(
        log.record_observation(neighbor_absence),
        FactError::InvalidObservationTime,
        "saturated period does not consume its neighbor's invalid-clock capacity",
    )?;
    eq(log.len(), 1, "neighbor rejection revokes only the neighbor")?;
    let recovered_target = *log
        .entries()
        .iter()
        .find(|entry| entry.observation_key() == key)
        .ok_or(TestError::Check("saturated period recovery was lost"))?;
    fact_err(
        log.record_observation(ObservationInput {
            period: 2,
            ..known_zero_at(1)?
        }),
        FactError::RevokedObservation,
        "neighbor cannot recover from its stale observation",
    )?;
    eq(
        log.record_observation(ObservationInput {
            period: 2,
            ..known_zero_at(2)?
        })?,
        DedupOutcome::Added,
        "neighbor recovers independently with newer evidence",
    )?;
    let recovered_neighbor = *log
        .entries()
        .iter()
        .find(|entry| entry.observation_key() == other_key)
        .ok_or(TestError::Check("neighbor recovery was lost"))?;
    fact_err(
        log.record_observation(neighbor_absence),
        FactError::InvalidObservationTime,
        "tracked neighbor replay remains rejected after recovery",
    )?;
    fact_err(
        log.record_observation(absent_at(u64::MAX)?),
        FactError::InvalidObservationTime,
        "saturated period replay remains independently recognized",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.observation_key() == key),
        Some(&recovered_target),
        "neighbor replays preserve the saturated period's recovery",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.observation_key() == other_key),
        Some(&recovered_neighbor),
        "invalid-clock replays preserve the neighbor's recovery",
    )?;
    eq(log.len(), 2, "both independent recoveries remain published")
}

fn fill_invalid_replay_capacity(log: &mut FindingLog) -> TestResult {
    for index in 0..MAX_LOG_ENTRIES {
        let identity_index = index / MAX_PROVENANCE_SOURCES;
        let subject_key = u16::try_from(identity_index + 1)?.to_le_bytes();
        if index % MAX_PROVENANCE_SOURCES == 0 {
            eq(
                log.record_observation(ObservationInput {
                    subject_key: &subject_key,
                    period: 1,
                    ..known_zero_at(1)?
                })?,
                DedupOutcome::Added,
                "distinct identity is admitted",
            )?;
        }
        fact_err(
            log.record_observation(ObservationInput {
                subject_key: &subject_key,
                period: 1,
                ..absent_at(u64::MAX - u64::try_from(index)?)?
            }),
            FactError::InvalidObservationTime,
            "invalid clock revokes its identity and is retained globally",
        )?;
        eq(
            log.len(),
            identity_index,
            "revocation removes its active finding",
        )?;
        let recovered_at = u64::try_from(index + 2)?;
        eq(
            log.record_observation(ObservationInput {
                subject_key: &subject_key,
                period: 1,
                observed_at_ms: recovered_at,
                ..known_zero_at(recovered_at)?
            })?,
            DedupOutcome::Added,
            "newer evidence recovers without releasing that identity's replay history",
        )?;
    }
    eq(
        log.len(),
        MAX_LOG_ENTRIES.div_ceil(MAX_PROVENANCE_SOURCES),
        "recovered identities remain within the log bound",
    )
}

fn fail_closed_when_invalid_replay_capacity_is_full(
    log: &mut FindingLog,
    identity_count: usize,
    known_recovery: Finding,
) -> TestResult {
    let overflow_subject = u16::try_from(identity_count + 1)?.to_le_bytes();
    log.record_observation(ObservationInput {
        subject_key: &overflow_subject,
        period: 1,
        ..known_zero_at(1)?
    })?;
    fact_err(
        log.record_observation(ObservationInput {
            subject_key: &overflow_subject,
            period: 1,
            ..absent_at(u64::MAX - u64::try_from(MAX_LOG_ENTRIES)?)?
        }),
        FactError::InvalidReplayFull {
            capacity: MAX_LOG_ENTRIES,
        },
        "a new identity cannot extend the full cross-identity replay history",
    )?;
    eq(
        log.len(),
        identity_count,
        "untracked invalid evidence fails closed by removing its own finding",
    )?;
    ok(
        log.entries().iter().any(|entry| *entry == known_recovery),
        "history saturation preserves previously recovered identities",
    )?;

    let recovered_at = u64::try_from(MAX_LOG_ENTRIES + 2)?;
    eq(
        log.record_observation(ObservationInput {
            subject_key: &overflow_subject,
            period: 1,
            observed_at_ms: recovered_at,
            ..known_zero_at(recovered_at)?
        })?,
        DedupOutcome::Added,
        "strictly newer evidence recovers after fail-closed admission",
    )?;
    let next_subject = u16::try_from(identity_count + 2)?.to_le_bytes();
    log.record_observation(ObservationInput {
        subject_key: &next_subject,
        period: 1,
        ..known_zero_at(1)?
    })?;
    fact_err(
        log.record_observation(ObservationInput {
            subject_key: &next_subject,
            period: 1,
            ..absent_at(u64::MAX - u64::try_from(MAX_LOG_ENTRIES + 1)?)?
        }),
        FactError::InvalidReplayFull {
            capacity: MAX_LOG_ENTRIES,
        },
        "recovery does not create room for another identity's replay fingerprint",
    )?;
    ok(
        log.entries()
            .iter()
            .any(|entry| entry.subject_key() == overflow_subject),
        "fail-closed admission preserves the recovered overflow identity",
    )
}

#[test]
fn invalid_replay_admission_stays_bounded_across_identity_recovery() -> TestResult {
    let mut log = FindingLog::new();
    fill_invalid_replay_capacity(&mut log)?;
    let identity_count = MAX_LOG_ENTRIES.div_ceil(MAX_PROVENANCE_SOURCES);
    let first_subject = 1_u16.to_le_bytes();
    let recovered = *log
        .entries()
        .iter()
        .find(|entry| entry.subject_key() == first_subject)
        .ok_or(TestError::Check("first identity was not recovered"))?;
    fact_err(
        log.record_observation(ObservationInput {
            subject_key: &first_subject,
            period: 1,
            ..absent_at(u64::MAX)?
        }),
        FactError::InvalidObservationTime,
        "an old identity replay remains recognized after later recoveries",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.subject_key() == first_subject),
        Some(&recovered),
        "recognized replay preserves the recovered assessment",
    )?;
    fail_closed_when_invalid_replay_capacity_is_full(&mut log, identity_count, recovered)
}

#[test]
fn equal_time_absences_merge_after_gross_conflict_in_both_orders() -> TestResult {
    let observed_at_ms = 3;
    let scope_a = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let scope_b = EvidenceContext::known(Eligibility::Eligible, b"aws/account-b")?;
    let observation = |evidence_source: &'static [u8], scope: &'static [u8], amount_basis| {
        let absent = amount_basis == ABSENT;
        Ok::<ObservationInput<'static>, FactError>(ObservationInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source,
            evidence_reference: evidence_reference(evidence_source),
            period: 7,
            context: EvidenceContext::known(Eligibility::Eligible, scope)?,
            coverage_class: if absent { Cov::NoCoverage } else { Cov::Fresh },
            reason_code: if absent { Why::FieldAbsent } else { Why::None },
            observed_at_ms,
            confidence_permille: if absent { 0 } else { 900 },
            amount_basis,
        })
    };
    let gross_a = observation(b"scope-a", b"aws/account-a", GROSS)?;
    let gross_b = observation(
        b"scope-b",
        b"aws/account-b",
        AmountBasis::Gross { usd_micros: 200 },
    )?;
    let absence_a = observation(b"scope-a", b"aws/account-a", ABSENT)?;
    let absence_b = observation(b"scope-b", b"aws/account-b", ABSENT)?;
    for (first_confidence, reason_code) in [(900, Why::FieldAbsent), (0, Why::RuleVersionMismatch)]
    {
        let mut log = FindingLog::new();
        log.record_observation(gross_a)?;
        ok(
            matches!(
                log.record_observation(gross_b),
                Err(FactError::ConflictingObservation { .. })
            ),
            "conflicting gross must establish the revocation cutoff",
        )?;
        let at_cutoff = ObservationInput {
            confidence_permille: first_confidence,
            ..absence_a
        };
        log.record_observation(at_cutoff)?;
        let later = ObservationInput {
            observed_at_ms: 4,
            reason_code,
            context: at_cutoff.context,
            ..absence_b
        };
        log.record_observation(later)?;
        let retained = *first_entry(&log)?;
        eq(
            retained.envelope().observed_at_ms(),
            4,
            "later absence now primary",
        )?;
        eq(
            retained.provenance().len(),
            2,
            "both source observations retained",
        )?;
        eq(
            retained.selected_provenance().source(),
            b"scope-b",
            "later absence is selected after reselection",
        )?;
        eq(
            retained
                .selected_provenance()
                .observation()
                .observed_at_ms(),
            4,
            "selected provenance retains its exact timestamp",
        )?;
        ok(
            retained.provenance().iter().any(|source| {
                source.source() == b"scope-a"
                    && source.observation().observed_at_ms() == at_cutoff.observed_at_ms
                    && source.observation().confidence_permille() == at_cutoff.confidence_permille
            }),
            "cutoff absence remains precise unselected provenance",
        )?;
        let near_miss = if reason_code == Why::FieldAbsent {
            ObservationInput {
                confidence_permille: first_confidence - 1,
                ..at_cutoff
            }
        } else {
            ObservationInput {
                reason_code: Why::RuleVersionMismatch,
                ..at_cutoff
            }
        };
        for exact in [at_cutoff, later] {
            exact_replay_preserves_snapshot(&mut log, exact, retained)?;
        }
        fact_err(
            log.record_observation(near_miss),
            FactError::RevokedObservation,
            "confidence-only or reason-only cutoff near miss is rejected",
        )?;
        eq(
            log.entries(),
            &[retained][..],
            "cutoff matches and near misses leave the reselected snapshot untouched",
        )?;

        let recovery = ObservationInput {
            period: 7,
            context: at_cutoff.context,
            ..known_zero_at(5)?
        };
        eq(
            log.record_observation(recovery)?,
            replaced(retained.observation_key()),
            "strictly newer verified zero is admitted after revocation",
        )?;
        let recovered = *first_entry(&log)?;
        let (selected_at, basis, action) = match reason_code {
            Why::RuleVersionMismatch => (4, ABSENT, Next::ReviewRule),
            Why::FieldAbsent => (5, ZERO, Next::Assess),
            _ => return Err(TestError::Check("unexpected recovery fixture")),
        };
        eq(
            recovered.envelope().observed_at_ms(),
            selected_at,
            "selected evidence time",
        )?;
        eq(
            recovered.envelope().amount_basis(),
            basis,
            "review blocks assessment",
        )?;
        eq(
            recovered.envelope().next_action(),
            action,
            "only ordinary absence recovers",
        )?;
        eq(
            recovered.provenance().len(),
            3,
            "both absences and the zero are retained",
        )?;
        ok(
            recovered.provenance().iter().any(|source| {
                source.source() == recovery.evidence_source
                    && source.observation().observed_at_ms() == 5
                    && source.observation().amount_basis() == ZERO
            }),
            "verified zero remains available even when review is required",
        )?;
        eq(
            recovered
                .selected_provenance()
                .observation()
                .observed_at_ms(),
            selected_at,
            "selected provenance agrees with the assessment decision",
        )?;
        for exact in [at_cutoff, later, recovery] {
            exact_replay_preserves_snapshot(&mut log, exact, recovered)?;
        }
        fact_err(
            log.record_observation(near_miss),
            FactError::RevokedObservation,
            "confidence-only or reason-only cutoff near miss remains rejected after recovery",
        )?;
        eq(
            log.entries(),
            &[recovered][..],
            "cutoff near miss leaves the recovered snapshot untouched",
        )?;
        for rejected in [
            gross_a,
            ObservationInput {
                amount_basis: AmountBasis::KnownZero,
                ..gross_a
            },
            ObservationInput {
                evidence_reference: evidence_reference(b"changed"),
                ..at_cutoff
            },
        ] {
            fact_err(
                log.record_observation(rejected),
                FactError::RevokedObservation,
                "only exact absence replays pass",
            )?;
        }
        eq(
            log.entries(),
            &[recovered][..],
            "no rejected observation changes the recovered evidence",
        )?;
    }
    let unknown_scope = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let reference_a = evidence_reference(b"scope-a");
    let reference_b = evidence_reference(b"scope-b");

    for (first_absence, second_absence) in [(&absence_a, &absence_b), (&absence_b, &absence_a)] {
        let mut log = FindingLog::new();
        eq(
            log.record_observation(gross_a)?,
            DedupOutcome::Added,
            "first gross assessment is recorded",
        )?;
        fact_err(
            log.record_observation(gross_b),
            FactError::ConflictingObservation {
                existing_code: BASIS_GROSS,
                incoming_code: BASIS_GROSS,
                existing_amount: 100,
                incoming_amount: 200,
            },
            "conflicting gross revokes the current assessment",
        )?;
        ok(log.is_empty(), "gross conflict revokes published money")?;

        eq(
            log.record_observation(*first_absence)?,
            DedupOutcome::Added,
            "first equal-time absence restores a non-assessment",
        )?;
        let key = first_entry(&log)?.observation_key();
        eq(
            log.record_observation(*second_absence)?,
            replaced(key),
            "distinct equal-time absence merges with the retained absence",
        )?;

        let retained = *first_entry(&log)?;
        eq(log.len(), 1, "merged absences retain one aggregate")?;
        eq(
            retained.observation_key(),
            key,
            "absence identity is retained",
        )?;
        eq(
            retained.evidence_source(),
            b"scope-a",
            "stable source selection is independent of absence order",
        )?;
        eq(
            retained.selected_provenance().evidence_reference(),
            reference_a,
            "selected source retains its exact reference",
        )?;
        eq(
            retained.selected_context(),
            scope_a,
            "selected source retains its original scope",
        )?;
        eq(
            retained.envelope().context(),
            unknown_scope,
            "aggregate scope combines both conflicting source scopes",
        )?;
        eq(
            retained.envelope().coverage_class(),
            Cov::NoCoverage,
            "aggregate retains absence coverage",
        )?;
        eq(
            retained.envelope().reason_code(),
            Why::FieldAbsent,
            "aggregate retains the absence reason",
        )?;
        eq(
            retained.envelope().amount_basis(),
            ABSENT,
            "aggregate does not turn absence into an amount",
        )?;
        eq(
            retained.envelope().next_action(),
            Next::ResolveScope,
            "aggregate requires scope resolution",
        )?;
        eq(
            retained.provenance().len(),
            2,
            "aggregate retains both source references",
        )?;
        ok(
            retained.provenance().iter().any(|source| {
                source.source() == b"scope-a"
                    && source.evidence_reference() == reference_a
                    && source.context() == &scope_a
            }),
            "scope-a provenance retains its exact reference and scope",
        )?;
        ok(
            retained.provenance().iter().any(|source| {
                source.source() == b"scope-b"
                    && source.evidence_reference() == reference_b
                    && source.context() == &scope_b
            }),
            "scope-b provenance retains its exact reference and scope",
        )?;

        for absence in [&absence_a, &absence_b] {
            eq(
                log.record_observation(*absence)?,
                duplicate(key),
                "exact absence replay is a duplicate",
            )?;
            eq(
                log.entries(),
                &[retained][..],
                "absence replay preserves the merged snapshot",
            )?;
        }
        for gross in [gross_a, gross_b] {
            fact_err(
                log.record_observation(gross),
                FactError::RevokedObservation,
                "same-cutoff gross replay cannot revive money",
            )?;
            eq(
                log.entries(),
                &[retained][..],
                "gross replay preserves the merged absence snapshot",
            )?;
            eq(
                first_entry(&log)?.envelope().amount_basis(),
                ABSENT,
                "gross replay never restores an amount",
            )?;
        }
    }
    Ok(())
}

#[test]
fn retained_cutoff_absence_survives_conflicting_scope_loss_in_both_orders() -> TestResult {
    let scoped_observation = |source: &'static [u8],
                              scope: &'static [u8],
                              observed_at_ms,
                              coverage_class,
                              reason_code,
                              confidence_permille,
                              amount_basis| {
        Ok::<ObservationInput<'static>, FactError>(ObservationInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: source,
            evidence_reference: evidence_reference(source),
            period: 7,
            context: EvidenceContext::known(Eligibility::Eligible, scope)?,
            coverage_class,
            reason_code,
            observed_at_ms,
            confidence_permille,
            amount_basis,
        })
    };
    let scope_a = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let initial = ObservationInput {
        period: 7,
        ..known_zero_at(1)?
    };
    let adjacent = ObservationInput {
        period: 8,
        ..known_zero_at(1)?
    };
    let malformed_absence = ObservationInput {
        period: 7,
        ..revocation_observation(2, Cov::Fresh, Why::None, ABSENT)?
    };
    let cutoff_absence = scoped_observation(
        b"scope-a",
        b"aws/account-a",
        2,
        Cov::NoCoverage,
        Why::FieldAbsent,
        0,
        ABSENT,
    )?;
    let gross = scoped_observation(
        b"scope-a",
        b"aws/account-a",
        5,
        Cov::Fresh,
        Why::None,
        900,
        GROSS,
    )?;
    let partial_incremental = scoped_observation(
        b"scope-b",
        b"aws/account-b",
        6,
        Cov::Partial,
        Why::PartialCoverage,
        900,
        AmountBasis::Incremental { usd_micros: 200 },
    )?;
    let unreadable_uncertain = scoped_observation(
        b"scope-b",
        b"aws/account-b",
        5,
        Cov::Unreadable,
        Why::SourceUnreadable,
        850,
        AmountBasis::Uncertain { usd_micros: 200 },
    )?;
    let unknown_scope = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let expected_stable_id = stable_digest(RULE, VERSION, SUBJECT, b"scope-a")?;
    let basis_parts = |basis| match basis {
        AmountBasis::Gross { usd_micros } => Some((BASIS_GROSS, usd_micros)),
        AmountBasis::Incremental { usd_micros } => Some((BASIS_INCREMENTAL, usd_micros)),
        AmountBasis::Uncertain { usd_micros } => Some((BASIS_UNCERTAIN, usd_micros)),
        AmountBasis::Absent | AmountBasis::KnownZero => None,
    };

    for [left, right] in [[gross, partial_incremental], [gross, unreadable_uncertain]] {
        for [accepted, rejected] in [[left, right], [right, left]] {
            let mut log = FindingLog::new();
            eq(
                log.record_observation(initial)?,
                DedupOutcome::Added,
                "initial assessment is published",
            )?;
            let key = first_entry(&log)?.observation_key();
            eq(
                log.record_observation(adjacent)?,
                DedupOutcome::Added,
                "adjacent period remains independent",
            )?;
            let adjacent_snapshot = *log
                .entries()
                .iter()
                .find(|entry| entry.period() == 8)
                .ok_or(TestError::Check("adjacent finding was not retained"))?;
            fact_err(
                log.record_observation(malformed_absence),
                FactError::EnvelopeInconsistent {
                    coverage_class: Cov::Fresh,
                    reason_code: Why::None,
                    basis_code: BASIS_ABSENT,
                },
                "malformed absence revokes the initial assessment",
            )?;
            eq(
                log.entries(),
                std::slice::from_ref(&adjacent_snapshot),
                "malformed absence removes only the target publication",
            )?;
            eq(
                log.record_observation(cutoff_absence)?,
                DedupOutcome::Added,
                "valid absence remains at the revocation cutoff",
            )?;
            eq(
                log.record_observation(accepted)?,
                replaced(key),
                "first scoped amount evidence is retained",
            )?;
            let (existing_code, existing_amount) = basis_parts(accepted.amount_basis)
                .ok_or(TestError::Check("accepted conflict fixture has no amount"))?;
            let (incoming_code, incoming_amount) = basis_parts(rejected.amount_basis)
                .ok_or(TestError::Check("rejected conflict fixture has no amount"))?;
            let conflict_error = FactError::ConflictingObservation {
                existing_code,
                incoming_code,
                existing_amount,
                incoming_amount,
            };
            fact_err(
                log.record_observation(rejected),
                conflict_error,
                "incompatible scoped amount is rejected with both exact amounts",
            )?;

            let retained = *log
                .entries()
                .iter()
                .find(|entry| entry.observation_key() == key)
                .ok_or(TestError::Check("target finding was lost after conflict"))?;
            eq(log.len(), 2, "target and adjacent findings remain")?;
            eq(
                log.entries().iter().find(|entry| entry.period() == 8),
                Some(&adjacent_snapshot),
                "scope conflict preserves the adjacent finding",
            )?;
            eq(
                retained.observation_key(),
                key,
                "conflict preserves identity",
            )?;
            eq(retained.period(), 7, "conflict preserves period")?;
            eq(
                retained.stable_id().as_bytes(),
                &expected_stable_id,
                "selected absence keeps its source identity",
            )?;
            eq(
                retained.evidence_source(),
                b"scope-a",
                "selected evidence remains the cutoff absence source",
            )?;
            eq(
                retained.selected_context(),
                scope_a,
                "selected provenance retains the original cutoff scope",
            )?;
            eq(
                retained.envelope().context(),
                unknown_scope,
                "conflicting scopes remain unresolved",
            )?;
            eq(
                (
                    retained.envelope().coverage_class(),
                    retained.envelope().reason_code(),
                    retained.envelope().observed_at_ms(),
                    retained.envelope().confidence_permille(),
                    retained.envelope().amount_basis(),
                    retained.envelope().next_action(),
                ),
                (
                    Cov::NoCoverage,
                    Why::FieldAbsent,
                    2,
                    0,
                    ABSENT,
                    Next::ResolveScope,
                ),
                "full selected evidence remains the cutoff absence, not an estimate",
            )?;
            eq(
                retained.provenance().len(),
                2,
                "history contains the cutoff absence and only admitted amount evidence",
            )?;
            exact_provenance_is_retained(
                &retained,
                cutoff_absence,
                "cutoff absence remains exact history",
            )?;
            exact_provenance_is_retained(
                &retained,
                accepted,
                "admitted amount remains exact unselected history",
            )?;
            ok(
                !retained.provenance().iter().any(|source| {
                    source.evidence_reference() == rejected.evidence_reference
                        && source.observation().observed_at_ms() == rejected.observed_at_ms
                }),
                "conflicting estimate is not admitted to history",
            )?;

            for exact in [cutoff_absence, accepted] {
                eq(
                    log.record_observation(exact)?,
                    duplicate(key),
                    "exact retained evidence replay deduplicates",
                )?;
                eq(log.len(), 2, "exact replay preserves both findings")?;
                eq(
                    log.entries().iter().find(|entry| entry.period() == 8),
                    Some(&adjacent_snapshot),
                    "exact replay preserves the adjacent finding",
                )?;
                eq(
                    log.entries()
                        .iter()
                        .find(|entry| entry.observation_key() == key),
                    Some(&retained),
                    "exact replay preserves the complete target snapshot",
                )?;
            }
            fact_err(
                log.record_observation(rejected),
                conflict_error,
                "conflicting replay remains rejected with both exact amounts",
            )?;
            eq(log.len(), 2, "conflicting replay preserves both findings")?;
            eq(
                log.entries().iter().find(|entry| entry.period() == 8),
                Some(&adjacent_snapshot),
                "conflicting replay preserves the adjacent finding",
            )?;
            eq(
                log.entries()
                    .iter()
                    .find(|entry| entry.observation_key() == key),
                Some(&retained),
                "conflicting replay preserves selected evidence and full history",
            )?;
            fact_err(
                log.record_observation(initial),
                FactError::RevokedObservation,
                "pre-cutoff assessment replay cannot displace the retained absence",
            )?;
            eq(log.len(), 2, "stale replay preserves both findings")?;
            eq(
                log.entries().iter().find(|entry| entry.period() == 8),
                Some(&adjacent_snapshot),
                "stale replay preserves the adjacent finding",
            )?;
            eq(
                log.entries()
                    .iter()
                    .find(|entry| entry.observation_key() == key),
                Some(&retained),
                "stale replay preserves selected evidence and full history",
            )?;
        }
    }
    Ok(())
}

#[test]
fn multi_source_scope_conflict_and_replays_preserve_recovery() -> TestResult {
    let observation =
        |evidence_source: &'static [u8], scope: &'static [u8], observed_at_ms, amount_basis| {
            let base = known_zero_at(observed_at_ms)?;
            Ok::<ObservationInput<'static>, FactError>(ObservationInput {
                evidence_source,
                evidence_reference: evidence_reference(evidence_source),
                context: EvidenceContext::known(Eligibility::Eligible, scope)?,
                amount_basis,
                ..base
            })
        };
    let first = observation(SOURCE, b"aws/account-1", 1, GROSS)?;
    let second = observation(b"cur", b"aws/account-2", 2, GROSS)?;
    let conflict = observation(
        b"conflicting-source",
        b"aws/account-1",
        3,
        AmountBasis::Gross { usd_micros: 200 },
    )?;
    let mut log = FindingLog::new();
    eq(
        log.record_observation(first)?,
        DedupOutcome::Added,
        "first scoped source is recorded",
    )?;
    eq(
        log.record_observation(second)?,
        replaced(first_entry(&log)?.observation_key()),
        "second source aggregates under the same finding identity",
    )?;
    let aggregate = *first_entry(&log)?;
    eq(
        aggregate.provenance().len(),
        2,
        "both source records are retained",
    )?;
    eq(
        aggregate.envelope().context(),
        EvidenceContext::unknown_scope(Eligibility::Eligible),
        "different known scopes aggregate conservatively",
    )?;
    let account_one = EvidenceContext::known(Eligibility::Eligible, b"aws/account-1")?;
    let account_two = EvidenceContext::known(Eligibility::Eligible, b"aws/account-2")?;
    ok(
        aggregate
            .provenance()
            .iter()
            .any(|source| source.context() == &account_one),
        "first source retains its known scope",
    )?;
    ok(
        aggregate
            .provenance()
            .iter()
            .any(|source| source.context() == &account_two),
        "second source retains its distinct known scope",
    )?;

    fact_err(
        log.record_observation(conflict),
        FactError::ConflictingObservation {
            existing_code: BASIS_GROSS,
            incoming_code: BASIS_GROSS,
            existing_amount: 100,
            incoming_amount: 200,
        },
        "conflicting amount revokes the aggregated assessment",
    )?;
    ok(log.is_empty(), "conflict removes the prior assessment")?;

    let recovery = observation(SOURCE, b"aws/account-1", 4, GROSS)?;
    eq(
        log.record_observation(recovery)?,
        DedupOutcome::Added,
        "newer raw evidence recovers the identity",
    )?;
    let recovered = *first_entry(&log)?;
    fact_err(
        log.record(&aggregate),
        FactError::AggregateObservation,
        "aggregate replay cannot replace recovered raw evidence",
    )?;
    fact_err(
        log.record_observation(second),
        FactError::RevokedObservation,
        "older source replay cannot replace recovery",
    )?;
    fact_err(
        log.record_observation(conflict),
        FactError::RevokedObservation,
        "conflicting replay cannot revoke recovery",
    )?;
    eq(
        first_entry(&log)?,
        &recovered,
        "all aggregate and raw replays leave recovery unchanged",
    )?;

    let conflicting_recovery = observation(
        SOURCE,
        b"aws/account-1",
        5,
        AmountBasis::Gross { usd_micros: 999 },
    )?;
    fact_err(
        log.record_observation(conflicting_recovery),
        FactError::ConflictingObservation {
            existing_code: BASIS_GROSS,
            incoming_code: BASIS_GROSS,
            existing_amount: 100,
            incoming_amount: 999,
        },
        "recovery rejects a different gross amount at a newer timestamp",
    )?;
    eq(
        log.entries(),
        &[recovered][..],
        "conflicting gross cannot alter the recovered snapshot",
    )
}

fn retractable_finding(
    observed_at_ms: u64,
    amount_basis: AmountBasis,
) -> Result<Finding, FactError> {
    let envelope = Envelope::new(
        context()?,
        Cov::Fresh,
        Why::None,
        observed_at_ms,
        900,
        amount_basis,
    )?;
    Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        SOURCE,
        evidence_reference(SOURCE),
        1,
        envelope,
    )
}

#[test]
fn explicit_subject_retraction_is_monotonic_and_isolated() -> TestResult {
    let mut log = FindingLog::new();
    let unrelated = Finding::new(
        RULE,
        VERSION,
        b"svc/unrelated",
        SOURCE,
        evidence_reference(SOURCE),
        1,
        Envelope::new(context()?, Cov::Fresh, Why::None, 1, 900, GROSS)?,
    )?;
    added(&mut log, &unrelated, "unrelated subject is retained")?;

    let valid = retractable_finding(1, GROSS)?;
    let key = valid.observation_key();
    eq(
        log.retract_subject(&valid)?,
        DedupOutcome::Added,
        "initial explicit observation is selected",
    )?;
    let adverse = retractable_finding(2, UNCERTAIN)?;
    eq(
        log.retract_subject(&adverse)?,
        replaced(key),
        "newer adverse observation retracts the prior success",
    )?;
    let selected = *log
        .entries()
        .iter()
        .find(|entry| entry.observation_key() == key)
        .ok_or(TestError::Check("retracted subject remains selected"))?;
    eq(
        selected.envelope().amount_basis(),
        UNCERTAIN,
        "selected state is the adverse observation",
    )?;
    eq(
        selected.envelope().observed_at_ms(),
        2,
        "selected state retains the adverse timestamp",
    )?;
    eq(
        selected.provenance().len(),
        2,
        "replacement retains prior and incoming provenance",
    )?;
    ok(
        selected
            .provenance()
            .iter()
            .any(|source| source == valid.selected_provenance()),
        "adverse replacement retains the prior valid observation",
    )?;

    fact_err(
        log.retract_subject(&valid),
        FactError::RevokedObservation,
        "older success cannot replay over the adverse result",
    )?;
    let equal_time = retractable_finding(2, GROSS)?;
    fact_err(
        log.retract_subject(&equal_time),
        FactError::RevokedObservation,
        "equal-time distinct evidence cannot replace the cutoff",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.observation_key() == key),
        Some(&selected),
        "rejected replays preserve the selected adverse state",
    )?;

    let recovery = retractable_finding(3, GROSS)?;
    eq(
        log.retract_subject(&recovery)?,
        replaced(key),
        "strictly newer valid evidence recovers the subject",
    )?;
    let recovered = *log
        .entries()
        .iter()
        .find(|entry| entry.observation_key() == key)
        .ok_or(TestError::Check("recovered subject remains selected"))?;
    eq(
        recovered.envelope().amount_basis(),
        GROSS,
        "recovery selects the exact new gross basis",
    )?;
    eq(
        recovered.envelope().observed_at_ms(),
        3,
        "recovery advances the selected timestamp",
    )?;
    eq(
        recovered.provenance().len(),
        3,
        "recovery retains the complete explicit observation history",
    )?;
    ok(
        recovered
            .provenance()
            .iter()
            .any(|source| source == valid.selected_provenance())
            && recovered
                .provenance()
                .iter()
                .any(|source| source == adverse.selected_provenance()),
        "recovery retains both valid and adverse prior observations",
    )?;
    fact_err(
        log.retract_subject(&valid),
        FactError::RevokedObservation,
        "retained historical success remains rejected as a stale replay",
    )?;
    eq(
        log.retract_subject(&recovery)?,
        duplicate(key),
        "exact provenance replay deduplicates",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.observation_key() == key),
        Some(&recovered),
        "exact replay preserves the recovered state",
    )?;
    eq(
        log.entries()
            .iter()
            .find(|entry| entry.subject_key() == b"svc/unrelated"),
        Some(&unrelated),
        "subject retraction never removes unrelated history",
    )?;
    eq(log.len(), 2, "only the targeted subject was replaced")
}

#[test]
fn explicit_subject_retraction_recovers_a_canonical_tombstone() -> TestResult {
    let mut log = FindingLog::new();
    let valid = retractable_finding(1, GROSS)?;
    added(&mut log, &valid, "canonical gross is initially published")?;
    let adverse = Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        SOURCE,
        evidence_reference(SOURCE),
        1,
        Envelope::new(
            EvidenceContext::known(Eligibility::Unknown, b"aws/account-1")?,
            Cov::Fresh,
            Why::None,
            2,
            0,
            UNCERTAIN,
        )?,
    )?;
    fact_err(
        log.record(&adverse),
        FactError::ConflictingObservation {
            existing_code: BASIS_GROSS,
            incoming_code: BASIS_UNCERTAIN,
            existing_amount: 100,
            incoming_amount: 0,
        },
        "valid adverse evidence revokes the canonical assessment",
    )?;
    ok(
        log.is_empty(),
        "canonical adverse conflict leaves a tombstone",
    )?;
    fact_err(
        log.record(&valid),
        FactError::RevokedObservation,
        "canonical tombstone rejects the older success",
    )?;

    let recovery = retractable_finding(3, GROSS)?;
    eq(
        log.retract_subject(&recovery)?,
        DedupOutcome::Added,
        "strictly newer valid evidence recovers the tombstone",
    )?;
    let recovered = *first_entry(&log)?;
    eq(
        recovered.envelope().amount_basis(),
        GROSS,
        "tombstone recovery selects the new gross evidence",
    )?;
    eq(
        recovered.envelope().observed_at_ms(),
        3,
        "tombstone recovery retains the newer timestamp",
    )?;
    fact_err(
        log.retract_subject(&valid),
        FactError::RevokedObservation,
        "recovery advances monotonic replay protection",
    )?;
    eq(
        first_entry(&log)?,
        &recovered,
        "stale replay leaves recovered state unchanged",
    )
}
