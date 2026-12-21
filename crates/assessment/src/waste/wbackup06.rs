//! Table-driven AWS Backup waste policies for temporary migration backups and
//! expired AMI archives. Classification is pure; missing evidence remains
//! unknown, and neither policy has a typed authoritative price source yet.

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
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::TemporaryMigrationBackup => "wbackup06.temporary_migration_backup",
            Self::ExpiredAmiArchive => "wbackup06.expired_ami_archive",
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
    pub recovery_point_id: Option<u64>,
    pub kind: Option<BackupKind>,
    pub scope_id: Option<u64>,
    /// Proven migration-purpose tag or migration-plan association.
    pub temporary_migration: Option<bool>,
    /// Proven migration-complete signal from the migration plan/deployment.
    pub migration_completed: Option<bool>,
    /// Proven archive lifecycle/expiry signal from the AMI archive source.
    pub archive_expired: Option<bool>,
    /// Whether a live dependent resource still references the recovery point.
    pub dependent_resource_present: Option<bool>,
    /// Whether retention, legal hold or archive protection prevents deletion.
    pub protection_or_retention_active: Option<bool>,
    /// Age of this recovery point in days.
    pub age_days: Option<i128>,
    /// Stored size in GiB from the AWS source.
    pub stored_gib: Option<i128>,
    /// Continuous observation interval in days.
    pub observed_days: Option<i128>,
    /// Candidate rate in minor currency units per GiB-month; no Backup source
    /// binding establishes it as authoritative for pricing.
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

