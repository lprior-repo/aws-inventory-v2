#[cfg(any(flux, inventory_verus))]
use crate::ResourceKey;
#[cfg(not(any(flux, inventory_verus)))]
use inventory_core::inventory::ResourceKey;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    #[cfg_attr(flux, flux::variant(CheckId[0]))]
    ExpiredRecoveryPoint,
    #[cfg_attr(flux, flux::variant(CheckId[1]))]
    RedundantCrossRegionCopy,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryPointKind {
    #[cfg_attr(flux, flux::variant(RecoveryPointKind[0]))]
    AwsBackupVault,
    #[cfg_attr(flux, flux::variant(RecoveryPointKind[1]))]
    ManualSnapshot,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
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

pub const EXPIRY_THRESHOLD_DAYS: i128 = 31;

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReviewLifecyclePolicy,
    VerifyCopyPolicyAndRetention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(expiry_threshold: int, redundant_enabled: bool))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    #[cfg_attr(flux, flux::field(i128[expiry_threshold]))]
    pub expiry_threshold_days: i128,
    #[cfg_attr(flux, flux::field(bool[redundant_enabled]))]
    pub redundant_copy_policy_enabled: bool,
}

#[cfg_attr(flux, flux::refined_by(
    inventory_present: Option<bool>,
    legal_hold_present: Option<bool>,
    vault_lock_present: Option<bool>,
    lifecycle_present: Option<bool>,
    days_present: Option<i128>,
))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RecoveryPointEvidence {
    pub subject: ResourceKey,
    pub kind: RecoveryPointKind,
    pub copy_subject: Option<ResourceKey>,
    pub copy_region_dr_role: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool>[inventory_present]))]
    pub copy_region_inventory_complete: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool>[legal_hold_present]))]
    pub legal_hold: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool>[vault_lock_present]))]
    pub vault_lock: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<bool>[lifecycle_present]))]
    pub lifecycle_configured: Option<bool>,
    #[cfg_attr(flux, flux::field(Option<i128>[days_present]))]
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
            redundant_copy_policy_enabled: true,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn policy_default() -> BackupPolicy {
        BackupPolicy {
            expiry_threshold_days: EXPIRY_THRESHOLD_DAYS,
            redundant_copy_policy_enabled: true,
        }
    }

    pub open spec fn policy_valid_spec(policy: BackupPolicy) -> bool {
        policy.expiry_threshold_days == EXPIRY_THRESHOLD_DAYS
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
            if evidence.legal_hold == Some(true) {
                Classification::Excluded(ExclusionReason::LegalHold)
            } else if evidence.vault_lock == Some(true) {
                Classification::Excluded(ExclusionReason::VaultLock)
            } else {
                Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
            }
        } else if evidence.lifecycle_configured != Some(true) {
            Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
        } else {
            match evidence.days_since_expiry {
                None => Classification::NotAssessed(NotAssessedReason::MissingExpiryDate),
                Some(days) if days >= EXPIRY_THRESHOLD_DAYS => Classification::Finding,
                Some(days) => Classification::BelowThreshold {
                    days_since_expiry: days,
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
        } else if let Some(copy) = &evidence.copy_subject {
            if copy.account != evidence.subject.account
                || copy.kind != evidence.subject.kind
                || copy.id != evidence.subject.id
                || copy.region == evidence.subject.region {
                Classification::NotEligible
            } else if evidence.copy_region_dr_role == None {
                Classification::NotAssessed(NotAssessedReason::MissingDrRole)
            } else if evidence.copy_region_dr_role == Some(true) {
                Classification::Excluded(ExclusionReason::DrRole)
            } else if evidence.copy_region_inventory_complete != Some(true) {
                Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage)
            } else if evidence.legal_hold != Some(false) || evidence.vault_lock != Some(false) {
                if evidence.legal_hold == Some(true) {
                    Classification::Excluded(ExclusionReason::LegalHold)
                } else if evidence.vault_lock == Some(true) {
                    Classification::Excluded(ExclusionReason::VaultLock)
                } else {
                    Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
                }
            } else {
                Classification::Finding
            }
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingRecoveryPointIdentity)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, evidence, policy)))]
pub fn classify(
    check: CheckId,
    evidence: &RecoveryPointEvidence,
    policy: BackupPolicy,
) -> Classification {
    if policy.expiry_threshold_days != EXPIRY_THRESHOLD_DAYS {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    match check {
        CheckId::ExpiredRecoveryPoint => classify_expired(evidence, policy),
        CheckId::RedundantCrossRegionCopy => classify_redundant(evidence, policy),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_expired_spec(evidence, _policy),
))]
fn classify_expired(evidence: &RecoveryPointEvidence, _policy: BackupPolicy) -> Classification {
    if evidence.kind == RecoveryPointKind::ManualSnapshot {
        Classification::NotEligible
    } else if evidence.legal_hold != Some(false) || evidence.vault_lock != Some(false) {
        if evidence.legal_hold == Some(true) {
            Classification::Excluded(ExclusionReason::LegalHold)
        } else if evidence.vault_lock == Some(true) {
            Classification::Excluded(ExclusionReason::VaultLock)
        } else {
            Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
        }
    } else if evidence.lifecycle_configured != Some(true) {
        Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
    } else {
        match evidence.days_since_expiry {
            None => Classification::NotAssessed(NotAssessedReason::MissingExpiryDate),
            Some(days) if days >= EXPIRY_THRESHOLD_DAYS => Classification::Finding,
            Some(days) => Classification::BelowThreshold {
                days_since_expiry: days,
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_redundant_spec(evidence, policy),
))]
fn classify_redundant(evidence: &RecoveryPointEvidence, policy: BackupPolicy) -> Classification {
    if evidence.kind == RecoveryPointKind::ManualSnapshot || !policy.redundant_copy_policy_enabled {
        Classification::NotEligible
    } else if let Some(copy) = &evidence.copy_subject {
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
            if evidence.legal_hold == Some(true) {
                Classification::Excluded(ExclusionReason::LegalHold)
            } else if evidence.vault_lock == Some(true) {
                Classification::Excluded(ExclusionReason::VaultLock)
            } else {
                Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
            }
        } else {
            Classification::Finding
        }
    } else {
        Classification::NotAssessed(NotAssessedReason::MissingRecoveryPointIdentity)
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[path = "wbackup02/intake.rs"]
pub mod intake;
