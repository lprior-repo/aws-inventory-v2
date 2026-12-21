//! External consumer coverage for the two deployed WS304 S3 checks.
//!
//! The production classifier has no authoritative, scoped S3 offer quote. Its
//! valid candidates therefore remain explicitly unpriced; these tests exercise
//! that result through the public evaluation, finding-log and report APIs rather
//! than manufacturing a price or using private test constructors.

use std::error::Error;

use inventory_assessment::evidence::fact::{Eligibility, FindingLog};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::ws304::{
    CheckId, Classification, NotAssessedReason, ObjectEvidence, PricingEvidenceStatus,
    PricingUnavailableReason, ResourceKind, StorageClass, Ws304Item, Ws304Policy, Ws304Rates,
    classify, evaluate_ws304, project_ws304_report, project_ws304_savings, record_ws304_findings,
    row_for,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const OBSERVED_AT_MS: i64 = 1_735_689_600_000;

fn object(
    subject_id: i128,
    storage_class: StorageClass,
    stored_gib: i128,
    last_accessed_days_ago: Option<i128>,
    retrieval_cost_month: Option<i128>,
) -> ObjectEvidence {
    ObjectEvidence {
        subject_id,
        resource_kind: ResourceKind::Object,
        storage_class,
        scope_complete: true,
        stored_gib: Some(stored_gib),
        last_accessed_days_ago,
        retrieval_cost_month,
        retention_locked: false,
    }
}

fn ia_object(stored_gib: i128) -> ObjectEvidence {
    object(42, StorageClass::StandardIa, stored_gib, Some(60), None)
}

fn archive_object(stored_gib: i128, retrieval_cost_month: i128) -> ObjectEvidence {
    object(
        7,
        StorageClass::DeepArchive,
        stored_gib,
        Some(120),
        Some(retrieval_cost_month),
    )
}

fn find_item<'a>(items: &'a [Ws304Item], subject_id: i128, check: CheckId) -> &'a Ws304Item {
    items
        .iter()
        .find(|item| item.subject_id == subject_id && item.check == check)
        .unwrap_or_else(|| panic!("missing WS304 item for subject {subject_id} and {check:?}"))
}

fn assert_unpriced(item: &Ws304Item, check: CheckId) {
    assert_eq!(item.check, check);
    assert_eq!(
        item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    assert_eq!(
        item.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
}

fn resource_key(subject_id: i128) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse(&format!("s3-obj-{subject_id}"))?,
    })
}

/// Build the real evidence view and share-safe report consumed by WS304's
/// projection API. Findings remain owned by `log`; resource keys are supplied
/// by the caller so the returned view has the same lifetime as the log.
fn report_view<'a>(
    log: &'a FindingLog,
    ia_key: &'a ResourceKey,
    archive_key: &'a ResourceKey,
) -> Result<(AssessmentView<'a>, ShareSafeReport<'a>), Box<dyn Error>> {
    let cold_source = row_for(CheckId::ColdIaObjects).aws_source.as_bytes();
    let archive_source = row_for(CheckId::ArchiveRetrievalBreakeven)
        .aws_source
        .as_bytes();
    let cold_findings = log
        .entries()
        .iter()
        .filter(|finding| finding.rule_id() == CheckId::ColdIaObjects.as_str().as_bytes())
        .collect::<Vec<_>>();
    let archive_findings = log
        .entries()
        .iter()
        .filter(|finding| {
            finding.rule_id() == CheckId::ArchiveRetrievalBreakeven.as_str().as_bytes()
        })
        .collect::<Vec<_>>();

    let mut builder = ViewBuilder::new();
    for (id, findings, source) in [
        ("ws304-cold-ia", &cold_findings, cold_source),
        ("ws304-archive-retrieval", &archive_findings, archive_source),
    ] {
        if findings.is_empty() {
            continue;
        }
        let coverage = [
            ResourceCoverageEvidence::new(ia_key, Eligibility::Eligible, true, source),
            ResourceCoverageEvidence::new(archive_key, Eligibility::Eligible, true, source),
        ];
        builder.add_section(SectionInput {
            id,
            status: SectionStatus::Partial,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &[(ia_key, source), (archive_key, source)],
            scope_explanations: &[],
            observed_at_ms: OBSERVED_AT_MS,
        })?;
    }
    let view = builder.finish();
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy)?;
    Ok((view, safe))
}

