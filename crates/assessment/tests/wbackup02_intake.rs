use inventory_assessment::evidence::fact::EvidenceReference;
use inventory_assessment::evidence::view::{SectionStatus, ViewBuilder};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wbackup01::{EconomicEffect, NoEconomicClaimReason};
use inventory_assessment::waste::wbackup02::intake::{
    BACKUP_RULE_ID, BACKUP_RULE_VERSION, BackupFindingIdentity, BackupIntake, BackupIntakeOutcome,
    BackupProjectionError, REDUNDANT_BACKUP_RULE_ID, current_savings_recommendation, resource_key,
};
use inventory_assessment::waste::wbackup02::{
    BackupPolicy, CheckId, Classification, RecoveryPointEvidence, RecoveryPointKind,
};

trait Must<T> {
    fn must(self, reason: &str) -> T;
}

impl<T, E> Must<T> for Result<T, E> {
    fn must(self, _reason: &str) -> T {
        match self {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        }
    }
}

impl<T> Must<T> for Option<T> {
    fn must(self, _reason: &str) -> T {
        match self {
            Some(value) => value,
            None => std::process::abort(),
        }
    }
}

fn key() -> inventory_core::inventory::ResourceKey {
    resource_key(
        "123456789012",
        "us-east-1",
        "AWS::Backup::RecoveryPoint",
        "rp-1",
    )
    .must("valid resource key")
}

fn evidence() -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_subject_id: None,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
    }
}

#[test]
fn classified_backup_observation_is_hygiene_only_and_emits_no_savings_amount() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let result = intake
        .record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            evidence(),
            BackupPolicy::aws_default(),
            &key,
            b"backup:DescribeRecoveryPoint",
            EvidenceReference::from_bytes([6; 32]),
            1,
            1_000,
            "wbackup02.current",
        )
        .must("record classified backup observation");

    assert_eq!(result.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(result.classification(), Classification::Finding);
    assert_eq!(
        result.economic_effect(),
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    let section = builder
        .section("wbackup02.current")
        .must("published section");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);

    let identity = BackupFindingIdentity {
        rule_id: BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    let mut amount_buffer = String::new();
    let recommendation = current_savings_recommendation(
        &builder,
        &identity,
        "wbackup02.current",
        &mut amount_buffer,
        "USD",
        BillingPeriod::Monthly,
    )
    .must("current hygiene finding");
    assert_eq!(recommendation.amount(), None);

    let view = builder.finish();
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .must("share-safe report");
    let csv = encode_savings_csv(&view, &safe, &[recommendation]).must("savings CSV");
    // The finding is hygiene-only and unpriced: the savings amount (and its
    // coverage) is unknown, never an inferred zero.
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
}

#[test]
fn redundant_copy_uses_separate_rule_identity_and_hygiene_effect() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let redundant = RecoveryPointEvidence {
        copy_subject_id: Some(7),
        copy_region: Some(2),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        ..evidence()
    };
    let result = intake
        .record_classified(
            &mut builder,
            CheckId::RedundantCrossRegionCopy,
            redundant,
            BackupPolicy::aws_default(),
            &key,
            b"backup:ListRecoveryPointsByBackupVault",
            EvidenceReference::from_bytes([7; 32]),
            1,
            1_000,
            "wbackup02.redundant",
        )
        .must("record redundant copy observation");
    assert_eq!(result.classification(), Classification::Finding);
    assert_eq!(
        result.economic_effect(),
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    let identity = BackupFindingIdentity {
        rule_id: REDUNDANT_BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    let mut amount_buffer = String::new();
    let recommendation = current_savings_recommendation(
        &builder,
        &identity,
        "wbackup02.redundant",
        &mut amount_buffer,
        "USD",
        BillingPeriod::Monthly,
    )
    .must("current redundant finding");
    assert_eq!(recommendation.amount(), None);
}

#[test]
fn rejected_classification_retires_a_previously_published_section() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let published = intake
        .record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            evidence(),
            BackupPolicy::aws_default(),
            &key,
            b"backup:DescribeRecoveryPoint",
            EvidenceReference::from_bytes([11; 32]),
            1,
            1_000,
            "wbackup02.current",
        )
        .must("publish valid finding");
    assert_eq!(published.intake_outcome(), BackupIntakeOutcome::Published);

    let mut missing_lifecycle = evidence();
    missing_lifecycle.lifecycle_configured = None;
    let rejected = intake
        .record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            missing_lifecycle,
            BackupPolicy::aws_default(),
            &key,
            b"backup:DescribeRecoveryPoint",
            EvidenceReference::from_bytes([12; 32]),
            1,
            2_000,
            "wbackup02.current",
        )
        .must("retire result when required evidence is missing");

    assert_eq!(
        rejected.classification(),
        Classification::NotAssessed(
            inventory_assessment::waste::wbackup02::NotAssessedReason::MissingLifecycleConfig
        )
    );
    assert_eq!(rejected.intake_outcome(), BackupIntakeOutcome::NotPublished);
    assert_eq!(
        builder
            .section("wbackup02.current")
            .must("retired section")
            .status(),
        SectionStatus::Unavailable
    );
    let identity = BackupFindingIdentity {
        rule_id: BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "wbackup02.current",
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::SectionNotCurrent)
    );
}

#[test]
fn current_savings_projection_requires_a_published_matching_finding() {
    let key = key();
    let builder = ViewBuilder::new();
    let identity = BackupFindingIdentity {
        rule_id: BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "missing",
            &mut String::new(),
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::SectionNotCurrent)
    );
}
