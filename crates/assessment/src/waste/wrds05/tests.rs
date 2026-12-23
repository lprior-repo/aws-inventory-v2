use super::*;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

#[test]
fn bounded_policy_property_matches_independent_oracle_and_fails_closed() {
    let config = ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(0x5752_4453_3035),
        ..ProptestConfig::default()
    };
    proptest!(config, |(
        storage in any::<bool>(),
        quantity_seed in 0u16..=1000,
        unit_rate in 0u16..=100,
        threshold_edge in 0u8..=2,
        adverse_case in 0u8..=4,
    )| {
        let quantity_seed = i128::from(quantity_seed);
        let unit_rate = i128::from(unit_rate);
        let check = if storage {
            CheckId::UnderusedStorage
        } else {
            CheckId::ExcessThroughput
        };
        let (evidence, unthresholded_savings, public_id) = if storage {
            let allocated = (quantity_seed + 121).max(1000);
            let peak_gib = quantity_seed % (MAXIMUM_STORAGE_USED_GIB + 1);
            let target_gib = (peak_gib + DOWNSIZE_HEADROOM_GIB)
                .max(MINIMUM_DOWNSIZE_GIB);
            let savings = (allocated - target_gib) * unit_rate;
            (
                general_db(allocated, Some(peak_gib)),
                savings,
                "wrds05.underused_storage",
            )
        } else {
            let provisioned = 1000;
            let observed = quantity_seed % (MAXIMUM_THROUGHPUT_USE_UNITS + 1);
            let savings = (provisioned - observed) * unit_rate;
            (
                DbEvidence {
                    observed_peak_throughput_mbps: Some(observed),
                    ..throughput_db(1000, Some(provisioned))
                },
                savings,
                "wrds05.excess_throughput",
            )
        };
        let threshold = match threshold_edge {
            0 => unthresholded_savings - 1,
            1 => unthresholded_savings,
            _ => unthresholded_savings + 1,
        };
        let short_lookback = REQUIRED_LOOKBACK_HOURS - 1;
        let active_throughput = MAXIMUM_THROUGHPUT_USE_UNITS + 1;
        let evidence = match (check, adverse_case) {
            (CheckId::ExcessThroughput, 1) => DbEvidence {
                observed_peak_throughput_mbps: None,
                ..evidence
            },
            (CheckId::UnderusedStorage, 1) => DbEvidence {
                observed_peak_used_gib: None,
                ..evidence
            },
            (_, 2) => DbEvidence {
                lookback_hours: Some(short_lookback),
                ..evidence
            },
            (_, 3) => DbEvidence {
                dependency_scope_proven: false,
                ..evidence
            },
            (CheckId::ExcessThroughput, 4) => DbEvidence {
                observed_peak_throughput_mbps: Some(active_throughput),
                ..evidence
            },
            (CheckId::UnderusedStorage, 4) => DbEvidence {
                observed_peak_used_gib: Some(MAXIMUM_STORAGE_USED_GIB + 1),
                ..evidence
            },
            _ => evidence,
        };
        let input = AssessmentInput {
            rates: Rates {
                storage_per_gib_month: Some(unit_rate),
                throughput_per_mbps_month: Some(unit_rate),
                ..rates()
            },
            savings_threshold: threshold,
            ..input(23, check, evidence)
        };
        let expected = match adverse_case {
            1 if check == CheckId::ExcessThroughput => Classification::NotAssessed(
                NotAssessedReason::MissingThroughputObservation,
            ),
            1 => Classification::NotAssessed(NotAssessedReason::MissingObservation),
            2 => Classification::NotAssessed(NotAssessedReason::InsufficientLookback),
            3 => Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
            4 => Classification::NotEligible,
            _ if unthresholded_savings > 0 && unthresholded_savings >= threshold => {
                Classification::Priced { monthly_savings: unthresholded_savings }
            }
            _ => Classification::BelowThreshold { delta: unthresholded_savings },
        };
        let rows = assess_batch(&[input]);
        prop_assert_eq!(rows.len(), 1, "each input produces one deduplicated assessment row");
        prop_assert_eq!(rows.first().map(|row| row.check().as_str()), Some(public_id), "assessment preserves the public check identifier");
        prop_assert_eq!(rows.first().map(|row| row.classification()), Some(expected), "assessment follows the supplied evidence and threshold");

        let duplicate_threshold = threshold + 1;
        let contradictory = AssessmentInput {
            savings_threshold: duplicate_threshold,
            ..input
        };
        let duplicate_rows = assess_batch(&[input, contradictory, input]);
        prop_assert_eq!(duplicate_rows.len(), 1, "conflicting duplicate evidence produces one row");
        prop_assert_eq!(
            duplicate_rows.first().map(|row| row.check().as_str()),
            Some(public_id),
            "duplicate handling preserves the public check identifier",
        );
        prop_assert_eq!(
            duplicate_rows.first().map(|row| row.classification()),
            Some(Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)),
            "contradictory evidence is not priced",
        );
    });
}

