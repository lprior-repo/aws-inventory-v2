//! Unit tests for wrds05 classification, batch deduplication and policy metadata.
use super::*;
use proptest::prelude::*;
use proptest::test_runner::RngSeed;

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(0x5752_4453_3035),
        ..ProptestConfig::default()
    })]

    #[test]
    fn bounded_policy_property_matches_independent_oracle_and_fails_closed(
        storage in any::<bool>(),
        quantity_seed in 0u16..=1000,
        unit_rate in 0u16..=100,
        threshold_edge in 0u8..=2,
        adverse_case in 0u8..=4,
    ) -> Result<(), TestCaseError> {
        let quantity_seed = i128::from(quantity_seed);
        let unit_rate = i128::from(unit_rate);
        let check = if storage {
            CheckId::UnderusedStorage
        } else {
            CheckId::ExcessThroughput
        };
        let (evidence, unthresholded_savings, public_id) = if storage {
            let allocated = quantity_seed.checked_add(121)
                .ok_or_else(|| TestCaseError::fail("bounded storage allocation overflowed"))?;
            let peak_percent = quantity_seed.checked_rem(UNDERUSED_STORAGE_PERCENT)
                .ok_or_else(|| TestCaseError::fail("bounded storage modulus failed"))?;
            let peak_gib = peak_percent.checked_mul(allocated)
                .and_then(|peak| peak.checked_div(100))
                .ok_or_else(|| TestCaseError::fail("bounded storage peak calculation failed"))?;
            let target_gib = peak_gib.checked_add(DOWNSIZE_HEADROOM_GIB)
                .ok_or_else(|| TestCaseError::fail("bounded storage headroom overflowed"))?
                .max(MINIMUM_DOWNSIZE_GIB);
            let savings = allocated.checked_sub(target_gib)
                .and_then(|delta| delta.checked_mul(unit_rate))
                .ok_or_else(|| TestCaseError::fail("bounded storage savings calculation failed"))?;
            (
                general_db(allocated, Some(peak_percent)),
                savings,
                "wrds05.underused_storage",
            )
        } else {
            let provisioned = quantity_seed.checked_add(9)
                .ok_or_else(|| TestCaseError::fail("bounded throughput allocation overflowed"))?;
            let observed_modulus = EXCESS_THROUGHPUT_CEILING_MBPS.checked_add(1)
                .ok_or_else(|| TestCaseError::fail("throughput ceiling modulus overflowed"))?;
            let observed = quantity_seed.checked_rem(observed_modulus)
                .ok_or_else(|| TestCaseError::fail("bounded throughput modulus failed"))?;
            let savings = provisioned.checked_sub(EXCESS_THROUGHPUT_CEILING_MBPS)
                .and_then(|delta| delta.checked_mul(unit_rate))
                .ok_or_else(|| TestCaseError::fail("bounded throughput savings calculation failed"))?;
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
            0 => unthresholded_savings.checked_sub(1),
            1 => Some(unthresholded_savings),
            _ => unthresholded_savings.checked_add(1),
        }
        .ok_or_else(|| TestCaseError::fail("bounded threshold calculation failed"))?;
        let short_lookback = REQUIRED_LOOKBACK_HOURS
            .checked_sub(1)
            .ok_or_else(|| TestCaseError::fail("lookback boundary underflowed"))?;
        let active_throughput = EXCESS_THROUGHPUT_CEILING_MBPS
            .checked_add(1)
            .ok_or_else(|| TestCaseError::fail("throughput boundary overflowed"))?;
        let evidence = match (check, adverse_case) {
            (CheckId::ExcessThroughput, 1) => DbEvidence {
                observed_peak_throughput_mbps: None,
                ..evidence
            },
            (CheckId::UnderusedStorage, 1) => DbEvidence {
                observed_peak_utilization_percent: None,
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
                observed_peak_utilization_percent: Some(UNDERUSED_STORAGE_PERCENT),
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
        prop_assert_eq!(rows.len(), 1);
        prop_assert_eq!(rows.first().map(|row| row.check().as_str()), Some(public_id));
        prop_assert_eq!(rows.first().map(|row| row.classification()), Some(expected));

        let duplicate_threshold = threshold.checked_add(1)
            .ok_or_else(|| TestCaseError::fail("bounded duplicate threshold overflowed"))?;
        let contradictory = AssessmentInput {
            savings_threshold: duplicate_threshold,
            ..input
        };
        let duplicate_rows = assess_batch(&[input, contradictory, input]);
        prop_assert_eq!(duplicate_rows.len(), 1);
        prop_assert_eq!(
            duplicate_rows.first().map(|row| row.check().as_str()),
            Some(public_id),
        );
        prop_assert_eq!(
            duplicate_rows.first().map(|row| row.classification()),
            Some(Classification::NotAssessed(NotAssessedReason::DuplicateEvidence)),
        );
        Ok(())
    }
}

const THRESHOLD: i128 = 100;

fn throughput_db(allocated: i128, mbps: Option<i128>) -> DbEvidence {
    DbEvidence {
        db_kind: DbKind::ProvisionedThroughput,
        allocated_gib: allocated,
        provisioned_throughput_mbps: mbps,
        observed_peak_throughput_mbps: Some(0),
        observed_peak_utilization_percent: None,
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
        observed_peak_utilization_percent: peak,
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

// ---- happy paths: each deployed example emits only its own ID and component ----

#[test]
fn excess_throughput_priced_when_delta_meets_threshold() {
    let evidence = throughput_db(1000, Some(500));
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
            monthly_savings: 984,
        }
    );
    assert_eq!(
        classify(CheckId::UnderusedStorage, evidence, rates(), THRESHOLD),
        Classification::NotEligible
    );
}

#[test]
fn underused_storage_priced_when_delta_meets_threshold() {
    // 400 GiB at 5% has a 100 GiB minimum target: (400 - 100) * 1 = 300.
    let evidence = general_db(400, Some(5));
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
            monthly_savings: 300,
        }
    );
    assert_eq!(
        classify(CheckId::ExcessThroughput, evidence, rates(), THRESHOLD),
        Classification::NotEligible
    );
}

