//! wbackup06 public batch-consumer boundary: absent an authoritative Backup
//! price-source binding, classified observations remain explicitly unpriced.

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
        recovery_point_id: Some(id),
        kind: Some(BackupKind::EbsSnapshot),
        scope_id: Some(7),
        temporary_migration: Some(true),
        migration_completed: Some(true),
        archive_expired: Some(false),
        dependent_resource_present: Some(false),
        protection_or_retention_active: Some(false),
        age_days: Some(30),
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
        age_days: Some(90),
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

fn backup_report_finding(
    check: CheckId,
    evidence: BackupEvidence,
) -> Result<(inventory_assessment::evidence::fact::Finding, ResourceKey), Box<dyn Error>> {
    const SOURCE: &[u8] = b"aws-backup/recovery-points";
    let point = evidence.recovery_point_id.ok_or("missing recovery point")?;
    let scope_id = evidence.scope_id.ok_or("missing recovery scope")?;
    let scope = format!("aws/123456789012/{scope_id}");
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::ApiOnly::BackupRecoveryPoint")?,
        id: ResourceId::parse(&point.to_string())?,
    };
    let envelope = inventory_assessment::evidence::fact::Envelope::new(
        inventory_assessment::evidence::fact::EvidenceContext::known(
            inventory_assessment::evidence::fact::Eligibility::Eligible,
            scope.as_bytes(),
        )?,
        inventory_assessment::evidence::fact::CoverageClass::Fresh,
        inventory_assessment::evidence::fact::ReasonCode::None,
        1_735_689_600_000,
        0,
        inventory_assessment::evidence::fact::AmountBasis::Absent,
    )?;
    let subject = format!("backup://rp/{point}");
    let finding = inventory_assessment::evidence::fact::Finding::new(
        check.as_str().as_bytes(),
        b"1",
        subject.as_bytes(),
        SOURCE,
        inventory_assessment::evidence::fact::EvidenceReference::from_bytes([6; 32]),
        1,
        envelope,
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
        let assessments = consume_subjects(&[evidence], THRESHOLD, LOOKBACK);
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
        } if check_id == check.as_str() && id == expected_id));
        assert_eq!(priced_component(&finding), None);
        let (report_finding, key) = backup_report_finding(check, evidence)?;
        let age_threshold = match check {
            CheckId::TemporaryMigrationBackup => 30,
            CheckId::ExpiredAmiArchive => 90,
        };
        let mut below_threshold = evidence;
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
        let mut at_threshold = evidence;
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
                status: SectionStatus::Complete,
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
            report_finding_view.amount_basis(),
            inventory_assessment::evidence::fact::AmountBasis::Absent
        );
        assert_eq!(
            consume_savings_csv(
                &[evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "deployed report fixture carries no authoritative Backup price",
        );
        let mut missing_scope = evidence;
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
                &[evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "valid observation after missing-scope rejection must recover without fabricating savings",
        );
        let conflict = [
            evidence,
            BackupEvidence {
                stored_gib: Some(499),
                ..evidence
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
        let duplicate_rows = [evidence, evidence];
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
            consume_savings_csv(&[evidence], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
            "{} accepted evidence has no authoritative price and must not publish savings",
            check.as_str(),
        );
        assert_eq!(
            consume_savings_csv(
                &[evidence, evidence],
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
        let duplicated_ids = [evidence, evidence];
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
            } if check_id == check.as_str() && id == expected_id
        ));

        let mut adverse = evidence;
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
        assert_eq!(
            consume_savings_csv(
                &[evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "valid input after an adverse case remains explicitly unpriced at the report boundary",
        );
        let recovered = consume_subjects(&[evidence], THRESHOLD, LOOKBACK);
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
            } if check_id == check.as_str() && id == expected_id
        ));
        assert_eq!(priced_component(&recovered_finding), None);
        assert!(matches!(recovered_other, Finding::NoMatch { .. }));
        let recovery_rows = [evidence, evidence];
        assert_eq!(
            consume_savings_csv(&recovery_rows, &view, &safe, THRESHOLD, LOOKBACK, "USD",)?,
            SAVINGS_CSV_HEADER,
            "{} duplicate valid evidence after rejection remains unpriced",
            check.as_str(),
        );
        let protected = [
            BackupEvidence {
                protection_or_retention_active: Some(true),
                ..evidence
            },
            BackupEvidence {
                protection_or_retention_active: Some(true),
                ..evidence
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
            } if id == evidence.recovery_point_id.unwrap_or_default()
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
                &[evidence],
                &report,
                &report_safe,
                THRESHOLD,
                LOOKBACK,
                "USD"
            )?,
            SAVINGS_CSV_HEADER,
            "a valid ID after protection rejection must not inherit a stale result",
        );
    }
    Ok(())
}

#[test]
fn missing_evidence_and_candidate_rates_stay_unpriced_at_the_batch_boundary()
-> Result<(), Box<dyn Error>> {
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
        let findings = consume_subjects(&[candidate], THRESHOLD, LOOKBACK);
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
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        ));
        assert_eq!(priced_component(&finding), None);
        assert_eq!(
            consume_savings_csv(&[candidate], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
        );
    }
    Ok(())
}

#[test]
fn ages_one_day_above_each_policy_threshold_remain_eligible_but_unpriced()
-> Result<(), Box<dyn Error>> {
    for (check, evidence) in [
        (CheckId::TemporaryMigrationBackup, {
            let mut ev = migration(31);
            ev.age_days = Some(31);
            ev
        }),
        (CheckId::ExpiredAmiArchive, {
            let mut ev = archive(91);
            ev.age_days = Some(91);
            ev
        }),
    ] {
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
                ));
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
                ));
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
            let (report_finding, key) = backup_report_finding(sibling_check, first_row)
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
                        status: SectionStatus::Complete,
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