const THRESHOLD: i128 = 100;

fn throughput_db(allocated: i128, mbps: Option<i128>) -> DbEvidence {
    DbEvidence {
        db_kind: DbKind::ProvisionedThroughput,
        allocated_gib: allocated,
        provisioned_throughput_mbps: mbps,
        observed_peak_throughput_mbps: Some(MAXIMUM_THROUGHPUT_USE_UNITS),
        observed_peak_used_gib: None,
        storage_constraints_clear: true,
        dependency_scope_proven: true,
        lookback_hours: Some(744),
    }
}

fn general_db(allocated: i128, peak: Option<i128>) -> DbEvidence {
    DbEvidence {
        db_kind: DbKind::GeneralPurpose,
        allocated_gib: allocated,
        provisioned_throughput_mbps: None,
        observed_peak_throughput_mbps: None,
        observed_peak_used_gib: peak,
        storage_constraints_clear: true,
        dependency_scope_proven: true,
        lookback_hours: Some(744),
    }
}

fn rates() -> Rates {
    Rates::fully_proven()
}

fn input(subject: u8, check: CheckId, evidence: DbEvidence) -> AssessmentInput {
    AssessmentInput {
        subject: [subject; 32],
        check,
        evidence,
        rates: rates(),
        savings_threshold: THRESHOLD,
        cleanup_guards: CleanupGuards::default(),
    }
}

#[test]
fn excess_throughput_priced_when_delta_meets_threshold() {
    let evidence = DbEvidence {
        observed_peak_throughput_mbps: Some(250),
        ..throughput_db(1000, Some(1000))
    };
    assert_eq!(evidence.observed_peak_throughput_mbps, Some(250));
    let rows = assess_batch(&[input(1, CheckId::ExcessThroughput, evidence)]);
    let [row] = rows.as_slice() else {
        assert_eq!(rows.len(), 1);
        return;
    };
    assert_eq!(row.subject(), &[1; 32]);
    assert_eq!(row.check(), CheckId::ExcessThroughput);
    assert_eq!(row.evidence(), evidence);
    assert_eq!(row.rates(), rates());
    assert_eq!(
        row.classification(),
        Classification::Priced {
            monthly_savings: 1500,
        }
    );
    assert_eq!(
        classify(CheckId::UnderusedStorage, evidence, rates(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn underused_storage_priced_when_delta_meets_threshold() {
    let evidence = general_db(1000, Some(MAXIMUM_STORAGE_USED_GIB));
    let rows = assess_batch(&[input(2, CheckId::UnderusedStorage, evidence)]);
    let [row] = rows.as_slice() else {
        assert_eq!(rows.len(), 1);
        return;
    };
    assert_eq!(row.subject(), &[2; 32]);
    assert_eq!(row.check(), CheckId::UnderusedStorage);
    assert_eq!(row.evidence(), evidence);
    assert_eq!(row.rates(), rates());
    assert_eq!(
        row.classification(),
        Classification::Priced {
            monthly_savings: 780,
        }
    );
    assert_eq!(
        classify(CheckId::ExcessThroughput, evidence, rates(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn general_purpose_db_is_not_eligible_for_throughput_check() {
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            general_db(1000, Some(200)),
            rates(),
            THRESHOLD,
        ),
        Classification::NotEligible
    );
}

#[test]
fn throughput_db_is_not_eligible_for_storage_check() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            throughput_db(1000, Some(1000)),
            rates(),
            THRESHOLD,
        ),
        Classification::NotEligible
    );
}

#[test]
fn small_storage_is_not_eligible_for_downsize_check() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(50, Some(1)),
            rates(),
            THRESHOLD,
        ),
        Classification::NotEligible
    );
}

