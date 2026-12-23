use super::consumer::record_ws304_findings;
use super::*;
use crate::evidence::fact::{CoverageClass, FindingLog, ReasonCode};

fn cold(id: i128) -> ObjectEvidence {
    ObjectEvidence {
        subject_id: id,
        storage_class: StorageClass::StandardIa,
        scope_complete: true,
        object_age_days: Some(30),
        access_log_days_complete: Some(90),
        accesses_in_window: Some(0),
        retrieval_log_days_complete: Some(90),
        retrieval_volume_milligi_b: Some(0),
        billed_gib_month_milli: Some(1000),
        current_rate_micros_per_gib_month: Some(20_000),
        candidate_rate_micros_per_gib_month: Some(12_000),
        retrieval_rate_micros_per_gib: Some(10_000),
        minimum_duration_days: Some(30),
        remaining_minimum_charge_micros: Some(0),
        retention_locked: false,
    }
}

fn archive(id: i128) -> ObjectEvidence {
    ObjectEvidence {
        subject_id: id,
        storage_class: StorageClass::DeepArchive,
        object_age_days: Some(91),
        current_rate_micros_per_gib_month: Some(20_000),
        candidate_rate_micros_per_gib_month: Some(4_000),
        retrieval_volume_milligi_b: Some(100),
        retrieval_rate_micros_per_gib: Some(10_000),
        minimum_duration_days: Some(90),
        remaining_minimum_charge_micros: Some(0),
        ..cold(id)
    }
}

#[test]
fn exact_ids_and_policy_rows_are_frozen() {
    assert_eq!(CheckId::ColdIaObjects.as_str(), "s3.cold_ia_objects");
    assert_eq!(
        CheckId::ArchiveRetrievalBreakeven.as_str(),
        "s3.archive_retrieval_break_even"
    );
    let [cold_row, archive_row] = POLICY_TABLE;
    assert_eq!(cold_row.id, CheckId::ColdIaObjects);
    assert_eq!(cold_row.eligible_kind, "s3-object");
    assert_eq!(
        cold_row.eligible_classes,
        &[StorageClass::StandardIa, StorageClass::OneZoneIa]
    );
    assert_eq!(
        cold_row.aws_source,
        "S3 inventory/access logs plus storage-class metadata and matching synthetic/catalog quote"
    );
    assert_eq!(cold_row.units, "GB-month, retrieval GB, access age days");
    assert_eq!(super::COLD_IA_MINIMUM_AGE_DAYS, 30);
    assert_eq!(super::REQUIRED_ACCESS_LOG_DAYS, 90);
    assert_eq!(
        cold_row.evidenced_signal,
        "object age at least 30d and zero accesses in a complete 90d window"
    );
    assert_eq!(
        cold_row.predicate,
        "age_days >= 30 && accesses_in_complete_90d == 0 && standard_cost > ia_storage_cost + retrieval_fee + remaining_minimum_charge"
    );
    assert_eq!(
        cold_row.exclusions,
        "active access, retrieval fee and minimum duration; owner compares same-period total before tier change"
    );
    assert_eq!(cold_row.remediation, Remediation::CompareStandardIa);
    assert_eq!(archive_row.id, CheckId::ArchiveRetrievalBreakeven);
    assert_eq!(archive_row.eligible_kind, "s3-object");
    assert_eq!(
        archive_row.eligible_classes,
        &[
            StorageClass::GlacierFlexibleRetrieval,
            StorageClass::DeepArchive
        ]
    );
    assert_eq!(
        archive_row.aws_source,
        "S3 inventory/access logs plus storage/retrieval/minimum-duration quote"
    );
    assert_eq!(archive_row.units, "GB-month, retrieval GB, USD/period");
    assert_eq!(
        archive_row.evidenced_signal,
        "archive storage plus retrieval and remaining minimum-duration charge is below current storage cost"
    );
    assert_eq!(
        archive_row.predicate,
        "age_days >= minimum_duration_days && current_cost > archive_cost + retrieval_cost + remaining_minimum_charge"
    );
    assert_eq!(
        archive_row.exclusions,
        "unknown restore fee/minimum duration; owner compares total cost and restore latency"
    );
    assert_eq!(
        archive_row.remediation,
        Remediation::CompareArchiveAndRestore
    );
}

#[test]
fn missing_scope_is_partial_for_both_ids_at_record_boundary() {
    let evidence = [
        ObjectEvidence {
            scope_complete: false,
            ..cold(71)
        },
        ObjectEvidence {
            scope_complete: false,
            ..archive(72)
        },
    ];
    let items = super::consumer::evaluate_ws304(&evidence).unwrap();
    assert_eq!(items.len(), 2);
    assert_eq!(items[0].check(), CheckId::ColdIaObjects);
    assert_eq!(
        items[0].result().disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );
    assert_eq!(items[1].check(), CheckId::ArchiveRetrievalBreakeven);
    assert_eq!(
        items[1].result().disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingDependencyScope)
    );

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 1, b"account").unwrap();
    assert_eq!(log.entries().len(), 2);
    assert!(log.entries().iter().all(|finding| {
        finding.envelope().coverage_class() == CoverageClass::Partial
            && finding.envelope().reason_code() == ReasonCode::PartialCoverage
    }));
}

