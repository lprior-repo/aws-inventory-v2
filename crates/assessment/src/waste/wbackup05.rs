use super::micros::meets_threshold;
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
pub enum ClusterInventoryStatus {
    Complete,
    Incomplete,
    Missing,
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
#[path = "wbackup05/consumer.rs"]
mod consumer;
#[cfg(all(not(inventory_verus), not(flux)))]
pub use consumer::{
    BackupBatchResult, BackupConsumerError, BackupPriceLookup, assess_current_batch,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceUnit {
    GigabyteMonth,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopedMonthlyRate<'a> {
    pub scaled_usd_per_gigabyte_month: i128,
    pub unit: PriceUnit,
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
        scaled_usd_per_gigabyte_month: i128,
        unit: PriceUnit,
        fractional_digits: u8,
        currency: &'a str,
        dependency_scope: &'a str,
        effective: (i64, i64),
        source: &'a str,
    ) -> Result<Self, PricingEvidenceError> {
        let (effective_from_ms, effective_through_ms) = effective;
        if scaled_usd_per_gigabyte_month < 0 {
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
            scaled_usd_per_gigabyte_month,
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
    pub snapshot_age_days: Option<u32>,
    pub measured_monthly_charge_minor: Option<i128>,
    pub measured_monthly_charge_ref: Option<&'a str>,
    pub binding_quote_ref: Option<&'a str>,
    pub cluster_inventory_ref: Option<&'a str>,
    pub cluster_absence_ref: Option<&'a str>,
    pub cluster_inventory_status: ClusterInventoryStatus,
    pub vault_lock_mode: Option<&'a str>,
    pub vault_lock_mode_ref: Option<&'a str>,
    pub retention_expires_at_ms: Option<i64>,
    pub retention_expires_at_ref: Option<&'a str>,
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
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceUnavailable {
    #[cfg_attr(flux, flux::variant(EvidenceUnavailable[0]))]
    MissingEvidence,
    #[cfg_attr(flux, flux::variant(EvidenceUnavailable[1]))]
    ObservationUnavailable,
    #[cfg_attr(flux, flux::variant(EvidenceUnavailable[2]))]
    MissingPrice,
    #[cfg_attr(flux, flux::variant(EvidenceUnavailable[3]))]
    InvalidPricingEvidence,
    #[cfg_attr(flux, flux::variant(EvidenceUnavailable[4]))]
    ProtectionStateUnknown,
    #[cfg_attr(flux, flux::variant(EvidenceUnavailable[5]))]
    IncompleteClusterInventory,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    #[cfg_attr(flux, flux::variant(UnpricedReason[0]))]
    MissingMeasuredCharge,
    #[cfg_attr(flux, flux::variant(UnpricedReason[1]))]
    MissingBindingQuote,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int, savings: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant((i128[@monthly_savings]) -> Classification[0, monthly_savings]))]
    Priced { monthly_savings: i128 },
    #[cfg_attr(flux, flux::variant(Classification[1, 0]))]
    BelowThreshold,
    #[cfg_attr(flux, flux::variant(Classification[2, 0]))]
    Excluded,
    #[cfg_attr(flux, flux::variant((EvidenceUnavailable[@reason]) -> Classification[3, reason]))]
    NotAssessed(EvidenceUnavailable),
    #[cfg_attr(flux, flux::variant(Classification[4, 0]))]
    NotMatched,
    #[cfg_attr(flux, flux::variant(Classification[5, 0]))]
    ArithmeticOverflow,
    #[cfg_attr(flux, flux::variant((UnpricedReason[@reason]) -> Classification[6, reason]))]
    UnpricedWaste(UnpricedReason),
}

impl CheckId {
    pub const ALL: [Self; 2] = [
        Self::VaultLockExcludedCleanup,
        Self::OrphanedClusterSnapshot,
    ];

    #[cfg(all(not(inventory_verus), not(flux)))]
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::VaultLockExcludedCleanup => "backup.vault_lock_cleanup_excluded",
            Self::OrphanedClusterSnapshot => "backup.orphaned_cluster_snapshot",
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(
        inventory_verus,
        verus_spec(result => ensures result == eligible_kind_spec(self),)
    )]
    #[must_use]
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
            Some(text) => text@ == ""@,
        }
    }

    pub open spec fn text_matches_spec(value: &str, expected: &str) -> bool {
        value@ == expected@
    }

    pub open spec fn rate_interval_covers_spec(
        rate_start_ms: i64,
        rate_end_ms: i64,
        observation_start_ms: i64,
        observation_end_ms: i64,
    ) -> bool {
        rate_start_ms >= 0
            && observation_start_ms >= 0
            && rate_end_ms >= rate_start_ms
            && observation_end_ms >= observation_start_ms
            && rate_start_ms <= observation_start_ms
            && rate_end_ms >= observation_end_ms
    }

    pub open spec fn rate_matches_fields_spec(
        rate: ScopedMonthlyRate<'_>,
        scope: &str,
        interval: ObservationInterval,
    ) -> bool {
        !required_text_missing_spec(Some(rate.source))
            && !required_text_missing_spec(Some(rate.currency))
            && !required_text_missing_spec(Some(rate.dependency_scope))
            && rate.scaled_usd_per_gigabyte_month >= 0
            && rate.unit == PriceUnit::GigabyteMonth
            && text_matches_spec(rate.currency, "USD")
            && rate.fractional_digits == 2
            && text_matches_spec(rate.dependency_scope, scope)
            && rate_interval_covers_spec(
                rate.effective_from_ms,
                rate.effective_through_ms,
                interval.started_at_ms,
                interval.observed_at_ms,
            )
    }

    pub open spec fn rate_fields_match(
        rate: ScopedMonthlyRate<'_>,
        scope: &str,
        interval: ObservationInterval,
    ) -> bool {
        rate_matches_fields_spec(rate, scope, interval)
    }

    pub open spec fn interval_covers_spec(
        interval: ObservationInterval,
        lookback_days: i128,
    ) -> bool {
        if interval.started_at_ms < 0
            || interval.observed_at_ms < interval.started_at_ms
            || lookback_days <= 0
            || lookback_days > 106_751_991_167
        {
            false
        } else {
            let required = lookback_days as int * 86_400_000int;
            required <= 9_223_372_036_854_775_807int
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

    pub open spec fn classify_kind_mismatch_spec(
        check: CheckId,
        evidence: BackupEvidence<'_>,
        lookback_days: i128,
    ) -> bool {
        !required_text_missing_spec(evidence.recovery_point_id)
            && !required_text_missing_spec(evidence.dependency_scope)
            && evidence.kind.is_some()
            && evidence.observation_interval.is_some()
            && (match (evidence.kind, evidence.observation_interval) {
                (Some(kind), Some(interval)) => {
                    evidence.observation_status != ObservationStatus::Missing
                        && evidence.protection_status != ProtectionStatus::Unknown
                        && evidence.retention_status != RetentionStatus::Unknown
                        && interval_covers_spec(interval, lookback_days)
                        && kind != eligible_kind_spec(check)
                }
                _ => false,
            })
    }

    pub open spec fn vault_state_unknown_spec(evidence: BackupEvidence<'_>) -> bool {
        evidence.vault_lock_status == VaultLockStatus::Unknown
            || (match evidence.vault_lock_mode_ref {
                Some(reference) => required_text_missing_spec(Some(reference)),
                None => true,
            })
            || (match evidence.retention_expires_at_ref {
                Some(reference) => required_text_missing_spec(Some(reference)),
                None => true,
            })
            || (match evidence.vault_lock_mode {
                Some(mode) => {
                    required_text_missing_spec(Some(mode))
                        || (text_matches_spec(mode, "compliance")
                            == text_matches_spec(mode, "governance"))
                }
                None => true,
            })
            || (match evidence.retention_expires_at_ms {
                Some(timestamp) => timestamp < 0,
                None => true,
            })
            || evidence.protection_status == ProtectionStatus::Unknown
            || evidence.retention_status == RetentionStatus::Unknown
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
                                if vault_state_unknown_spec(evidence) {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::ProtectionStateUnknown,
                                    )
                                } else if evidence.vault_lock_status == VaultLockStatus::Enabled
                                    || evidence.protection_status != ProtectionStatus::None
                                    || evidence.retention_status != RetentionStatus::None
                                    || (match evidence.retention_expires_at_ms {
                                        Some(expires) => expires > interval.observed_at_ms,
                                        None => false,
                                    })
                                {
                                    Classification::Excluded
                                } else {
                                    Classification::NotMatched
                                }
                            }
                            CheckId::OrphanedClusterSnapshot => {
                                if evidence.protection_status == ProtectionStatus::Unknown
                                    || evidence.retention_status == RetentionStatus::Unknown
                                    || evidence.vault_lock_status == VaultLockStatus::Unknown
                                    || evidence.cluster_absence_proof_status
                                        != AbsenceProofStatus::Trusted
                                    || evidence.cluster_ownership_status
                                        == ClusterOwnershipStatus::Unknown
                                {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::MissingEvidence,
                                    )
                                } else if evidence.cluster_inventory_status
                                    != ClusterInventoryStatus::Complete
                                {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::IncompleteClusterInventory,
                                    )
                                } else if evidence.cluster_ownership_status
                                    == ClusterOwnershipStatus::Active
                                {
                                    Classification::NotMatched
                                } else if evidence.snapshot_age_days.is_none() {
                                    Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
                                } else if (match evidence.snapshot_age_days {
                                    Some(age) => age < 91,
                                    None => false,
                                }) {
                                    Classification::NotMatched
                                } else if evidence.vault_lock_status != VaultLockStatus::Disabled
                                    || evidence.protection_status != ProtectionStatus::None
                                    || evidence.retention_status != RetentionStatus::None
                                    || (match evidence.retention_expires_at_ms {
                                        Some(expires) => expires > interval.observed_at_ms,
                                        None => false,
                                    })
                                {
                                    Classification::Excluded
                                } else if required_text_missing_spec(evidence.cluster_inventory_ref)
                                    || required_text_missing_spec(evidence.cluster_absence_ref)
                                {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::MissingEvidence,
                                    )
                                } else if (match evidence.measured_monthly_charge_minor {
                                    Some(amount) => amount < 0,
                                    None => false,
                                }) {
                                    Classification::NotAssessed(
                                        EvidenceUnavailable::InvalidPricingEvidence,
                                    )
                                } else if (match evidence.measured_monthly_charge_minor {
                                    Some(_) => match evidence.measured_monthly_charge_ref {
                                        Some(reference) => required_text_missing_spec(Some(reference)),
                                        None => true,
                                    },
                                    None => true,
                                })
                                {
                                    Classification::UnpricedWaste(
                                        UnpricedReason::MissingMeasuredCharge,
                                    )
                                } else if (match evidence.binding_quote_ref {
                                    Some(reference) => {
                                        required_text_missing_spec(Some(reference))
                                    }
                                    None => true,
                                })
                                {
                                    Classification::UnpricedWaste(UnpricedReason::MissingBindingQuote)
                                } else {
                                    match (evidence.stored_gib, evidence.storage_class, evidence.rate) {
                                        (Some(stored_gib), Some(storage_class), Some(rate)) => {
                                            if stored_gib < 0
                                                || (storage_class != BackupStorageClass::Warm
                                                    && storage_class != BackupStorageClass::Cold)
                                                || rate.scaled_usd_per_gigabyte_month < 0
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
                                                    * rate.scaled_usd_per_gigabyte_month as int;
                                                let denominator = 762_939_453_125int;
                                                let minor = (product / denominator) * 8192int
                                                    + ((product % denominator) * 8192int
                                                        + 381_469_726_563int)
                                                        / denominator;
                                                if product > i128::MAX as int
                                                    || minor > i128::MAX as int
                                                {
                                                    Classification::ArithmeticOverflow
                                                } else if (match evidence.measured_monthly_charge_minor {
                                                    Some(amount) => amount as int != minor,
                                                    None => true,
                                                }) {
                                                    Classification::NotAssessed(
                                                        EvidenceUnavailable::InvalidPricingEvidence,
                                                    )
                                                } else {
                                                    threshold_spec(minor as i128, threshold)
                                                }
                                            }
                                        }
                                        (None, _, _) | (_, None, _) => Classification::NotAssessed(
                                            EvidenceUnavailable::MissingEvidence,
                                        ),
                                        (Some(_), Some(_), None) => Classification::NotAssessed(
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


    pub open spec fn rate_matches_evidence_spec(
        rate: ScopedMonthlyRate<'_>,
        evidence: BackupEvidence<'_>,
    ) -> bool {
        match (evidence.dependency_scope, evidence.observation_interval) {
            (Some(scope), Some(interval)) => rate_matches_fields_spec(rate, scope, interval),
            _ => false,
        }
    }

    pub open spec fn priced_spec(outcome: Classification) -> Option<i128> {
        match outcome {
            Classification::Priced { monthly_savings } => Some(monthly_savings),
            _ => None,
        }
    }

    pub open spec fn either_side_spec(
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
        Some(text) => text_matches(text, ""),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value@ == expected@),))]