#[test]
fn lookback_minimum_is_inclusive() {
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            DbEvidence {
                lookback_hours: Some(REQUIRED_LOOKBACK_HOURS - 1),
                ..DbEvidence {
                    observed_peak_throughput_mbps: Some(250),
                    ..throughput_db(1000, Some(1000))
                }
            },
            rates(),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    );
    let exact = DbEvidence {
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
        observed_peak_throughput_mbps: Some(250),
        ..throughput_db(1000, Some(1000))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, exact, rates(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 1500,
        }
    );
}

#[test]
fn throughput_without_observed_usage_is_not_assessed() {
    let no_use = DbEvidence {
        observed_peak_throughput_mbps: None,
        ..throughput_db(1000, Some(1000))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, no_use, rates(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation)
    );
}

#[test]
fn throughput_usage_over_provisioned_capacity_is_not_eligible() {
    let over = DbEvidence {
        observed_peak_throughput_mbps: Some(1001),
        ..throughput_db(1000, Some(1000))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, over, rates(), 0),
        Classification::NotEligible
    );
}

#[test]
fn throughput_contract_boundary_and_nonmatching_provisioning() {
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            DbEvidence { observed_peak_throughput_mbps: Some(250), ..throughput_db(1000, Some(1000)) },
            rates(),
            THRESHOLD,
        ),
        Classification::Priced { monthly_savings: 1500 }
    );
    for (provisioned, observed) in [(1000, 251), (999, 250), (1001, 250)] {
        let evidence = DbEvidence {
            observed_peak_throughput_mbps: Some(observed),
            ..throughput_db(1000, Some(provisioned))
        };
        assert_eq!(
            classify(CheckId::ExcessThroughput, evidence, rates(), 0),
            Classification::NotEligible
        );
    }
}

#[test]
fn missing_scope_or_incomplete_lookback_is_unknown() {
    let incomplete_throughput = DbEvidence {
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS - 1),
        observed_peak_throughput_mbps: Some(250),
        ..throughput_db(1000, Some(1000))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, incomplete_throughput, rates(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    );
    let incomplete_storage = DbEvidence {
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS - 1),
        ..general_db(1000, Some(200))
    };
    assert_eq!(
        classify(CheckId::UnderusedStorage, incomplete_storage, rates(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
    );
    for (check, evidence) in [
        (CheckId::ExcessThroughput, throughput_db(1000, Some(1000))),
        (CheckId::UnderusedStorage, general_db(1000, Some(5))),
    ] {
        let no_scope = DbEvidence {
            dependency_scope_proven: false,
            ..evidence
        };
        assert_eq!(
            classify(check, no_scope, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        let short = DbEvidence {
            lookback_hours: Some(719),
            ..evidence
        };
        assert_eq!(
            classify(check, short, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        );
    }
}

#[test]
fn active_counterexample_does_not_match_either_id() {
    for (check, evidence) in [
        (
            CheckId::ExcessThroughput,
            DbEvidence {
                observed_peak_throughput_mbps: Some(251),
                ..throughput_db(1000, Some(1000))
            },
        ),
        (CheckId::UnderusedStorage, DbEvidence { storage_constraints_clear: false, ..general_db(1000, Some(200)) }),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), 0),
            Classification::NotEligible
        );
    }
}

#[test]
fn storage_signal_requires_clear_constraints_and_at_most_200_gib() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            DbEvidence { storage_constraints_clear: false, ..general_db(1000, Some(200)) },
            rates(),
            1,
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, None),
            rates(),
            1,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(201)),
            rates(),
            1,
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(200)),
            rates(),
            1,
        ),
        Classification::Priced { monthly_savings: 780 }
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(201)),
            rates(),
            1,
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, None),
            rates(),
            1,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    let over_allocated = DbEvidence {
        allocated_gib: 1001,
        ..general_db(1001, Some(200))
    };
    assert!(matches!(
        classify(CheckId::UnderusedStorage, over_allocated, rates(), 1),
        Classification::Priced { .. }
    ));
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(200)),
            rates(),
            1,
        ),
        Classification::Priced { monthly_savings: 780 }
    );
}

#[test]
fn throughput_without_provisioned_quantity_is_not_assessed() {
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            throughput_db(1000, None),
            rates(),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProvisionedThroughput)
    );
}

