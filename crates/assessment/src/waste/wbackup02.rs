//! wbackup02 — Backup recovery-point waste checks: expired recovery point and
//! redundant cross-region copy.
//!
//! Pure, deterministic, table-driven; no I/O. Evidence sources are
//! `backup:ListRecoveryPointsByBackupVault` / `DescribeRecoveryPoint`:
//! recovery-point identity, region, retention/expiry in UTC days, lifecycle
//! config, protection flags and storage bytes. Units: storage bytes are whole
//! bytes scaled 1:1; resolved rates are USD micros per byte-month. Classification
//! returns monthly savings in USD micros; the intake renders that value as
//! decimal dollars for user-facing output. Pricing is joined only on proven
//! quantities: missing required evidence yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings
//! claim. A hygiene flag alone never produces a billing claim — the priced
//! component is the computed monthly storage cost itself.
//!
//! Each check ID is isolated: the expired check only matches AWS Backup vault
//! recovery points past their lifecycle expiry, the redundant check only
//! matches same-subject cross-region copies without a proven DR role, and only
//! each check's own evidence and priced component are emitted.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wbackup02/flux_core.rs"]
pub(crate) mod flux_core;

// These types are shared by the executable and the Verus model. In particular,
// Classification uses the executable's i128 quantities rather than a separate
// spec-only int representation.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// AWS Backup vault recovery point past its lifecycle expiry date.
    ExpiredRecoveryPoint,
    /// Same-subject cross-region copy with no proven DR role.
    RedundantCrossRegionCopy,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RecoveryPointKind {
    /// An AWS Backup vault recovery point governed by a backup plan lifecycle.
    AwsBackupVault,
    /// A manually created snapshot, owned by a different slice.
    ManualSnapshot,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    /// A legal hold blocks deletion regardless of expiry.
    LegalHold,
    /// Vault Lock immutability blocks deletion regardless of expiry.
    VaultLock,
    /// The copy region serves a proven disaster-recovery role.
    DrRole,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// Lifecycle configuration was not observed or is absent, so expiry is unknown.
    MissingLifecycleConfig,
    /// The lifecycle expiry date was not observed.
    MissingExpiryDate,
    /// Legal hold or Vault Lock protection state was not observed.
    MissingProtectionState,
    /// The copy region's DR role was not observed.
    MissingDrRole,
    /// The copy region inventory was incomplete or unobserved.
    MissingInventoryCoverage,
    /// The observation window was not supplied.
    MissingObservationWindow,
    /// The observation window is shorter than the policy minimum.
    ObservationWindowTooShort,
    /// Storage bytes were not observed.
    MissingStorageBytes,
    /// The resolved per-byte-month storage rate was not observed.
    MissingStorageRate,
    /// A quantity (subject id, bytes, window) is negative.
    InvalidQuantity,
    /// A resolved rate is negative.
    InvalidRate,
    /// A policy threshold or minimum is negative.
    InvalidPolicy,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly storage cost of the offending recovery point.
    Priced { monthly_savings: i128 },
    /// A quantity was computed but sits below its threshold.
    BelowThreshold { delta: i128 },
    /// Excluded by protection or DR role; no cleanup guidance, no savings.
    Excluded(ExclusionReason),
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Recovery point does not match this check's eligible scope.
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    /// Owner reviews the lifecycle policy and expiry retention.
    ReviewLifecyclePolicy,
    /// Owner verifies the recovery objective and copy policy before retention changes.
    VerifyCopyPolicyAndRetention,
}

/// Table-driven policy constants for both checks. All thresholds are strict.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    /// Strict expiry threshold: `days_since_expiry >= expiry_threshold_days` flags.
    pub expiry_threshold_days: i128,
    /// Minimum priced monthly cost for the expired check to flag.
    pub min_priced_monthly_cost: i128,
    /// Minimum observation window in days for evidence completeness.
    pub min_observation_window_days: i128,
    /// Whether the redundant-copy policy is explicitly enabled for this account.
    pub redundant_copy_policy_enabled: bool,
    /// Minimum priced monthly cost for the redundant check to flag.
    pub min_redundant_monthly_cost: i128,
}