// ---- eligibility and adverse evidence ----

#[test]
fn general_purpose_db_is_not_eligible_for_throughput_check() {
    assert_eq!(
        classify(
            CheckId::ExcessThroughput,
            general_db(400, Some(5)),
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
            throughput_db(1000, Some(500)),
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
    let exact = DbEvidence {
        lookback_hours: Some(REQUIRED_LOOKBACK_HOURS),
        ..throughput_db(1000, Some(500))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, exact, rates(), THRESHOLD),
        Classification::Priced {
            monthly_savings: 984,
        }
    );
}

#[test]
fn throughput_without_observed_usage_is_not_assessed() {
    let no_use = DbEvidence {
        observed_peak_throughput_mbps: None,
        ..throughput_db(1000, Some(500))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, no_use, rates(), THRESHOLD),
        Classification::NotAssessed(NotAssessedReason::MissingThroughputObservation)
    );
}

#[test]
fn throughput_usage_over_provisioned_capacity_is_not_eligible() {
    let over = DbEvidence {
        observed_peak_throughput_mbps: Some(600),
        ..throughput_db(1000, Some(500))
    };
    assert_eq!(
        classify(CheckId::ExcessThroughput, over, rates(), 0),
        Classification::NotEligible
    );
}

#[test]
fn throughput_at_or_below_use_ceiling_is_not_eligible() {
    for provisioned in [8, 7, 5] {
        let observed = if provisioned == 5 { 6 } else { 0 };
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
    for (check, evidence) in [
        (CheckId::ExcessThroughput, throughput_db(1000, Some(500))),
        (CheckId::UnderusedStorage, general_db(400, Some(5))),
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
                observed_peak_throughput_mbps: Some(9),
                ..throughput_db(1000, Some(500))
            },
        ),
        (CheckId::UnderusedStorage, general_db(400, Some(10))),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), 0),
            Classification::NotEligible
        );
    }
}

