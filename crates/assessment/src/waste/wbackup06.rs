#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[path = "wbackup06/flux_core.rs"]
mod flux_core;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CheckId {
    TemporaryMigrationBackup,
    ExpiredAmiArchive,
}
#[cfg(not(inventory_verus))]
impl CheckId {
    pub const ALL: [Self; 2] = [Self::TemporaryMigrationBackup, Self::ExpiredAmiArchive];
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::TemporaryMigrationBackup => "backup.temporary_migration_backup",
            Self::ExpiredAmiArchive => "backup.expired_ami_archive",
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum BackupKind {
    EbsSnapshot,
    AmiArchive,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct BackupEvidence {
    pub resource_key_digest: Option<[u8; 32]>,
    pub recovery_point_id: Option<u64>,
    pub kind: Option<BackupKind>,
    pub scope_id: Option<u64>,
    pub temporary_migration: Option<bool>,
    pub migration_completed: Option<bool>,
    pub archive_expired: Option<bool>,
    pub dependent_resource_present: Option<bool>,
    pub protection_or_retention_active: Option<bool>,
    pub age_days: Option<i128>,
    pub stored_gib: Option<i128>,
    pub observed_days: Option<i128>,
    pub rate_per_gib_month: Option<i128>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NotAssessedReason {
    MissingEvidence,
    MissingPrice,
    InsufficientLookback,
    InvalidQuantity,
    InvalidRate,
    ArithmeticOverflow,
    ConflictingEvidence,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum ExclusionReason {
    DependencyPresent,
    ProtectionOrRetentionActive,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    Excluded(ExclusionReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Policy {
    pub id: CheckId,
    pub kind: BackupKind,
    pub aws_source: &'static str,
    pub unit: &'static str,
    pub age_threshold_days: i128,
    pub lookback_days: i128,
    pub evidence_signal: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const TEMPORARY_MIGRATION_POLICY: Policy = Policy {
    id: CheckId::TemporaryMigrationBackup,
    kind: BackupKind::EbsSnapshot,
    aws_source: "EC2 EBS snapshots and migration-purpose tag/plan",
    unit: "unpriced: missing typed USD/GiB-month price source",
    age_threshold_days: flux_core::MIGRATION_AGE_THRESHOLD_DAYS,
    lookback_days: flux_core::POLICY_LOOKBACK_DAYS,
    evidence_signal: "migration-purpose=true, migration-completed=true, age >= 31 days (declared 30-day expiry)",
    exclusions: "live dependency; incomplete or unknown migration status",
    remediation: "verify migration completion, then review snapshot for deletion",
};
#[cfg(not(inventory_verus))]
pub const EXPIRED_AMI_ARCHIVE_POLICY: Policy = Policy {
    id: CheckId::ExpiredAmiArchive,
    kind: BackupKind::AmiArchive,
    aws_source: "EC2 archived AMI lifecycle and associated EBS snapshot size",
    unit: "unpriced: missing typed USD/GiB-month price source",
    age_threshold_days: flux_core::ARCHIVE_AGE_THRESHOLD_DAYS,
    lookback_days: flux_core::POLICY_LOOKBACK_DAYS,
    evidence_signal: "archive-expired=true and age >= 31 days (declared 30-day lifecycle expiry)",
    exclusions: "live dependency; retention, legal hold or protection active",
    remediation: "verify recovery and dependency scope, then review archived AMI for deletion",
};
#[cfg(not(inventory_verus))]
pub const POLICIES: [Policy; 2] = [TEMPORARY_MIGRATION_POLICY, EXPIRED_AMI_ARCHIVE_POLICY];

#[cfg(inventory_verus)]
verus! {
    pub open const TEMPORARY_MIGRATION_POLICY: Policy = Policy {
        id: CheckId::TemporaryMigrationBackup,
        kind: BackupKind::EbsSnapshot,
        aws_source: "EC2 EBS snapshots and migration-purpose tag/plan",
        unit: "unpriced: missing typed USD/GiB-month price source",
        age_threshold_days: flux_core::MIGRATION_AGE_THRESHOLD_DAYS,
        lookback_days: flux_core::POLICY_LOOKBACK_DAYS,
        evidence_signal: "migration-purpose=true, migration-completed=true, age >= 31 days (declared 30-day expiry)",
        exclusions: "live dependency; incomplete or unknown migration status",
        remediation: "verify migration completion, then review snapshot for deletion",
    };
    pub open const EXPIRED_AMI_ARCHIVE_POLICY: Policy = Policy {
        id: CheckId::ExpiredAmiArchive,
        kind: BackupKind::AmiArchive,
        aws_source: "EC2 archived AMI lifecycle and associated EBS snapshot size",
        unit: "unpriced: missing typed USD/GiB-month price source",
        age_threshold_days: flux_core::ARCHIVE_AGE_THRESHOLD_DAYS,
        lookback_days: flux_core::POLICY_LOOKBACK_DAYS,
        evidence_signal: "archive-expired=true and age >= 31 days (declared 30-day lifecycle expiry)",
        exclusions: "live dependency; retention, legal hold or protection active",
        remediation: "verify recovery and dependency scope, then review archived AMI for deletion",
    };
    pub open const POLICIES: [Policy; 2] = [TEMPORARY_MIGRATION_POLICY, EXPIRED_AMI_ARCHIVE_POLICY];

    pub open spec fn kind_matches_spec(check: CheckId, kind: Option<BackupKind>) -> bool {
        match (check, kind) {
            (CheckId::TemporaryMigrationBackup, Some(BackupKind::EbsSnapshot)) => true,
            (CheckId::ExpiredAmiArchive, Some(BackupKind::AmiArchive)) => true,
            _ => false,
        }
    }
    pub open spec fn classify_spec(check: CheckId, ev: BackupEvidence, _threshold: i128, lookback: i128) -> Classification {
        if ev.recovery_point_id.is_none() || ev.kind.is_none() || ev.scope_id.is_none()
            || ev.dependent_resource_present.is_none() || ev.protection_or_retention_active.is_none() || ev.age_days.is_none()
            || ev.stored_gib.is_none() || ev.observed_days.is_none()
                    || (match check {
                        CheckId::TemporaryMigrationBackup => ev.temporary_migration.is_none() || ev.migration_completed.is_none(),
                        CheckId::ExpiredAmiArchive => ev.archive_expired.is_none(),
                    }) {
            Classification::NotAssessed(NotAssessedReason::MissingEvidence)
        } else {
            let age = match ev.age_days { Some(value) => value, None => 0 };
            let gib = match ev.stored_gib { Some(value) => value, None => 0 };
            let days = match ev.observed_days { Some(value) => value, None => 0 };
            let rate = match ev.rate_per_gib_month { Some(value) => value, None => -1i128 };
            if age < 0 || gib < 0 || days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if ev.rate_per_gib_month.is_some() && rate < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidRate)
            } else {
                let policy = match check {
                    CheckId::TemporaryMigrationBackup => TEMPORARY_MIGRATION_POLICY,
                    CheckId::ExpiredAmiArchive => EXPIRED_AMI_ARCHIVE_POLICY,
                };
                let required_days = if lookback > policy.lookback_days { lookback } else { policy.lookback_days };
                if days < required_days {
                    Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
                } else {
                    let eligible = kind_matches_spec(check, ev.kind)
                        && flux_core::age_meets_threshold_spec(age, policy.age_threshold_days)
                        && match check {
                            CheckId::TemporaryMigrationBackup => flux_core::migration_signals_are_eligible_spec(
                                ev.temporary_migration == Some(true),
                                ev.migration_completed == Some(true),
                            ),
                            CheckId::ExpiredAmiArchive => flux_core::archive_expiry_is_eligible_spec(
                                ev.archive_expired == Some(true),
                            ),
                        };
                    if !eligible {
                        Classification::NotEligible
                    } else if ev.dependent_resource_present == Some(true) {
                        Classification::Excluded(ExclusionReason::DependencyPresent)
                    } else if ev.protection_or_retention_active == Some(true) {
                        Classification::Excluded(ExclusionReason::ProtectionOrRetentionActive)
                    } else {
                        Classification::NotAssessed(NotAssessedReason::MissingPrice)
                    }
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == kind_matches_spec(check, kind)))]
fn check_kind_matches(check: CheckId, kind: Option<BackupKind>) -> bool {
    matches!(
        (check, kind),
        (
            CheckId::TemporaryMigrationBackup,
            Some(BackupKind::EbsSnapshot)
        ) | (CheckId::ExpiredAmiArchive, Some(BackupKind::AmiArchive))
    )
}
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, _threshold, lookback)))]
#[must_use]
pub fn classify(
    check: CheckId,
    ev: BackupEvidence,
    _threshold: i128,
    lookback: i128,
) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(classify_spec);
        reveal(TEMPORARY_MIGRATION_POLICY);
        reveal(EXPIRED_AMI_ARCHIVE_POLICY);
        reveal(flux_core::age_meets_threshold_spec);
        reveal(flux_core::lookback_is_sufficient_spec);
        reveal(flux_core::quantities_are_admissible_spec);
        reveal(flux_core::rate_is_admissible_spec);
        reveal(flux_core::migration_evidence_is_present_spec);
        reveal(flux_core::migration_signals_are_eligible_spec);
        reveal(flux_core::archive_evidence_is_present_spec);
        reveal(flux_core::archive_expiry_is_eligible_spec);
    }
    let shared_evidence_present = ev.recovery_point_id.is_some()
        && ev.kind.is_some()
        && ev.scope_id.is_some()
        && ev.dependent_resource_present.is_some()
        && ev.protection_or_retention_active.is_some()
        && ev.age_days.is_some()
        && ev.stored_gib.is_some()
        && ev.observed_days.is_some();
    #[cfg(inventory_verus)]
    proof! {
        assert(
            shared_evidence_present
                == (ev.recovery_point_id.is_some()
                    && ev.kind.is_some()
                    && ev.scope_id.is_some()
                    && ev.dependent_resource_present.is_some()
                    && ev.protection_or_retention_active.is_some()
                    && ev.age_days.is_some()
                    && ev.stored_gib.is_some()
                    && ev.observed_days.is_some())
        );
    }
    let required_evidence_present = match check {
        CheckId::TemporaryMigrationBackup => flux_core::migration_evidence_is_present(
            shared_evidence_present,
            ev.temporary_migration.is_some(),
            ev.migration_completed.is_some(),
        ),
        CheckId::ExpiredAmiArchive => flux_core::archive_evidence_is_present(
            shared_evidence_present,
            ev.archive_expired.is_some(),
        ),
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(
            required_evidence_present
            == (shared_evidence_present
                && match check {
                    CheckId::TemporaryMigrationBackup => {
                        ev.temporary_migration.is_some() && ev.migration_completed.is_some()
                    }
                    CheckId::ExpiredAmiArchive => ev.archive_expired.is_some(),
                })
        );
        assert(required_evidence_present ==> shared_evidence_present);
    }
    if !required_evidence_present {
        return Classification::NotAssessed(NotAssessedReason::MissingEvidence);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(shared_evidence_present);
        assert(ev.recovery_point_id.is_some());
        assert(ev.kind.is_some());
        assert(ev.scope_id.is_some());
        assert(ev.dependent_resource_present.is_some());
        assert(ev.protection_or_retention_active.is_some());
        assert(ev.age_days.is_some());
        assert(ev.stored_gib.is_some());
        assert(ev.observed_days.is_some());
        match check {
            CheckId::TemporaryMigrationBackup => {
                assert(ev.temporary_migration.is_some());
                assert(ev.migration_completed.is_some());
            }
            CheckId::ExpiredAmiArchive => assert(ev.archive_expired.is_some()),
        }
    }
    let age = ev.age_days.unwrap_or_default();
    #[cfg(inventory_verus)]
    proof! {
        assert(ev.age_days == Some(age));
    }
    let gib = ev.stored_gib.unwrap_or_default();
    let days = ev.observed_days.unwrap_or_default();
    #[cfg(inventory_verus)]
    proof! {
        assert(ev.observed_days == Some(days));
    }
    let rate = ev.rate_per_gib_month.unwrap_or_default();
    if !flux_core::quantities_are_admissible(age, gib, days) {
        #[cfg(inventory_verus)]
        proof! {
            assert(
                classify_spec(check, ev, _threshold, lookback)
                    == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            );
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if ev.rate_per_gib_month.is_some() && !flux_core::rate_is_admissible(rate) {
        #[cfg(inventory_verus)]
        proof! {
            assert(
                classify_spec(check, ev, _threshold, lookback)
                    == Classification::NotAssessed(NotAssessedReason::InvalidRate)
            );
        }
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let policy = match check {
        CheckId::TemporaryMigrationBackup => TEMPORARY_MIGRATION_POLICY,
        CheckId::ExpiredAmiArchive => EXPIRED_AMI_ARCHIVE_POLICY,
    };
    #[cfg(inventory_verus)]
    let required_kind = match check {
        CheckId::TemporaryMigrationBackup => BackupKind::EbsSnapshot,
        CheckId::ExpiredAmiArchive => BackupKind::AmiArchive,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(TEMPORARY_MIGRATION_POLICY);
        reveal(EXPIRED_AMI_ARCHIVE_POLICY);
        assert(required_kind == policy.kind);
    }
    let age_threshold = policy.age_threshold_days;
    #[cfg(inventory_verus)]
    proof! {
        match check {
            CheckId::TemporaryMigrationBackup => {
                assert(policy.kind == BackupKind::EbsSnapshot);
                assert(policy.age_threshold_days == flux_core::MIGRATION_AGE_THRESHOLD_DAYS);
            }
            CheckId::ExpiredAmiArchive => {
                assert(policy.kind == BackupKind::AmiArchive);
                assert(policy.age_threshold_days == flux_core::ARCHIVE_AGE_THRESHOLD_DAYS);
            }
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(TEMPORARY_MIGRATION_POLICY);
        reveal(EXPIRED_AMI_ARCHIVE_POLICY);
        assert(
            policy.kind
                == match check {
                    CheckId::TemporaryMigrationBackup => BackupKind::EbsSnapshot,
                    CheckId::ExpiredAmiArchive => BackupKind::AmiArchive,
                }
        );
        assert(
            policy.age_threshold_days
                == match check {
                    CheckId::TemporaryMigrationBackup => flux_core::MIGRATION_AGE_THRESHOLD_DAYS,
                    CheckId::ExpiredAmiArchive => flux_core::ARCHIVE_AGE_THRESHOLD_DAYS,
                }
        );
        assert(policy.lookback_days == flux_core::POLICY_LOOKBACK_DAYS);
        assert(policy.age_threshold_days >= 0);
        assert(policy.lookback_days >= 0);
        assert(
            policy.kind == match check {
                CheckId::TemporaryMigrationBackup => BackupKind::EbsSnapshot,
                CheckId::ExpiredAmiArchive => BackupKind::AmiArchive,
            }
        );
    }
    let sufficient_lookback =
        flux_core::lookback_is_sufficient(days, lookback, policy.lookback_days);
    #[cfg(inventory_verus)]
    proof! {
        assert(sufficient_lookback == (days >= lookback && days >= policy.lookback_days));
    }
    if !sufficient_lookback {
        #[cfg(inventory_verus)]
        proof! {
            assert(
                classify_spec(check, ev, _threshold, lookback)
                    == Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
            );
        }
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(days >= lookback);
        assert(days >= policy.lookback_days);
        assert(ev.age_days == Some(age));
        assert(ev.stored_gib == Some(gib));
        assert(ev.observed_days == Some(days));
        assert(age >= 0 && gib >= 0 && days >= 0);
        assert(ev.rate_per_gib_month.is_none() || rate >= 0);
        assert(
            required_evidence_present
                == (shared_evidence_present
                    && match check {
                        CheckId::TemporaryMigrationBackup => {
                            ev.temporary_migration.is_some() && ev.migration_completed.is_some()
                        }
                        CheckId::ExpiredAmiArchive => ev.archive_expired.is_some(),
                    })
        );
        assert(shared_evidence_present);
        assert(ev.recovery_point_id.is_some());
        assert(ev.kind.is_some());
        assert(ev.scope_id.is_some());
        assert(ev.dependent_resource_present.is_some());
        assert(ev.protection_or_retention_active.is_some());
        assert(ev.rate_per_gib_month.is_none() || rate >= 0);
        assert(shared_evidence_present);
        assert(ev.recovery_point_id.is_some());
        assert(ev.kind.is_some());
        assert(ev.scope_id.is_some());
        assert(ev.dependent_resource_present.is_some());
        assert(ev.protection_or_retention_active.is_some());
        assert(required_evidence_present);
        assert(
            required_evidence_present
                == (shared_evidence_present
                    && match check {
                        CheckId::TemporaryMigrationBackup => {
                            ev.temporary_migration.is_some() && ev.migration_completed.is_some()
                        }
                        CheckId::ExpiredAmiArchive => ev.archive_expired.is_some(),
                    })
        );
        match check {
            CheckId::TemporaryMigrationBackup => {
                assert(ev.temporary_migration.is_some());
                assert(ev.migration_completed.is_some());
            }
            CheckId::ExpiredAmiArchive => assert(ev.archive_expired.is_some()),
        }
    }
    let age_eligible = flux_core::age_meets_threshold(age, age_threshold);
    #[cfg(inventory_verus)]
    proof! {
        assert(age_eligible == flux_core::age_meets_threshold_spec(age, policy.age_threshold_days));
    }
    let signal_eligible = match check {
        CheckId::TemporaryMigrationBackup => flux_core::migration_signals_are_eligible(
            ev.temporary_migration == Some(true),
            ev.migration_completed == Some(true),
        ),
        CheckId::ExpiredAmiArchive => {
            flux_core::archive_expiry_is_eligible(ev.archive_expired == Some(true))
        }
    };
    let kind_eligible = check_kind_matches(check, ev.kind);
    #[cfg(inventory_verus)]
    let eligible = kind_eligible && age_eligible && signal_eligible;
    #[cfg(inventory_verus)]
    proof! {
        assert(policy.kind == required_kind);
        assert(kind_eligible == kind_matches_spec(check, ev.kind));
        assert(kind_eligible == (ev.kind == Some(required_kind)));
        match check {
            CheckId::TemporaryMigrationBackup => {
                assert(signal_eligible == flux_core::migration_signals_are_eligible_spec(
                    ev.temporary_migration == Some(true),
                    ev.migration_completed == Some(true),
                ));
            }
            CheckId::ExpiredAmiArchive => {
                assert(signal_eligible == flux_core::archive_expiry_is_eligible_spec(
                    ev.archive_expired == Some(true),
                ));
            }
        }
    }
    if !kind_eligible {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(TEMPORARY_MIGRATION_POLICY);
            reveal(EXPIRED_AMI_ARCHIVE_POLICY);
            reveal(flux_core::age_meets_threshold_spec);
            reveal(flux_core::lookback_is_sufficient_spec);
            reveal(flux_core::migration_signals_are_eligible_spec);
            reveal(flux_core::archive_expiry_is_eligible_spec);
            assert(required_evidence_present);
            assert(sufficient_lookback);
            assert(ev.age_days == Some(age));
            assert(ev.stored_gib == Some(gib));
            assert(ev.observed_days == Some(days));
            assert(!kind_eligible);
            assert(classify_spec(check, ev, _threshold, lookback) == Classification::NotEligible) by {
                reveal(classify_spec);
            }
        }
        return Classification::NotEligible;
    }
    if !age_eligible {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(TEMPORARY_MIGRATION_POLICY);
            reveal(EXPIRED_AMI_ARCHIVE_POLICY);
            reveal(flux_core::age_meets_threshold_spec);
            reveal(flux_core::lookback_is_sufficient_spec);
            reveal(flux_core::migration_signals_are_eligible_spec);
            reveal(flux_core::archive_expiry_is_eligible_spec);
            assert(required_evidence_present);
            assert(sufficient_lookback);
            assert(ev.age_days == Some(age));
            assert(ev.stored_gib == Some(gib));
            assert(ev.observed_days == Some(days));
            assert(kind_eligible);
            assert(policy.age_threshold_days == age_threshold);
            assert(age_eligible == flux_core::age_meets_threshold_spec(age, policy.age_threshold_days));
            assert(!flux_core::age_meets_threshold_spec(age, policy.age_threshold_days));
            assert(classify_spec(check, ev, _threshold, lookback) == Classification::NotEligible);
        }
        return Classification::NotEligible;
    }
    if !signal_eligible {
        #[cfg(inventory_verus)]
        proof! {
            reveal(classify_spec);
            reveal(TEMPORARY_MIGRATION_POLICY);
            reveal(EXPIRED_AMI_ARCHIVE_POLICY);
            reveal(flux_core::age_meets_threshold_spec);
            reveal(flux_core::lookback_is_sufficient_spec);
            reveal(flux_core::migration_signals_are_eligible_spec);
            reveal(flux_core::archive_expiry_is_eligible_spec);
            assert(required_evidence_present);
            assert(sufficient_lookback);
            assert(ev.age_days == Some(age));
            assert(ev.stored_gib == Some(gib));
            assert(ev.observed_days == Some(days));
            assert(kind_eligible);
            assert(age_eligible);
            match check {
                CheckId::TemporaryMigrationBackup => assert(!flux_core::migration_signals_are_eligible_spec(
                    ev.temporary_migration == Some(true),
                    ev.migration_completed == Some(true),
                )),
                CheckId::ExpiredAmiArchive => assert(!flux_core::archive_expiry_is_eligible_spec(
                    ev.archive_expired == Some(true),
                )),
            }
            assert(classify_spec(check, ev, _threshold, lookback) == Classification::NotEligible);
        }
        return Classification::NotEligible;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(ev.kind == Some(required_kind));
        assert(age_eligible == flux_core::age_meets_threshold_spec(age, policy.age_threshold_days));
        assert(signal_eligible);
        assert(eligible == (ev.kind == Some(required_kind)
            && flux_core::age_meets_threshold_spec(age, policy.age_threshold_days)
            && signal_eligible));
    }
    if ev.dependent_resource_present == Some(true) {
        #[cfg(inventory_verus)]
        proof! {
            match check {
                CheckId::TemporaryMigrationBackup => assert(ev.kind == Some(BackupKind::EbsSnapshot)),
                CheckId::ExpiredAmiArchive => assert(ev.kind == Some(BackupKind::AmiArchive)),
            }
            assert(ev.kind == Some(required_kind)) by {
                match check {
                    CheckId::TemporaryMigrationBackup => assert(required_kind == BackupKind::EbsSnapshot),
                    CheckId::ExpiredAmiArchive => assert(required_kind == BackupKind::AmiArchive),
                }
            }
            assert(required_kind == policy.kind);
            assert(ev.kind == Some(policy.kind));
            assert(age_eligible);
            assert(signal_eligible);
            assert(
                classify_spec(check, ev, _threshold, lookback)
                    == Classification::Excluded(ExclusionReason::DependencyPresent)
            ) by {
                reveal(classify_spec);
                reveal(TEMPORARY_MIGRATION_POLICY);
                reveal(EXPIRED_AMI_ARCHIVE_POLICY);
                reveal(flux_core::age_meets_threshold_spec);
                reveal(flux_core::migration_signals_are_eligible_spec);
                reveal(flux_core::archive_expiry_is_eligible_spec);
                assert(required_evidence_present);
                assert(sufficient_lookback);
                assert(ev.age_days == Some(age));
                assert(ev.stored_gib == Some(gib));
                assert(ev.observed_days == Some(days));
                assert(ev.dependent_resource_present == Some(true));
                assert(policy.kind == required_kind);
                assert(policy.age_threshold_days == age_threshold);
                assert(policy.kind == match check {
                    CheckId::TemporaryMigrationBackup => BackupKind::EbsSnapshot,
                    CheckId::ExpiredAmiArchive => BackupKind::AmiArchive,
                });
                assert(policy.age_threshold_days == match check {
                    CheckId::TemporaryMigrationBackup => flux_core::MIGRATION_AGE_THRESHOLD_DAYS,
                    CheckId::ExpiredAmiArchive => flux_core::ARCHIVE_AGE_THRESHOLD_DAYS,
                });
                assert(age_eligible == flux_core::age_meets_threshold_spec(age, policy.age_threshold_days));
                assert(ev.kind == Some(policy.kind) && age_eligible && signal_eligible);
                match check {
                    CheckId::TemporaryMigrationBackup => {
                        assert(required_kind == BackupKind::EbsSnapshot);
                        assert(age_threshold == flux_core::MIGRATION_AGE_THRESHOLD_DAYS);
                        assert(age_eligible == flux_core::age_meets_threshold_spec(age, flux_core::MIGRATION_AGE_THRESHOLD_DAYS));
                        assert(signal_eligible == flux_core::migration_signals_are_eligible_spec(
                            ev.temporary_migration == Some(true),
                            ev.migration_completed == Some(true),
                        ));
                    }
                    CheckId::ExpiredAmiArchive => {
                        assert(required_kind == BackupKind::AmiArchive);
                        assert(age_threshold == flux_core::ARCHIVE_AGE_THRESHOLD_DAYS);
                        assert(age_eligible == flux_core::age_meets_threshold_spec(age, flux_core::ARCHIVE_AGE_THRESHOLD_DAYS));
                        assert(signal_eligible == flux_core::archive_expiry_is_eligible_spec(
                            ev.archive_expired == Some(true),
                        ));
                    }
                }
                assert(ev.kind == Some(required_kind) && age_eligible && signal_eligible);
            }
        }
        return Classification::Excluded(ExclusionReason::DependencyPresent);
    }
    if ev.protection_or_retention_active == Some(true) {
        #[cfg(inventory_verus)]
        proof! {
            assert(ev.kind == Some(policy.kind));
            assert(age_eligible);
            assert(signal_eligible);
            assert(
                classify_spec(check, ev, _threshold, lookback)
                    == Classification::Excluded(ExclusionReason::ProtectionOrRetentionActive)
            ) by {
                reveal(classify_spec);
                reveal(TEMPORARY_MIGRATION_POLICY);
                reveal(EXPIRED_AMI_ARCHIVE_POLICY);
                reveal(flux_core::age_meets_threshold_spec);
                reveal(flux_core::migration_signals_are_eligible_spec);
                reveal(flux_core::archive_expiry_is_eligible_spec);
                assert(required_evidence_present);
                assert(sufficient_lookback);
                assert(ev.age_days == Some(age));
                assert(ev.stored_gib == Some(gib));
                assert(ev.observed_days == Some(days));
                assert(ev.dependent_resource_present == Some(false));
                assert(ev.protection_or_retention_active == Some(true));
                assert(ev.kind == Some(policy.kind) && age_eligible && signal_eligible);
                match check {
                    CheckId::TemporaryMigrationBackup => {
                        assert(policy.kind == BackupKind::EbsSnapshot);
                        assert(policy.age_threshold_days == flux_core::MIGRATION_AGE_THRESHOLD_DAYS);
                        assert(age_eligible == flux_core::age_meets_threshold_spec(age, policy.age_threshold_days));
                        assert(signal_eligible == flux_core::migration_signals_are_eligible_spec(
                            ev.temporary_migration == Some(true),
                            ev.migration_completed == Some(true),
                        ));
                    }
                    CheckId::ExpiredAmiArchive => {
                        assert(policy.kind == BackupKind::AmiArchive);
                        assert(policy.age_threshold_days == flux_core::ARCHIVE_AGE_THRESHOLD_DAYS);
                        assert(age_eligible == flux_core::age_meets_threshold_spec(age, policy.age_threshold_days));
                        assert(signal_eligible == flux_core::archive_expiry_is_eligible_spec(
                            ev.archive_expired == Some(true),
                        ));
                    }
                }
            }
        }
        return Classification::Excluded(ExclusionReason::ProtectionOrRetentionActive);
    }
    let _ = (gib, rate, _threshold);
    Classification::NotAssessed(NotAssessedReason::MissingPrice)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    Match {
        check_id: &'static str,
        resource_key_digest: Option<[u8; 32]>,
        recovery_point_id: u64,
        scope_id: u64,
        outcome: Classification,
    },
    NoMatch {
        check_id: &'static str,
        resource_key_digest: Option<[u8; 32]>,
        recovery_point_id: u64,
        scope_id: u64,
    },
    Unknown {
        check_id: &'static str,
        resource_key_digest: Option<[u8; 32]>,
        recovery_point_id: Option<u64>,
        scope_id: Option<u64>,
        reason: NotAssessedReason,
    },
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub resource_key_digest: Option<[u8; 32]>,
    pub temporary_migration_backup: Finding,
    pub expired_ami_archive: Finding,
}
#[cfg(not(inventory_verus))]
impl Assessment {
    #[must_use]
    pub const fn all(&self) -> [Finding; 2] {
        [self.temporary_migration_backup, self.expired_ami_archive]
    }
}
#[cfg(not(inventory_verus))]
#[must_use]
pub fn assess(ev: BackupEvidence, threshold: i128, lookback: i128) -> Assessment {
    Assessment {
        resource_key_digest: ev.resource_key_digest,
        temporary_migration_backup: assess_one(
            CheckId::TemporaryMigrationBackup,
            &ev,
            threshold,
            lookback,
        ),
        expired_ami_archive: assess_one(CheckId::ExpiredAmiArchive, &ev, threshold, lookback),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectedUnpricedFinding {
    pub finding: crate::evidence::fact::Finding,
    pub reason: NotAssessedReason,
}

#[cfg(not(inventory_verus))]
pub struct UnpricedFindingProjection<'a> {
    pub check: CheckId,
    pub assessment: Finding,
    pub evidence: BackupEvidence,
    pub threshold: i128,
    pub lookback: i128,
    pub resource: &'a inventory_core::inventory::ResourceKey,
    pub evidence_source: &'a [u8],
    pub evidence_reference: crate::evidence::fact::EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
}

#[cfg(not(inventory_verus))]
pub fn project_unpriced_finding(
    input: UnpricedFindingProjection<'_>,
) -> Result<Option<ProjectedUnpricedFinding>, crate::evidence::fact::FactError> {
    let UnpricedFindingProjection {
        check,
        assessment,
        evidence,
        threshold,
        lookback,
        resource,
        evidence_source,
        evidence_reference,
        period,
        observed_at_ms,
    } = input;
    use crate::evidence::fact::{
        AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, Finding as FactFinding,
        ReasonCode,
    };

    if evidence
        .resource_key_digest
        .is_none_or(|digest| digest != *resource.digest().as_bytes())
        || resource.kind.as_str() != "AWS::Backup::RecoveryPoint"
        || evidence
            .recovery_point_id
            .is_none_or(|point| resource.id.as_str().as_bytes() != point.to_string().as_bytes())
        || assess_one(check, &evidence, threshold, lookback) != assessment
        || !matches!(
            assessment,
            Finding::Unknown {
                check_id,
                recovery_point_id: Some(_),
                scope_id: Some(_),
                reason: NotAssessedReason::MissingPrice,
                ..
            } if check_id == check.as_str()
        )
    {
        return Ok(None);
    }
    let Some(scope_id) = evidence.scope_id else {
        return Ok(None);
    };
    let scope = scope_id.to_string();
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: CoverageClass::Fresh,
        reason_code: ReasonCode::None,
        observed_at_ms,
        confidence_permille: crate::evidence::fact::MAX_CONFIDENCE_PERMILLE,
        amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
    })?;
    let subject = resource.id.as_str().as_bytes();
    let finding = FactFinding::new(&crate::evidence::fact::FindingInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: subject,
        evidence_source,
        evidence_reference,
        period,
        envelope,
    })?;
    Ok(Some(ProjectedUnpricedFinding {
        finding,
        reason: NotAssessedReason::MissingPrice,
    }))
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn consume_subjects(
    rows: &[BackupEvidence],
    threshold: i128,
    lookback: i128,
) -> Vec<Assessment> {
    let mut unique = std::collections::BTreeMap::<
        (Option<[u8; 32]>, Option<u64>, Option<u64>),
        (BackupEvidence, bool),
    >::new();
    for row in rows {
        unique
            .entry((row.resource_key_digest, row.recovery_point_id, row.scope_id))
            .and_modify(|(prior, conflict)| {
                if *prior != *row {
                    *conflict = true;
                }
            })
            .or_insert((*row, false));
    }
    unique
        .into_iter()
        .map(
            |((resource_key_digest, recovery_point_id, scope_id), (ev, conflict))| {
                if conflict {
                    Assessment {
                        resource_key_digest,
                        temporary_migration_backup: Finding::Unknown {
                            check_id: CheckId::TemporaryMigrationBackup.as_str(),
                            resource_key_digest,
                            recovery_point_id,
                            scope_id,
                            reason: NotAssessedReason::ConflictingEvidence,
                        },
                        expired_ami_archive: Finding::Unknown {
                            check_id: CheckId::ExpiredAmiArchive.as_str(),
                            resource_key_digest,
                            recovery_point_id,
                            scope_id,
                            reason: NotAssessedReason::ConflictingEvidence,
                        },
                    }
                } else {
                    assess(ev, threshold, lookback)
                }
            },
        )
        .collect()
}
#[cfg(not(inventory_verus))]
fn assess_one(check: CheckId, ev: &BackupEvidence, threshold: i128, lookback: i128) -> Finding {
    let outcome = classify(check, *ev, threshold, lookback);
    let (Some(point), Some(scope)) = (ev.recovery_point_id, ev.scope_id) else {
        return Finding::Unknown {
            check_id: check.as_str(),
            resource_key_digest: ev.resource_key_digest,
            recovery_point_id: ev.recovery_point_id,
            scope_id: ev.scope_id,
            reason: NotAssessedReason::MissingEvidence,
        };
    };
    match outcome {
        Classification::NotEligible => Finding::NoMatch {
            check_id: check.as_str(),
            resource_key_digest: ev.resource_key_digest,
            recovery_point_id: point,
            scope_id: scope,
        },
        Classification::NotAssessed(reason) => Finding::Unknown {
            check_id: check.as_str(),
            resource_key_digest: ev.resource_key_digest,
            recovery_point_id: Some(point),
            scope_id: Some(scope),
            reason,
        },
        other @ (Classification::Priced { .. }
        | Classification::BelowThreshold { .. }
        | Classification::Excluded(_)) => Finding::Match {
            check_id: check.as_str(),
            resource_key_digest: ev.resource_key_digest,
            recovery_point_id: point,
            scope_id: scope,
            outcome: other,
        },
    }
}
#[cfg(not(inventory_verus))]
#[must_use]
pub fn priced_component(finding: &Finding) -> Option<i128> {
    match finding {
        Finding::Match {
            outcome: Classification::Priced { monthly_savings },
            ..
        } => Some(*monthly_savings),
        Finding::Match { .. } | Finding::NoMatch { .. } | Finding::Unknown { .. } => None,
    }
}

#[cfg(not(inventory_verus))]
fn priced_from_evidence(
    check: CheckId,
    ev: &BackupEvidence,
    threshold: i128,
    lookback: i128,
) -> Option<i128> {
    match classify(check, *ev, threshold, lookback) {
        Classification::Priced { monthly_savings } => Some(monthly_savings),
        Classification::BelowThreshold { .. }
        | Classification::Excluded(_)
        | Classification::NotAssessed(_)
        | Classification::NotEligible => None,
    }
}

#[cfg(not(inventory_verus))]
pub struct BackupPricingContext<'a> {
    pub check: CheckId,
    pub evidence: BackupEvidence,
    pub threshold: i128,
    pub lookback: i128,
    pub currency: &'a str,
    pub period: crate::report::csv::savings::BillingPeriod,
}

#[cfg(not(inventory_verus))]
pub fn priced_recommendation<'a>(
    pricing: BackupPricingContext<'a>,
    finding_view: crate::evidence::view::FindingView<'a>,
    amount_out: &'a mut String,
) -> Result<
    Option<crate::report::csv::savings::SavingsRecommendationInput<'a>>,
    crate::report::csv::savings::SavingsInputError,
