#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup06.rs"]
mod wbackup06;
use vstd::prelude::*;
use wbackup06::*;

verus! {

pub fn migration(id: u64, scope: u64) -> (ev: BackupEvidence)
    ensures
        ev.resource_key_digest == None && ev.recovery_point_id == Some(id) && ev.kind == Some(
            BackupKind::EbsSnapshot,
        ) && ev.scope_id == Some(scope) && ev.temporary_migration == Some(true)
            && ev.migration_completed == Some(true) && ev.archive_expired == Some(false)
            && ev.dependent_resource_present == Some(false) && ev.protection_or_retention_active
            == Some(false) && ev.age_days == Some(30) && ev.stored_gib == Some(500)
            && ev.observed_days == Some(45) && ev.rate_per_gib_month == Some(25),
{
    BackupEvidence {
        resource_key_digest: None,
        recovery_point_id: Some(id),
        kind: Some(BackupKind::EbsSnapshot),
        scope_id: Some(scope),
        temporary_migration: Some(true),
        migration_completed: Some(true),
        archive_expired: Some(false),
        dependent_resource_present: Some(false),
        protection_or_retention_active: Some(false),
        age_days: Some(30),
        stored_gib: Some(500),
        observed_days: Some(45),
        rate_per_gib_month: Some(25),
    }
}

pub fn archive(id: u64, scope: u64) -> (ev: BackupEvidence)
    ensures
        ev.resource_key_digest == None && ev.recovery_point_id == Some(id) && ev.kind == Some(
            BackupKind::AmiArchive,
        ) && ev.scope_id == Some(scope) && ev.temporary_migration == Some(false)
            && ev.migration_completed == Some(false) && ev.archive_expired == Some(true)
            && ev.dependent_resource_present == Some(false) && ev.protection_or_retention_active
            == Some(false) && ev.age_days == Some(90) && ev.stored_gib == Some(500)
            && ev.observed_days == Some(45) && ev.rate_per_gib_month == Some(25),
{
    BackupEvidence {
        resource_key_digest: None,
        recovery_point_id: Some(id),
        kind: Some(BackupKind::AmiArchive),
        scope_id: Some(scope),
        temporary_migration: Some(false),
        migration_completed: Some(false),
        archive_expired: Some(true),
        dependent_resource_present: Some(false),
        protection_or_retention_active: Some(false),
        age_days: Some(90),
        stored_gib: Some(500),
        observed_days: Some(45),
        rate_per_gib_month: Some(25),
    }
}

fn assert_classification(
    check: CheckId,
    ev: BackupEvidence,
    threshold: i128,
    lookback: i128,
    expected: Classification,
)
    requires
        wbackup06::classify_spec(check, ev, threshold, lookback) == expected,
{
    let result = classify(check, ev, threshold, lookback);
    assert(result == expected);
}

fn witness_temporary_migration_backup() {
    let ev = migration(11, 7);
    let migration_result = classify(CheckId::TemporaryMigrationBackup, ev, 100, 30);
    assert(migration_result == Classification::NotAssessed(NotAssessedReason::MissingPrice));
    let sibling_result = classify(CheckId::ExpiredAmiArchive, ev, 100, 30);
    assert(sibling_result == Classification::NotEligible);
    assert_classification(
        CheckId::TemporaryMigrationBackup,
        ev,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    assert_classification(CheckId::ExpiredAmiArchive, ev, 100, 30, Classification::NotEligible);
}

fn witness_expired_ami_archive() {
    let ev = archive(22, 7);
    let archive_result = classify(CheckId::ExpiredAmiArchive, ev, 100, 30);
    assert(archive_result == Classification::NotAssessed(NotAssessedReason::MissingPrice));
    let sibling_result = classify(CheckId::TemporaryMigrationBackup, ev, 100, 30);
    assert(sibling_result == Classification::NotEligible);
    assert_classification(
        CheckId::ExpiredAmiArchive,
        ev,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    assert_classification(
        CheckId::TemporaryMigrationBackup,
        ev,
        100,
        30,
        Classification::NotEligible,
    );
}

fn witness_missing_observation_is_unknown() {
    let ev = BackupEvidence { observed_days: None, ..archive(31, 7) };
    let result = classify(CheckId::ExpiredAmiArchive, ev, 100, 30);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingEvidence));
    assert_classification(
        CheckId::ExpiredAmiArchive,
        ev,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingEvidence),
    );
    assert_classification(
        CheckId::TemporaryMigrationBackup,
        ev,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingEvidence),
    );
}

fn witness_missing_dependency_scope_is_unknown() {
    let ev = BackupEvidence { scope_id: None, ..archive(32, 7) };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        ev,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingEvidence),
    );
}

fn witness_missing_price_is_distinct_from_missing_evidence() {
    let ev = BackupEvidence { rate_per_gib_month: None, ..archive(33, 7) };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        ev,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    assert(ev.recovery_point_id == Some(33) && ev.scope_id == Some(7));
}