#[test]
fn storage_signal_requires_below_ten_percent() {
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(400, Some(10)),
            rates(),
            1,
        ),
        Classification::NotEligible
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
        (CheckId::ExcessThroughput, throughput_db(1000, Some(500))),
        (CheckId::UnderusedStorage, general_db(400, Some(5))),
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
            general_db(400, None),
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
            throughput_db(1000, Some(500)),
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
            general_db(400, Some(5)),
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
            general_db(400, Some(5)),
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
            throughput_db(1000, Some(500)),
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
            general_db(400, Some(5)),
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
            throughput_db(1000, Some(500)),
            invalid_storage,
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 984,
        }
    );
    let invalid_throughput = Rates {
        throughput_per_mbps_month: Some(-2),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(400, Some(5)),
            invalid_throughput,
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 300,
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
            general_db(400, Some(101)),
            rates(),
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    for (check, evidence) in [
        (CheckId::ExcessThroughput, throughput_db(1000, Some(500))),
        (CheckId::UnderusedStorage, general_db(400, Some(5))),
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
            throughput_db(i128::MAX, Some(i128::MAX)),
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
            general_db(i128::MAX, Some(1)),
            Rates {
                storage_per_gib_month: Some(i128::MAX),
                ..rates()
            },
            THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---- exact threshold either side, for both IDs ----

#[test]
fn threshold_exact_equality_flags() {
    for (check, evidence) in [
        (CheckId::ExcessThroughput, throughput_db(1000, Some(58))),
        (CheckId::UnderusedStorage, general_db(200, Some(5))),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), 100),
            Classification::Priced {
                monthly_savings: 100,
            }
        );
    }
}

#[test]
fn threshold_one_below_does_not_flag() {
    for (check, evidence, delta) in [
        (CheckId::ExcessThroughput, throughput_db(1000, Some(57)), 98),
        (CheckId::UnderusedStorage, general_db(199, Some(5)), 99),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), 100),
            Classification::BelowThreshold { delta }
        );
    }
}

#[test]
fn threshold_one_above_flags() {
    for (check, evidence, savings) in [
        (
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(59)),
            102,
        ),
        (CheckId::UnderusedStorage, general_db(201, Some(5)), 101),
    ] {
        assert_eq!(
            classify(check, evidence, rates(), 100),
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
        ..throughput_db(1000, Some(500))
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
        Classification::NotEligible
    );
}

#[test]
fn peak_plus_headroom_can_exceed_minimum_downsize() {
    // 3000 GiB at 5% => 150 GiB observed + 20 headroom = 170 target.
    assert_eq!(
        classify(
            CheckId::UnderusedStorage,
            general_db(3000, Some(5)),
            rates(),
            THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 2830,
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

// ---- fresh batches, duplicate evidence and recovery ----

#[test]
fn repeated_exact_conflicts_never_restore_success() {
    let valid = input(11, CheckId::UnderusedStorage, general_db(400, Some(5)));
    let conflict = AssessmentInput {
        evidence: DbEvidence {
            observed_peak_utilization_percent: Some(12),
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
            throughput_db(1000, Some(500)),
            984,
        ),
        (8, CheckId::UnderusedStorage, general_db(400, Some(5)), 300),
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
    let valid = input(9, CheckId::ExcessThroughput, throughput_db(1000, Some(500)));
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
        throughput_db(1000, Some(500)),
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
        throughput_db(1000, Some(500)),
    );
    let storage = input(12, CheckId::UnderusedStorage, general_db(400, Some(5)));
    let rows = assess_batch(&[throughput, throughput, storage, storage]);
    let [throughput, storage] = rows.as_slice() else {
        assert_eq!(rows.len(), 2);
        return;
    };
    assert_eq!(throughput.check(), CheckId::ExcessThroughput);
    assert_eq!(
        throughput.classification(),
        Classification::Priced {
            monthly_savings: 984,
        }
    );
    assert_eq!(storage.check(), CheckId::UnderusedStorage);
    assert_eq!(
        storage.classification(),
        Classification::Priced {
            monthly_savings: 300,
        }
    );
}

#[test]
fn protection_or_retention_blocks_cleanup_guidance() {
    for (subject, check, evidence, savings) in [
        (
            13,
            CheckId::ExcessThroughput,
            throughput_db(1000, Some(500)),
            984,
        ),
        (14, CheckId::UnderusedStorage, general_db(400, Some(5)), 300),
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

// ---- stable public policy contract ----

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
    assert_eq!(throughput.threshold, 8);
    assert_eq!(throughput.minimum_lookback_hours, 720);
    assert!(!throughput.exclusions.contains("rate"));

    assert_eq!(storage.id, CheckId::UnderusedStorage);
    assert_eq!(storage.eligible_kind, DbKind::GeneralPurpose);
    assert_eq!(
        storage.aws_quantity,
        "AllocatedStorage + observed storage-utilization peak"
    );
    assert_eq!(storage.quantity_unit, "GiB and percent");
    assert_eq!(storage.threshold, 10);
    assert_eq!(storage.minimum_lookback_hours, 720);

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