#[test]
fn missing_lookback_is_not_assessed_for_both_checks() {
    for (check, evidence) in [
        (CheckId::ExcessThroughput, throughput_db(1000, Some(1000))),
        (CheckId::UnderusedStorage, general_db(1000, Some(5))),
    ] {
        let no_interval = DbEvidence {
            lookback_hours: None,
            ..evidence
        };
        assert_eq!(
            classify(check, no_interval, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
    }
}

#[test]
fn missing_observation_is_not_assessed() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, None),
            rates(),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
}

#[test]
fn missing_rate_is_not_assessed_not_priced() {
    let throughput_rate = Rates {
        throughput_per_mbps_month: None,
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(1000)),
            throughput_rate,
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingThroughputRate)
    );
    let storage_rate = Rates {
        storage_per_gib_month: None,
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(200)),
            storage_rate,
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingStorageRate)
    );
}

#[test]
fn negative_rate_is_unknown() {
    let invalid = Rates {
        storage_per_gib_month: Some(-1),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(200)),
            invalid,
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn negative_rate_is_invalid_not_savings() {
    let throughput_rate = Rates {
        throughput_per_mbps_month: Some(-2),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(1000)),
            throughput_rate,
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let storage_rate = Rates {
        storage_per_gib_month: Some(-1),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(200)),
            storage_rate,
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn unrelated_rate_does_not_block_the_other_id() {
    let invalid_storage = Rates {
        storage_per_gib_month: Some(-1),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(1000)),
            invalid_storage,
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 1500,
        }
    );
    let invalid_throughput = Rates {
        throughput_per_mbps_month: Some(-2),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(1000, Some(200)),
            invalid_throughput,
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 780,
        }
    );
}

#[test]
fn negative_quantities_are_invalid() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(-5, Some(5)),
            rates(),
            THRESHOLD,
        ),
        Classification::NotEligible
    );
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(-1)),
            rates(),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(100, Some(101)),
            rates(),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    for (check, evidence) in [
        (CheckId::ExcessThroughput, throughput_db(1000, Some(1000))),
        (CheckId::UnderusedStorage, general_db(1000, Some(5))),
    ] {
        let negative_hours = DbEvidence {
            lookback_hours: Some(-1),
            ..evidence
        };
        assert_eq!(
            classify(check, negative_hours, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            DbEvidence { observed_peak_throughput_mbps: Some(0), ..throughput_db(i128::MAX, Some(i128::MAX)) },
            Rates {
                throughput_per_mbps_month: Some(i128::MAX),
                ..rates()
            },
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(i128::MAX, Some(200)),
            Rates {
                storage_per_gib_month: Some(i128::MAX),
                ..rates()
            },
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn threshold_exact_equality_flags() {
    for (check, evidence, threshold, savings) in [
        (CheckId::ExcessThroughput, DbEvidence { observed_peak_throughput_mbps: Some(250), ..throughput_db(1000, Some(1000)) }, 1500, 1500),
        (CheckId::UnderusedStorage, general_db(1000, Some(200)), 780, 780),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), threshold),
            Classification::Priced {
                monthly_savings: savings,
            }
        );
    }
}

#[test]
fn threshold_one_below_does_not_flag() {
    for (check, evidence, threshold, delta) in [
        (CheckId::ExcessThroughput, DbEvidence { observed_peak_throughput_mbps: Some(250), ..throughput_db(1000, Some(1000)) }, 1501, 1500),
        (CheckId::UnderusedStorage, general_db(1000, Some(200)), 781, 780),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), threshold),
            Classification::BelowThreshold { delta }
        );
    }
}

#[test]
fn threshold_one_above_flags() {
    for (check, evidence, threshold, savings) in [
        (
            CheckId::ExcessThroughput,
            DbEvidence { observed_peak_throughput_mbps: Some(250), ..throughput_db(1000, Some(1000)) },
            1499,
            1500,
        ),
        (CheckId::UnderusedStorage, general_db(1000, Some(200)), 779, 780),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), threshold),
            Classification::Priced {
                monthly_savings: savings,
            }
        );
    }
}

#[test]
fn negative_provisioned_throughput_is_unknown() {
    let invalid = DbEvidence {
        provisioned_throughput_mbps: Some(-1),
        ..throughput_db(1000, Some(1000))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, invalid, rates(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn storage_at_utilization_floor_is_excluded_from_underused_id() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(110, Some(10)),
            rates(),
            THRESHOLD,
        ),
        Classification::BelowThreshold { delta: 10 }
    );
}