#[test]
fn public_evaluation_isolates_both_deployed_ids_and_unpriced_evidence() -> Result<(), Box<dyn Error>>
{
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);

    let ia_items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
    assert_eq!(ia_items.len(), 2);
    assert_unpriced(
        find_item(&ia_items, 42, CheckId::ColdIaObjects),
        CheckId::ColdIaObjects,
    );
    assert_eq!(
        find_item(&ia_items, 42, CheckId::ArchiveRetrievalBreakeven).classification,
        Classification::NotEligible
    );
    assert!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&ia_items)
            .lines
            .is_empty()
    );

    let archive_items = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
    assert_eq!(archive_items.len(), 2);
    assert_unpriced(
        find_item(&archive_items, 7, CheckId::ArchiveRetrievalBreakeven),
        CheckId::ArchiveRetrievalBreakeven,
    );
    assert_eq!(
        find_item(&archive_items, 7, CheckId::ColdIaObjects).classification,
        Classification::NotEligible
    );
    assert!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&archive_items)
            .lines
            .is_empty()
    );
    Ok(())
}

/// Exercise one deployed ID through valid -> repeated -> adverse -> recovery.
/// The same helper is run for cold IA and archive retrieval below.
fn exercise_valid_repeat_adverse_recovery(
    valid: ObjectEvidence,
    adverse: ObjectEvidence,
    subject_id: i128,
    check: CheckId,
) -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let accepted = evaluate_ws304(&[valid], &policy, &rates)?;
    assert_unpriced(find_item(&accepted, subject_id, check), check);

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &accepted, 7, ACCOUNT.as_bytes())?;
    // Repeating the accepted observation through the consuming boundary is a
    // duplicate, not a second finding or a second savings claim.
    record_ws304_findings(&mut log, &accepted, 7, ACCOUNT.as_bytes())?;
    assert_eq!(log.entries().len(), 2);

    let ia_key = resource_key(42)?;
    let archive_key = resource_key(7)?;
    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        let projection = project_ws304_report(&view, &safe, &accepted, 7)?;
        assert_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        assert_unpriced(find_item(projection.items, subject_id, check), check);
        assert_eq!(
            project_ws304_savings(&view, &safe, &accepted, 7)?,
            SAVINGS_CSV_HEADER
        );
    }

    let adverse_items = evaluate_ws304(&[adverse], &policy, &rates)?;
    assert_eq!(
        find_item(&adverse_items, subject_id, check).classification,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    assert!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&adverse_items)
            .lines
            .is_empty()
    );
    record_ws304_findings(&mut log, &adverse_items, 8, ACCOUNT.as_bytes())?;
    assert_eq!(log.entries().len(), 4);

    // An active counterexample is rejected as a batch, without appending a
    // partial result or reviving the preceding accepted publication.
    let conflicting = ObjectEvidence {
        storage_class: StorageClass::Standard,
        ..valid
    };
    assert_eq!(
        evaluate_ws304(&[valid, conflicting], &policy, &rates),
        Err(
            inventory_assessment::waste::ws304::EvaluationError::ConflictingEvidence { subject_id }
        )
    );
    assert_eq!(log.entries().len(), 4);
    assert!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&accepted)
            .lines
            .is_empty()
    );

    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        assert!(
            project_ws304_report(&view, &safe, &accepted, 8).is_err(),
            "accepted items must not be projected for the adverse period"
        );
        let projection = project_ws304_report(&view, &safe, &adverse_items, 8)?;
        assert_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        assert_eq!(
            find_item(projection.items, subject_id, check).classification,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        assert_eq!(
            project_ws304_savings(&view, &safe, &adverse_items, 8)?,
            SAVINGS_CSV_HEADER
        );
    }

    let recovered = evaluate_ws304(&[valid], &policy, &rates)?;
    assert_unpriced(find_item(&recovered, subject_id, check), check);
    record_ws304_findings(&mut log, &recovered, 9, ACCOUNT.as_bytes())?;
    assert_eq!(log.entries().len(), 6);
    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        let projection = project_ws304_report(&view, &safe, &recovered, 9)?;
        assert_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        assert_unpriced(find_item(projection.items, subject_id, check), check);
        assert!(
            project_ws304_report(&view, &safe, &adverse_items, 9).is_err(),
            "adverse items must not be projected for the recovery period"
        );
    }
    let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&recovered);
    assert!(publication.lines.is_empty());
    assert_eq!(publication.total_monthly_savings, 0);
    Ok(())
}

