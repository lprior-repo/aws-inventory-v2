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

use inventory_assessment::waste::wbackup02::intake::resource_key;
use inventory_assessment::waste::wbackup02::*;

trait Must<T> {
    fn must(self, reason: &str) -> T;
}

impl<T, E: std::fmt::Debug> Must<T> for Result<T, E> {
    fn must(self, reason: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => panic!("{reason}: {error:?}"),
        }
    }
}

fn subject(region: &str, id: &str) -> inventory_core::inventory::ResourceKey {
    resource_key("123456789012", region, "AWS::Backup::RecoveryPoint", id)
        .must("build test resource key")
}

fn policy() -> BackupPolicy {
    BackupPolicy {
        redundant_copy_policy_enabled: true,
        ..BackupPolicy::aws_default()
    }
}

fn expired_evidence(days_since_expiry: Option<i128>) -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject: subject("us-east-1", "rp-1"),
        kind: RecoveryPointKind::AwsBackupVault,
        copy_subject: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry,
    }
}

fn redundant_evidence() -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject: subject("us-east-1", "rp-1"),
        kind: RecoveryPointKind::AwsBackupVault,
        copy_subject: Some(subject("us-west-2", "rp-1")),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: None,
    }
}

#[test]
fn expired_recovery_point_requires_lifecycle_and_at_least_31_days() {
    assert_eq!(
        classify(
            CheckId::ExpiredRecoveryPoint,
            &expired_evidence(Some(31)),
            policy()
        ),
        Classification::Finding
    );
    assert_eq!(
        classify(
            CheckId::ExpiredRecoveryPoint,
            &expired_evidence(Some(30)),
            policy()
        ),
        Classification::BelowThreshold {
            days_since_expiry: 30
        }
    );
    assert_eq!(
        classify(
            CheckId::ExpiredRecoveryPoint,
            &expired_evidence(None),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingExpiryDate)
    );
    let mut missing_lifecycle = expired_evidence(Some(31));
    missing_lifecycle.lifecycle_configured = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, &missing_lifecycle, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    );
}

#[test]
fn expired_recovery_point_excludes_protection_and_wrong_resource_kind() {
    let mut protected = expired_evidence(Some(90));
    protected.legal_hold = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, &protected, policy()),
        Classification::Excluded(ExclusionReason::LegalHold)
    );
    let mut locked = expired_evidence(Some(90));
    locked.vault_lock = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, &locked, policy()),
        Classification::Excluded(ExclusionReason::VaultLock)
    );
    let mut manual = expired_evidence(Some(90));
    manual.kind = RecoveryPointKind::ManualSnapshot;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, &manual, policy()),
        Classification::NotEligible
    );
}

#[test]
fn aws_default_does_not_enable_redundant_copy_policy() {
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            &redundant_evidence(),
            BackupPolicy::aws_default()
        ),
        Classification::NotEligible
    );
}

#[test]
fn redundant_copy_requires_same_identity_complete_inventory_and_no_dr_role() {
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            &redundant_evidence(),
            policy()
        ),
        Classification::Finding
    );
    let mut missing_inventory = redundant_evidence();
    missing_inventory.copy_region_inventory_complete = None;
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            &missing_inventory,
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
    );
    let mut dr_copy = redundant_evidence();
    dr_copy.copy_region_dr_role = Some(true);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, &dr_copy, policy()),
        Classification::Excluded(ExclusionReason::DrRole)
    );
    let mut different_subject = redundant_evidence();
    different_subject.copy_subject = Some(subject("us-west-2", "rp-2"));
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            &different_subject,
            policy()
        ),
        Classification::NotEligible
    );
    let mut same_region = redundant_evidence();
    same_region.copy_subject = Some(subject("us-east-1", "rp-1"));
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, &same_region, policy()),
        Classification::NotEligible
    );
    let mut other_account = redundant_evidence();
    other_account.copy_subject = Some(
        resource_key(
            "210987654321",
            "us-west-2",
            "AWS::Backup::RecoveryPoint",
            "rp-1",
        )
        .must("other account copy key"),
    );
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, &other_account, policy()),
        Classification::NotEligible
    );
    let mut other_kind = redundant_evidence();
    other_kind.copy_subject = Some(
        resource_key("123456789012", "us-west-2", "AWS::EC2::Snapshot", "rp-1")
            .must("other kind copy key"),
    );
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, &other_kind, policy()),
        Classification::NotEligible
    );
}

#[test]
fn missing_copy_identity_and_policy_are_not_inferred() {
    let mut missing_identity = redundant_evidence();
    missing_identity.copy_subject = None;
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            &missing_identity,
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingRecoveryPointIdentity)
    );
    let disabled = BackupPolicy {
        redundant_copy_policy_enabled: false,
        ..policy()
    };
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            &redundant_evidence(),
            disabled
        ),
        Classification::NotEligible
    );
    let mut missing_protection = redundant_evidence();
    missing_protection.vault_lock = None;
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            &missing_protection,
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
    );
    let invalid = BackupPolicy {
        expiry_threshold_days: -1,
        ..policy()
    };
    assert_eq!(
        classify(
            CheckId::ExpiredRecoveryPoint,
            &expired_evidence(Some(31)),
            invalid
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );

    for weakened_threshold in [0, 30] {
        let invalid = BackupPolicy {
            expiry_threshold_days: weakened_threshold,
            ..policy()
        };
        assert_eq!(
            classify(
                CheckId::ExpiredRecoveryPoint,
                &expired_evidence(Some(weakened_threshold + 1)),
                invalid
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        );
    }
}
