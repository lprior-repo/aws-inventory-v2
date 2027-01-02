use super::*;

#[test]
fn adverse_explanation_retains_its_own_provenance_on_replay() -> TestResult {
    let original = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cost-explorer",
        evidence_reference: evidence_reference(b"cost-explorer"),
        period: 7,
        envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: context()?,
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            observed_at_ms: 10,
            confidence_permille: 900,
            amount_basis: GROSS,
        })?,
    })?;
    for adverse in [
        Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: context()?,
            coverage_class: Cov::NoCoverage,
            reason_code: Why::FieldAbsent,
            observed_at_ms: 20,
            confidence_permille: 0,
            amount_basis: ABSENT,
        })?,
        Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: context()?,
            coverage_class: Cov::Fresh,
            reason_code: Why::RuleVersionMismatch,
            observed_at_ms: 20,
            confidence_permille: 900,
            amount_basis: GROSS,
        })?,
        Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
            context: EvidenceContext::unknown_scope(Eligibility::Eligible),
            coverage_class: Cov::Fresh,
            reason_code: Why::None,
            observed_at_ms: 20,
            confidence_permille: 900,
            amount_basis: GROSS,
        })?,
    ] {
        let cur = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: b"cur",
            evidence_reference: evidence_reference(b"cur"),
            period: 7,
            envelope: adverse,
        })?;
        for (first, second) in [(&original, &cur), (&cur, &original)] {
            let mut log = FindingLog::new();
            added(&mut log, first, "first observation")?;
            let key = first.observation_key();
            eq(log.record(second)?, replaced(key), "merge provenance")?;
            let merged = *first_entry(&log)?;
            ok(
                merged.envelope() == &adverse,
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
                let observation =
                    Finding::new(&inventory_assessment::evidence::fact::FindingInput {
                        rule_id: RULE,
                        rule_version: VERSION,
                        subject_key: SUBJECT,
                        evidence_source: source,
                        evidence_reference: evidence_reference(source),
                        period: 7,
                        envelope,
                    })?;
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
    let envelope = Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
        context: context()?,
        coverage_class: Cov::Fresh,
        reason_code: Why::None,
        observed_at_ms: OBSERVED,
        confidence_permille: 900,
        amount_basis: GROSS,
    })?;
    let cost_explorer = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cost-explorer",
        evidence_reference: evidence_reference(b"cost-explorer"),
        period: 7,
        envelope,
    })?;
    let cur = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cur",
        evidence_reference: evidence_reference(b"cur"),
        period: 7,
        envelope,
    })?;
    let expected_digest = stable_digest(RULE, VERSION, SUBJECT, b"cost-explorer")?;
    let mut canonical = None;

    for (first, second) in [(&cost_explorer, &cur), (&cur, &cost_explorer)] {
        let mut log = FindingLog::new();
        added(&mut log, first, "first source added")?;
        eq(
            log.record(second)?,
            replaced(first.observation_key()),
            "equal observation merges provenance",
        )?;

        let stored = first_entry(&log)?;
        if let Some(previous) = &canonical {
            eq(
                stored,
                previous,
                "arrival order must not change the finding",
            )?;
        } else {
            canonical = Some(*stored);
        }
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
        ok(
            stored.envelope() == &envelope,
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
fn secondary_provenance_is_independent_of_ingestion_order() -> TestResult {
    let make = |source: &[u8], time| {
        Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: source,
            evidence_reference: evidence_reference(source),
            period: 7,
            envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
                context: context()?,
                coverage_class: Cov::Fresh,
                reason_code: Why::None,
                observed_at_ms: time,
                confidence_permille: 900,
                amount_basis: GROSS,
            })?,
        })
    };
    let a = make(b"cost-explorer", 1)?;
    let b = make(b"cur", 2)?;
    let c = make(b"cur", 3)?;
    let orders = [
        [&a, &b, &c],
        [&a, &c, &b],
        [&b, &a, &c],
        [&b, &c, &a],
        [&c, &a, &b],
        [&c, &b, &a],
    ];
    for order in orders {
        let mut log = FindingLog::new();
        for entry in order {
            log.record(entry)?;
        }
        let stored = first_entry(&log)?;
        eq(
            stored.provenance(),
            &[
                *a.selected_provenance(),
                *b.selected_provenance(),
                *c.selected_provenance(),
            ][..],
            "earliest source followed by canonical observations",
        )?;
        eq(
            log.record(&b)?,
            duplicate(a.observation_key()),
            "secondary replay",
        )?;
    }
    Ok(())
}

