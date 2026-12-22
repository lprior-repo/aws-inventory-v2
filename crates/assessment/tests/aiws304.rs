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
    evaluate_ws304, project_ws304_report, project_ws304_savings, record_ws304_findings, row_for,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

macro_rules! ensure {
    ($condition:expr $(, $message:expr)? $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other(format!("{}", stringify!($condition))).into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(, $message:expr)? $(,)?) => {
        let left = &$left;
        let right = &$right;
        if left != right {
            return Err(std::io::Error::other(format!(
                "{} != {}",
                stringify!($left),
                stringify!($right)
            ))
            .into());
        }
    };
}

const ACCOUNT: &str = "123456789012";
const REGION: &str = "us-east-1";
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const EXPECTED_COLD_SOURCE: &[u8] = b"aws:s3:ListObjectsV2 + S3 access observations";
const EXPECTED_ARCHIVE_SOURCE: &[u8] = b"aws:s3:ListObjectsV2 + S3 access observations";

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

fn item_classification(
    items: &[Ws304Item],
    subject_id: i128,
    check: CheckId,
) -> Result<Classification, Box<dyn Error>> {
    items
        .iter()
        .find(|item| item.subject_id == subject_id && item.check == check)
        .map(|item| item.classification)
        .ok_or_else(|| {
            std::io::Error::other(format!(
                "missing WS304 item for subject {subject_id} and {check:?}"
            ))
            .into()
        })
}

fn ensure_unpriced(
    items: &[Ws304Item],
    subject_id: i128,
    check: CheckId,
) -> Result<(), Box<dyn Error>> {
    let item = items
        .iter()
        .find(|item| item.subject_id == subject_id && item.check == check)
        .ok_or_else(|| {
            std::io::Error::other(format!(
                "missing WS304 item for subject {subject_id} and {check:?}"
            ))
        })?;
    assert_unpriced(item, check)
}

fn assert_unpriced(item: &Ws304Item, check: CheckId) -> Result<(), Box<dyn Error>> {
    ensure_eq!(item.check, check);
    ensure_eq!(
        item.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    );
    ensure_eq!(
        item.pricing_evidence(),
        PricingEvidenceStatus::Unavailable(PricingUnavailableReason::NoAuthoritativeCatalogQuote)
    );
    Ok(())
}

fn resource_key(subject_id: i128) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(ACCOUNT)?,
        region: Region::parse(REGION)?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse(&format!("s3-obj-{subject_id}"))?,
    })
}

fn report_view<'a>(
    log: &'a FindingLog,
    ia_key: &'a ResourceKey,
    archive_key: &'a ResourceKey,
) -> Result<(AssessmentView<'a>, ShareSafeReport<'a>), Box<dyn Error>> {
    ensure_eq!(
        row_for(CheckId::ColdIaObjects).aws_source.as_bytes(),
        EXPECTED_COLD_SOURCE
    );
    ensure_eq!(
        row_for(CheckId::ArchiveRetrievalBreakeven)
            .aws_source
            .as_bytes(),
        EXPECTED_ARCHIVE_SOURCE
    );
    let cold_source = EXPECTED_COLD_SOURCE;
    let archive_source = EXPECTED_ARCHIVE_SOURCE;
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
    ensure_eq!(ia_items.len(), 2);
    ensure_unpriced(&ia_items, 42, CheckId::ColdIaObjects)?;
    ensure_eq!(
        item_classification(&ia_items, 42, CheckId::ArchiveRetrievalBreakeven)?,
        Classification::NotEligible
    );
    ensure!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&ia_items)
            .lines
            .is_empty(),
    );

    let archive_items = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
    ensure_eq!(archive_items.len(), 2);
    ensure_unpriced(&archive_items, 7, CheckId::ArchiveRetrievalBreakeven)?;
    ensure_eq!(
        item_classification(&archive_items, 7, CheckId::ColdIaObjects)?,
        Classification::NotEligible
    );
    ensure!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&archive_items)
            .lines
            .is_empty(),
    );
    Ok(())
}