#[test]
fn peak_plus_headroom_can_exceed_minimum_downsize() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(3000, Some(200)),
            rates(),
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 2780
        }
    );
}

#[test]
fn zero_delta_below_positive_threshold() {
    assert_eq!(
        threshold_classification(0, THRESHOLD),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(100, Some(5)),
            rates(),
            0,
        ),
        Classification::NotEligible
    );
}

#[test]
fn non_positive_threshold_never_prices_zero_or_loss() {
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        threshold_classification(-5, -10),
        Classification::BelowThreshold { delta: -5 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
}

#[test]
fn repeated_exact_conflicts_never_restore_success() {
    let valid = input(11, CheckId::UnderusedStorage, general_db(1000, Some(200)));
    let conflict = AssessmentInput {
        evidence: DbEvidence {
            observed_peak_used_gib: Some(12),
            ..valid.evidence
        },
        ..valid
    };
    let rows = assess_batch(&[valid, conflict, valid, conflict]);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows.first().map(|row| row.classification()),
        Some(Classification::NotAssessed(
            NotAssessedReason::DuplicateEvidence
        )),
    );
}

#[test]
fn repeated_batch_isolated_and_contradiction_is_unknown() {
    for (subject, check, evidence, savings) in [
        (
            7,
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(1000)),
            1500,
        ),
        (8, CheckId::UnderusedStorage, general_db(1000, Some(200)), 780),
    ] {
        let valid = input(subject, check, evidence);
        let accepted = assess_batch(&[valid, valid]);
        assert_eq!(accepted.len(), 1);
        assert_eq!(
            accepted.first().map(|row| row.classification()),
            Some(Classification::Priced {
                monthly_savings: savings,
            })
        );

        let rejected = AssessmentInput {
            evidence: DbEvidence {
                lookback_hours: None,
                ..valid.evidence
            },
            ..valid
        };
        let next = assess_batch(&[rejected]);
        assert_eq!(next.len(), 1);
        assert_eq!(
            next.first().map(|row| row.classification()),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingLookback
            ))
        );
        assert_eq!(assess_batch(&[valid]), accepted);

        let conflict = AssessmentInput {
            savings_threshold: 101,
            ..valid
        };
        let contradictory = assess_batch(&[valid, conflict, valid]);
        assert_eq!(contradictory.len(), 1);
        assert_eq!(
            contradictory.first().map(|row| row.classification()),
            Some(Classification::NotAssessed(
                NotAssessedReason::DuplicateEvidence
            ))
        );
    }
}

#[test]
fn contradictory_duplicate_evidence_cannot_retain_success() {
    let valid = input(9, CheckId::ExcessThroughput, throughput_db(1000, Some(1000)));
    let contradictory = AssessmentInput {
        evidence: DbEvidence {
            observed_peak_throughput_mbps: Some(700),
            ..valid.evidence
        },
        ..valid
    };
    let rows = assess_batch(&[valid, contradictory]);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows.first().map(|row| row.classification()),
        Some(Classification::NotAssessed(
            NotAssessedReason::DuplicateEvidence
        ))
    );
}

#[test]
fn conflicting_rate_duplicate_stays_unknown_after_repetition() {
    let valid = input(
        10,
        CheckId::ExcessThroughput,
        throughput_db(1000, Some(1000)),
    );
    let conflict = AssessmentInput {
        rates: Rates {
            throughput_per_mbps_month: Some(3),
            ..valid.rates
        },
        ..valid
    };
    let rows = assess_batch(&[valid, conflict, valid]);
    assert_eq!(rows.len(), 1);
    assert_eq!(
        rows.first().map(|row| row.classification()),
        Some(Classification::NotAssessed(
            NotAssessedReason::DuplicateEvidence
        ))
    );
}

#[test]
fn each_check_is_independent_and_single() {
    let throughput = input(
        12,
        CheckId::ExcessThroughput,
        throughput_db(1000, Some(1000)),
    );
    let storage = input(12, CheckId::UnderusedStorage, general_db(1000, Some(200)));
    let rows = assess_batch(&[throughput, throughput, storage, storage]);
    let [throughput, storage] = rows.as_slice() else {
        assert_eq!(rows.len(), 2);
        return;
    };
    assert_eq!(throughput.check(), CheckId::ExcessThroughput);
    assert_eq!(
        throughput.classification(),
        Classification::Priced {
            monthly_savings: 1500,
        }
    );
    assert_eq!(storage.check(), CheckId::UnderusedStorage);
    assert_eq!(
        storage.classification(),
        Classification::Priced {
            monthly_savings: 1500,
        }
    );
}

