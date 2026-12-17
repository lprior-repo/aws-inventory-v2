use super::{ABSENT, INCREMENTAL, RULE, SOURCE, SUBJECT, UNCERTAIN, VERSION, ZERO, stable_digest};
use super::{
    Cov, FactError, FindingLog, GROSS, Next, TestResult, Why, added, duplicate, env, eq, finding,
    first_entry, replaced,
};

#[test]
fn digest_preserves_domain_tag_field_order_and_little_endian_lengths() -> TestResult {
    let expected = [
        197, 114, 28, 74, 126, 34, 187, 15, 217, 222, 48, 150, 188, 182, 247, 161, 211, 103, 176,
        83, 77, 5, 199, 129, 145, 170, 89, 148, 4, 186, 122, 189,
    ];
    eq(
        stable_digest(RULE, VERSION, SUBJECT, SOURCE)?,
        expected,
        "persisted observation identity changed",
    )
}

#[test]
fn only_permitted_reason_and_basis_pairs_construct_an_envelope() -> TestResult {
    let rows: &[(Cov, Why, &[super::AmountBasis])] = &[
        (Cov::Fresh, Why::None, &[GROSS, ZERO, UNCERTAIN]),
        (
            Cov::Partial,
            Why::PartialCoverage,
            &[GROSS, INCREMENTAL, UNCERTAIN],
        ),
        (Cov::Stale, Why::StaleWindow, &[GROSS, UNCERTAIN]),
        (Cov::Unreadable, Why::SourceUnreadable, &[UNCERTAIN]),
        (Cov::NoCoverage, Why::FieldAbsent, &[ABSENT]),
    ];
    for &(coverage, ordinary, permitted) in rows {
        for reason in [
            Why::None,
            Why::PartialCoverage,
            Why::StaleWindow,
            Why::SourceUnreadable,
            Why::FieldAbsent,
            Why::RuleVersionMismatch,
            Why::SuppressionExpired,
        ] {
            let review = matches!(reason, Why::RuleVersionMismatch | Why::SuppressionExpired);
            for (basis, code) in [
                (GROSS, super::BASIS_GROSS),
                (INCREMENTAL, super::BASIS_INCREMENTAL),
                (ZERO, super::BASIS_KNOWN_ZERO),
                (UNCERTAIN, super::BASIS_UNCERTAIN),
                (ABSENT, super::BASIS_ABSENT),
            ] {
                let result = env(coverage, reason, 400, basis);
                if (reason == ordinary || review) && permitted.contains(&basis) {
                    eq(
                        result?.amount_basis(),
                        basis,
                        "accepted envelope changed basis",
                    )?;
                } else {
                    super::fact_err(
                        result,
                        FactError::EnvelopeInconsistent {
                            coverage_class: coverage,
                            reason_code: reason,
                            basis_code: code,
                        },
                        "invalid envelope accepted or misclassified",
                    )?;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn fresh_uncertainty_never_publishes_or_leaves_a_prior_estimate_visible() -> TestResult {
    for usd_micros in [0, 1, u64::MAX] {
        let basis = super::AmountBasis::Uncertain { usd_micros };
        let incoming = finding(7, env(Cov::Fresh, Why::None, 1000, basis)?)?;
        let mut initial = FindingLog::new();
        added(&mut initial, &incoming, "uncertainty is evidence")?;
        let stored = first_entry(&initial)?.envelope();
        eq(
            stored.next_action(),
            Next::CollectMissing,
            "uncertainty published",
        )?;
        eq(stored.amount_basis(), basis, "uncertainty lost")?;
        eq(
            stored.estimate_is_known_zero(),
            false,
            "uncertainty became zero",
        )?;

        let mut log = FindingLog::new();
        let adjacent = finding(8, env(Cov::Fresh, Why::None, 900, ZERO)?)?;
        added(&mut log, &adjacent, "adjacent period")?;
        let gross = finding(7, env(Cov::Fresh, Why::None, 900, GROSS)?)?;
        added(&mut log, &gross, "prior assessment")?;
        super::fact_err(
            log.record(&incoming),
            FactError::ConflictingObservation {
                existing_code: super::BASIS_GROSS,
                incoming_code: super::BASIS_UNCERTAIN,
                existing_amount: 100,
                incoming_amount: usd_micros,
            },
            "uncertain basis must conflict",
        )?;
        eq(log.len(), 1, "stale assessment retained")?;
        let retained = first_entry(&log)?;
        eq(
            retained.observation_key(),
            adjacent.observation_key(),
            "adjacent period lost",
        )?;
        eq(
            retained.envelope(),
            adjacent.envelope(),
            "adjacent assessment changed",
        )?;
    }
    Ok(())
}

#[test]
fn framing_rejects_empty_identity_without_writing_a_prefix() -> TestResult {
    use inventory_assessment::evidence::fact::{Field, frame_into};
    let mut bytes = [0xff; 9];
    for field in [
        Field::RuleId,
        Field::RuleVersion,
        Field::SubjectKey,
        Field::EvidenceSource,
    ] {
        super::fact_err(
            frame_into(&mut bytes, b"", field),
            FactError::EmptyField { field },
            "empty identity",
        )?;
        eq(bytes, [0xff; 9], "rejection wrote a prefix")?;
    }
    eq(
        frame_into(&mut bytes, b"A", Field::RuleId)?,
        9,
        "single byte frame",
    )?;
    eq(
        bytes,
        [1, 0, 0, 0, 0, 0, 0, 0, b'A'],
        "length or payload changed",
    )
}

#[test]
fn worse_coverage_survives_regardless_of_arrival_order() -> TestResult {
    let ordered = [
        finding(9, env(Cov::Fresh, Why::None, 5, UNCERTAIN)?)?,
        finding(9, env(Cov::Partial, Why::PartialCoverage, 5, UNCERTAIN)?)?,
        finding(9, env(Cov::Stale, Why::StaleWindow, 900, UNCERTAIN)?)?,
        finding(
            9,
            env(Cov::Unreadable, Why::SourceUnreadable, 850, UNCERTAIN)?,
        )?,
        finding(9, env(Cov::NoCoverage, Why::FieldAbsent, 0, ABSENT)?)?,
    ];
    for (rank, worse) in ordered.iter().enumerate() {
        for better in ordered.iter().take(rank) {
            let key = worse.observation_key();
            for (first, next) in [(better, worse), (worse, better)] {
                let mut log = FindingLog::new();
                added(&mut log, first, "initial evidence")?;
                eq(log.record(next)?, replaced(key), "missing observation")?;
                let stored = first_entry(&log)?;
                eq(
                    stored.envelope(),
                    worse.envelope(),
                    "worse coverage must survive",
                )?;
                eq(
                    stored.provenance(),
                    &[*worse.selected_provenance(), *better.selected_provenance()][..],
                    "lost explanation",
                )?;
                eq(log.record(next)?, duplicate(key), "replay added provenance")?;
            }
        }
    }
    Ok(())
}

#[test]
fn review_survives_ordinary_observations_in_both_orders() -> TestResult {
    for (reason, action) in [
        (Why::RuleVersionMismatch, Next::ReviewRule),
        (Why::SuppressionExpired, Next::ReviewSuppression),
    ] {
        let review = finding(7, env(Cov::Fresh, reason, 900, GROSS)?)?;
        for confidence in [1, 900, 1000] {
            let plain = finding(7, env(Cov::Fresh, Why::None, confidence, GROSS)?)?;
            let mut log = FindingLog::new();
            added(&mut log, &plain, "initial assessment")?;
            eq(
                log.record(&review)?,
                replaced(plain.observation_key()),
                "review replaces assessment",
            )?;
            eq(
                log.record(&plain)?,
                duplicate(plain.observation_key()),
                "ordinary repeat cannot dismiss review",
            )?;
            eq(log.len(), 1, "review retains identity")?;
            eq(
                first_entry(&log)?.envelope().next_action(),
                action,
                "stored action",
            )?;
            eq(
                first_entry(&log)?.envelope().reason_code(),
                reason,
                "stored reason",
            )?;
            let mut reversed = FindingLog::new();
            added(&mut reversed, &review, "review first")?;
            eq(
                reversed.record(&plain)?,
                replaced(review.observation_key()),
                "ordinary evidence retained",
            )?;
            eq(
                first_entry(&reversed)?.envelope(),
                review.envelope(),
                "retained original review",
            )?;
            eq(
                first_entry(&reversed)?.provenance(),
                first_entry(&log)?.provenance(),
                "arrival order changed explanations",
            )?;
        }
    }
    Ok(())
}

#[test]
fn stale_primary_keeps_secondary_review_reason_and_source_in_both_orders() -> TestResult {
    let review = finding(7, env(Cov::Fresh, Why::RuleVersionMismatch, 900, GROSS)?)?;
    let stale = super::Finding::new(
        RULE,
        VERSION,
        SUBJECT,
        b"cur",
        super::evidence_reference(b"cur"),
        7,
        env(Cov::Stale, Why::StaleWindow, 400, GROSS)?,
    )?;
    for (first, second) in [(&stale, &review), (&review, &stale)] {
        let mut log = FindingLog::new();
        added(&mut log, first, "initial observation")?;
        log.record(second)?;
        let entry = first_entry(&log)?;
        eq(entry.envelope(), stale.envelope(), "stale not selected")?;
        eq(
            entry.provenance(),
            &[*stale.selected_provenance(), *review.selected_provenance()][..],
            "review lost or misattributed",
        )?;
        eq(
            entry.provenance()[1].observation().next_action(),
            Next::ReviewRule,
            "review lost",
        )?;
        eq(
            log.record(second)?,
            duplicate(first.observation_key()),
            "replay changed result",
        )?;
    }
    Ok(())
}

#[test]
fn review_conflict_revokes_previously_published_zero_only() -> TestResult {
    let mut log = FindingLog::new();
    let zero = finding(7, super::fresh_known_zero()?)?;
    let adjacent = finding(8, super::fresh_known_zero()?)?;
    added(&mut log, &zero, "published zero")?;
    added(&mut log, &adjacent, "adjacent zero")?;
    let review = finding(7, env(Cov::Fresh, Why::RuleVersionMismatch, 900, GROSS)?)?;
    assert!(matches!(
        log.record(&review),
        Err(FactError::ConflictingObservation { .. })
    ));
    eq(log.entries(), &[adjacent][..], "incorrect revocation")
}

#[test]
fn competing_reviews_report_both_reasons_without_mutating_the_log() -> TestResult {
    for (existing, incoming) in [
        (Why::RuleVersionMismatch, Why::SuppressionExpired),
        (Why::SuppressionExpired, Why::RuleVersionMismatch),
    ] {
        let mut log = FindingLog::new();
        let prior = finding(7, env(Cov::Fresh, existing, 900, GROSS)?)?;
        let next = finding(7, env(Cov::Fresh, incoming, 1, GROSS)?)?;
        added(&mut log, &prior, "prior review")?;
        eq(
            log.record(&next),
            Err(FactError::ConflictingReview { existing, incoming }),
            "review conflict",
        )?;
        eq(
            log.entries(),
            &[prior][..],
            "conflict leaves prior evidence intact",
        )?;
    }
    Ok(())
}