> {
    let BackupPricingContext {
        check,
        evidence: ev,
        threshold,
        lookback,
        currency,
        period,
    } = pricing;
    use crate::evidence::fact::{AmountBasis, NextAction};
    use crate::report::csv::savings::BillingPeriod;
    use crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES;

    amount_out.clear();
    let finding = finding_view.finding();
    let evidence = finding.selected_provenance().observation();
    if finding.rule_id() != check.as_str().as_bytes()
        || finding_view.next_action() != NextAction::Assess
        || evidence.next_action() != NextAction::Assess
    {
        return Ok(None);
    }
    let (Some(point), Some(scope_id)) = (ev.recovery_point_id, ev.scope_id) else {
        return Ok(None);
    };
    let resource = finding_view.resource();
    let expected_point = point.to_string();
    if resource.id.as_str().as_bytes() != expected_point.as_bytes()
        || resource.kind.as_str() != "AWS::Backup::RecoveryPoint"
    {
        return Ok(None);
    }
    let expected_subject = resource.id.as_str().as_bytes();
    if finding.subject_key() != expected_subject {
        return Ok(None);
    }
    let expected_scope = scope_id.to_string();
    let context = finding.selected_context();
    let crate::evidence::fact::ResourceScope::Known(scope) = context.scope() else {
        return Ok(None);
    };
    if scope.as_bytes() != expected_scope.as_bytes() {
        return Ok(None);
    }
    let Some(amount) = priced_from_evidence(check, &ev, threshold, lookback) else {
        return Ok(None);
    };
    crate::report::csv::savings::CurrencyCode::new(currency)?;
    if currency != "USD" || period != BillingPeriod::Monthly {
        return Ok(None);
    }
    let Some(usd_micros) = u64::try_from(amount)
        .ok()
        .and_then(|value| value.checked_mul(10_000))
    else {
        return Ok(None);
    };
    let expected_basis = AmountBasis::Gross { usd_micros };
    if finding_view.amount_basis() != expected_basis || evidence.amount_basis() != expected_basis {
        return Ok(None);
    }
    let dollars = amount / 100;
    let cents = amount % 100;
    use std::fmt::Write as _;
    let mut remaining_dollars = dollars;
    let mut dollar_digits: usize = 1;
    for _ in 0..u64::BITS {
        if remaining_dollars < 10 {
            break;
        }
        remaining_dollars /= 10;
        dollar_digits = dollar_digits.saturating_add(1);
    }
    let rendered_len = dollar_digits.saturating_add(3);
    if rendered_len > MAX_SAVINGS_AMOUNT_BYTES {
        return Ok(None);
    }
    if amount_out.try_reserve(rendered_len).is_err() {
        return Ok(None);
    }
    write!(amount_out, "{dollars}.{cents:02}")
        .map_err(|_| crate::report::csv::savings::SavingsInputError::InvalidAmount)?;
    crate::report::csv::savings::SavingsRecommendationInput::new(
        finding_view,
        Some(amount_out.as_str()),
        currency,
        period,
    )
    .map(Some)
}

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum BatchSavingsError {
    #[error(transparent)]
    Input(#[from] crate::report::csv::savings::SavingsInputError),
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
    #[error("unable to allocate backup savings CSV output")]
    Allocation,
}

#[cfg(not(inventory_verus))]
pub fn consume_savings_csv<'a>(
    rows: &[BackupEvidence],
    view: &crate::evidence::view::AssessmentView<'a>,
    safe_report: &crate::report::redaction::ShareSafeReport<'a>,
    threshold: i128,
    lookback: i128,
    currency: &'a str,
) -> Result<String, BatchSavingsError> {
    use crate::report::csv::savings::{
        BillingPeriod, SavingsRecommendationInput, encode_savings_csv,
    };

    let input = BackupSavingsInput {
        rows,
        view,
        threshold,
        lookback,
        currency,
    };
    let mut priced = Vec::new();
    for assessment in consume_subjects(rows, threshold, lookback) {
        for finding in assessment.all() {
            collect_priced_finding(finding, &input, &mut priced)?;
        }
    }
    let recommendations = priced
        .iter()
        .map(|(finding, amount)| {
            SavingsRecommendationInput::new(
                *finding,
                Some(amount),
                currency,
                BillingPeriod::Monthly,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(encode_savings_csv(view, safe_report, &recommendations)?)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
struct BackupSavingsInput<'data, 'input> {
    rows: &'input [BackupEvidence],
    view: &'input crate::evidence::view::AssessmentView<'data>,
    threshold: i128,
    lookback: i128,
    currency: &'input str,
}

#[cfg(not(inventory_verus))]
fn collect_priced_finding<'data>(
    finding: Finding,
    input: &BackupSavingsInput<'data, '_>,
    priced: &mut Vec<(crate::evidence::view::FindingView<'data>, String)>,
) -> Result<(), BatchSavingsError> {
    use crate::report::csv::savings::BillingPeriod;
    let BackupSavingsInput {
        rows,
        view,
        threshold,
        lookback,
        currency,
    } = *input;
    let Finding::Match {
        check_id,
        resource_key_digest: Some(resource_key_digest),
        recovery_point_id,
        ..
    } = finding
    else {
        return Ok(());
    };
    if priced_component(&finding).is_none() {
        return Ok(());
    }
    let Finding::Match { scope_id, .. } = finding else {
        return Ok(());
    };
    let Some(evidence) = rows.iter().copied().find(|row| {
        row.resource_key_digest == Some(resource_key_digest)
            && row.recovery_point_id == Some(recovery_point_id)
            && row.scope_id == Some(scope_id)
    }) else {
        return Ok(());
    };
    let point_text = recovery_point_id.to_string();
    let scope_text = scope_id.to_string();
    let mut candidates = view.findings().filter(|candidate| {
        let resource = candidate.resource();
        let next_finding = candidate.finding();
        next_finding.rule_id() == check_id.as_bytes()
            && resource.digest().as_bytes() == &resource_key_digest
            && resource.id.as_str().as_bytes() == point_text.as_bytes()
            && resource.kind.as_str() == "AWS::Backup::RecoveryPoint"
            && next_finding.subject_key() == resource.id.as_str().as_bytes()
            && next_finding.envelope().coverage_class()
                == crate::evidence::fact::CoverageClass::Fresh
            && matches!(next_finding.selected_context().scope(),
                crate::evidence::fact::ResourceScope::Known(scope)
                    if scope.as_bytes() == scope_text.as_bytes())
    });
    let Some(finding_view) = candidates.next() else {
        return Ok(());
    };
    if candidates.next().is_some() {
        return Ok(());
    }
    let check = match check_id {
        id if id == CheckId::TemporaryMigrationBackup.as_str() => CheckId::TemporaryMigrationBackup,
        id if id == CheckId::ExpiredAmiArchive.as_str() => CheckId::ExpiredAmiArchive,
        _ => return Ok(()),
    };
    let mut amount = String::new();
    if priced_recommendation(
        BackupPricingContext {
            check,
            evidence,
            threshold,
            lookback,
            currency,
            period: BillingPeriod::Monthly,
        },
        finding_view,
        &mut amount,
    )?
    .is_some()
    {
        priced.push((finding_view, amount));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    const THRESHOLD: i128 = 100;
    const LOOKBACK: i128 = 30;
    fn migration(id: u64) -> BackupEvidence {
        BackupEvidence {
            resource_key_digest: None,
            recovery_point_id: Some(id),
            kind: Some(BackupKind::EbsSnapshot),
            scope_id: Some(7),
            temporary_migration: Some(true),
            migration_completed: Some(true),
            archive_expired: Some(false),
            dependent_resource_present: Some(false),
            protection_or_retention_active: Some(false),
            age_days: Some(31),
            stored_gib: Some(500),
            observed_days: Some(45),
            rate_per_gib_month: Some(25),
        }
    }
    fn archive(id: u64) -> BackupEvidence {
        BackupEvidence {
            recovery_point_id: Some(id),
            kind: Some(BackupKind::AmiArchive),
            temporary_migration: Some(false),
            migration_completed: Some(false),
            archive_expired: Some(true),
            age_days: Some(31),
            ..migration(id)
        }
    }
    #[test]
    fn policy_table_has_distinct_sources_ids_units_and_thresholds() {
        assert_eq!(POLICIES.len(), CheckId::ALL.len());
        assert_eq!(
            POLICIES.iter().map(|p| p.id.as_str()).collect::<Vec<_>>(),
            CheckId::ALL.map(|id| id.as_str())
        );
        assert_eq!(
            TEMPORARY_MIGRATION_POLICY.id,
            CheckId::TemporaryMigrationBackup
        );
        assert_eq!(EXPIRED_AMI_ARCHIVE_POLICY.id, CheckId::ExpiredAmiArchive);
        assert!(POLICIES.iter().all(|p| {
            p.unit == "unpriced: missing typed USD/GiB-month price source"
                && p.lookback_days == LOOKBACK
                && p.age_threshold_days > 0
                && !p.aws_source.is_empty()
                && !p.evidence_signal.is_empty()
                && !p.exclusions.is_empty()
                && !p.remediation.is_empty()
        }));
    }
    #[test]
    fn backup_rates_without_authoritative_price_binding_remain_unpriced() {
        for (check, evidence) in [
            (CheckId::TemporaryMigrationBackup, migration(1)),
            (CheckId::ExpiredAmiArchive, archive(2)),
        ] {
            let finding = match check {
                CheckId::TemporaryMigrationBackup => {
                    assess(evidence, THRESHOLD, LOOKBACK).temporary_migration_backup
                }
                CheckId::ExpiredAmiArchive => {
                    assess(evidence, THRESHOLD, LOOKBACK).expired_ami_archive
                }
            };
            assert!(matches!(
                finding,
                Finding::Unknown {
                    reason: NotAssessedReason::MissingPrice,
                    ..
                }
            ));
            assert_eq!(priced_component(&finding), None);
        }
    }
    #[test]
    fn near_misses_are_not_matched() {
        let mut e = migration(3);
        e.temporary_migration = Some(false);
        assert!(matches!(
            assess(e, THRESHOLD, LOOKBACK).temporary_migration_backup,
            Finding::NoMatch { .. }
        ));
        let mut next_e = migration(30);
        next_e.migration_completed = Some(false);
        assert!(matches!(
            assess(next_e, THRESHOLD, LOOKBACK).temporary_migration_backup,
            Finding::NoMatch { .. }
        ));
        let mut a = archive(4);
        a.archive_expired = Some(false);
        assert!(matches!(
            assess(a, THRESHOLD, LOOKBACK).expired_ami_archive,
            Finding::NoMatch { .. }
        ));
    }
    #[test]
    fn policy_specific_missing_signal_is_unknown_and_unpriced() {
        let mut migration = migration(41);
        migration.migration_completed = None;
        assert!(matches!(
            assess(migration, THRESHOLD, LOOKBACK).temporary_migration_backup,
            Finding::Unknown {
                reason: NotAssessedReason::MissingEvidence,
                ..
            }
        ));
        assert!(matches!(
            assess(migration, THRESHOLD, LOOKBACK).expired_ami_archive,
            Finding::NoMatch { .. }
        ));
        let mut archive = archive(42);
        archive.archive_expired = None;
        assert!(matches!(
            assess(archive, THRESHOLD, LOOKBACK).expired_ami_archive,
            Finding::Unknown {
                reason: NotAssessedReason::MissingEvidence,
                ..
            }
        ));
        assert!(matches!(
            assess(archive, THRESHOLD, LOOKBACK).temporary_migration_backup,
            Finding::NoMatch { .. }
        ));
    }
    #[test]
    fn missing_interval_or_dependency_scope_is_unknown_and_unpriced() {
        let mutations: [fn(&mut BackupEvidence); 6] = [
            |ev| ev.recovery_point_id = None,
            |ev| ev.observed_days = None,
            |ev| ev.scope_id = None,
            |ev| ev.dependent_resource_present = None,
            |ev| ev.stored_gib = None,
            |ev| ev.rate_per_gib_month = None,
        ];
        for (check, valid) in [
            (CheckId::TemporaryMigrationBackup, migration(5)),
            (CheckId::ExpiredAmiArchive, archive(5)),
        ] {
            for mutate in mutations {
                let mut ev = valid;
                mutate(&mut ev);
                let results = consume_subjects(&[ev], THRESHOLD, LOOKBACK);
                assert_eq!(results.len(), 1);
                let assessment = results
                    .first()
                    .expect("consume_subjects retains a result for a subject without identity");
                let finding = match check {
                    CheckId::TemporaryMigrationBackup => assessment.temporary_migration_backup,
                    CheckId::ExpiredAmiArchive => assessment.expired_ami_archive,
                };
                let expected_reason = if ev.rate_per_gib_month.is_none()
                    && ev.recovery_point_id.is_some()
                    && ev.kind.is_some()
                    && ev.scope_id.is_some()
                    && ev.dependent_resource_present.is_some()
                    && ev.protection_or_retention_active.is_some()
                    && ev.age_days.is_some()
                    && ev.stored_gib.is_some()
                    && ev.observed_days.is_some()
                {
                    NotAssessedReason::MissingPrice
                } else {
                    NotAssessedReason::MissingEvidence
                };
                assert!(matches!(finding, Finding::Unknown {
                    check_id,
                    recovery_point_id,
                    scope_id,
                    reason,
                    ..
                } if check_id == check.as_str()
                    && recovery_point_id == ev.recovery_point_id
                    && scope_id == ev.scope_id
                    && reason == expected_reason));
                assert_eq!(priced_component(&finding), None);
            }
        }
    }
    #[test]
    fn policy_lookback_cannot_be_weakened_by_caller() {
        let mut ev = archive(43);
        ev.observed_days = Some(29);
        assert!(matches!(
            classify(CheckId::ExpiredAmiArchive, ev, THRESHOLD, 0),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        ));
    }
    #[test]
    fn bare_foreign_currency_metadata_does_not_create_price_authority() {
        for (check, evidence) in [
            (CheckId::TemporaryMigrationBackup, migration(45)),
            (CheckId::ExpiredAmiArchive, archive(46)),
        ] {
            let finding = match check {
                CheckId::TemporaryMigrationBackup => {
                    assess(evidence, THRESHOLD, LOOKBACK).temporary_migration_backup
                }
                CheckId::ExpiredAmiArchive => {
                    assess(evidence, THRESHOLD, LOOKBACK).expired_ami_archive
                }
            };
            assert!(matches!(
                finding,
                Finding::Unknown {
                    reason: NotAssessedReason::MissingPrice,
                    ..
                }
            ));
            assert_eq!(priced_component(&finding), None);
        }
    }
    #[test]
    fn negative_rate_is_invalid() {
        let mut ev = archive(44);
        ev.rate_per_gib_month = Some(-1);
        assert!(matches!(
            classify(CheckId::ExpiredAmiArchive, ev, THRESHOLD, LOOKBACK),
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        ));
    }
    #[test]
    fn dependent_resource_prevents_priced_cleanup_advice() {
        let mut e = archive(7);
        e.dependent_resource_present = Some(true);
        let f = assess(e, THRESHOLD, LOOKBACK).expired_ami_archive;
        assert!(matches!(
            f,
            Finding::Match {
                outcome: Classification::Excluded(ExclusionReason::DependencyPresent),
                ..
            }
        ));
        assert_eq!(priced_component(&f), None);
    }
    #[test]
    fn active_retention_or_protection_prevents_pricing() {
        for (check, mut ev) in [
            (CheckId::TemporaryMigrationBackup, migration(70)),
            (CheckId::ExpiredAmiArchive, archive(70)),
        ] {
            ev.protection_or_retention_active = Some(true);
            let results = consume_subjects(&[ev], THRESHOLD, LOOKBACK);
            assert_eq!(results.len(), 1);
            let assessment = results
                .first()
                .expect("active protection retains its subject");
            let finding = match check {
                CheckId::TemporaryMigrationBackup => assessment.temporary_migration_backup,
                CheckId::ExpiredAmiArchive => assessment.expired_ami_archive,
            };
            assert!(matches!(
                finding,
                Finding::Match {
                    outcome: Classification::Excluded(ExclusionReason::ProtectionOrRetentionActive),
                    ..
                }
            ));
            assert_eq!(priced_component(&finding), None);
        }
    }
    #[test]
    fn missing_retention_or_protection_evidence_is_unknown() {
        let mut e = archive(71);
        e.protection_or_retention_active = None;
        assert_eq!(
            classify(CheckId::ExpiredAmiArchive, e, THRESHOLD, LOOKBACK),
            Classification::NotAssessed(NotAssessedReason::MissingEvidence)
        );
    }
    #[test]
    fn age_thresholds_and_invalid_values() {
        for (check, valid) in [
            (CheckId::TemporaryMigrationBackup, migration(8)),
            (CheckId::ExpiredAmiArchive, archive(8)),
        ] {
            let policy = match check {
                CheckId::TemporaryMigrationBackup => TEMPORARY_MIGRATION_POLICY,
                CheckId::ExpiredAmiArchive => EXPIRED_AMI_ARCHIVE_POLICY,
            };
            let mut candidate_amount = valid;
            candidate_amount.stored_gib = Some(4);
            candidate_amount.rate_per_gib_month = Some(25);
            assert_eq!(
                classify(check, candidate_amount, THRESHOLD, LOOKBACK),
                Classification::NotAssessed(NotAssessedReason::MissingPrice)
            );
            let mut high_candidate_rate = valid;
            high_candidate_rate.stored_gib = Some(1);
            high_candidate_rate.rate_per_gib_month = Some(100_001);
            assert_eq!(
                classify(check, high_candidate_rate, THRESHOLD, LOOKBACK),
                Classification::NotAssessed(NotAssessedReason::MissingPrice)
            );
            let mut at_age_threshold = valid;
            at_age_threshold.age_days = Some(policy.age_threshold_days);
            assert_eq!(
                classify(check, at_age_threshold, THRESHOLD, LOOKBACK),
                Classification::NotAssessed(NotAssessedReason::MissingPrice)
            );
            let mut below_age_threshold = valid;
            below_age_threshold.age_days = Some(policy.age_threshold_days - 1);
            assert_eq!(
                classify(check, below_age_threshold, THRESHOLD, LOOKBACK),
                Classification::NotEligible
            );
        }
        let mut e = archive(8);
        e.stored_gib = Some(i128::MAX);
        e.rate_per_gib_month = Some(2);
        assert_eq!(
            classify(CheckId::ExpiredAmiArchive, e, 1, LOOKBACK),
            Classification::NotAssessed(NotAssessedReason::MissingPrice)
        );
        e = migration(9);
        e.stored_gib = Some(i128::MAX);
        e.rate_per_gib_month = Some(2);
        assert_eq!(
            classify(CheckId::TemporaryMigrationBackup, e, 1, LOOKBACK),
            Classification::NotAssessed(NotAssessedReason::MissingPrice)
        );
        assert!(matches!(
            assess(e, 1, LOOKBACK).temporary_migration_backup,
            Finding::Unknown {
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        ));
    }
    #[test]
    fn duplicate_input_yields_one_stable_result_per_id() {
        for (check, ev) in [
            (CheckId::TemporaryMigrationBackup, migration(9)),
            (CheckId::ExpiredAmiArchive, archive(9)),
        ] {
            let results = consume_subjects(&[ev, ev], THRESHOLD, LOOKBACK);
            assert_eq!(results, consume_subjects(&[ev, ev], THRESHOLD, LOOKBACK));
            assert_eq!(results.len(), 1);
            let assessment = results
                .first()
                .expect("duplicate subject must retain one assessment");
            let finding = match check {
                CheckId::TemporaryMigrationBackup => assessment.temporary_migration_backup,
                CheckId::ExpiredAmiArchive => assessment.expired_ami_archive,
            };
            assert_eq!(priced_component(&finding), None);
            assert!(matches!(
                finding,
                Finding::Unknown {
                    reason: NotAssessedReason::MissingPrice,
                    ..
                }
            ));
            assert_eq!(
                assessment
                    .all()
                    .iter()
                    .filter(|item_finding| priced_component(item_finding).is_some())
                    .count(),
                0
            );
        }
    }
    #[test]
    fn missing_price_preserves_subject_identity_and_recovers() {
        for (check, mut evidence) in [
            (CheckId::TemporaryMigrationBackup, migration(91)),
            (CheckId::ExpiredAmiArchive, archive(92)),
        ] {
            evidence.rate_per_gib_month = None;
            let result = assess(evidence, THRESHOLD, LOOKBACK);
            let finding = match check {
                CheckId::TemporaryMigrationBackup => result.temporary_migration_backup,
                CheckId::ExpiredAmiArchive => result.expired_ami_archive,
            };
            assert!(matches!(finding, Finding::Unknown {
                check_id,
                recovery_point_id: Some(point),
                scope_id: Some(scope),
                reason: NotAssessedReason::MissingPrice,
                ..
            } if check_id == check.as_str() && point == evidence.recovery_point_id.unwrap_or_default()
                && scope == evidence.scope_id.unwrap_or_default()));
            assert_eq!(priced_component(&finding), None);
            let recovered = assess(evidence_with_price(evidence), THRESHOLD, LOOKBACK);
            let recovered_finding = match check {
                CheckId::TemporaryMigrationBackup => recovered.temporary_migration_backup,
                CheckId::ExpiredAmiArchive => recovered.expired_ami_archive,
            };
            assert_eq!(priced_component(&recovered_finding), None);
            assert!(matches!(
                recovered_finding,
                Finding::Unknown {
                    reason: NotAssessedReason::MissingPrice,
                    ..
                }
            ));
        }
    }

    fn evidence_with_price(mut evidence: BackupEvidence) -> BackupEvidence {
        evidence.rate_per_gib_month = Some(25);
        evidence
    }

    #[test]
    fn conflicting_rows_fail_closed_and_preserve_group_identity() {
        for (first, second, expected_point, expected_scope) in [
            (
                archive(93),
                BackupEvidence {
                    stored_gib: Some(499),
                    ..archive(93)
                },
                Some(93),
                Some(7),
            ),
            (
                BackupEvidence {
                    recovery_point_id: None,
                    ..archive(94)
                },
                BackupEvidence {
                    recovery_point_id: None,
                    stored_gib: Some(499),
                    ..archive(94)
                },
                None,
                Some(7),
            ),
            (
                BackupEvidence {
                    scope_id: None,
                    ..archive(95)
                },
                BackupEvidence {
                    scope_id: None,
                    stored_gib: Some(499),
                    ..archive(95)
                },
                Some(95),
                None,
            ),
        ] {
            let results = consume_subjects(&[first, second], THRESHOLD, LOOKBACK);
            assert_eq!(results.len(), 1);
            let assessment = results
                .first()
                .expect("conflicting subject must retain one assessment");
            for finding in assessment.all() {
                assert!(matches!(finding, Finding::Unknown {
                    recovery_point_id,
                    scope_id,
                    reason: NotAssessedReason::ConflictingEvidence,
                    ..
                } if recovery_point_id == expected_point && scope_id == expected_scope));
                assert_eq!(priced_component(&finding), None);
            }
        }
    }

    #[test]
    fn same_recovery_point_id_in_distinct_scopes_is_independent() {
        let mut scope_seven = archive(80);
        scope_seven.scope_id = Some(7);
        let mut scope_eight = archive(80);
        scope_eight.scope_id = Some(8);
        let results = consume_subjects(&[scope_seven, scope_eight], THRESHOLD, LOOKBACK);
        assert_eq!(results.len(), 2);
        assert!(results.iter().all(|a| {
            matches!(
                a.expired_ami_archive,
                Finding::Unknown {
                    reason: NotAssessedReason::MissingPrice,
                    ..
                }
            )
        }));
        assert!(results.iter().any(|assessment| matches!(
            assessment.expired_ami_archive,
            Finding::Unknown {
                scope_id: Some(7),
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        )));
        assert!(results.iter().any(|assessment| matches!(
            assessment.expired_ami_archive,
            Finding::Unknown {
                scope_id: Some(8),
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        )));
    }
    #[test]
    fn insufficient_interval_and_age_are_not_eligible_or_zero() {
        let mut e = migration(10);
        e.observed_days = Some(29);
        assert!(matches!(
            classify(CheckId::TemporaryMigrationBackup, e, THRESHOLD, LOOKBACK),
            Classification::NotAssessed(NotAssessedReason::InsufficientLookback)
        ));
        e = migration(11);
        e.age_days = Some(29);
        assert_eq!(
            classify(CheckId::TemporaryMigrationBackup, e, THRESHOLD, LOOKBACK),
            Classification::NotEligible
        );
    }
}