fn text_matches(value: &str, expected: &str) -> bool {
    value == expected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b),))]
#[expect(
    clippy::match_like_matches_macro,
    reason = "explicit variant pairs keep the Verus spec in a form Verus accepts"
)]
fn backup_kind_eq(a: BackupKind, b: BackupKind) -> bool {
    match (a, b) {
        (BackupKind::RecoveryPoint, BackupKind::RecoveryPoint) => true,
        (BackupKind::ClusterSnapshot, BackupKind::ClusterSnapshot) => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == vault_state_unknown_spec(evidence),)
)]
fn vault_state_unknown(evidence: BackupEvidence<'_>) -> bool {
    matches!(evidence.vault_lock_status, VaultLockStatus::Unknown)
        || (match evidence.vault_lock_mode_ref {
            Some(reference) => required_text_missing(Some(reference)),
            None => true,
        })
        || (match evidence.retention_expires_at_ref {
            Some(reference) => required_text_missing(Some(reference)),
            None => true,
        })
        || (match evidence.vault_lock_mode {
            Some(mode) => {
                required_text_missing(Some(mode))
                    || (text_matches(mode, "compliance") == text_matches(mode, "governance"))
            }
            None => true,
        })
        || (match evidence.retention_expires_at_ms {
            Some(timestamp) => timestamp < 0,
            None => true,
        })
        || matches!(evidence.protection_status, ProtectionStatus::Unknown)
        || matches!(evidence.retention_status, RetentionStatus::Unknown)
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn resource_evidence_reference_matches(
    scope: Option<&str>,
    id: Option<&str>,
    kind: &str,
    field: &str,
    reference: Option<&str>,
) -> bool {
    let (Some(present_scope), Some(present_id), Some(present_reference)) = (scope, id, reference)
    else {
        return false;
    };
    let Some(account_region) = present_scope.strip_prefix("aws/") else {
        return false;
    };
    let expected = format!("backup-source://{account_region}/{kind}/{present_id}/{field}");
    present_reference == expected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == rate_matches_fields_spec(rate, scope, interval),)
)]
fn rate_matches_fields_exec(
    rate: ScopedMonthlyRate<'_>,
    scope: &str,
    interval: ObservationInterval,
) -> bool {
    let interval_covers = flux_core::rate_interval_covers_observation(
        rate.effective_from_ms,
        rate.effective_through_ms,
        interval.started_at_ms,
        interval.observed_at_ms,
    );
    let source_missing = required_text_missing(Some(rate.source));
    let currency_missing = required_text_missing(Some(rate.currency));
    let scope_missing = required_text_missing(Some(rate.dependency_scope));
    let currency_matches = text_matches(rate.currency, "USD");
    let scope_matches = text_matches(rate.dependency_scope, scope);
    let amount_nonnegative = rate.scaled_usd_per_gigabyte_month >= 0;
    let unit_is_gib_month = matches!(rate.unit, PriceUnit::GigabyteMonth);
    let precision_is_cents = rate.fractional_digits == 2;
    let result = !source_missing
        && !currency_missing
        && !scope_missing
        && amount_nonnegative
        && unit_is_gib_month
        && currency_matches
        && precision_is_cents
        && scope_matches
        && interval_covers;
    #[cfg(inventory_verus)]
    let source_missing_exec = required_text_missing(Some(rate.source));
    #[cfg(inventory_verus)]
    let currency_missing_exec = required_text_missing(Some(rate.currency));
    #[cfg(inventory_verus)]
    let scope_missing_exec = required_text_missing(Some(rate.dependency_scope));
    #[cfg(inventory_verus)]
    let currency_matches_exec = text_matches(rate.currency, "USD");
    #[cfg(inventory_verus)]
    let scope_matches_exec = text_matches(rate.dependency_scope, scope);
    #[cfg(inventory_verus)]
    let interval_covers_exec = flux_core::rate_interval_covers_observation(
        rate.effective_from_ms,
        rate.effective_through_ms,
        interval.started_at_ms,
        interval.observed_at_ms,
    );
    #[cfg(inventory_verus)]
    proof! {
        reveal(required_text_missing_spec);
        reveal(text_matches_spec);
        reveal(rate_matches_fields_spec);
        reveal(rate_interval_covers_spec);
        assert(source_missing == required_text_missing_spec(Some(rate.source)));
        assert(currency_missing == required_text_missing_spec(Some(rate.currency)));
        assert(scope_missing == required_text_missing_spec(Some(rate.dependency_scope)));
        assert(currency_matches == text_matches_spec(rate.currency, "USD"));
        assert(scope_matches == text_matches_spec(rate.dependency_scope, scope));
        assert(source_missing == source_missing_exec);
        assert(currency_missing == currency_missing_exec);
        assert(scope_missing == scope_missing_exec);
        assert(currency_matches == currency_matches_exec);
        assert(scope_matches == scope_matches_exec);
        assert(interval_covers == interval_covers_exec);
        assert(result == (!source_missing
            && !currency_missing
            && !scope_missing
            && amount_nonnegative
            && unit_is_gib_month
            && currency_matches
            && precision_is_cents
            && scope_matches
            && interval_covers));
        assert(rate_matches_fields_spec(rate, scope, interval)
            == (!required_text_missing_spec(Some(rate.source))
                && !required_text_missing_spec(Some(rate.currency))
                && !required_text_missing_spec(Some(rate.dependency_scope))
                && rate.scaled_usd_per_gigabyte_month >= 0
                && rate.unit == PriceUnit::GigabyteMonth
                && text_matches_spec(rate.currency, "USD")
                && rate.fractional_digits == 2
                && text_matches_spec(rate.dependency_scope, scope)
                && rate_interval_covers_spec(
                    rate.effective_from_ms,
                    rate.effective_through_ms,
                    interval.started_at_ms,
                    interval.observed_at_ms,
                )));
        assert(interval_covers == rate_interval_covers_spec(
            rate.effective_from_ms,
            rate.effective_through_ms,
            interval.started_at_ms,
            interval.observed_at_ms,
        ));
        assert(result == rate_matches_fields_spec(rate, scope, interval));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == rate_matches_evidence_spec(rate, evidence),)
)]
#[cfg_attr(flux, flux::sig(fn(rate: ScopedMonthlyRate, evidence: BackupEvidence) -> bool))]
#[must_use]
pub fn rate_matches_evidence(rate: ScopedMonthlyRate<'_>, evidence: BackupEvidence<'_>) -> bool {
    match (evidence.dependency_scope, evidence.observation_interval) {
        (Some(scope), Some(interval)) => rate_matches_fields_exec(rate, scope, interval),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == interval_covers_spec(interval, lookback_days),)
)]
#[cfg_attr(flux, flux::sig(fn(interval: ObservationInterval, lookback_days: i128) -> bool))]
#[must_use]
pub fn observation_interval_covers(interval: ObservationInterval, lookback_days: i128) -> bool {
    if lookback_days <= 0 || lookback_days > 106_751_991_167 {
        return false;
    }
    flux_core::observation_interval_covers_i128(
        i128::from(interval.started_at_ms),
        i128::from(interval.observed_at_ms),
        lookback_days,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == threshold_spec(monthly_cost, threshold),)
)]
#[cfg_attr(flux, flux::sig(fn(monthly_cost: i128, threshold: i128) -> Classification[if monthly_cost > 0 && monthly_cost >= threshold { 0 } else { 1 }, if monthly_cost > 0 && monthly_cost >= threshold { monthly_cost } else { 0 }]))]
#[must_use]
pub fn classify_threshold(monthly_cost: i128, threshold: i128) -> Classification {
    if meets_threshold(monthly_cost, threshold) {
        Classification::Priced {
            monthly_savings: monthly_cost,
        }
    } else {
        Classification::BelowThreshold
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
inventory_verus,
verus_spec(result => ensures
    result == classify_spec(check, evidence, threshold, lookback_days),
    check == CheckId::VaultLockExcludedCleanup
        && !required_text_missing_spec(evidence.recovery_point_id)
        && !required_text_missing_spec(evidence.dependency_scope)
        && evidence.kind == Some(BackupKind::RecoveryPoint)
        && evidence.observation_interval.is_some()
        && (match evidence.observation_interval {
            Some(interval) => interval_covers_spec(interval, lookback_days),
            None => false,
        })
        && evidence.observation_status == ObservationStatus::Complete
        && evidence.vault_lock_status == VaultLockStatus::Enabled
        && evidence.protection_status != ProtectionStatus::Unknown
        && evidence.retention_status != RetentionStatus::Unknown
        && !vault_state_unknown_spec(evidence)
        ==> result == Classification::Excluded,
    check == CheckId::OrphanedClusterSnapshot
        && !required_text_missing_spec(evidence.recovery_point_id)
        && !required_text_missing_spec(evidence.dependency_scope)
        && evidence.kind == Some(BackupKind::ClusterSnapshot)
        && evidence.observation_interval.is_some()
        && (match evidence.observation_interval {
            Some(interval) => interval_covers_spec(interval, lookback_days),
            None => false,
        })
        && evidence.observation_status == ObservationStatus::Complete
        && evidence.protection_status != ProtectionStatus::Unknown
        && evidence.retention_status != RetentionStatus::Unknown
        && (match evidence.retention_expires_at_ms {
            Some(expires) => match evidence.observation_interval {
                Some(interval) => expires <= interval.observed_at_ms,
                None => true,
            },
            None => true,
        })
        && evidence.cluster_inventory_status == ClusterInventoryStatus::Complete
        && evidence.cluster_ownership_status != ClusterOwnershipStatus::Active
        && (match evidence.snapshot_age_days {
            Some(age) => age >= 91,
            None => false,
        })
        && !required_text_missing_spec(evidence.cluster_inventory_ref)
        && !required_text_missing_spec(evidence.cluster_absence_ref)
        && !required_text_missing_spec(evidence.measured_monthly_charge_ref)
        && !required_text_missing_spec(evidence.binding_quote_ref)
        && evidence.measured_monthly_charge_minor == Some(13_422)
        && rate_matches_evidence_spec(evidence.rate.unwrap(), evidence)
        && evidence.cluster_absence_proof_status == AbsenceProofStatus::Trusted
        && evidence.cluster_ownership_status == ClusterOwnershipStatus::Absent
        && evidence.vault_lock_status == VaultLockStatus::Disabled
        && evidence.protection_status == ProtectionStatus::None
        && evidence.retention_status == RetentionStatus::None
        && evidence.stored_gib == Some(500)
        && evidence.storage_class.is_some()
        && evidence.rate.is_some()
        && evidence.rate.unwrap().scaled_usd_per_gigabyte_month == 2_500_000_000
        && evidence.rate.unwrap().unit == PriceUnit::GigabyteMonth
        && evidence.rate.unwrap().fractional_digits == 2
        && evidence.rate.unwrap().currency == "USD"
        && evidence.rate.unwrap().dependency_scope == "210987654321:us-east-1:AWSBackup"
        && evidence.rate.unwrap().effective_from_ms == 0
        && evidence.rate.unwrap().effective_through_ms == i64::MAX
        && evidence.rate.unwrap().source == "fixture:dated-price"
        ==> (if threshold <= 13_422 {
            result == (Classification::Priced { monthly_savings: 13_422 })
        } else {
            result == Classification::BelowThreshold
        }),
))]
#[must_use]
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
    let Some(kind) = evidence.kind else {
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    };
    let Some(interval) = evidence.observation_interval else {
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        assert(!required_text_missing_spec(evidence.recovery_point_id));
        assert(!required_text_missing_spec(evidence.dependency_scope));
        assert(evidence.kind == Some(kind));
        assert(evidence.observation_interval == Some(interval));
    }

    let missing_required_status = matches!(evidence.observation_status, ObservationStatus::Missing);
    if missing_required_status {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(required_text_missing_spec);
            assert(missing_required_status
                == (evidence.observation_status == ObservationStatus::Missing));
            assert(missing_required_status);
            assert(classify_spec(check, evidence, threshold, lookback_days)
                == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        }
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    }
    if !observation_interval_covers(interval, lookback_days) {
        return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    }
    let eligible_kind = check.eligible_kind();
    if !backup_kind_eq(kind, eligible_kind) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(eligible_kind_spec);
            assert(kind != eligible_kind);
            assert(eligible_kind == eligible_kind_spec(check));
            assert(kind != eligible_kind_spec(check));
            assert(interval_covers_spec(interval, lookback_days));
            assert(classify_spec(check, evidence, threshold, lookback_days) == Classification::NotMatched);
        }
        return Classification::NotMatched;
    }
    let observation_unavailable =
        !matches!(evidence.observation_status, ObservationStatus::Complete);
    if observation_unavailable {
        #[cfg(inventory_verus)]
        let covers = observation_interval_covers(interval, lookback_days);
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(required_text_missing_spec);
            reveal(interval_covers_spec);
            reveal(eligible_kind_spec);
            assert(!missing_required_status);
            assert(covers);
            assert(observation_unavailable
                == (evidence.observation_status != ObservationStatus::Complete));
            assert(observation_unavailable);
            assert(kind == eligible_kind);
            assert(eligible_kind == eligible_kind_spec(check));
            assert(kind == eligible_kind_spec(check));
            assert(classify_spec(check, evidence, threshold, lookback_days)
                == Classification::NotAssessed(EvidenceUnavailable::ObservationUnavailable));
        }
        return Classification::NotAssessed(EvidenceUnavailable::ObservationUnavailable);
    }

    match check {
        CheckId::VaultLockExcludedCleanup => 'arm: {
            if vault_state_unknown(evidence) {
                break 'arm Classification::NotAssessed(
                    EvidenceUnavailable::ProtectionStateUnknown,
                );
            }
            let retention_unexpired = match evidence.retention_expires_at_ms {
                Some(expires) => expires > interval.observed_at_ms,
                None => false,
            };
            match evidence.vault_lock_status {
                VaultLockStatus::Enabled => Classification::Excluded,
                VaultLockStatus::NotConfigured | VaultLockStatus::Disabled => {
                    if !matches!(evidence.protection_status, ProtectionStatus::None)
                        || !matches!(evidence.retention_status, RetentionStatus::None)
                        || retention_unexpired
                    {
                        Classification::Excluded
                    } else {
                        Classification::NotMatched
                    }
                }
                VaultLockStatus::Unknown => {
                    Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown)
                }
            }
        }
        CheckId::OrphanedClusterSnapshot => {
            if matches!(evidence.vault_lock_status, VaultLockStatus::Unknown)
                || matches!(evidence.protection_status, ProtectionStatus::Unknown)
                || matches!(evidence.retention_status, RetentionStatus::Unknown)
                || !matches!(
                    evidence.cluster_absence_proof_status,
                    AbsenceProofStatus::Trusted
                )
                || matches!(
                    evidence.cluster_ownership_status,
                    ClusterOwnershipStatus::Unknown
                )
            {
                return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
            }
            if !matches!(
                evidence.cluster_inventory_status,
                ClusterInventoryStatus::Complete
            ) {
                return Classification::NotAssessed(
                    EvidenceUnavailable::IncompleteClusterInventory,
                );
            }
            if matches!(
                evidence.cluster_ownership_status,
                ClusterOwnershipStatus::Active
            ) {
                return Classification::NotMatched;
            }
            let Some(snapshot_age_days) = evidence.snapshot_age_days else {
                return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
            };
            if snapshot_age_days < 91 {
                return Classification::NotMatched;
            }
            let retention_unexpired = match evidence.retention_expires_at_ms {
                Some(expires) => expires > interval.observed_at_ms,
                None => false,
            };
            match flux_core::orphan_snapshot_gate_code(
                matches!(
                    evidence.cluster_absence_proof_status,
                    AbsenceProofStatus::Trusted
                ),
                !matches!(
                    evidence.cluster_ownership_status,
                    ClusterOwnershipStatus::Unknown
                ),
                matches!(
                    evidence.cluster_ownership_status,
                    ClusterOwnershipStatus::Active
                ),
                !matches!(evidence.vault_lock_status, VaultLockStatus::Unknown),
                matches!(evidence.vault_lock_status, VaultLockStatus::Disabled),
                matches!(evidence.protection_status, ProtectionStatus::None),
                matches!(evidence.retention_status, RetentionStatus::None),
                retention_unexpired,
            ) {
                0 => return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence),
                1 => return Classification::NotMatched,
                2 => return Classification::Excluded,
                _ => {}
            }
            if required_text_missing(evidence.cluster_inventory_ref)
                || required_text_missing(evidence.cluster_absence_ref)
            {
                return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
            }
            let Some(measured_charge) = evidence.measured_monthly_charge_minor else {
                return Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge);
            };
            if measured_charge < 0 {
                return Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence);
            }
            if required_text_missing(evidence.measured_monthly_charge_ref) {
                return Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge);
            }
            if required_text_missing(evidence.binding_quote_ref) {
                return Classification::UnpricedWaste(UnpricedReason::MissingBindingQuote);
            }
            let (Some(stored_gib), Some(storage_class)) =
                (evidence.stored_gib, evidence.storage_class)
            else {
                return Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
            };
            let Some(rate) = evidence.rate else {
                return Classification::NotAssessed(EvidenceUnavailable::MissingPrice);
            };
            let scaled_price = rate.scaled_usd_per_gigabyte_month;
            if stored_gib < 0
                || !matches!(
                    storage_class,
                    BackupStorageClass::Warm | BackupStorageClass::Cold
                )
                || scaled_price < 0
                || !matches!(rate.unit, PriceUnit::GigabyteMonth)
                || !text_matches(rate.currency, "USD")
                || rate.fractional_digits != 2
            {
                return Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence);
            }
            if !rate_matches_evidence(rate, evidence) {
                return Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence);
            }
            if flux_core::monthly_cost_overflows(stored_gib, scaled_price) {
                return Classification::ArithmeticOverflow;
            }
            let Some(monthly_cost) = flux_core::monthly_cost(stored_gib, scaled_price) else {
                return Classification::ArithmeticOverflow;
            };
            if measured_charge != monthly_cost {
                return Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence);
            }
            classify_threshold(monthly_cost, threshold)
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == priced_spec(outcome),)
)]
#[must_use]
pub fn priced_classification(outcome: Classification) -> Option<i128> {
    match outcome {
        Classification::Priced { monthly_savings } => Some(monthly_savings),
        Classification::BelowThreshold
        | Classification::Excluded
        | Classification::NotAssessed(_)
        | Classification::NotMatched
        | Classification::ArithmeticOverflow
        | Classification::UnpricedWaste(_) => None,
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
    stable_id: "backup.vault_lock_cleanup_excluded",
    eligible_kind: BackupKind::RecoveryPoint,
    aws_source: "AWS Backup DescribeRecoveryPoint and ListRecoveryPointsByBackupVault",
    units: "lock mode and retention expiration UTC; hygiene outcome only",
    evidenced_signal: "complete scoped recovery-point observation with vault-lock mode and retention expiration evidence refs",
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
    units: "snapshot age in days; no economic claim without measured charge and binding quote",
    evidenced_signal: "snapshot age at least 91 days with complete cluster absence coverage for the account and region",
    threshold: "snapshot age >= 91 days",
    lookback_days: 30,
    exclusions: "enabled or unconfigured vault lock, enforced protection, or locked retention",
    remediation: "retain the snapshot unless trusted absence, absent ownership, and disabled lock are all proven",
    pricing_claim: PricingClaim::Never,
};

#[cfg(all(not(inventory_verus), not(flux)))]
pub const POLICY_TABLE: [&BackupPolicy; 2] = [&VAULT_LOCK_POLICY, &ORPHANED_CLUSTER_POLICY];

#[cfg(all(not(inventory_verus), not(flux)))]
#[must_use]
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
    pub vault_lock_mode: Option<String>,
    pub retention_expires_at_ms: Option<i64>,
    pub snapshot_age_days: Option<u32>,
    pub outcome: Classification,
    pub unpriced_reason: Option<&'static str>,
    pub policy: &'static BackupPolicy,
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub resource: Option<inventory_core::inventory::ResourceKey>,
    pub findings: [Finding; 2],
}

