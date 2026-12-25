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

spec fn primary_spec() -> ResourceKey {
    ResourceKey {
        account: AccountId(1),
        region: Region(1),
        kind: Kind(1),
        id: ResourceId(1),
    }
}

spec fn copy_spec() -> ResourceKey {
    ResourceKey {
        account: AccountId(1),
        region: Region(2),
        kind: Kind(1),
        id: ResourceId(1),
    }
}

fn policy() -> (result: BackupPolicy)
    ensures
        result.expiry_threshold_days == 31,
        result.redundant_copy_policy_enabled,
{
    BackupPolicy {
        expiry_threshold_days: 31,
        redundant_copy_policy_enabled: true,
    }
}

fn primary() -> (result: ResourceKey)
    ensures result == primary_spec(),
{
    ResourceKey {
        account: AccountId(1),
        region: Region(1),
        kind: Kind(1),
        id: ResourceId(1),
    }
}

fn copy() -> (result: ResourceKey)
    ensures result == copy_spec(),
{
    ResourceKey {
        account: AccountId(1),
        region: Region(2),
        kind: Kind(1),
        id: ResourceId(1),
    }
}

spec fn copy_with_other_id_spec() -> ResourceKey {
    ResourceKey {
        account: AccountId(1),
        region: Region(2),
        kind: Kind(1),
        id: ResourceId(2),
    }
}

fn copy_with_other_id() -> (result: ResourceKey)
    ensures result == copy_with_other_id_spec(),
{
    ResourceKey {
        account: AccountId(1),
        region: Region(2),
        kind: Kind(1),
        id: ResourceId(2),
    }
}

fn expired(days: Option<i128>) -> (result: RecoveryPointEvidence)
    ensures
        result.subject == primary_spec(),
        result.kind == RecoveryPointKind::AwsBackupVault,
        result.copy_subject == None::<ResourceKey>,
        result.copy_region_dr_role == None::<bool>,
        result.copy_region_inventory_complete == None::<bool>,
        result.legal_hold == Some(false),
        result.vault_lock == Some(false),
        result.lifecycle_configured == Some(true),
        result.days_since_expiry == days,
{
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

fn redundant() -> (result: RecoveryPointEvidence)
    ensures
        result.subject == primary_spec(),
        result.kind == RecoveryPointKind::AwsBackupVault,
        result.copy_subject == Some(copy_spec()),
        result.copy_region_dr_role == Some(false),
        result.copy_region_inventory_complete == Some(true),
        result.legal_hold == Some(false),
        result.vault_lock == Some(false),
        result.lifecycle_configured == Some(true),
        result.days_since_expiry == None::<i128>,
{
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

fn witness_expiry_manual_snapshot_and_protection() {
    let base = expired(Some(45));
    let manual = RecoveryPointEvidence {
        kind: RecoveryPointKind::ManualSnapshot,
        ..base
    };
    let manual_result = classify(CheckId::ExpiredRecoveryPoint, &manual, policy());
    assert(manual_result == Classification::NotEligible);
    let locked = RecoveryPointEvidence {
        vault_lock: Some(true),
        ..base
    };
    let vault_locked = classify(CheckId::ExpiredRecoveryPoint, &locked, policy());
    assert(vault_locked == Classification::Excluded(ExclusionReason::VaultLock));
    let unknown_hold = RecoveryPointEvidence {
        legal_hold: None,
        ..base
    };
    let unknown = classify(CheckId::ExpiredRecoveryPoint, &unknown_hold, policy());
    assert(unknown == Classification::NotAssessed(NotAssessedReason::MissingProtectionState));
}

fn witness_invalid_policy_blocks_both_checks() {
    let bad_policy = BackupPolicy {
        expiry_threshold_days: 30,
        redundant_copy_policy_enabled: true,
    };
    let expired_result = classify(CheckId::ExpiredRecoveryPoint, &expired(Some(45)), bad_policy);
    assert(expired_result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
    let redundant_result = classify(CheckId::RedundantCrossRegionCopy, &redundant(), bad_policy);
    assert(redundant_result == Classification::NotAssessed(NotAssessedReason::InvalidPolicy));
}

fn witness_redundant_gates_and_protection() {
    let base = redundant();
    let disabled = BackupPolicy {
        expiry_threshold_days: 31,
        redundant_copy_policy_enabled: false,
    };
    let off = classify(CheckId::RedundantCrossRegionCopy, &base, disabled);
    assert(off == Classification::NotEligible);
    let no_copy = RecoveryPointEvidence {
        copy_subject: None,
        ..base
    };
    let missing_id = classify(CheckId::RedundantCrossRegionCopy, &no_copy, policy());
    assert(missing_id == Classification::NotAssessed(NotAssessedReason::MissingRecoveryPointIdentity));
    let manual = RecoveryPointEvidence {
        kind: RecoveryPointKind::ManualSnapshot,
        ..base
    };
    let manual_result = classify(CheckId::RedundantCrossRegionCopy, &manual, policy());
    assert(manual_result == Classification::NotEligible);
    let same_region = RecoveryPointEvidence {
        copy_subject: Some(primary()),
        ..base
    };
    let same = classify(CheckId::RedundantCrossRegionCopy, &same_region, policy());
    assert(same == Classification::NotEligible);
    let no_dr = RecoveryPointEvidence {
        copy_region_dr_role: None,
        ..base
    };
    let dr_missing = classify(CheckId::RedundantCrossRegionCopy, &no_dr, policy());
    assert(dr_missing == Classification::NotAssessed(NotAssessedReason::MissingDrRole));
    let held = RecoveryPointEvidence {
        legal_hold: Some(true),
        ..base
    };
    let held_result = classify(CheckId::RedundantCrossRegionCopy, &held, policy());
    assert(held_result == Classification::Excluded(ExclusionReason::LegalHold));
}

}
