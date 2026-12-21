use super::*;
use proptest::prelude::*;
use proptest::test_runner::{ProptestConfig, RngSeed};

const RATE: i128 = 2; // per GiB-month
const CHECKS: [CheckId; 2] = [CheckId::InventoryDestination, CheckId::AnalyticsExport];

fn evidence() -> HygieneEvidence {
    HygieneEvidence {
        successful_deliveries: Some(0),
        export_reads: Some(0),
        retained_gib: 30,
        lookback_days: 14,
        retention_lock: false,
    }
}

fn evidence_with_observation(check: CheckId, observed: Option<i128>) -> HygieneEvidence {
    match check {
        CheckId::InventoryDestination => HygieneEvidence {
            successful_deliveries: observed,
            export_reads: None,
            ..evidence()
        },
        CheckId::AnalyticsExport => HygieneEvidence {
            successful_deliveries: None,
            export_reads: observed,
            ..evidence()
        },
    }
}

fn evidence_for(check: CheckId) -> HygieneEvidence {
    evidence_with_observation(check, Some(0))
}

fn input_for(subject_key: [u8; 16], check: CheckId, evidence: HygieneEvidence) -> AssessmentInput {
    let dependency_scope = match check {
        CheckId::InventoryDestination => DependencyScope::InventoryDestination,
        CheckId::AnalyticsExport => DependencyScope::AnalyticsExport,
    };
    AssessmentInput {
        subject_key,
        kind: ResourceKind::S3Bucket,
        dependency_scope: Some(dependency_scope),
        evidence,
    }
}

fn published(consumed: Consumed) -> Option<CollectedResult> {
    match consumed {
        Consumed::Deduplicated { result, .. } => Some(result),
        Consumed::Conflict { .. } | Consumed::Absent => None,
    }
}

// ---- valid: each ID prices only its own signal ----

#[test]
fn inventory_destination_priced_when_no_deliveries() {
    let c = classify(CheckId::InventoryDestination, evidence(), Some(RATE), 10);
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 60
        }
    );
}

#[test]
fn analytics_export_priced_when_no_reads() {
    let c = classify(CheckId::AnalyticsExport, evidence(), Some(RATE), 10);
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 60
        }
    );
}

// ---- invalid: missing field / window, then recovery ----

#[test]
fn missing_observation_is_not_assessed_not_zero() {
    let e = HygieneEvidence {
        successful_deliveries: None,
        export_reads: Some(0),
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 10),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let e = HygieneEvidence {
        successful_deliveries: Some(0),
        export_reads: None,
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::AnalyticsExport, e, Some(RATE), 10),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn zero_window_is_missing_observation_window() {
    let e = HygieneEvidence {
        lookback_days: 0,
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 10),
        Classification::NotAssessed(NotAssessedReason::MissingObservationWindow)
    );
}

#[test]
fn rejected_input_is_not_assessed_then_recovery_prices() {
    let e = HygieneEvidence {
        retained_gib: -1,
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 10),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    // The same subject with a corrected quantity prices normally.
    let e = HygieneEvidence {
        retained_gib: 5,
        ..e
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 10),
        Classification::Priced {
            monthly_savings: 10
        }
    );
}

