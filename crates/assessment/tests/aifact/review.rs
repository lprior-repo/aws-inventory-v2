use super::{
    ABSENT, INCREMENTAL, OBSERVED, RULE, SOURCE, SUBJECT, UNCERTAIN, VERSION, ZERO, stable_digest,
};
use super::{
    Cov, FactError, Finding, FindingLog, GROSS, Next, TestError, TestResult, Why, absent, added,
    duplicate, env, eq, evidence_reference, finding, first_entry, ok, replaced,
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
    let ordered = vec![
        finding(9, env(Cov::Fresh, Why::None, 5, UNCERTAIN)?)?,
        finding(9, env(Cov::Partial, Why::PartialCoverage, 5, UNCERTAIN)?)?,
        finding(9, env(Cov::Stale, Why::StaleWindow, 900, UNCERTAIN)?)?,
        finding(
            9,
            env(Cov::Unreadable, Why::SourceUnreadable, 850, UNCERTAIN)?,
        )?,
        finding(9, env(Cov::NoCoverage, Why::FieldAbsent, 0, ABSENT)?)?,
    ]
    .into_boxed_slice();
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
    let stale = super::Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cur",
        evidence_reference: super::evidence_reference(b"cur"),
        period: 7,
        envelope: env(Cov::Stale, Why::StaleWindow, 400, GROSS)?,
    })?;
    for (first, second) in [(&stale, &review), (&review, &stale)] {
        let mut log = FindingLog::new();
        added(&mut log, first, "initial observation")?;
        log.record(second)?;
        assert_review_entry(&log, &stale, Some(&review))?;
        eq(
            first_entry(&log)?
                .provenance()
                .get(1)
                .map(|source| source.observation().next_action()),
            Some(Next::ReviewRule),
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
fn every_gross_absence_permutation_rejects_conflicting_amounts_and_preserves_absence() -> TestResult
{
    let gross_100 = finding(
        7,
        env(
            Cov::Fresh,
            Why::None,
            900,
            super::AmountBasis::Gross { usd_micros: 100 },
        )?,
    )?;
    let gross_200 = finding(
        7,
        env(
            Cov::Fresh,
            Why::None,
            900,
            super::AmountBasis::Gross { usd_micros: 200 },
        )?,
    )?;
    let absent_finding = finding(7, absent()?)?;
    let permutations: [[&Finding; 3]; 6] = [
        [&gross_100, &absent_finding, &gross_200],
        [&gross_100, &gross_200, &absent_finding],
        [&absent_finding, &gross_100, &gross_200],
        [&gross_200, &absent_finding, &gross_100],
        [&gross_200, &gross_100, &absent_finding],
        [&absent_finding, &gross_200, &gross_100],
    ];
    for permutation in permutations {
        let mut log = FindingLog::new();
        let mut retained_gross = None;
        let mut conflicts = 0;
        for observation in permutation {
            let before = log.entries().first().copied();
            match log.record(observation) {
                Ok(_) => {
                    if let super::AmountBasis::Gross { usd_micros } =
                        observation.envelope().amount_basis()
                    {
                        retained_gross = Some(usd_micros);
                    }
                    eq(log.len(), 1, "permutation retains one finding")?;
                    let retained = *first_entry(&log)?;
                    eq(
                        log.record(observation)?,
                        duplicate(observation.observation_key()),
                        "accepted observation replay",
                    )?;
                    eq(
                        first_entry(&log)?,
                        &retained,
                        "accepted replay mutates retained finding",
                    )?;
                }
                Err(error) => {
                    let existing_amount = retained_gross
                        .ok_or(TestError::Check("conflict without retained gross amount"))?;
                    let incoming_amount = match observation.envelope().amount_basis() {
                        super::AmountBasis::Gross { usd_micros } => usd_micros,
                        _ => return Err(TestError::Check("absence cannot conflict as gross")),
                    };
                    let expected = super::conflict(
                        super::BASIS_GROSS,
                        super::BASIS_GROSS,
                        existing_amount,
                        incoming_amount,
                    );
                    eq(
                        error,
                        expected,
                        "conflict reports the exact retained and incoming amounts",
                    )?;
                    let retained =
                        before.ok_or(TestError::Check("conflict removed prior finding"))?;
                    eq(
                        first_entry(&log)?,
                        &retained,
                        "conflicting amount mutates retained finding",
                    )?;
                    conflicts += 1;
                    super::fact_err(
                        log.record(observation),
                        expected,
                        "conflicting amount replay must remain a conflict",
                    )?;
                    eq(
                        first_entry(&log)?,
                        &retained,
                        "conflict replay mutates retained finding",
                    )?;
                }
            }
        }
        eq(
            conflicts,
            1,
            "each permutation rejects its conflicting gross",
        )?;
        let retained = *first_entry(&log)?;
        eq(
            retained.envelope().coverage_class(),
            Cov::NoCoverage,
            "permitted adverse absence must remain selected",
        )?;
        eq(
            retained.envelope().amount_basis(),
            ABSENT,
            "permitted adverse absence must not become an amount",
        )?;
        eq(
            log.record(&absent_finding)?,
            duplicate(absent_finding.observation_key()),
            "adverse absence replay",
        )?;
        eq(
            first_entry(&log)?,
            &retained,
            "adverse absence replay mutates retained finding",
        )?;
    }
    Ok(())
}

fn assert_provenance_set(finding: &Finding, expected: &[&Finding]) -> TestResult {
    let actual = finding.provenance();
    eq(actual.len(), expected.len(), "provenance count changed")?;
    for provenance in actual {
        ok(
            expected
                .iter()
                .any(|source| provenance == source.selected_provenance()),
            "unexpected provenance retained",
        )?;
    }
    for source in expected {
        ok(
            actual.contains(source.selected_provenance()),
            "expected provenance lost",
        )?;
    }
    Ok(())
}

fn assert_cross_scope_absence(
    log: &FindingLog,
    absent_finding: &Finding,
    selected_context: super::EvidenceContext,
    envelope_context: super::EvidenceContext,
    next_action: Next,
) -> TestResult {
    let retained = first_entry(log)?;
    eq(log.len(), 1, "cross-scope finding count")?;
    eq(
        retained.observation_key(),
        absent_finding.observation_key(),
        "cross-scope absence key changed",
    )?;
    eq(
        retained.stable_id(),
        absent_finding.stable_id(),
        "selected absence source changed",
    )?;
    eq(
        retained.evidence_source(),
        b"scope-a",
        "selected source changed",
    )?;
    eq(
        retained.selected_provenance(),
        absent_finding.selected_provenance(),
        "selected absence provenance changed",
    )?;
    eq(
        retained.selected_context(),
        selected_context,
        "selected source scope changed",
    )?;
    eq(
        retained.envelope().context(),
        envelope_context,
        "merged scope context changed",
    )?;
    eq(
        retained.envelope().coverage_class(),
        Cov::NoCoverage,
        "absence coverage changed",
    )?;
    eq(
        retained.envelope().reason_code(),
        Why::FieldAbsent,
        "absence reason changed",
    )?;
    eq(
        retained.envelope().amount_basis(),
        ABSENT,
        "absence became an estimate",
    )?;
    eq(
        retained.envelope().next_action(),
        next_action,
        "absence action changed",
    )
}

#[test]
fn cross_scope_gross_absence_permutations_preserve_absence_and_block_stale_money() -> TestResult {
    let scope_a = super::EvidenceContext::known(super::Eligibility::Eligible, b"aws/account-a")?;
    let scope_b = super::EvidenceContext::known(super::Eligibility::Eligible, b"aws/account-b")?;
    let make_gross = |source: &[u8], context, amount| {
        Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: source,
            evidence_reference: evidence_reference(source),
            period: 7,
            envelope: super::Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
                context,
                coverage_class: Cov::Fresh,
                reason_code: Why::None,
                observed_at_ms: OBSERVED,
                confidence_permille: 900,
                amount_basis: super::AmountBasis::Gross { usd_micros: amount },
            })?,
        })
    };
    let gross_100 = make_gross(b"scope-a", scope_a, 100)?;
    let gross_200 = make_gross(b"scope-b", scope_b, 200)?;
    let absent_finding = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"scope-a",
        evidence_reference: evidence_reference(b"scope-a"),
        period: 7,
        envelope: super::Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: scope_a,
            coverage_class: Cov::NoCoverage,
            reason_code: Why::FieldAbsent,
            observed_at_ms: OBSERVED,
            confidence_permille: 0,
            amount_basis: ABSENT,
        })?,
    })?;
    for observation in [&gross_100, &gross_200, &absent_finding] {
        eq(
            observation.observation_key(),
            absent_finding.observation_key(),
            "cross-scope observation key changed",
        )?;
    }
    ok(
        gross_100.stable_id() != gross_200.stable_id(),
        "source fingerprints must remain distinct",
    )?;
    let unknown_scope = super::EvidenceContext::unknown_scope(super::Eligibility::Eligible);
    let permutations: [([&Finding; 3], bool, Next, super::EvidenceContext); 6] = [
        (
            [&gross_100, &absent_finding, &gross_200],
            false,
            Next::CollectMissing,
            scope_a,
        ),
        (
            [&gross_100, &gross_200, &absent_finding],
            true,
            Next::CollectMissing,
            scope_a,
        ),
        (
            [&absent_finding, &gross_100, &gross_200],
            false,
            Next::CollectMissing,
            scope_a,
        ),
        (
            [&gross_200, &absent_finding, &gross_100],
            false,
            Next::ResolveScope,
            unknown_scope,
        ),
        (
            [&gross_200, &gross_100, &absent_finding],
            true,
            Next::CollectMissing,
            scope_a,
        ),
        (
            [&absent_finding, &gross_200, &gross_100],
            false,
            Next::ResolveScope,
            unknown_scope,
        ),
    ];
    for (permutation, revoked_on_conflict, expected_action, envelope_context) in permutations {
        let mut log = FindingLog::new();
        let mut retained_gross = None;
        let mut gross_100_accepted = false;
        let mut gross_200_accepted = false;
        let mut expected_conflict = None;
        let mut conflicts = 0;
        for observation in permutation {
            let before = log.entries().first().copied();
            let was_empty = log.is_empty();
            match log.record(observation) {
                Ok(outcome) => {
                    let expected = if was_empty {
                        super::DedupOutcome::Added
                    } else {
                        super::DedupOutcome::Replaced {
                            observation_key: observation.observation_key(),
                        }
                    };
                    eq(
                        outcome,
                        expected,
                        "cross-scope observation admission changed",
                    )?;
                    if let super::AmountBasis::Gross { usd_micros } =
                        observation.envelope().amount_basis()
                    {
                        retained_gross = Some(usd_micros);
                        if observation.stable_id() == gross_100.stable_id() {
                            gross_100_accepted = true;
                        } else if observation.stable_id() == gross_200.stable_id() {
                            gross_200_accepted = true;
                        } else {
                            return Err(TestError::Check("unexpected gross observation"));
                        }
                    }
                }
                Err(error) => {
                    let existing_amount = retained_gross
                        .ok_or(TestError::Check("gross conflict without prior gross"))?;
                    let incoming_amount = match observation.envelope().amount_basis() {
                        super::AmountBasis::Gross { usd_micros } => usd_micros,
                        _ => return Err(TestError::Check("absence conflicted as gross")),
                    };
                    let expected = super::conflict(
                        super::BASIS_GROSS,
                        super::BASIS_GROSS,
                        existing_amount,
                        incoming_amount,
                    );
                    eq(error, expected, "cross-scope gross conflict amounts")?;
                    expected_conflict = Some(expected);
                    conflicts += 1;
                    eq(
                        log.is_empty(),
                        revoked_on_conflict,
                        "cross-scope conflict revocation changed",
                    )?;
                    if revoked_on_conflict {
                        let retained = before
                            .ok_or(TestError::Check("conflict revoked no retained finding"))?;
                        let admitted_gross = match (gross_100_accepted, gross_200_accepted) {
                            (true, false) => &gross_100,
                            (false, true) => &gross_200,
                            _ => {
                                return Err(TestError::Check(
                                    "revocation had no unique prior gross",
                                ));
                            }
                        };
                        assert_provenance_set(&retained, &[admitted_gross])?;
                        eq(log.entries(), &[][..], "revocation retained a finding")?;
                    } else {
                        let retained =
                            before.ok_or(TestError::Check("conflict removed prior absence"))?;
                        eq(log.entries(), &[retained][..], "conflict mutated absence")?;
                    }
                }
            }
        }
        eq(
            conflicts,
            1,
            "each cross-scope permutation has one gross conflict",
        )?;
        assert_cross_scope_absence(
            &log,
            &absent_finding,
            scope_a,
            envelope_context,
            expected_action,
        )?;
        let retained = *first_entry(&log)?;
        if revoked_on_conflict {
            assert_provenance_set(&retained, &[&absent_finding])?;
        } else {
            let admitted_gross = match (gross_100_accepted, gross_200_accepted) {
                (true, false) => &gross_100,
                (false, true) => &gross_200,
                _ => return Err(TestError::Check("absence has no unique admitted gross")),
            };
            assert_provenance_set(&retained, &[&absent_finding, admitted_gross])?;
        }
        eq(
            log.record(&absent_finding)?,
            duplicate(absent_finding.observation_key()),
            "exact absence replay",
        )?;
        eq(
            first_entry(&log)?,
            &retained,
            "absence duplicate changed full snapshot",
        )?;
        eq(
            first_entry(&log)?.envelope().next_action(),
            expected_action,
            "absence duplicate changed next action",
        )?;
        for (gross, accepted_before_conflict) in [
            (&gross_100, gross_100_accepted),
            (&gross_200, gross_200_accepted),
        ] {
            let replay = log.record(gross);
            if revoked_on_conflict {
                super::fact_err(
                    replay,
                    FactError::RevokedObservation,
                    "revoked gross replay must remain stale",
                )?;
            } else if accepted_before_conflict {
                eq(
                    replay?,
                    duplicate(gross.observation_key()),
                    "retained gross replay must be a duplicate",
                )?;
            } else {
                super::fact_err(
                    replay,
                    expected_conflict.ok_or(TestError::Check("missing gross conflict"))?,
                    "rejected gross replay must remain conflicting",
                )?;
            }
            eq(
                log.entries(),
                &[retained][..],
                "gross replay changed full snapshot",
            )?;
            assert_cross_scope_absence(
                &log,
                &absent_finding,
                scope_a,
                envelope_context,
                expected_action,
            )?;
        }
        eq(
            log.record(&absent_finding)?,
            duplicate(absent_finding.observation_key()),
            "absence replay after gross inputs",
        )?;
        eq(
            log.entries(),
            &[retained][..],
            "absence replay changed full snapshot",
        )?;
        assert_cross_scope_absence(
            &log,
            &absent_finding,
            scope_a,
            envelope_context,
            expected_action,
        )?;
    }
    Ok(())
}

