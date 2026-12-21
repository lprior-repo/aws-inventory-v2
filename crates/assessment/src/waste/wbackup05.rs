#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(all(not(inventory_verus), not(flux)))]
use crate::evidence::view::FindingView;
#[cfg(all(not(inventory_verus), not(flux)))]
use crate::report::csv::savings::{
    BillingPeriod, CurrencyCode, SavingsAmount, SavingsInputError, SavingsRecommendationInput,
};

#[path = "wbackup05/flux_core.rs"]
mod flux_core;
pub use flux_core::CheckId;

#[cfg(all(not(inventory_verus), not(flux)))]
pub const MILLISECONDS_PER_DAY: i128 = 86_400_000;

#[cfg(inventory_verus)]
verus! {
    pub const MILLISECONDS_PER_DAY: i128 = 86_400_000;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupKind {
    RecoveryPoint,
    ClusterSnapshot,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupStorageClass {
    Warm,
    Cold,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationStatus {
    Complete,
    Partial,
    Failed,
    Missing,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VaultLockStatus {
    Disabled,
    Enabled,
    NotConfigured,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbsenceProofStatus {
    Trusted,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClusterOwnershipStatus {
    Absent,
    Active,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ProtectionStatus {
    None,
    Enforced,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RetentionStatus {
    None,
    Locked,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationInterval {
    pub started_at_ms: i64,
    pub observed_at_ms: i64,
}

#[cfg(all(not(inventory_verus), not(flux)))]
mod consumer;
#[cfg(all(not(inventory_verus), not(flux)))]
pub use consumer::{
    BackupBatchResult, BackupConsumerError, BackupPriceLookup, assess_current_batch,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceUnit {
    GibibyteMonth,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopedMonthlyRate<'a> {
    /// Currency minor units charged per stored GiB-month.
    pub minor_units_per_gib_month: i128,
    /// Enforced billing unit, not caller-described metadata.
    pub unit: PriceUnit,
    /// Decimal digits that convert a currency minor unit into a major unit.
    pub fractional_digits: u8,
    pub currency: &'a str,
    pub dependency_scope: &'a str,
    pub effective_from_ms: i64,
    pub effective_through_ms: i64,
    pub source: &'a str,
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PricingEvidenceError {
    #[error("monthly Backup rate must be nonnegative")]
    NegativeRate,
    #[error("monthly Backup price currency, scope, dates, and provenance are required")]
    MissingBinding,
    #[error("monthly Backup price effective interval is invalid")]
    InvalidInterval,
    #[error("monthly Backup price currency and precision are unsupported")]
    InvalidPrecision,
}

#[cfg(all(not(inventory_verus), not(flux)))]
impl<'a> ScopedMonthlyRate<'a> {
    pub fn new(
        minor_units_per_gib_month: i128,
        unit: PriceUnit,
        fractional_digits: u8,
        currency: &'a str,
        dependency_scope: &'a str,
        effective_from_ms: i64,
        effective_through_ms: i64,
        source: &'a str,
    ) -> Result<Self, PricingEvidenceError> {
        if minor_units_per_gib_month < 0 {
            return Err(PricingEvidenceError::NegativeRate);
        }
        if currency.is_empty() || dependency_scope.is_empty() || source.is_empty() {
            return Err(PricingEvidenceError::MissingBinding);
        }
        if currency != "USD" || fractional_digits != 2 {
            return Err(PricingEvidenceError::InvalidPrecision);
        }
        if !flux_core::rate_interval_covers_observation(
            effective_from_ms,
            effective_through_ms,
            effective_from_ms,
            effective_through_ms,
        ) {
            return Err(PricingEvidenceError::InvalidInterval);
        }
        Ok(Self {
            minor_units_per_gib_month,
            unit,
            fractional_digits,
            currency,
            dependency_scope,
            effective_from_ms,
            effective_through_ms,
            source,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupEvidence<'a> {
    pub recovery_point_id: Option<&'a str>,
    pub dependency_scope: Option<&'a str>,
    pub kind: Option<BackupKind>,
    pub observation_interval: Option<ObservationInterval>,
    pub observation_status: ObservationStatus,
    pub stored_gib: Option<i128>,
    pub storage_class: Option<BackupStorageClass>,
    pub rate: Option<ScopedMonthlyRate<'a>>,
    pub vault_lock_status: VaultLockStatus,
    pub cluster_absence_proof_status: AbsenceProofStatus,
    pub cluster_ownership_status: ClusterOwnershipStatus,
    pub protection_status: ProtectionStatus,
    pub retention_status: RetentionStatus,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceUnavailable {
    MissingEvidence,
    ObservationUnavailable,
    MissingPrice,
    InvalidPricingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold,
    Excluded,
    NotAssessed(EvidenceUnavailable),
    NotMatched,
    ArithmeticOverflow,
}

impl CheckId {
    pub const ALL: [Self; 2] = [
        Self::VaultLockExcludedCleanup,
        Self::OrphanedClusterSnapshot,
    ];

    #[cfg(all(not(inventory_verus), not(flux)))]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VaultLockExcludedCleanup => "backup.vault_lock_excluded_cleanup",
            Self::OrphanedClusterSnapshot => "backup.orphaned_cluster_snapshot",
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(
        inventory_verus,
        verus_spec(result => ensures result == eligible_kind_spec(self),)
    )]
    pub fn eligible_kind(self) -> BackupKind {
        match self {
            Self::VaultLockExcludedCleanup => BackupKind::RecoveryPoint,
            Self::OrphanedClusterSnapshot => BackupKind::ClusterSnapshot,
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn eligible_kind_spec(check: CheckId) -> BackupKind {
        match check {
            CheckId::VaultLockExcludedCleanup => BackupKind::RecoveryPoint,
            CheckId::OrphanedClusterSnapshot => BackupKind::ClusterSnapshot,
        }
    }

    pub open spec fn required_text_missing_spec(value: Option<&str>) -> bool {
        match value {
            None => true,
            Some(text) => text@.len() == 0,
        }
    }

    pub open spec fn interval_covers_spec(
        interval: ObservationInterval,
        lookback_days: i128,
    ) -> bool {
        if interval.started_at_ms < 0
            || interval.observed_at_ms < interval.started_at_ms
            || lookback_days <= 0
        {
            false
        } else {
            let required = lookback_days as int * 86_400_000int;
            required <= 170_141_183_460_469_231_731_687_303_715_884_105_727int
                && interval.observed_at_ms as int - interval.started_at_ms as int >= required
        }
    }

    pub open spec fn threshold_spec(monthly_cost: i128, threshold: i128) -> Classification {
        if monthly_cost > 0 && monthly_cost >= threshold {
            Classification::Priced { monthly_savings: monthly_cost }
        } else {
            Classification::BelowThreshold
        }
    }

    pub open spec fn rate_has_valid_binding_spec(rate: ScopedMonthlyRate<'_>) -> bool {
        rate.source@.len() > 0
            && rate.currency@.len() > 0
            && rate.dependency_scope@.len() > 0
            && rate.minor_units_per_gib_month >= 0
            && rate.unit == PriceUnit::GibibyteMonth
            && rate.currency@ == "USD"@
            && rate.fractional_digits == 2
            && rate.effective_from_ms >= 0
            && rate.effective_through_ms >= rate.effective_from_ms
    }

    pub open spec fn classify_spec(
        check: CheckId,
        evidence: BackupEvidence<'_>,
        threshold: i128,
        lookback_days: i128,
    ) -> Classification {
        if required_text_missing_spec(evidence.recovery_point_id)
            || required_text_missing_spec(evidence.dependency_scope)
        {
            Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
        } else {
            match (evidence.kind, evidence.observation_interval) {
                (Some(kind), Some(interval)) => {
                    if evidence.observation_status == ObservationStatus::Missing
                        || evidence.protection_status == ProtectionStatus::Unknown
                        || evidence.retention_status == RetentionStatus::Unknown
                    {
                        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
                    } else if !interval_covers_spec(interval, lookback_days) {
                        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
                    } else if kind != eligible_kind_spec(check) {
                        Classification::NotMatched
                    } else if evidence.observation_status != ObservationStatus::Complete {
                        Classification::NotAssessed(EvidenceUnavailable::ObservationUnavailable)
                    } else {
                        match check {
                            CheckId::VaultLockExcludedCleanup => {
                                if evidence.vault_lock_status == VaultLockStatus::Unknown {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::MissingEvidence,
                                    )
                                } else if evidence.vault_lock_status != VaultLockStatus::Disabled
                                    || evidence.protection_status != ProtectionStatus::None
                                    || evidence.retention_status != RetentionStatus::None
                                {
                                    Classification::Excluded
                                } else {
                                    Classification::NotMatched
                                }
                            }
                            CheckId::OrphanedClusterSnapshot => {
                                if evidence.vault_lock_status == VaultLockStatus::Unknown
                                    || evidence.cluster_absence_proof_status
                                        != AbsenceProofStatus::Trusted
                                    || evidence.cluster_ownership_status
                                        == ClusterOwnershipStatus::Unknown
                                {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::MissingEvidence,
                                    )
                                } else if evidence.cluster_ownership_status
                                    == ClusterOwnershipStatus::Active
                                {
                                    Classification::NotMatched
                                } else if evidence.vault_lock_status != VaultLockStatus::Disabled
                                    || evidence.protection_status != ProtectionStatus::None
                                    || evidence.retention_status != RetentionStatus::None
                                {
                                    Classification::Excluded
                                } else if evidence.storage_class.is_none() {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::MissingEvidence,
                                    )
                                } else {
                                    match (evidence.stored_gib, evidence.rate) {
                                        (Some(stored_gib), Some(rate)) => {
                                            if stored_gib < 0
                                                || rate.minor_units_per_gib_month < 0
                                            {
                                                Classification::NotAssessed(
                                                    EvidenceUnavailable::InvalidPricingEvidence,
                                                )
                                            } else if !rate_matches_evidence_spec(rate, evidence) {
                                                Classification::NotAssessed(
                                                    EvidenceUnavailable::InvalidPricingEvidence,
                                                )
                                            } else {
                                                let product = stored_gib as int
                                                    * rate.minor_units_per_gib_month as int;
                                                if product
                                                    > 170_141_183_460_469_231_731_687_303_715_884_105_727int
                                                {
                                                    Classification::ArithmeticOverflow
                                                } else {
                                                    threshold_spec(product as i128, threshold)
                                                }
                                            }
                                        }
                                        (None, _) => Classification::NotAssessed(
                                            EvidenceUnavailable::MissingEvidence,
                                        ),
                                        (Some(_), None) => Classification::NotAssessed(
                                            EvidenceUnavailable::MissingPrice,
                                        ),
                                    }
                                }
                            }
                        }
                    }
                }
                _ => Classification::NotAssessed(EvidenceUnavailable::MissingEvidence),
            }
        }
    }

    pub open spec fn rate_has_valid_binding_spec(rate: ScopedMonthlyRate<'_>) -> bool {
        rate.source@.len() > 0
            && rate.currency@.len() > 0
            && rate.dependency_scope@.len() > 0
            && rate.minor_units_per_gib_month >= 0
            && rate.unit == PriceUnit::GibibyteMonth
            && rate.currency@ == "USD"@
            && rate.fractional_digits == 2
            && rate.effective_from_ms >= 0
            && rate.effective_through_ms >= rate.effective_from_ms
    }

    pub open spec fn rate_matches_evidence_spec(
        rate: ScopedMonthlyRate<'_>,
        evidence: BackupEvidence<'_>,
    ) -> bool {
        rate_has_valid_binding_spec(rate)
            && match (evidence.dependency_scope, evidence.observation_interval) {
            (Some(scope), Some(interval)) => rate.dependency_scope@ == scope@
                && interval.started_at_ms >= 0
                && interval.observed_at_ms >= interval.started_at_ms
                && rate.effective_from_ms <= interval.started_at_ms
                && rate.effective_through_ms >= interval.observed_at_ms,
                _ => false,
            }
    }

    pub open spec fn priced_spec(outcome: Classification) -> Option<i128> {
        match outcome {
            Classification::Priced { monthly_savings } => Some(monthly_savings),
            _ => None,
        }
    }

    pub open spec fn either_side(
        outcome: Classification,
        monthly_cost: int,
        threshold: int,
    ) -> bool {
        match outcome {
            Classification::Priced { monthly_savings } => {
                monthly_cost > 0 && monthly_cost >= threshold
                    && monthly_savings as int == monthly_cost
            }
            Classification::BelowThreshold => monthly_cost <= 0 || monthly_cost < threshold,
            _ => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == required_text_missing_spec(value),)
)]
fn required_text_missing(value: Option<&str>) -> bool {
    match value {
        None => true,
        Some(text) => text.is_empty(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == rate_matches_evidence_spec(rate, evidence),)
)]
#[cfg_attr(flux, flux::sig(fn(rate: ScopedMonthlyRate<'_>, evidence: BackupEvidence<'_>) -> bool{v:
    v == (!rate.source.is_empty() && !rate.currency.is_empty()
        && !rate.dependency_scope.is_empty() && rate.minor_units_per_gib_month >= 0
        && rate.unit == PriceUnit::GibibyteMonth && rate.currency == "USD"
        && rate.fractional_digits == 2
        && match (evidence.dependency_scope, evidence.observation_interval) {
            (Some(scope), Some(interval)) => rate.dependency_scope == scope
                && flux_core::rate_interval_covers_observation(rate.effective_from_ms,
                    rate.effective_through_ms, interval.started_at_ms, interval.observed_at_ms),
            _ => false,
        })
}))]
pub fn rate_matches_evidence(rate: ScopedMonthlyRate<'_>, evidence: BackupEvidence<'_>) -> bool {
    let (Some(scope), Some(interval)) = (evidence.dependency_scope, evidence.observation_interval)
    else {
        return false;
    };
    !rate.source.is_empty()
        && !rate.currency.is_empty()
        && !rate.dependency_scope.is_empty()
        && rate.minor_units_per_gib_month >= 0
        && rate.unit == PriceUnit::GibibyteMonth
        && rate.currency == "USD"
        && rate.fractional_digits == 2
        && rate.dependency_scope == scope
        && flux_core::rate_interval_covers_observation(
            rate.effective_from_ms,
            rate.effective_through_ms,
            interval.started_at_ms,
            interval.observed_at_ms,
        )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == interval_covers_spec(interval, lookback_days),)
)]
#[cfg_attr(flux, flux::sig(fn(interval: ObservationInterval, lookback_days: i128) -> bool{v:
    v == flux_core::observation_interval_covers(interval.started_at_ms, interval.observed_at_ms, lookback_days as i128)
}))]
pub fn observation_interval_covers(interval: ObservationInterval, lookback_days: i128) -> bool {
    flux_core::observation_interval_covers(
        interval.started_at_ms,
        interval.observed_at_ms,
        lookback_days,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == threshold_spec(monthly_cost, threshold),)
)]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128, threshold: i128) -> Classification{v:
    match v { Classification::Priced { monthly_savings } => monthly_savings == monthly_cost
        && monthly_cost > 0 && monthly_cost >= threshold,
        Classification::BelowThreshold => monthly_cost <= 0 || monthly_cost < threshold,
        _ => false }
}))]
pub fn classify_threshold(monthly_cost: i128, threshold: i128) -> Classification {
    if flux_core::threshold_met(monthly_cost, threshold) {
        Classification::Priced {
            monthly_savings: monthly_cost,
        }
    } else {
        Classification::BelowThreshold
    }
}