#[test]
fn checked_multiply_overflow_is_not_assessed() {
    let e = HygieneEvidence {
        retained_gib: i128::MAX,
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(2), 10),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn unresolved_rate_is_unknown_never_zero() {
    let c = classify(CheckId::InventoryDestination, evidence(), None, 10);
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn negative_rate_is_invalid_quantity() {
    assert_eq!(
        classify(CheckId::InventoryDestination, evidence(), Some(-RATE), 10),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

// ---- threshold exactness on both sides ----

#[test]
fn threshold_exactly_at_flags() {
    // 30 GiB × 2 = 60 == threshold 60.
    assert_eq!(
        classify(CheckId::InventoryDestination, evidence(), Some(RATE), 60),
        Classification::Priced {
            monthly_savings: 60
        }
    );
}

#[test]
fn threshold_one_above_does_not_flag() {
    assert_eq!(
        classify(CheckId::InventoryDestination, evidence(), Some(RATE), 61),
        Classification::BelowThreshold {
            monthly_savings: 60
        }
    );
}

// ---- protection and active signals block cleanup guidance ----

#[test]
fn protected_subject_is_never_priced() {
    let subject = [10u8; 16];
    for check in CHECKS {
        let input = input_for(
            subject,
            check,
            HygieneEvidence {
                retention_lock: true,
                ..evidence_for(check)
            },
        );
        let result = assess_with_rate(check, input, Some(RATE));
        let expected = Classification::NotEligible(NotEligibleReason::Protected);
        assert_eq!(result.classification(), expected);
        assert_eq!(
            published(consume(&[result], subject, check)).map(|result| result.classification()),
            Some(expected)
        );
    }
}

#[test]
fn active_signal_is_not_eligible() {
    let e = HygieneEvidence {
        successful_deliveries: Some(3),
        export_reads: Some(7),
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 10),
        Classification::NotEligible(NotEligibleReason::Active)
    );
    assert_eq!(
        classify(CheckId::AnalyticsExport, e, Some(RATE), 10),
        Classification::NotEligible(NotEligibleReason::Active)
    );
}

// ---- isolation: a check never prices on the other check's signal ----

#[test]
fn destination_check_ignores_export_signal() {
    let e = HygieneEvidence {
        successful_deliveries: None,
        export_reads: Some(0),
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 10),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

// ---- duplicate evidence: one classification per subject and ID ----

#[test]
fn sibling_active_signal_does_not_activate_other_check() {
    let subject = [6u8; 16];
    let inventory_evidence = HygieneEvidence {
        successful_deliveries: Some(0),
        export_reads: Some(3),
        ..evidence()
    };
    let analytics_evidence = HygieneEvidence {
        successful_deliveries: Some(3),
        export_reads: Some(0),
        ..evidence()
    };
    for (check, input) in [
        (
            CheckId::InventoryDestination,
            input_for(subject, CheckId::InventoryDestination, inventory_evidence),
        ),
        (
            CheckId::AnalyticsExport,
            input_for(subject, CheckId::AnalyticsExport, analytics_evidence),
        ),
    ] {
        let result = assess_with_rate(check, input, Some(RATE));
        assert_eq!(
            result.classification(),
            Classification::Priced {
                monthly_savings: 60
            }
        );
        assert_eq!(
            published(consume(&[result], subject, check)).map(|result| result.classification()),
            Some(Classification::Priced {
                monthly_savings: 60
            })
        );
    }
}

#[test]
fn duplicate_evidence_is_idempotent() {
    let e = evidence();
    let first = classify(CheckId::AnalyticsExport, e, Some(RATE), 10);
    let second = classify(CheckId::AnalyticsExport, e, Some(RATE), 10);
    assert_eq!(first, second);
}

#[test]
fn negative_observation_count_is_invalid_quantity() {
    let e = HygieneEvidence {
        successful_deliveries: Some(-1),
        export_reads: Some(0),
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 10),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let e = HygieneEvidence {
        successful_deliveries: Some(0),
        export_reads: Some(-1),
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::AnalyticsExport, e, Some(RATE), 10),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn negative_threshold_is_invalid_quantity() {
    assert_eq!(
        classify(CheckId::InventoryDestination, evidence(), Some(RATE), -1),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn zero_retained_storage_is_never_a_savings_claim() {
    let e = HygieneEvidence {
        retained_gib: 0,
        ..evidence()
    };
    assert_eq!(
        classify(CheckId::InventoryDestination, e, Some(RATE), 0),
        Classification::BelowThreshold { monthly_savings: 0 }
    );
}

#[test]
fn consumer_deduplicates_and_rejects_conflicts_without_first_wins() {
    let subject = [7u8; 16];
    for check in CHECKS {
        let priced = assess_with_rate(
            check,
            input_for(subject, check, evidence_for(check)),
            Some(RATE),
        );
        assert_eq!(
            consume(&[priced, priced, priced], subject, check),
            Consumed::Deduplicated {
                result: priced,
                duplicates: 2
            }
        );

        // Changing only the other ID's observation preserves this ID's
        // classification, but the bound evidence still conflicts.
        let changed_evidence = match check {
            CheckId::InventoryDestination => HygieneEvidence {
                export_reads: Some(0),
                ..evidence_for(check)
            },
            CheckId::AnalyticsExport => HygieneEvidence {
                successful_deliveries: Some(0),
                ..evidence_for(check)
            },
        };
        let changed = assess_with_rate(
            check,
            input_for(subject, check, changed_evidence),
            Some(RATE),
        );
        assert_eq!(priced.classification(), changed.classification());
        assert_eq!(
            consume(&[priced, changed], subject, check),
            Consumed::Conflict { count: 2 }
        );

        let other = assess_with_rate(
            check,
            input_for([9u8; 16], check, evidence_for(check)),
            Some(RATE),
        );
        assert_eq!(consume(&[other], subject, check), Consumed::Absent);
    }
}

#[test]
fn no_rate_public_assessment_consumes_each_id_as_unknown() {
    let subject = [10u8; 16];
    let batch = CHECKS.map(|check| assess(check, input_for(subject, check, evidence_for(check))));
    for (check, result) in CHECKS.into_iter().zip(batch) {
        let unknown = Classification::NotAssessed(NotAssessedReason::MissingRate);
        assert_eq!(result.subject_key(), subject);
        assert_eq!(result.check(), check);
        assert_eq!(result.id(), check.as_str());
        assert_eq!(result.evidence(), evidence_for(check));
        assert_eq!(result.rate_per_gib_month(), None);
        assert_eq!(result.classification(), unknown);
        assert_eq!(published(consume(&batch, subject, check)), Some(result));
        assert_eq!(
            consume(&[result], subject, other_check(check)),
            Consumed::Absent
        );
    }
}

#[test]
fn public_assess_and_consume_reject_then_recover_without_stale_results() {
    let subject = [14u8; 16];
    for check in CHECKS {
        let valid_input = input_for(subject, check, evidence_for(check));
        let valid = assess(check, valid_input);
        let active_input = input_for(subject, check, evidence_with_observation(check, Some(1)));
        let rejected = assess(check, active_input);
        let active = Classification::NotEligible(NotEligibleReason::Active);
        assert_eq!(
            valid.classification(),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
        assert_eq!(rejected.classification(), active);
        assert_eq!(
            consume(&[valid, rejected], subject, check),
            Consumed::Conflict { count: 2 }
        );
        assert_eq!(
            published(consume(&[rejected], subject, check))
                .map(|result| result.classification()),
            Some(active)
        );

        let recovered = assess(check, valid_input);
        assert_eq!(recovered, valid);
        assert_eq!(published(consume(&[recovered], subject, check)), Some(recovered));
    }
}

fn other_check(check: CheckId) -> CheckId {
    match check {
        CheckId::InventoryDestination => CheckId::AnalyticsExport,
        CheckId::AnalyticsExport => CheckId::InventoryDestination,
    }
}

#[test]
fn public_assess_no_rate_keeps_each_check_and_evidence_through_consume() {
    let subject = [10u8; 16];
    let results = CHECKS.map(|check| assess(check, input_for(subject, check, evidence_for(check))));
    for check in CHECKS {
        let result = published(consume(&results, subject, check));
        assert_eq!(result.map(|result| result.subject_key()), Some(subject));
        assert_eq!(result.map(|result| result.check()), Some(check));
        assert_eq!(result.map(|result| result.id()), Some(check.as_str()));
        assert_eq!(result.map(|result| result.evidence()), Some(evidence_for(check)));
        assert_eq!(result.map(|result| result.rate_per_gib_month()), Some(None));
        assert_eq!(
            result.map(|result| result.classification()),
            Some(Classification::NotAssessed(NotAssessedReason::MissingRate))
        );
    }
}

#[test]
fn public_assess_adverse_result_after_success_conflicts_and_recovers_by_consuming_alone() {
    let subject = [11u8; 16];
    for check in CHECKS {
        let valid = assess(check, input_for(subject, check, evidence_for(check)));
        let active = assess(
            check,
            input_for(subject, check, evidence_with_observation(check, Some(1))),
        );
        assert_eq!(active.check(), check);
        assert_eq!(active.id(), check.as_str());
        assert_eq!(active.evidence(), evidence_with_observation(check, Some(1)));
        assert_eq!(
            active.classification(),
            Classification::NotEligible(NotEligibleReason::Active)
        );
        assert_eq!(
            consume(&[valid, active], subject, check),
            Consumed::Conflict { count: 2 }
        );
        assert_eq!(published(consume(&[active], subject, check)), Some(active));
        let recovered = assess(check, input_for(subject, check, evidence_for(check)));
        assert_eq!(recovered, valid);
        assert_eq!(published(consume(&[recovered], subject, check)), Some(recovered));
    }
}

#[test]
fn public_assessment_preserves_each_id_through_the_consumer() {
    let subject = [11u8; 16];
    let batch = CHECKS.map(|check| {
        assess_with_rate(
            check,
            input_for(subject, check, evidence_for(check)),
            Some(RATE),
        )
    });
    for (check, result) in CHECKS.into_iter().zip(batch) {
        assert_eq!(result.subject_key(), subject);
        assert_eq!(result.check(), check);
        assert_eq!(result.id(), check.as_str());
        assert_eq!(result.evidence(), evidence_for(check));
        assert_eq!(result.rate_per_gib_month(), Some(RATE));
        assert_eq!(
            result.classification(),
            Classification::Priced {
                monthly_savings: 60
            }
        );
        assert_eq!(result.policy().id, check);
        assert_eq!(result.policy().eligible_kind, ResourceKind::S3Bucket);
        assert_eq!(result.policy().threshold_monthly_savings, 10);
        assert_eq!(result.policy().lookback_days, 14);
        assert_eq!(
            result.policy().signal,
            match check {
                CheckId::InventoryDestination => HygieneSignal::SuccessfulDeliveries,
                CheckId::AnalyticsExport => HygieneSignal::ExportReads,
            }
        );
        assert!(!result.policy().aws_source.is_empty());
        assert!(!result.policy().units.is_empty());
        assert!(!result.policy().exclusions.is_empty());
        assert!(!result.policy().remediation.is_empty());
        assert_eq!(published(consume(&batch, subject, check)), Some(result));
        let other = match check {
            CheckId::InventoryDestination => CheckId::AnalyticsExport,
            CheckId::AnalyticsExport => CheckId::InventoryDestination,
        };
        assert_eq!(consume(&[result], subject, other), Consumed::Absent);
    }
}

#[test]
fn public_adverse_cases_never_reuse_a_prior_success() {
    let subject = [12u8; 16];
    for check in CHECKS {
        let valid_input = input_for(subject, check, evidence_for(check));
        let valid = assess_with_rate(check, valid_input, Some(RATE));
        assert_eq!(
            valid.classification(),
            Classification::Priced {
                monthly_savings: 60
            }
        );
        let adverse = [
            (
                input_for(subject, check, evidence_with_observation(check, None)),
                Some(RATE),
                NotAssessedReason::MissingObservation,
            ),
            (
                AssessmentInput {
                    evidence: HygieneEvidence {
                        lookback_days: 0,
                        ..evidence_for(check)
                    },
                    ..valid_input
                },
                Some(RATE),
                NotAssessedReason::MissingObservationWindow,
            ),
            (
                AssessmentInput {
                    dependency_scope: None,
                    ..valid_input
                },
                Some(RATE),
                NotAssessedReason::MissingDependencyScope,
            ),
            (valid_input, None, NotAssessedReason::MissingRate),
        ];
        for (input, rate, reason) in adverse {
            let rejected = assess_with_rate(check, input, rate);
            let unknown = Classification::NotAssessed(reason);
            assert_eq!(rejected.classification(), unknown);
            assert_eq!(
                consume(&[valid, rejected], subject, check),
                Consumed::Conflict { count: 2 }
            );
            assert_eq!(
                published(consume(&[rejected], subject, check))
                    .map(|result| result.classification()),
                Some(unknown)
            );

            let recovered = assess_with_rate(check, valid_input, Some(RATE));
            assert_eq!(
                consume(&[rejected, recovered], subject, check),
                Consumed::Conflict { count: 2 }
            );
            assert_eq!(
                published(consume(&[recovered], subject, check))
                    .map(|result| result.classification()),
                Some(Classification::Priced {
                    monthly_savings: 60
                })
            );
        }
    }
}

#[test]
fn public_adverse_cases_are_unknown_for_each_id() {
    let subject = [15u8; 16];
    for check in CHECKS {
        let valid_input = input_for(subject, check, evidence_for(check));
        let valid = assess_with_rate(check, valid_input, Some(RATE));
        let active = assess_with_rate(
            check,
            input_for(subject, check, evidence_with_observation(check, Some(1))),
            Some(RATE),
        );
        let not_eligible = Classification::NotEligible(NotEligibleReason::Active);
        assert_eq!(active.classification(), not_eligible);
        assert_eq!(
            consume(&[valid, active], subject, check),
            Consumed::Conflict { count: 2 }
        );
        assert_eq!(
            published(consume(&[active], subject, check)).map(|result| result.classification()),
            Some(not_eligible)
        );

        let recovered = assess_with_rate(check, valid_input, Some(RATE));
        assert_eq!(
            consume(&[active, recovered], subject, check),
            Consumed::Conflict { count: 2 }
        );
        assert_eq!(
            published(consume(&[recovered], subject, check)).map(|result| result.classification()),
            Some(Classification::Priced {
                monthly_savings: 60
            })
        );
    }
}

#[test]
fn public_scope_kind_window_and_rate_are_explicit() {
    let subject = [13u8; 16];
    let check = CheckId::AnalyticsExport;
    let base = input_for(subject, check, evidence());
    assert_eq!(
        assess_with_rate(
            check,
            AssessmentInput {
                kind: ResourceKind::Other,
                ..base
            },
            Some(RATE)
        )
        .classification(),
        Classification::NotEligible(NotEligibleReason::UnsupportedKind)
    );
    assert_eq!(
        assess_with_rate(
            check,
            AssessmentInput {
                dependency_scope: Some(DependencyScope::InventoryDestination),
                ..base
            },
            Some(RATE)
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::DependencyScopeMismatch)
    );
    assert_eq!(
        assess_with_rate(
            check,
            AssessmentInput {
                evidence: HygieneEvidence {
                    lookback_days: 13,
                    ..evidence()
                },
                ..base
            },
            Some(RATE)
        )
        .classification(),
        Classification::NotAssessed(NotAssessedReason::ObservationWindowMismatch)
    );
    assert_eq!(
        assess_with_rate(check, base, None).classification(),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn public_threshold_is_exact_on_either_side() {
    let subject = [14u8; 16];
    for check in CHECKS {
        for (retained_gib, expected) in [
            (9, Classification::BelowThreshold { monthly_savings: 9 }),
            (
                10,
                Classification::Priced {
                    monthly_savings: 10,
                },
            ),
            (
                11,
                Classification::Priced {
                    monthly_savings: 11,
                },
            ),
        ] {
            let input = input_for(
                subject,
                check,
                HygieneEvidence {
                    retained_gib,
                    ..evidence_for(check)
                },
            );
            let result = assess_with_rate(check, input, Some(1));
            assert_eq!(result.classification(), expected);
            assert_eq!(
                published(consume(&[result], subject, check)).map(|result| result.classification()),
                Some(expected)
            );
        }
    }
}

#[test]
fn classification_matches_production_witnesses() {
    // The Verus contract is attached to this same production function;
    // specs/verus/proofAiws307.rs calls it rather than a shadow model.
    let cases: &[(bool, HygieneEvidence, Option<i128>, i128, Classification)] = &[
        (
            true,
            evidence(),
            Some(RATE),
            10,
            Classification::Priced {
                monthly_savings: 60,
            },
        ),
        (
            false,
            evidence(),
            Some(RATE),
            10,
            Classification::Priced {
                monthly_savings: 60,
            },
        ),
        (
            false,
            HygieneEvidence {
                export_reads: None,
                ..evidence()
            },
            Some(RATE),
            10,
            Classification::NotAssessed(NotAssessedReason::MissingObservation),
        ),
        (
            true,
            HygieneEvidence {
                lookback_days: 0,
                ..evidence()
            },
            Some(RATE),
            10,
            Classification::NotAssessed(NotAssessedReason::MissingObservationWindow),
        ),
        (
            true,
            HygieneEvidence {
                retention_lock: true,
                ..evidence()
            },
            Some(RATE),
            10,
            Classification::NotEligible(NotEligibleReason::Protected),
        ),
        (
            true,
            evidence(),
            Some(RATE),
            60,
            Classification::Priced {
                monthly_savings: 60,
            },
        ),
        (
            true,
            evidence(),
            Some(RATE),
            61,
            Classification::BelowThreshold {
                monthly_savings: 60,
            },
        ),
        (
            true,
            evidence(),
            Some(RATE),
            -1,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        ),
        (
            true,
            HygieneEvidence {
                retained_gib: 0,
                ..evidence()
            },
            Some(RATE),
            0,
            Classification::BelowThreshold { monthly_savings: 0 },
        ),
    ];
    for &(is_destination, ev, rate, threshold, expected) in cases {
        let check = if is_destination {
            CheckId::InventoryDestination
        } else {
            CheckId::AnalyticsExport
        };
        assert_eq!(classify(check, ev, rate, threshold), expected);
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(307),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_assess_uses_only_the_selected_policy_signal(
        analytics_export in any::<bool>(),
        own_signal in prop::option::of(0i128..=9),
    ) {
        let check = if analytics_export {
            CheckId::AnalyticsExport
        } else {
            CheckId::InventoryDestination
        };
        let other_check = if analytics_export {
            CheckId::InventoryDestination
        } else {
            CheckId::AnalyticsExport
        };
        let subject = [73; 16];
        let expected = match own_signal {
            None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            Some(0) => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(_) => Classification::NotEligible(NotEligibleReason::Active),
        };

        for sibling_signal in [None, Some(9)] {
            let mut ev = evidence();
            match check {
                CheckId::InventoryDestination => {
                    ev.successful_deliveries = own_signal;
                    ev.export_reads = sibling_signal;
                }
                CheckId::AnalyticsExport => {
                    ev.successful_deliveries = sibling_signal;
                    ev.export_reads = own_signal;
                }
            }
            let input = input_for(subject, check, ev);
            let result = assess(check, input);
            assert_eq!(result.subject_key(), subject);
            assert_eq!(result.check(), check);
            assert_eq!(result.id(), check.as_str());
            assert_eq!(result.evidence(), input.evidence);
            assert_eq!(result.classification(), expected);
            assert_eq!(published(consume(&[result], subject, check)), Some(result));
            assert_eq!(consume(&[result], subject, other_check), Consumed::Absent);
        }
    }
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::InventoryDestination.as_str(),
        "ws307.s3_inventory_destination_empty"
    );
    assert_eq!(
        CheckId::AnalyticsExport.as_str(),
        "ws307.s3_analytics_export_unconsumed"
    );
}
