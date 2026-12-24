#[path = "wbackup02/flux_core.rs"]
pub(crate) mod flux_core;

#[cfg(any(flux, inventory_verus))]
use crate::ResourceKey;
#[cfg(not(any(flux, inventory_verus)))]
use inventory_core::inventory::ResourceKey;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    ExpiredRecoveryPoint,
    RedundantCrossRegionCopy,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryPointKind {
    AwsBackupVault,
    ManualSnapshot,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    LegalHold,
    VaultLock,
    DrRole,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingLifecycleConfig,
    MissingExpiryDate,
    MissingProtectionState,
    MissingRecoveryPointIdentity,
    MissingDrRole,
    MissingInventoryCoverage,
    InvalidPolicy,
    ResourceIdentityMismatch,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Finding,
    BelowThreshold { days_since_expiry: i128 },
    Excluded(ExclusionReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    pub expiry_threshold_days: i128,
    pub redundant_copy_policy_enabled: bool,
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryPointEvidence {
    pub subject: ResourceKey,
    pub kind: RecoveryPointKind,
    pub copy_subject: Option<ResourceKey>,
    pub copy_region_dr_role: Option<bool>,
    pub copy_region_inventory_complete: Option<bool>,
    pub legal_hold: Option<bool>,
    pub vault_lock: Option<bool>,
    pub lifecycle_configured: Option<bool>,
    pub days_since_expiry: Option<i128>,
}

#[cfg(inventory_verus)]
verus! {

pub const EXPIRY_THRESHOLD_DAYS: i128 = 31;

pub open spec fn protection_outcome_spec(evidence: &RecoveryPointEvidence) -> Classification {
    if evidence.legal_hold == Some(true) {
        Classification::Excluded(ExclusionReason::LegalHold)
    } else if evidence.vault_lock == Some(true) {
        Classification::Excluded(ExclusionReason::VaultLock)
    } else {
        Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    evidence: &RecoveryPointEvidence,
    policy: BackupPolicy,
) -> Classification {
    if policy.expiry_threshold_days != EXPIRY_THRESHOLD_DAYS {
        Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
    } else if check == CheckId::ExpiredRecoveryPoint {
        classify_expired_spec(evidence, policy)
    } else {
        classify_redundant_spec(evidence, policy)
    }
}

pub open spec fn classify_expired_spec(
    evidence: &RecoveryPointEvidence,
    _policy: BackupPolicy,
) -> Classification {
    if evidence.kind == RecoveryPointKind::ManualSnapshot {
        Classification::NotEligible
    } else if evidence.legal_hold != Some(false) || evidence.vault_lock != Some(false) {
        protection_outcome_spec(evidence)
    } else if evidence.lifecycle_configured != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    } else {
        match evidence.days_since_expiry {
            None => Classification::NotAssessed(NotAssessedReason::MissingExpiryDate),
            Some(days) => if days >= EXPIRY_THRESHOLD_DAYS {
                Classification::Finding
            } else {
                Classification::BelowThreshold { days_since_expiry: days }
            },
        }
    }
}

pub open spec fn classify_redundant_spec(
    evidence: &RecoveryPointEvidence,
    policy: BackupPolicy,
) -> Classification {
    if evidence.kind == RecoveryPointKind::ManualSnapshot || !policy.redundant_copy_policy_enabled {
        Classification::NotEligible
    } else {
        match evidence.copy_subject {
            None => Classification::NotAssessed(NotAssessedReason::MissingRecoveryPointIdentity),
            Some(copy) => redundant_copy_spec(evidence, copy),
        }
    }
}

pub open spec fn redundant_copy_spec(
    evidence: &RecoveryPointEvidence,
    copy: ResourceKey,
) -> Classification {
    if copy.account != evidence.subject.account
        || copy.kind != evidence.subject.kind
        || copy.id != evidence.subject.id
        || copy.region == evidence.subject.region
    {
        Classification::NotEligible
    } else if evidence.copy_region_dr_role == None {
        Classification::NotAssessed(NotAssessedReason::MissingDrRole)
    } else if evidence.copy_region_dr_role == Some(true) {
        Classification::Excluded(ExclusionReason::DrRole)
    } else if evidence.copy_region_inventory_complete != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
    } else if evidence.legal_hold != Some(false) || evidence.vault_lock != Some(false) {
        protection_outcome_spec(evidence)
    } else {
        Classification::Finding
    }
}

fn protection_outcome(evidence: &RecoveryPointEvidence) -> (result: Classification)
    ensures result == protection_outcome_spec(evidence),
{
    if evidence.legal_hold == Some(true) {
        Classification::Excluded(ExclusionReason::LegalHold)
    } else if evidence.vault_lock == Some(true) {
        Classification::Excluded(ExclusionReason::VaultLock)
    } else {
        Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
    }
}

pub fn classify(
    check: CheckId,
    evidence: &RecoveryPointEvidence,
    policy: BackupPolicy,
) -> (result: Classification)
    ensures result == classify_spec(check, evidence, policy),
{
    if !flux_core::policy_threshold_is_fixed(policy.expiry_threshold_days, EXPIRY_THRESHOLD_DAYS) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    match check {
        CheckId::ExpiredRecoveryPoint => classify_expired(evidence, policy),
        CheckId::RedundantCrossRegionCopy => classify_redundant(evidence, policy),
    }
}

fn classify_expired(evidence: &RecoveryPointEvidence, _policy: BackupPolicy) -> (result: Classification)
    ensures result == classify_expired_spec(evidence, _policy),
{
    if matches!(evidence.kind, RecoveryPointKind::ManualSnapshot) {
        Classification::NotEligible
    } else if !matches!(evidence.legal_hold, Some(false)) || !matches!(evidence.vault_lock, Some(false)) {
        protection_outcome(evidence)
    } else if !matches!(evidence.lifecycle_configured, Some(true)) {
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    } else {
        match evidence.days_since_expiry {
            None => Classification::NotAssessed(NotAssessedReason::MissingExpiryDate),
            Some(days) => if flux_core::expiry_threshold_reached(days, EXPIRY_THRESHOLD_DAYS) {
                Classification::Finding
            } else {
                Classification::BelowThreshold { days_since_expiry: days }
            },
        }
    }
}

fn classify_redundant(evidence: &RecoveryPointEvidence, policy: BackupPolicy) -> (result: Classification)
    ensures result == classify_redundant_spec(evidence, policy),
{
    if matches!(evidence.kind, RecoveryPointKind::ManualSnapshot) || !policy.redundant_copy_policy_enabled {
        Classification::NotEligible
    } else {
        match evidence.copy_subject {
            None => Classification::NotAssessed(NotAssessedReason::MissingRecoveryPointIdentity),
            Some(copy) => redundant_copy(evidence, copy),
        }
    }
}

fn redundant_copy(evidence: &RecoveryPointEvidence, copy: ResourceKey) -> (result: Classification)
    ensures result == redundant_copy_spec(evidence, copy),
{
    if copy.account.0 != evidence.subject.account.0
        || copy.kind.0 != evidence.subject.kind.0
        || copy.id.0 != evidence.subject.id.0
        || copy.region.0 == evidence.subject.region.0
    {
        Classification::NotEligible
    } else if matches!(evidence.copy_region_dr_role, None) {
        Classification::NotAssessed(NotAssessedReason::MissingDrRole)
    } else if matches!(evidence.copy_region_dr_role, Some(true)) {
        Classification::Excluded(ExclusionReason::DrRole)
    } else if !matches!(evidence.copy_region_inventory_complete, Some(true)) {
        Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
    } else if !matches!(evidence.legal_hold, Some(false)) || !matches!(evidence.vault_lock, Some(false)) {
        protection_outcome(evidence)
    } else {
        Classification::Finding
    }
}

}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ExpiredRecoveryPoint,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    RedundantCrossRegionCopy,
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryPointKind {
    #[cfg_attr(flux, flux::variant(RecoveryPointKind[0]))]
    AwsBackupVault,
    #[cfg_attr(flux, flux::variant(RecoveryPointKind[1]))]
    ManualSnapshot,
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    #[cfg_attr(flux, flux::variant(ExclusionReason[0]))]
    LegalHold,
    #[cfg_attr(flux, flux::variant(ExclusionReason[1]))]
    VaultLock,
    #[cfg_attr(flux, flux::variant(ExclusionReason[2]))]
    DrRole,
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    #[cfg_attr(flux, flux::variant(NotAssessedReason[0]))]
    MissingLifecycleConfig,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[1]))]
    MissingExpiryDate,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[2]))]
    MissingProtectionState,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[3]))]
    MissingRecoveryPointIdentity,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[4]))]
    MissingDrRole,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[5]))]
    MissingInventoryCoverage,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[6]))]
    InvalidPolicy,
    #[cfg_attr(flux, flux::variant(NotAssessedReason[7]))]
    ResourceIdentityMismatch,
}

