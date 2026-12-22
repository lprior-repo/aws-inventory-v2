use inventory_assessment::waste::wcontainers08::{
    CheckId, NotAssessedReason, PreviewEvidence, PreviewKind, PreviewState,
    consumer::{
        Item, MonthlyQuoteClaim, Observation, Outcome, Publication, PublishError, UnknownReason,
        UnpricedReason, publish,
    },
};
use proptest::prelude::*;

type TestResult = proptest::test_runner::TestCaseResult;

const DAY_MS: i64 = 86_400_000;
const THRESHOLD_MS: i64 = days_to_milliseconds(7);
const LOOKBACK_MS: i64 = days_to_milliseconds(30);

const fn days_to_milliseconds(days: i64) -> i64 {
    match days.checked_mul(DAY_MS) {
        Some(milliseconds) => milliseconds,
        None => i64::MAX,
    }
}
const CHECK_KEY: &str = "wcontainers08.expired_preview_environment";

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA108_2026),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_batch_properties_match_independent_expiry_oracle(
        rows in prop::collection::vec((0i64..=LOOKBACK_MS, any::<bool>(), 0i128..=1_000_000), 1..=8)
    ) {
        const SUBJECTS: [&str; 8] = [
            "preview-a", "preview-b", "preview-c", "preview-d",
            "preview-e", "preview-f", "preview-g", "preview-h",
        ];
        let mut observations = Vec::new();
        for (subject, (elapsed_ms, protected, cost)) in
            SUBJECTS.iter().zip(rows.iter().copied())
        {
            let evidence = PreviewEvidence {
                protected: Some(protected),
                monthly_cost: Some(cost),
                price_observed_at_ms: Some(1_000),
                ..expired(elapsed_ms, Some(cost))
            };
            let item = observation(subject, evidence);
            observations.push(item);
            observations.push(item);
        }

        let publication = match publish(&observations) {
            Ok(publication) => publication,
            Err(_) => return Err(proptest::test_runner::TestCaseError::fail("bounded valid observations publish")),
        };
        prop_assert_eq!(publication.items().len(), rows.len());
        for ((subject, (elapsed_ms, protected, cost)), item) in SUBJECTS
            .iter()
            .zip(rows.iter().copied())
            .zip(publication.items())
        {
            prop_assert_eq!(item.subject, *subject);
            prop_assert_eq!(item.check_id, CheckId::ExpiredPreviewEnvironment);
            prop_assert_eq!(item.check_key(), CHECK_KEY);
            prop_assert_eq!(item.evidence, PreviewEvidence {
                protected: Some(protected),
                monthly_cost: Some(cost),
                price_observed_at_ms: Some(1_000),
                ..expired(elapsed_ms, Some(cost))
            });
            let expected = if elapsed_ms < THRESHOLD_MS {
                Outcome::BelowThreshold { expired_ms: i128::from(elapsed_ms) }
            } else if protected {
                Outcome::Excluded
            } else {
                Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
            };
            prop_assert_eq!(item.outcome, expected);
            prop_assert_eq!(item.remediation, None);
        }
    }
}

fn expired(elapsed_ms: i64, monthly_cost: Option<i128>) -> PreviewEvidence {
    PreviewEvidence {
        kind: PreviewKind::PreviewNamespace,
        state: Some(PreviewState::Expired),
        expired_at_ms: Some(1_000),
        evaluated_ms: 1_000i64.saturating_add(elapsed_ms),
        monthly_cost,
        price_observed_at_ms: monthly_cost.map(|_| 1_000),
        protected: Some(false),
    }
}

fn observation(subject: &'static str, evidence: PreviewEvidence) -> Observation<'static> {
    Observation {
        check_id: CheckId::ExpiredPreviewEnvironment,
        subject,
        dependency_scope: Some("team-a/cluster-a"),
        evidence,
        monthly_quote: None,
    }
}

fn observation_in_scope(
    subject: &'static str,
    dependency_scope: &'static str,
    evidence: PreviewEvidence,
) -> Observation<'static> {
    Observation {
        dependency_scope: Some(dependency_scope),
        ..observation(subject, evidence)
    }
}

