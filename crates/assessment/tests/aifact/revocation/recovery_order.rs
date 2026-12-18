use super::*;

fn fresh_amount_at(
    observed_at_ms: u64,
    amount_basis: AmountBasis,
) -> Result<ObservationInput<'static>, FactError> {
    Ok(ObservationInput {
        confidence_permille: 900,
        ..revocation_observation(observed_at_ms, Cov::Fresh, Why::None, amount_basis)?
    })
}

#[test]
fn newest_fresh_assessment_wins_all_recovery_arrival_orders() -> TestResult {
    let orderings = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];

    for amount_basis in [ZERO, GROSS] {
        for retain_cutoff_absence in [false, true] {
            for ordering in orderings.iter().copied() {
                let initial = fresh_amount_at(1, amount_basis)?;
                let malformed_absence = revocation_observation(2, Cov::Fresh, Why::None, ABSENT)?;
                let cutoff_absence = absent_at(2)?;
                let observations = [
                    fresh_amount_at(3, amount_basis)?,
                    absent_at(4)?,
                    fresh_amount_at(5, amount_basis)?,
                ];
                let mut log = FindingLog::new();
                eq(
                    log.record_observation(initial)?,
                    DedupOutcome::Added,
                    "initial assessment is recorded",
                )?;
                let key = first_entry(&log)?.observation_key();
                fact_err(
                    log.record_observation(malformed_absence),
                    FactError::EnvelopeInconsistent {
                        coverage_class: Cov::Fresh,
                        reason_code: Why::None,
                        basis_code: BASIS_ABSENT,
                    },
                    "malformed absence revokes the initial assessment",
                )?;
                ok(log.is_empty(), "malformed absence removes publication")?;

                if retain_cutoff_absence {
                    eq(
                        log.record_observation(cutoff_absence)?,
                        DedupOutcome::Added,
                        "valid cutoff absence is retained",
                    )?;
                }

                for index in ordering {
                    match log.record_observation(observations[index])? {
                        DedupOutcome::Added => eq(
                            first_entry(&log)?.observation_key(),
                            key,
                            "recovery preserves identity",
                        )?,
                        DedupOutcome::Replaced { observation_key } => eq(
                            observation_key,
                            key,
                            "recovery replacement preserves identity",
                        )?,
                        DedupOutcome::Duplicate { .. } => {
                            return Err(TestError::Check("distinct evidence is not a replay"));
                        }
                    }
                }

                let recovered = *first_entry(&log)?;
                eq(log.len(), 1, "one finding remains published")?;
                eq(
                    recovered.observation_key(),
                    key,
                    "recovery preserves the original observation key",
                )?;
                eq(
                    recovered.envelope().observed_at_ms(),
                    5,
                    "latest fresh assessment remains selected",
                )?;
                eq(
                    recovered.envelope().amount_basis(),
                    amount_basis,
                    "selected assessment retains its exact amount basis",
                )?;
                eq(
                    recovered.envelope().next_action(),
                    Next::Assess,
                    "latest fresh assessment remains assessable",
                )?;
                eq(
                    recovered
                        .selected_provenance()
                        .observation()
                        .observed_at_ms(),
                    5,
                    "selected provenance identifies the latest assessment",
                )?;
                eq(
                    recovered.provenance().len(),
                    if retain_cutoff_absence { 4 } else { 3 },
                    "all distinct recovery evidence remains in provenance",
                )?;
                exact_provenance_is_retained(
                    &recovered,
                    observations[0],
                    "earlier fresh assessment provenance",
                )?;
                exact_provenance_is_retained(
                    &recovered,
                    observations[1],
                    "later absence provenance",
                )?;
                exact_provenance_is_retained(
                    &recovered,
                    observations[2],
                    "latest fresh assessment provenance",
                )?;
                if retain_cutoff_absence {
                    exact_provenance_is_retained(
                        &recovered,
                        cutoff_absence,
                        "cutoff absence provenance",
                    )?;
                }
                exact_replay_preserves_snapshot(&mut log, observations[1], recovered)?;
            }
        }
    }
    Ok(())
}