fn exercise_valid_repeat_adverse_recovery(
    valid: ObjectEvidence,
    adverse: ObjectEvidence,
    subject_id: i128,
    check: CheckId,
) -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    let accepted = evaluate_ws304(&[valid], &policy, &rates)?;
    ensure_unpriced(&accepted, subject_id, check)?;

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &accepted, 7, ACCOUNT.as_bytes())?;
    for finding in log.entries() {
        let expected_source = match finding.rule_id() {
            b"ws304.cold_ia_objects" => EXPECTED_COLD_SOURCE,
            b"ws304.archive_retrieval_breakeven" => EXPECTED_ARCHIVE_SOURCE,
            _ => return Err(std::io::Error::other("unexpected WS304 finding rule").into()),
        };
        ensure_eq!(finding.evidence_source(), expected_source);
    }
    record_ws304_findings(&mut log, &accepted, 7, ACCOUNT.as_bytes())?;
    ensure_eq!(log.entries().len(), 2);

    let ia_key = resource_key(42)?;
    let archive_key = resource_key(7)?;
    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        let projection = project_ws304_report(&view, &safe, &accepted, 7)?;
        ensure_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        ensure_unpriced(projection.items, subject_id, check)?;
        ensure_eq!(
            project_ws304_savings(&view, &safe, &accepted, 7)?,
            SAVINGS_CSV_HEADER
        );
    }

    let adverse_items = evaluate_ws304(&[adverse], &policy, &rates)?;
    ensure_eq!(
        item_classification(&adverse_items, subject_id, check)?,
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    );
    ensure!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&adverse_items)
            .lines
            .is_empty(),
    );
    record_ws304_findings(&mut log, &adverse_items, 8, ACCOUNT.as_bytes())?;
    ensure_eq!(log.entries().len(), 4);

    let conflicting = ObjectEvidence {
        stored_gib: Some(
            valid
                .stored_gib
                .ok_or_else(|| {
                    std::io::Error::other("conflict fixture requires a stored quantity")
                })?
                .checked_add(1)
                .ok_or_else(|| std::io::Error::other("conflict fixture quantity overflowed"))?,
        ),
        ..valid
    };
    ensure_eq!(
        evaluate_ws304(&[valid, conflicting], &policy, &rates),
        Err(
            inventory_assessment::waste::ws304::EvaluationError::ConflictingEvidence { subject_id }
        )
    );
    ensure_eq!(log.entries().len(), 4);
    ensure!(
        inventory_assessment::waste::ws304::publish_ws304_savings(&accepted)
            .lines
            .is_empty(),
    );

    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        ensure!(
            project_ws304_report(&view, &safe, &accepted, 8).is_err(),
            "accepted items must not be projected for the adverse period",
        );
        let projection = project_ws304_report(&view, &safe, &adverse_items, 8)?;
        ensure_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        ensure_eq!(
            item_classification(projection.items, subject_id, check)?,
            Classification::NotAssessed(NotAssessedReason::MissingObservation)
        );
        ensure_eq!(
            project_ws304_savings(&view, &safe, &adverse_items, 8)?,
            SAVINGS_CSV_HEADER
        );
    }

    let recovered = evaluate_ws304(&[valid], &policy, &rates)?;
    ensure_unpriced(&recovered, subject_id, check)?;
    record_ws304_findings(&mut log, &recovered, 9, ACCOUNT.as_bytes())?;
    ensure_eq!(log.entries().len(), 6);
    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        let projection = project_ws304_report(&view, &safe, &recovered, 9)?;
        ensure_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        ensure_unpriced(projection.items, subject_id, check)?;
        ensure!(
            project_ws304_report(&view, &safe, &adverse_items, 9).is_err(),
            "adverse items must not be projected for the recovery period",
        );
    }
    let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&recovered);
    ensure!(publication.lines.is_empty());
    ensure_eq!(publication.total_monthly_savings, 0);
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
fn public_negative_access_age_is_invalid_without_stale_publication() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);
    for (evidence, subject_id, check) in [
        (
            ObjectEvidence {
                last_accessed_days_ago: Some(-1),
                ..ia_object(100)
            },
            42,
            CheckId::ColdIaObjects,
        ),
        (
            ObjectEvidence {
                last_accessed_days_ago: Some(-1),
                ..archive_object(500, 120)
            },
            7,
            CheckId::ArchiveRetrievalBreakeven,
        ),
    ] {
        let accepted_evidence = match check {
            CheckId::ColdIaObjects => ia_object(100),
            CheckId::ArchiveRetrievalBreakeven => archive_object(500, 120),
        };
        let accepted = evaluate_ws304(&[accepted_evidence], &policy, &rates)?;
        ensure_unpriced(&accepted, subject_id, check)?;
        let rejected = evaluate_ws304(&[evidence], &policy, &rates)?;
        ensure_eq!(
            item_classification(&rejected, subject_id, check)?,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&rejected);
        ensure!(publication.lines.is_empty());
        ensure_eq!(publication.total_monthly_savings, 0);
    }
    Ok(())
}

