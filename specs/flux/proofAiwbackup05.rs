#![allow(dead_code, unused_imports, unused_variables)]

#[cfg(flux)]
extern crate flux_core as flux_std_specs;

#[path = "../../crates/assessment/src/waste/wbackup05/flux_core.rs"]
mod flux_core;

#[path = "../../crates/assessment/src/waste/wbackup05.rs"]
mod production_wbackup05;

fn complete_interval() -> production_wbackup05::ObservationInterval {
    production_wbackup05::ObservationInterval {
        started_at_ms: 0,
        observed_at_ms: 30 * 86_400_000,
    }
}

fn evidence_for(
    check: production_wbackup05::CheckId,
) -> production_wbackup05::BackupEvidence<'static> {
    use production_wbackup05::{
        AbsenceProofStatus, BackupEvidence, BackupKind, BackupStorageClass, ClusterOwnershipStatus,
        ObservationStatus, ProtectionStatus, RetentionStatus, VaultLockStatus,
    };
    BackupEvidence {
        recovery_point_id: Some("recovery-point"),
        dependency_scope: Some("account/region/vault"),
        snapshot_age_days: Some(91),
        measured_monthly_charge_minor: None,
        measured_monthly_charge_ref: None,
        binding_quote_ref: None,
        cluster_inventory_ref: Some("backup-source://scope/cluster-inventory"),
        cluster_absence_ref: Some("backup-source://scope/cluster-absence"),
        cluster_inventory_status: production_wbackup05::ClusterInventoryStatus::Complete,
        vault_lock_mode: Some("compliance"),
        vault_lock_mode_ref: Some("backup-source://scope/vault-lock-mode"),
        retention_expires_at_ms: Some(1_767_225_600_000),
        retention_expires_at_ref: Some("backup-source://scope/retention-expires-at"),
        kind: Some(match check {
            production_wbackup05::CheckId::VaultLockExcludedCleanup => BackupKind::RecoveryPoint,
            production_wbackup05::CheckId::OrphanedClusterSnapshot => BackupKind::ClusterSnapshot,
        }),
        observation_interval: Some(complete_interval()),
        observation_status: ObservationStatus::Complete,
        stored_gib: Some(1),
        storage_class: Some(BackupStorageClass::Warm),
        rate: None,
        vault_lock_status: VaultLockStatus::Disabled,
        cluster_absence_proof_status: AbsenceProofStatus::Trusted,
        cluster_ownership_status: ClusterOwnershipStatus::Absent,
        protection_status: ProtectionStatus::None,
        retention_status: RetentionStatus::None,
    }
}

#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
#[allow(dead_code)]
fn production_vault_lock_cleanup_excludes_locked_point() -> bool {
    let mut evidence = evidence_for(production_wbackup05::CheckId::VaultLockExcludedCleanup);
    evidence.vault_lock_status = production_wbackup05::VaultLockStatus::Enabled;
    matches!(
        production_wbackup05::classify(
            production_wbackup05::CheckId::VaultLockExcludedCleanup,
            evidence,
            100,
            30,
        ),
        production_wbackup05::Classification::Excluded
    )
}

#[allow(dead_code)]
#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
fn production_orphan_classifier_reports_waste_without_billing_evidence() -> bool {
    let mut evidence = evidence_for(production_wbackup05::CheckId::OrphanedClusterSnapshot);
    evidence.rate = Some(production_wbackup05::ScopedMonthlyRate {
        scaled_usd_per_gigabyte_month: 10_000_000_000,
        unit: production_wbackup05::PriceUnit::GigabyteMonth,
        fractional_digits: 2,
        currency: "USD",
        dependency_scope: "account/region/vault",
        effective_from_ms: 0,
        effective_through_ms: 30 * 86_400_000,
        source: "fixture:dated-price",
    });
    matches!(
        production_wbackup05::classify(
            production_wbackup05::CheckId::OrphanedClusterSnapshot,
            evidence,
            100,
            30,
        ),
        production_wbackup05::Classification::UnpricedWaste(
            production_wbackup05::UnpricedReason::MissingMeasuredCharge,
        )
    )
}

#[allow(dead_code)]
#[cfg_attr(flux, flux::sig(fn() -> bool{v: v == true}))]
fn production_orphan_classifier_rejects_missing_absence_proof() -> bool {
    let mut evidence = evidence_for(production_wbackup05::CheckId::OrphanedClusterSnapshot);
    evidence.cluster_absence_proof_status = production_wbackup05::AbsenceProofStatus::Unknown;
    matches!(
        production_wbackup05::classify(
            production_wbackup05::CheckId::OrphanedClusterSnapshot,
            evidence,
            100,
            30,
        ),
        production_wbackup05::Classification::NotAssessed(
            production_wbackup05::EvidenceUnavailable::MissingEvidence,
        )
    )
}

#[allow(dead_code)]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_observation_interval_is_admitted() -> bool {
    flux_core::observation_interval_covers(0i64, 30i64 * 86_400_000i64, 30i64)
}

