#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, EvidenceReference, FactError, FindingLog,
};
use inventory_assessment::waste::ws307::{
    AnalyticsExportEvidence, CheckId, Classification, EconomicEffect, Evidence,
    InventoryDestinationEvidence, NoEconomicClaimReason, NoFindingReason, NotAssessedReason,
    Observation, RecordedAssessment, RetentionStatus, assess, assess_observation,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

fn resource(kind: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("account"),
        region: Region::parse("us-east-1").expect("region"),
        kind: Kind::parse(kind).expect("kind"),
        id: ResourceId::parse("bucket-1").expect("resource id"),
    }
}

fn reference() -> EvidenceReference {
    EvidenceReference::from_bytes([7; 32])
}

fn destination() -> InventoryDestinationEvidence<'static> {
    InventoryDestinationEvidence {
        subject: Some(b"bucket-1"),
        object_count: Some(0),
        configuration_history_complete: true,
        configuration_history_days: 90,
        active_inventory_config_in_window: Some(false),
        active_report_destination: Some(false),
        listing_complete: true,
        lookback_days: 90,
        retention: RetentionStatus::Inactive,
    }
}

fn exports() -> AnalyticsExportEvidence<'static> {
    AnalyticsExportEvidence {
        subject: Some(b"bucket-1"),
        exports_generated: Some(2),
        consumer_reads: Some(0),
        registered_consumer_scope_complete: true,
        registered_consumer_scope_days: 90,
        registered_consumers: Some(0),
        access_logs_complete: true,
        lookback_days: 90,
        retention: RetentionStatus::Inactive,
    }
}

fn observe<'a>(
    resource: &'a ResourceKey,
    check: CheckId,
    evidence: Evidence<'a>,
) -> Observation<'a> {
    Observation {
        resource,
        check,
        evidence,
        evidence_reference: reference(),
        period: 90,
        observed_at_ms: 1_700_000_000_000,
    }
}

fn assess_one(
    resource: &ResourceKey,
    check: CheckId,
    evidence: Evidence<'_>,
) -> Result<(FindingLog, RecordedAssessment), FactError> {
    let mut log = FindingLog::new();
    let result = assess_observation(&mut log, observe(resource, check, evidence))?;
    Ok((log, result))
}

#[test]
fn exact_ids_and_unpriced_findings_survive_the_consumer_boundary() -> Result<(), FactError> {
    let resource = resource("AWS::S3::Bucket");
    let mut log = FindingLog::new();
    let empty = assess_observation(
        &mut log,
        observe(
            &resource,
            CheckId::EmptyInventoryDestination,
            Evidence::InventoryDestination(destination()),
        ),
    )?;
    let unconsumed = assess_observation(
        &mut log,
        observe(
            &resource,
            CheckId::UnconsumedAnalyticsExports,
            Evidence::AnalyticsExport(exports()),
        ),
    )?;
    assert_eq!(empty.classification, Classification::Finding);
    assert_eq!(unconsumed.classification, Classification::Finding);
    assert_eq!(
        CheckId::EmptyInventoryDestination.as_str(),
        "s3.empty_inventory_destination"
    );
    assert_eq!(
        CheckId::UnconsumedAnalyticsExports.as_str(),
        "s3.unconsumed_analytics_exports"
    );
    for result in [empty, unconsumed] {
        assert_eq!(
            result.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
        );
        assert_eq!(result.finding, Some(DedupOutcome::Added));
    }
    let entries = log.entries();
    assert_eq!(entries.len(), 2);
    assert!(entries.iter().all(|finding| {
        finding.envelope().amount_basis() == AmountBasis::Uncertain { usd_micros: 0 }
    }));
    Ok(())
}