#[test]
fn cross_scope_absence_survives_recovery_in_both_orders() -> TestResult {
    let scope_a = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let scoped_observation =
        |source: &'static [u8], scope: &'static [u8], observed_at_ms, amount_basis| {
            let absent = amount_basis == ABSENT;
            Ok::<ObservationInput<'static>, FactError>(ObservationInput {
                evidence_source: source,
                evidence_reference: evidence_reference(source),
                context: EvidenceContext::known(Eligibility::Eligible, scope)?,
                coverage_class: if absent { Cov::NoCoverage } else { Cov::Fresh },
                reason_code: if absent { Why::FieldAbsent } else { Why::None },
                observed_at_ms,
                confidence_permille: if absent { 0 } else { 900 },
                amount_basis,
                ..known_zero_at(observed_at_ms)?
            })
        };
    let cutoff_absence = scoped_observation(b"scope-a", b"aws/account-a", 2, ABSENT)?;
    let recovered_zero = scoped_observation(b"scope-a", b"aws/account-a", 5, ZERO)?;
    let later_absence = scoped_observation(b"scope-b", b"aws/account-b", 3, ABSENT)?;
    let newest_zero = scoped_observation(b"scope-a", b"aws/account-a", 6, ZERO)?;
    let malformed_absence = revocation_observation(2, Cov::Fresh, Why::None, ABSENT)?;
    let unknown_scope = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let mut expected_snapshot = None;

    for ordering in [
        [recovered_zero, later_absence],
        [later_absence, recovered_zero],
    ] {
        let mut log = FindingLog::new();
        eq(
            log.record_observation(known_zero_at(1)?)?,
            DedupOutcome::Added,
            "initial zero is recorded before revocation",
        )?;
        let key = first_entry(&log)?.observation_key();
        fact_err(
            log.record_observation(malformed_absence),
            FactError::EnvelopeInconsistent {
                coverage_class: Cov::Fresh,
                reason_code: Why::None,
                basis_code: BASIS_ABSENT,
            },
            "malformed absence revokes the initial assessment at time two",
        )?;
        ok(log.is_empty(), "revocation removes the initial assessment")?;
        eq(
            log.record_observation(cutoff_absence)?,
            DedupOutcome::Added,
            "scope-a absence is retained at the revocation cutoff",
        )?;
        for observation in ordering {
            eq(
                log.record_observation(observation)?,
                replaced(key),
                "recovery and differing-scope absence are both retained",
            )?;
        }
        eq(
            log.record_observation(newest_zero)?,
            replaced(key),
            "newer zero does not erase cross-scope absence",
        )?;

        let snapshot = *first_entry(&log)?;
        eq(
            snapshot.observation_key(),
            key,
            "recovery preserves identity",
        )?;
        eq(
            snapshot.envelope().observed_at_ms(),
            2,
            "earliest non-recovery absence remains selected",
        )?;
        eq(
            snapshot.envelope().coverage_class(),
            Cov::NoCoverage,
            "selected evidence retains absence coverage",
        )?;
        eq(
            snapshot.envelope().reason_code(),
            Why::FieldAbsent,
            "selected evidence retains the absence reason",
        )?;
        eq(
            snapshot.envelope().amount_basis(),
            ABSENT,
            "absence never becomes an estimate",
        )?;
        eq(
            snapshot.envelope().context(),
            unknown_scope,
            "conflicting source scopes remain unknown",
        )?;
        eq(
            snapshot.envelope().next_action(),
            Next::ResolveScope,
            "cross-scope absence requires scope resolution",
        )?;
        eq(
            snapshot.selected_provenance().source(),
            b"scope-a",
            "selected provenance identifies the earliest absence",
        )?;
        eq(
            snapshot.selected_provenance().context(),
            &scope_a,
            "selected provenance retains its original scope",
        )?;
        eq(
            snapshot.provenance().len(),
            4,
            "all cutoff, recovery, and cross-scope observations remain",
        )?;
        exact_provenance_is_retained(&snapshot, cutoff_absence, "cutoff absence provenance")?;
        exact_provenance_is_retained(&snapshot, recovered_zero, "first zero provenance")?;
        exact_provenance_is_retained(&snapshot, later_absence, "cross-scope absence provenance")?;
        exact_provenance_is_retained(&snapshot, newest_zero, "newer zero provenance")?;
        if let Some(expected) = expected_snapshot {
            eq(
                snapshot,
                expected,
                "both arrival orders produce the same full provenance snapshot",
            )?;
        } else {
            expected_snapshot = Some(snapshot);
        }
    }
    Ok(())
}

