use super::*;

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
    let first = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: sources[0],
        evidence_reference: evidence_reference(sources[0]),
        period: 7,
        envelope,
    })?;
    let mut log = FindingLog::new();
    added(&mut log, &first, "first provenance source added")?;
    for source in sources.iter().copied().skip(1).take(7) {
        let next = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: source,
            evidence_reference: evidence_reference(source),
            period: 7,
            envelope,
        })?;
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
    let ninth = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: sources[8],
        evidence_reference: evidence_reference(sources[8]),
        period: 7,
        envelope,
    })?;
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
    fact_err(
        log.record(&prior),
        FactError::RevokedObservation,
        "incompatible scopes prevent same-time restoration",
    )?;
    let recovered = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period: 7,
        envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: context()?,
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            observed_at_ms: OBSERVED + 1,
            confidence_permille: 900,
            amount_basis: ZERO,
        })?,
    })?;
    eq(
        log.record(&recovered)?,
        DedupOutcome::Added,
        "strictly newer verified evidence recovers in the same ledger",
    )?;
    eq(
        first_entry(&log)?.envelope().observed_at_ms(),
        OBSERVED + 1,
        "recovery retains its newer timestamp",
    )?;
    eq(
        first_entry(&log)?.envelope().next_action(),
        Next::Assess,
        "newer verified evidence restores assessment",
    )?;
    fact_err(
        log.record(&prior),
        FactError::RevokedObservation,
        "same-time evidence remains revoked after recovery",
    )?;
    eq(
        first_entry(&log)?.envelope().observed_at_ms(),
        OBSERVED + 1,
        "stale replay leaves recovered evidence unchanged",
    )?;
    let mut next_log = FindingLog::new();
    added(&mut next_log, &prior, "known zero before unknown gross")?;
    let unknown = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let incoming = finding(
        7,
        env_with_context(unknown, Cov::Fresh, Why::None, 900, GROSS)?,
    )?;
    fact_err(
        next_log.record(&incoming),
        conflict(BASIS_KNOWN_ZERO, BASIS_GROSS, 0, 100),
        "unknown gross cannot silently replace zero",
    )?;
    ok(
        next_log.is_empty(),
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
        let converted_index = u64::try_from(index)?;
        let subject = converted_index.to_be_bytes();
        let observation = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: &subject,
            evidence_source: SOURCE,
            evidence_reference: evidence_reference(SOURCE),
            period: converted_index,
            envelope: fresh_gross(500)?,
        })?;
        added(&mut log, &observation, "distinct keys fill log")?;
    }
    eq(log.len(), MAX_LOG_ENTRIES, "log at capacity")?;

    let subject = 500u64.to_be_bytes();
    let existing = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: &subject,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period: 500,
        envelope: fresh_gross(500)?,
    })?;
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

    let next_subject = 999_999u64.to_be_bytes();
    let fresh_key = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: &next_subject,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period: 999_999,
        envelope: fresh_gross(500)?,
    })?;
    fact_err(
        log.record(&fresh_key),
        FactError::LogFull {
            capacity: MAX_LOG_ENTRIES,
        },
        "new key at capacity rejected",
    )
}

fn recovery_observation(
    period: u64,
    observed_at_ms: u64,
    coverage_class: Cov,
    reason_code: Why,
    confidence_permille: u16,
    amount_basis: AmountBasis,
) -> Result<ObservationInput<'static>, FactError> {
    Ok(ObservationInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: SOURCE,
        evidence_reference: evidence_reference(SOURCE),
        period,
        context: context()?,
        coverage_class,
        reason_code,
        observed_at_ms,
        confidence_permille,
        amount_basis,
    })
}

fn entry_for_period(log: &FindingLog, period: u64) -> Result<&Finding, TestError> {
    log.entries()
        .iter()
        .find(|entry| entry.period() == period)
        .ok_or(TestError::Check("finding for period is retained"))
}

fn public_snapshot(log: &FindingLog) -> Result<[Finding; 2], TestError> {
    if log.len() != 2 {
        return Err(TestError::Check("complete public snapshot is retained"));
    }
    Ok([*entry_for_period(log, 7)?, *entry_for_period(log, 8)?])
}

fn retains_observation(finding: &Finding, input: ObservationInput<'_>) -> bool {
    finding.provenance().iter().any(|source| {
        let observation = source.observation();
        source.source() == input.evidence_source
            && source.evidence_reference() == input.evidence_reference
            && source.context() == &input.context
            && observation.observed_at_ms() == input.observed_at_ms
            && observation.coverage_class() == input.coverage_class
            && observation.reason_code() == input.reason_code
            && observation.confidence_permille() == input.confidence_permille
            && observation.amount_basis() == input.amount_basis
    })
}