/// Proven recovery-point evidence. Absent means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecoveryPointEvidence {
    /// Protected-subject identity; identical across all copies of one subject.
    pub subject_id: i128,
    /// Source kind of the recovery point.
    pub kind: RecoveryPointKind,
    /// Region id where the primary recovery point lives.
    pub primary_region: i128,
    /// Region id of the cross-region copy, when one was observed.
    pub copy_region: Option<i128>,
    /// Whether the copy region serves a proven DR role.
    pub copy_region_dr_role: Option<bool>,
    /// Whether the copy region inventory was complete for the observation window.
    pub copy_region_inventory_complete: Option<bool>,
    /// Legal hold state on the recovery point.
    pub legal_hold: Option<bool>,
    /// Vault Lock immutability state on the vault.
    pub vault_lock: Option<bool>,
    /// Whether a lifecycle configuration governs expiry.
    pub lifecycle_configured: Option<bool>,
    /// Days since lifecycle expiry; negative means not yet expired.
    pub days_since_expiry: Option<i128>,
    /// Length of the observation window in days.
    pub observed_window_days: Option<i128>,
    /// Storage bytes of the recovery point (whole bytes, scaled 1:1).
    pub storage_bytes: Option<i128>,
    /// Resolved USD-micros-per-byte-month storage rate for the primary region.
    pub storage_rate_per_byte_month: Option<i128>,
    /// Resolved USD-micros-per-byte-month storage rate for the copy region.
    pub copy_storage_rate_per_byte_month: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::ExpiredRecoveryPoint => "wbackup02.expired_recovery_point",
            CheckId::RedundantCrossRegionCopy => "wbackup02.redundant_cross_region_copy",
        }
    }

    /// Advisory remediation bound to this check.
    pub const fn remediation(self) -> Remediation {
        match self {
            CheckId::ExpiredRecoveryPoint => Remediation::ReviewLifecyclePolicy,
            CheckId::RedundantCrossRegionCopy => Remediation::VerifyCopyPolicyAndRetention,
        }
    }
}