/// The single executable classification core. The specification above is only
/// its Verus contract; Cargo and Verus witnesses both call this function.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == classify_spec(check, evidence, threshold, lookback_days),)
)]
pub fn classify(
    check: CheckId,
    evidence: BackupEvidence<'_>,
    threshold: i128,
    lookback_days: i128,
) -> Classification {
    if required_text_missing(evidence.recovery_point_id)
        || required_text_missing(evidence.dependency_scope)
    {
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    }

    let (Some(kind), Some(interval)) = (evidence.kind, evidence.observation_interval) else {
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    };

    if evidence.observation_status == ObservationStatus::Missing
        || evidence.protection_status == ProtectionStatus::Unknown
        || evidence.retention_status == RetentionStatus::Unknown
    {
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    }
    if !observation_interval_covers(interval, lookback_days) {
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    }
    if kind != check.eligible_kind() {
        return Classification::NotMatched;
    }
    if evidence.observation_status != ObservationStatus::Complete {
        return Classification::NotAssessed(EvidenceUnavailable::ObservationUnavailable);
    }

    match check {
        CheckId::VaultLockExcludedCleanup => {
            match flux_core::vault_cleanup_gate_code(
                evidence.vault_lock_status != VaultLockStatus::Unknown,
                evidence.vault_lock_status == VaultLockStatus::Disabled,
                evidence.protection_status == ProtectionStatus::None,
                evidence.retention_status == RetentionStatus::None,
            ) {
                0 => Classification::NotAssessed(EvidenceUnavailable::MissingEvidence),
                1 => Classification::Excluded,
                _ => Classification::NotMatched,
            }
        }
        CheckId::OrphanedClusterSnapshot => {
            match flux_core::orphan_snapshot_gate_code(
                evidence.cluster_absence_proof_status == AbsenceProofStatus::Trusted,
                evidence.cluster_ownership_status != ClusterOwnershipStatus::Unknown,
                evidence.cluster_ownership_status == ClusterOwnershipStatus::Active,
                evidence.vault_lock_status != VaultLockStatus::Unknown,
                evidence.vault_lock_status == VaultLockStatus::Disabled,
                evidence.protection_status == ProtectionStatus::None,
                evidence.retention_status == RetentionStatus::None,
            ) {
                0 => return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence),
                1 => return Classification::NotMatched,
                2 => return Classification::Excluded,
                _ => {}
            }
            let Some(stored_gib) = evidence.stored_gib else {
                return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
            };
            if evidence.storage_class.is_none() {
                return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
            }
            let Some(rate) = evidence.rate else {
                return Classification::NotAssessed(EvidenceUnavailable::MissingPrice);
            };
            if stored_gib < 0
                || rate.minor_units_per_gib_month < 0
                || rate.unit != PriceUnit::GibibyteMonth
                || rate.currency != "USD"
                || rate.fractional_digits != 2
            {
                return Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence);
            }
            if !rate_matches_evidence(rate, evidence) {
                return Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence);
            }
            let Some(monthly_cost) =
                flux_core::monthly_cost(stored_gib, rate.minor_units_per_gib_month)
            else {
                return Classification::ArithmeticOverflow;
            };
            classify_threshold(monthly_cost, threshold)
        }
    }
}

