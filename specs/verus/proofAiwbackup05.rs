#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wbackup05.rs"]
mod wbackup05;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

use wbackup05::*;

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.recovery_point_id == Some("recovery-point-1"),
    result.dependency_scope == Some("210987654321:us-east-1:AWSBackup"),
    result.kind == Some(kind),
    result.snapshot_age_days == Some(91),
    result.measured_monthly_charge_minor == Some(13_422),
    result.measured_monthly_charge_ref == Some("backup-source://scope/measured-charge"),
    result.binding_quote_ref == Some("backup-source://scope/binding-quote"),
    result.cluster_inventory_ref == Some("backup-source://scope/cluster-inventory"),
    result.cluster_absence_ref == Some("backup-source://scope/cluster-absence"),
    result.cluster_inventory_status == ClusterInventoryStatus::Complete,
    result.vault_lock_mode == Some("compliance"),
    result.vault_lock_mode_ref == Some("backup-source://scope/vault-lock-mode"),
    result.retention_expires_at_ms == Some(1_767_225_600_000),
    result.retention_expires_at_ref == Some("backup-source://scope/retention-expires-at"),
    result.observation_interval == Some(ObservationInterval {
        started_at_ms: 0,
        observed_at_ms: (45i64 * 86_400_000i64) as i64,
    }),
    result.observation_status == ObservationStatus::Complete,
    result.stored_gib == Some(500),
    result.storage_class == Some(BackupStorageClass::Warm),
    result.rate == Some(ScopedMonthlyRate {
        scaled_usd_per_gigabyte_month: 2_500_000_000,

        unit: PriceUnit::GigabyteMonth,
        fractional_digits: 2,
        currency: "USD",
        dependency_scope: "210987654321:us-east-1:AWSBackup",
        effective_from_ms: 0,
        effective_through_ms: i64::MAX,
        source: "fixture:dated-price",
    }),
    result.vault_lock_status == VaultLockStatus::Disabled,
    result.cluster_absence_proof_status == AbsenceProofStatus::Trusted,
    result.cluster_ownership_status == ClusterOwnershipStatus::Absent,
    result.protection_status == ProtectionStatus::None,
    result.retention_status == RetentionStatus::None,
))]
fn evidence(kind: BackupKind) -> BackupEvidence<'static> {
    BackupEvidence {
        recovery_point_id: Some("recovery-point-1"),
        dependency_scope: Some("210987654321:us-east-1:AWSBackup"),
        snapshot_age_days: Some(91),
        measured_monthly_charge_minor: Some(13_422),
        measured_monthly_charge_ref: Some("backup-source://scope/measured-charge"),
        binding_quote_ref: Some("backup-source://scope/binding-quote"),
        cluster_inventory_ref: Some("backup-source://scope/cluster-inventory"),
        cluster_absence_ref: Some("backup-source://scope/cluster-absence"),
        cluster_inventory_status: ClusterInventoryStatus::Complete,
        vault_lock_mode: Some("compliance"),
        vault_lock_mode_ref: Some("backup-source://scope/vault-lock-mode"),
        retention_expires_at_ms: Some(1_767_225_600_000),
        retention_expires_at_ref: Some("backup-source://scope/retention-expires-at"),
        kind: Some(kind),
        observation_interval: Some(
            ObservationInterval { started_at_ms: 0, observed_at_ms: 45i64 * 86_400_000i64 },
        ),
        observation_status: ObservationStatus::Complete,
        stored_gib: Some(500),
        storage_class: Some(BackupStorageClass::Warm),
        rate: Some(
            ScopedMonthlyRate {
                scaled_usd_per_gigabyte_month: 2_500_000_000,
                unit: PriceUnit::GigabyteMonth,
                fractional_digits: 2,
                currency: "USD",
                dependency_scope: "210987654321:us-east-1:AWSBackup",
                effective_from_ms: 0,
                effective_through_ms: i64::MAX,
                source: "fixture:dated-price",
            },
        ),
        vault_lock_status: VaultLockStatus::Disabled,
        cluster_absence_proof_status: AbsenceProofStatus::Trusted,
        cluster_ownership_status: ClusterOwnershipStatus::Absent,
        protection_status: ProtectionStatus::None,
        retention_status: RetentionStatus::None,
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.recovery_point_id == Some("recovery-point-1"),
    result.dependency_scope == Some("210987654321:us-east-1:AWSBackup"),
    result.kind == Some(BackupKind::RecoveryPoint),
    result.observation_interval == Some(ObservationInterval {
        started_at_ms: 0,
        observed_at_ms: (45i64 * 86_400_000i64) as i64,
    }),
    result.observation_status == ObservationStatus::Complete,
    result.stored_gib == Some(500),
    result.storage_class == Some(BackupStorageClass::Warm),
    result.rate.is_some(),
    result.vault_lock_mode == Some("compliance"),
    result.vault_lock_mode_ref == Some("backup-source://scope/vault-lock-mode"),
    result.retention_expires_at_ms == Some(1_767_225_600_000),
    result.retention_expires_at_ref == Some("backup-source://scope/retention-expires-at"),
    result.vault_lock_status == VaultLockStatus::Disabled,
    result.cluster_absence_proof_status == AbsenceProofStatus::Trusted,
    result.cluster_ownership_status == ClusterOwnershipStatus::Absent,
    result.protection_status == ProtectionStatus::None,
    result.retention_status == RetentionStatus::None,
))]
fn vault_evidence() -> BackupEvidence<'static> {
    evidence(BackupKind::RecoveryPoint)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.recovery_point_id == Some("recovery-point-1"),
    result.dependency_scope == Some("210987654321:us-east-1:AWSBackup"),
    result.kind == Some(BackupKind::ClusterSnapshot),
    result.snapshot_age_days == Some(91),
    result.measured_monthly_charge_minor == Some(13_422),
    result.measured_monthly_charge_ref == Some("backup-source://scope/measured-charge"),
    result.binding_quote_ref == Some("backup-source://scope/binding-quote"),
    result.cluster_inventory_ref == Some("backup-source://scope/cluster-inventory"),
    result.cluster_absence_ref == Some("backup-source://scope/cluster-absence"),
    result.cluster_inventory_status == ClusterInventoryStatus::Complete,
    result.vault_lock_mode == Some("compliance"),
    result.vault_lock_mode_ref == Some("backup-source://scope/vault-lock-mode"),
    result.retention_expires_at_ms == Some(0),
    result.retention_expires_at_ref == Some("backup-source://scope/retention-expires-at"),
    result.observation_interval == Some(ObservationInterval {
        started_at_ms: 0,
        observed_at_ms: (45i64 * 86_400_000i64) as i64,
    }),
    result.observation_status == ObservationStatus::Complete,
    result.stored_gib == Some(500),
    result.storage_class == Some(BackupStorageClass::Warm),
    result.rate == Some(ScopedMonthlyRate {
        scaled_usd_per_gigabyte_month: 2_500_000_000,

        unit: PriceUnit::GigabyteMonth,
        fractional_digits: 2,
        currency: "USD",
        dependency_scope: "210987654321:us-east-1:AWSBackup",
        effective_from_ms: 0,
        effective_through_ms: i64::MAX,
        source: "fixture:dated-price",
    }),
    result.vault_lock_status == VaultLockStatus::Disabled,
    result.cluster_absence_proof_status == AbsenceProofStatus::Trusted,
    result.cluster_ownership_status == ClusterOwnershipStatus::Absent,
    result.protection_status == ProtectionStatus::None,
    result.retention_status == RetentionStatus::None,
))]
fn orphan_evidence() -> BackupEvidence<'static> {
    let mut ev = evidence(BackupKind::ClusterSnapshot);
    ev.retention_expires_at_ms = Some(0);
    ev
}

