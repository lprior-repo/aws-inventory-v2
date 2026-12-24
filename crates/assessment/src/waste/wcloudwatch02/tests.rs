use super::*;

const RATE: i128 = 3;
fn classify(check: CheckId, evidence: CloudWatchEvidence, rate: i128) -> Classification {
    classify_with_rate(check, evidence, Some(rate))
}

fn debug_ev(age: i128, bytes: i128, gb: i128) -> DebugLogEvidence {
    DebugLogEvidence {
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        environment_tag: Some(EnvironmentTag::Debug),
        retention_status: DebugRetentionStatus::Eligible,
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
    let primary_group_id = destinations
        .iter()
        .find(|destination| {
            destination.billed
                && destination.source_fingerprint == 7
                && destination.period_day == 100
                && destination.ingested_bytes > 0
        })
        .map(|destination| destination.group_id);
    DuplicateIngestionEvidence {
        supplier_resource_digest: [0; 32],
        supplier_source_digest: [0; 32],
        primary_fingerprint: 7,
        primary_group_id,
        link_coverage: LinkCoverage::Complete,
        replication_status: ReplicationStatus::ConfirmedNotReplicated,
        observation_period_day: Some(100),
        destinations,
    }
}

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
fn debug_security_exception_is_not_assessed_as_protected() {
    let ev = DebugLogEvidence {
        retention_status: DebugRetentionStatus::SecurityOrDebuggingException,
        ..debug_ev(31, 500, 2)
    };
    assert_eq!(
        classify(
            CheckId::OldDebugRetention,
            CloudWatchEvidence::DebugLog(ev),
            RATE
        ),
        Classification::NotAssessed(NotAssessedReason::ProtectedOrExempt)
    );
}

#[test]
fn debug_active_retention_is_not_assessed_as_protected() {
    let ev = DebugLogEvidence {
        retention_status: DebugRetentionStatus::ActiveRetention,
        ..debug_ev(31, 500, 2)
    };
    assert_eq!(
        classify(
            CheckId::OldDebugRetention,
            CloudWatchEvidence::DebugLog(ev),
            RATE
        ),
        Classification::NotAssessed(NotAssessedReason::ProtectedOrExempt)
    );
}

#[test]
fn debug_retention_state_changes_evidence_commitment() {
    let evidence = CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2));
    let unknown = CloudWatchEvidence::DebugLog(DebugLogEvidence {
        retention_status: DebugRetentionStatus::Unknown,
        ..debug_ev(31, 500, 2)
    });
    assert_ne!(
        cloudwatch_evidence_reference(CheckId::OldDebugRetention, &evidence, b"source"),
        cloudwatch_evidence_reference(CheckId::OldDebugRetention, &unknown, b"source"),
    );
}

#[test]
fn debug_unknown_retention_safety_is_not_assessed() {
    let ev = DebugLogEvidence {
        retention_status: DebugRetentionStatus::Unknown,
        ..debug_ev(31, 500, 2)
    };
    assert_eq!(
        classify(
            CheckId::OldDebugRetention,
            CloudWatchEvidence::DebugLog(ev),
            RATE
        ),
        Classification::NotAssessed(NotAssessedReason::ProtectionStateUnknown)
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
    let c = classify_with_rate(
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
        -1,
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
        i128::MAX,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn duplicate_two_billed_groups_same_fingerprint_priced() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
    );
    assert_eq!(c, Classification::Priced { monthly_savings: 4 });
}

#[test]
fn duplicate_threshold_exactly_two_flags() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(1)),
        ingest(2, 7, true, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        1,
    );
    assert_eq!(c, Classification::Priced { monthly_savings: 1 });
}

#[test]
fn duplicate_single_destination_is_below_threshold() {
    let ev = dup_ev(vec![ingest(1, 7, true, 100, Some(2))]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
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
fn intentionally_replicated_ingestion_is_excluded_before_billing() {
    let mut ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
    ]);
    ev.replication_status = ReplicationStatus::IntentionallyReplicated;
    assert_eq!(
        classify(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(ev),
            5,
        ),
        Classification::NotAssessed(NotAssessedReason::IntentionalReplicationExcluded)
    );
}

#[test]
fn unknown_replication_status_cannot_be_priced() {
    let mut ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
    ]);
    ev.replication_status = ReplicationStatus::Unknown;
    assert_eq!(
        classify(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(ev),
            5,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingReplicationEvidence)
    );
}

#[test]
fn duplicate_repeated_group_id_is_rejected_before_billing() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
        ingest(2, 7, true, 100, Some(1)),
    ]);
    assert_eq!(
        classify(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(ev),
            5,
        ),
        Classification::NotAssessed(NotAssessedReason::DuplicateDestination)
    );
}

#[test]
fn duplicate_cross_matched_fingerprint_and_period_is_not_billed() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 99, Some(1)),
        ingest(2, 8, true, 100, Some(1)),
    ]);
    assert_eq!(
        classify(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(ev),
            5,
        ),
        Classification::BelowThreshold {
            observed: 1,
            threshold: 2
        }
    );
}