fn published(
    observation: Observation<'static>,
) -> Result<Publication<'static>, proptest::test_runner::TestCaseError> {
    published_batch(std::slice::from_ref(&observation))
}

fn published_batch(
    observations: &[Observation<'static>],
) -> Result<Publication<'static>, proptest::test_runner::TestCaseError> {
    publish(observations)
        .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))
}

fn only_item<'a>(
    publication: &'a Publication<'static>,
) -> Result<&'a Item<'static>, proptest::test_runner::TestCaseError> {
    if publication.items().len() != 1 {
        return Err(proptest::test_runner::TestCaseError::fail(
            "expected exactly one published item",
        ));
    }
    publication
        .items()
        .first()
        .ok_or_else(|| proptest::test_runner::TestCaseError::fail("missing published item"))
}

#[test]
fn public_consumer_projects_unpriced_caller_cost_evidence() -> TestResult {
    let evidence = expired(8 * DAY_MS, Some(4_500));
    let publication = published(observation("preview-a", evidence))?;
    let item = only_item(&publication)?;
    prop_assert_eq!(item.check_id, CheckId::ExpiredPreviewEnvironment);
    prop_assert_eq!(item.check_key(), CHECK_KEY);
    prop_assert_eq!(item.subject, "preview-a");
    prop_assert_eq!(item.evidence, evidence);
    prop_assert_eq!(
        item.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    prop_assert_eq!(item.remediation, None);
    Ok(())
}

#[test]
fn public_consumer_does_not_treat_caller_cost_as_authoritative() -> TestResult {
    let evidence = expired(8 * DAY_MS, Some(4_500));
    let plain = published(observation("preview-a", evidence))?;
    prop_assert_eq!(
        only_item(&plain)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );

    let base = observation("preview-a", evidence);
    let quote = MonthlyQuoteClaim {
        amount: i128::MAX,
        currency: "USD",
        unit: "USD/month",
        subject: "preview-a",
        scope: "team-a/cluster-a",
    };
    let accepted_metadata = published(Observation {
        monthly_quote: Some(quote),
        ..base
    })?;
    prop_assert_eq!(
        only_item(&accepted_metadata)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    let mismatched_scope = published(Observation {
        dependency_scope: Some("team-a/cluster-b"),
        monthly_quote: Some(quote),
        ..base
    })?;
    prop_assert_eq!(
        only_item(&mismatched_scope)?.outcome,
        Outcome::NotAssessed(UnknownReason::WrongQuoteScope)
    );

    for (quote, reason) in [
        (
            MonthlyQuoteClaim {
                amount: -1,
                ..quote
            },
            UnknownReason::InvalidQuoteAmount,
        ),
        (
            MonthlyQuoteClaim {
                currency: "EUR",
                ..quote
            },
            UnknownReason::WrongQuoteCurrency,
        ),
        (
            MonthlyQuoteClaim {
                unit: "USD/hour",
                ..quote
            },
            UnknownReason::WrongQuoteUnit,
        ),
        (
            MonthlyQuoteClaim {
                subject: "preview-b",
                ..quote
            },
            UnknownReason::WrongQuoteSubject,
        ),
        (
            MonthlyQuoteClaim {
                scope: "team-b/cluster-b",
                ..quote
            },
            UnknownReason::WrongQuoteScope,
        ),
        (
            MonthlyQuoteClaim { scope: "", ..quote },
            UnknownReason::WrongQuoteScope,
        ),
    ] {
        let publication = published(Observation {
            monthly_quote: Some(quote),
            ..base
        })?;
        let item = only_item(&publication)?;
        prop_assert_eq!(item.outcome, Outcome::NotAssessed(reason));
        prop_assert_eq!(item.remediation, None);
        prop_assert!(
            !matches!(item.outcome, Outcome::Priced { .. }),
            "priced outcome must remain absent"
        );
    }

    let recovered = published(Observation {
        monthly_quote: None,
        ..base
    })?;
    prop_assert_eq!(
        only_item(&recovered)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    Ok(())
}

#[test]
fn public_consumer_rejects_quote_after_success_and_recovers() -> TestResult {
    let valid = observation("preview-a", expired(8 * DAY_MS, Some(4_500)));
    let claim = MonthlyQuoteClaim {
        amount: 4_500,
        currency: "USD",
        unit: "USD/month",
        subject: "preview-a",
        scope: "team-a/cluster-a",
    };

    let accepted = published(Observation {
        monthly_quote: Some(claim),
        ..valid
    })?;
    prop_assert_eq!(
        only_item(&accepted)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );

    let rejected = published(Observation {
        monthly_quote: Some(MonthlyQuoteClaim {
            scope: "team-a/cluster-b",
            ..claim
        }),
        ..valid
    })?;
    let rejected_item = only_item(&rejected)?;
    prop_assert_eq!(
        rejected_item.outcome,
        Outcome::NotAssessed(UnknownReason::WrongQuoteScope)
    );
    prop_assert_eq!(rejected_item.remediation, None);

    let rejected_without_scope = published(Observation {
        dependency_scope: None,
        monthly_quote: Some(claim),
        ..valid
    })?;
    prop_assert_eq!(
        only_item(&rejected_without_scope)?.outcome,
        Outcome::NotAssessed(UnknownReason::MissingDependencyScope)
    );
    prop_assert_eq!(only_item(&rejected_without_scope)?.remediation, None);

    let recovered = published(Observation {
        monthly_quote: Some(claim),
        ..valid
    })?;
    prop_assert_eq!(
        only_item(&recovered)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    Ok(())
}

#[test]
fn public_consumer_requires_dated_price_and_recovers() -> TestResult {
    let valid = observation("preview-a", expired(8 * DAY_MS, Some(4_500)));
    let accepted = published(valid)?;
    prop_assert_eq!(
        only_item(&accepted)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );

    for invalid_price_date in [None, Some(-1), Some(valid.evidence.evaluated_ms + 1)] {
        let rejected_observation = Observation {
            evidence: PreviewEvidence {
                price_observed_at_ms: invalid_price_date,
                ..valid.evidence
            },
            ..valid
        };
        let rejected = published(rejected_observation)?;
        let item = only_item(&rejected)?;
        let expected = if invalid_price_date.is_none() {
            NotAssessedReason::MissingPriceDate
        } else {
            NotAssessedReason::InvalidPriceDate
        };
        prop_assert_eq!(
            item.outcome,
            Outcome::NotAssessed(UnknownReason::Evidence(expected))
        );
        prop_assert_eq!(item.remediation, None);
        prop_assert!(
            !matches!(item.outcome, Outcome::Priced { .. }),
            "priced outcome must remain absent"
        );
    }

    let stale_evidence = PreviewEvidence {
        expired_at_ms: Some(20 * DAY_MS + 1_000),
        evaluated_ms: 40 * DAY_MS + 1_000,
        price_observed_at_ms: Some(1_000),
        ..valid.evidence
    };
    let stale = published(Observation {
        evidence: stale_evidence,
        ..valid
    })?;
    let stale_item = only_item(&stale)?;
    prop_assert_eq!(
        stale_item.outcome,
        Outcome::NotAssessed(UnknownReason::Evidence(NotAssessedReason::StalePriceDate,))
    );
    prop_assert_eq!(stale_item.remediation, None);

    let recovered = published(valid)?;
    prop_assert_eq!(
        only_item(&recovered)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    Ok(())
}

#[test]
fn public_consumer_rejects_outside_lookback_and_accepts_boundary() -> TestResult {
    let complete = observation("preview-a", expired(LOOKBACK_MS, Some(4_500)));
    let publication = published(complete)?;
    let item = only_item(&publication)?;
    prop_assert_eq!(
        item.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );

    let short_lookback = Observation {
        evidence: PreviewEvidence {
            evaluated_ms: complete.evidence.evaluated_ms + 1,
            ..complete.evidence
        },
        ..complete
    };
    let rejected = published(short_lookback)?;
    let item = only_item(&rejected)?;
    prop_assert_eq!(
        item.outcome,
        Outcome::NotAssessed(UnknownReason::Evidence(NotAssessedReason::OutsideLookback,))
    );
    prop_assert_eq!(item.remediation, None);
    Ok(())
}

#[test]
fn public_consumer_withholds_deletion_advice_for_unbound_callers() -> TestResult {
    let fabricated = observation("caller-chosen-preview", expired(8 * DAY_MS, Some(4_500)));
    let claim = MonthlyQuoteClaim {
        amount: 4_500,
        currency: "USD",
        unit: "USD/month",
        subject: fabricated.subject,
        scope: "team-a/cluster-a",
    };
    let publication = published(Observation {
        monthly_quote: Some(claim),
        ..fabricated
    })?;
    let item = only_item(&publication)?;
    prop_assert_eq!(
        item.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    prop_assert_eq!(item.remediation, None);
    Ok(())
}

#[test]
fn public_consumer_marks_missing_cost_explicitly_unpriced() -> TestResult {
    let publication = published(observation("preview-a", expired(8 * DAY_MS, None)))?;
    let item = only_item(&publication)?;
    prop_assert_eq!(
        item.outcome,
        Outcome::Unpriced(UnpricedReason::MissingProvenMonthlyCost)
    );
    prop_assert_eq!(item.remediation, None);
    prop_assert!(
        !matches!(item.outcome, Outcome::Priced { .. }),
        "priced outcome must remain absent"
    );
    Ok(())
}

#[test]
fn public_consumer_marks_missing_required_evidence_not_assessed() -> TestResult {
    let base = expired(8 * DAY_MS, Some(4_500));
    let cases = [
        (
            PreviewEvidence {
                state: None,
                ..base
            },
            NotAssessedReason::MissingState,
        ),
        (
            PreviewEvidence {
                expired_at_ms: None,
                ..base
            },
            NotAssessedReason::MissingExpiry,
        ),
        (
            PreviewEvidence {
                protected: None,
                ..base
            },
            NotAssessedReason::MissingProtection,
        ),
    ];
    for (evidence, reason) in cases {
        let publication = published(observation("preview-a", evidence))?;
        let item = only_item(&publication)?;
        prop_assert_eq!(
            item.outcome,
            Outcome::NotAssessed(UnknownReason::Evidence(reason))
        );
        prop_assert_eq!(item.remediation, None);
    }
    Ok(())
}

#[test]
fn public_consumer_future_expiry_remains_below_threshold() -> TestResult {
    let evidence = PreviewEvidence {
        expired_at_ms: Some(2_000_000),
        evaluated_ms: 1_000_000,
        ..expired(0, Some(4_500))
    };
    let publication = published(observation("preview-a", evidence))?;
    let item = only_item(&publication)?;
    prop_assert_eq!(item.check_id, CheckId::ExpiredPreviewEnvironment);
    prop_assert_eq!(item.check_key(), CHECK_KEY);
    prop_assert_eq!(item.subject, "preview-a");
    prop_assert_eq!(item.dependency_scope, Some("team-a/cluster-a"));
    prop_assert_eq!(item.evidence, evidence);
    prop_assert_eq!(
        item.outcome,
        Outcome::BelowThreshold {
            expired_ms: -1_000_000
        }
    );
    prop_assert_eq!(item.remediation, None);
    Ok(())
}

#[test]
fn public_consumer_marks_missing_dependency_scope_not_assessed() -> TestResult {
    let valid = observation("preview-a", expired(8 * DAY_MS, Some(4_500)));
    let accepted = published(valid)?;
    prop_assert_eq!(
        only_item(&accepted)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    let rejected = Observation {
        dependency_scope: None,
        ..valid
    };
    let publication = published(rejected)?;
    let item = only_item(&publication)?;
    prop_assert_eq!(
        item.outcome,
        Outcome::NotAssessed(UnknownReason::MissingDependencyScope)
    );
    prop_assert_eq!(item.remediation, None);
    prop_assert!(
        !matches!(item.outcome, Outcome::Priced { .. }),
        "priced outcome must remain absent"
    );

    let empty_scope = Observation {
        dependency_scope: Some(""),
        ..valid
    };
    let empty_scope_publication = published(empty_scope)?;
    let empty_scope_item = only_item(&empty_scope_publication)?;
    prop_assert_eq!(empty_scope_item.dependency_scope, Some(""));
    prop_assert_eq!(
        empty_scope_item.outcome,
        Outcome::NotAssessed(UnknownReason::MissingDependencyScope)
    );
    prop_assert_eq!(empty_scope_item.remediation, None);
    prop_assert!(
        !matches!(empty_scope_item.outcome, Outcome::Priced { .. }),
        "priced outcome must remain absent"
    );

    let active_missing_scope = Observation {
        dependency_scope: None,
        evidence: PreviewEvidence {
            state: Some(PreviewState::Active),
            expired_at_ms: None,
            ..valid.evidence
        },
        ..valid
    };
    let no_match = published(active_missing_scope)?;
    prop_assert!(no_match.items().is_empty());
    Ok(())
}

#[test]
fn public_consumer_valid_then_rejected_active_then_recovered_never_stales() -> TestResult {
    let valid = observation("preview-a", expired(8 * DAY_MS, Some(4_500)));
    let accepted = published(valid)?;
    prop_assert_eq!(
        only_item(&accepted)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );

    let rejected = Observation {
        evidence: PreviewEvidence {
            expired_at_ms: None,
            ..valid.evidence
        },
        ..valid
    };
    let rejected_publication = published(rejected)?;
    let rejected_item = only_item(&rejected_publication)?;
    prop_assert_eq!(
        rejected_item.outcome,
        Outcome::NotAssessed(UnknownReason::Evidence(NotAssessedReason::MissingExpiry,))
    );
    prop_assert!(
        !matches!(rejected_item.outcome, Outcome::Priced { .. }),
        "priced outcome must remain absent"
    );

    let active = Observation {
        evidence: PreviewEvidence {
            state: Some(PreviewState::Active),
            ..valid.evidence
        },
        ..valid
    };
    prop_assert!(published(active)?.items().is_empty());

    let recovered = published(valid)?;
    let recovered_item = only_item(&recovered)?;
    prop_assert_eq!(recovered_item.evidence, valid.evidence);
    prop_assert_eq!(
        recovered_item.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    Ok(())
}

#[test]
fn public_consumer_rejects_conflicting_duplicates_without_partial_publication() -> TestResult {
    let valid = observation("preview-a", expired(8 * DAY_MS, Some(4_500)));
    let conflicting = Observation {
        evidence: PreviewEvidence {
            expired_at_ms: None,
            ..valid.evidence
        },
        ..valid
    };
    let other = observation("preview-b", expired(8 * DAY_MS, Some(2_000)));
    let result = publish(&[other, valid, conflicting]);
    let error = match result {
        Ok(_) => {
            return Err(proptest::test_runner::TestCaseError::fail(
                "conflicting evidence unexpectedly published",
            ));
        }
        Err(error) => error,
    };
    prop_assert_eq!(
        error,
        PublishError::ConflictingEvidence {
            check_id: CheckId::ExpiredPreviewEnvironment,
            subject: "preview-a",
        }
    );
    let reverse_result = publish(&[conflicting, valid, other]);
    prop_assert_eq!(reverse_result, Err(error));

    let recovered = published(valid)?;
    prop_assert_eq!(
        only_item(&recovered)?.outcome,
        Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
    );
    Ok(())
}

#[test]
fn public_consumer_keeps_same_local_subjects_in_distinct_scopes() -> TestResult {
    let evidence = expired(8 * DAY_MS, Some(4_500));
    let cluster_a = observation_in_scope("preview-a", "team-a/cluster-a", evidence);
    let cluster_b = observation_in_scope("preview-a", "team-a/cluster-b", evidence);
    let publication = published_batch(&[cluster_a, cluster_b, cluster_a])?;
    let reverse_publication = published_batch(&[cluster_b, cluster_a, cluster_b])?;

    prop_assert_eq!(publication.items().len(), 2);
    prop_assert_eq!(reverse_publication.items().len(), 2);
    prop_assert_eq!(
        reverse_publication
            .items()
            .iter()
            .map(|item| item.dependency_scope)
            .collect::<Vec<_>>(),
        vec![Some("team-a/cluster-b"), Some("team-a/cluster-a")]
    );
    prop_assert_eq!(
        publication
            .items()
            .iter()
            .map(|item| item.dependency_scope)
            .collect::<Vec<_>>(),
        vec![Some("team-a/cluster-a"), Some("team-a/cluster-b")]
    );
    for item in publication.items() {
        prop_assert_eq!(item.subject, "preview-a");
        prop_assert_eq!(item.evidence, evidence);
        prop_assert_eq!(
            item.outcome,
            Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
        );
    }
    Ok(())
}

#[test]
fn public_consumer_deduplicates_identical_evidence_per_subject_and_id() -> TestResult {
    let evidence = expired(8 * DAY_MS, Some(4_500));
    let first = observation("preview-a", evidence);
    let second = observation("preview-b", evidence);
    let publication = published_batch(&[first, first, second, second])?;
    prop_assert_eq!(publication.items().len(), 2);
    prop_assert_eq!(
        publication
            .items()
            .iter()
            .filter(|item| item.subject == "preview-a")
            .count(),
        1
    );
    prop_assert_eq!(
        publication
            .items()
            .iter()
            .filter(|item| item.subject == "preview-b")
            .count(),
        1
    );
    for item in publication.items() {
        prop_assert_eq!(item.check_key(), CHECK_KEY);
        prop_assert_eq!(item.evidence, evidence);
        prop_assert_eq!(
            item.outcome,
            Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
        );
    }
    Ok(())
}

#[test]
fn public_consumer_threshold_table_is_exact_on_either_side() -> TestResult {
    let cases = [
        (
            THRESHOLD_MS - 1,
            Outcome::BelowThreshold {
                expired_ms: i128::from(THRESHOLD_MS - 1),
            },
            None,
        ),
        (
            THRESHOLD_MS,
            Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote),
            None,
        ),
        (
            THRESHOLD_MS + 1,
            Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote),
            None,
        ),
    ];
    for (elapsed_ms, expected_outcome, expected_remediation) in cases {
        let publication = published(observation("preview-a", expired(elapsed_ms, Some(4_500))))?;
        let item = only_item(&publication)?;
        prop_assert_eq!(item.outcome, expected_outcome);
        prop_assert_eq!(item.remediation, expected_remediation);
    }
    Ok(())
}

#[test]
fn public_consumer_protection_blocks_cleanup_guidance_even_with_cost() -> TestResult {
    let evidence = PreviewEvidence {
        protected: Some(true),
        ..expired(8 * DAY_MS, Some(4_500))
    };
    let publication = published(observation("preview-a", evidence))?;
    let item = only_item(&publication)?;
    prop_assert_eq!(item.outcome, Outcome::Excluded);
    prop_assert_eq!(item.remediation, None);
    prop_assert!(
        !matches!(item.outcome, Outcome::Priced { .. }),
        "priced outcome must remain absent"
    );
    Ok(())
}