#[test]
fn full_secondary_provenance_sorts_by_source_before_timestamp() -> TestResult {
    let eligible = context()?;
    let make = |source: &[u8], time| {
        Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: source,
            evidence_reference: evidence_reference(source),
            period: 7,
            envelope: Envelope::new(&inventory_assessment::evidence::fact::EnvelopeInput {
                context: eligible,
                coverage_class: Cov::Fresh,
                reason_code: Why::None,
                observed_at_ms: time,
                confidence_permille: 900,
                amount_basis: GROSS,
            })?,
        })
    };
    let a = make(b"source-a", 80)?;
    let b = make(b"source-b", 90)?;
    let c = make(b"source-c", 60)?;
    let d = make(b"source-d", 50)?;
    let e = make(b"source-e", 40)?;
    let f = make(b"source-f", 30)?;
    let g = make(b"source-g", 20)?;
    let selected = make(b"source-h", 10)?;
    let canonical = [&selected, &a, &b, &c, &d, &e, &f, &g];
    let key = selected.observation_key();

    for [first, rest @ ..] in [
        [&d, &g, &a, &selected, &b, &e, &f, &c],
        [&selected, &c, &f, &a, &g, &b, &d, &e],
        [&b, &e, &d, &c, &a, &f, &g, &selected],
    ] {
        let mut log = FindingLog::new();
        added(&mut log, first, "first source added")?;
        for entry in rest {
            eq(log.record(entry)?, replaced(key), "distinct source merged")?;
        }
        eq(log.len(), 1, "all eight sources share one finding")?;
        let stored = first_entry(&log)?;
        eq(
            stored.envelope(),
            selected.envelope(),
            "earliest envelope selected despite lexically last source",
        )?;
        ok(
            stored
                .provenance()
                .iter()
                .eq(canonical.iter().map(|entry| entry.selected_provenance())),
            "selected source first, then all seven secondary sources in lexical order",
        )?;
        let before_replay = *stored;
        for &entry in &canonical {
            eq(log.record(entry)?, duplicate(key), "exact source replay")?;
            eq(
                log.entries(),
                std::slice::from_ref(&before_replay),
                "replay leaves the only stored finding unchanged",
            )?;
        }
    }
    Ok(())
}

#[test]
fn equal_timestamp_cross_scope_sources_choose_the_same_lexical_winner() -> TestResult {
    let account_one = EvidenceContext::known(Eligibility::Eligible, b"aws/account-1")?;
    let account_two = EvidenceContext::known(Eligibility::Eligible, b"aws/account-2")?;
    let cost_explorer = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cost-explorer",
        evidence_reference: evidence_reference(b"cost-explorer"),
        period: 7,
        envelope: env_with_context(account_one, Cov::Fresh, Why::None, 900, GROSS)?,
    })?;
    let cur = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cur",
        evidence_reference: evidence_reference(b"cur"),
        period: 7,
        envelope: env_with_context(account_two, Cov::Fresh, Why::None, 900, GROSS)?,
    })?;
    let expected_digest = stable_digest(RULE, VERSION, SUBJECT, b"cost-explorer")?;

    for (first, second) in [(&cost_explorer, &cur), (&cur, &cost_explorer)] {
        let mut log = FindingLog::new();
        added(&mut log, first, "first cross-scope source added")?;
        eq(
            log.record(second)?,
            replaced(first.observation_key()),
            "equal-time cross-scope gross evidence merges",
        )?;

        let stored = first_entry(&log)?;
        eq(
            stored.envelope().context(),
            EvidenceContext::unknown_scope(Eligibility::Eligible),
            "merged scope remains conservative",
        )?;
        eq(
            stored.evidence_source(),
            b"cost-explorer",
            "lexical source wins across known scopes",
        )?;
        eq(
            stored.selected_provenance().evidence_reference(),
            evidence_reference(b"cost-explorer"),
            "selected reference follows lexical source",
        )?;
        eq(
            stored.selected_context(),
            account_one,
            "selected context remains the winning original scope",
        )?;
        eq(
            *stored.stable_id().as_bytes(),
            expected_digest,
            "winner digest follows lexical source",
        )?;
    }
    Ok(())
}

