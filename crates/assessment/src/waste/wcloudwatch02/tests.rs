const RATE: Option<i128> = Some(3);

#[test]
fn service_policy_table_keeps_checks_separate_with_units_and_remediation() {
    assert_eq!(SERVICE_POLICIES.len(), 2);
    let debug = SERVICE_POLICIES[0];
    assert_eq!(debug.id, CheckId::OldDebugRetention);
    assert_eq!(debug.eligible_kind, "AWS::Logs::LogGroup");
    assert!(debug.aws_source.contains("cloudwatch:GetMetricData"));
    assert!(debug.evidence.contains("billed GB-month"));
    assert_eq!(debug.unit, PolicyUnit::Days);
    assert_eq!(debug.priced_quantity_unit, "GB-Mo");
    assert_eq!(debug.threshold, 30);
    assert_eq!(debug.lookback_days, 30);
    assert!(debug.exclusions.contains("security/audit"));
    assert!(debug.remediation.contains("owner-review"));

    let duplicate = SERVICE_POLICIES[1];
    assert_eq!(duplicate.id, CheckId::DuplicateIngestion);
    assert_eq!(duplicate.eligible_kind, "AWS::Logs::LogGroup");
    assert!(duplicate.aws_source.contains("logs:DescribeLogStreams"));
    assert!(duplicate.evidence.contains("source linkage"));
    assert_eq!(duplicate.unit, PolicyUnit::Destinations);
    assert_eq!(duplicate.priced_quantity_unit, "GB-Mo");
    assert_eq!(duplicate.threshold, 2);
    assert_eq!(duplicate.lookback_days, 30);
    assert!(duplicate.exclusions.contains("intentional replication"));
    assert!(duplicate.remediation.contains("owner-review"));
}

fn debug_ev(age: i128, bytes: i128, gb: i128) -> DebugLogEvidence {
    DebugLogEvidence {
        environment_tag: Some(EnvironmentTag::Debug),
        last_event_age_days: Some(age),
        retained_bytes: Some(bytes),
        billed_gb_month: Some(gb),
    }
}

fn ingest(
    group_id: i128,
    fp: i128,
    billed: bool,
    period: i128,
    gb: Option<i128>,
) -> DestinationIngestion {
    DestinationIngestion {
        group_id,
        source_fingerprint: fp,
        billed,
        period_day: period,
        ingested_bytes: 1000,
        billed_gb_month: gb,
    }
}

fn dup_ev(destinations: Vec<DestinationIngestion>) -> DuplicateIngestionEvidence {
    DuplicateIngestionEvidence {
        primary_fingerprint: 7,
        link_coverage: LinkCoverage::Complete,
        observation_period_day: Some(100),
        destinations,
    }
}

// ---- old_debug_retention: positive vector ----

#[test]
fn debug_group_priced_at_age_31() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2)),
        RATE,
    );
    assert_eq!(c, Classification::Priced { monthly_savings: 6 });
}

#[test]
fn debug_threshold_exact_30_does_not_flag() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(30, 500, 2)),
        RATE,
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            observed: 30,
            threshold: 30
        }
    );
}

#[test]
fn debug_near_miss_29_days_does_not_flag() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(29, 500, 2)),
        RATE,
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            observed: 29,
            threshold: 30
        }
    );
}

#[test]
fn debug_one_day_above_threshold_flags() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2)),
        RATE,
    );
    assert_eq!(c, Classification::Priced { monthly_savings: 6 });
}

#[test]
fn debug_zero_retained_bytes_is_not_priced() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, 0, 0)),
        RATE,
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            observed: 0,
            threshold: 1
        }
    );
}

#[test]
fn debug_negative_retained_bytes_is_not_assessed() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, -500, 2)),
        RATE,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn debug_zero_billed_gb_month_is_hygiene_only() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, 500, 0)),
        RATE,
    );
    assert_eq!(c, Classification::HygieneOnly);
}

#[test]
fn debug_production_tag_is_not_eligible() {
    let ev = DebugLogEvidence {
        environment_tag: Some(EnvironmentTag::Production),
        ..debug_ev(31, 500, 2)
    };
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(ev),
        RATE,
    );
    assert_eq!(c, Classification::NotEligible);
}

// ---- old_debug_retention: insufficient-evidence vectors ----

#[test]
fn debug_missing_tag_is_not_assessed() {
    let ev = DebugLogEvidence {
        environment_tag: None,
        ..debug_ev(31, 500, 2)
    };
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(ev),
        RATE,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag)
    );
}

#[test]
fn debug_missing_last_event_coverage_is_not_assessed() {
    let ev = DebugLogEvidence {
        last_event_age_days: None,
        ..debug_ev(31, 500, 2)
    };
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(ev),
        RATE,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingLastEventCoverage)
    );
}

#[test]
fn debug_missing_retained_bytes_is_not_assessed() {
    let ev = DebugLogEvidence {
        retained_bytes: None,
        ..debug_ev(31, 500, 2)
    };
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(ev),
        RATE,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingRetainedBytes)
    );
}

#[test]
fn debug_missing_billed_quantity_is_not_assessed() {
    let ev = DebugLogEvidence {
        billed_gb_month: None,
        ..debug_ev(31, 500, 2)
    };
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(ev),
        RATE,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity)
    );
}

#[test]
fn debug_missing_rate_is_not_assessed() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2)),
        None,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn debug_negative_age_is_not_assessed() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(-1, 500, 2)),
        RATE,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn debug_negative_rate_is_not_assessed() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2)),
        Some(-1),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn debug_overflow_is_not_assessed_not_panicked() {
    let c = classify(
        CheckId::OldDebugRetention,
        CloudWatchEvidence::DebugLog(debug_ev(31, i128::MAX, i128::MAX)),
        Some(i128::MAX),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---- duplicate_ingestion: positive vector ----

#[test]
fn duplicate_two_billed_groups_same_fingerprint_priced() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(c, Classification::Priced { monthly_savings: 4 });
}

#[test]
fn duplicate_threshold_exactly_two_flags() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(3)),
        ingest(2, 7, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(c, Classification::Priced { monthly_savings: 1 });
}