#[test]
fn public_consumer_valid_repeat_adverse_recovery_for_both_ids() -> Result<(), Box<dyn Error>> {
    let ia = ia_object(100);
    exercise_valid_repeat_adverse_recovery(
        ia,
        ObjectEvidence {
            last_accessed_days_ago: None,
            ..ia
        },
        42,
        CheckId::ColdIaObjects,
    )?;

    let archive = archive_object(500, 120);
    exercise_valid_repeat_adverse_recovery(
        archive,
        ObjectEvidence {
            last_accessed_days_ago: None,
            ..archive
        },
        7,
        CheckId::ArchiveRetrievalBreakeven,
    )
}

#[test]
fn public_boundaries_duplicates_and_retention_fail_closed() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);

    // Lookback boundaries are observable without any pricing authority: the
    // exact boundary is eligible but unpriced, and one day below is excluded.
    for (age, expected) in [
        (29, Classification::NotEligible),
        (
            30,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        ),
    ] {
        let evidence = ObjectEvidence {
            last_accessed_days_ago: Some(age),
            ..ia_object(100)
        };
        let items = evaluate_ws304(&[evidence], &policy, &rates)?;
        assert_eq!(
            find_item(&items, 42, CheckId::ColdIaObjects).classification,
            expected
        );
    }
    for (age, expected) in [
        (89, Classification::NotEligible),
        (
            90,
            Classification::NotAssessed(NotAssessedReason::MissingRate),
        ),
    ] {
        let evidence = ObjectEvidence {
            last_accessed_days_ago: Some(age),
            ..archive_object(500, 120)
        };
        let items = evaluate_ws304(&[evidence], &policy, &rates)?;
        assert_eq!(
            find_item(&items, 7, CheckId::ArchiveRetrievalBreakeven).classification,
            expected
        );
    }

    // Required quantity and inventory/access scope are independent fail-closed
    // gates for both eligible storage-class families.
    for (check, evidence) in [
        (
            CheckId::ColdIaObjects,
            ObjectEvidence {
                stored_gib: None,
                ..ia_object(100)
            },
        ),
        (
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                stored_gib: None,
                ..archive_object(500, 120)
            },
        ),
    ] {
        let items = evaluate_ws304(&[evidence], &policy, &rates)?;
        assert_eq!(
            find_item(&items, evidence.subject_id, check).classification,
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
        let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&items);
        assert!(publication.lines.is_empty());
        assert_eq!(publication.total_monthly_savings, 0);
    }
    for (check, evidence) in [
        (
            CheckId::ColdIaObjects,
            ObjectEvidence {
                scope_complete: false,
                ..ia_object(100)
            },
        ),
        (
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                scope_complete: false,
                ..archive_object(500, 120)
            },
        ),
    ] {
        let items = evaluate_ws304(&[evidence], &policy, &rates)?;
        assert_eq!(
            find_item(&items, evidence.subject_id, check).classification,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&items);
        assert!(publication.lines.is_empty());
        assert_eq!(publication.total_monthly_savings, 0);
    }

    // Required quantity and dependency scope fail closed for each eligible ID.
    for (check, evidence, reason) in [
        (
            CheckId::ColdIaObjects,
            ObjectEvidence {
                stored_gib: None,
                ..ia_object(100)
            },
            NotAssessedReason::MissingQuantity,
        ),
        (
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                stored_gib: None,
                ..archive_object(500, 120)
            },
            NotAssessedReason::MissingQuantity,
        ),
        (
            CheckId::ColdIaObjects,
            ObjectEvidence {
                scope_complete: false,
                ..ia_object(100)
            },
            NotAssessedReason::MissingDependencyScope,
        ),
        (
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                scope_complete: false,
                ..archive_object(500, 120)
            },
            NotAssessedReason::MissingDependencyScope,
        ),
    ] {
        let items = evaluate_ws304(&[evidence], &policy, &rates)?;
        assert_eq!(
            find_item(&items, evidence.subject_id, check).classification,
            Classification::NotAssessed(reason)
        );
        let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&items);
        assert!(publication.lines.is_empty());
        assert_eq!(publication.total_monthly_savings, 0);
    }

    // The core guard returns MissingRate for every valid threshold because
    // no authoritative catalog quote can reach a priced/below-threshold result.
    // Exercise both sides of each legacy amount gate without inventing success.
    for threshold in [9, 10, 11] {
        let policy = Ws304Policy {
            cold_ia_threshold: threshold,
            ..Ws304Policy::default_policy()
        };
        let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
        assert_unpriced(
            find_item(&items, 42, CheckId::ColdIaObjects),
            CheckId::ColdIaObjects,
        );
    }
    for threshold in [0, 1, 2] {
        let policy = Ws304Policy {
            archive_break_even_threshold: threshold,
            ..Ws304Policy::default_policy()
        };
        let items = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
        assert_unpriced(
            find_item(&items, 7, CheckId::ArchiveRetrievalBreakeven),
            CheckId::ArchiveRetrievalBreakeven,
        );
    }

    let duplicate = evaluate_ws304(&[ia_object(100), ia_object(100)], &policy, &rates)?;
    assert_eq!(duplicate.len(), 2);
    for check in [CheckId::ColdIaObjects, CheckId::ArchiveRetrievalBreakeven] {
        assert_eq!(
            duplicate
                .iter()
                .filter(|item| item.subject_id == 42 && item.check == check)
                .count(),
            1
        );
    }
    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &duplicate, 12, ACCOUNT.as_bytes())?;
    record_ws304_findings(&mut log, &duplicate, 12, ACCOUNT.as_bytes())?;
    assert_eq!(log.entries().len(), 2);

    // Retention cannot create cleanup guidance. With the current missing-quote
    // guard the observable result is MissingRate; if a priced result is ever
    // admitted, its remediation must still be absent for a locked object.
    for (check, evidence) in [
        (
            CheckId::ColdIaObjects,
            ObjectEvidence {
                retention_locked: true,
                ..ia_object(100)
            },
        ),
        (
            CheckId::ArchiveRetrievalBreakeven,
            ObjectEvidence {
                retention_locked: true,
                ..archive_object(500, 120)
            },
        ),
    ] {
        match classify(check, evidence, policy, rates) {
            Classification::Priced { remediation, .. } => assert!(remediation.is_none()),
            Classification::NotAssessed(NotAssessedReason::MissingRate) => {}
            other => panic!("unexpected retained-object classification: {other:?}"),
        }
    }
    let locked_items = evaluate_ws304(
        &[
            ObjectEvidence {
                retention_locked: true,
                ..ia_object(100)
            },
            ObjectEvidence {
                retention_locked: true,
                ..archive_object(500, 120)
            },
        ],
        &policy,
        &rates,
    )?;
    let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&locked_items);
    assert!(publication.lines.is_empty());
    assert_eq!(publication.total_monthly_savings, 0);
    Ok(())
}