/// Pricing join used by the consuming boundary. Only a proven positive quantity
/// produces a component; unknown, excluded, unmatched, and overflow are not zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == priced_spec(outcome),)
)]
pub fn priced_classification(outcome: Classification) -> Option<i128> {
    match outcome {
        Classification::Priced { monthly_savings } => Some(monthly_savings),
        _ => None,
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingClaim {
    Never,
    ProvenQuantityOnly,
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BackupPolicy {
    pub check: CheckId,
    pub stable_id: &'static str,
    pub eligible_kind: BackupKind,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold: &'static str,
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
    pub pricing_claim: PricingClaim,
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub const VAULT_LOCK_POLICY: BackupPolicy = BackupPolicy {
    check: CheckId::VaultLockExcludedCleanup,
    stable_id: "backup.vault_lock_excluded_cleanup",
    eligible_kind: BackupKind::RecoveryPoint,
    aws_source: "AWS Backup DescribeRecoveryPoint and ListRecoveryPointsByBackupVault",
    units: "GiB-month and currency minor units; hygiene outcome only",
    evidenced_signal: "complete scoped recovery-point observation with vault-lock state",
    threshold: "not applicable; this hygiene control never creates a billing claim",
    lookback_days: 30,
    exclusions: "vault lock enabled or unconfigured, enforced protection, locked retention",
    remediation: "review the excluded recovery point; do not automate cleanup or claim savings",
    pricing_claim: PricingClaim::Never,
};

#[cfg(all(not(inventory_verus), not(flux)))]
pub const ORPHANED_CLUSTER_POLICY: BackupPolicy = BackupPolicy {
    check: CheckId::OrphanedClusterSnapshot,
    stable_id: "backup.orphaned_cluster_snapshot",
    eligible_kind: BackupKind::ClusterSnapshot,
    aws_source: "AWS Backup recovery-point inventory joined to trusted cluster-absence, ownership, and vault-lock evidence",
    units: "stored GiB × scoped, dated currency minor units per GiB-month",
    evidenced_signal: "complete scoped orphan observation, trusted absence proof, absent ownership, disabled vault lock, interval, stored GiB, and a provenance-backed rate valid for the resource scope and observation interval",
    threshold: "positive stored_gib × valid scoped and dated currency minor units per GiB-month >= threshold in those minor units",
    lookback_days: 30,
    exclusions: "enabled or unconfigured vault lock, enforced protection, or locked retention",
    remediation: "retain the snapshot unless trusted absence, absent ownership, and disabled lock are all proven",
    pricing_claim: PricingClaim::ProvenQuantityOnly,
};

#[cfg(all(not(inventory_verus), not(flux)))]
pub const POLICY_TABLE: [&BackupPolicy; 2] = [&VAULT_LOCK_POLICY, &ORPHANED_CLUSTER_POLICY];

#[cfg(all(not(inventory_verus), not(flux)))]
pub const fn policy(check: CheckId) -> &'static BackupPolicy {
    match check {
        CheckId::VaultLockExcludedCleanup => &VAULT_LOCK_POLICY,
        CheckId::OrphanedClusterSnapshot => &ORPHANED_CLUSTER_POLICY,
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Finding {
    pub check_id: &'static str,
    pub recovery_point_id: Option<String>,
    pub dependency_scope: Option<String>,
    pub outcome: Classification,
    pub unpriced_reason: Option<&'static str>,
    pub policy: &'static BackupPolicy,
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    /// Full inventory identity when emitted by the public report consumer.
    /// Pure assessments do not have a report binding and leave this absent.
    pub resource: Option<inventory_core::inventory::ResourceKey>,
    pub findings: [Finding; 2],
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn unpriced_reason(check: CheckId, outcome: Classification) -> Option<&'static str> {
    match outcome {
        Classification::Priced { .. } => None,
        Classification::BelowThreshold => {
            Some("positive proven cost is below the configured threshold")
        }
        Classification::Excluded => match check {
            CheckId::VaultLockExcludedCleanup => {
                Some("vault-lock hygiene exclusion; no billing claim is made")
            }
            CheckId::OrphanedClusterSnapshot => {
                Some("vault lock, protection, or retention blocks cleanup guidance")
            }
        },
        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence) => Some(
            "required identity, kind, interval, scope, observation state, quantity, cluster absence proof, ownership, protection, retention, or vault-lock evidence is unavailable",
        ),
        Classification::NotAssessed(EvidenceUnavailable::MissingPrice) => {
            Some("no dated price evidence was supplied")
        }
        Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence) => {
            Some("price amount, scope, or effective interval is invalid for the observation")
        }
        Classification::NotAssessed(EvidenceUnavailable::ObservationUnavailable) => {
            Some("the observation is partial or failed")
        }
        Classification::NotMatched => {
            Some("the resource kind or cluster ownership is ineligible for this policy")
        }
        Classification::ArithmeticOverflow => {
            Some("the proven quantity exceeds the supported currency range")
        }
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn assess_one(
    check: CheckId,
    evidence: BackupEvidence<'_>,
    threshold: i128,
    lookback_days: i128,
) -> Finding {
    let policy = policy(check);
    let outcome = classify(check, evidence, threshold, lookback_days);
    let identity_is_unknown = matches!(
        outcome,
        Classification::NotAssessed(
            EvidenceUnavailable::MissingEvidence | EvidenceUnavailable::ObservationUnavailable
        )
    );
    Finding {
        check_id: policy.stable_id,
        recovery_point_id: (!identity_is_unknown)
            .then(|| evidence.recovery_point_id.map(str::to_owned))
            .flatten(),
        dependency_scope: (!identity_is_unknown)
            .then(|| evidence.dependency_scope.map(str::to_owned))
            .flatten(),
        outcome,
        unpriced_reason: unpriced_reason(check, outcome),
        policy,
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub fn assess(evidence: BackupEvidence<'_>, threshold: i128, lookback_days: i128) -> Assessment {
    Assessment {
        resource: None,
        findings: [
            assess_one(
                CheckId::VaultLockExcludedCleanup,
                evidence,
                threshold,
                lookback_days,
            ),
            assess_one(
                CheckId::OrphanedClusterSnapshot,
                evidence,
                threshold,
                lookback_days,
            ),
        ],
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub fn priced_component(finding: &Finding) -> Option<i128> {
    priced_classification(finding.outcome)
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Debug, thiserror::Error)]
pub enum RecommendationError {
    #[error("finding rule, subject, or dependency scope does not match the Backup evidence")]
    EvidenceLinkMismatch,
    #[error("price currency differs from the dated price evidence")]
    PricingCurrencyMismatch,
    #[error("no price evidence was supplied for this Backup resource")]
    MissingPricingEvidence,
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
}

#[cfg(all(not(inventory_verus), not(flux)))]
const BACKUP_SUBJECT_PREFIX: &[u8] = b"backup://rp/";

#[cfg(all(not(inventory_verus), not(flux)))]
fn minor_units_as_decimal(minor_units: i128, fractional_digits: u8) -> Option<String> {
    if minor_units < 0 || fractional_digits != 2 {
        return None;
    }
    let divisor = 100i128;
    let whole = minor_units / divisor;
    let fractional = minor_units % divisor;
    Some(format!("{whole}.{fractional:02}"))
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn evidence_link_matches(
    check: CheckId,
    evidence: BackupEvidence<'_>,
    finding_view: FindingView<'_>,
) -> bool {
    let (Some(recovery_point_id), Some(dependency_scope)) =
        (evidence.recovery_point_id, evidence.dependency_scope)
    else {
        return false;
    };
    let finding = finding_view.finding();
    if finding_view.resource().id.as_str().as_bytes() != recovery_point_id.as_bytes()
        || finding_view.resource().kind.as_str() != "AWS::Backup::RecoveryPoint"
        || evidence.kind != Some(check.eligible_kind())
        || finding.rule_id() != check.as_str().as_bytes()
        || finding.evidence_source() != dependency_scope.as_bytes()
    {
        return false;
    }
    match finding.subject_key().strip_prefix(BACKUP_SUBJECT_PREFIX) {
        Some(subject) => subject == recovery_point_id.as_bytes(),
        None => false,
    }
}

/// Projects the real pure-core result into the savings CSV boundary. The
/// finding must carry the same stable rule, recovery-point subject, and
/// dependency scope as the evidence; failures never leave a partial amount.
#[cfg(all(not(inventory_verus), not(flux)))]
pub fn priced_recommendation<'a>(
    check: CheckId,
    evidence: BackupEvidence<'_>,
    threshold: i128,
    lookback_days: i128,
    finding_view: FindingView<'a>,
    currency: &'a str,
    period: BillingPeriod,
    amount_out: &'a mut String,
) -> Result<Option<SavingsRecommendationInput<'a>>, RecommendationError> {
    amount_out.clear();
    let outcome = classify(check, evidence, threshold, lookback_days);
    let Some(amount) = priced_classification(outcome) else {
        return Ok(None);
    };
    if !evidence_link_matches(check, evidence, finding_view) {
        return Err(RecommendationError::EvidenceLinkMismatch);
    }
    CurrencyCode::new(currency).map_err(SavingsInputError::from)?;
    let Some(rate) = evidence.rate else {
        return Err(RecommendationError::MissingPricingEvidence);
    };
    if !rate_matches_evidence(rate, evidence) {
        return Ok(None);
    }
    if rate.currency != currency {
        return Err(RecommendationError::PricingCurrencyMismatch);
    }
    let amount_text = minor_units_as_decimal(amount, rate.fractional_digits).ok_or(
        RecommendationError::SavingsInput(SavingsInputError::InvalidAmount),
    )?;
    SavingsAmount::new(&amount_text).map_err(SavingsInputError::from)?;
    amount_out.push_str(&amount_text);

    // The exact amount and currency values passed here were validated above,
    // before borrowing the caller-owned buffer. Thus the constructor cannot
    // reject this publication after `amount_out` is borrowed for `'a`.
    let recommendation =
        SavingsRecommendationInput::new(finding_view, Some(amount_out.as_str()), currency, period)?;
    Ok(Some(recommendation))
}

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    use super::*;

    fn vault_evidence() -> BackupEvidence<'static> {
        BackupEvidence {
            recovery_point_id: Some("recovery-point-1"),
            dependency_scope: Some("210987654321:us-east-1:AWSBackup"),
            kind: Some(BackupKind::RecoveryPoint),
            observation_interval: Some(ObservationInterval {
                started_at_ms: 0,
                observed_at_ms: 30 * 86_400_000,
            }),
            observation_status: ObservationStatus::Complete,
            stored_gib: Some(10),
            storage_class: Some(BackupStorageClass::Warm),
            rate: Some(ScopedMonthlyRate {
                minor_units_per_gib_month: 25,
                unit: PriceUnit::GibibyteMonth,
                fractional_digits: 2,
                currency: "USD",
                dependency_scope: "210987654321:us-east-1:AWSBackup",
                effective_from_ms: 0,
                effective_through_ms: i64::MAX,
                source: "fixture:dated-price",
            }),
            vault_lock_status: VaultLockStatus::Enabled,
            cluster_absence_proof_status: AbsenceProofStatus::Trusted,
            cluster_ownership_status: ClusterOwnershipStatus::Absent,
            protection_status: ProtectionStatus::None,
            retention_status: RetentionStatus::None,
        }
    }

    fn orphan_evidence() -> BackupEvidence<'static> {
        BackupEvidence {
            recovery_point_id: Some("cluster-snapshot-1"),
            kind: Some(BackupKind::ClusterSnapshot),
            vault_lock_status: VaultLockStatus::Disabled,
            ..vault_evidence()
        }
    }

    fn finding(check: CheckId, evidence: BackupEvidence<'static>) -> Finding {
        assess_one(check, evidence, 100, 30)
    }

    fn assessment_finding<'a>(assessment: &'a Assessment, check: CheckId) -> &'a Finding {
        match assessment
            .findings
            .iter()
            .find(|finding| finding.check_id == check.as_str())
        {
            Some(finding) => finding,
            None => panic!("registered check is missing"),
        }
    }

    #[test]
    fn policy_table_has_distinct_complete_stable_policies() {
        assert_eq!(CheckId::ALL.len(), POLICY_TABLE.len());
        assert_ne!(
            VAULT_LOCK_POLICY.stable_id,
            ORPHANED_CLUSTER_POLICY.stable_id
        );
        for policy in POLICY_TABLE {
            assert!(!policy.stable_id.is_empty());
            assert!(!policy.aws_source.is_empty());
            assert!(!policy.units.is_empty());
            assert!(!policy.evidenced_signal.is_empty());
            assert!(!policy.threshold.is_empty());
            assert_eq!(policy.lookback_days, 30);
            assert!(!policy.exclusions.is_empty());
            assert!(!policy.remediation.is_empty());
            assert_eq!(policy.check.eligible_kind(), policy.eligible_kind);
        }
        assert_eq!(VAULT_LOCK_POLICY.pricing_claim, PricingClaim::Never);
        assert_eq!(
            ORPHANED_CLUSTER_POLICY.pricing_claim,
            PricingClaim::ProvenQuantityOnly
        );
    }

    #[test]
    fn vault_lock_hygiene_is_excluded_and_never_priced() {
        let evidence = BackupEvidence {
            vault_lock_status: VaultLockStatus::Enabled,
            stored_gib: Some(1_000_000),
            rate: Some(ScopedMonthlyRate {
                minor_units_per_gib_month: 1_000_000,
                unit: PriceUnit::GibibyteMonth,
                fractional_digits: 2,
                currency: "USD",
                dependency_scope: "210987654321:us-east-1:AWSBackup",
                effective_from_ms: 0,
                effective_through_ms: i64::MAX,
                source: "fixture:dated-price",
            }),
            ..vault_evidence()
        };
        let finding = finding(CheckId::VaultLockExcludedCleanup, evidence);
        assert_eq!(finding.outcome, Classification::Excluded);
        assert_eq!(priced_component(&finding), None);
        assert_eq!(
            finding.unpriced_reason,
            Some("vault-lock hygiene exclusion; no billing claim is made")
        );
    }

    #[test]
    fn orphan_isolates_only_its_id_evidence_and_price() {
        let assessment = assess(orphan_evidence(), 100, 30);
        let orphan = assessment_finding(&assessment, CheckId::OrphanedClusterSnapshot);
        let vault = assessment_finding(&assessment, CheckId::VaultLockExcludedCleanup);
        assert_eq!(orphan.check_id, "backup.orphaned_cluster_snapshot");
        assert_eq!(
            orphan.recovery_point_id.as_deref(),
            Some("cluster-snapshot-1")
        );
        assert_eq!(
            orphan.outcome,
            Classification::Priced {
                monthly_savings: 250
            }
        );
        assert_eq!(priced_component(orphan), Some(250));
        assert_eq!(vault.outcome, Classification::NotMatched);
        assert_eq!(priced_component(vault), None);
    }

    #[test]
    fn vault_isolates_only_its_id_and_explicit_unpriced_reason() {
        let assessment = assess(vault_evidence(), 100, 30);
        let vault = assessment_finding(&assessment, CheckId::VaultLockExcludedCleanup);
        let orphan = assessment_finding(&assessment, CheckId::OrphanedClusterSnapshot);
        assert_eq!(vault.check_id, "backup.vault_lock_excluded_cleanup");
        assert_eq!(vault.recovery_point_id.as_deref(), Some("recovery-point-1"));
        assert_eq!(vault.outcome, Classification::Excluded);
        assert_eq!(priced_component(vault), None);
        assert!(vault.unpriced_reason.is_some());
        assert_eq!(orphan.outcome, Classification::NotMatched);
    }

    #[test]
    fn exact_threshold_and_adjacent_values_are_deterministic() {
        assert_eq!(
            classify_threshold(100, 100),
            Classification::Priced {
                monthly_savings: 100
            }
        );
        assert_eq!(classify_threshold(99, 100), Classification::BelowThreshold);
        assert_eq!(
            classify_threshold(101, 100),
            Classification::Priced {
                monthly_savings: 101
            }
        );
        assert_eq!(classify_threshold(0, 0), Classification::BelowThreshold);
        assert_eq!(classify_threshold(-5, -10), Classification::BelowThreshold);
        assert_eq!(
            classify(CheckId::OrphanedClusterSnapshot, orphan_evidence(), 250, 30),
            Classification::Priced {
                monthly_savings: 250
            }
        );
        assert_eq!(
            classify(CheckId::OrphanedClusterSnapshot, orphan_evidence(), 251, 30),
            Classification::BelowThreshold
        );
    }

    #[test]
    fn missing_identity_after_valid_case_has_no_stale_savings() {
        let valid = finding(CheckId::OrphanedClusterSnapshot, orphan_evidence());
        assert_eq!(priced_component(&valid), Some(250));
        let rejected = finding(
            CheckId::OrphanedClusterSnapshot,
            BackupEvidence {
                recovery_point_id: None,
                ..orphan_evidence()
            },
        );
        assert_eq!(
            rejected.outcome,
            Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
        );
        assert_eq!(priced_component(&rejected), None);
        assert_eq!(priced_component(&valid), Some(250));
        assert_eq!(
            rejected.unpriced_reason,
            Some(
                "required identity, kind, interval, scope, observation state, quantity, cluster absence proof, ownership, protection, retention, or vault-lock evidence is unavailable",
            )
        );
    }

    #[test]
    fn empty_identity_and_scope_are_unknown() {
        for evidence in [
            BackupEvidence {
                recovery_point_id: Some(""),
                ..orphan_evidence()
            },
            BackupEvidence {
                dependency_scope: Some(""),
                ..orphan_evidence()
            },
        ] {
            let finding = finding(CheckId::OrphanedClusterSnapshot, evidence);
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
            );
            assert_eq!(priced_component(&finding), None);
        }
    }

    #[test]
    fn missing_or_insufficient_observation_interval_is_unknown() {
        for evidence in [
            BackupEvidence {
                observation_interval: None,
                ..orphan_evidence()
            },
            BackupEvidence {
                observation_interval: Some(ObservationInterval {
                    started_at_ms: 1,
                    observed_at_ms: 30 * 86_400_000,
                }),
                ..orphan_evidence()
            },
        ] {
            let finding = finding(CheckId::OrphanedClusterSnapshot, evidence);
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
            );
            assert_eq!(priced_component(&finding), None);
        }
    }

    #[test]
    fn exact_interval_boundary_and_invalid_intervals() {
        assert!(observation_interval_covers(
            ObservationInterval {
                started_at_ms: 0,
                observed_at_ms: 30 * 86_400_000,
            },
            30,
        ));
        assert!(!observation_interval_covers(
            ObservationInterval {
                started_at_ms: 0,
                observed_at_ms: 30 * 86_400_000 - 1,
            },
            30,
        ));
        assert!(!observation_interval_covers(
            ObservationInterval {
                started_at_ms: -1,
                observed_at_ms: 30 * 86_400_000,
            },
            30,
        ));
        assert!(!observation_interval_covers(
            ObservationInterval {
                started_at_ms: 2,
                observed_at_ms: 1,
            },
            1,
        ));
        assert!(!observation_interval_covers(
            ObservationInterval {
                started_at_ms: 0,
                observed_at_ms: i64::MAX,
            },
            i128::MAX,
        ));
    }

    #[test]
    fn missing_dependency_scope_quantity_or_kind_is_unknown() {
        for evidence in [
            BackupEvidence {
                dependency_scope: None,
                ..orphan_evidence()
            },
            BackupEvidence {
                kind: None,
                ..orphan_evidence()
            },
            BackupEvidence {
                stored_gib: None,
                ..orphan_evidence()
            },
        ] {
            let finding = finding(CheckId::OrphanedClusterSnapshot, evidence);
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
            );
            assert_eq!(priced_component(&finding), None);
        }
    }

    #[test]
    fn missing_price_is_recoverable_and_keeps_its_own_reason() {
        let missing = BackupEvidence {
            rate: None,
            ..orphan_evidence()
        };
        let missing_finding = finding(CheckId::OrphanedClusterSnapshot, missing);
        assert_eq!(
            missing_finding.outcome,
            Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
        );
        assert_eq!(priced_component(&missing_finding), None);
        assert_eq!(
            missing_finding.unpriced_reason,
            Some("no dated price evidence was supplied")
        );

        let recovered = BackupEvidence {
            rate: orphan_evidence().rate,
            ..missing
        };
        let recovered_finding = finding(CheckId::OrphanedClusterSnapshot, recovered);
        assert_eq!(
            recovered_finding.outcome,
            Classification::Priced {
                monthly_savings: 250
            }
        );
        assert_eq!(priced_component(&recovered_finding), Some(250));
    }

    #[test]
    fn partial_and_failed_observations_are_not_successful_evidence() {
        for status in [ObservationStatus::Partial, ObservationStatus::Failed] {
            let finding = finding(
                CheckId::OrphanedClusterSnapshot,
                BackupEvidence {
                    observation_status: status,
                    ..orphan_evidence()
                },
            );
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::ObservationUnavailable)
            );
            assert_eq!(priced_component(&finding), None);
        }
    }

    #[test]
    fn missing_observation_protection_retention_or_lock_state_is_unknown() {
        for evidence in [
            BackupEvidence {
                observation_status: ObservationStatus::Missing,
                ..orphan_evidence()
            },
            BackupEvidence {
                protection_status: ProtectionStatus::Unknown,
                ..orphan_evidence()
            },
            BackupEvidence {
                retention_status: RetentionStatus::Unknown,
                ..orphan_evidence()
            },
        ] {
            let finding = finding(CheckId::OrphanedClusterSnapshot, evidence);
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
            );
            assert_eq!(priced_component(&finding), None);
        }

        let unknown_lock = finding(
            CheckId::VaultLockExcludedCleanup,
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Unknown,
                ..vault_evidence()
            },
        );
        assert_eq!(
            unknown_lock.outcome,
            Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
        );
        assert_eq!(priced_component(&unknown_lock), None);
    }

    #[test]
    fn active_wrong_kind_counterexample_does_not_match() {
        let finding = finding(
            CheckId::OrphanedClusterSnapshot,
            BackupEvidence {
                kind: Some(BackupKind::RecoveryPoint),
                ..orphan_evidence()
            },
        );
        assert_eq!(finding.outcome, Classification::NotMatched);
        assert_eq!(priced_component(&finding), None);
    }

    #[test]
    fn protection_and_retention_block_both_cleanup_policies() {
        for check in CheckId::ALL {
            let base = match check {
                CheckId::VaultLockExcludedCleanup => vault_evidence(),
                CheckId::OrphanedClusterSnapshot => orphan_evidence(),
            };
            for evidence in [
                BackupEvidence {
                    protection_status: ProtectionStatus::Enforced,
                    ..base
                },
                BackupEvidence {
                    retention_status: RetentionStatus::Locked,
                    ..base
                },
            ] {
                let finding = finding(check, evidence);
                assert_eq!(finding.outcome, Classification::Excluded);
                assert_eq!(priced_component(&finding), None);
            }
        }
    }

    #[test]
    fn orphan_requires_trusted_absence_absent_ownership_and_disabled_lock() {
        for evidence in [
            BackupEvidence {
                cluster_absence_proof_status: AbsenceProofStatus::Unknown,
                ..orphan_evidence()
            },
            BackupEvidence {
                cluster_ownership_status: ClusterOwnershipStatus::Unknown,
                ..orphan_evidence()
            },
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Unknown,
                ..orphan_evidence()
            },
            BackupEvidence {
                cluster_ownership_status: ClusterOwnershipStatus::Active,
                vault_lock_status: VaultLockStatus::Unknown,
                ..orphan_evidence()
            },
        ] {
            let finding = finding(CheckId::OrphanedClusterSnapshot, evidence);
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
            );
            assert_eq!(priced_component(&finding), None);
        }

        for evidence in [
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Enabled,
                ..orphan_evidence()
            },
            BackupEvidence {
                vault_lock_status: VaultLockStatus::NotConfigured,
                ..orphan_evidence()
            },
        ] {
            let finding = finding(CheckId::OrphanedClusterSnapshot, evidence);
            assert_eq!(finding.outcome, Classification::Excluded);
            assert_eq!(priced_component(&finding), None);
        }

        let active = BackupEvidence {
            cluster_ownership_status: ClusterOwnershipStatus::Active,
            ..orphan_evidence()
        };
        for evidence in [
            active,
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Enabled,
                ..active
            },
            BackupEvidence {
                protection_status: ProtectionStatus::Enforced,
                ..active
            },
            BackupEvidence {
                retention_status: RetentionStatus::Locked,
                ..active
            },
        ] {
            let finding = finding(CheckId::OrphanedClusterSnapshot, evidence);
            assert_eq!(finding.outcome, Classification::NotMatched);
            assert_eq!(priced_component(&finding), None);
        }
    }

    #[test]
    fn vault_lock_not_configured_is_also_excluded() {
        let finding = finding(
            CheckId::VaultLockExcludedCleanup,
            BackupEvidence {
                vault_lock_status: VaultLockStatus::NotConfigured,
                ..vault_evidence()
            },
        );
        assert_eq!(finding.outcome, Classification::Excluded);
        assert_eq!(priced_component(&finding), None);
    }

    #[test]
    fn nonpositive_lookback_is_unknown() {
        for lookback in [0, -1, i128::MIN] {
            assert_eq!(
                classify(
                    CheckId::OrphanedClusterSnapshot,
                    orphan_evidence(),
                    100,
                    lookback,
                ),
                Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
            );
        }
    }

    #[test]
    fn nonpositive_cost_is_below_threshold_not_zero_savings() {
        for (stored, rate) in [(0, 25), (10, 0)] {
            let finding = finding(
                CheckId::OrphanedClusterSnapshot,
                BackupEvidence {
                    stored_gib: Some(stored),
                    rate: Some(ScopedMonthlyRate {
                        minor_units_per_gib_month: rate,
                        unit: PriceUnit::GibibyteMonth,
                        fractional_digits: 2,
                        currency: "USD",
                        dependency_scope: "210987654321:us-east-1:AWSBackup",
                        effective_from_ms: 0,
                        effective_through_ms: i64::MAX,
                        source: "fixture:dated-price",
                    }),
                    ..orphan_evidence()
                },
            );
            assert_eq!(finding.outcome, Classification::BelowThreshold);
            assert_eq!(priced_component(&finding), None);
        }
        for (stored, rate) in [(-1, 25), (10, -25), (-10, -25)] {
            let finding = finding(
                CheckId::OrphanedClusterSnapshot,
                BackupEvidence {
                    stored_gib: Some(stored),
                    rate: Some(ScopedMonthlyRate {
                        minor_units_per_gib_month: rate,
                        unit: PriceUnit::GibibyteMonth,
                        fractional_digits: 2,
                        currency: "USD",
                        dependency_scope: "210987654321:us-east-1:AWSBackup",
                        effective_from_ms: 0,
                        effective_through_ms: i64::MAX,
                        source: "fixture:dated-price",
                    }),
                    ..orphan_evidence()
                },
            );
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence)
            );
            assert_eq!(priced_component(&finding), None);
        }
    }

    #[test]
    fn invalid_dated_price_is_not_used_to_calculate_savings() {
        let base = orphan_evidence();
        for rate in [
            ScopedMonthlyRate {
                unit: PriceUnit::GibibyteMonth,
                fractional_digits: 11,
                ..base.rate.unwrap()
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GibibyteMonth,
                fractional_digits: 0,
                ..base.rate.unwrap()
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GibibyteMonth,
                dependency_scope: "another-scope",
                ..base.rate.unwrap()
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GibibyteMonth,
                effective_through_ms: 30 * 86_400_000 - 1,
                ..base.rate.unwrap()
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GibibyteMonth,
                effective_from_ms: 1,
                ..base.rate.unwrap()
            },
            ScopedMonthlyRate {
                source: "",
                ..base.rate.unwrap()
            },
        ] {
            let finding = finding(
                CheckId::OrphanedClusterSnapshot,
                BackupEvidence {
                    rate: Some(rate),
                    ..base
                },
            );
            assert_eq!(
                finding.outcome,
                Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence)
            );
            assert_eq!(priced_component(&finding), None);
        }
    }

    #[test]
    fn rate_matching_rejects_invalid_rate_and_observation_intervals() {
        let base = orphan_evidence();
        let valid_rate = base.rate.unwrap();
        for rate in [
            ScopedMonthlyRate {
                effective_from_ms: -1,
                ..valid_rate
            },
            ScopedMonthlyRate {
                effective_from_ms: 2,
                effective_through_ms: 1,
                ..valid_rate
            },
        ] {
            assert!(!rate_matches_evidence(rate, base));
        }
        for interval in [
            ObservationInterval {
                started_at_ms: -1,
                observed_at_ms: 30,
            },
            ObservationInterval {
                started_at_ms: 30,
                observed_at_ms: 29,
            },
        ] {
            assert!(!rate_matches_evidence(
                valid_rate,
                BackupEvidence {
                    observation_interval: Some(interval),
                    ..base
                }
            ));
        }
    }

    #[test]
    fn minor_units_convert_to_usd_major_units_at_currency_precision() {
        assert_eq!(minor_units_as_decimal(12_500, 2).as_deref(), Some("125.00"));
        assert_eq!(minor_units_as_decimal(10, 2).as_deref(), Some("0.10"));
        assert_eq!(minor_units_as_decimal(0, 2).as_deref(), Some("0.00"));
        assert_eq!(minor_units_as_decimal(12_500, 0), None);
        assert!(minor_units_as_decimal(i128::MAX, 2).is_some());
        assert_eq!(minor_units_as_decimal(1, 11), None);
    }

    #[test]
    fn checked_price_constructor_rejects_invalid_binding() {
        assert!(matches!(
            ScopedMonthlyRate::new(1, PriceUnit::GibibyteMonth, 2, "", "scope", 0, 1, "source"),
            Err(PricingEvidenceError::MissingBinding)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GibibyteMonth,
                2,
                "USD",
                "scope",
                2,
                1,
                "source"
            ),
            Err(PricingEvidenceError::InvalidInterval)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GibibyteMonth,
                2,
                "USD",
                "scope",
                -1,
                1,
                "source"
            ),
            Err(PricingEvidenceError::InvalidInterval)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                -1,
                PriceUnit::GibibyteMonth,
                2,
                "USD",
                "scope",
                0,
                1,
                "source"
            ),
            Err(PricingEvidenceError::NegativeRate)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GibibyteMonth,
                11,
                "USD",
                "scope",
                0,
                1,
                "source"
            ),
            Err(PricingEvidenceError::InvalidPrecision)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GibibyteMonth,
                0,
                "USD",
                "scope",
                0,
                1,
                "source"
            ),
            Err(PricingEvidenceError::InvalidPrecision)
        ));
    }

    #[test]
    fn arithmetic_overflow_is_explicit_and_unpriced() {
        let finding = finding(
            CheckId::OrphanedClusterSnapshot,
            BackupEvidence {
                stored_gib: Some(i128::MAX),
                rate: Some(ScopedMonthlyRate {
                    minor_units_per_gib_month: 2,
                    unit: PriceUnit::GibibyteMonth,
                    fractional_digits: 2,
                    currency: "USD",
                    dependency_scope: "210987654321:us-east-1:AWSBackup",
                    effective_from_ms: 0,
                    effective_through_ms: i64::MAX,
                    source: "fixture:dated-price",
                }),
                ..orphan_evidence()
            },
        );
        assert_eq!(finding.outcome, Classification::ArithmeticOverflow);
        assert_eq!(priced_component(&finding), None);
    }

    #[test]
    fn unlocked_unprotected_vault_hygiene_case_never_matches_or_prices() {
        let finding = finding(
            CheckId::VaultLockExcludedCleanup,
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Disabled,
                ..vault_evidence()
            },
        );
        assert_eq!(finding.outcome, Classification::NotMatched);
        assert_eq!(priced_component(&finding), None);
    }

    #[test]
    fn excluded_hygiene_case_does_not_even_join_pricing() {
        let finding = finding(
            CheckId::VaultLockExcludedCleanup,
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Enabled,
                stored_gib: Some(i128::MAX),
                rate: Some(ScopedMonthlyRate {
                    minor_units_per_gib_month: 2,
                    unit: PriceUnit::GibibyteMonth,
                    fractional_digits: 2,
                    currency: "USD",
                    dependency_scope: "210987654321:us-east-1:AWSBackup",
                    effective_from_ms: 0,
                    effective_through_ms: i64::MAX,
                    source: "fixture:dated-price",
                }),
                ..vault_evidence()
            },
        );
        assert_eq!(finding.outcome, Classification::Excluded);
        assert_eq!(priced_component(&finding), None);
    }

    #[test]
    fn duplicate_observation_is_pure_and_does_not_duplicate_pack_items() {
        let first = assess(orphan_evidence(), 100, 30);
        let duplicate = assess(orphan_evidence(), 100, 30);
        assert_eq!(first, duplicate);
        assert_eq!(first.findings.len(), CheckId::ALL.len());
        for check in CheckId::ALL {
            assert_eq!(
                first
                    .findings
                    .iter()
                    .filter(|finding| finding.check_id == check.as_str())
                    .count(),
                1
            );
        }
        assert_eq!(
            first
                .findings
                .iter()
                .filter(|finding| priced_component(finding).is_some())
                .count(),
            1
        );
    }

    #[test]
    fn accepted_then_rejected_assessments_do_not_share_results() {
        let accepted = finding(CheckId::OrphanedClusterSnapshot, orphan_evidence());
        assert_eq!(priced_component(&accepted), Some(250));
        assert_eq!(accepted.unpriced_reason, None);

        let rejected = finding(
            CheckId::OrphanedClusterSnapshot,
            BackupEvidence {
                observation_interval: None,
                ..orphan_evidence()
            },
        );
        assert_eq!(priced_component(&rejected), None);
        assert!(rejected.unpriced_reason.is_some());
        assert_eq!(priced_component(&accepted), Some(250));
        assert_eq!(
            accepted,
            finding(CheckId::OrphanedClusterSnapshot, orphan_evidence())
        );
    }
}