/// Policy metadata exposed as a fixed, stable table. Threshold is minimum
/// evidence age; backup quantities remain unpriced without a typed rate binding.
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
macro_rules! backup_policy_table {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

backup_policy_table! {
    const TEMPORARY_MIGRATION_POLICY: Policy = Policy {
        id: CheckId::TemporaryMigrationBackup,
        kind: BackupKind::EbsSnapshot,
        aws_source: "EC2 EBS snapshots and migration-purpose tag/plan",
        unit: "unpriced: missing typed USD/GiB-month price source",
        age_threshold_days: flux_core::MIGRATION_AGE_THRESHOLD_DAYS,
        lookback_days: flux_core::POLICY_LOOKBACK_DAYS,
        evidence_signal: "migration-purpose=true, migration-completed=true, age >= 30 days",
        exclusions: "live dependency; incomplete or unknown migration status",
        remediation: "verify migration completion, then review snapshot for deletion",
    };
    const EXPIRED_AMI_ARCHIVE_POLICY: Policy = Policy {
        id: CheckId::ExpiredAmiArchive,
        kind: BackupKind::AmiArchive,
        aws_source: "EC2 archived AMI lifecycle and associated EBS snapshot size",
        unit: "unpriced: missing typed USD/GiB-month price source",
        age_threshold_days: flux_core::ARCHIVE_AGE_THRESHOLD_DAYS,
        lookback_days: flux_core::POLICY_LOOKBACK_DAYS,
        evidence_signal: "archive-expired=true and age >= 90 days",
        exclusions: "live dependency; retention, legal hold or protection active",
        remediation: "verify recovery and dependency scope, then review archived AMI for deletion",
    };
    pub const POLICIES: [Policy; 2] = [
        TEMPORARY_MIGRATION_POLICY,
        EXPIRED_AMI_ARCHIVE_POLICY,
    ];
}

#[cfg(inventory_verus)]
verus! {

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
            let rate = match ev.rate_per_gib_month { Some(value) => value, None => 0 };
            if age < 0 || gib < 0 || days < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if rate < 0 {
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
                    let eligible = ev.kind == Some(policy.kind)         && flux_core::age_meets_threshold(age, policy.age_threshold_days) && match check {
                        CheckId::TemporaryMigrationBackup => ev.temporary_migration == Some(true) && ev.migration_completed == Some(true),
                        CheckId::ExpiredAmiArchive => ev.archive_expired == Some(true),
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, _threshold, lookback)))]
pub fn classify(
    check: CheckId,
    ev: BackupEvidence,
    _threshold: i128,
    lookback: i128,
) -> Classification {
    let shared_evidence_present = ev.recovery_point_id.is_some()
        && ev.kind.is_some()
        && ev.scope_id.is_some()
        && ev.dependent_resource_present.is_some()
        && ev.protection_or_retention_active.is_some()
        && ev.age_days.is_some()
        && ev.stored_gib.is_some()
        && ev.observed_days.is_some();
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
    if !required_evidence_present {
        return Classification::NotAssessed(NotAssessedReason::MissingEvidence);
    }
    let age = match ev.age_days {
        Some(value) => value,
        None => 0,
    };
    let gib = match ev.stored_gib {
        Some(value) => value,
        None => 0,
    };
    let days = match ev.observed_days {
        Some(value) => value,
        None => 0,
    };
    let rate = match ev.rate_per_gib_month {
        Some(value) => value,
        None => 0,
    };
    if !flux_core::quantities_are_admissible(age, gib, days) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !flux_core::rate_is_admissible(rate) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRate);
    }
    let policy = match check {
        CheckId::TemporaryMigrationBackup => TEMPORARY_MIGRATION_POLICY,
        CheckId::ExpiredAmiArchive => EXPIRED_AMI_ARCHIVE_POLICY,
    };
    if !flux_core::lookback_is_sufficient(days, lookback, policy.lookback_days) {
        return Classification::NotAssessed(NotAssessedReason::InsufficientLookback);
    }
    let eligible = ev.kind == Some(policy.kind)
        && flux_core::age_meets_threshold(age, policy.age_threshold_days)
        && match check {
            CheckId::TemporaryMigrationBackup => flux_core::migration_signals_are_eligible(
                ev.temporary_migration == Some(true),
                ev.migration_completed == Some(true),
            ),
            CheckId::ExpiredAmiArchive => {
                flux_core::archive_expiry_is_eligible(ev.archive_expired == Some(true))
            }
        };
    if !eligible {
        return Classification::NotEligible;
    }
    if ev.dependent_resource_present == Some(true) {
        return Classification::Excluded(ExclusionReason::DependencyPresent);
    }
    if ev.protection_or_retention_active == Some(true) {
        return Classification::Excluded(ExclusionReason::ProtectionOrRetentionActive);
    }
    // Neither the candidate quantity nor its rate has a typed AWS price binding.
    let _ = (gib, rate, _threshold);
    Classification::NotAssessed(NotAssessedReason::MissingPrice)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finding {
    Match {
        check_id: &'static str,
        recovery_point_id: u64,
        scope_id: u64,
        outcome: Classification,
    },
    NoMatch {
        check_id: &'static str,
        recovery_point_id: u64,
        scope_id: u64,
    },
    Unknown {
        check_id: &'static str,
        recovery_point_id: Option<u64>,
        scope_id: Option<u64>,
        reason: NotAssessedReason,
    },
}
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub temporary_migration_backup: Finding,
    pub expired_ami_archive: Finding,
}
#[cfg(not(inventory_verus))]
impl Assessment {
    pub const fn all(&self) -> [Finding; 2] {
        [self.temporary_migration_backup, self.expired_ami_archive]
    }
}
#[cfg(not(inventory_verus))]
pub fn assess(ev: BackupEvidence, threshold: i128, lookback: i128) -> Assessment {
    Assessment {
        temporary_migration_backup: assess_one(
            CheckId::TemporaryMigrationBackup,
            ev,
            threshold,
            lookback,
        ),
        expired_ami_archive: assess_one(CheckId::ExpiredAmiArchive, ev, threshold, lookback),
    }
}

