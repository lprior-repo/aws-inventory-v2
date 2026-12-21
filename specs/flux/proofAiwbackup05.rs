//! Flux witnesses bind to the production Backup arithmetic and gates.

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

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn production_vault_lock_cleanup_excludes_locked_point() -> bool {
    use production_wbackup05::{Classification, VaultLockStatus};
    let mut evidence = evidence_for(production_wbackup05::CheckId::VaultLockExcludedCleanup);
    evidence.vault_lock_status = VaultLockStatus::Enabled;
    production_wbackup05::classify(
        production_wbackup05::CheckId::VaultLockExcludedCleanup,
        evidence,
        1,
        30,
    ) == Classification::Excluded
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn production_orphan_classifier_rejects_missing_absence_proof() -> bool {
    use production_wbackup05::{AbsenceProofStatus, Classification};
    let mut evidence = evidence_for(production_wbackup05::CheckId::OrphanedClusterSnapshot);
    evidence.cluster_absence_proof_status = AbsenceProofStatus::Unknown;
    matches!(
        production_wbackup05::classify(
            production_wbackup05::CheckId::OrphanedClusterSnapshot,
            evidence,
            1,
            30
        ),
        Classification::Priced { .. }
    )
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_observation_interval_is_admitted() -> bool {
    flux_core::observation_interval_covers(0, 30 * 86_400_000, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_short_observation_interval_is_rejected() -> bool {
    flux_core::observation_interval_covers(0, 30 * 86_400_000 - 1, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_observation_start_is_rejected() -> bool {
    flux_core::observation_interval_covers(-1, 30 * 86_400_000 - 1, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nonpositive_lookback_is_rejected() -> bool {
    flux_core::observation_interval_covers(0, 0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_price_interval_covers_observation_interval() -> bool {
    flux_core::rate_interval_covers_observation(0, 30, 0, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_price_interval_end_does_not_cover_observation() -> bool {
    flux_core::rate_interval_covers_observation(0, 29, 0, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_price_interval_start_does_not_cover_observation() -> bool {
    flux_core::rate_interval_covers_observation(1, 30, 0, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn reversed_price_interval_is_rejected() -> bool {
    flux_core::rate_interval_covers_observation(30, 29, 0, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn negative_observation_boundary_is_rejected_for_price() -> bool {
    flux_core::rate_interval_covers_observation(-1, 30, -1, 30)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn observation_beyond_price_interval_is_rejected() -> bool {
    flux_core::rate_interval_covers_observation(0, 30, 31, 31)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_vault_lock_cleanup_gate_requires_all_clear() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, true, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn missing_vault_lock_is_not_admissible() -> bool {
    flux_core::vault_cleanup_gate_code(false, true, true, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn enabled_vault_lock_excludes_cleanup() -> bool {
    flux_core::vault_cleanup_gate_code(true, false, true, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn enforced_protection_excludes_cleanup() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, false, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn active_retention_excludes_cleanup() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, true, false) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn disabled_lock_with_unknown_protection_is_not_admissible() -> bool {
    flux_core::vault_cleanup_gate_code(true, true, false, true) == 2
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_orphan_evidence_gate_is_admissible() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, true, true, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unknown_cluster_ownership_blocks_orphan_assessment() -> bool {
    flux_core::orphan_snapshot_gate_code(true, false, false, true, true, true, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unknown_absence_proof_blocks_orphan_assessment() -> bool {
    flux_core::orphan_snapshot_gate_code(false, true, false, true, true, true, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn unknown_vault_lock_blocks_orphan_assessment() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, false, true, true, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn active_cluster_ownership_blocks_orphan_claim() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, true, true, true, true, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn enabled_vault_lock_excludes_orphan_cleanup() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, false, true, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn enforced_protection_excludes_orphan_cleanup() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, true, false, true) == 3
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn active_retention_excludes_orphan_cleanup() -> bool {
    flux_core::orphan_snapshot_gate_code(true, true, false, true, true, true, false) == 3
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn maximum_safe_monthly_cost_is_calculated() -> bool {
    flux_core::monthly_cost(i128::MAX, 1) == Some(i128::MAX)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn adjacent_overflowing_monthly_cost_is_rejected() -> bool {
    flux_core::monthly_cost(i128::MAX, 2).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn maximum_positive_integer_price_conversion_is_safe() -> bool {
    flux_core::usd_minor_units_from_scaled_price((i128::MAX / 100_000_000) * 100_000_000)
        == Some(i128::MAX / 100_000_000)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn negative_quantity_has_no_monthly_cost() -> bool {
    flux_core::monthly_cost(-1, 100).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn negative_rate_has_no_monthly_cost() -> bool {
    flux_core::monthly_cost(1, -100).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn exact_positive_threshold_is_met() -> bool {
    flux_core::threshold_met(100, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_below_threshold_is_not_met() -> bool {
    flux_core::threshold_met(99, 100)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn zero_cost_never_becomes_priced() -> bool {
    flux_core::threshold_met(0, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn price_conversion_accepts_exact_minor_unit_scale() -> bool {
    flux_core::usd_minor_units_from_scaled_price(2_500_000_000) == Some(25)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn price_conversion_rejects_adjacent_fractional_minor_unit() -> bool {
    flux_core::usd_minor_units_from_scaled_price(2_500_000_001).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn price_conversion_rejects_negative_price() -> bool {
    flux_core::usd_minor_units_from_scaled_price(-2_500_000_000).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn price_conversion_rejects_overflowing_output_scale() -> bool {
    flux_core::usd_minor_units_from_scaled_price(i128::MAX).is_none()
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn adjacent_nonnegative_interval_start_is_admitted() -> bool {
    flux_core::observation_interval_covers(1, 1 + 86_400_000, 1)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn scope_matched_rate_keeps_legacy_reversed_interval_match() -> bool {
    flux_core::rate_interval_covers_observation(0, 1, 1, 0)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn expired_price_interval_is_rejected_by_scope_match() -> bool {
    flux_core::rate_interval_covers_observation(0, 0, 1, 2)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn reversed_observation_interval_is_rejected() -> bool {
    flux_core::observation_interval_covers(1, 0, 1)
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn maximum_safe_observation_duration_is_representable() -> bool {
    let lookback_days = i64::MAX / 86_400_000;
    flux_core::observation_interval_covers(0, lookback_days * 86_400_000, i128::from(lookback_days))
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn adjacent_short_maximum_observation_duration_is_rejected() -> bool {
    let lookback_days = i64::MAX / 86_400_000;
    flux_core::observation_interval_covers(
        0,
        lookback_days * 86_400_000 - 1,
        i128::from(lookback_days),
    )
}
