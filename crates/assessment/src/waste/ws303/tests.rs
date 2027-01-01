use super::{
    BucketEvidence, COLD_DAYS_THRESHOLD, CheckId, Classification, LOOKBACK_DAYS, NotAssessedReason,
    Rates, SAVINGS_THRESHOLD, VERSION_GROWTH_THRESHOLD_BASIS_POINTS, Versioning, classify,
    classify_version_accumulation, policy_for, threshold_classification,
};
#[path = "table.rs"]
mod table;
use table::rates;

fn versioned_bucket(count: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Enabled,
        monthly_growth_basis_points: Some([count; 3]),
        noncurrent_version_bytes_gib: Some(bytes),
        standard_object_bytes_gib: None,
        days_since_last_access: None,
        lookback_coverage_days: None,
        has_noncurrent_expiration_rule: Some(false),
        has_cold_transition_rule: None,
        retention_protection: Some(false),
    }
}

fn cold_bucket(days: i128, bytes: i128) -> BucketEvidence {
    BucketEvidence {
        versioning: Versioning::Disabled,
        monthly_growth_basis_points: None,
        noncurrent_version_bytes_gib: None,
        standard_object_bytes_gib: Some(bytes),
        days_since_last_access: Some(days),
        lookback_coverage_days: Some(LOOKBACK_DAYS),
        has_noncurrent_expiration_rule: None,
        has_cold_transition_rule: Some(false),
        retention_protection: Some(false),
    }
}

#[test]
fn check_id_strings_and_policy_table_are_stable() {
    let cases = [
        (
            CheckId::S3VersionAccumulation,
            "s3.unbounded_version_accumulation",
            "S3 ListObjectVersions plus complete monthly inventory",
            "basis points of noncurrent-version count change/month",
            "noncurrent version growth strictly above 10% in each of three complete months without an expiration rule",
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            "existing noncurrent expiration rule; object-lock retention or legal hold; incomplete calendar month",
            "3 consecutive complete calendar months",
            "add a noncurrent version expiration lifecycle rule",
        ),
        (
            CheckId::S3ColdStandardObjects,
            "s3.cold_standard_objects",
            "S3 Inventory/access logs and s3:GetObject metadata",
            "object age in days, object size in bytes, GB-month",
            "STANDARD objects untouched for the full 90-day lookback window",
            COLD_DAYS_THRESHOLD,
            "active access; retrieval or minimum-duration constraints; existing STANDARD-to-cold transition rule; object-lock retention or legal hold",
            "90 complete days",
            "owner tests a lower storage tier with a matching quote before changing lifecycle policy",
        ),
    ];
    for (check, id, source, units, signal, threshold, exclusions, lookback, remediation) in cases {
        assert_eq!(check.as_str(), id);
        let policy = policy_for(check);
        assert_eq!(policy.check, check);
        assert_eq!(policy.id, id);
        assert_eq!(policy.eligible_kind, "AWS::S3::Bucket");
        assert_eq!(policy.aws_source, source);
        assert_eq!(policy.signal_units, units);
        assert_eq!(policy.signal, signal);
        assert_eq!(policy.exclusions, exclusions);
        assert_eq!(policy.signal_threshold, threshold);
        assert_eq!(policy.lookback, lookback);
        assert_eq!(policy.remediation, remediation);
    }
}

#[test]
fn version_accumulation_priced_when_flagged_and_proven() {
    let c = classify(
        CheckId::S3VersionAccumulation,
        BucketEvidence {
            monthly_growth_basis_points: Some([1_100, 1_200, 1_010]),
            ..versioned_bucket(0, 500)
        },
        rates(),
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 5000
        }
    );
}