#[cfg(not(inventory_verus))]
pub const EXPIRY_THRESHOLD_DAYS: i128 = 31;

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::refined_by(tag: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant(Classification[0, 0]))]
    Finding,
    #[cfg_attr(flux, flux::variant((i128[@amount]) -> Classification[1, amount]))]
    BelowThreshold { days_since_expiry: i128 },
    #[cfg_attr(flux, flux::variant((ExclusionReason[@reason]) -> Classification[2, reason]))]
    Excluded(ExclusionReason),
    #[cfg_attr(flux, flux::variant((NotAssessedReason[@reason]) -> Classification[3, reason]))]
    NotAssessed(NotAssessedReason),
    #[cfg_attr(flux, flux::variant(Classification[4, 0]))]
    NotEligible,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReviewLifecyclePolicy,
    VerifyCopyPolicyAndRetention,
}

#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::refined_by(expiry_threshold: int, redundant_enabled: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    #[cfg_attr(flux, flux::field(i128[expiry_threshold]))]
    pub expiry_threshold_days: i128,
    #[cfg_attr(flux, flux::field(bool[redundant_enabled]))]
    pub redundant_copy_policy_enabled: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryPointEvidence {
    pub subject: ResourceKey,
    pub kind: RecoveryPointKind,
    pub copy_subject: Option<ResourceKey>,
    pub copy_region_dr_role: Option<bool>,
    pub copy_region_inventory_complete: Option<bool>,
    pub legal_hold: Option<bool>,
    pub vault_lock: Option<bool>,
    pub lifecycle_configured: Option<bool>,
    pub days_since_expiry: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::ExpiredRecoveryPoint => "wbackup02.expired_recovery_point",
            Self::RedundantCrossRegionCopy => "wbackup02.redundant_cross_region_copy",
        }
    }

    pub const fn remediation(self) -> Remediation {
        match self {
            Self::ExpiredRecoveryPoint => Remediation::ReviewLifecyclePolicy,
            Self::RedundantCrossRegionCopy => Remediation::VerifyCopyPolicyAndRetention,
        }
    }
}