fn witness_vault_lock_excluded() {
    let mut ev = vault_evidence();
    ev.vault_lock_status = VaultLockStatus::Enabled;
    let recovery_point_id = ev.recovery_point_id.unwrap();
    assert(recovery_point_id == "recovery-point-1");
    let dependency_scope = ev.dependency_scope.unwrap();
    assert(dependency_scope == "210987654321:us-east-1:AWSBackup");
    let own_result = classify(CheckId::VaultLockExcludedCleanup, ev, 100i128, 30i128);
    assert(own_result == Classification::Excluded);
    let other_result = classify(CheckId::OrphanedClusterSnapshot, ev, 100i128, 30i128);
    assert(other_result == Classification::NotMatched);
    let own_savings_result = priced_classification(own_result);
    let other_savings_result = priced_classification(other_result);
    assert(own_savings_result == Option::<i128>::None);
    let excluded = matches!(own_result, Classification::Excluded);
    assert(excluded);
    assert(!matches!(own_result, Classification::Priced { .. }));

    assert(other_result == Classification::NotMatched);
    assert(other_savings_result == Option::<i128>::None);
}

fn witness_orphan_unpriced_waste() {
    let ev = orphan_evidence();
    let rate = ev.rate.unwrap();
    assert(rate.scaled_usd_per_gigabyte_month == 2_500_000_000i128);

    assert(rate.unit == PriceUnit::GigabyteMonth);
    let scope = ev.dependency_scope.unwrap();
    assert(scope == "210987654321:us-east-1:AWSBackup");
    let recovery_point_id = ev.recovery_point_id.unwrap();
    assert(recovery_point_id == "recovery-point-1");
    let own_result = classify(CheckId::OrphanedClusterSnapshot, ev, 100i128, 30i128);
    assert(own_result == Classification::Priced { monthly_savings: 13_422i128 });
    let other_result = classify(CheckId::VaultLockExcludedCleanup, ev, 100i128, 30i128);
    assert(other_result == Classification::NotMatched);
    let own_savings_result = priced_classification(own_result);
    let other_savings_result = priced_classification(other_result);
    assert(own_savings_result == Some(13_422i128));

    assert(!matches!(own_result, Classification::Excluded));

    assert(other_savings_result == Option::<i128>::None);
    assert(own_result == Classification::Priced { monthly_savings: 13_422i128 });

    assert(other_result == Classification::NotMatched);
}