#[test]
fn duplicate_conflicting_group_copy_cannot_reuse_prior_savings() {
    let valid = CloudWatchEvidence::Ingestion(dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
    ]));
    let rejected = CloudWatchEvidence::Ingestion(dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
        ingest(2, 7, true, 100, Some(4)),
    ]));
    assert_eq!(
        classify(CheckId::DuplicateIngestion, valid.clone(), 5),
        Classification::Priced { monthly_savings: 5 }
    );
    assert_eq!(
        classify(CheckId::DuplicateIngestion, rejected.clone(), 5),
        Classification::NotAssessed(NotAssessedReason::DuplicateDestination)
    );
    assert_eq!(
        classify(CheckId::DuplicateIngestion, valid, 5),
        Classification::Priced { monthly_savings: 5 }
    );
}
#[test]
fn duplicate_distinct_fingerprint_is_below_threshold() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 8, true, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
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
        ingest(2, 7, true, 99, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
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
        ingest(2, 7, false, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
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
        4,
    );
    assert_eq!(c, Classification::HygieneOnly);
}

#[test]
fn duplicate_zero_ingested_bytes_do_not_create_a_finding() {
    let ev = dup_ev(vec![
        DestinationIngestion {
            ingested_bytes: 0,
            ..ingest(1, 7, true, 100, Some(0))
        },
        DestinationIngestion {
            ingested_bytes: 0,
            ..ingest(2, 7, true, 100, Some(0))
        },
    ]);
    assert_eq!(
        classify(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(ev),
            4,
        ),
        Classification::BelowThreshold {
            observed: 0,
            threshold: 2
        }
    );
}

#[test]
fn duplicate_zero_bytes_with_positive_billed_quantity_is_not_assessed() {
    let ev = dup_ev(vec![
        DestinationIngestion {
            ingested_bytes: 0,
            ..ingest(1, 7, true, 100, Some(2))
        },
        DestinationIngestion {
            ingested_bytes: 0,
            ..ingest(2, 7, true, 100, Some(1))
        },
    ]);
    assert_eq!(
        classify(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(ev),
            4,
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn duplicate_missing_source_linkage_is_not_assessed() {
    let ev = DuplicateIngestionEvidence {
        primary_group_id: Some(1),
        link_coverage: LinkCoverage::Partial,
        ..dup_ev(vec![
            ingest(1, 7, true, 100, Some(2)),
            ingest(2, 7, true, 100, Some(1)),
        ])
    };
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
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
            ingest(2, 7, true, 100, Some(1)),
        ])
    };
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::MissingObservationPeriod)
    );
}

#[test]
fn duplicate_missing_primary_destination_is_not_assessed() {
    let ev = DuplicateIngestionEvidence {
        primary_group_id: None,
        ..dup_ev(vec![
            ingest(1, 7, true, 100, Some(2)),
            ingest(2, 7, true, 100, Some(1)),
        ])
    };
    assert_eq!(
        classify(
            CheckId::DuplicateIngestion,
            CloudWatchEvidence::Ingestion(ev),
            4,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingPrimaryDestination)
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
        4,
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
        ingest(2, 7, true, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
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
        ingest(2, 7, true, 100, Some(1)),
    ]);
    let c = classify_with_rate(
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
    let ev = dup_ev(vec![d, ingest(2, 7, true, 100, Some(1))]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        4,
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
        4,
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
        ingest(2, 7, true, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        -2,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn duplicate_sum_overflow_is_not_assessed_not_panicked() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(1)),
        ingest(2, 7, true, 100, Some(i128::MAX)),
        ingest(3, 7, true, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        1,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn duplicate_overflow_is_not_assessed_not_panicked() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(i128::MAX)),
        ingest(2, 7, true, 100, Some(i128::MAX / 2)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        i128::MAX,
    );
    assert_eq!(
        c,
        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

#[test]
fn each_check_prices_only_its_own_evidence() {
    let debug = CloudWatchEvidence::DebugLog(debug_ev(31, 500, 2));
    let dup = CloudWatchEvidence::Ingestion(dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
    ]));
    assert_eq!(
        classify(CheckId::OldDebugRetention, dup.clone(), 4),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::DuplicateIngestion, debug.clone(), 3),
        Classification::NotEligible
    );
    assert_eq!(
        classify(CheckId::OldDebugRetention, debug, 3),
        Classification::Priced { monthly_savings: 6 }
    );
    assert_eq!(
        classify(CheckId::DuplicateIngestion, dup, 4),
        Classification::Priced { monthly_savings: 4 }
    );
}

#[test]
fn repeated_classification_is_identical_no_stale_state() {
    let ev = CloudWatchEvidence::Ingestion(dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(1)),
    ]));
    let first = classify(CheckId::DuplicateIngestion, ev.clone(), 4);
    let second = classify(CheckId::DuplicateIngestion, ev, 4);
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
        classify(CheckId::OldDebugRetention, valid, 3),
        Classification::Priced { monthly_savings: 6 }
    );
    assert_eq!(
        classify(CheckId::OldDebugRetention, rejected, 3),
        Classification::NotAssessed(NotAssessedReason::MissingEnvironmentTag)
    );
}

#[test]
fn incremental_duplicate_counted_once_across_three_copies() {
    let ev = dup_ev(vec![
        ingest(1, 7, true, 100, Some(2)),
        ingest(2, 7, true, 100, Some(3)),
        ingest(3, 7, true, 100, Some(1)),
    ]);
    let c = classify(
        CheckId::DuplicateIngestion,
        CloudWatchEvidence::Ingestion(ev),
        5,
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