#[cfg(not(inventory_verus))]
impl BackupPolicy {
    /// Default versioned policy constants.
    pub const fn aws_default() -> Self {
        Self {
            expiry_threshold_days: 31,
            min_priced_monthly_cost: 100,
            min_observation_window_days: 1,
            redundant_copy_policy_enabled: true,
            min_redundant_monthly_cost: 100,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    /// Mirrors cargo `BackupPolicy::aws_default`.
    pub open spec fn policy_default() -> BackupPolicy {
        BackupPolicy {
            expiry_threshold_days: 31,
            min_priced_monthly_cost: 100,
            min_observation_window_days: 1,
            redundant_copy_policy_enabled: true,
            min_redundant_monthly_cost: 100,
        }
    }

    pub open spec fn policy_valid_spec(p: BackupPolicy) -> bool {
        p.expiry_threshold_days >= 0
            && p.min_priced_monthly_cost >= 0
            && p.min_observation_window_days >= 0
            && p.min_redundant_monthly_cost >= 0
    }

    pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
        match value {
            Some(v) => v >= 0,
            None => true,
        }
    }

    pub open spec fn rates_nonneg(ev: RecoveryPointEvidence) -> bool {
        opt_nonneg(ev.storage_rate_per_byte_month)
            && opt_nonneg(ev.copy_storage_rate_per_byte_month)
    }

    /// The exact result of the deployed i128 checked multiplication.
    pub open spec fn checked_product_result_spec(
        bytes: i128,
        rate: i128,
    ) -> Result<i128, NotAssessedReason> {
        if i128::MIN as int <= bytes as int * rate as int
            && bytes as int * rate as int <= i128::MAX as int
        {
            Ok(((bytes as int * rate as int) as i128))
        } else {
            Err(NotAssessedReason::ArithmeticOverflow)
        }
    }

    /// The single threshold decision: a strictly positive delta at or above
    /// the threshold flags; everything else stays below threshold.
    pub open spec fn price_at_or_above_threshold_spec(delta: i128, threshold: i128) -> bool {
        delta > 0 && delta >= threshold
    }

    pub open spec fn threshold_classification_spec(
        delta: i128,
        threshold: i128,
    ) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced {
                monthly_savings: delta,
            }
        } else {
            Classification::BelowThreshold { delta }
        }
    }

    pub open spec fn priced_storage_spec(
        bytes: i128,
        rate: i128,
        threshold: i128,
    ) -> Classification {
        match checked_product_result_spec(bytes, rate) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(monthly) => threshold_classification_spec(monthly, threshold),
        }
    }

    pub open spec fn price_storage_spec(
        ev: RecoveryPointEvidence,
        threshold: i128,
    ) -> Classification {
        match ev.storage_bytes {
            None => Classification::NotAssessed(NotAssessedReason::MissingStorageBytes),
            Some(bytes) => match ev.storage_rate_per_byte_month {
                None => Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
                Some(rate) => priced_storage_spec(bytes, rate, threshold),
            },
        }
    }

    pub open spec fn price_copy_storage_spec(
        ev: RecoveryPointEvidence,
        threshold: i128,
    ) -> Classification {
        match ev.storage_bytes {
            None => Classification::NotAssessed(NotAssessedReason::MissingStorageBytes),
            Some(bytes) => match ev.copy_storage_rate_per_byte_month {
                None => Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
                Some(rate) => priced_storage_spec(bytes, rate, threshold),
            },
        }
    }

    pub open spec fn window_gate_spec(
        ev: RecoveryPointEvidence,
        p: BackupPolicy,
    ) -> Option<NotAssessedReason> {
        match ev.observed_window_days {
            None => Some(NotAssessedReason::MissingObservationWindow),
            Some(window) if window < p.min_observation_window_days => {
                Some(NotAssessedReason::ObservationWindowTooShort)
            }
            Some(_) => None,
        }
    }

    pub open spec fn either_side(delta: i128, threshold: i128) -> bool {
        let outcome = threshold_classification_spec(delta, threshold);
        let priced = match outcome {
            Classification::Priced { .. } => true,
            _ => false,
        };
        let savings_matches = match outcome {
            Classification::Priced { monthly_savings } => monthly_savings == delta,
            Classification::BelowThreshold { delta: d } => d == delta,
            _ => false,
        };
        (priced == (delta > 0 && delta >= threshold))
            && savings_matches
            && ((match outcome {
                Classification::BelowThreshold { .. } => true,
                _ => false,
            }) == (delta <= 0 || delta < threshold))
    }

    pub open spec fn classify_expired_evidence_spec(
        ev: RecoveryPointEvidence,
        p: BackupPolicy,
    ) -> Classification {
        match ev.lifecycle_configured {
            None | Some(false) => {
                Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig)
            }
            Some(true) => match ev.days_since_expiry {
                None => Classification::NotAssessed(NotAssessedReason::MissingExpiryDate),
                Some(days) => {
                    if days < p.expiry_threshold_days {
                        Classification::BelowThreshold { delta: days }
                    } else if ev.subject_id < 0 || !opt_nonneg(ev.storage_bytes) {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if !rates_nonneg(ev) {
                        Classification::NotAssessed(NotAssessedReason::InvalidRate)
                    } else {
                        price_storage_spec(ev, p.min_priced_monthly_cost)
                    }
                }
            },
        }
    }

    pub open spec fn classify_expired_spec(
        ev: RecoveryPointEvidence,
        p: BackupPolicy,
    ) -> Classification {
        match ev.kind {
            RecoveryPointKind::ManualSnapshot => Classification::NotEligible,
            RecoveryPointKind::AwsBackupVault => match window_gate_spec(ev, p) {
                Some(reason) => Classification::NotAssessed(reason),
                None => match (ev.legal_hold, ev.vault_lock) {
                    (None, _) | (_, None) => {
                        Classification::NotAssessed(NotAssessedReason::MissingProtectionState)
                    }
                    (Some(true), _) => Classification::Excluded(ExclusionReason::LegalHold),
                    (_, Some(true)) => Classification::Excluded(ExclusionReason::VaultLock),
                    _ => classify_expired_evidence_spec(ev, p),
                },
            },
        }
    }

    pub open spec fn classify_redundant_spec(
        ev: RecoveryPointEvidence,
        p: BackupPolicy,
    ) -> Classification {
        match ev.kind {
            RecoveryPointKind::ManualSnapshot => Classification::NotEligible,
            RecoveryPointKind::AwsBackupVault => {
                if !p.redundant_copy_policy_enabled {
                    Classification::NotEligible
                } else {
                    match ev.copy_region {
                        None => Classification::NotEligible,
                        Some(region) if region == ev.primary_region => {
                            Classification::NotEligible
                        }
                        Some(_) => match ev.copy_region_dr_role {
                            None => Classification::NotAssessed(NotAssessedReason::MissingDrRole),
                            Some(true) => Classification::Excluded(ExclusionReason::DrRole),
                            Some(false) => match ev.copy_region_inventory_complete {
                                None | Some(false) => Classification::NotAssessed(
                                    NotAssessedReason::MissingInventoryCoverage,
                                ),
                                Some(true) => match window_gate_spec(ev, p) {
                                    Some(reason) => Classification::NotAssessed(reason),
                                    None => {
                                        if ev.subject_id < 0 || !opt_nonneg(ev.storage_bytes) {
                                            Classification::NotAssessed(
                                                NotAssessedReason::InvalidQuantity,
                                            )
                                        } else if !rates_nonneg(ev) {
                                            Classification::NotAssessed(
                                                NotAssessedReason::InvalidRate,
                                            )
                                        } else {
                                            price_copy_storage_spec(
                                                ev,
                                                p.min_redundant_monthly_cost,
                                            )
                                        }
                                    }
                                },
                            },
                        },
                    }
                }
            }
        }
    }

    /// The spec of the actual shared `classify` executable.
    pub open spec fn classify_spec(
        check: CheckId,
        ev: RecoveryPointEvidence,
        p: BackupPolicy,
    ) -> Classification {
        if !policy_valid_spec(p) {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else {
            match check {
                CheckId::ExpiredRecoveryPoint => classify_expired_spec(ev, p),
                CheckId::RedundantCrossRegionCopy => classify_redundant_spec(ev, p),
            }
        }
    }
}

