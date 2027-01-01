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

use std::error::Error;

use inventory_assessment::evidence::fact::{CoverageClass, FindingLog, ReasonCode};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::ws304::{
    CheckId, Disposition, EconomicEffect, FindingClass, NoEconomicClaimReason, NoFindingReason,
    NotAssessedReason, ObjectEvidence, ProjectionError, QuoteSource, Remediation, StorageClass,
    evaluate_check, evaluate_ws304, project_ws304_savings, record_ws304_findings, row_for,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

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

fn resource_key(subject_id: i128) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse(&format!("s3-obj-{subject_id}"))?,
    })
}

fn report_view<'a>(
    log: &'a FindingLog,
    resources: &'a [ResourceKey],
) -> Result<(AssessmentView<'a>, ShareSafeReport<'a>), Box<dyn Error>> {
    let mut builder = ViewBuilder::new();
    for (check, section_id) in [
        (CheckId::ColdIaObjects, "ws304-cold"),
        (CheckId::ArchiveRetrievalBreakeven, "ws304-archive"),
    ] {
        let findings = log
            .entries()
            .iter()
            .filter(|finding| finding.rule_id() == check.as_str().as_bytes())
            .collect::<Vec<_>>();
        if findings.is_empty() {
            continue;
        }
        let mut coverage = Vec::new();
        let mut source_links = Vec::new();
        let mut bindings = Vec::new();
        for finding in &findings {
            let resource = resources
                .iter()
                .find(|resource| resource.id.as_str().as_bytes() == finding.subject_key())
                .ok_or("finding has no matching resource")?;
            let source = finding.evidence_source();
            if !coverage
                .iter()
                .any(|entry: &ResourceCoverageEvidence<'_>| entry.resource() == resource)
            {
                coverage.push(ResourceCoverageEvidence::new(
                    resource,
                    inventory_assessment::evidence::fact::Eligibility::Eligible,
                    true,
                    source,
                ));
            }
            if !source_links
                .iter()
                .any(|(key, linked_source): &(&ResourceKey, &[u8])| {
                    *key == resource && *linked_source == source
                })
            {
                source_links.push((resource, source));
            }
            bindings.push(FindingResourceBinding::new(finding, resource));
        }
        let resource_count = u32::try_from(coverage.len())?;
        builder.add_section_with_finding_resources(
            SectionInput {
                id: section_id,
                status: SectionStatus::Partial,
                findings: &findings,
                eligible_resources: ResourceDenominator::Known {
                    eligible: resource_count,
                    observed: resource_count,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &source_links,
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            },
            &bindings,
        )?;
    }
    if log.entries().is_empty() {
        return Err("report view requires at least one finding".into());
    }
    let view = builder.finish();
    let policy = RedactionPolicy::new(&[], &[], &[]).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    Ok((view, safe))
}

#[test]
fn exact_public_check_ids_are_independent() -> Result<(), Box<dyn Error>> {
    let cold_items = evaluate_ws304(&[cold(1)])?;
    assert_eq!(cold_items.len(), 1);
    assert_eq!(cold_items[0].check(), CheckId::ColdIaObjects);
    assert_eq!(cold_items[0].check().as_str(), "s3.cold_ia_objects");
    assert_eq!(
        cold_items[0].result().disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
    assert_eq!(
        cold_items[0].result().economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 8_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    assert_eq!(
        cold_items[0].result().remediation,
        Some(Remediation::CompareStandardIa)
    );
    let archive_items = evaluate_ws304(&[archive(2)])?;
    assert_eq!(archive_items.len(), 1);
    assert_eq!(
        archive_items[0].check().as_str(),
        "s3.archive_retrieval_break_even"
    );
    assert_eq!(
        archive_items[0].result().economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 15_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    assert_eq!(row_for(CheckId::ColdIaObjects).id, CheckId::ColdIaObjects);
    assert_eq!(
        row_for(CheckId::ArchiveRetrievalBreakeven).id,
        CheckId::ArchiveRetrievalBreakeven
    );
    Ok(())
}

#[test]
fn cold_ia_contract_matches_positive_adverse_and_incomplete_window() {
    assert_eq!(
        evaluate_check(CheckId::ColdIaObjects, cold(1)).economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 8_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    let adverse = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            accesses_in_window: Some(1),
            ..cold(2)
        },
    );
    assert_eq!(
        adverse.disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse)
    );
    assert_eq!(
        adverse.economic_effect,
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
}

#[test]
fn archive_contract_matches_positive_adverse_and_insufficient_evidence() {
    assert_eq!(
        evaluate_check(CheckId::ArchiveRetrievalBreakeven, archive(1)).economic_effect,
        EconomicEffect::AvoidableSavings {
            amount_micros: 15_000,
            quote_source: QuoteSource::SyntheticFixture
        }
    );
    let adverse = evaluate_check(
        CheckId::ArchiveRetrievalBreakeven,
        ObjectEvidence {
            retrieval_rate_micros_per_gib: Some(170_000),
            ..archive(2)
        },
    );
    assert_eq!(
        adverse.disposition,
        Disposition::NoFinding(NoFindingReason::NoPositiveSavings)
    );
    assert_eq!(
        adverse.economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoPositiveSavings)
    );
    for evidence in [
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
        let result = evaluate_check(CheckId::ArchiveRetrievalBreakeven, evidence);
        assert!(matches!(result.disposition, Disposition::NotAssessed(_)));
        assert_eq!(
            result.economic_effect,
            EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
        );
    }
}

#[test]
fn eligible_storage_classes_and_exact_age_boundaries_are_enforced() {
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
fn missing_archive_retrieval_rate_projects_no_savings_then_recovers() -> Result<(), Box<dyn Error>>
{
    let missing = ObjectEvidence {
        retrieval_rate_micros_per_gib: None,
        ..archive(41)
    };
    let missing_items = evaluate_ws304(&[missing])?;
    assert_eq!(missing_items.len(), 1);
    assert_eq!(missing_items[0].check(), CheckId::ArchiveRetrievalBreakeven);
    assert_eq!(
        missing_items[0].result().disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate)
    );
    assert_eq!(
        missing_items[0].pricing_evidence(),
        inventory_assessment::waste::ws304::PricingEvidenceStatus::NotRequired
    );
    let mut missing_log = FindingLog::new();
    record_ws304_findings(&mut missing_log, &missing_items, 1, b"account")?;
    assert_eq!(missing_log.entries().len(), 1);
    let missing_resource = [resource_key(41)?];
    let (missing_view, missing_safe) = report_view(&missing_log, &missing_resource)?;
    assert_eq!(
        project_ws304_savings(&missing_view, &missing_safe, &missing_items, 1)?,
        SAVINGS_CSV_HEADER
    );

    let recovered_items = evaluate_ws304(&[archive(41)])?;
    assert_eq!(recovered_items.len(), 1);
    assert_eq!(
        recovered_items[0].result().disposition,
        Disposition::Finding {
            class: FindingClass::Waste
        }
    );
    assert!(matches!(
        recovered_items[0].result().economic_effect,
        EconomicEffect::AvoidableSavings { .. }
    ));
    let mut recovered_log = FindingLog::new();
    record_ws304_findings(&mut recovered_log, &recovered_items, 2, b"account")?;
    let recovered_resource = [resource_key(41)?];
    let (recovered_view, recovered_safe) = report_view(&recovered_log, &recovered_resource)?;
    let csv = project_ws304_savings(&recovered_view, &recovered_safe, &recovered_items, 2)?;
    assert_eq!(csv.lines().count(), 2);
    Ok(())
}

#[test]
fn priced_items_do_not_bind_to_absent_or_earlier_period_views() -> Result<(), Box<dyn Error>> {
    let keys = [resource_key(41)?];
    let missing = ObjectEvidence {
        retrieval_rate_micros_per_gib: None,
        ..archive(41)
    };
    let missing_items = evaluate_ws304(&[missing])?;
    let priced_items = evaluate_ws304(&[archive(41)])?;

    let mut missing_log = FindingLog::new();
    record_ws304_findings(&mut missing_log, &missing_items, 1, b"account")?;
    let (missing_view, missing_safe) = report_view(&missing_log, &keys)?;
    assert!(matches!(
        project_ws304_savings(&missing_view, &missing_safe, &priced_items, 1),
        Err(ProjectionError::UnboundEvidence)
    ));

    let mut priced_log = FindingLog::new();
    record_ws304_findings(&mut priced_log, &priced_items, 1, b"account")?;
    let (priced_view, priced_safe) = report_view(&priced_log, &keys)?;
    assert!(matches!(
        project_ws304_savings(&priced_view, &priced_safe, &priced_items, 2),
        Err(ProjectionError::UnboundEvidence)
    ));
    assert_eq!(
        project_ws304_savings(&priced_view, &priced_safe, &missing_items, 2)?,
        SAVINGS_CSV_HEADER
    );
    Ok(())
}

#[test]
fn one_zone_and_glacier_are_eligible_through_record_and_project_boundaries()
-> Result<(), Box<dyn Error>> {
    let evidence = [
        ObjectEvidence {
            storage_class: StorageClass::OneZoneIa,
            ..cold(31)
        },
        ObjectEvidence {
            storage_class: StorageClass::GlacierFlexibleRetrieval,
            ..archive(32)
        },
    ];
    let items = evaluate_ws304(&evidence)?;
    assert_eq!(items.len(), 2);
    assert!(
        items
            .iter()
            .all(|item| matches!(item.result().disposition, Disposition::Finding { .. }))
    );
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 1, b"account")?;
    assert_eq!(log.entries().len(), 2);
    assert!(
        log.entries()
            .iter()
            .all(|finding| finding.envelope().coverage_class() == CoverageClass::Fresh)
    );
    let keys = [resource_key(31)?, resource_key(32)?];
    let (view, safe) = report_view(&log, &keys)?;
    let csv = project_ws304_savings(&view, &safe, &items, 1)?;
    assert_eq!(csv.lines().count(), 3);
    let near_misses = [
        ObjectEvidence {
            subject_id: 33,
            storage_class: StorageClass::OneZoneIa,
            object_age_days: Some(29),
            ..cold(33)
        },
        ObjectEvidence {
            subject_id: 34,
            storage_class: StorageClass::GlacierFlexibleRetrieval,
            object_age_days: Some(89),
            ..archive(34)
        },
    ];
    let near_items = evaluate_ws304(&near_misses)?;
    assert!(near_items.iter().all(|item| matches!(
        item.result().disposition,
        Disposition::NoFinding(NoFindingReason::PredicateFalse)
    )));
    let mut near_log = FindingLog::new();
    record_ws304_findings(&mut near_log, &near_items, 2, b"account")?;
    assert_eq!(near_log.entries().len(), 2);
    Ok(())
}

#[test]
fn retention_lock_blocks_remediation_and_savings_claim() -> Result<(), Box<dyn Error>> {
    let unlocked = evaluate_check(CheckId::ColdIaObjects, cold(1));
    let locked = evaluate_check(
        CheckId::ColdIaObjects,
        ObjectEvidence {
            retention_locked: true,
            ..cold(1)
        },
    );
    assert_eq!(unlocked.remediation, Some(Remediation::CompareStandardIa));
    assert!(matches!(
        unlocked.economic_effect,
        EconomicEffect::AvoidableSavings { .. }
    ));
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

    let unlocked_items = evaluate_ws304(&[cold(51)])?;
    let locked_items = evaluate_ws304(&[ObjectEvidence {
        retention_locked: true,
        ..cold(51)
    }])?;
    let mut unlocked_log = FindingLog::new();
    record_ws304_findings(&mut unlocked_log, &unlocked_items, 1, b"account")?;
    let unlocked_resource = [resource_key(51)?];
    let (unlocked_view, unlocked_safe) = report_view(&unlocked_log, &unlocked_resource)?;
    assert_eq!(
        project_ws304_savings(&unlocked_view, &unlocked_safe, &unlocked_items, 1)?
            .lines()
            .count(),
        2
    );
    let mut locked_log = FindingLog::new();
    record_ws304_findings(&mut locked_log, &locked_items, 1, b"account")?;
    let locked_resource = [resource_key(51)?];
    let (locked_view, locked_safe) = report_view(&locked_log, &locked_resource)?;
    assert!(locked_log.entries().iter().all(|finding| {
        finding.envelope().coverage_class() == CoverageClass::Fresh
            && finding.envelope().reason_code() == ReasonCode::None
            && matches!(
                finding.envelope().amount_basis(),
                inventory_assessment::evidence::fact::AmountBasis::Uncertain { usd_micros: 0 }
            )
    }));
    assert_eq!(
        project_ws304_savings(&locked_view, &locked_safe, &locked_items, 1)?,
        SAVINGS_CSV_HEADER
    );
    assert!(
        locked_items
            .iter()
            .all(|item| item.result().remediation.is_none())
    );
    Ok(())
}

#[test]
fn evidence_publication_marks_partial_and_incomplete_cases_and_csv_has_no_rows()
-> Result<(), Box<dyn Error>> {
    let evidence = [
        ObjectEvidence {
            subject_id: 10,
            scope_complete: false,
            ..cold(10)
        },
        ObjectEvidence {
            subject_id: 11,
            access_log_days_complete: Some(89),
            ..cold(11)
        },
    ];
    let items = evaluate_ws304(&evidence)?;
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 1, b"account")?;
    assert_eq!(log.entries().len(), 2);
    assert!(
        log.entries()
            .iter()
            .all(|finding| finding.envelope().coverage_class() == CoverageClass::Partial)
    );
    assert!(
        log.entries()
            .iter()
            .all(|finding| finding.envelope().reason_code() == ReasonCode::PartialCoverage)
    );
    assert!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&items)
            .lines
            .is_empty()
    );

    let keys = [resource_key(10)?, resource_key(11)?];
    let (view, safe) = report_view(&log, &keys)?;
    let csv = project_ws304_savings(&view, &safe, &items, 1)?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn missing_archive_retrieval_rate_projects_no_report_csv_rows() -> Result<(), Box<dyn Error>> {
    let evidence = ObjectEvidence {
        retrieval_rate_micros_per_gib: None,
        ..archive(21)
    };
    let items = evaluate_ws304(&[evidence])?;
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].result().disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingRetrievalRate)
    );
    assert!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&items)
            .lines
            .is_empty()
    );

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &items, 1, b"account")?;
    assert_eq!(log.entries().len(), 1);
    assert_eq!(
        log.entries()[0].envelope().coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        log.entries()[0].envelope().reason_code(),
        ReasonCode::FieldAbsent
    );
    let keys = [resource_key(21)?];
    let (view, safe) = report_view(&log, &keys)?;
    let csv = project_ws304_savings(&view, &safe, &items, 1)?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn retention_and_duplicate_input_behavior_are_stable() -> Result<(), Box<dyn Error>> {
    let locked = ObjectEvidence {
        retention_locked: true,
        ..cold(1)
    };
    let items = evaluate_ws304(&[locked])?;
    assert_eq!(items[0].result().remediation, None);
    assert_eq!(
        items[0].result().economic_effect,
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::NoVerifiedOpportunity)
    );
    assert_eq!(evaluate_ws304(&[cold(2), cold(2)])?.len(), 1);
    assert!(
        evaluate_ws304(&[
            cold(2),
            ObjectEvidence {
                accesses_in_window: Some(1),
                ..cold(2)
            }
        ])
        .is_err()
    );
    Ok(())
}