/// Consume a batch of backup observations once per recovery-point ID and scope.
/// Exact duplicate rows collapse; conflicting rows fail closed for both policies.
/// Missing identity remains visible as unknown instead of being silently dropped.
#[cfg(not(inventory_verus))]
pub fn consume_subjects(
    rows: &[BackupEvidence],
    threshold: i128,
    lookback: i128,
) -> Vec<Assessment> {
    let mut unique =
        std::collections::BTreeMap::<(Option<u64>, Option<u64>), (BackupEvidence, bool)>::new();
    for row in rows {
        unique
            .entry((row.recovery_point_id, row.scope_id))
            .and_modify(|(prior, conflict)| {
                if *prior != *row {
                    *conflict = true;
                }
            })
            .or_insert((*row, false));
    }
    unique
        .into_iter()
        .map(|((recovery_point_id, scope_id), (ev, conflict))| {
            if conflict {
                Assessment {
                    temporary_migration_backup: Finding::Unknown {
                        check_id: CheckId::TemporaryMigrationBackup.as_str(),
                        recovery_point_id,
                        scope_id,
                        reason: NotAssessedReason::ConflictingEvidence,
                    },
                    expired_ami_archive: Finding::Unknown {
                        check_id: CheckId::ExpiredAmiArchive.as_str(),
                        recovery_point_id,
                        scope_id,
                        reason: NotAssessedReason::ConflictingEvidence,
                    },
                }
            } else {
                assess(ev, threshold, lookback)
            }
        })
        .collect()
}
#[cfg(not(inventory_verus))]
fn assess_one(check: CheckId, ev: BackupEvidence, threshold: i128, lookback: i128) -> Finding {
    let outcome = classify(check, ev, threshold, lookback);
    let (Some(point), Some(scope)) = (ev.recovery_point_id, ev.scope_id) else {
        return Finding::Unknown {
            check_id: check.as_str(),
            recovery_point_id: ev.recovery_point_id,
            scope_id: ev.scope_id,
            reason: NotAssessedReason::MissingEvidence,
        };
    };
    match outcome {
        Classification::NotEligible => Finding::NoMatch {
            check_id: check.as_str(),
            recovery_point_id: point,
            scope_id: scope,
        },
        Classification::NotAssessed(reason) => Finding::Unknown {
            check_id: check.as_str(),
            recovery_point_id: Some(point),
            scope_id: Some(scope),
            reason,
        },
        other => Finding::Match {
            check_id: check.as_str(),
            recovery_point_id: point,
            scope_id: scope,
            outcome: other,
        },
    }
}
#[cfg(not(inventory_verus))]
pub fn priced_component(finding: &Finding) -> Option<i128> {
    match finding {
        Finding::Match {
            outcome: Classification::Priced { monthly_savings },
            ..
        } => Some(*monthly_savings),
        _ => None,
    }
}

#[cfg(not(inventory_verus))]
fn priced_from_evidence(
    check: CheckId,
    ev: BackupEvidence,
    threshold: i128,
    lookback: i128,
) -> Option<i128> {
    match classify(check, ev, threshold, lookback) {
        Classification::Priced { monthly_savings } => Some(monthly_savings),
        _ => None,
    }
}

/// Project a proven priced component through the existing public savings input.
/// No Backup price-source binding currently exists; thresholds and emitted USD
/// amounts cannot be inferred from candidate numeric rates.
#[cfg(not(inventory_verus))]
pub fn priced_recommendation<'a>(
    check: CheckId,
    ev: BackupEvidence,
    threshold: i128,
    lookback: i128,
    finding_view: crate::evidence::view::FindingView<'a>,
    currency: &'a str,
    period: crate::report::csv::savings::BillingPeriod,
    amount_out: &'a mut String,
) -> Result<
    Option<crate::report::csv::savings::SavingsRecommendationInput<'a>>,
    crate::report::csv::savings::SavingsInputError,