#[test]
fn version_growth_below_threshold_is_below_not_priced() {
    let c = classify(
        CheckId::S3VersionAccumulation,
        BucketEvidence {
            monthly_growth_basis_points: Some([999, 999, 999]),
            ..versioned_bucket(0, 500)
        },
        rates(),
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    assert_eq!(c, Classification::BelowThreshold { signal: 999 });
}

#[test]
fn monthly_growth_requires_all_three_months_and_uses_conservative_signal() {
    let positive = BucketEvidence {
        monthly_growth_basis_points: Some([1_100, 1_200, 1_010]),
        ..versioned_bucket(0, 500)
    };
    assert_eq!(
        classify_version_accumulation(
            positive,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 5_000
        }
    );

    let near_miss = BucketEvidence {
        monthly_growth_basis_points: Some([1_100, 1_200, 1_000]),
        ..positive
    };
    assert_eq!(
        classify_version_accumulation(
            near_miss,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD,
        ),
        Classification::BelowThreshold { signal: 1_000 }
    );

    let incomplete = BucketEvidence {
        monthly_growth_basis_points: None,
        ..positive
    };
    assert_eq!(
        classify_version_accumulation(
            incomplete,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
}

#[test]
fn version_growth_at_threshold_does_not_flag() {
    let c = classify(
        CheckId::S3VersionAccumulation,
        BucketEvidence {
            monthly_growth_basis_points: Some([1_100, 1_200, 1_000]),
            ..versioned_bucket(0, 500)
        },
        rates(),
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    assert_eq!(c, Classification::BelowThreshold { signal: 1_000 });
}

#[test]
fn version_growth_threshold_is_strictly_greater_than_ten_percent_each_month() {
    let positive = BucketEvidence {
        monthly_growth_basis_points: Some([1_001, 1_050, 1_100]),
        ..versioned_bucket(0, 500)
    };
    assert_eq!(
        classify_version_accumulation(
            positive,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD,
        ),
        Classification::Priced {
            monthly_savings: 5_000
        }
    );

    for (growth, expected) in [
        (
            [1_000, 1_050, 1_100],
            Classification::BelowThreshold { signal: 1_000 },
        ),
        (
            [1_001, 1_000, 1_100],
            Classification::BelowThreshold { signal: 1_000 },
        ),
        (
            [1_001, 1_050, 1_000],
            Classification::BelowThreshold { signal: 1_000 },
        ),
    ] {
        let evidence = BucketEvidence {
            monthly_growth_basis_points: Some(growth),
            ..positive
        };
        assert_eq!(
            classify_version_accumulation(
                evidence,
                rates(),
                VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
                SAVINGS_THRESHOLD,
            ),
            expected
        );
    }
}

#[test]
fn cold_objects_priced_when_untouched_within_lookback() {
    let c = classify(
        CheckId::S3ColdStandardObjects,
        cold_bucket(COLD_DAYS_THRESHOLD, 400),
        rates(),
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 4000
        }
    );
}

#[test]
fn cold_days_below_threshold_is_below_not_priced() {
    let c = classify(
        CheckId::S3ColdStandardObjects,
        cold_bucket(COLD_DAYS_THRESHOLD - 1, 400),
        rates(),
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            signal: COLD_DAYS_THRESHOLD - 1
        }
    );
}

#[test]
fn incomplete_lookback_coverage_is_not_assessed() {
    for coverage in [30, COLD_DAYS_THRESHOLD - 1] {
        let incomplete = BucketEvidence {
            lookback_coverage_days: Some(coverage),
            ..cold_bucket(COLD_DAYS_THRESHOLD, 400)
        };
        assert_eq!(
            classify(
                CheckId::S3ColdStandardObjects,
                incomplete,
                rates(),
                VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
                COLD_DAYS_THRESHOLD,
                SAVINGS_THRESHOLD,
            ),
            Classification::NotAssessed(NotAssessedReason::MissingSignal)
        );
    }
}

#[test]
fn eligibility_isolates_each_check() {
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            versioned_bucket(20_000, 500),
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    assert_eq!(
        classify(
            CheckId::S3VersionAccumulation,
            cold_bucket(COLD_DAYS_THRESHOLD, 400),
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotEligible
    );
    for state in [Versioning::Suspended, Versioning::Disabled] {
        let suspended = BucketEvidence {
            versioning: state,
            ..versioned_bucket(20_000, 500)
        };
        assert_eq!(
            classify_version_accumulation(
                suspended,
                rates(),
                VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
                SAVINGS_THRESHOLD
            ),
            Classification::NotEligible
        );
    }
    let managed = BucketEvidence {
        has_noncurrent_expiration_rule: Some(true),
        ..versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(
            managed,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotEligible
    );
}

#[test]
fn removing_required_evidence_is_not_assessed_not_zero() {
    let unknown_versioning = BucketEvidence {
        versioning: Versioning::Unknown,
        ..versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(
            unknown_versioning,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingVersioningState)
    );
    let unknown_rule = BucketEvidence {
        has_noncurrent_expiration_rule: None,
        ..versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(
            unknown_rule,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let no_count = BucketEvidence {
        monthly_growth_basis_points: None,
        ..versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(
            no_count,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let no_bytes = BucketEvidence {
        noncurrent_version_bytes_gib: None,
        ..versioned_bucket(20_000, 500)
    };
    assert_eq!(
        classify_version_accumulation(
            no_bytes,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    );
    let unresolved = Rates {
        noncurrent_per_gib_month: None,
        ..rates()
    };
    assert_eq!(
        classify_version_accumulation(
            versioned_bucket(20_000, 500),
            unresolved,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    let no_days = BucketEvidence {
        days_since_last_access: None,
        ..cold_bucket(90, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            no_days,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let cold_no_bytes = BucketEvidence {
        standard_object_bytes_gib: None,
        ..cold_bucket(90, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            cold_no_bytes,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    );
    for current_unresolved in [
        Rates {
            standard_per_gib_month: None,
            ..rates()
        },
        Rates {
            cold_per_gib_month: None,
            ..rates()
        },
    ] {
        assert_eq!(
            classify(
                CheckId::S3ColdStandardObjects,
                cold_bucket(90, 400),
                current_unresolved,
                VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
                COLD_DAYS_THRESHOLD,
                SAVINGS_THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }
}

#[test]
fn cold_policy_requires_observed_full_lookback_before_reporting_signal() {
    let untrusted_rates = Rates {
        authoritative_s3_scope: false,
        ..rates()
    };
    let incomplete = BucketEvidence {
        lookback_coverage_days: Some(30),
        ..cold_bucket(90, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            incomplete,
            untrusted_rates,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
    let missing = BucketEvidence {
        lookback_coverage_days: None,
        ..cold_bucket(90, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            missing,
            untrusted_rates,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
}

#[test]
fn retention_protection_blocks_cleanup_guidance() {
    let version = BucketEvidence {
        retention_protection: Some(true),
        ..versioned_bucket(20_000, 500)
    };
    let cold = BucketEvidence {
        retention_protection: Some(true),
        ..cold_bucket(90, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3VersionAccumulation,
            version,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    );
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            cold,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    );
}

#[test]
fn duplicate_classification_is_deterministic() {
    let evidence = versioned_bucket(20_000, 500);
    let first = classify(
        CheckId::S3VersionAccumulation,
        evidence,
        rates(),
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    let second = classify(
        CheckId::S3VersionAccumulation,
        evidence,
        rates(),
        VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
        COLD_DAYS_THRESHOLD,
        SAVINGS_THRESHOLD,
    );
    assert_eq!(first, second);
    assert_eq!(
        first,
        Classification::Priced {
            monthly_savings: 5000
        }
    );
}

#[test]
fn negative_monthly_growth_is_a_valid_below_threshold_signal() {
    assert_eq!(
        classify_version_accumulation(
            versioned_bucket(-1, 500),
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::BelowThreshold { signal: -1 }
    );
}

#[test]
fn negative_quantities_and_rates_fail_closed() {
    let negative_days = BucketEvidence {
        days_since_last_access: Some(-1),
        ..cold_bucket(90, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            negative_days,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_noncurrent = Rates {
        noncurrent_per_gib_month: Some(-10),
        ..rates()
    };
    assert_eq!(
        classify_version_accumulation(
            versioned_bucket(20_000, 500),
            negative_noncurrent,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
    for invalid in [
        Rates {
            standard_per_gib_month: Some(-23),
            ..rates()
        },
        Rates {
            cold_per_gib_month: Some(-13),
            ..rates()
        },
    ] {
        assert_eq!(
            classify(
                CheckId::S3ColdStandardObjects,
                cold_bucket(90, 400),
                invalid,
                VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
                COLD_DAYS_THRESHOLD,
                SAVINGS_THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let huge = BucketEvidence {
        noncurrent_version_bytes_gib: Some(i128::MAX),
        ..versioned_bucket(20_000, 500)
    };
    let huge_rates = Rates {
        noncurrent_per_gib_month: Some(i128::MAX),
        ..rates()
    };
    assert_eq!(
        classify_version_accumulation(
            huge,
            huge_rates,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    assert_eq!(
        classify(
            CheckId::S3VersionAccumulation,
            huge,
            huge_rates,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );

    let cold = BucketEvidence {
        standard_object_bytes_gib: Some(i128::MAX),
        ..cold_bucket(90, 400)
    };
    let cold_rates = Rates {
        standard_per_gib_month: Some(2),
        cold_per_gib_month: Some(1),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            cold,
            cold_rates,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn non_positive_threshold_never_prices_zero_or_loss() {
    assert_eq!(
        threshold_classification(0, 0),
        Classification::BelowThreshold { signal: 0 }
    );
    assert_eq!(
        threshold_classification(-200, -1000),
        Classification::BelowThreshold { signal: -200 }
    );
    assert_eq!(
        threshold_classification(1, 0),
        Classification::Priced { monthly_savings: 1 }
    );
}

#[test]
fn non_saving_cold_transition_is_below_threshold() {
    let same = Rates {
        cold_per_gib_month: Some(23),
        ..rates()
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            cold_bucket(90, 400),
            same,
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::BelowThreshold { signal: 0 }
    );
}

#[test]
fn unknown_cold_transition_scope_is_not_assessed() {
    let unknown = BucketEvidence {
        has_cold_transition_rule: None,
        ..cold_bucket(COLD_DAYS_THRESHOLD, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            unknown,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingSignal)
    );
}

#[test]
fn an_existing_cold_transition_rule_makes_the_check_ineligible() {
    let managed = BucketEvidence {
        has_cold_transition_rule: Some(true),
        ..cold_bucket(90, 400)
    };
    assert_eq!(
        classify(
            CheckId::S3ColdStandardObjects,
            managed,
            rates(),
            VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            COLD_DAYS_THRESHOLD,
            SAVINGS_THRESHOLD
        ),
        Classification::NotEligible
    );
}