#[test]
fn equal_timestamp_same_source_different_references_choose_lexically() -> TestResult {
    let account_one = EvidenceContext::known(Eligibility::Eligible, b"aws/account-1")?;
    let account_two = EvidenceContext::known(Eligibility::Eligible, b"aws/account-2")?;
    let smaller_reference = EvidenceReference::from_bytes([1; 32]);
    let larger_reference = EvidenceReference::from_bytes([2; 32]);
    let smaller = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cur",
        evidence_reference: smaller_reference,
        period: 7,
        envelope: env_with_context(account_two, Cov::Fresh, Why::None, 900, GROSS)?,
    })?;
    let larger = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
        rule_id: RULE,
        rule_version: VERSION,
        subject_key: SUBJECT,
        evidence_source: b"cur",
        evidence_reference: larger_reference,
        period: 7,
        envelope: env_with_context(account_one, Cov::Fresh, Why::None, 900, GROSS)?,
    })?;

    for (first, second) in [(&smaller, &larger), (&larger, &smaller)] {
        let mut log = FindingLog::new();
        added(&mut log, first, "first same-source reference added")?;
        eq(
            log.record(second)?,
            replaced(first.observation_key()),
            "equal-time references merge",
        )?;

        let stored = first_entry(&log)?;
        eq(
            stored.envelope().context(),
            EvidenceContext::unknown_scope(Eligibility::Eligible),
            "merged scope remains conservative",
        )?;
        eq(stored.evidence_source(), b"cur", "source remains unchanged")?;
        eq(
            stored.selected_provenance().evidence_reference(),
            smaller_reference,
            "lexically smaller reference wins",
        )?;
        eq(
            stored.selected_context(),
            account_two,
            "reference winner retains its original scope",
        )?;
    }
    Ok(())
}

#[test]
fn equal_timestamp_identical_provenance_breaks_context_ties_deterministically() -> TestResult {
    let eligible_one = EvidenceContext::known(Eligibility::Eligible, b"aws/account-1")?;
    let eligible_two = EvidenceContext::known(Eligibility::Eligible, b"aws/account-2")?;
    let default_one = EvidenceContext::known(Eligibility::DefaultResource, b"aws/account-1")?;
    let cases = [
        (
            eligible_two,
            eligible_one,
            EvidenceContext::unknown_scope(Eligibility::Eligible),
            eligible_one,
        ),
        (
            eligible_two,
            default_one,
            EvidenceContext::unknown_scope(Eligibility::DefaultResource),
            default_one,
        ),
    ];
    let reference = evidence_reference(b"same-reference");

    for (left_context, right_context, merged_context, expected_context) in cases {
        let left = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: b"cur",
            evidence_reference: reference,
            period: 7,
            envelope: env_with_context(left_context, Cov::Fresh, Why::None, 900, GROSS)?,
        })?;
        let right = Finding::new(&inventory_assessment::evidence::fact::FindingInput {
            rule_id: RULE,
            rule_version: VERSION,
            subject_key: SUBJECT,
            evidence_source: b"cur",
            evidence_reference: reference,
            period: 7,
            envelope: env_with_context(right_context, Cov::Fresh, Why::None, 900, GROSS)?,
        })?;
        for (first, second) in [(&left, &right), (&right, &left)] {
            let mut log = FindingLog::new();
            added(
                &mut log,
                first,
                "first identical-provenance observation added",
            )?;
            eq(
                log.record(second)?,
                replaced(first.observation_key()),
                "equal-time identical provenance merges",
            )?;

            let stored = first_entry(&log)?;
            eq(
                stored.envelope().context(),
                merged_context,
                "merged context remains conservative",
            )?;
            eq(
                stored.evidence_source(),
                b"cur",
                "identical source retained",
            )?;
            eq(
                stored.selected_provenance().evidence_reference(),
                reference,
                "identical reference retained",
            )?;
            eq(
                stored.selected_context(),
                expected_context,
                "default status takes priority, then lexical scope",
            )?;
        }
    }
    Ok(())
}