#[test]
fn active_counterexamples_and_incomplete_evidence_do_not_become_savings() -> Result<(), FactError> {
    let resource = resource("AWS::S3::Bucket");
    let active = InventoryDestinationEvidence {
        active_inventory_config_in_window: Some(true),
        ..destination()
    };
    let (_, result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(active),
    )?;
    assert_eq!(
        result.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );

    let incomplete = InventoryDestinationEvidence {
        listing_complete: false,
        ..destination()
    };
    let (_, next_result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(incomplete),
    )?;
    assert_eq!(
        next_result.classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteListing)
    );

    let wrong_window = InventoryDestinationEvidence {
        lookback_days: 89,
        ..destination()
    };
    let (_, assessment_result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(wrong_window),
    )?;
    assert_eq!(
        assessment_result.classification,
        Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    );

    let history_missing = InventoryDestinationEvidence {
        configuration_history_complete: false,
        ..destination()
    };
    let (_, assessment) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(history_missing),
    )?;
    assert_eq!(
        assessment.classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteConfigurationHistory)
    );

    let short_config_history = InventoryDestinationEvidence {
        configuration_history_days: 89,
        ..destination()
    };
    let (_, check_outcome) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(short_config_history),
    )?;
    assert_eq!(
        check_outcome.classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteConfigurationHistory)
    );

    let missing_config_history = InventoryDestinationEvidence {
        active_inventory_config_in_window: None,
        ..destination()
    };
    let (_, verdict) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(missing_config_history),
    )?;
    assert_eq!(
        verdict.classification,
        Classification::NotAssessed(NotAssessedReason::MissingInventoryConfig)
    );

    let missing_report_status = InventoryDestinationEvidence {
        active_report_destination: None,
        ..destination()
    };
    let (_, next_result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(missing_report_status),
    )?;
    assert_eq!(
        next_result.classification,
        Classification::NotAssessed(NotAssessedReason::MissingReportDestinationStatus)
    );
    let active_in_history = InventoryDestinationEvidence {
        active_inventory_config_in_window: Some(true),
        ..destination()
    };
    let (_, resource_finding) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(active_in_history),
    )?;
    assert_eq!(
        resource_finding.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );

    let active_report_destination = InventoryDestinationEvidence {
        active_report_destination: Some(true),
        ..destination()
    };
    let (_, incoming_result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(active_report_destination),
    )?;
    assert_eq!(
        incoming_result.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );

    let read = AnalyticsExportEvidence {
        consumer_reads: Some(1),
        ..exports()
    };
    let (_, resource_outcome) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(read),
    )?;
    assert_eq!(
        resource_outcome.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );

    let missing_logs = AnalyticsExportEvidence {
        access_logs_complete: false,
        ..exports()
    };
    let (_, resource_check) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(missing_logs),
    )?;
    assert_eq!(
        resource_check.classification,
        Classification::NotAssessed(NotAssessedReason::MissingAccessLogs)
    );

    let registered_consumer = AnalyticsExportEvidence {
        registered_consumers: Some(1),
        ..exports()
    };
    let (_, resource_assessment) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(registered_consumer),
    )?;
    assert_eq!(
        resource_assessment.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );

    let short_consumer_scope = AnalyticsExportEvidence {
        registered_consumer_scope_days: 89,
        ..exports()
    };
    let (_, assessment_verdict) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(short_consumer_scope),
    )?;
    assert_eq!(
        assessment_verdict.classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteRegisteredConsumerScope)
    );

    let missing_consumer_scope = AnalyticsExportEvidence {
        registered_consumer_scope_complete: false,
        ..exports()
    };
    let (_, assessment_outcome) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(missing_consumer_scope),
    )?;
    assert_eq!(
        assessment_outcome.classification,
        Classification::NotAssessed(NotAssessedReason::IncompleteRegisteredConsumerScope)
    );

    let missing_consumer_count = AnalyticsExportEvidence {
        registered_consumers: None,
        ..exports()
    };
    let (_, resource_verdict) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(missing_consumer_count),
    )?;
    assert_eq!(
        resource_verdict.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRegisteredConsumerCount)
    );
    Ok(())
}

