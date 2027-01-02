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

use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::SAVINGS_CSV_HEADER;
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wbackup06::{
    BackupEvidence, BackupKind, CheckId, Classification, Finding, NotAssessedReason,
    consume_savings_csv, consume_subjects, priced_component,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;
use proptest::test_runner::Config as ProptestConfig;

const THRESHOLD: i128 = 100;
const LOOKBACK: i128 = 30;

fn migration(id: u64) -> BackupEvidence {
    BackupEvidence {
        resource_key_digest: None,
        recovery_point_id: Some(id),
        kind: Some(BackupKind::EbsSnapshot),
        scope_id: Some(7),
        temporary_migration: Some(true),
        migration_completed: Some(true),
        archive_expired: Some(false),
        dependent_resource_present: Some(false),
        protection_or_retention_active: Some(false),
        age_days: Some(31),
        stored_gib: Some(500),
        observed_days: Some(45),
        rate_per_gib_month: Some(25),
    }
}

fn archive(id: u64) -> BackupEvidence {
    BackupEvidence {
        recovery_point_id: Some(id),
        kind: Some(BackupKind::AmiArchive),
        temporary_migration: Some(false),
        migration_completed: Some(false),
        archive_expired: Some(true),
        age_days: Some(31),
        ..migration(id)
    }
}

fn evidence_for(check: CheckId, id: u64) -> BackupEvidence {
    match check {
        CheckId::TemporaryMigrationBackup => migration(id),
        CheckId::ExpiredAmiArchive => archive(id),
    }
}

fn safe_report<'a>(view: &AssessmentView<'a>) -> Result<ShareSafeReport<'a>, Box<dyn Error>> {
    let accounts = [];
    let resources = [];
    let contacts = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    Ok(share_view(view, &policy)?)
}

fn backup_resource_key(
    evidence: BackupEvidence,
    region: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    let point = evidence.recovery_point_id.ok_or("missing recovery point")?;
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::Backup::RecoveryPoint")?,
        id: ResourceId::parse(&point.to_string())?,
    })
}

fn backup_report_finding_in_region(
    check: CheckId,
    evidence: BackupEvidence,
    region: &str,
) -> Result<(inventory_assessment::evidence::fact::Finding, ResourceKey), Box<dyn Error>> {
    const SOURCE: &[u8] = b"aws-backup/recovery-points";
    let scope_id = evidence.scope_id.ok_or("missing recovery scope")?;
    let scope = scope_id.to_string();
    let key = backup_resource_key(evidence, region)?;
    let envelope = inventory_assessment::evidence::fact::Envelope::new(
        &inventory_assessment::evidence::fact::EnvelopeInput {
            context: inventory_assessment::evidence::fact::EvidenceContext::known(
                inventory_assessment::evidence::fact::Eligibility::Eligible,
                scope.as_bytes(),
            )?,
            coverage_class: inventory_assessment::evidence::fact::CoverageClass::Fresh,
            reason_code: inventory_assessment::evidence::fact::ReasonCode::None,
            observed_at_ms: 1_735_689_600_000,
            confidence_permille: inventory_assessment::evidence::fact::MAX_CONFIDENCE_PERMILLE,
            amount_basis: inventory_assessment::evidence::fact::AmountBasis::Uncertain {
                usd_micros: 0,
            },
        },
    )?;
    let subject = key.id.as_str().as_bytes();
    let finding = inventory_assessment::evidence::fact::Finding::new(
        &inventory_assessment::evidence::fact::FindingInput {
            rule_id: check.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: &subject,
            evidence_source: SOURCE,
            evidence_reference: inventory_assessment::evidence::fact::EvidenceReference::from_bytes(
                [6; 32],
            ),
            period: 1,
            envelope,
        },
    )?;
    Ok((finding, key))
}

