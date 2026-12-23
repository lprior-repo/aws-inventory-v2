use inventory_assessment::waste::wbackup02::*;

fn policy() -> BackupPolicy {
    BackupPolicy::aws_default()
}

fn expired_evidence(days_since_expiry: Option<i128>) -> RecoveryPointEvidence {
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
        days_since_expiry,
    }
}

fn redundant_evidence() -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject_id: 9,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_subject_id: Some(9),
        copy_region: Some(2),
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
            expired_evidence(Some(31)),
            policy()
        ),
        Classification::Finding
    );
    assert_eq!(
        classify(
            CheckId::ExpiredRecoveryPoint,
            expired_evidence(Some(30)),
            policy()
        ),
        Classification::BelowThreshold {
            days_since_expiry: 30
        }
    );
    assert_eq!(
        classify(
            CheckId::ExpiredRecoveryPoint,
            expired_evidence(None),
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingExpiryDate)
    );
    let mut missing_lifecycle = expired_evidence(Some(31));
    missing_lifecycle.lifecycle_configured = None;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, missing_lifecycle, policy()),
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    );
}

#[test]
fn expired_recovery_point_excludes_protection_and_wrong_resource_kind() {
    let mut protected = expired_evidence(Some(90));
    protected.legal_hold = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, protected, policy()),
        Classification::Excluded(ExclusionReason::LegalHold)
    );
    let mut locked = expired_evidence(Some(90));
    locked.vault_lock = Some(true);
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, locked, policy()),
        Classification::Excluded(ExclusionReason::VaultLock)
    );
    let mut manual = expired_evidence(Some(90));
    manual.kind = RecoveryPointKind::ManualSnapshot;
    assert_eq!(
        classify(CheckId::ExpiredRecoveryPoint, manual, policy()),
        Classification::NotEligible
    );
}

#[test]
fn redundant_copy_requires_same_identity_complete_inventory_and_no_dr_role() {
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            redundant_evidence(),
            policy()
        ),
        Classification::Finding
    );
    let mut missing_inventory = redundant_evidence();
    missing_inventory.copy_region_inventory_complete = None;
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            missing_inventory,
            policy()
        ),
        Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
    );
    let mut dr_copy = redundant_evidence();
    dr_copy.copy_region_dr_role = Some(true);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, dr_copy, policy()),
        Classification::Excluded(ExclusionReason::DrRole)
    );
    let mut different_subject = redundant_evidence();
    different_subject.copy_subject_id = Some(10);
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            different_subject,
            policy()
        ),
        Classification::NotEligible
    );
    let mut same_region = redundant_evidence();
    same_region.copy_region = Some(1);
    assert_eq!(
        classify(CheckId::RedundantCrossRegionCopy, same_region, policy()),
        Classification::NotEligible
    );
}

#[test]
fn missing_copy_identity_and_policy_are_not_inferred() {
    let mut missing_identity = redundant_evidence();
    missing_identity.copy_subject_id = None;
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            missing_identity,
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
            redundant_evidence(),
            disabled
        ),
        Classification::NotEligible
    );
    let mut missing_protection = redundant_evidence();
    missing_protection.vault_lock = None;
    assert_eq!(
        classify(
            CheckId::RedundantCrossRegionCopy,
            missing_protection,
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
            expired_evidence(Some(31)),
            invalid
        ),
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    );
}