#[test]
fn public_boundaries_duplicates_and_retention_fail_closed() -> Result<(), Box<dyn Error>> {
    let policy = Ws304Policy::default_policy();
    let rates = Ws304Rates::resolved(1, 1);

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
        ensure_eq!(
            item_classification(&items, 42, CheckId::ColdIaObjects)?,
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
        ensure_eq!(
            item_classification(&items, 7, CheckId::ArchiveRetrievalBreakeven)?,
            expected
        );
    }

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
        ensure_eq!(
            item_classification(&items, evidence.subject_id, check)?,
            Classification::NotAssessed(NotAssessedReason::MissingQuantity)
        );
        let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&items);
        ensure!(publication.lines.is_empty());
        ensure_eq!(publication.total_monthly_savings, 0);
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
        ensure_eq!(
            item_classification(&items, evidence.subject_id, check)?,
            Classification::NotAssessed(NotAssessedReason::MissingDependencyScope)
        );
        let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&items);
        ensure!(publication.lines.is_empty());
        ensure_eq!(publication.total_monthly_savings, 0);
    }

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
        ensure_eq!(
            item_classification(&items, evidence.subject_id, check)?,
            Classification::NotAssessed(reason)
        );
        let publication = inventory_assessment::waste::ws304::publish_ws304_savings(&items);
        ensure!(publication.lines.is_empty());
        ensure_eq!(publication.total_monthly_savings, 0);
    }

    for threshold in [9, 10, 11] {
        let policy = Ws304Policy {
            cold_ia_threshold: threshold,
            ..Ws304Policy::default_policy()
        };
        let items = evaluate_ws304(&[ia_object(100)], &policy, &rates)?;
        ensure_unpriced(&items, 42, CheckId::ColdIaObjects)?;
    }
    for threshold in [0, 1, 2] {
        let policy = Ws304Policy {
            archive_break_even_threshold: threshold,
            ..Ws304Policy::default_policy()
        };
        let items = evaluate_ws304(&[archive_object(500, 120)], &policy, &rates)?;
        ensure_unpriced(&items, 7, CheckId::ArchiveRetrievalBreakeven)?;
    }

    let duplicate = evaluate_ws304(&[ia_object(100), ia_object(100)], &policy, &rates)?;
    ensure_eq!(duplicate.len(), 2);
    for check in [CheckId::ColdIaObjects, CheckId::ArchiveRetrievalBreakeven] {
        ensure_eq!(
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
    ensure_eq!(log.entries().len(), 2);

    let ia = ia_object(100);
    let archive = archive_object(500, 120);
    let accepted = evaluate_ws304(&[ia, archive], &policy, &rates)?;
    ensure_unpriced(&accepted, 42, CheckId::ColdIaObjects)?;
    ensure_unpriced(&accepted, 7, CheckId::ArchiveRetrievalBreakeven)?;
    ensure_eq!(
        item_classification(&accepted, 42, CheckId::ArchiveRetrievalBreakeven)?,
        Classification::NotEligible
    );
    ensure_eq!(
        item_classification(&accepted, 7, CheckId::ColdIaObjects)?,
        Classification::NotEligible
    );

    let protected = evaluate_ws304(
        &[
            ObjectEvidence {
                retention_locked: true,
                ..ia
            },
            ObjectEvidence {
                retention_locked: true,
                ..archive
            },
        ],
        &policy,
        &rates,
    )?;
    for (subject_id, check) in [
        (42, CheckId::ColdIaObjects),
        (7, CheckId::ArchiveRetrievalBreakeven),
    ] {
        let before = item_classification(&accepted, subject_id, check)?;
        let locked = item_classification(&protected, subject_id, check)?;
        ensure_unpriced(&accepted, subject_id, check)?;
        ensure_unpriced(&protected, subject_id, check)?;
        ensure_eq!(locked, before);
    }
    let protected_publication =
        inventory_assessment::waste::ws304::publish_ws304_savings(&protected);
    ensure!(protected_publication.lines.is_empty());
    ensure_eq!(protected_publication.total_monthly_savings, 0);

    let mut log = FindingLog::new();
    record_ws304_findings(&mut log, &protected, 12, ACCOUNT.as_bytes())?;
    let ia_key = resource_key(42)?;
    let archive_key = resource_key(7)?;
    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        let projection = project_ws304_report(&view, &safe, &protected, 12)?;
        ensure_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        ensure_unpriced(projection.items, 42, CheckId::ColdIaObjects)?;
        ensure_unpriced(projection.items, 7, CheckId::ArchiveRetrievalBreakeven)?;
        ensure_eq!(
            project_ws304_savings(&view, &safe, &protected, 12)?,
            SAVINGS_CSV_HEADER
        );
    }

    let recovered = evaluate_ws304(&[ia, archive], &policy, &rates)?;
    ensure_eq!(recovered, accepted);
    record_ws304_findings(&mut log, &recovered, 13, ACCOUNT.as_bytes())?;
    ensure_eq!(log.entries().len(), 8);
    {
        let (view, safe) = report_view(&log, &ia_key, &archive_key)?;
        let projection = project_ws304_report(&view, &safe, &recovered, 13)?;
        ensure_eq!(projection.savings_csv, SAVINGS_CSV_HEADER);
        ensure_unpriced(projection.items, 42, CheckId::ColdIaObjects)?;
        ensure_unpriced(projection.items, 7, CheckId::ArchiveRetrievalBreakeven)?;
        ensure_eq!(
            project_ws304_savings(&view, &safe, &recovered, 13)?,
            SAVINGS_CSV_HEADER
        );
        ensure!(project_ws304_report(&view, &safe, &protected, 13).is_err());
    }
    let recovered_publication =
        inventory_assessment::waste::ws304::publish_ws304_savings(&recovered);
    ensure!(recovered_publication.lines.is_empty());
    ensure_eq!(recovered_publication.total_monthly_savings, 0);
    Ok(())
}