#[test]
fn both_checks_require_exact_90_day_coverage_and_inactive_retention() -> Result<(), FactError> {
    let resource = resource("AWS::S3::Bucket");
    for days in [89, 90, 91] {
        let inventory = InventoryDestinationEvidence {
            lookback_days: days,
            ..destination()
        };
        let (_, result) = assess_one(
            &resource,
            CheckId::EmptyInventoryDestination,
            Evidence::InventoryDestination(inventory),
        )?;
        if days == 90 {
            assert_eq!(result.classification, Classification::Finding);
        } else {
            assert_eq!(
                result.classification,
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            );
        }

        let analytics = AnalyticsExportEvidence {
            lookback_days: days,
            ..exports()
        };
        let (_, next_result) = assess_one(
            &resource,
            CheckId::UnconsumedAnalyticsExports,
            Evidence::AnalyticsExport(analytics),
        )?;
        if days == 90 {
            assert_eq!(next_result.classification, Classification::Finding);
        } else {
            assert_eq!(
                next_result.classification,
                Classification::NotAssessed(NotAssessedReason::InvalidLookback)
            );
        }
    }

    for days in [89, 90, 91] {
        let inventory = InventoryDestinationEvidence {
            configuration_history_days: days,
            ..destination()
        };
        let (_, result) = assess_one(
            &resource,
            CheckId::EmptyInventoryDestination,
            Evidence::InventoryDestination(inventory),
        )?;
        if days == 90 {
            assert_eq!(result.classification, Classification::Finding);
        } else {
            assert_eq!(
                result.classification,
                Classification::NotAssessed(NotAssessedReason::IncompleteConfigurationHistory)
            );
        }

        let analytics = AnalyticsExportEvidence {
            registered_consumer_scope_days: days,
            ..exports()
        };
        let (_, next_result) = assess_one(
            &resource,
            CheckId::UnconsumedAnalyticsExports,
            Evidence::AnalyticsExport(analytics),
        )?;
        if days == 90 {
            assert_eq!(next_result.classification, Classification::Finding);
        } else {
            assert_eq!(
                next_result.classification,
                Classification::NotAssessed(NotAssessedReason::IncompleteRegisteredConsumerScope)
            );
        }
    }

    let nonempty_inventory = InventoryDestinationEvidence {
        object_count: Some(1),
        ..destination()
    };
    let (_, result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(nonempty_inventory),
    )?;
    assert_eq!(
        result.classification,
        Classification::NoFinding(NoFindingReason::PredicateFalse)
    );

    let inventory = InventoryDestinationEvidence {
        retention: RetentionStatus::Active,
        ..destination()
    };
    let (_, next_result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(inventory),
    )?;
    assert_eq!(
        next_result.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );

    let analytics = AnalyticsExportEvidence {
        retention: RetentionStatus::Active,
        ..exports()
    };
    let (_, check_finding) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(analytics),
    )?;
    assert_eq!(
        check_finding.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );
    Ok(())
}

#[test]
fn analytics_without_exports_or_retention_evidence_is_not_a_finding() -> Result<(), FactError> {
    let resource = resource("AWS::S3::Bucket");
    let no_exports = AnalyticsExportEvidence {
        exports_generated: Some(0),
        ..exports()
    };
    let (_, result) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(no_exports),
    )?;
    assert_eq!(
        result.classification,
        Classification::NoFinding(NoFindingReason::PredicateFalse)
    );

    let missing_exports = AnalyticsExportEvidence {
        exports_generated: None,
        ..exports()
    };
    let (_, next_result) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(missing_exports),
    )?;
    assert_eq!(
        next_result.classification,
        Classification::NotAssessed(NotAssessedReason::MissingExportCount)
    );

    let missing_retention = AnalyticsExportEvidence {
        retention: RetentionStatus::Unknown,
        ..exports()
    };
    let inventory_missing_retention = InventoryDestinationEvidence {
        retention: RetentionStatus::Unknown,
        ..destination()
    };
    let (_, inventory_check) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(inventory_missing_retention),
    )?;
    assert_eq!(
        inventory_check.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRetentionStatus)
    );

    let (_, analytics_finding) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(missing_retention),
    )?;
    assert_eq!(
        analytics_finding.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRetentionStatus)
    );
    Ok(())
}
#[test]
fn missing_fields_and_subject_mismatch_are_not_assessed() -> Result<(), FactError> {
    let resource = resource("AWS::S3::Bucket");
    let missing_count = InventoryDestinationEvidence {
        object_count: None,
        ..destination()
    };
    let (_, result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(missing_count),
    )?;
    assert_eq!(
        result.classification,
        Classification::NotAssessed(NotAssessedReason::MissingObjectCount)
    );

    let missing_reads = AnalyticsExportEvidence {
        consumer_reads: None,
        ..exports()
    };
    let (_, next_result) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(missing_reads),
    )?;
    assert_eq!(
        next_result.classification,
        Classification::NotAssessed(NotAssessedReason::MissingConsumerReads)
    );

    let wrong_subject = InventoryDestinationEvidence {
        subject: Some(b"another-bucket"),
        ..destination()
    };
    let wrong_export_subject = AnalyticsExportEvidence {
        subject: Some(b"another-bucket"),
        ..exports()
    };
    let (_, resource_result) = assess_one(
        &resource,
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(wrong_export_subject),
    )?;
    assert_eq!(
        resource_result.classification,
        Classification::NotAssessed(NotAssessedReason::MissingExportManifest)
    );
    let (_, inventory_result) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(wrong_subject),
    )?;
    assert_eq!(
        inventory_result.classification,
        Classification::NotAssessed(NotAssessedReason::MissingDestination)
    );
    Ok(())
}