fn assert_fresh_recovery(
    recovered: &Finding,
    key: ObservationKey,
    stale: ObservationInput<'_>,
    fresh: ObservationInput<'_>,
) -> TestResult {
    eq(
        recovered.observation_key(),
        key,
        "recovery preserves identity",
    )?;
    eq(recovered.envelope().observed_at_ms(), 4, "fresh wins")?;
    eq(
        recovered.envelope().coverage_class(),
        Cov::Fresh,
        "fresh coverage wins",
    )?;
    eq(
        recovered.envelope().reason_code(),
        Why::None,
        "fresh reason wins",
    )?;
    eq(
        recovered.envelope().confidence_permille(),
        900,
        "fresh confidence retained",
    )?;
    eq(
        recovered.envelope().amount_basis(),
        GROSS,
        "gross amount retained",
    )?;
    eq(
        recovered.envelope().next_action(),
        Next::Assess,
        "fresh result is assessable",
    )?;
    eq(
        recovered.provenance().len(),
        2,
        "both recovery observations retained",
    )?;
    ok(
        retains_observation(recovered, stale),
        "stale provenance is exact",
    )?;
    ok(
        retains_observation(recovered, fresh),
        "fresh provenance is exact",
    )?;
    eq(
        recovered
            .selected_provenance()
            .observation()
            .observed_at_ms(),
        4,
        "selected provenance identifies fresh recovery",
    )
}

fn replay_recovery_snapshot(
    log: &mut FindingLog,
    snapshot: [Finding; 2],
    target_key: ObservationKey,
    stale: ObservationInput<'static>,
    fresh: ObservationInput<'static>,
    adjacent_adverse: ObservationInput<'static>,
    adjacent_key: ObservationKey,
) -> TestResult {
    for (observation, replay_key) in [
        (stale, target_key),
        (fresh, target_key),
        (adjacent_adverse, adjacent_key),
    ] {
        eq(
            log.record_observation(observation)?,
            duplicate(replay_key),
            "exact replay is a duplicate",
        )?;
        eq(
            public_snapshot(log)?,
            snapshot,
            "exact replay preserves the complete public snapshot",
        )?;
    }
    Ok(())
}

fn recovery_snapshot_without_cutoff_absence(
    initial: ObservationInput<'static>,
    malformed_absence: ObservationInput<'static>,
    adjacent_adverse: ObservationInput<'static>,
    ordering: [ObservationInput<'static>; 2],
    stale: ObservationInput<'static>,
    fresh: ObservationInput<'static>,
) -> Result<[Finding; 2], TestError> {
    let mut log = FindingLog::new();
    eq(
        log.record_observation(initial)?,
        DedupOutcome::Added,
        "initial assessment is recorded",
    )?;
    let key = entry_for_period(&log, 7)?.observation_key();
    eq(
        log.record_observation(adjacent_adverse)?,
        DedupOutcome::Added,
        "adjacent adverse period is retained",
    )?;
    let adjacent = *entry_for_period(&log, 8)?;
    fact_err(
        log.record_observation(malformed_absence),
        FactError::EnvelopeInconsistent {
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            basis_code: BASIS_ABSENT,
        },
        "malformed absence revokes the assessment",
    )?;
    eq(
        log.entries(),
        &[adjacent][..],
        "revocation removes only the target period",
    )?;
    for (index, observation) in ordering.into_iter().enumerate() {
        eq(
            log.record_observation(observation)?,
            if index == 0 {
                DedupOutcome::Added
            } else {
                replaced(key)
            },
            "post-revocation evidence is retained",
        )?;
        eq(
            entry_for_period(&log, 8)?,
            &adjacent,
            "newer adjacent adverse snapshot is unchanged",
        )?;
    }

    let recovered = *entry_for_period(&log, 7)?;
    eq(log.len(), 2, "target recovery and adjacent finding remain")?;
    assert_fresh_recovery(&recovered, key, stale, fresh)?;
    let snapshot = public_snapshot(&log)?;
    eq(
        snapshot,
        [recovered, adjacent],
        "whole public snapshot is retained",
    )?;
    replay_recovery_snapshot(
        &mut log,
        snapshot,
        key,
        stale,
        fresh,
        adjacent_adverse,
        adjacent.observation_key(),
    )?;
    Ok(snapshot)
}

#[test]
fn fresh_recovery_wins_stale_arrival_in_both_orders_without_cutoff_absence() -> TestResult {
    let initial = recovery_observation(7, 1, Cov::Fresh, Why::None, 900, GROSS)?;
    let malformed_absence = recovery_observation(7, 2, Cov::Fresh, Why::None, 0, ABSENT)?;
    let stale = recovery_observation(7, 3, Cov::Stale, Why::StaleWindow, 900, GROSS)?;
    let fresh = recovery_observation(7, 4, Cov::Fresh, Why::None, 900, GROSS)?;
    let adjacent_adverse =
        recovery_observation(8, 5, Cov::NoCoverage, Why::FieldAbsent, 0, ABSENT)?;
    let mut expected_snapshot = None;

    for ordering in [[stale, fresh], [fresh, stale]] {
        let snapshot = recovery_snapshot_without_cutoff_absence(
            initial,
            malformed_absence,
            adjacent_adverse,
            ordering,
            stale,
            fresh,
        )?;
        if let Some(expected) = expected_snapshot {
            eq(
                snapshot,
                expected,
                "both arrival orders produce identical complete snapshots",
            )?;
        } else {
            expected_snapshot = Some(snapshot);
        }
    }
    Ok(())
}