#[test]
fn equal_time_cross_scope_absence_survives_gross_recovery_in_both_orders() -> TestResult {
    let scope_a = EvidenceContext::known(Eligibility::Eligible, b"aws/account-a")?;
    let scoped_observation =
        |period, source: &'static [u8], scope: &'static [u8], observed_at_ms, amount_basis| {
            let absent = amount_basis == ABSENT;
            Ok::<ObservationInput<'static>, FactError>(ObservationInput {
                evidence_source: source,
                evidence_reference: evidence_reference(source),
                period,
                context: EvidenceContext::known(Eligibility::Eligible, scope)?,
                coverage_class: if absent { Cov::NoCoverage } else { Cov::Fresh },
                reason_code: if absent { Why::FieldAbsent } else { Why::None },
                observed_at_ms,
                confidence_permille: if absent { 0 } else { 900 },
                amount_basis,
                ..known_zero_at(observed_at_ms)?
            })
        };
    let target_period = 7;
    let adjacent_period = 8;
    let initial_gross = scoped_observation(target_period, b"scope-a", b"aws/account-a", 1, GROSS)?;
    let cutoff_absence =
        scoped_observation(target_period, b"scope-a", b"aws/account-a", 2, ABSENT)?;
    let malformed_absence = ObservationInput {
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        ..cutoff_absence
    };
    let recovered_gross =
        scoped_observation(target_period, b"scope-a", b"aws/account-a", 5, GROSS)?;
    let stale_review_gross = ObservationInput {
        coverage_class: Cov::Stale,
        reason_code: Why::SuppressionExpired,
        ..scoped_observation(target_period, b"scope-b-review", b"aws/account-b", 5, GROSS)?
    };
    let ordinary_stale_gross = ObservationInput {
        coverage_class: Cov::Stale,
        reason_code: Why::StaleWindow,
        ..scoped_observation(target_period, b"scope-b-stale", b"aws/account-b", 5, GROSS)?
    };
    let later_absence = scoped_observation(target_period, b"scope-b", b"aws/account-b", 5, ABSENT)?;
    let post_recovery_gross =
        scoped_observation(target_period, b"scope-b", b"aws/account-b", 6, GROSS)?;
    let adjacent = scoped_observation(adjacent_period, b"adjacent", b"aws/account-c", 3, ZERO)?;
    let unknown_scope = EvidenceContext::unknown_scope(Eligibility::Eligible);
    let mut expected_snapshot: Option<[Finding; 2]> = None;

    for ordering in [
        [recovered_gross, stale_review_gross, ordinary_stale_gross],
        [stale_review_gross, recovered_gross, ordinary_stale_gross],
        [recovered_gross, ordinary_stale_gross, stale_review_gross],
        [ordinary_stale_gross, recovered_gross, stale_review_gross],
    ] {
        let mut log = FindingLog::new();
        eq(
            log.record_observation(initial_gross)?,
            DedupOutcome::Added,
            "initial gross is recorded before revocation",
        )?;
        let key = first_entry(&log)?.observation_key();
        fact_err(
            log.record_observation(malformed_absence),
            FactError::EnvelopeInconsistent {
                coverage_class: Cov::Fresh,
                reason_code: Why::None,
                basis_code: BASIS_ABSENT,
            },
            "malformed absence revokes the initial gross at time two",
        )?;
        ok(log.is_empty(), "revocation removes the initial assessment")?;
        eq(
            log.record_observation(cutoff_absence)?,
            DedupOutcome::Added,
            "scope-a absence is retained at the revocation watermark",
        )?;
        for observation in ordering {
            eq(
                log.record_observation(observation)?,
                replaced(key),
                "equal-time fresh and stale gross observations are retained",
            )?;
        }
        eq(
            log.record_observation(later_absence)?,
            replaced(key),
            "equal-time cross-scope absence is retained",
        )?;
        eq(
            log.record_observation(post_recovery_gross)?,
            replaced(key),
            "newer cross-scope gross remains retained after recovery",
        )?;
        eq(
            log.record_observation(adjacent)?,
            DedupOutcome::Added,
            "adjacent period remains independently recordable",
        )?;
        let adjacent_snapshot = *log
            .entries()
            .iter()
            .find(|entry| entry.period() == adjacent_period)
            .ok_or(TestError::Check("adjacent period was not stored"))?;

        let snapshot = *log
            .entries()
            .iter()
            .find(|entry| entry.observation_key() == key)
            .ok_or(TestError::Check("recovered target was not stored"))?;
        eq(
            snapshot.observation_key(),
            key,
            "recovery preserves identity",
        )?;
        eq(
            snapshot.envelope().observed_at_ms(),
            2,
            "cutoff absence remains selected after gross recovery",
        )?;
        eq(
            snapshot.envelope().coverage_class(),
            Cov::NoCoverage,
            "selected evidence retains absence coverage",
        )?;
        eq(
            snapshot.envelope().reason_code(),
            Why::FieldAbsent,
            "selected evidence retains the absence reason",
        )?;
        eq(
            snapshot.envelope().amount_basis(),
            ABSENT,
            "absence never becomes an estimate",
        )?;
        eq(
            snapshot.envelope().context(),
            unknown_scope,
            "conflicting source scopes remain unknown",
        )?;
        eq(
            snapshot.envelope().next_action(),
            Next::ResolveScope,
            "cross-scope absence requires scope resolution",
        )?;
        eq(
            snapshot.selected_provenance().source(),
            b"scope-a",
            "selected provenance identifies the retained scope-a absence",
        )?;
        eq(
            snapshot.selected_provenance().context(),
            &scope_a,
            "selected provenance retains its original scope",
        )?;
        eq(
            snapshot.selected_provenance().evidence_reference(),
            cutoff_absence.evidence_reference,
            "selected provenance retains its exact source reference",
        )?;
        eq(
            snapshot
                .selected_provenance()
                .observation()
                .observed_at_ms(),
            2,
            "selected provenance retains its exact cutoff time",
        )?;
        eq(
            snapshot.provenance().len(),
            6,
            "cutoff absence and all five recovery observations remain retained",
        )?;
        exact_provenance_is_retained(&snapshot, cutoff_absence, "cutoff absence provenance")?;
        exact_provenance_is_retained(&snapshot, recovered_gross, "recovery gross provenance")?;
        exact_provenance_is_retained(&snapshot, stale_review_gross, "stale review provenance")?;
        exact_provenance_is_retained(&snapshot, ordinary_stale_gross, "ordinary stale provenance")?;
        exact_provenance_is_retained(&snapshot, later_absence, "cross-scope absence provenance")?;
        exact_provenance_is_retained(
            &snapshot,
            post_recovery_gross,
            "post-recovery gross provenance",
        )?;

        let snapshots = [snapshot, adjacent_snapshot];
        eq(log.len(), 2, "target and adjacent periods remain separate")?;
        if let Some(expected) = expected_snapshot {
            eq(
                snapshots,
                expected,
                "both tied arrival orders produce identical complete snapshots",
            )?;
        } else {
            expected_snapshot = Some(snapshots);
        }

        for (exact, replay_key) in [
            (cutoff_absence, key),
            (recovered_gross, key),
            (stale_review_gross, key),
            (ordinary_stale_gross, key),
            (later_absence, key),
            (post_recovery_gross, key),
            (adjacent, adjacent_snapshot.observation_key()),
        ] {
            eq(
                log.record_observation(exact)?,
                duplicate(replay_key),
                "exact provenance replay is a duplicate",
            )?;
            eq(
                log.entries(),
                &snapshots[..],
                "exact replay preserves target and adjacent snapshots",
            )?;
        }
        for observed_at_ms in [1, 2] {
            fact_err(
                log.record_observation(ObservationInput {
                    observed_at_ms,
                    ..recovered_gross
                }),
                FactError::RevokedObservation,
                "gross at or before the revocation watermark is rejected",
            )?;
            eq(
                log.entries(),
                &snapshots[..],
                "watermark rejection preserves both period snapshots",
            )?;
        }
    }
    Ok(())
}