#[test]
fn batch_consumer_keeps_backup_rates_unpriced_for_each_policy() -> Result<(), Box<dyn Error>> {
    let view = ViewBuilder::new().finish();
    let safe = safe_report(&view)?;
    for (check, evidence) in [
        (CheckId::TemporaryMigrationBackup, migration(24)),
        (CheckId::ExpiredAmiArchive, archive(22)),
    ] {
        let expected_id = evidence.recovery_point_id.ok_or("fixture recovery point")?;
        let key = backup_resource_key(evidence, "us-east-1")?;
        let inner_evidence = BackupEvidence {
            resource_key_digest: Some(*key.digest().as_bytes()),
            ..evidence
        };
        let assessments = consume_subjects(&[inner_evidence], THRESHOLD, LOOKBACK);
        assert_eq!(assessments.len(), 1);
        let finding = match check {
            CheckId::TemporaryMigrationBackup => {
                assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .expired_ami_archive
            }
        };
        let other_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .expired_ami_archive
            }
            CheckId::ExpiredAmiArchive => {
                assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .temporary_migration_backup
            }
        };
        assert!(matches!(other_finding, Finding::NoMatch { .. }));
        assert!(matches!(finding, Finding::Unknown {
            check_id,
            recovery_point_id: Some(id),
            scope_id: Some(7),
            reason: NotAssessedReason::MissingPrice,
            resource_key_digest: Some(digest),
        } if check_id == check.as_str() && id == expected_id && digest == *key.digest().as_bytes()));
        assert_eq!(priced_component(&finding), None);
        let bound_assessment = finding;
        let bound_evidence = inner_evidence;
        let projected = inventory_assessment::waste::wbackup06::project_unpriced_finding(
            inventory_assessment::waste::wbackup06::UnpricedFindingProjection {
                check,
                assessment: bound_assessment,
                evidence: bound_evidence,
                threshold: THRESHOLD,
                lookback: LOOKBACK,
                resource: &key,
                evidence_source: b"aws-backup/recovery-points",
                evidence_reference:
                    inventory_assessment::evidence::fact::EvidenceReference::from_bytes([6; 32]),
                period: 1,
                observed_at_ms: 1_735_689_600_000,
            },
        )?
        .ok_or("valid unpriced assessment projects to a report finding")?;
        let report_finding = projected.finding;
        assert_eq!(projected.reason, NotAssessedReason::MissingPrice);
        assert_eq!(report_finding.rule_id(), check.as_str().as_bytes());
        assert_eq!(
            report_finding.selected_provenance().evidence_reference(),
            inventory_assessment::evidence::fact::EvidenceReference::from_bytes([6; 32]),
        );
        assert_eq!(report_finding.subject_key(), key.id.as_str().as_bytes(),);
        assert_eq!(
            report_finding.selected_provenance().source(),
            b"aws-backup/recovery-points",
        );
        assert_eq!(
            report_finding.selected_context().scope(),
            inventory_assessment::evidence::fact::ResourceScope::Known(
                inventory_assessment::evidence::fact::ScopeId::new(b"7")?,
            ),
        );
        assert_eq!(
            report_finding.envelope().coverage_class(),
            inventory_assessment::evidence::fact::CoverageClass::Fresh,
        );
        assert_eq!(
            report_finding.envelope().reason_code(),
            inventory_assessment::evidence::fact::ReasonCode::None,
        );
        assert_eq!(
            report_finding.envelope().amount_basis(),
            inventory_assessment::evidence::fact::AmountBasis::Uncertain { usd_micros: 0 },
        );
        let other_region = backup_resource_key(inner_evidence, "us-west-2")?;
        let west_evidence = BackupEvidence {
            resource_key_digest: Some(*other_region.digest().as_bytes()),
            ..inner_evidence
        };
        let wrong_resource = inventory_assessment::waste::wbackup06::project_unpriced_finding(
            inventory_assessment::waste::wbackup06::UnpricedFindingProjection {
                check,
                assessment: bound_assessment,
                evidence: west_evidence,
                threshold: THRESHOLD,
                lookback: LOOKBACK,
                resource: &key,
                evidence_source: b"aws-backup/recovery-points",
                evidence_reference:
                    inventory_assessment::evidence::fact::EvidenceReference::from_bytes([6; 32]),
                period: 1,
                observed_at_ms: 1_735_689_600_000,
            },
        )?;
        assert!(wrong_resource.is_none());
        let reassociated = inventory_assessment::waste::wbackup06::project_unpriced_finding(
            inventory_assessment::waste::wbackup06::UnpricedFindingProjection {
                check,
                assessment: bound_assessment,
                evidence: bound_evidence,
                threshold: THRESHOLD,
                lookback: LOOKBACK,
                resource: &other_region,
                evidence_source: b"aws-backup/recovery-points",
                evidence_reference:
                    inventory_assessment::evidence::fact::EvidenceReference::from_bytes([6; 32]),
                period: 1,
                observed_at_ms: 1_735_689_600_000,
            },
        )?;
        assert!(reassociated.is_none());
        let distinct_resources =
            consume_subjects(&[bound_evidence, west_evidence], THRESHOLD, LOOKBACK);
        assert_eq!(distinct_resources.len(), 2);
        let east_digest = *key.digest().as_bytes();
        let west_digest = *other_region.digest().as_bytes();
        assert_ne!(east_digest, west_digest);
        let east_assessment = distinct_resources
            .iter()
            .find(|assessment| assessment.resource_key_digest == Some(east_digest))
            .ok_or("east-region backup identity is preserved")?;
        let west_assessment = distinct_resources
            .iter()
            .find(|assessment| assessment.resource_key_digest == Some(west_digest))
            .ok_or("west-region backup identity is preserved")?;
        let east_finding = match check {
            CheckId::TemporaryMigrationBackup => east_assessment.temporary_migration_backup,
            CheckId::ExpiredAmiArchive => east_assessment.expired_ami_archive,
        };
        let west_finding = match check {
            CheckId::TemporaryMigrationBackup => west_assessment.temporary_migration_backup,
            CheckId::ExpiredAmiArchive => west_assessment.expired_ami_archive,
        };
        assert!(
            matches!(east_finding, Finding::Unknown { resource_key_digest: Some(digest), .. } if digest == east_digest)
        );
        assert!(
            matches!(west_finding, Finding::Unknown { resource_key_digest: Some(digest), .. } if digest == west_digest)
        );
        assert_ne!(east_finding, west_finding);
        let other_account = ResourceKey {
            account: AccountId::parse("210987654321")?,
            ..key.clone()
        };
        assert!(
            inventory_assessment::waste::wbackup06::project_unpriced_finding(
                inventory_assessment::waste::wbackup06::UnpricedFindingProjection {
                    check,
                    assessment: bound_assessment,
                    evidence: bound_evidence,
                    threshold: THRESHOLD,
                    lookback: LOOKBACK,
                    resource: &other_account,
                    evidence_source: b"aws-backup/recovery-points",
                    evidence_reference: inventory_assessment::evidence::fact::EvidenceReference::from_bytes([6; 32]),
                    period: 1,
                    observed_at_ms: 1_735_689_600_000,
                },
            )?
            .is_none()
        );
        let expiry_days = 30;
        let age_threshold = expiry_days + 1;
        let mut below_threshold = inner_evidence;
        below_threshold.age_days = Some(age_threshold - 1);
        let below_assessment = consume_subjects(&[below_threshold], THRESHOLD, LOOKBACK);
        let below_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                below_assessment
                    .first()
                    .ok_or("expected below-threshold assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                below_assessment
                    .first()
                    .ok_or("expected below-threshold assessment")?
                    .expired_ami_archive
            }
        };
        assert!(
            matches!(below_finding, Finding::NoMatch { recovery_point_id, .. } if recovery_point_id == expected_id)
        );
        assert_eq!(priced_component(&below_finding), None);
        assert_eq!(
            consume_savings_csv(&[below_threshold], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
        );
        let mut at_threshold = inner_evidence;
        at_threshold.age_days = Some(age_threshold);
        let at_assessment = consume_subjects(&[at_threshold], THRESHOLD, LOOKBACK);
        let at_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                at_assessment
                    .first()
                    .ok_or("expected threshold assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                at_assessment
                    .first()
                    .ok_or("expected threshold assessment")?
                    .expired_ami_archive
            }
        };
        assert!(
            matches!(at_finding, Finding::Unknown { recovery_point_id: Some(id), reason: NotAssessedReason::MissingPrice, .. } if id == expected_id)
        );
        assert_eq!(priced_component(&at_finding), None);
        assert_eq!(
            consume_savings_csv(&[at_threshold], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
        );
        let coverage = [ResourceCoverageEvidence::new(
            &key,
            inventory_assessment::evidence::fact::Eligibility::Eligible,
            true,
            report_finding.evidence_source(),
        )];
        let source_links = [(&key, report_finding.evidence_source())];
        let bindings = [
            inventory_assessment::evidence::view::FindingResourceBinding::new(
                &report_finding,
                &key,
            ),
        ];
        let mut builder = ViewBuilder::new();
        builder.add_section_with_finding_resources(
            SectionInput {
                id: "backup-waste",
                status: SectionStatus::Partial,
                findings: &[&report_finding],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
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
        let report = builder.finish();
        let report_safe = safe_report(&report)?;
        assert_eq!(
            report.findings().count(),
            1,
            "the deployed recovery-point report fixture publishes one subject",
        );
        let report_finding_view = report.findings().next().ok_or("report has one finding")?;
        assert_eq!(
            report_finding_view.finding().rule_id(),
            check.as_str().as_bytes(),
        );
        assert_eq!(
            report_finding_view.finding().subject_key(),
            key.id.as_str().as_bytes(),
        );
        assert_eq!(
            report_finding_view.finding().selected_provenance().source(),
            b"aws-backup/recovery-points",
        );
        assert_eq!(
            report_finding_view
                .finding()
                .selected_provenance()
                .evidence_reference(),
            inventory_assessment::evidence::fact::EvidenceReference::from_bytes([6; 32]),
        );
        assert_eq!(
            report_finding_view.finding().envelope().coverage_class(),
            inventory_assessment::evidence::fact::CoverageClass::Fresh,
        );
        assert_eq!(
            report_finding_view.finding().envelope().reason_code(),
            inventory_assessment::evidence::fact::ReasonCode::None,
            "price absence does not imply missing evidence coverage",
        );
        assert_eq!(
            report_finding_view.amount_basis(),
            inventory_assessment::evidence::fact::AmountBasis::Uncertain { usd_micros: 0 }
        );
        let next_wrong_resource = ResourceKey {
            id: ResourceId::parse("different-recovery-point")?,
            ..key.clone()
        };
        assert_ne!(key.id, next_wrong_resource.id);
        let wrong_coverage = [ResourceCoverageEvidence::new(
            &next_wrong_resource,
            inventory_assessment::evidence::fact::Eligibility::Eligible,
            true,
            report_finding.evidence_source(),
        )];
        let wrong_links = [(&next_wrong_resource, report_finding.evidence_source())];
        let wrong_bindings = [
            inventory_assessment::evidence::view::FindingResourceBinding::new(
                &report_finding,
                &next_wrong_resource,
            ),
        ];
        let mut wrong_builder = ViewBuilder::new();
        assert!(matches!(
            wrong_builder.add_section_with_finding_resources(
                SectionInput {
                    id: "backup-waste-wrong-resource",
                    status: SectionStatus::Partial,
                    findings: &[&report_finding],
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0
                    },
                    resource_coverage: &wrong_coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &wrong_links,
                    scope_explanations: &[],
                    observed_at_ms: 1_735_689_600_000,
                },
                &wrong_bindings,
            ),
            Err(inventory_assessment::evidence::view::ViewError::FindingWithoutEvidence)
        ));

        let other_scope_evidence = BackupEvidence {
            scope_id: Some(8),
            ..inner_evidence
        };
        let (next_other_finding, other_key) =
            backup_report_finding_in_region(check, other_scope_evidence, "us-west-2")?;
        assert_eq!(
            key.id, other_key.id,
            "fixture retains the same local resource ID"
        );
        assert_eq!(
            key.id.as_str().as_bytes(),
            other_key.id.as_str().as_bytes(),
            "the same local resource ID remains the subject across scopes",
        );
        let other_coverage = [ResourceCoverageEvidence::new(
            &other_key,
            inventory_assessment::evidence::fact::Eligibility::Eligible,
            true,
            next_other_finding.evidence_source(),
        )];
        let other_links = [(&other_key, next_other_finding.evidence_source())];
        let other_bindings = [
            inventory_assessment::evidence::view::FindingResourceBinding::new(
                &next_other_finding,
                &other_key,
            ),
        ];
        let mut other_builder = ViewBuilder::new();
        other_builder.add_section_with_finding_resources(
            SectionInput {
                id: "backup-waste-other-scope",
                status: SectionStatus::Partial,
                findings: &[&next_other_finding],
                eligible_resources: ResourceDenominator::Known {
                    eligible: 1,
                    observed: 1,
                },
                default_resources: ResourceDenominator::Known {
                    eligible: 0,
                    observed: 0,
                },
                resource_coverage: &other_coverage,
                expected_scopes: ScopeDenominator::Known { expected: 0 },
                scope_outcomes: &[],
                source_links: &other_links,
                scope_explanations: &[],
                observed_at_ms: 1_735_689_600_000,
            },
            &other_bindings,
        )?;
        let other_report = other_builder.finish();
        let other_report_safe = safe_report(&other_report)?;
        let other_finding_view = other_report
            .findings()
            .next()
            .ok_or("other report has one finding")?;
        assert_eq!(other_finding_view.resource(), &other_key);
        assert_eq!(
            other_finding_view.finding().subject_key(),
            other_key.id.as_str().as_bytes(),
        );
        assert_eq!(
            report_finding_view.finding().subject_key(),
            key.id.as_str().as_bytes(),
        );
        assert_eq!(
            consume_savings_csv(
                &[inner_evidence],
                &other_report,
                &other_report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "same local ID in another scope cannot supply a savings candidate",
        );
        assert_eq!(
            consume_savings_csv(
                &[inner_evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "deployed report fixture carries no authoritative Backup price",
        );
        let mut missing_scope = inner_evidence;
        missing_scope.scope_id = None;
        let missing_scope_assessment = consume_subjects(&[missing_scope], THRESHOLD, LOOKBACK);
        let missing_scope_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                missing_scope_assessment
                    .first()
                    .ok_or("expected missing-scope assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                missing_scope_assessment
                    .first()
                    .ok_or("expected missing-scope assessment")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(
            missing_scope_finding,
            Finding::Unknown {
                recovery_point_id: Some(_),
                scope_id: None,
                reason: NotAssessedReason::MissingEvidence,
                ..
            }
        ));
        assert_eq!(
            consume_savings_csv(
                &[missing_scope],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "missing scope must be rejected by the public consumer",
        );
        assert_eq!(
            consume_savings_csv(
                &[inner_evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "valid observation after missing-scope rejection remains unpriced; this consumer has no Backup price source",
        );
        let conflict = [
            inner_evidence,
            BackupEvidence {
                stored_gib: Some(499),
                ..inner_evidence
            },
        ];
        let conflict_assessment = consume_subjects(&conflict, THRESHOLD, LOOKBACK);
        let conflict_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                conflict_assessment
                    .first()
                    .ok_or("expected conflict assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                conflict_assessment
                    .first()
                    .ok_or("expected conflict assessment")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(
            conflict_finding,
            Finding::Unknown {
                reason: NotAssessedReason::ConflictingEvidence,
                ..
            }
        ));
        assert_eq!(
            consume_savings_csv(&conflict, &report, &report_safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
            "conflicting duplicate observations must not publish savings",
        );
        let duplicate_rows = [inner_evidence, inner_evidence];
        assert_eq!(
            consume_savings_csv(
                &duplicate_rows,
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "duplicate deployed evidence cannot publish duplicate savings",
        );
        assert_eq!(
            consume_savings_csv(&[inner_evidence], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
            "{} accepted evidence has no authoritative price and must not publish savings",
            check.as_str(),
        );
        assert_eq!(
            consume_savings_csv(
                &[inner_evidence, inner_evidence],
                &view,
                &safe,
                THRESHOLD,
                LOOKBACK,
                "USD",
            )?,
            SAVINGS_CSV_HEADER,
            "{} duplicate evidence must not publish duplicate or fabricated savings",
            check.as_str(),
        );
        let duplicated_ids = [inner_evidence, inner_evidence];
        let duplicate_assessments = consume_subjects(&duplicated_ids, THRESHOLD, LOOKBACK);
        assert_eq!(duplicate_assessments.len(), 1);
        let duplicate_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                duplicate_assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                duplicate_assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .expired_ami_archive
            }
        };
        let duplicate_other = match check {
            CheckId::TemporaryMigrationBackup => {
                duplicate_assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .expired_ami_archive
            }
            CheckId::ExpiredAmiArchive => {
                duplicate_assessments
                    .first()
                    .ok_or("expected subject assessment")?
                    .temporary_migration_backup
            }
        };
        assert!(matches!(duplicate_other, Finding::NoMatch { .. }));
        assert!(matches!(
            duplicate_finding,
            Finding::Unknown {
                check_id,
                recovery_point_id: Some(id),
                scope_id: Some(7),
                reason: NotAssessedReason::MissingPrice,
                resource_key_digest: Some(digest),
            } if check_id == check.as_str() && id == expected_id && digest == *key.digest().as_bytes()
        ));

        let mut adverse = inner_evidence;
        adverse.dependent_resource_present = Some(true);
        let adverse_assessment = consume_subjects(&[adverse], THRESHOLD, LOOKBACK);
        let adverse_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                adverse_assessment
                    .first()
                    .ok_or("expected adverse assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                adverse_assessment
                    .first()
                    .ok_or("expected adverse assessment")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(
            adverse_finding,
            Finding::Match {
                outcome: Classification::Excluded(_),
                ..
            }
        ));
        assert_eq!(
            consume_savings_csv(&[adverse], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
        );
        assert!(matches!(
            match check {
                CheckId::TemporaryMigrationBackup =>
                    adverse_assessment
                        .first()
                        .ok_or("expected adverse assessment")?
                        .expired_ami_archive,
                CheckId::ExpiredAmiArchive =>
                    adverse_assessment
                        .first()
                        .ok_or("expected adverse assessment")?
                        .temporary_migration_backup,
            },
            Finding::NoMatch { .. }
        ));
        let wrong_kind = BackupEvidence {
            kind: Some(match inner_evidence.kind {
                Some(BackupKind::EbsSnapshot) => BackupKind::AmiArchive,
                Some(BackupKind::AmiArchive) => BackupKind::EbsSnapshot,
                None => unreachable!(),
            }),
            ..inner_evidence
        };
        let wrong_kind_assessments = consume_subjects(&[wrong_kind], THRESHOLD, LOOKBACK);
        let wrong_kind_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                wrong_kind_assessments
                    .first()
                    .ok_or("expected wrong-kind assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                wrong_kind_assessments
                    .first()
                    .ok_or("expected wrong-kind assessment")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(wrong_kind_finding, Finding::NoMatch { .. }));
        assert_eq!(priced_component(&wrong_kind_finding), None);
        assert_eq!(
            consume_savings_csv(&[wrong_kind], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
            "wrong-kind backup evidence must not publish savings",
        );
        let missing_interval = BackupEvidence {
            observed_days: None,
            ..inner_evidence
        };
        let conflicting_rows = [inner_evidence, missing_interval];
        let conflicting_assessments = consume_subjects(&conflicting_rows, THRESHOLD, LOOKBACK);
        assert_eq!(conflicting_assessments.len(), 1);
        let conflicting = conflicting_assessments
            .first()
            .ok_or("expected conflict assessment")?;
        for current_finding in conflicting.all() {
            assert!(matches!(
                current_finding,
                Finding::Unknown {
                    recovery_point_id: Some(id),
                    scope_id: Some(7),
                    reason: inventory_assessment::waste::wbackup06::NotAssessedReason::ConflictingEvidence,
                    ..
                } if id == expected_id
            ));
            assert_eq!(priced_component(&current_finding), None);
        }
        assert_eq!(
            consume_savings_csv(&conflicting_rows, &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
            "conflicting interval evidence must fail closed and emit no savings",
        );
        let after_conflict = consume_subjects(&[inner_evidence], THRESHOLD, LOOKBACK);
        assert_eq!(after_conflict.len(), 1);
        let recovered_after_conflict = match check {
            CheckId::TemporaryMigrationBackup => {
                after_conflict
                    .first()
                    .ok_or("expected post-conflict assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                after_conflict
                    .first()
                    .ok_or("expected post-conflict assessment")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(
            recovered_after_conflict,
            Finding::Unknown {
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        ));
        assert_eq!(
            consume_savings_csv(
                &[inner_evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "valid input after an adverse case remains unpriced because Backup has no typed price source",
        );
        let recovered = consume_subjects(&[inner_evidence], THRESHOLD, LOOKBACK);
        assert_eq!(recovered.len(), 1);
        let recovered_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                recovered
                    .first()
                    .ok_or("expected recovered assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                recovered
                    .first()
                    .ok_or("expected recovered assessment")?
                    .expired_ami_archive
            }
        };
        let recovered_other = match check {
            CheckId::TemporaryMigrationBackup => {
                recovered
                    .first()
                    .ok_or("expected recovered assessment")?
                    .expired_ami_archive
            }
            CheckId::ExpiredAmiArchive => {
                recovered
                    .first()
                    .ok_or("expected recovered assessment")?
                    .temporary_migration_backup
            }
        };
        assert!(matches!(
            recovered_finding,
            Finding::Unknown {
                check_id,
                recovery_point_id: Some(id),
                scope_id: Some(7),
                reason: NotAssessedReason::MissingPrice,
                resource_key_digest: Some(digest),
            } if check_id == check.as_str() && id == expected_id && digest == *key.digest().as_bytes()
        ));
        assert_eq!(priced_component(&recovered_finding), None);
        assert!(matches!(recovered_other, Finding::NoMatch { .. }));
        let recovery_rows = [inner_evidence, inner_evidence];
        assert_eq!(
            consume_savings_csv(&recovery_rows, &view, &safe, THRESHOLD, LOOKBACK, "USD",)?,
            SAVINGS_CSV_HEADER,
            "{} duplicate valid evidence after rejection remains unpriced because Backup has no typed price source",
            check.as_str(),
        );
        let protected = [
            BackupEvidence {
                protection_or_retention_active: Some(true),
                ..inner_evidence
            },
            BackupEvidence {
                protection_or_retention_active: Some(true),
                ..inner_evidence
            },
        ];
        let protected_assessments = consume_subjects(&protected, THRESHOLD, LOOKBACK);
        assert_eq!(protected_assessments.len(), 1);
        let protected_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                protected_assessments
                    .first()
                    .ok_or("expected protected assessment")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                protected_assessments
                    .first()
                    .ok_or("expected protected assessment")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(
            protected_finding,
            Finding::Match {
                recovery_point_id: id,
                scope_id: 7,
                outcome: Classification::Excluded(
                    inventory_assessment::waste::wbackup06::ExclusionReason::ProtectionOrRetentionActive
                ),
                ..
            } if id == inner_evidence.recovery_point_id.unwrap_or_default()
        ));
        assert_eq!(priced_component(&protected_finding), None);
        assert_eq!(
            consume_savings_csv(
                &protected,
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "protected or retained resources must not produce savings",
        );
        assert_eq!(
            consume_savings_csv(
                &[inner_evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "a valid ID after protection rejection remains unpriced because Backup has no typed price source",
        );
    }
    Ok(())
}

#[test]
fn missing_evidence_and_candidate_rates_stay_unpriced_at_the_batch_boundary()
-> Result<(), Box<dyn Error>> {
    macro_rules! assert {
        ($condition:expr $(,)?) => {
            if !$condition {
                return Err(format!("assertion failed: {}", stringify!($condition)).into());
            }
        };
        ($condition:expr, $($message:tt)+) => {
            if !$condition {
                return Err(format!("assertion failed: {}", stringify!($condition)).into());
            }
        };
    }
    macro_rules! assert_eq {
        ($left:expr, $right:expr $(,)?) => {
            if $left != $right {
                return Err(format!(
                    "equality assertion failed: {} == {}",
                    stringify!($left),
                    stringify!($right)
                )
                .into());
            }
        };
        ($left:expr, $right:expr, $($message:tt)+) => {
            if $left != $right {
                return Err(format!(
                    "equality assertion failed: {} == {}",
                    stringify!($left),
                    stringify!($right)
                )
                .into());
            }
        };
    }
    let view = ViewBuilder::new().finish();
    let safe = safe_report(&view)?;
    for check in CheckId::ALL {
        let mut missing = evidence_for(check, 80);
        missing.observed_days = None;
        let findings = consume_subjects(&[missing], THRESHOLD, LOOKBACK);
        let finding = match check {
            CheckId::TemporaryMigrationBackup => {
                findings
                    .first()
                    .ok_or("expected finding")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                findings
                    .first()
                    .ok_or("expected finding")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(
            finding,
            Finding::Unknown {
                reason: NotAssessedReason::MissingEvidence,
                ..
            }
        ));
        assert_eq!(priced_component(&finding), None);
        assert_eq!(
            consume_savings_csv(&[missing], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
        );

        let candidate = evidence_for(check, 81);
        let next_findings = consume_subjects(&[candidate], THRESHOLD, LOOKBACK);
        let next_finding = match check {
            CheckId::TemporaryMigrationBackup => {
                next_findings
                    .first()
                    .ok_or("expected finding")?
                    .temporary_migration_backup
            }
            CheckId::ExpiredAmiArchive => {
                next_findings
                    .first()
                    .ok_or("expected finding")?
                    .expired_ami_archive
            }
        };
        assert!(matches!(
            next_finding,
            Finding::Unknown {
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        ));
        assert_eq!(priced_component(&next_finding), None);
        assert_eq!(
            consume_savings_csv(&[candidate], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
        );
    }
    Ok(())
}

#[test]
fn declared_30_day_expiry_has_a_30_day_near_miss_and_31_day_match() -> Result<(), Box<dyn Error>> {
    macro_rules! assert {
        ($condition:expr $(,)?) => {
            if !$condition {
                return Err(format!("assertion failed: {}", stringify!($condition)).into());
            }
        };
        ($condition:expr, $($message:tt)+) => {
            if !$condition {
                return Err(format!("assertion failed: {}", stringify!($condition)).into());
            }
        };
    }
    macro_rules! assert_eq {
        ($left:expr, $right:expr $(,)?) => {
            if $left != $right {
                return Err(format!(
                    "equality assertion failed: {} == {}",
                    stringify!($left),
                    stringify!($right)
                )
                .into());
            }
        };
        ($left:expr, $right:expr, $($message:tt)+) => {
            if $left != $right {
                return Err(format!(
                    "equality assertion failed: {} == {}",
                    stringify!($left),
                    stringify!($right)
                )
                .into());
            }
        };
    }
    for (check, evidence) in [
        (CheckId::TemporaryMigrationBackup, migration(31)),
        (CheckId::ExpiredAmiArchive, archive(31)),
    ] {
        let mut near_miss = match check {
            CheckId::TemporaryMigrationBackup => migration(30),
            CheckId::ExpiredAmiArchive => archive(30),
        };
        near_miss.age_days = Some(30);
        let near_assessment = consume_subjects(&[near_miss], THRESHOLD, LOOKBACK);
        let near_finding = match check {
            CheckId::TemporaryMigrationBackup => near_assessment[0].temporary_migration_backup,
            CheckId::ExpiredAmiArchive => near_assessment[0].expired_ami_archive,
        };
        assert!(matches!(near_finding, Finding::NoMatch { .. }));
        assert_eq!(priced_component(&near_finding), None);
        let assessments = consume_subjects(&[evidence], THRESHOLD, LOOKBACK);
        let assessment = assessments.first().ok_or("expected subject assessment")?;
        let finding = match check {
            CheckId::TemporaryMigrationBackup => assessment.temporary_migration_backup,
            CheckId::ExpiredAmiArchive => assessment.expired_ami_archive,
        };
        assert!(matches!(
            finding,
            Finding::Unknown {
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        ));
        assert_eq!(priced_component(&finding), None);
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 48,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1B0_0606),
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_backup_batch_deduplicates_ids_and_preserves_policy_identity(
        ids in prop::collection::vec(1_u64..=64, 1..=12),
    ) {
        let expected_ids: std::collections::BTreeSet<_> = ids.iter().copied().collect();
        for check in CheckId::ALL {
            let rows: Vec<_> = ids.iter().map(|id| evidence_for(check, *id)).collect();
            let results = consume_subjects(&rows, THRESHOLD, LOOKBACK);
            prop_assert_eq!(results.len(), expected_ids.len());

            for (assessment, expected_id) in results.iter().zip(expected_ids.iter()) {
                let (finding, sibling) = match check {
                    CheckId::TemporaryMigrationBackup => (
                        assessment.temporary_migration_backup,
                        assessment.expired_ami_archive,
                    ),
                    CheckId::ExpiredAmiArchive => (
                        assessment.expired_ami_archive,
                        assessment.temporary_migration_backup,
                    ),
                };
                prop_assert!(matches!(
                    finding,
                    Finding::Unknown {
                        recovery_point_id: Some(id),
                        scope_id: Some(7),
                        reason: NotAssessedReason::MissingPrice,
                        ..
                    } if id == *expected_id
                ), "valid generated observation retains its identified unpriced finding");
                if let Finding::Unknown { check_id, .. } = finding {
                    prop_assert_eq!(check_id, check.as_str());
                }
                prop_assert_eq!(priced_component(&finding), None);
                prop_assert!(matches!(
                    sibling,
                    Finding::NoMatch {
                        recovery_point_id: id,
                        scope_id: 7,
                        ..
                    } if id == *expected_id
                ), "the sibling policy must not match this evidence");
                if let Finding::NoMatch { check_id, .. } = sibling {
                    let expected_sibling = match check {
                        CheckId::TemporaryMigrationBackup => CheckId::ExpiredAmiArchive,
                        CheckId::ExpiredAmiArchive => CheckId::TemporaryMigrationBackup,
                    };
                    prop_assert_eq!(check_id, expected_sibling.as_str());
                }
            }

            let reversed: Vec<_> = rows.iter().rev().copied().collect();
            prop_assert_eq!(consume_subjects(&reversed, THRESHOLD, LOOKBACK), results);

            let sibling_check = match check {
                CheckId::TemporaryMigrationBackup => CheckId::ExpiredAmiArchive,
                CheckId::ExpiredAmiArchive => CheckId::TemporaryMigrationBackup,
            };
            let Some(first_row) = rows.first().copied() else {
                return Err(TestCaseError::fail("non-empty generated IDs must yield a first row"));
            };
            let (report_finding, key) =
                backup_report_finding_in_region(sibling_check, first_row, "us-east-1")
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let coverage = [ResourceCoverageEvidence::new(
                &key,
                inventory_assessment::evidence::fact::Eligibility::Eligible,
                true,
                report_finding.evidence_source(),
            )];
            let source_links = [(&key, report_finding.evidence_source())];
            let bindings = [
                inventory_assessment::evidence::view::FindingResourceBinding::new(
                    &report_finding,
                    &key,
                ),
            ];
            let mut builder = ViewBuilder::new();
            builder
                .add_section_with_finding_resources(
                    SectionInput {
                        id: "backup-waste",
                        status: SectionStatus::Partial,
                        findings: &[&report_finding],
                        eligible_resources: ResourceDenominator::Known {
                            eligible: 1,
                            observed: 1,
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
                )
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let report = builder.finish();
            let safe = safe_report(&report)
                .map_err(|error| TestCaseError::fail(error.to_string()))?;
            let csv = consume_savings_csv(
                &rows,
                &report,
                &safe,
                THRESHOLD,
                LOOKBACK,
                "USD",
            )
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
            prop_assert_eq!(csv, SAVINGS_CSV_HEADER);
        }
    }
}