#[allow(dead_code)]
#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_short_observation_interval_is_rejected() -> bool {
    flux_core::observation_interval_covers(0i64, 30i64 * 86_400_000i64 - 1i64, 30i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn negative_observation_start_is_rejected() -> bool {
    flux_core::observation_interval_covers(-1i64, 30i64 * 86_400_000i64 - 1i64, 30i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn nonpositive_lookback_is_rejected() -> bool {
    flux_core::observation_interval_covers(0i64, 0i64, 0i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn exact_price_interval_covers_observation_interval() -> bool {
    flux_core::rate_interval_covers_observation(0i64, 30i64, 0i64, 30i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn adjacent_price_interval_end_does_not_cover_observation() -> bool {
    flux_core::rate_interval_covers_observation(0i64, 29i64, 0i64, 30i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn adjacent_price_interval_start_does_not_cover_observation() -> bool {
    flux_core::rate_interval_covers_observation(1i64, 30i64, 0i64, 30i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn reversed_price_interval_is_rejected() -> bool {
    flux_core::rate_interval_covers_observation(30i64, 29i64, 0i64, 30i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn negative_observation_boundary_is_rejected_for_price() -> bool {
    flux_core::rate_interval_covers_observation(-1i64, 30i64, -1i64, 30i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
#[allow(dead_code)]
fn observation_beyond_price_interval_is_rejected() -> bool {
    flux_core::rate_interval_covers_observation(0i64, 30i64, 31i64, 31i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn exact_vault_lock_cleanup_gate_requires_all_clear() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, true, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn missing_vault_lock_is_not_admissible() -> bool {
    flux_core::vault_cleanup_gate_code(false, true, true, true) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn enabled_vault_lock_excludes_cleanup() -> bool {
    flux_core::vault_cleanup_gate_code(true, false, true, true) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
#[allow(dead_code)]
fn enforced_protection_excludes_cleanup() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, false, true) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn active_retention_excludes_cleanup() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, true, false) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn disabled_lock_with_unknown_protection_is_not_admissible() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, false, true) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_orphan_evidence_gate_is_admissible() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, true, true, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unknown_cluster_ownership_blocks_orphan_assessment() -> bool {
    flux_core::orphan_snapshot_gate_code(true, false, false, true, true, true, true) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unknown_absence_proof_blocks_orphan_assessment() -> bool {
    flux_core::orphan_snapshot_gate_code(false, true, false, true, true, true, true) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn unknown_vault_lock_blocks_orphan_assessment() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, false, true, true, true) == 0
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn active_cluster_ownership_blocks_orphan_claim() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, true, true, true, true, true) == 1
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn enabled_vault_lock_excludes_orphan_cleanup() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, false, true, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn enforced_protection_excludes_orphan_cleanup() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, true, false, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn active_retention_excludes_orphan_cleanup() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, true, true, false) == 2
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_gib_cost_uses_decimal_gigabytes() -> bool {
    matches!(flux_core::monthly_cost(1, 100_000_000), Some(1))
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn one_gib_at_dollar_rate_uses_decimal_gigabytes() -> bool {
    matches!(flux_core::monthly_cost(1, 10_000_000_000), Some(107))
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn five_hundred_gib_cost_uses_decimal_gigabytes() -> bool {
    matches!(flux_core::monthly_cost(500, 2_500_000_000), Some(13_422))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn subcent_single_charge_rate_is_rejected_as_inexact() -> bool {
    flux_core::single_charge_product_is_exact(50_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn scaled_usd_cost_rounds_only_after_gib_to_gb_conversion() -> bool {
    matches!(flux_core::monthly_cost(500, 2_500_000_000), Some(13_422))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_positive_threshold_is_met() -> bool {
    flux_core::threshold_met(100i128, 100i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_below_threshold_is_not_met() -> bool {
    flux_core::threshold_met(99i128, 100i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_cost_never_becomes_priced() -> bool {
    flux_core::threshold_met(0i128, 0i128)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn adjacent_overflowing_monthly_cost_is_rejected() -> bool {
    flux_core::monthly_cost(i128::MAX, 200_000_000).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn large_unit_price_overflow_is_rejected() -> bool {
    flux_core::monthly_cost(i128::MAX, 100_000_000).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn adjacent_nonnegative_interval_start_is_admitted() -> bool {
    flux_core::observation_interval_covers(1i64, 1i64 + 86_400_000i64, 1i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn scope_matched_reversed_observation_window_is_rejected() -> bool {
    flux_core::rate_interval_covers_observation(0i64, 1i64, 1i64, 0i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn expired_price_interval_is_rejected_by_scope_match() -> bool {
    flux_core::rate_interval_covers_observation(0i64, 0i64, 1i64, 2i64)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn reversed_observation_interval_is_rejected() -> bool {
    flux_core::observation_interval_covers(1i64, 0i64, 1i64)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn maximum_safe_observation_duration_is_representable() -> bool {
    let lookback_days = i64::MAX / 86_400_000;
    flux_core::observation_interval_covers_i128(
        0i128,
        (lookback_days * 86_400_000) as i128,
        lookback_days as i128,
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_short_maximum_observation_duration_is_rejected() -> bool {
    let lookback_days = i64::MAX / 86_400_000;
    flux_core::observation_interval_covers_i128(
        0i128,
        (lookback_days * 86_400_000 - 1) as i128,
        lookback_days as i128,
    )
}