/// Classify one recovery point against one check. This is the deployed
/// executable under both normal and inventory_verus builds.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, policy),
))]
pub fn classify(check: CheckId, ev: RecoveryPointEvidence, policy: BackupPolicy) -> Classification {
    if !policy_valid(policy) {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    match check {
        CheckId::ExpiredRecoveryPoint => classify_expired(ev, policy),
        CheckId::RedundantCrossRegionCopy => classify_redundant(ev, policy),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_expired_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_expired_spec(ev, policy),
))]
fn classify_expired(ev: RecoveryPointEvidence, policy: BackupPolicy) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_expired_spec);
        reveal(classify_expired_evidence_spec);
        reveal(window_gate_spec);
        reveal(opt_nonneg);
        reveal(rates_nonneg);
    }
    match ev.kind {
        RecoveryPointKind::ManualSnapshot => {
            #[cfg(inventory_verus)]
            proof! {
                assert(classify_expired_spec(ev, policy) == Classification::NotEligible) by {
                    reveal(classify_expired_spec);
                }
            }
            return Classification::NotEligible;
        }
        RecoveryPointKind::AwsBackupVault => {}
    }
    let window_reason = window_gate(ev, policy);
    if let Some(reason) = window_reason {
        #[cfg(inventory_verus)]
        proof! {
            assert(window_reason == window_gate_spec(ev, policy));
            assert(classify_expired_spec(ev, policy) == Classification::NotAssessed(reason)) by {
                reveal(classify_expired_spec);
                reveal(window_gate_spec);
            }
        }
        return Classification::NotAssessed(reason);
    }
    match (ev.legal_hold, ev.vault_lock) {
        (None, _) | (_, None) => {
            #[cfg(inventory_verus)]
            proof! {
                assert(window_reason == None);
                assert(classify_expired_spec(ev, policy) == Classification::NotAssessed(NotAssessedReason::MissingProtectionState)) by {
                    reveal(classify_expired_spec);
                    reveal(window_gate_spec);
                }
            }
            return Classification::NotAssessed(NotAssessedReason::MissingProtectionState);
        }
        (Some(true), _) => {
            #[cfg(inventory_verus)]
            proof! {
                assert(window_reason == None);
                assert(ev.legal_hold == Some(true));
                assert(classify_expired_spec(ev, policy) == Classification::Excluded(ExclusionReason::LegalHold)) by {
                    reveal(classify_expired_spec);
                    reveal(window_gate_spec);
                }
            }
            return Classification::Excluded(ExclusionReason::LegalHold);
        }
        (_, Some(true)) => {
            #[cfg(inventory_verus)]
            proof! {
                assert(window_reason == None);
                assert(ev.vault_lock == Some(true));
                assert(classify_expired_spec(ev, policy) == Classification::Excluded(ExclusionReason::VaultLock)) by {
                    reveal(classify_expired_spec);
                    reveal(window_gate_spec);
                }
            }
            return Classification::Excluded(ExclusionReason::VaultLock);
        }
        _ => {}
    }
    match ev.lifecycle_configured {
        None | Some(false) => {
            return Classification::NotAssessed(NotAssessedReason::MissingLifecycleConfig);
        }
        Some(true) => {}
    }
    let days = match ev.days_since_expiry {
        Some(days) => days,
        None => return Classification::NotAssessed(NotAssessedReason::MissingExpiryDate),
    };
    if days < policy.expiry_threshold_days {
        return Classification::BelowThreshold { delta: days };
    }
    let negative_storage_bytes = match ev.storage_bytes {
        Some(bytes) => bytes < 0,
        None => false,
    };
    if ev.subject_id < 0 || negative_storage_bytes {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let negative_storage_rate = match ev.storage_rate_per_byte_month {
        Some(rate) => !flux_core::nonnegative_rate(rate),
        None => false,
    };
    let negative_copy_rate = match ev.copy_storage_rate_per_byte_month {
        Some(rate) => !flux_core::nonnegative_rate(rate),
        None => false,
    };
    if negative_storage_rate || negative_copy_rate {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    price_storage(ev, policy.min_priced_monthly_cost)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_redundant_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_redundant_spec(ev, policy),
))]
fn classify_redundant(ev: RecoveryPointEvidence, policy: BackupPolicy) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_redundant_spec);
        reveal(window_gate_spec);
        reveal(opt_nonneg);
        reveal(rates_nonneg);
    }
    match ev.kind {
        RecoveryPointKind::ManualSnapshot => {
            #[cfg(inventory_verus)]
            proof! {
                assert(classify_redundant_spec(ev, policy) == Classification::NotEligible) by {
                    reveal(classify_redundant_spec);
                }
            }
            return Classification::NotEligible;
        }
        RecoveryPointKind::AwsBackupVault => {}
    }
    if !policy.redundant_copy_policy_enabled {
        return Classification::NotEligible;
    }
    match ev.copy_region {
        None => return Classification::NotEligible,
        Some(region) if region == ev.primary_region => return Classification::NotEligible,
        Some(_) => {}
    }
    match ev.copy_region_dr_role {
        None => {
            #[cfg(inventory_verus)]
            proof! {
                assert(classify_redundant_spec(ev, policy) == Classification::NotAssessed(NotAssessedReason::MissingDrRole)) by {
                    reveal(classify_redundant_spec);
                }
            }
            return Classification::NotAssessed(NotAssessedReason::MissingDrRole);
        }
        Some(true) => {
            #[cfg(inventory_verus)]
            proof! {
                assert(classify_redundant_spec(ev, policy) == Classification::Excluded(ExclusionReason::DrRole)) by {
                    reveal(classify_redundant_spec);
                }
            }
            return Classification::Excluded(ExclusionReason::DrRole);
        }
        Some(false) => {}
    }
    match ev.copy_region_inventory_complete {
        None | Some(false) => {
            return Classification::NotAssessed(NotAssessedReason::MissingInventoryCoverage);
        }
        Some(true) => {}
    }
    if let Some(reason) = window_gate(ev, policy) {
        return Classification::NotAssessed(reason);
    }
    let negative_storage_bytes = match ev.storage_bytes {
        Some(bytes) => bytes < 0,
        None => false,
    };
    if ev.subject_id < 0 || negative_storage_bytes {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let negative_storage_rate = match ev.storage_rate_per_byte_month {
        Some(rate) => !flux_core::nonnegative_rate(rate),
        None => false,
    };
    let negative_copy_rate = match ev.copy_storage_rate_per_byte_month {
        Some(rate) => !flux_core::nonnegative_rate(rate),
        None => false,
    };
    if negative_storage_rate || negative_copy_rate {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    price_copy_storage(ev, policy.min_redundant_monthly_cost)
}

/// Observation-window completeness gate; `None` means the window is usable.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(window_gate_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == window_gate_spec(ev, policy),
))]
fn window_gate(ev: RecoveryPointEvidence, policy: BackupPolicy) -> Option<NotAssessedReason> {
    match ev.observed_window_days {
        None => Some(NotAssessedReason::MissingObservationWindow),
        Some(window) if window < policy.min_observation_window_days => {
            Some(NotAssessedReason::ObservationWindowTooShort)
        }
        Some(_) => None,
    }
}