#[test]
fn differing_amount_codes_conflict_after_absence_without_mutating_retained_state() -> TestResult {
    let gross = finding(
        7,
        env(
            Cov::Fresh,
            Why::None,
            900,
            super::AmountBasis::Gross { usd_micros: 100 },
        )?,
    )?;
    let absent_finding = finding(7, absent()?)?;
    let incremental = finding(
        7,
        env(
            Cov::Partial,
            Why::PartialCoverage,
            800,
            super::AmountBasis::Incremental { usd_micros: 200 },
        )?,
    )?;
    let mut log = FindingLog::new();
    added(&mut log, &gross, "initial gross added")?;
    eq(
        log.record(&absent_finding)?,
        replaced(gross.observation_key()),
        "adverse absence replaces selected gross",
    )?;
    let retained = *first_entry(&log)?;
    let expected = super::conflict(super::BASIS_GROSS, super::BASIS_INCREMENTAL, 100, 200);
    super::fact_err(
        log.record(&incremental),
        expected,
        "hidden gross conflicts with a different amount basis",
    )?;
    eq(log.len(), 1, "conflict preserves finding count")?;
    eq(
        first_entry(&log)?,
        &retained,
        "conflict mutates retained absence or provenance",
    )?;
    super::fact_err(
        log.record(&incremental),
        expected,
        "differing-code conflict replay",
    )?;
    eq(
        first_entry(&log)?,
        &retained,
        "conflict replay mutates retained absence or provenance",
    )?;
    eq(
        log.record(&gross)?,
        duplicate(gross.observation_key()),
        "hidden gross replay remains harmless",
    )?;
    eq(
        log.record(&absent_finding)?,
        duplicate(absent_finding.observation_key()),
        "adverse absence remains permitted after the rejected conflict",
    )?;
    eq(
        first_entry(&log)?,
        &retained,
        "permitted replays mutate retained absence",
    )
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

fn assert_review_entry(
    log: &FindingLog,
    primary: &Finding,
    secondary: Option<&Finding>,
) -> TestResult {
    let [entry] = log.entries() else {
        return Err(TestError::Check("expected one retained entry"));
    };
    eq(
        entry.observation_key(),
        primary.observation_key(),
        "retained key changed",
    )?;
    eq(
        entry.stable_id(),
        primary.stable_id(),
        "selected source changed",
    )?;
    eq(
        entry.envelope(),
        primary.envelope(),
        "selected envelope changed",
    )?;
    let expected = std::iter::once(primary.selected_provenance())
        .chain(secondary.map(Finding::selected_provenance));
    ok(
        entry.provenance().iter().eq(expected),
        "retained provenance changed",
    )
}

#[test]
fn competing_reviews_report_both_reasons_without_mutating_the_log() -> TestResult {
    let observation = |source: &[u8], coverage, reason, confidence| {
        Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: source,
            evidence_reference: evidence_reference(source),
            period: 7,
            envelope: env(coverage, reason, confidence, GROSS)?,
        })
    };
    let stale = observation(b"stale", Cov::Stale, Why::StaleWindow, 400)?;
    let rule = observation(b"rule", Cov::Fresh, Why::RuleVersionMismatch, 900)?;
    let suppression = observation(b"suppression", Cov::Fresh, Why::SuppressionExpired, 1)?;
    let key = stale.observation_key();
    for (retained, rejected) in [(&rule, &suppression), (&suppression, &rule)] {
        for (first, before_conflict) in [
            (&stale, Some(retained)),
            (retained, Some(&stale)),
            (retained, None),
        ] {
            let mut log = FindingLog::new();
            added(&mut log, first, "initial evidence")?;
            let (primary, secondary) = if let Some(second) = before_conflict {
                eq(
                    log.record(second)?,
                    replaced(key),
                    "retain both observations",
                )?;
                (&stale, Some(retained))
            } else {
                (retained, None)
            };
            assert_review_entry(&log, primary, secondary)?;
            eq(
                log.record(rejected),
                Err(FactError::ConflictingReview {
                    existing: retained.envelope().reason_code(),
                    incoming: rejected.envelope().reason_code(),
                }),
                "second fresh review must conflict with the retained fresh review",
            )?;
            assert_review_entry(&log, primary, secondary)?;
            if before_conflict.is_none() {
                eq(
                    log.record(&stale)?,
                    replaced(key),
                    "retain late stale evidence",
                )?;
                assert_review_entry(&log, &stale, Some(retained))?;
            }
            eq(
                log.record(retained)?,
                duplicate(key),
                "retained review did not replay as a duplicate",
            )?;
            eq(
                log.record(&stale)?,
                duplicate(key),
                "retained stale evidence did not replay as a duplicate",
            )?;
            assert_review_entry(&log, &stale, Some(retained))?;
        }
    }
    Ok(())
}
