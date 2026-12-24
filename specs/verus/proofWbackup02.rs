#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup02.rs"]
mod wbackup02;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct AccountId(i128);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Region(i128);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Kind(i128);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResourceId(i128);
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct ResourceKey {
    account: AccountId,
    region: Region,
    kind: Kind,
    id: ResourceId,
}

impl AccountId {
    fn parse(_: &str) -> Option<Self> {
        Some(Self(1))
    }
}
impl Region {
    fn parse(value: &str) -> Option<Self> {
        Some(Self(if value == "us-east-1" { 1 } else { 2 }))
    }
}
impl Kind {
    fn parse(_: &str) -> Option<Self> {
        Some(Self(1))
    }
}
impl ResourceId {
    fn parse(value: &str) -> Option<Self> {
        Some(Self(if value == "rp-1" { 1 } else { 2 }))
    }
}
use vstd::prelude::*;
use wbackup02::*;

verus! {

fn policy() -> BackupPolicy {
    BackupPolicy {
        expiry_threshold_days: 31,
        redundant_copy_policy_enabled: true,
    }
}

fn primary() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-east-1").unwrap(),
        kind: Kind::parse("AWS::Backup::RecoveryPoint").unwrap(),
        id: ResourceId::parse("rp-1").unwrap(),
    }
}

fn copy() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-west-2").unwrap(),
        kind: Kind::parse("AWS::Backup::RecoveryPoint").unwrap(),
        id: ResourceId::parse("rp-1").unwrap(),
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
    assert(result == Classification::Finding) by {
        reveal(classify_spec);
        reveal(classify_expired_spec);
    }
    let near_miss = classify(CheckId::ExpiredRecoveryPoint, &expired(Some(30)), policy());
    assert(near_miss == Classification::BelowThreshold { days_since_expiry: 30 }) by {
        reveal(classify_spec);
        reveal(classify_expired_spec);
    }
}

fn witness_expiry_missing_signals_and_protection() {
    let no_expiry = classify(CheckId::ExpiredRecoveryPoint, &expired(None), policy());
    assert(no_expiry == Classification::NotAssessed(NotAssessedReason::MissingExpiryDate)) by {
        reveal(classify_spec);
        reveal(classify_expired_spec);
    }
    let base = expired(Some(45));
    let no_lifecycle = RecoveryPointEvidence {
        lifecycle_configured: None,
        ..base
    };
    let missing = classify(CheckId::ExpiredRecoveryPoint, &no_lifecycle, policy());
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)) by {
        reveal(classify_spec);
        reveal(classify_expired_spec);
    }
    let held = RecoveryPointEvidence {
        legal_hold: Some(true),
        ..base
    };
    let excluded = classify(CheckId::ExpiredRecoveryPoint, &held, policy());
    assert(excluded == Classification::Excluded(ExclusionReason::LegalHold)) by {
        reveal(classify_spec);
        reveal(classify_expired_spec);
    }
}

fn copy_key(id: &'static str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").unwrap(),
        region: Region::parse("us-west-2").unwrap(),
        kind: Kind::parse("AWS::Backup::RecoveryPoint").unwrap(),
        id: ResourceId::parse(id).unwrap(),
    }
}

fn witness_redundant_copy_requires_complete_matching_identity() {
    let result = classify(CheckId::RedundantCrossRegionCopy, &redundant(), policy());
    assert(result == Classification::Finding) by {
        reveal(classify_spec);
        reveal(classify_redundant_spec);
    }
    let base = redundant();
    let incomplete = RecoveryPointEvidence {
        copy_region_inventory_complete: None,
        ..base
    };
    let missing = classify(CheckId::RedundantCrossRegionCopy, &incomplete, policy());
    assert(missing == Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)) by {
        reveal(classify_spec);
        reveal(classify_redundant_spec);
    }
    let different_identity = RecoveryPointEvidence {
        copy_subject: Some(copy_key("rp-2")),
        ..base
    };
    let rejected = classify(CheckId::RedundantCrossRegionCopy, &different_identity, policy());
    assert(rejected == Classification::NotEligible) by {
        reveal(classify_spec);
        reveal(classify_redundant_spec);
    }
    let missing_protection = RecoveryPointEvidence {
        vault_lock: None,
        ..base
    };
    let protection = classify(
        CheckId::RedundantCrossRegionCopy,
        &missing_protection,
        policy(),
    );
    assert(protection == Classification::NotAssessed(NotAssessedReason::MissingProtectionState)) by {
        reveal(classify_spec);
        reveal(classify_redundant_spec);
    }
    let dr = RecoveryPointEvidence {
        copy_region_dr_role: Some(true),
        ..base
    };
    let excluded = classify(CheckId::RedundantCrossRegionCopy, &dr, policy());
    assert(excluded == Classification::Excluded(ExclusionReason::DrRole)) by {
        reveal(classify_spec);
        reveal(classify_redundant_spec);
    }
}

}