#[cfg(not(inventory_verus))]
impl BackupPolicy {
    pub const fn aws_default() -> Self {
        Self {
            expiry_threshold_days: EXPIRY_THRESHOLD_DAYS,
            redundant_copy_policy_enabled: false,
        }
    }
}

#[cfg(not(inventory_verus))]
fn protection_outcome(evidence: &RecoveryPointEvidence) -> Classification {
    if evidence.legal_hold == Some(true) {
        Classification::Excluded(ExclusionReason::LegalHold)
    } else if evidence.vault_lock == Some(true) {
        Classification::Excluded(ExclusionReason::VaultLock)
    } else {
        Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
    }
}

#[cfg(not(inventory_verus))]
pub fn classify(
    check: CheckId,
    evidence: &RecoveryPointEvidence,
    policy: BackupPolicy,
) -> Classification {
    if !flux_core::policy_threshold_is_fixed(policy.expiry_threshold_days, EXPIRY_THRESHOLD_DAYS) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    match check {
        CheckId::ExpiredRecoveryPoint => classify_expired(evidence, policy),
        CheckId::RedundantCrossRegionCopy => classify_redundant(evidence, policy),
    }
}

#[cfg(not(inventory_verus))]
fn classify_expired(evidence: &RecoveryPointEvidence, _policy: BackupPolicy) -> Classification {
    if evidence.kind == RecoveryPointKind::ManualSnapshot {
        Classification::NotEligible
    } else if evidence.legal_hold != Some(false) || evidence.vault_lock != Some(false) {
        protection_outcome(evidence)
    } else if evidence.lifecycle_configured != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    } else {
        match evidence.days_since_expiry {
            None => Classification::NotAssessed(NotAssessedReason::MissingExpiryDate),
            Some(days) => {
                if flux_core::expiry_threshold_reached(days, EXPIRY_THRESHOLD_DAYS) {
                    Classification::Finding
                } else {
                    Classification::BelowThreshold {
                        days_since_expiry: days,
                    }
                }
            }
        }
    }
}

#[cfg(not(inventory_verus))]
fn classify_redundant(evidence: &RecoveryPointEvidence, policy: BackupPolicy) -> Classification {
    if evidence.kind == RecoveryPointKind::ManualSnapshot || !policy.redundant_copy_policy_enabled {
        Classification::NotEligible
    } else {
        match &evidence.copy_subject {
            None => Classification::NotAssessed(NotAssessedReason::MissingRecoveryPointIdentity),
            Some(copy) => redundant_copy(evidence, copy),
        }
    }
}

#[cfg(not(inventory_verus))]
fn redundant_copy(evidence: &RecoveryPointEvidence, copy: &ResourceKey) -> Classification {
    if copy.account != evidence.subject.account
        || copy.kind != evidence.subject.kind
        || copy.id != evidence.subject.id
        || copy.region == evidence.subject.region
    {
        Classification::NotEligible
    } else if evidence.copy_region_dr_role.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDrRole)
    } else if evidence.copy_region_dr_role == Some(true) {
        Classification::Excluded(ExclusionReason::DrRole)
    } else if evidence.copy_region_inventory_complete != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
    } else if evidence.legal_hold != Some(false) || evidence.vault_lock != Some(false) {
        protection_outcome(evidence)
    } else {
        Classification::Finding
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[path = "wbackup02/intake.rs"]
pub mod intake;