/// Monthly cost of the expired recovery point = bytes × primary-region rate,
/// then the shared threshold decision.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(price_storage_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_storage_spec(ev, threshold),
))]
fn price_storage(ev: RecoveryPointEvidence, threshold: i128) -> Classification {
    let bytes = match ev.storage_bytes {
        Some(bytes) => bytes,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStorageBytes),
    };
    let rate = match ev.storage_rate_per_byte_month {
        Some(rate) => rate,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    };
    let monthly = match checked_product(bytes, rate) {
        Ok(monthly) => monthly,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    threshold_classification(monthly, threshold)
}

/// Monthly cost of the redundant cross-region copy = bytes × copy-region rate.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(price_copy_storage_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_copy_storage_spec(ev, threshold),
))]
fn price_copy_storage(ev: RecoveryPointEvidence, threshold: i128) -> Classification {
    let bytes = match ev.storage_bytes {
        Some(bytes) => bytes,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStorageBytes),
    };
    let rate = match ev.copy_storage_rate_per_byte_month {
        Some(rate) => rate,
        None => return Classification::NotAssessed(NotAssessedReason::MissingStorageRate),
    };
    let monthly = match checked_product(bytes, rate) {
        Ok(monthly) => monthly,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    threshold_classification(monthly, threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(checked_product_result_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == checked_product_result_spec(bytes, rate),
))]
fn checked_product(bytes: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    flux_core::checked_product(bytes, rate).ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(price_at_or_above_threshold_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_at_or_above_threshold_spec(delta, threshold),
))]
#[cfg_attr(
    flux,
    flux::sig(fn(delta: i128, threshold: i128) -> bool{v: v == (delta > 0 && delta >= threshold)})
)]
fn price_at_or_above_threshold(delta: i128, threshold: i128) -> bool {
    flux_core::price_at_or_above_threshold(delta, threshold)
}

pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if price_at_or_above_threshold(delta, threshold) {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(policy_valid_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == policy_valid_spec(policy),
))]
fn policy_valid(policy: BackupPolicy) -> bool {
    policy.expiry_threshold_days >= 0
        && policy.min_priced_monthly_cost >= 0
        && policy.min_observation_window_days >= 0
        && policy.min_redundant_monthly_cost >= 0
}

/// Shared evidence-to-savings adapter for this slice; see [`intake`] docs.
#[cfg(not(inventory_verus))]
pub mod intake;