#[cfg(all(not(inventory_verus), not(flux)))]
fn unpriced_reason(check: CheckId, outcome: &Classification) -> Option<&'static str> {
    match outcome {
        Classification::Priced { .. } => None,
        Classification::UnpricedWaste(UnpricedReason::MissingMeasuredCharge) => {
            Some("orphan snapshot has no measured charge")
        }
        Classification::UnpricedWaste(UnpricedReason::MissingBindingQuote) => {
            Some("orphan snapshot has no binding quote")
        }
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
            "required identity, kind, interval, scope, observation state, cluster absence proof, ownership, protection, retention, or vault-lock evidence is unavailable",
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
        Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown) => {
            Some("vault lock mode and retention timestamp are unknown")
        }
        Classification::NotAssessed(EvidenceUnavailable::IncompleteClusterInventory) => {
            Some("cluster inventory coverage is incomplete")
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
    evidence: &BackupEvidence<'_>,
    threshold: i128,
    lookback_days: i128,
) -> Finding {
    let policy = policy(check);
    let outcome = classify(check, *evidence, threshold, lookback_days);
    let identity_is_unknown = matches!(
        outcome,
        Classification::NotAssessed(
            EvidenceUnavailable::MissingEvidence
                | EvidenceUnavailable::ObservationUnavailable
                | EvidenceUnavailable::ProtectionStateUnknown
                | EvidenceUnavailable::IncompleteClusterInventory
        )
    );
    Finding {
        check_id: policy.stable_id,
        vault_lock_mode: evidence.vault_lock_mode.map(str::to_owned),
        retention_expires_at_ms: evidence.retention_expires_at_ms,
        snapshot_age_days: evidence.snapshot_age_days,
        recovery_point_id: (!identity_is_unknown)
            .then(|| evidence.recovery_point_id.map(str::to_owned))
            .flatten(),
        dependency_scope: (!identity_is_unknown)
            .then(|| evidence.dependency_scope.map(str::to_owned))
            .flatten(),
        outcome,
        unpriced_reason: unpriced_reason(check, &outcome),
        policy,
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[must_use]
pub fn assess(evidence: BackupEvidence<'_>, threshold: i128, lookback_days: i128) -> Assessment {
    Assessment {
        resource: None,
        findings: [
            assess_one(
                CheckId::VaultLockExcludedCleanup,
                &evidence,
                threshold,
                lookback_days,
            ),
            assess_one(
                CheckId::OrphanedClusterSnapshot,
                &evidence,
                threshold,
                lookback_days,
            ),
        ],
    }
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[must_use]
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
    #[error("savings recommendation billing period is not Monthly")]
    UnsupportedBillingPeriod,
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
}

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
    evidence: &BackupEvidence<'_>,
    finding_view: &FindingView<'_>,
) -> bool {
    let (Some(recovery_point_id), Some(dependency_scope)) =
        (evidence.recovery_point_id, evidence.dependency_scope)
    else {
        return false;
    };
    let finding = finding_view.finding();
    let resource = finding_view.resource();
    resource.id.as_str().as_bytes() == recovery_point_id.as_bytes()
        && match check {
            CheckId::VaultLockExcludedCleanup => {
                finding_view.resource().kind.as_str() == "AWS::Backup::RecoveryPoint"
            }
            CheckId::OrphanedClusterSnapshot => {
                finding_view.resource().kind.as_str() == "AWS::RDS::DBClusterSnapshot"
            }
        }
        && finding.subject_key() == resource.id.as_str().as_bytes()
        && evidence.kind == Some(check.eligible_kind())
        && consumer::evidence_source_matches(check, evidence, resource, finding.evidence_source())
        && finding.rule_id() == check.as_str().as_bytes()
        && finding.evidence_source() == dependency_scope.as_bytes()
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[expect(
    clippy::too_many_arguments,
    reason = "the public recommendation API takes its inputs as separate values"
)]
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
    if matches!(
        outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
    ) {
        return Err(RecommendationError::MissingPricingEvidence);
    }
    let Some(amount) = priced_classification(outcome) else {
        return Ok(None);
    };
    priced_recommendation_for_amount(
        PricedRecommendationRequest {
            check,
            evidence,
            finding_view,
            currency,
            period,
            amount,
        },
        amount_out,
    )
}

#[cfg(all(not(inventory_verus), not(flux)))]
#[derive(Clone, Copy)]
pub(super) struct PricedRecommendationRequest<'a, 'b> {
    pub check: CheckId,
    pub evidence: BackupEvidence<'b>,
    pub finding_view: FindingView<'a>,
    pub currency: &'a str,
    pub period: BillingPeriod,
    pub amount: i128,
}

#[cfg(all(not(inventory_verus), not(flux)))]
pub(super) fn priced_recommendation_for_amount<'a>(
    request: PricedRecommendationRequest<'a, '_>,
    amount_out: &'a mut String,
) -> Result<Option<SavingsRecommendationInput<'a>>, RecommendationError> {
    let PricedRecommendationRequest {
        check,
        evidence,
        finding_view,
        currency,
        period,
        amount,
    } = request;
    amount_out.clear();
    if !evidence_link_matches(check, &evidence, &finding_view) {
        return Err(RecommendationError::EvidenceLinkMismatch);
    }
    CurrencyCode::new(currency)?;
    let Some(rate) = evidence.rate else {
        return Err(RecommendationError::MissingPricingEvidence);
    };
    if !rate_matches_evidence(rate, evidence) {
        return Ok(None);
    }
    if rate.currency != currency {
        return Err(RecommendationError::PricingCurrencyMismatch);
    }
    if currency != "USD" {
        return Err(RecommendationError::SavingsInput(
            SavingsInputError::InvalidCurrency,
        ));
    }
    if period != BillingPeriod::Monthly {
        return Err(RecommendationError::UnsupportedBillingPeriod);
    }
    let amount_text = minor_units_as_decimal(amount, rate.fractional_digits).ok_or(
        RecommendationError::SavingsInput(SavingsInputError::InvalidAmount),
    )?;
    SavingsAmount::new(&amount_text)?;
    amount_out.push_str(&amount_text);

    let recommendation =
        SavingsRecommendationInput::new(finding_view, Some(amount_out.as_str()), currency, period)?;
    Ok(Some(recommendation))
}