#[test]
fn wrong_kind_or_check_is_not_eligible_and_duplicate_is_idempotent() -> Result<(), FactError> {
    let wrong_kind = resource("AWS::S3::Object");
    let (log, result) = assess_one(
        &wrong_kind,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(destination()),
    )?;
    assert_eq!(result.classification, Classification::NotEligible);
    assert!(result.finding.is_none());
    assert!(log.entries().is_empty());

    let resource = resource("AWS::S3::Bucket");
    let (mut next_log, first) = assess_one(
        &resource,
        CheckId::EmptyInventoryDestination,
        Evidence::InventoryDestination(destination()),
    )?;
    assert_eq!(first.finding, Some(DedupOutcome::Added));
    let duplicate = assess_observation(
        &mut next_log,
        observe(
            &resource,
            CheckId::EmptyInventoryDestination,
            Evidence::InventoryDestination(destination()),
        ),
    )?;
    assert!(matches!(
        duplicate.finding,
        Some(DedupOutcome::Duplicate { .. })
    ));
    assert_eq!(next_log.entries().len(), 1);
    Ok(())
}

#[test]
fn one_log_keeps_single_entry_through_reject_recover_and_adverse() -> Result<(), FactError> {
    let resource = resource("AWS::S3::Bucket");
    let check = CheckId::EmptyInventoryDestination;
    let at = |evidence: InventoryDestinationEvidence<'static>, observed_at_ms: u64| Observation {
        resource: &resource,
        check,
        evidence: Evidence::InventoryDestination(evidence),
        evidence_reference: reference(),
        period: 90,
        observed_at_ms,
    };
    let mut log = FindingLog::new();

    let rejected = InventoryDestinationEvidence {
        listing_complete: false,
        ..destination()
    };
    assess_observation(&mut log, at(rejected, 1))?;
    assert_eq!(log.len(), 1);
    assert_eq!(
        log.entries()[0].envelope().coverage_class(),
        CoverageClass::NoCoverage
    );

    let recovered = assess_observation(&mut log, at(destination(), 2))?;
    assert_eq!(recovered.classification, Classification::Finding);
    assert_eq!(log.len(), 1);

    let adverse = InventoryDestinationEvidence {
        active_inventory_config_in_window: Some(true),
        ..destination()
    };
    let result = assess_observation(&mut log, at(adverse, 3))?;
    assert_eq!(
        result.classification,
        Classification::NoFinding(NoFindingReason::ActiveCounterexample)
    );
    assert!(matches!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(_)
    ));
    assert!(result.finding.is_some());
    assert_eq!(log.len(), 1);
    Ok(())
}

#[test]
fn direct_classifier_keeps_export_no_export_as_no_finding() {
    let no_exports = AnalyticsExportEvidence {
        exports_generated: Some(0),
        ..exports()
    };
    let result = assess(
        CheckId::UnconsumedAnalyticsExports,
        Evidence::AnalyticsExport(no_exports),
        0,
    );
    assert_eq!(
        result.classification,
        Classification::NoFinding(NoFindingReason::PredicateFalse)
    );
    assert_eq!(
        result.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
}
