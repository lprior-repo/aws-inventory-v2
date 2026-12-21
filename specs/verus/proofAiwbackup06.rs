#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbackup06.rs"]
mod wbackup06;
use vstd::prelude::*;
use wbackup06::*;

verus! {

pub fn migration(id: u64, scope: u64) -> (ev: BackupEvidence)
    ensures
        ev.recovery_point_id == Some(id) && ev.kind == Some(BackupKind::EbsSnapshot) && ev.scope_id
            == Some(scope) && ev.temporary_migration == Some(true) && ev.migration_completed
            == Some(true) && ev.archive_expired == Some(false) && ev.dependent_resource_present
            == Some(false) && ev.protection_or_retention_active == Some(false) && ev.age_days
            == Some(30) && ev.stored_gib == Some(500) && ev.observed_days == Some(45)
            && ev.rate_per_gib_month == Some(25),
{
    BackupEvidence {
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
        rate_currency: Some([b'U', b'S', b'D']),
    }
}

pub fn archive(id: u64, scope: u64) -> (ev: BackupEvidence)
    ensures
        ev.recovery_point_id == Some(id) && ev.kind == Some(BackupKind::AmiArchive) && ev.scope_id
            == Some(scope) && ev.temporary_migration == Some(false) && ev.migration_completed
            == Some(false) && ev.archive_expired == Some(true) && ev.dependent_resource_present
            == Some(false) && ev.protection_or_retention_active == Some(false) && ev.age_days
            == Some(90) && ev.stored_gib == Some(500) && ev.observed_days == Some(45)
            && ev.rate_per_gib_month == Some(25),
{
    BackupEvidence {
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
        rate_currency: Some([b'U', b'S', b'D']),
    }
}

fn witness_temporary_migration_backup() {
    let ev = migration(11, 7);
    assert(classify(CheckId::TemporaryMigrationBackup, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingPrice,
    ));
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::NotEligible);
}

fn witness_expired_ami_archive() {
    let ev = archive(22, 7);
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingPrice,
    ));
    assert(classify(CheckId::TemporaryMigrationBackup, ev, 100, 30) == Classification::NotEligible);
}

fn witness_missing_observation_is_unknown() {
    let ev = BackupEvidence { observed_days: None, ..archive(31, 7) };
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingEvidence,
    ));
    assert(classify(CheckId::TemporaryMigrationBackup, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingEvidence,
    ));
}

fn witness_missing_dependency_scope_is_unknown() {
    let ev = BackupEvidence { scope_id: None, ..archive(32, 7) };
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingEvidence,
    ));
}

fn witness_non_usd_rate_is_unknown() {
    let ev = BackupEvidence { rate_currency: Some([b'E', b'U', b'R']), ..archive(34, 7) };
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::UnknownCurrency,
    ));
}

fn witness_missing_price_is_distinct_from_missing_evidence() {
    let ev = BackupEvidence { rate_per_gib_month: None, ..archive(33, 7) };
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingPrice,
    ));
    assert(ev.recovery_point_id == Some(33) && ev.scope_id == Some(7));
    let recovered = BackupEvidence { rate_per_gib_month: Some(25), ..ev };
    assert(classify(CheckId::ExpiredAmiArchive, recovered, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingPrice,
    ));
}

fn witness_live_dependency_blocks_pricing() {
    let ev = BackupEvidence { dependent_resource_present: Some(true), ..archive(41, 7) };
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::Excluded(
        ExclusionReason::DependencyPresent,
    ));
}

fn witness_retention_blocks_pricing() {
    let ev = BackupEvidence { protection_or_retention_active: Some(true), ..archive(40, 7) };
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::Excluded(
        ExclusionReason::ProtectionOrRetentionActive,
    ));
}

fn witness_migration_must_be_complete() {
    let ev = BackupEvidence { migration_completed: Some(false), ..migration(42, 7) };
    assert(classify(CheckId::TemporaryMigrationBackup, ev, 100, 30) == Classification::NotEligible);
}

fn witness_threshold_adjacent() {
    assert(threshold_classification(100, 100) == Classification::Priced { monthly_savings: 100 });
    assert(threshold_classification(99, 100) == Classification::BelowThreshold {
        monthly_cost: 99,
    });
    assert(threshold_classification(101, 100) == Classification::Priced { monthly_savings: 101 });
    assert(forall|cost: i128, threshold: i128| either_side(cost, threshold));
}

fn witness_overflow_is_unknown() {
    let ev = BackupEvidence {
        stored_gib: Some(i128::MAX),
        rate_per_gib_month: Some(2),
        ..archive(50, 7)
    };
    assert(classify(CheckId::ExpiredAmiArchive, ev, 100, 30) == Classification::NotAssessed(
        NotAssessedReason::MissingPrice,
    ));
}

fn main() {
}

} // verus!