#[test]
fn cold_ia_contract_positive_oldest_bucket_near_miss_and_incomplete_coverage() {
    let positive = evaluate_check(CheckId::ColdIaObjects, cold(1));
    assert_eq!(
        positive.disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
    assert_eq!(
        positive.economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 8_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    assert_eq!(positive.remediation, Some(Remediation::CompareStandardIa));

    let positive_after_measured_retrieval_and_minimum_charge = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            retrieval_volume_milligi_b: Some(100),
            remaining_minimum_charge_micros: Some(500),
            ..cold(15)
        },
    );
    assert_eq!(
        positive_after_measured_retrieval_and_minimum_charge.economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 6_500,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    let exact_break_even = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            retrieval_volume_milligi_b: Some(100),
            retrieval_rate_micros_per_gib: Some(80_000),
            ..cold(16)
        },
    );
    assert_eq!(
        exact_break_even.disposition,
        Disposition::NoFinding(NoFindingReason::NoPositiveSavings)
    );
    let zero_retrieval_needs_no_rate = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            retrieval_rate_micros_per_gib: None,
            ..cold(10)
        },
    );
    assert_eq!(
        zero_retrieval_needs_no_rate.economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 8_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    for missing in [
        ObjectEvidence {
            retrieval_volume_milligi_b: None,
            ..cold(11)
        },
        ObjectEvidence {
            remaining_minimum_charge_micros: None,
            ..cold(12)
        },
        ObjectEvidence {
            retrieval_log_days_complete: Some(89),
            ..cold(13)
        },
    ] {
        assert!(matches!(
            evaluate_check(CheckId::ColdIaObjects, missing).disposition,
            Disposition::NotAssessed(_)
        ));
    }
    let nonzero_retrieval_needs_rate = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            retrieval_volume_milligi_b: Some(1),
            retrieval_rate_micros_per_gib: None,
            ..cold(14)
        },
    );
    assert_eq!(
        nonzero_retrieval_needs_rate.disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate)
    );

    let near = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            accesses_in_window: Some(1),
            ..cold(2)
        },
    );
    assert_eq!(
        near.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse)
    );
    assert_eq!(
        near.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    let incomplete = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            access_log_days_complete: Some(89),
            ..cold(3)
        },
    );
    assert_eq!(
        incomplete.disposition,
        Disposition::NotAssessed(NotAssessedReason::IncompleteAccessLogs {
            required_days: 90,
            complete_days: 89
        })
    );
    assert_eq!(
        incomplete.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(
        evaluate_check(
            CheckId::ColdIaObjects,
            ObjectEvidence {
                object_age_days: Some(29),
                ..cold(4)
            }
        )
        .disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse)
    );
    assert!(super::flux_core::cold_ia_predicate(30, 90, 0));
    assert!(!super::flux_core::cold_ia_predicate(30, 90, 1));
    assert!(!super::flux_core::cold_ia_predicate(30, 89, 0));
}

#[test]
fn archive_contract_positive_near_miss_and_missing_cost_inputs() {
    let positive = evaluate_check(CheckId::ArchiveRetrievalBreakeven, archive(1));
    assert_eq!(
        positive.disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
    assert_eq!(
        positive.economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 15_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    assert_eq!(
        positive.remediation,
        Some(Remediation::CompareArchiveAndRestore)
    );

    let near = evaluate_check(
        CheckId::ArchiveRetrievalBreakeven,
        ObjectEvidence {
            retrieval_rate_micros_per_gib: Some(170_000),
            ..archive(2)
        },
    );
    assert_eq!(
        near.disposition,
        Disposition::NoFinding(NoFindingReason::NoPositiveSavings)
    );
    assert_eq!(
        near.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoPositiveSavings)
    );
    for missing in [
        ObjectEvidence {
            retrieval_volume_milligi_b: None,
            ..archive(3)
        },
        ObjectEvidence {
            retrieval_rate_micros_per_gib: None,
            ..archive(4)
        },
        ObjectEvidence {
            remaining_minimum_charge_micros: None,
            ..archive(5)
        },
    ] {
        let result = evaluate_check(CheckId::ArchiveRetrievalBreakeven, missing);
        assert!(matches!(result.disposition, Disposition::NotAssessed(_)));
        assert_eq!(
            result.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
    }
    assert_eq!(
        evaluate_check(
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                object_age_days: Some(89),
                ..archive(6)
            }
        )
        .disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse)
    );
    assert_eq!(
        evaluate_check(
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                object_age_days: Some(90),
                ..archive(7)
            }
        )
        .disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
}

