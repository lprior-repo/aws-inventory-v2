#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/wbackup02.rs"]
mod wbackup02;

use wbackup02::{
    BackupPolicy, CheckId, Classification, ExclusionReason, NotAssessedReason,
    RecoveryPointEvidence, RecoveryPointKind, classify,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceKey {
    account: i128,
    region: i128,
    kind: i128,
    id: i128,
}

fn primary() -> ResourceKey {
    ResourceKey {
        account: 1,
        region: 1,
        kind: 1,
        id: 1,
    }
}

fn copy() -> ResourceKey {
    ResourceKey {
        account: 1,
        region: 2,
        kind: 1,
        id: 1,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[0, 0]))]
fn expired_boundary_is_a_finding() -> Classification {
    classify(
        CheckId::ExpiredRecoveryPoint,
        &RecoveryPointEvidence {
            subject: primary(),
            kind: RecoveryPointKind::AwsBackupVault,
            copy_subject: None,
            copy_region_dr_role: None,
            copy_region_inventory_complete: None,
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: Some(31),
        },
        BackupPolicy::aws_default(),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[1, 30]))]
fn one_day_before_expiry_threshold_is_not_a_finding() -> Classification {
    classify(
        CheckId::ExpiredRecoveryPoint,
        &RecoveryPointEvidence {
            subject: primary(),
            kind: RecoveryPointKind::AwsBackupVault,
            copy_subject: None,
            copy_region_dr_role: None,
            copy_region_inventory_complete: None,
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: Some(30),
        },
        BackupPolicy::aws_default(),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[3, 0]))]
fn missing_expiry_is_not_assessed() -> Classification {
    classify(
        CheckId::ExpiredRecoveryPoint,
        &RecoveryPointEvidence {
            subject: primary(),
            kind: RecoveryPointKind::AwsBackupVault,
            copy_subject: None,
            copy_region_dr_role: None,
            copy_region_inventory_complete: None,
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: None,
        },
        BackupPolicy::aws_default(),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[0, 0]))]
fn matching_redundant_cross_region_copy_is_a_finding() -> Classification {
    classify(
        CheckId::RedundantCrossRegionCopy,
        &RecoveryPointEvidence {
            subject: primary(),
            kind: RecoveryPointKind::AwsBackupVault,
            copy_subject: Some(copy()),
            copy_region_dr_role: Some(false),
            copy_region_inventory_complete: Some(true),
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: None,
        },
        BackupPolicy::aws_default(),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[3, 5]))]
fn incomplete_copy_region_inventory_is_not_assessed() -> Classification {
    classify(
        CheckId::RedundantCrossRegionCopy,
        &RecoveryPointEvidence {
            subject: primary(),
            kind: RecoveryPointKind::AwsBackupVault,
            copy_subject: Some(copy()),
            copy_region_dr_role: Some(false),
            copy_region_inventory_complete: None,
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: None,
        },
        BackupPolicy::aws_default(),
    )
}

#[cfg_attr(flux, flux::sig(fn() -> Classification[2, 2]))]
fn dr_role_copy_is_excluded() -> Classification {
    classify(
        CheckId::RedundantCrossRegionCopy,
        &RecoveryPointEvidence {
            subject: primary(),
            kind: RecoveryPointKind::AwsBackupVault,
            copy_subject: Some(copy()),
            copy_region_dr_role: Some(true),
            copy_region_inventory_complete: Some(true),
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: None,
        },
        BackupPolicy::aws_default(),
    )
}

fn preserve_public_enum_coverage(_exclusion: ExclusionReason, _not_assessed: NotAssessedReason) {}