fn witness_missing_required_fields_after_valid() {
    let valid_evidence = orphan_evidence();
    let valid_result = classify(CheckId::OrphanedClusterSnapshot, valid_evidence, 100i128, 30i128);
    assert(valid_result == Classification::Priced { monthly_savings: 13_422i128 });

    let mut missing_id = orphan_evidence();
    missing_id.recovery_point_id = None;
    let id_result = classify(CheckId::OrphanedClusterSnapshot, missing_id, 100i128, 30i128);
    assert(id_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    let id_savings_result = priced_classification(id_result);
    assert(id_savings_result == Option::<i128>::None);
    assert(!matches!(id_result, Classification::Priced { .. }));

    let mut missing_interval = orphan_evidence();
    missing_interval.observation_interval = None;
    let interval_result = classify(
        CheckId::OrphanedClusterSnapshot,
        missing_interval,
        100i128,
        30i128,
    );
    let interval_savings_result = priced_classification(interval_result);
    assert(interval_savings_result == Option::<i128>::None);
    assert(interval_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(interval_result, Classification::Priced { .. }));

    let mut missing_scope = orphan_evidence();
    missing_scope.dependency_scope = None;
    let scope_result = classify(CheckId::OrphanedClusterSnapshot, missing_scope, 100i128, 30i128);
    let scope_savings_result = priced_classification(scope_result);
    assert(scope_savings_result == Option::<i128>::None);
    assert(scope_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(scope_result, Classification::Priced { .. }));

    let mut missing_kind = orphan_evidence();
    missing_kind.kind = None;
    let kind_result = classify(CheckId::OrphanedClusterSnapshot, missing_kind, 100i128, 30i128);
    let kind_savings_result = priced_classification(kind_result);
    assert(kind_savings_result == Option::<i128>::None);
    assert(kind_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(kind_result, Classification::Priced { .. }));

    let mut missing_quantity = orphan_evidence();
    missing_quantity.stored_gib = None;
    let quantity_result = classify(
        CheckId::OrphanedClusterSnapshot,
        missing_quantity,
        100i128,
        30i128,
    );
    let quantity_savings_result = priced_classification(quantity_result);
    assert(quantity_savings_result == Option::<i128>::None);
    assert(quantity_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(quantity_result, Classification::Priced { .. }));

    let mut missing_rate = orphan_evidence();
    missing_rate.rate = None;
    let rate_result = classify(CheckId::OrphanedClusterSnapshot, missing_rate, 100i128, 30i128);
    let rate_savings_result = priced_classification(rate_result);
    assert(rate_savings_result == Option::<i128>::None);
    assert(rate_result == Classification::NotAssessed(EvidenceUnavailable::MissingPrice));
    assert(!matches!(rate_result, Classification::Priced { .. }));

    let mut missing_observation = orphan_evidence();
    missing_observation.observation_status = ObservationStatus::Missing;
    let observation_result = classify(
        CheckId::OrphanedClusterSnapshot,
        missing_observation,
        100i128,
        30i128,
    );
    let observation_savings_result = priced_classification(observation_result);
    assert(observation_savings_result == Option::<i128>::None);
    assert(observation_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(observation_result, Classification::Priced { .. }));

    let mut unknown_protection = orphan_evidence();
    unknown_protection.protection_status = ProtectionStatus::Unknown;
    let protection_result = classify(
        CheckId::OrphanedClusterSnapshot,
        unknown_protection,
        100i128,
        30i128,
    );
    let protection_savings_result = priced_classification(protection_result);
    assert(protection_savings_result == Option::<i128>::None);
    assert(protection_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(protection_result, Classification::Priced { .. }));

    let mut unknown_retention = orphan_evidence();
    unknown_retention.retention_status = RetentionStatus::Unknown;
    let retention_result = classify(
        CheckId::OrphanedClusterSnapshot,
        unknown_retention,
        100i128,
        30i128,
    );
    let retention_savings_result = priced_classification(retention_result);
    assert(retention_savings_result == Option::<i128>::None);
    assert(retention_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(retention_result, Classification::Priced { .. }));

    assert(valid_result == Classification::Priced { monthly_savings: 13_422i128 });

}

fn witness_missing_price_then_recovery() {
    let mut ev = orphan_evidence();
    ev.rate = None;
    let missing_result = classify(CheckId::OrphanedClusterSnapshot, ev, 100i128, 30i128);
    let missing_savings_result = priced_classification(missing_result);
    assert(missing_savings_result == Option::<i128>::None);
    assert(missing_result == Classification::NotAssessed(EvidenceUnavailable::MissingPrice));

    assert(matches!(missing_result, Classification::NotAssessed(_)));

    let recovered_evidence = orphan_evidence();
    ev.rate = recovered_evidence.rate;
    let recovered_result = classify(CheckId::OrphanedClusterSnapshot, ev, 100i128, 30i128);
    assert(recovered_result == Classification::Priced { monthly_savings: 13_422i128 });

    assert(matches!(
        recovered_result,
        Classification::Priced { monthly_savings: 13_422i128 }
    ));
}

fn witness_active_counterexamples() {
    let mut locked_vault = vault_evidence();
    locked_vault.vault_lock_status = VaultLockStatus::Enabled;
    let valid_vault_result = classify(
        CheckId::VaultLockExcludedCleanup,
        locked_vault,
        100i128,
        30i128,
    );
    assert(valid_vault_result == Classification::Excluded);

    assert(matches!(valid_vault_result, Classification::Excluded));

    let mut unknown_lock = vault_evidence();
    unknown_lock.vault_lock_status = VaultLockStatus::Unknown;
    let lock_result = classify(CheckId::VaultLockExcludedCleanup, unknown_lock, 100i128, 30i128);
    assert(lock_result == Classification::NotAssessed(EvidenceUnavailable::ProtectionStateUnknown));
    assert(!matches!(lock_result, Classification::Priced { .. }));

    let mut wrong_kind = orphan_evidence();
    wrong_kind.kind = Some(BackupKind::RecoveryPoint);
    let unmatched_result = classify(CheckId::OrphanedClusterSnapshot, wrong_kind, 100i128, 30i128);
    assert(unmatched_result == Classification::NotMatched);
    let unmatched_savings_result = priced_classification(unmatched_result);
    assert(unmatched_savings_result == Option::<i128>::None);

    let mut protected = orphan_evidence();
    protected.protection_status = ProtectionStatus::Enforced;
    let protected_result = classify(CheckId::OrphanedClusterSnapshot, protected, 100i128, 30i128);
    let protected_savings_result = priced_classification(protected_result);
    assert(protected_savings_result == Option::<i128>::None);
    assert(protected_result == Classification::Excluded);

    let mut retained = orphan_evidence();
    retained.retention_status = RetentionStatus::Locked;
    let retained_result = classify(CheckId::OrphanedClusterSnapshot, retained, 100i128, 30i128);
    let retained_savings_result = priced_classification(retained_result);
    assert(retained_savings_result == Option::<i128>::None);
    assert(retained_result == Classification::Excluded);
}

fn witness_orphan_cluster_absence_ownership_and_lock_controls() {
    let valid_evidence = orphan_evidence();
    let valid_result = classify(CheckId::OrphanedClusterSnapshot, valid_evidence, 100i128, 30i128);
    assert(valid_result == Classification::Priced { monthly_savings: 13_422i128 });

    let mut unknown_absence = orphan_evidence();
    unknown_absence.cluster_absence_proof_status = AbsenceProofStatus::Unknown;
    let absence_result = classify(
        CheckId::OrphanedClusterSnapshot,
        unknown_absence,
        100i128,
        30i128,
    );
    let absence_savings_result = priced_classification(absence_result);
    assert(absence_savings_result == Option::<i128>::None);
    assert(absence_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(matches!(absence_result, Classification::NotAssessed(_)));

    let mut unknown_ownership = orphan_evidence();
    unknown_ownership.cluster_ownership_status = ClusterOwnershipStatus::Unknown;
    let ownership_result = classify(
        CheckId::OrphanedClusterSnapshot,
        unknown_ownership,
        100i128,
        30i128,
    );
    let ownership_savings_result = priced_classification(ownership_result);
    assert(ownership_savings_result == Option::<i128>::None);
    assert(ownership_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(ownership_result, Classification::Priced { .. }));

    let mut unknown_lock = orphan_evidence();
    unknown_lock.vault_lock_status = VaultLockStatus::Unknown;
    let lock_result = classify(CheckId::OrphanedClusterSnapshot, unknown_lock, 100i128, 30i128);
    let lock_savings_result = priced_classification(lock_result);
    assert(lock_savings_result == Option::<i128>::None);
    assert(lock_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
    assert(!matches!(lock_result, Classification::Priced { .. }));

    let mut active_cluster = orphan_evidence();
    active_cluster.cluster_ownership_status = ClusterOwnershipStatus::Active;
    let active_result = classify(CheckId::OrphanedClusterSnapshot, active_cluster, 100i128, 30i128);
    let active_savings_result = priced_classification(active_result);
    assert(active_savings_result == Option::<i128>::None);
    assert(active_result == Classification::NotMatched);
    assert(!matches!(active_result, Classification::Priced { .. }));

    active_cluster.vault_lock_status = VaultLockStatus::Unknown;
    let active_unknown_lock = classify(
        CheckId::OrphanedClusterSnapshot,
        active_cluster,
        100i128,
        30i128,
    );
    let active_unknown_lock_savings = priced_classification(active_unknown_lock);
    assert(active_unknown_lock_savings == Option::<i128>::None);
    assert(active_unknown_lock == Classification::NotAssessed(
        EvidenceUnavailable::MissingEvidence,
    ));
    assert(!matches!(
        active_unknown_lock,
        Classification::Priced { .. }
    ));

    active_cluster.vault_lock_status = VaultLockStatus::Enabled;
    let active_enabled_lock = classify(
        CheckId::OrphanedClusterSnapshot,
        active_cluster,
        100i128,
        30i128,
    );
    let active_enabled_lock_savings = priced_classification(active_enabled_lock);
    assert(active_enabled_lock_savings == Option::<i128>::None);
    assert(active_enabled_lock == Classification::NotMatched);
    assert(!matches!(
        active_enabled_lock,
        Classification::Priced { .. }
    ));

    active_cluster.vault_lock_status = VaultLockStatus::Disabled;
    active_cluster.protection_status = ProtectionStatus::Enforced;
    let active_protected = classify(
        CheckId::OrphanedClusterSnapshot,
        active_cluster,
        100i128,
        30i128,
    );
    let active_protected_savings = priced_classification(active_protected);
    assert(active_protected_savings == Option::<i128>::None);
    assert(active_protected == Classification::NotMatched);
    assert(!matches!(active_protected, Classification::Priced { .. }));

    active_cluster.protection_status = ProtectionStatus::None;
    active_cluster.retention_status = RetentionStatus::Locked;
    let active_retained = classify(
        CheckId::OrphanedClusterSnapshot,
        active_cluster,
        100i128,
        30i128,
    );
    let active_retained_savings = priced_classification(active_retained);
    assert(active_retained_savings == Option::<i128>::None);
    assert(active_retained == Classification::NotMatched);
    assert(!matches!(active_retained, Classification::Priced { .. }));

    let mut enabled_lock = orphan_evidence();
    enabled_lock.vault_lock_status = VaultLockStatus::Enabled;
    let enabled_result = classify(CheckId::OrphanedClusterSnapshot, enabled_lock, 100i128, 30i128);
    let enabled_savings_result = priced_classification(enabled_result);
    assert(enabled_savings_result == Option::<i128>::None);
    assert(enabled_result == Classification::Excluded);
    assert(!matches!(enabled_result, Classification::Priced { .. }));
    assert(valid_result == Classification::Priced { monthly_savings: 13_422i128 });

}

#[allow(dead_code)]
fn witness_threshold_either_side_symbolic(monthly_cost: i128, threshold: i128) {
    let result = classify_threshold(monthly_cost, threshold);
    if monthly_cost > 0 && monthly_cost >= threshold {
        assert(result == Classification::Priced { monthly_savings: monthly_cost });
    } else {
        assert(result == Classification::BelowThreshold);
    }
}

#[allow(dead_code)]
fn witness_threshold_boundary() {
    let at_threshold = classify_threshold(100i128, 100i128);
    let below_threshold = classify_threshold(99i128, 100i128);
    let above_threshold = classify_threshold(101i128, 100i128);
    let zero = classify_threshold(0i128, 0i128);
    assert(at_threshold == Classification::Priced { monthly_savings: 100i128 });
    assert(below_threshold == Classification::BelowThreshold);
    assert(above_threshold == Classification::Priced { monthly_savings: 101i128 });
    assert(zero == Classification::BelowThreshold);
    let negative_cost: i128 = -5i128;
    let negative_threshold: i128 = -10i128;
    let negative_below = classify_threshold(negative_cost, negative_threshold);
    assert(negative_below == Classification::BelowThreshold);
}

fn witness_orphan_below_threshold_routes_through_classifier() {
    let ev = orphan_evidence();
    let via_check = classify(CheckId::OrphanedClusterSnapshot, ev, 20_000i128, 30i128);
    assert(via_check == Classification::BelowThreshold);
    assert(!matches!(via_check, Classification::Priced { .. }));
}

#[allow(dead_code)]
fn witness_invalid_currency_precision_is_unassessed() {
    let mut ev = orphan_evidence();
    let identity_evidence = orphan_evidence();
    let identity = classify(CheckId::OrphanedClusterSnapshot, identity_evidence, 100i128, 30i128);
    let identity_savings = priced_classification(identity);
    assert(identity == Classification::Priced { monthly_savings: 13_422i128 });
    assert(identity_savings == Some(13_422i128));
    let rate = ev.rate.unwrap();
    assert(rate.scaled_usd_per_gigabyte_month == 2_500_000_000i128);

    ev.rate = Some(ScopedMonthlyRate { fractional_digits: 0, ..ev.rate.unwrap() });
    let result = classify(CheckId::OrphanedClusterSnapshot, ev, 100i128, 30i128);
    assert(result == Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence));
    assert(!matches!(result, Classification::Priced { .. }));
}

#[allow(dead_code)]
fn witness_observation_interval_boundary() {
    let exact = ObservationInterval { started_at_ms: 0i64, observed_at_ms: 30i64 * 86_400_000i64 };
    let short = ObservationInterval {
        started_at_ms: 0,
        observed_at_ms: 30i64 * 86_400_000i64 - 1i64,
    };
    assert(exact.observed_at_ms == 30i64 * 86_400_000i64);
    assert(short.observed_at_ms == 30i64 * 86_400_000i64 - 1i64);
    let exact_covers = observation_interval_covers(exact, 30i128);
    let short_covers = observation_interval_covers(short, 30i128);
    assert(exact_covers);
    assert(!short_covers);
    let invalid_lookback: i128 = -1i128;
    assert(invalid_lookback < 0i128);
    let zero_lookback_covers = observation_interval_covers(exact, 0i128);
    assert(!zero_lookback_covers);
}

}