#[test]
fn one_zone_and_glacier_flexible_classes_are_eligible_and_obey_boundaries() {
    let one_zone = ObjectEvidence {
        storage_class: StorageClass::OneZoneIa,
        ..cold(1)
    };
    assert_eq!(
        evaluate_check(CheckId::ColdIaObjects, one_zone).disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
    assert_eq!(
        evaluate_check(
            CheckId::ColdIaObjects,
            ObjectEvidence {
                object_age_days: Some(29),
                ..one_zone
            }
        )
        .disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse)
    );
    let glacier = ObjectEvidence {
        storage_class: StorageClass::GlacierFlexibleRetrieval,
        ..archive(2)
    };
    assert_eq!(
        evaluate_check(CheckId::ArchiveRetrievalBreakeven, glacier).disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
    assert_eq!(
        evaluate_check(
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                object_age_days: Some(89),
                ..glacier
            }
        )
        .disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse)
    );
}

#[test]
fn missing_archive_retrieval_rate_is_unpriced_through_public_consumer_and_csv() {
    let evidence = ObjectEvidence {
        retrieval_rate_micros_per_gib: None,
        ..archive(21)
    };
    let items = super::consumer::evaluate_ws304(&[evidence]).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].check(), CheckId::ArchiveRetrievalBreakeven);
    assert_eq!(
        items[0].result().disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate)
    );
    assert_eq!(
        items[0].pricing_evidence(),
        super::consumer::PricingEvidenceStatus::NotRequired
    );
    let mut fabricated_result = items[0].result();
    fabricated_result.economic_effect = EconomicEffect::AvoidableSavings {
        amount_micros: 1,
        quote_source: QuoteSource::SyntheticFixture,
    };
    assert!(matches!(
        fabricated_result.economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 1,
            ..
        }
    ));
    assert_eq!(
        items[0].result().economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert!(
        super::consumer::publish_ws304_savings(&items)
            .lines
            .is_empty()
    );

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 1, b"account").unwrap();
    assert_eq!(log.entries().len(), 1);
    assert_eq!(
        log.entries()[0].envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        log.entries()[0].envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    assert_eq!(
        log.entries()[0].envelope().amount_basis(),
        crate::evidence::fact::AmountBasis::Absent
    );
}

#[test]
fn retention_lock_blocks_cleanup_guidance_without_erasing_waste_finding() {
    let unlocked = evaluate_check(CheckId::ColdIaObjects, cold(1));
    let locked = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            retention_locked: true,
            ..cold(1)
        },
    );
    assert_eq!(unlocked.remediation, Some(Remediation::CompareStandardIa));
    assert_eq!(
        unlocked.economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 8_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    assert_eq!(
        locked.disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
    assert_eq!(locked.remediation, None);
    assert_eq!(
        locked.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}

#[test]
fn evidence_envelopes_preserve_partial_and_complete_cases() {
    let mut log = FindingLog::new();
    let evidence = [
        cold(1),
        ObjectEvidence {
            subject_id: 2,
            scope_complete: false,
            ..cold(2)
        },
        ObjectEvidence {
            subject_id: 3,
            access_log_days_complete: Some(89),
            ..cold(3)
        },
        ObjectEvidence {
            subject_id: 4,
            accesses_in_window: Some(1),
            ..cold(4)
        },
    ];
    let items = super::consumer::evaluate_ws304(&evidence).unwrap();
    record_ws304_findings(&mut log, &items, 1, b"account").unwrap();
    assert_eq!(log.entries().len(), 4);
    let envelopes: Vec<_> = log
        .entries()
        .iter()
        .map(|finding| {
            (
                finding.envelope().coverage_class(),
                finding.envelope().reason_code(),
            )
        })
        .collect();
    assert_eq!(envelopes[0], (CoverageClass::Fresh, ReasonCode::None));
    assert_eq!(
        envelopes[1],
        (CoverageClass::Partial, ReasonCode::PartialCoverage)
    );
    assert_eq!(
        envelopes[2],
        (CoverageClass::Partial, ReasonCode::PartialCoverage)
    );
    assert_eq!(envelopes[3], (CoverageClass::Fresh, ReasonCode::None));
}

#[test]
fn evaluator_accepts_512_distinct_objects_and_rejects_513() {
    let accepted: Vec<_> = (0..MAX_WS304_OBJECTS as i128).map(cold).collect();
    assert_eq!(evaluate_ws304(&accepted).unwrap().len(), MAX_WS304_OBJECTS);
    let rejected: Vec<_> = (0..=MAX_WS304_OBJECTS as i128).map(cold).collect();
    assert_eq!(
        evaluate_ws304(&rejected),
        Err(EvaluationError::TooManyObjects {
            actual: 513,
            max: 512
        })
    );
}

#[test]
fn publication_deduplicates_repeated_items_and_rejects_conflicts() {
    let items = super::consumer::evaluate_ws304(&[cold(90)]).unwrap();
    assert_eq!(items.len(), 1);

    let single = super::consumer::publish_ws304_savings(&items);
    let duplicate = super::consumer::publish_ws304_savings(&[items[0], items[0]]);
    assert_eq!(duplicate, single);

    let conflict = super::consumer::evaluate_ws304(&[ObjectEvidence {
        accesses_in_window: Some(1),
        ..cold(90)
    }])
    .unwrap();
    assert_eq!(conflict.len(), 1);
    assert!(
        super::consumer::publish_ws304_savings(&[items[0], conflict[0]])
            .lines
            .is_empty()
    );
}