#[test]
fn duplicate_single_destination_is_below_threshold() {
    let ev = dup_ev(vec![ingest(1, 7, true, 100, Some(2))]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            observed: 1,
            threshold: 2
        }
    );
}

#[test]
fn duplicate_distinct_fingerprint_is_below_threshold() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 8, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            observed: 1,
            threshold: 2
        }
    );
}

#[test]
fn duplicate_different_period_excluded_from_match() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 99, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            observed: 1,
            threshold: 2
        }
    );
}

#[test]
fn duplicate_unbilled_destination_excluded_from_match() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, false, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::BelowThreshold {
            observed: 1,
            threshold: 2
        }
    );
}

#[test]
fn duplicate_zero_incremental_gb_month_is_hygiene_only() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(0)),
        ingest(2, 7, true, 100, Some(0)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(c, Classification::HygieneOnly);
}

// ---- duplicate_ingestion: insufficient-evidence vectors ----

#[test]
fn duplicate_missing_source_linkage_is_not_assessed() {
    let ev = DuplicateIngestionEvidence {
        link_coverage: LinkCoverage::Partial,
        ..dup_ev(vec![
            ingest(1, 7, true, 100, Some(2)),
            ingest(2, 7, true, 100, Some(3)),
        ])
    };
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingSourceLinkage)
    );
}

#[test]
fn duplicate_missing_observation_period_is_not_assessed() {
    let ev = DuplicateIngestionEvidence {
        observation_period_day: None,
        ..dup_ev(vec![
            ingest(1, 7, true, 100, Some(2)),
            ingest(2, 7, true, 100, Some(3)),
        ])
    };
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod)
    );
}

#[test]
fn duplicate_missing_billed_quantity_is_not_assessed() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, None),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity)
    );
}

#[test]
fn duplicate_missing_primary_billed_quantity_is_not_assessed() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, None),
        ingest(2, 7, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingBilledQuantity)
    );
}

#[test]
fn duplicate_missing_rate_is_not_assessed() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        None,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
}

#[test]
fn duplicate_negative_ingested_bytes_is_not_assessed() {
    let mut d = ingest(1, 7, true, 100, Some(2));
    d.ingested_bytes = -1;
    let ev = dup_ev(vec![d, ingest(2, 7, true, 100, Some(3))]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn duplicate_negative_gb_month_is_not_assessed() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(-3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn duplicate_negative_rate_is_not_assessed() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(-2),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn duplicate_sum_overflow_is_not_assessed_not_panicked() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(3)),
        ingest(2, 7, true, 100, Some(i128::MAX)),
        ingest(3, 7, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(3),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn duplicate_overflow_is_not_assessed_not_panicked() {
    // incremental = MAX/2; multiplied by MAX overflows i128.
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(i128::MAX)),
        ingest(2, 7, true, 100, Some(i128::MAX / 2)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(i128::MAX),
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---- isolation: no double counting across the two IDs ----

#[test]
fn each_check_prices_only_its_own_evidence() {
    let debug = CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2));
    let dup = CloudWatchEvidence::Ingestion(dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(3)),
    ]));
    assert_eq!(
        classify(CheckId::OldDebugRetention, dup.clone(), Some(3)),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::DuplicateIngestion, debug.clone(), Some(3)),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::OldDebugRetention, debug, Some(3)),
        Classification::Priced { monthly_savings: 6 }
    );
    assert_eq!(
        classify(CheckId::DuplicateIngestion, dup, Some(3)),
        Classification::Priced { monthly_savings: 4 }
    );
}

#[test]
fn repeated_classification_is_identical_no_stale_state() {
    let ev = CloudWatchEvidence::Ingestion(dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(3)),
    ]));
    let first = classify(CheckId::DuplicateIngestion, ev.clone(), Some(3));
    let second = classify(CheckId::DuplicateIngestion, ev, Some(3));
    assert_eq!(first, second);
    assert_eq!(first, Classification::Priced { monthly_savings: 4 });
}

#[test]
fn rejected_case_after_valid_case_has_no_stale_success() {
    let valid = CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2));
    let rejected = CloudWatchEvidence::DebugLog(DebugLogEvidence {
        environment_tag: None,
        ..debug_ev(31, 500, 2)
    });
    assert_eq!(
        classify(CheckId::OldDebugRetention, valid, Some(3)),
        Classification::Priced { monthly_savings: 6 }
    );
    assert_eq!(
        classify(CheckId::OldDebugRetention, rejected, Some(3)),
        Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag)
    );
}

#[test]
fn incremental_duplicate_counted_once_across_three_copies() {
    // Three billed copies of fingerprint 7: total 6 GB-month, primary keeps
    // the smallest group_id (1) with 2; incremental = 1 + 3 = 4.
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(3)),
        ingest(3, 7, true, 100, Some(3)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        Some(5),
    );
    assert_eq!(
        c,
        Classification::Priced {
            monthly_savings: 20
        }
    );
}

#[test]
fn check_ids_are_stable_and_distinct() {
    assert_eq!(
        CheckId::OldDebugRetention.as_str(),
        "cloudwatch.old_debug_retention"
    );
    assert_eq!(
        CheckId::DuplicateIngestion.as_str(),
        "cloudwatch.duplicate_ingestion"
    );
    assert_ne!(
        CheckId::OldDebugRetention.as_str(),
        CheckId::DuplicateIngestion.as_str()
    );
}