fn witness_scope_rejection_and_recovery_for_both_policies() {
    let valid_migration = migration(35, 7);
    assert_classification(
        CheckId::TemporaryMigrationBackup,
        valid_migration,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    let missing_migration_scope = BackupEvidence { scope_id: None, ..migration(35, 7) };
    assert_classification(
        CheckId::TemporaryMigrationBackup,
        missing_migration_scope,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingEvidence),
    );
    assert_classification(
        CheckId::TemporaryMigrationBackup,
        migration(35, 7),
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );

    let valid_archive = archive(36, 7);
    assert_classification(
        CheckId::ExpiredAmiArchive,
        valid_archive,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    let missing_archive_scope = BackupEvidence { scope_id: None, ..archive(36, 7) };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        missing_archive_scope,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingEvidence),
    );
    assert_classification(
        CheckId::ExpiredAmiArchive,
        archive(36, 7),
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
}

fn witness_large_valid_rate_is_not_capped_or_priced() {
    assert_classification(
        CheckId::ExpiredAmiArchive,
        archive(37, 7),
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    let ev = BackupEvidence {
        stored_gib: Some(1),
        rate_per_gib_month: Some(100_001),
        ..archive(37, 7)
    };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        ev,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
}

fn witness_live_dependency_blocks_pricing() {
    let ev = BackupEvidence { dependent_resource_present: Some(true), ..archive(41, 7) };
    let result = classify(CheckId::ExpiredAmiArchive, ev, 100, 30);
    assert(result == Classification::Excluded(ExclusionReason::DependencyPresent));
    assert_classification(
        CheckId::ExpiredAmiArchive,
        ev,
        100,
        30,
        Classification::Excluded(ExclusionReason::DependencyPresent),
    );
}

fn witness_retention_blocks_pricing() {
    let ev = BackupEvidence { protection_or_retention_active: Some(true), ..archive(40, 7) };
    let result = classify(CheckId::ExpiredAmiArchive, ev, 100, 30);
    assert(result == Classification::Excluded(ExclusionReason::ProtectionOrRetentionActive));
    assert_classification(
        CheckId::ExpiredAmiArchive,
        ev,
        100,
        30,
        Classification::Excluded(ExclusionReason::ProtectionOrRetentionActive),
    );
}

fn witness_migration_must_be_complete() {
    let ev = BackupEvidence { migration_completed: Some(false), ..migration(42, 7) };
    let result = classify(CheckId::TemporaryMigrationBackup, ev, 100, 30);
    assert(result == Classification::NotEligible);
    assert_classification(
        CheckId::TemporaryMigrationBackup,
        ev,
        100,
        30,
        Classification::NotEligible,
    );
}

pub fn witness_age_threshold_adjacent() {
    let at_threshold = BackupEvidence { age_days: Some(90), ..archive(60, 7) };
    let just_below_lookback = BackupEvidence { observed_days: Some(29), ..archive(59, 7) };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        just_below_lookback,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::InsufficientLookback),
    );
    let exact_lookback = BackupEvidence { observed_days: Some(30), ..archive(58, 7) };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        exact_lookback,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    assert_classification(
        CheckId::ExpiredAmiArchive,
        at_threshold,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    let below_threshold = BackupEvidence { age_days: Some(89), ..archive(61, 7) };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        below_threshold,
        100,
        30,
        Classification::NotEligible,
    );
    let above_threshold = BackupEvidence { age_days: Some(91), ..archive(62, 7) };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        above_threshold,
        100,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    let smallest_candidate = BackupEvidence {
        stored_gib: Some(1),
        rate_per_gib_month: Some(1),
        ..at_threshold
    };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        smallest_candidate,
        0,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
    let large_candidate = BackupEvidence {
        stored_gib: Some(500),
        rate_per_gib_month: Some(100_001),
        ..at_threshold
    };
    assert_classification(
        CheckId::ExpiredAmiArchive,
        large_candidate,
        i128::MAX,
        30,
        Classification::NotAssessed(NotAssessedReason::MissingPrice),
    );
}

fn witness_active_counterexamples_are_no_match() {
    let migration_active = BackupEvidence {
        dependent_resource_present: Some(true),
        ..migration(50, 7)
    };
    let archive_active = BackupEvidence {
        protection_or_retention_active: Some(true),
        ..archive(51, 7)
    };
    let migration_result = classify(CheckId::TemporaryMigrationBackup, migration_active, 100, 30);
    assert(migration_result == Classification::Excluded(ExclusionReason::DependencyPresent));
    assert(migration_result != Classification::NotAssessed(NotAssessedReason::MissingPrice));
    let archive_result = classify(CheckId::ExpiredAmiArchive, archive_active, 100, 30);
    assert(archive_result == Classification::Excluded(
        ExclusionReason::ProtectionOrRetentionActive,
    ));
    assert(archive_result != Classification::NotAssessed(NotAssessedReason::MissingPrice));
}

fn main() {
    witness_temporary_migration_backup();
    witness_expired_ami_archive();
    witness_missing_observation_is_unknown();
    witness_missing_dependency_scope_is_unknown();
    witness_missing_price_is_distinct_from_missing_evidence();
    witness_scope_rejection_and_recovery_for_both_policies();
    witness_active_counterexamples_are_no_match();
    witness_large_valid_rate_is_not_capped_or_priced();
    witness_live_dependency_blocks_pricing();
    witness_retention_blocks_pricing();
    witness_migration_must_be_complete();
    witness_age_threshold_adjacent();
}

}