> {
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
    let expected_subject = format!("backup://rp/{point}");
    if finding.subject_key() != expected_subject.as_bytes() {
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
    let Some(amount) = priced_from_evidence(check, ev, threshold, lookback) else {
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
    let mut dollar_digits = 1;
    while remaining_dollars >= 10 {
        remaining_dollars /= 10;
        dollar_digits += 1;
    }
    let rendered_len = dollar_digits + 3;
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

/// Consume deduplicated backup observations through current report findings and
/// the production share-safe savings CSV encoder. Historical findings are not
/// eligible for current assessment pricing; unpriced outcomes produce no row.
#[cfg(not(inventory_verus))]
pub fn consume_savings_csv<'a>(
    rows: &[BackupEvidence],
    view: &crate::evidence::view::AssessmentView<'a>,
    safe_report: &crate::report::redaction::ShareSafeReport<'a>,
    threshold: i128,
    lookback: i128,
    currency: &'a str,
) -> Result<String, BatchSavingsError> {
    use crate::report::csv::savings::{BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv};

    let mut output = String::new();
    output
        .try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| BatchSavingsError::Allocation)?;
    output.push_str(SAVINGS_CSV_HEADER);
    let mut amount = String::new();
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(1)
        .map_err(|_| BatchSavingsError::Allocation)?;
    for assessment in consume_subjects(rows, threshold, lookback) {
        for finding in assessment.all() {
            let Finding::Match {
                check_id,
                recovery_point_id,
                ..
            } = finding
            else {
                continue;
            };
            if priced_component(&finding).is_none() {
                continue;
            }
            let Finding::Match { scope_id, .. } = finding else {
                continue;
            };
            let Some(evidence) = rows.iter().copied().find(|row| {
                row.recovery_point_id == Some(recovery_point_id) && row.scope_id == Some(scope_id)
            }) else {
                continue;
            };
            let subject = format!("backup://rp/{recovery_point_id}");
            let scope_text = scope_id.to_string();
            let mut candidates = view.findings().filter(|candidate| {
                candidate.finding().rule_id() == check_id.as_bytes()
                    && candidate.finding().subject_key() == subject.as_bytes()
                    && candidate.finding().envelope().coverage_class()
                        == crate::evidence::fact::CoverageClass::Fresh
                    && matches!(candidate.finding().selected_context().scope(),
                        crate::evidence::fact::ResourceScope::Known(scope)
                            if scope.as_bytes() == scope_text.as_bytes())
            });
            let Some(finding_view) = candidates.next() else {
                continue;
            };
            if candidates.next().is_some() {
                continue;
            }
            let check = match check_id {
                id if id == CheckId::TemporaryMigrationBackup.as_str() => {
                    CheckId::TemporaryMigrationBackup
                }
                id if id == CheckId::ExpiredAmiArchive.as_str() => CheckId::ExpiredAmiArchive,
                _ => continue,
            };
            amount.clear();
            let Some(recommendation) = priced_recommendation(
                check,
                evidence,
                threshold,
                lookback,
                finding_view,
                currency,
                BillingPeriod::Monthly,
                &mut amount,
            )?
            else {
                continue;
            };
            recommendations.clear();
            recommendations.push(recommendation);
            let record = encode_savings_csv(view, safe_report, &recommendations)?;
            let Some(row) = record.get(SAVINGS_CSV_HEADER.len()..) else {
                continue;
            };
            let next_len = output
                .len()
                .checked_add(row.len())
                .filter(|length| {
                    *length <= crate::report::csv::savings::MAX_SAVINGS_CSV_OUTPUT_BYTES
                })
                .ok_or(crate::report::csv::savings::SavingsProjectionError::OutputTooLarge)?;
            output
                .try_reserve(next_len - output.len())
                .map_err(|_| BatchSavingsError::Allocation)?;
            output.push_str(row);
        }
    }
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    const THRESHOLD: i128 = 100;
    const LOOKBACK: i128 = 30;
    fn migration(id: u64) -> BackupEvidence {
        BackupEvidence {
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
            age_days: Some(91),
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
        assert!(POLICIES.iter().all(|p| p.unit
            == "unpriced: missing typed USD/GiB-month price source"
            && p.lookback_days == LOOKBACK
            && p.age_threshold_days > 0
            && !p.aws_source.is_empty()
            && !p.evidence_signal.is_empty()
            && !p.exclusions.is_empty()
            && !p.remediation.is_empty()));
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
        let mut e = migration(30);
        e.migration_completed = Some(false);
        assert!(matches!(
            assess(e, THRESHOLD, LOOKBACK).temporary_migration_backup,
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
                let Some(assessment) = results.first() else {
                    assert!(
                        !results.is_empty(),
                        "consume_subjects retains a result for a subject without identity"
                    );
                    return;
                };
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
        for (check, mut evidence) in [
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
            let Some(assessment) = results.first() else {
                assert!(!results.is_empty(), "active protection retains its subject");
                return;
            };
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
            let Some(assessment) = results.first() else {
                assert!(
                    !results.is_empty(),
                    "duplicate subject must retain one assessment"
                );
                return;
            };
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
                    .filter(|finding| priced_component(finding).is_some())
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
            let Some(assessment) = results.first() else {
                assert!(
                    !results.is_empty(),
                    "conflicting subject must retain one assessment"
                );
                return;
            };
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
        assert!(results.iter().all(|a| matches!(
            a.expired_ami_archive,
            Finding::Unknown {
                reason: NotAssessedReason::MissingPrice,
                ..
            }
        )));
        assert!(
            results
                .iter()
                .any(|a| matches!(a.expired_ami_archive, Finding::Match { scope_id: 7, .. }))
        );
        assert!(
            results
                .iter()
                .any(|a| matches!(a.expired_ami_archive, Finding::Match { scope_id: 8, .. }))
        );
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