#[test]
fn protection_or_retention_blocks_cleanup_guidance() {
    for (subject, check, evidence, savings) in [
        (
            13,
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(1000)),
            1500,
        ),
        (14, CheckId::UnderusedStorage, general_db(1000, Some(200)), 780),
    ] {
        let valid = input(subject, check, evidence);
        for guards in [
            CleanupGuards {
                deletion_protection: true,
                retention_locked: false,
            },
            CleanupGuards {
                deletion_protection: false,
                retention_locked: true,
            },
        ] {
            let blocked = AssessmentInput {
                cleanup_guards: guards,
                ..valid
            };
            let rows = assess_batch(&[blocked]);
            let [row] = rows.as_slice() else {
                assert_eq!(rows.len(), 1);
                continue;
            };
            assert_eq!(row.cleanup_guards(), guards);
            assert_eq!(row.classification(), Classification::NotEligible);
            assert_eq!(
                assess_batch(&[valid])
                    .first()
                    .map(|row| row.classification()),
                Some(Classification::Priced {
                    monthly_savings: savings,
                })
            );
        }
    }
}

#[test]
fn policy_table_describes_source_units_thresholds_and_remediation() {
    let [throughput, storage] = POLICIES;
    assert_eq!(throughput.id, CheckId::ExcessThroughput);
    assert_eq!(throughput.eligible_kind, DbKind::ProvisionedThroughput);
    assert_eq!(
        throughput.aws_quantity,
        "Provisioned throughput MB/s + observed peak use MB/s"
    );
    assert_eq!(throughput.quantity_unit, "MB/s");
    assert_eq!(throughput.threshold, MAXIMUM_THROUGHPUT_USE_UNITS);
    assert_eq!(throughput.minimum_lookback_hours, 720);
    assert!(!throughput.exclusions.contains("rate"));

    assert_eq!(storage.id, CheckId::UnderusedStorage);
    assert_eq!(storage.eligible_kind, DbKind::GeneralPurpose);
    assert_eq!(
        storage.aws_quantity,
        "AllocatedStorage + measured maximum used storage"
    );
    assert_eq!(storage.quantity_unit, "GiB");
    assert_eq!(storage.threshold, MAXIMUM_STORAGE_USED_GIB);
    assert_eq!(storage.minimum_lookback_hours, 720);
    assert_eq!(storage.signal, "Maximum used storage at most 200 GiB over 30 days, with autoscaling and retention constraints clear");

    for policy in POLICIES {
        assert!(policy.exclusions.contains("deletion protection"));
        assert!(policy.exclusions.contains("retention lock"));
        assert!(policy.remediation.starts_with("Review"));
        assert!(!policy.signal.is_empty());
    }
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::ExcessThroughput.as_str(),
        "wrds05.excess_throughput"
    );
    assert_eq!(
        CheckId::UnderusedStorage.as_str(),
        "wrds05.underused_storage"
    );
    assert_eq!(
        CheckId::ExcessThroughput.finding_rule_id(),
        b"wrds05.excess_throughput"
    );
    assert_eq!(
        CheckId::UnderusedStorage.finding_rule_id(),
        b"wrds05.underused_storage"
    );
}

#[test]
fn check_from_finding_rule_round_trips_only_wrds05_ids() {
    assert_eq!(
        check_from_finding_rule(b"wrds05.excess_throughput"),
        Some(CheckId::ExcessThroughput)
    );
    assert_eq!(
        check_from_finding_rule(b"wrds05.underused_storage"),
        Some(CheckId::UnderusedStorage)
    );
    assert_eq!(check_from_finding_rule(b"webs02.gp2_to_gp3_delta"), None);
    assert_eq!(check_from_finding_rule(b"unknown"), None);
}

#[test]
fn production_rate_conversion_rejects_unresolved_or_unrepresentable_amounts() {
    assert_eq!(monthly_rate_micros(10_000), Some(1));
    assert_eq!(monthly_rate_micros(250_000_000), Some(25_000));
    assert_eq!(monthly_rate_micros(-10_000), None);
    assert_eq!(monthly_rate_micros(1), None);
}
