#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup02.rs"]
mod wbackup02;

use vstd::prelude::*;
use wbackup02::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccountId(pub i128);
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region(pub i128);
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Kind(pub i128);
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceId(pub i128);
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceKey {
    pub account: AccountId,
    pub region: Region,
    pub kind: Kind,
    pub id: ResourceId,
}

verus! {

fn policy() -> BackupPolicy {
    BackupPolicy {
        expiry_threshold_days: 31,
        redundant_copy_policy_enabled: true,
    }
}

fn primary() -> ResourceKey {
    ResourceKey {
        account: AccountId(1),
        region: Region(1),
        kind: Kind(1),
        id: ResourceId(1),
    }
}

fn copy() -> ResourceKey {
    ResourceKey {
        account: AccountId(1),
        region: Region(2),
        kind: Kind(1),
        id: ResourceId(1),
    }
}

fn copy_with_other_id() -> ResourceKey {
    ResourceKey {
        account: AccountId(1),
        region: Region(2),
        kind: Kind(1),
        id: ResourceId(2),
    }
}

fn expired(days: Option<i128>) -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject: primary(),
        kind: RecoveryPointKind::AwsBackupVault,
        copy_subject: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: days,
    }
}

fn redundant() -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject: primary(),
        kind: RecoveryPointKind::AwsBackupVault,
        copy_subject: Some(copy()),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: None,
    }
}

fn witness_expiry_boundary() {
    let result = classify(CheckId::ExpiredRecoveryPoint, &expired(Some(31)), policy());
    assert(result == Classification::Finding);
    let near_miss = classify(CheckId::ExpiredRecoveryPoint, &expired(Some(30)), policy());
    assert(near_miss == Classification::BelowThreshold { days_since_expiry: 30 });
}

fn witness_expiry_missing_signals_and_protection() {
    let no_expiry = classify(CheckId::ExpiredRecoveryPoint, &expired(None), policy());
    assert(no_expiry == Classification::NotAssessed(NotAssessedReason::MissingExpiryDate));
    let base = expired(Some(45));
    let no_lifecycle = RecoveryPointEvidence {
        lifecycle_configured: None,
        ..base
    };
    let missing = classify(CheckId::ExpiredRecoveryPoint, &no_lifecycle, policy());
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig));
    let held = RecoveryPointEvidence {
        legal_hold: Some(true),
        ..base
    };
    let excluded = classify(CheckId::ExpiredRecoveryPoint, &held, policy());
    assert(excluded == Classification::Excluded(ExclusionReason::LegalHold));
}

fn witness_redundant_copy_requires_complete_matching_identity() {
    let result = classify(CheckId::RedundantCrossRegionCopy, &redundant(), policy());
    assert(result == Classification::Finding);
    let base = redundant();
    let incomplete = RecoveryPointEvidence {
        copy_region_inventory_complete: None,
        ..base
    };
    let missing = classify(CheckId::RedundantCrossRegionCopy, &incomplete, policy());
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage));
    let different_identity = RecoveryPointEvidence {
        copy_subject: Some(copy_with_other_id()),
        ..base
    };
    let rejected = classify(CheckId::RedundantCrossRegionCopy, &different_identity, policy());
    assert(rejected == Classification::NotEligible);
    let missing_protection = RecoveryPointEvidence {
        vault_lock: None,
        ..base
    };
    let protection = classify(
        CheckId::RedundantCrossRegionCopy,
        &missing_protection,
        policy(),
    );
    assert(protection == Classification::NotAssessed(NotAssessedReason::MissingProtectionState));
    let dr = RecoveryPointEvidence {
        copy_region_dr_role: Some(true),
        ..base
    };
    let excluded = classify(CheckId::RedundantCrossRegionCopy, &dr, policy());
    assert(excluded == Classification::Excluded(ExclusionReason::DrRole));
}

}
