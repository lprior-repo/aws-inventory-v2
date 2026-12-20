#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup05.rs"]
mod wbackup05;

use vstd::prelude::*;
use wbackup05::*;

verus! {
    /// Executable fixture constructor: every proof witness calls the same core
    /// and evidence types used by the Cargo consumer.
    fn evidence(kind: BackupKind) -> BackupEvidence<'static> {
        BackupEvidence {
            recovery_point_id: Some("recovery-point-1"),
            dependency_scope: Some("210987654321:us-east-1:AWSBackup"),
            kind: Some(kind),
            observation_interval: Some(ObservationInterval {
                started_at_ms: 0,
                observed_at_ms: 45 * 86_400_000,
            }),
            observation_status: ObservationStatus::Complete,
            stored_gib: Some(500),
            rate: Some(ScopedMonthlyRate {
                minor_units_per_gib_month: 25,
                currency: "USD",
                dependency_scope: "210987654321:us-east-1:AWSBackup",
                effective_from_ms: 0,
                effective_through_ms: i64::MAX,
                source: "fixture:dated-price",
            }),
            vault_lock_status: VaultLockStatus::Disabled,
            cluster_absence_proof_status: AbsenceProofStatus::Trusted,
            cluster_ownership_status: ClusterOwnershipStatus::Absent,
            protection_status: ProtectionStatus::None,
            retention_status: RetentionStatus::None,
        }
    }

    fn vault_evidence() -> BackupEvidence<'static> {
        evidence(BackupKind::RecoveryPoint)
    }

    fn orphan_evidence() -> BackupEvidence<'static> {
        evidence(BackupKind::ClusterSnapshot)
    }

    /// Deployed vault-lock example: only its own ID matches. The hygiene
    /// exclusion has an explicit unpriced result even though quantity fields
    /// are present; the cluster-snapshot ID does not match this kind.
    fn witness_vault_lock_excluded() {
        let mut ev = vault_evidence();
        ev.vault_lock_status = VaultLockStatus::Enabled;
        let own = classify(CheckId::VaultLockExcludedCleanup, ev, 100, 30);
        let other = classify(CheckId::OrphanedClusterSnapshot, ev, 100, 30);
        assert(own == Classification::Excluded);
        assert(other == Classification::NotMatched);
        assert(priced_classification(own) == None);
        assert(priced_classification(other) == None);
    }

    /// Deployed orphan example: only the orphan ID matches and its priced
    /// component is exactly the proven 500 GiB * 25 minor units/GiB-month.
    fn witness_orphan_priced() {
        let ev = orphan_evidence();
        let own = classify(CheckId::OrphanedClusterSnapshot, ev, 100, 30);
        let other = classify(CheckId::VaultLockExcludedCleanup, ev, 100, 30);
        assert(own == Classification::Priced { monthly_savings: 12_500 });
        assert(other == Classification::NotMatched);
        assert(priced_classification(own) == Some(12_500));
        assert(priced_classification(other) == None);
        let monthly_cost: i128 = 12_500;
        assert(own == classify_threshold(monthly_cost, 100));
    }

    /// Run a valid case before the rejected cases. Missing required identity,
    /// kind, interval, scope, observation, quantity, rate, protection,
    /// or retention evidence is unknown and has no priced component; it never
    /// reuses the preceding successful result.
    fn witness_missing_required_fields_after_valid() {
        let valid = classify(CheckId::OrphanedClusterSnapshot, orphan_evidence(), 100, 30);
        assert(priced_classification(valid) == Some(12_500));

        let mut missing_id = orphan_evidence();
        missing_id.recovery_point_id = None;
        let id_result = classify(CheckId::OrphanedClusterSnapshot, missing_id, 100, 30);
        assert(id_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(id_result) == None);

        let mut missing_interval = orphan_evidence();
        missing_interval.observation_interval = None;
        let interval_result = classify(
            CheckId::OrphanedClusterSnapshot,
            missing_interval,
            100,
            30,
        );
        assert(interval_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(interval_result) == None);

        let mut missing_scope = orphan_evidence();
        missing_scope.dependency_scope = None;
        let scope_result = classify(CheckId::OrphanedClusterSnapshot, missing_scope, 100, 30);
        assert(scope_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(scope_result) == None);

        let mut missing_kind = orphan_evidence();
        missing_kind.kind = None;
        let kind_result = classify(CheckId::OrphanedClusterSnapshot, missing_kind, 100, 30);
        assert(kind_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(kind_result) == None);

        let mut missing_quantity = orphan_evidence();
        missing_quantity.stored_gib = None;
        let quantity_result = classify(
            CheckId::OrphanedClusterSnapshot,
            missing_quantity,
            100,
            30,
        );
        assert(quantity_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(quantity_result) == None);

        let mut missing_rate = orphan_evidence();
        missing_rate.rate = None;
        let rate_result = classify(CheckId::OrphanedClusterSnapshot, missing_rate, 100, 30);
        assert(rate_result == Classification::NotAssessed(EvidenceUnavailable::MissingPrice));
        assert(priced_classification(rate_result) == None);

        let mut missing_observation = orphan_evidence();
        missing_observation.observation_status = ObservationStatus::Missing;
        let observation_result = classify(
            CheckId::OrphanedClusterSnapshot,
            missing_observation,
            100,
            30,
        );
        assert(observation_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(observation_result) == None);

        let mut unknown_protection = orphan_evidence();
        unknown_protection.protection_status = ProtectionStatus::Unknown;
        let protection_result = classify(
            CheckId::OrphanedClusterSnapshot,
            unknown_protection,
            100,
            30,
        );
        assert(protection_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(protection_result) == None);

        let mut unknown_retention = orphan_evidence();
        unknown_retention.retention_status = RetentionStatus::Unknown;
        let retention_result = classify(
            CheckId::OrphanedClusterSnapshot,
            unknown_retention,
            100,
            30,
        );
        assert(retention_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(retention_result) == None);

        assert(priced_classification(valid) == Some(12_500));
    }

    /// Missing price is a distinct, recoverable evidence gap; restoring the
    /// same scoped dated rate makes the later assessment independently priced.
    fn witness_missing_price_then_recovery() {
        let mut ev = orphan_evidence();
        ev.rate = None;
        let missing = classify(CheckId::OrphanedClusterSnapshot, ev, 100, 30);
        assert(missing == Classification::NotAssessed(EvidenceUnavailable::MissingPrice));
        assert(priced_classification(missing) == None);

        ev.rate = orphan_evidence().rate;
        let recovered = classify(CheckId::OrphanedClusterSnapshot, ev, 100, 30);
        assert(recovered == Classification::Priced { monthly_savings: 12_500 });
        assert(priced_classification(recovered) == Some(12_500));
    }

    /// An active wrong-kind counterexample does not match. Unknown lock state is
    /// not an exclusion; protection and retention are explicit exclusions, not
    /// successful cleanup evidence.
    fn witness_active_counterexamples() {
        let mut locked_vault = vault_evidence();
        locked_vault.vault_lock_status = VaultLockStatus::Enabled;
        let valid_vault = classify(CheckId::VaultLockExcludedCleanup, locked_vault, 100, 30);
        assert(valid_vault == Classification::Excluded);
        assert(priced_classification(valid_vault) == None);

        let mut unknown_lock = vault_evidence();
        unknown_lock.vault_lock_status = VaultLockStatus::Unknown;
        let lock_result = classify(CheckId::VaultLockExcludedCleanup, unknown_lock, 100, 30);
        assert(lock_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(lock_result) == None);

        let mut wrong_kind = orphan_evidence();
        wrong_kind.kind = Some(BackupKind::RecoveryPoint);
        let unmatched = classify(CheckId::OrphanedClusterSnapshot, wrong_kind, 100, 30);
        assert(unmatched == Classification::NotMatched);
        assert(priced_classification(unmatched) == None);

        let mut protected = orphan_evidence();
        protected.protection_status = ProtectionStatus::Enforced;
        let protected_result = classify(CheckId::OrphanedClusterSnapshot, protected, 100, 30);
        assert(protected_result == Classification::Excluded);
        assert(priced_classification(protected_result) == None);

        let mut retained = orphan_evidence();
        retained.retention_status = RetentionStatus::Locked;
        let retained_result = classify(CheckId::OrphanedClusterSnapshot, retained, 100, 30);
        assert(retained_result == Classification::Excluded);
        assert(priced_classification(retained_result) == None);
    }

    /// Orphan cleanup requires trusted absence, no active ownership, and a
    /// disabled lock. Unknown controls are unassessed; active ownership is
    /// unmatched before known lock, protection, or retention exclusions.
    fn witness_orphan_cluster_absence_ownership_and_lock_controls() {
        let valid = classify(CheckId::OrphanedClusterSnapshot, orphan_evidence(), 100, 30);
        assert(valid == Classification::Priced { monthly_savings: 12_500 });

        let mut unknown_absence = orphan_evidence();
        unknown_absence.cluster_absence_proof_status = AbsenceProofStatus::Unknown;
        let absence_result = classify(
            CheckId::OrphanedClusterSnapshot,
            unknown_absence,
            100,
            30,
        );
        assert(absence_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(absence_result) == None);

        let mut unknown_ownership = orphan_evidence();
        unknown_ownership.cluster_ownership_status = ClusterOwnershipStatus::Unknown;
        let ownership_result = classify(
            CheckId::OrphanedClusterSnapshot,
            unknown_ownership,
            100,
            30,
        );
        assert(ownership_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(ownership_result) == None);

        let mut unknown_lock = orphan_evidence();
        unknown_lock.vault_lock_status = VaultLockStatus::Unknown;
        let lock_result = classify(CheckId::OrphanedClusterSnapshot, unknown_lock, 100, 30);
        assert(lock_result == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(lock_result) == None);

        let mut active_cluster = orphan_evidence();
        active_cluster.cluster_ownership_status = ClusterOwnershipStatus::Active;
        let active_result = classify(CheckId::OrphanedClusterSnapshot, active_cluster, 100, 30);
        assert(active_result == Classification::NotMatched);
        assert(priced_classification(active_result) == None);

        active_cluster.vault_lock_status = VaultLockStatus::Unknown;
        let active_unknown_lock = classify(
            CheckId::OrphanedClusterSnapshot,
            active_cluster,
            100,
            30,
        );
        assert(active_unknown_lock == Classification::NotAssessed(EvidenceUnavailable::MissingEvidence));
        assert(priced_classification(active_unknown_lock) == None);

        active_cluster.vault_lock_status = VaultLockStatus::Enabled;
        let active_enabled_lock = classify(
            CheckId::OrphanedClusterSnapshot,
            active_cluster,
            100,
            30,
        );
        assert(active_enabled_lock == Classification::NotMatched);
        assert(priced_classification(active_enabled_lock) == None);

        active_cluster.vault_lock_status = VaultLockStatus::Disabled;
        active_cluster.protection_status = ProtectionStatus::Enforced;
        let active_protected = classify(
            CheckId::OrphanedClusterSnapshot,
            active_cluster,
            100,
            30,
        );
        assert(active_protected == Classification::NotMatched);
        assert(priced_classification(active_protected) == None);

        active_cluster.protection_status = ProtectionStatus::None;
        active_cluster.retention_status = RetentionStatus::Locked;
        let active_retained = classify(
            CheckId::OrphanedClusterSnapshot,
            active_cluster,
            100,
            30,
        );
        assert(active_retained == Classification::NotMatched);
        assert(priced_classification(active_retained) == None);

        let mut enabled_lock = orphan_evidence();
        enabled_lock.vault_lock_status = VaultLockStatus::Enabled;
        let enabled_result = classify(CheckId::OrphanedClusterSnapshot, enabled_lock, 100, 30);
        assert(enabled_result == Classification::Excluded);
        assert(priced_classification(enabled_result) == None);
        assert(priced_classification(valid) == Some(12_500));
    }

    /// This executable lemma is universally quantified by Verus over its two
    /// arbitrary i128 arguments. It calls the real exec threshold core; no exec
    /// call is hidden inside a spec quantifier.
    fn witness_threshold_either_side_symbolic(monthly_cost: i128, threshold: i128) {
        let result = classify_threshold(monthly_cost, threshold);
        assert(either_side(result, monthly_cost as int, threshold as int));
    }

    fn witness_threshold_boundary() {
        assert(classify_threshold(100, 100) == Classification::Priced { monthly_savings: 100 });
        assert(classify_threshold(99, 100) == Classification::BelowThreshold);
        assert(classify_threshold(101, 100) == Classification::Priced { monthly_savings: 101 });
        assert(classify_threshold(0, 0) == Classification::BelowThreshold);
        let negative_cost: i128 = -5;
        let negative_threshold: i128 = -10;
        let negative_below = classify_threshold(negative_cost, negative_threshold);
        assert(negative_below == Classification::BelowThreshold);
    }

    fn witness_orphan_below_threshold_routes_through_classifier() {
        let mut ev = orphan_evidence();
        ev.stored_gib = Some(9);
ev.rate = Some(ScopedMonthlyRate {
            minor_units_per_gib_month: 10,
            currency: "USD",
            dependency_scope: "210987654321:us-east-1:AWSBackup",
            effective_from_ms: 0,
            effective_through_ms: i64::MAX,
            source: "fixture:dated-price",
        });
        let via_check = classify(CheckId::OrphanedClusterSnapshot, ev, 100, 30);
        let monthly_cost: i128 = 90;
        assert(via_check == classify_threshold(monthly_cost, 100));
        assert(via_check == Classification::BelowThreshold);
        assert(priced_classification(via_check) == None);
    }

    fn witness_observation_interval_boundary() {
        let exact = ObservationInterval {
            started_at_ms: 0,
            observed_at_ms: 30 * 86_400_000,
        };
        let short = ObservationInterval {
            started_at_ms: 0,
            observed_at_ms: 30 * 86_400_000 - 1,
        };
        assert(observation_interval_covers(exact, 30));
        assert(!observation_interval_covers(short, 30));
        assert(!observation_interval_covers(exact, 0));
        let invalid_lookback: i128 = -1;
        assert(!observation_interval_covers(exact, invalid_lookback));
    }

    fn main() {}
}