#[cfg(all(test, not(inventory_verus)))]
mod tests {
    use super::*;

    fn orphan_rate() -> ScopedMonthlyRate<'static> {
        ScopedMonthlyRate {
            scaled_usd_per_gigabyte_month: 2_500_000_000,
            unit: PriceUnit::GigabyteMonth,
            fractional_digits: 2,
            currency: "USD",
            dependency_scope: "210987654321:us-east-1:AWSBackup",
            effective_from_ms: 0,
            effective_through_ms: i64::MAX,
            source: "fixture:dated-price",
        }
    }

    fn vault_evidence() -> BackupEvidence<'static> {
        BackupEvidence {
            recovery_point_id: Some("recovery-point-1"),
            dependency_scope: Some("210987654321:us-east-1:AWSBackup"),
            snapshot_age_days: Some(91),
            measured_monthly_charge_minor: None,
            measured_monthly_charge_ref: None,
            binding_quote_ref: None,
            cluster_inventory_ref: None,
            cluster_absence_ref: None,
            cluster_inventory_status: ClusterInventoryStatus::Complete,
            vault_lock_mode: Some("compliance"),
            vault_lock_mode_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::Backup::RecoveryPoint/recovery-point-1/vault-lock-mode",
            ),
            retention_expires_at_ms: Some(1_767_225_600_000),
            retention_expires_at_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::Backup::RecoveryPoint/recovery-point-1/retention-expires-at",
            ),
            kind: Some(BackupKind::RecoveryPoint),
            observation_interval: Some(ObservationInterval {
                started_at_ms: 0,
                observed_at_ms: 30 * 86_400_000,
            }),
            observation_status: ObservationStatus::Complete,
            stored_gib: Some(10),
            storage_class: Some(BackupStorageClass::Warm),
            rate: Some(orphan_rate()),
            vault_lock_status: VaultLockStatus::Enabled,
            cluster_absence_proof_status: AbsenceProofStatus::Trusted,
            cluster_ownership_status: ClusterOwnershipStatus::Absent,
            protection_status: ProtectionStatus::None,
            retention_status: RetentionStatus::None,
        }
    }

    #[test]
    fn measured_charge_without_quote_remains_unpriced() {
        let evidence = BackupEvidence {
            measured_monthly_charge_minor: Some(500),
            measured_monthly_charge_ref: Some("cur://line-item/1"),
            binding_quote_ref: None,
            ..orphan_evidence()
        };
        assert_eq!(
            classify(CheckId::OrphanedClusterSnapshot, evidence, 100, 30),
            Classification::UnpricedWaste(UnpricedReason::MissingBindingQuote),
        );
    }

    #[test]
    fn exact_measured_charge_and_quote_enable_threshold_outcome() {
        let evidence = BackupEvidence {
            measured_monthly_charge_minor: Some(268),
            measured_monthly_charge_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::RDS::DBClusterSnapshot/cluster-snapshot-1/measured-monthly-charge",
            ),
            binding_quote_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::RDS::DBClusterSnapshot/cluster-snapshot-1/binding-quote",
            ),
            ..orphan_evidence()
        };
        assert_eq!(
            classify(CheckId::OrphanedClusterSnapshot, evidence, 100, 30),
            Classification::Priced {
                monthly_savings: 268
            },
        );
    }

    #[test]
    fn missing_or_unknown_vault_lock_evidence_never_excludes_cleanup() {
        let evidence = vault_evidence();
        for current_evidence in [
            BackupEvidence {
                vault_lock_mode: None,
                ..evidence
            },
            BackupEvidence {
                vault_lock_mode: Some("unknown"),
                ..evidence
            },
            BackupEvidence {
                vault_lock_mode_ref: None,
                ..evidence
            },
            BackupEvidence {
                retention_expires_at_ms: None,
                ..evidence
            },
            BackupEvidence {
                retention_expires_at_ms: Some(-1),
                ..evidence
            },
            BackupEvidence {
                retention_expires_at_ref: None,
                ..evidence
            },
            BackupEvidence {
                retention_expires_at_ref: None,
                ..evidence
            },
            BackupEvidence {
                protection_status: ProtectionStatus::Unknown,
                ..evidence
            },
            BackupEvidence {
                retention_status: RetentionStatus::Unknown,
                ..evidence
            },
        ] {
            assert_eq!(
                classify(CheckId::VaultLockExcludedCleanup, current_evidence, 100, 30),
                Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown),
            );
        }
    }

    fn orphan_evidence() -> BackupEvidence<'static> {
        BackupEvidence {
            recovery_point_id: Some("cluster-snapshot-1"),
            measured_monthly_charge_minor: Some(268),
            measured_monthly_charge_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::RDS::DBClusterSnapshot/cluster-snapshot-1/measured-monthly-charge",
            ),
            binding_quote_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::RDS::DBClusterSnapshot/cluster-snapshot-1/binding-quote",
            ),
            cluster_inventory_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::RDS::DBClusterSnapshot/cluster-snapshot-1/cluster-inventory",
            ),
            cluster_absence_ref: Some(
                "backup-source://210987654321/us-east-1/AWS::RDS::DBClusterSnapshot/cluster-snapshot-1/cluster-absence",
            ),
            retention_expires_at_ms: Some(0),
            kind: Some(BackupKind::ClusterSnapshot),
            vault_lock_status: VaultLockStatus::Disabled,
            ..vault_evidence()
        }
    }

    fn finding(check: CheckId, evidence: BackupEvidence<'static>) -> Finding {
        assess_one(check, &evidence, 100, 30)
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
        assert_eq!(ORPHANED_CLUSTER_POLICY.pricing_claim, PricingClaim::Never);
    }

    #[test]
    fn vault_lock_hygiene_is_excluded_and_never_priced() {
        let evidence = BackupEvidence {
            vault_lock_status: VaultLockStatus::Enabled,
            stored_gib: Some(1_000_000),
            rate: Some(ScopedMonthlyRate {
                scaled_usd_per_gigabyte_month: 100_000_000,

                unit: PriceUnit::GigabyteMonth,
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
                monthly_savings: 268
            }
        );
        assert_eq!(priced_component(orphan), Some(268));
        assert_eq!(orphan.unpriced_reason, None);
        assert_eq!(vault.outcome, Classification::NotMatched);
        assert_eq!(priced_component(vault), None);
    }

    #[test]
    fn vault_isolates_only_its_id_and_explicit_unpriced_reason() {
        let assessment = assess(vault_evidence(), 100, 30);
        let vault = assessment_finding(&assessment, CheckId::VaultLockExcludedCleanup);
        let orphan = assessment_finding(&assessment, CheckId::OrphanedClusterSnapshot);
        assert_eq!(vault.check_id, "backup.vault_lock_cleanup_excluded");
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
            classify(CheckId::OrphanedClusterSnapshot, orphan_evidence(), 268, 30),
            Classification::Priced {
                monthly_savings: 268
            }
        );
        assert_eq!(
            classify(
                CheckId::OrphanedClusterSnapshot,
                BackupEvidence {
                    snapshot_age_days: Some(90),
                    ..orphan_evidence()
                },
                269,
                30
            ),
            Classification::NotMatched
        );
    }

    #[test]
    fn missing_identity_after_valid_case_has_no_stale_savings() {
        let valid = finding(CheckId::OrphanedClusterSnapshot, orphan_evidence());
        assert_eq!(priced_component(&valid), Some(268));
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
        assert_eq!(priced_component(&valid), Some(268));
        assert_eq!(
            rejected.unpriced_reason,
            Some(
                "required identity, kind, interval, scope, observation state, cluster absence proof, ownership, protection, retention, or vault-lock evidence is unavailable",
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
                monthly_savings: 268
            }
        );
        assert_eq!(priced_component(&recovered_finding), Some(268));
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
            Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown)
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
    fn unexpired_orphan_retention_excludes_cleanup_until_expiry_is_reached() {
        let observed_at_ms = 45 * 86_400_000;
        let unexpired = BackupEvidence {
            observation_interval: Some(ObservationInterval {
                started_at_ms: 0,
                observed_at_ms,
            }),
            retention_expires_at_ms: Some(observed_at_ms + 1),
            ..orphan_evidence()
        };
        assert_eq!(
            classify(CheckId::OrphanedClusterSnapshot, unexpired, 268, 30),
            Classification::Excluded
        );

        let expired_at_observation = BackupEvidence {
            observation_interval: Some(ObservationInterval {
                started_at_ms: 0,
                observed_at_ms,
            }),
            retention_expires_at_ms: Some(observed_at_ms),
            ..orphan_evidence()
        };
        assert_eq!(
            classify(
                CheckId::OrphanedClusterSnapshot,
                expired_at_observation,
                268,
                30
            ),
            Classification::Priced {
                monthly_savings: 268
            }
        );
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
        for (stored, rate) in [(0, 2_500_000_000), (10, 0)] {
            let finding = finding(
                CheckId::OrphanedClusterSnapshot,
                BackupEvidence {
                    stored_gib: Some(stored),
                    measured_monthly_charge_minor: Some(0),
                    rate: Some(ScopedMonthlyRate {
                        scaled_usd_per_gigabyte_month: rate,
                        unit: PriceUnit::GigabyteMonth,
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
        for (stored, rate) in [
            (-1, 2_500_000_000),
            (10, -2_500_000_000),
            (-10, -2_500_000_000),
        ] {
            let finding = finding(
                CheckId::OrphanedClusterSnapshot,
                BackupEvidence {
                    stored_gib: Some(stored),
                    rate: Some(ScopedMonthlyRate {
                        scaled_usd_per_gigabyte_month: rate,
                        unit: PriceUnit::GigabyteMonth,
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
        let valid_rate = orphan_rate();
        for rate in [
            ScopedMonthlyRate {
                unit: PriceUnit::GigabyteMonth,
                fractional_digits: 11,
                ..valid_rate
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GigabyteMonth,
                fractional_digits: 0,
                ..valid_rate
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GigabyteMonth,
                dependency_scope: "another-scope",
                ..valid_rate
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GigabyteMonth,
                effective_through_ms: 30 * 86_400_000 - 1,
                ..valid_rate
            },
            ScopedMonthlyRate {
                unit: PriceUnit::GigabyteMonth,
                effective_from_ms: 1,
                ..valid_rate
            },
            ScopedMonthlyRate {
                source: "",
                ..valid_rate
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
        let valid_rate = orphan_rate();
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
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GigabyteMonth,
                2,
                "",
                "scope",
                (0, 1),
                "source"
            ),
            Err(PricingEvidenceError::MissingBinding)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GigabyteMonth,
                2,
                "USD",
                "scope",
                (2, 1),
                "source"
            ),
            Err(PricingEvidenceError::InvalidInterval)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GigabyteMonth,
                2,
                "USD",
                "scope",
                (-1, 1),
                "source"
            ),
            Err(PricingEvidenceError::InvalidInterval)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                -1,
                PriceUnit::GigabyteMonth,
                2,
                "USD",
                "scope",
                (0, 1),
                "source"
            ),
            Err(PricingEvidenceError::NegativeRate)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GigabyteMonth,
                11,
                "USD",
                "scope",
                (0, 1),
                "source"
            ),
            Err(PricingEvidenceError::InvalidPrecision)
        ));
        assert!(matches!(
            ScopedMonthlyRate::new(
                1,
                PriceUnit::GigabyteMonth,
                0,
                "USD",
                "scope",
                (0, 1),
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
                measured_monthly_charge_minor: Some(268),
                rate: Some(ScopedMonthlyRate {
                    scaled_usd_per_gigabyte_month: 200_000_000,
                    unit: PriceUnit::GigabyteMonth,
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
                retention_expires_at_ms: Some(0),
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
                    scaled_usd_per_gigabyte_month: 200_000_000,
                    unit: PriceUnit::GigabyteMonth,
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
        assert_eq!(priced_component(&accepted), Some(268));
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
        assert_eq!(priced_component(&accepted), Some(268));
        assert_eq!(
            accepted,
            finding(CheckId::OrphanedClusterSnapshot, orphan_evidence())
        );
    }
}
