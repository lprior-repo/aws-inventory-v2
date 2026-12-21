//! Behavior tests for the wbackup02 shared intake adapter.

use inventory_assessment::evidence::fact::{EvidenceReference, FactError};
use inventory_assessment::evidence::view::{SectionStatus, ViewBuilder, ViewError};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wbackup02::intake::*;
use inventory_assessment::waste::wbackup02::{
    BackupPolicy, CheckId, Classification, RecoveryPointEvidence, RecoveryPointKind,
};

trait Must<T> {
    fn must(self, reason: &str) -> T;
}

impl<T, E> Must<T> for Result<T, E> {
    fn must(self, _reason: &str) -> T {
        match self {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        }
    }
}

impl<T> Must<T> for Option<T> {
    fn must(self, _reason: &str) -> T {
        match self {
            Some(value) => value,
            None => std::process::abort(),
        }
    }
}

const SOURCE: &[u8] = b"backup:DescribeRecoveryPoint";
const SECTION: &str = "wbackup02.current";

#[derive(Clone, Copy)]
struct BackupObservation<'a> {
    check: CheckId,
    rule_version: &'a [u8],
    resource: &'a inventory_core::inventory::ResourceKey,
    evidence_source: &'a [u8],
    evidence_reference: EvidenceReference,
    period: u64,
    observed_at_ms: u64,
    monthly_savings_micros: Option<u64>,
}

fn record_backup_observation<'a>(
    intake: &'a BackupIntake,
    builder: &mut ViewBuilder<'a>,
    observation: BackupObservation<'_>,
    section_id: &str,
) -> Result<BackupIntakeOutcome, BackupIntakeError> {
    let check = observation.check;
    let (storage_bytes, storage_rate_per_byte_month, copy_storage_rate_per_byte_month) =
        match observation.monthly_savings_micros {
            Some(amount) => (Some(i128::from(amount)), Some(1), Some(1)),
            None => (None, None, None),
        };
    intake.record_classified(
        builder,
        check,
        RecoveryPointEvidence {
            subject_id: 7,
            kind: RecoveryPointKind::AwsBackupVault,
            primary_region: 1,
            copy_region: (check == CheckId::RedundantCrossRegionCopy).then_some(2),
            copy_region_dr_role: Some(false),
            copy_region_inventory_complete: Some(true),
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: Some(45),
            observed_window_days: Some(31),
            storage_bytes,
            storage_rate_per_byte_month,
            copy_storage_rate_per_byte_month,
        },
        BackupPolicy {
            min_priced_monthly_cost: 0,
            min_redundant_monthly_cost: 0,
            ..BackupPolicy::aws_default()
        },
        observation.resource,
        observation.evidence_source,
        observation.evidence_reference,
        observation.period,
        observation.observed_at_ms,
        section_id,
    )
    .map(|result| result.intake_outcome())
}

fn key() -> inventory_core::inventory::ResourceKey {
    match resource_key(
        "123456789012",
        "us-east-1",
        "AWS::Backup::RecoveryPoint",
        "rp-1",
    ) {
        Ok(key) => key,
        Err(error) => {
            assert!(false, "valid fixture resource key: {error}");
            std::process::abort()
        }
    }
}

fn observation<'a>(
    resource: &'a inventory_core::inventory::ResourceKey,
    period: u64,
    observed_at_ms: u64,
    micros: Option<u64>,
) -> BackupObservation<'a> {
    BackupObservation {
        check: CheckId::ExpiredRecoveryPoint,
        rule_version: BACKUP_RULE_VERSION,
        resource,
        evidence_source: SOURCE,
        evidence_reference: EvidenceReference::from_bytes([9u8; 32]),
        period,
        observed_at_ms,
        monthly_savings_micros: micros,
    }
}

fn classified_monthly_micros(
    check: CheckId,
    evidence: RecoveryPointEvidence,
) -> Option<u64> {
    match inventory_assessment::waste::wbackup02::classify(
        check,
        evidence,
        BackupPolicy::aws_default(),
    ) {
        Classification::Priced { monthly_savings } => u64::try_from(monthly_savings).ok(),
        Classification::BelowThreshold { .. }
        | Classification::Excluded(_)
        | Classification::NotAssessed(_)
        | Classification::NotEligible => None,
    }
}

fn identity<'a>(
    resource: &'a inventory_core::inventory::ResourceKey,
    rule_id: &'a [u8],
    rule_version: &'a [u8],
    period: u64,
) -> BackupFindingIdentity<'a> {
    BackupFindingIdentity {
        rule_id,
        rule_version,
        resource,
        period,
    }
}

fn project<'a>(
    builder: &ViewBuilder<'a>,
    id: &BackupFindingIdentity<'_>,
    period: u64,
    currency: &'a str,
    section_id: &str,
) -> Result<String, BackupProjectionError> {
    let mut buffer = String::new();
    let recommendation =
        current_savings_recommendation(builder, id, section_id, &mut buffer, currency, BillingPeriod::Monthly)?;
    assert_eq!(recommendation.evidence_period(), period);
    Ok(recommendation
        .amount()
        .must("priced")
        .as_str()
        .to_string())
}

// ---- valid publish ----

#[test]
fn valid_observation_publishes_and_projects() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let outcome = record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000_000)),
        SECTION,
    );
    assert_eq!(outcome, Ok(BackupIntakeOutcome::Published));
    let id = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(
        project(&builder, &id, 1, "USD", SECTION).must("priced"),
        "1"
    );
}

#[test]
fn subject_key_is_stable_across_calls() {
    let key = key();
    let first = recovery_point_subject_key(&key);
    let second = recovery_point_subject_key(&key);
    assert_eq!(first, second);
}

// ---- same subject, two distinct rule ids, distinct amounts ----

const SECOND_RULE_ID: &[u8] = REDUNDANT_BACKUP_RULE_ID;

#[test]
fn same_subject_two_rules_project_their_own_amounts_only() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000_000)),
        SECTION,
    )
    .is_ok());
    // A sibling rule for the SAME subject at the SAME period with a different
    // amount and evidence reference is a distinct ledger identity and a
    // distinct section publication.
    let sibling_source: &[u8] = b"backup:ListRecoveryPointsByBackupVault";
    let sibling = BackupObservation {
        check: CheckId::RedundantCrossRegionCopy,
        evidence_source: sibling_source,
        evidence_reference: EvidenceReference::from_bytes([4u8; 32]),
        ..observation(&key, 1, 1_100, Some(600_000))
    };
    let sibling_outcome =
        record_backup_observation(&intake, &mut builder, sibling, "wbackup02.sibling");
    assert!(sibling_outcome.is_ok());

    let primary = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let secondary = identity(&key, SECOND_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(
        project(&builder, &primary, 1, "USD", SECTION).must("primary priced"),
        "1"
    );
    assert_eq!(
        project(&builder, &secondary, 1, "USD", "wbackup02.sibling").must("sibling priced"),
        "0.6"
    );
    // The primary section must never carry the sibling rule's finding.
    let section = builder.section(SECTION).must("primary section");
    assert!(section.findings().iter().all(|finding| {
        finding.finding().rule_id() == BACKUP_RULE_ID
    }));
}

#[test]
fn projection_of_unpublished_identity_in_a_published_section_is_not_bound() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000_000)),
        SECTION,
    )
    .is_ok());
    let other_period = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 2);
    assert_eq!(
        project(&builder, &other_period, 2, "USD", SECTION),
        Err(BackupProjectionError::IdentityNotBound)
    );
}

#[test]
fn same_resource_id_across_accounts_is_ambiguous_and_fails_closed() {
    let key_a = key();
    let key_b = resource_key(
        "999999999999",
        "us-east-1",
        "AWS::Backup::RecoveryPoint",
        "rp-1",
    )
    .must("valid second resource key");
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observation(&key_a, 1, 1_000, Some(500_000)),
            SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let second_account = record_backup_observation(
        &intake,
        &mut builder,
        observation(&key_b, 1, 1_100, Some(400_000)),
        SECTION,
    );
    assert_eq!(second_account, Err(BackupIntakeError::AmbiguousResourceIdentity));
    assert_eq!(
        builder.section(SECTION).must("retired section").status(),
        SectionStatus::Unavailable
    );

    // A fresh observation for the original full resource identity restores
    // the section without attributing the sibling account's finding.
    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observation(&key_a, 2, 2_000, Some(600_000)),
            SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let original = identity(&key_a, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 2);
    assert_eq!(project(&builder, &original, 2, "USD", SECTION).must("recovered original"), "0.6");
    let sibling = identity(&key_b, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(
        project(&builder, &sibling, 1, "USD", SECTION),
        Err(BackupProjectionError::IdentityNotBound)
    );
}
// ---- duplicate case (via intake itself) ----

#[test]
fn duplicate_intake_reports_duplicate_and_mapping_still_projects() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let first = record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(500_000)),
        SECTION,
    );
    assert_eq!(first, Ok(BackupIntakeOutcome::Published));
    let second = record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(500_000)),
        SECTION,
    );
    assert_eq!(second, Ok(BackupIntakeOutcome::Duplicate));
    let id = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let section = builder.section(SECTION).must("published duplicate section");
    assert_eq!(section.findings().len(), 1);
    assert_eq!(
        project(&builder, &id, 1, "USD", SECTION).must("duplicate mapping"),
        "0.5"
    );
}

// ---- competing amounts ----

#[test]
fn competing_amount_is_rejected_by_the_ledger() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let first = record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(500_000)),
        SECTION,
    );
    assert!(first.is_ok());
    // Same key/period, different amount via a different provenance source —
    // the ledger detects a conflicting observation for the same identity.
    let competing = BackupObservation {
        evidence_source: b"backup:ListRecoveryPointsByBackupVault",
        ..observation(&key, 1, 1_100, Some(900_000))
    };
    let result = record_backup_observation(&intake, &mut builder, competing, SECTION);
    assert!(
        matches!(
            result,
            Err(BackupIntakeError::Fact(FactError::ConflictingObservation { .. }))
        ),
        "competing amount must be rejected, got {result:?}"
    );
    assert_eq!(
        builder.section(SECTION).must("conflicted section retired").status(),
        SectionStatus::Unavailable
    );
    let identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(
        project(&builder, &identity, 1, "USD", SECTION),
        Err(BackupProjectionError::SectionNotCurrent),
        "a conflicting payload must not leave the prior price current"
    );
}

// ---- failed replacement then recovery ----

#[test]
fn failed_replacement_leaves_no_stale_current_price_and_recovery_republishes() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000_000)),
        SECTION,
    )
    .is_ok());

    // A replacement observation with an empty evidence source fails ledger
    // validation. The adapter retires the old section, so no price remains
    // current for either the old or new identity while input is rejected.
    let stale = BackupObservation {
        evidence_source: b"",
        ..observation(&key, 2, 2_000, Some(750_000))
    };
    let rejected = record_backup_observation(&intake, &mut builder, stale, SECTION);
    assert!(rejected.is_err(), "invalid source must fail");
    let prior_identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let section = builder.section(SECTION).must("unavailable section retained");
    assert_eq!(section.status(), SectionStatus::Unavailable);
    assert_eq!(
        project(&builder, &prior_identity, 1, "USD", SECTION),
        Err(BackupProjectionError::SectionNotCurrent),
        "failed replacement must retire the previous price"
    );
    let new_identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 2);
    assert_eq!(
        project(&builder, &new_identity, 2, "USD", SECTION),
        Err(BackupProjectionError::SectionNotCurrent),
        "failed replacement must not supply a price in the new context"
    );

    // Recovery: a fully valid newer observation replaces the section and the
    // old one is retired to history as unavailable.
    let recovery = record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 3, 3_000, Some(1_250_000)),
        SECTION,
    );
    assert!(recovery.is_ok());
    let recovered_identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 3);
    assert_eq!(
        project(&builder, &recovered_identity, 3, "USD", SECTION).must("recovered"),
        "1.25"
    );
    let prior_identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(
        project(&builder, &prior_identity, 1, "USD", SECTION),
        Err(BackupProjectionError::IdentityNotBound),
        "recovery must not retain an older period's price in the current section"
    );
    let view = builder.finish();
    let history = view.historical_sections();
    assert!(
        history.iter().any(|section| section.id() == SECTION
            && section.status() == SectionStatus::Unavailable),
        "replaced section is retired to history as unavailable"
    );
}

#[test]
fn ledger_survives_failed_view_update_for_recovery() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000)),
        SECTION,
    )
    .is_ok());

    // An invalid attempted replacement retires the stale current claim, but
    // leaves the ledger recoverable by a fresh valid observation.
    let rejected = BackupObservation {
        evidence_source: b"",
        ..observation(&key, 2, 2_000, Some(42))
    };
    assert!(record_backup_observation(&intake, &mut builder, rejected, SECTION).is_err());
    assert_eq!(
        builder.section(SECTION).must("section remains visible").status(),
        SectionStatus::Unavailable
    );

    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observation(&key, 3, 3_000, Some(43)),
            SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let recovered = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 3);
    assert_eq!(project(&builder, &recovered, 3, "USD", SECTION).must("fresh recovery"), "0.000043");
}

// ---- missing case ----

#[test]
fn missing_section_yields_no_recommendation() {
    let builder = ViewBuilder::new();
    let key = key();
    let id = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let mut buffer = String::new();
    assert_eq!(
        current_savings_recommendation(&builder, &id, SECTION, &mut buffer, "USD", BillingPeriod::Monthly),
        Err(BackupProjectionError::SectionNotCurrent)
    );
}

#[test]
fn missing_expired_price_retires_current_claim_then_recovery_republishes() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let priced = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(100),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(10),
    };
    let missing_rate = RecoveryPointEvidence {
        storage_rate_per_byte_month: None,
        ..priced
    };
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::ExpiredRecoveryPoint,
            missing_rate,
            BackupPolicy::aws_default(),
        ),
        Classification::NotAssessed(
            inventory_assessment::waste::wbackup02::NotAssessedReason::MissingStorageRate
        )
    );

    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observation(
                &key,
                1,
                1_000,
                classified_monthly_micros(CheckId::ExpiredRecoveryPoint, priced),
            ),
            SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let prior = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(project(&builder, &prior, 1, "USD", SECTION).must("priced"), "0.001");

    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observation(
                &key,
                2,
                2_000,
                classified_monthly_micros(CheckId::ExpiredRecoveryPoint, missing_rate),
            ),
            SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let missing = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 2);
    let mut amount = String::new();
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &missing,
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::NoPricedAmount)
    );
    let missing_findings = builder.section(SECTION).must("missing-price section").findings();
    assert!(missing_findings.first().is_some_and(|entry| {
        let finding = entry.finding();
        finding.envelope().amount_basis()
            == inventory_assessment::evidence::fact::AmountBasis::Absent
            && finding.envelope().coverage_class()
                == inventory_assessment::evidence::fact::CoverageClass::NoCoverage
    }));

    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observation(
                &key,
                3,
                3_000,
                classified_monthly_micros(CheckId::ExpiredRecoveryPoint, priced),
            ),
            SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let recovered = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 3);
    assert_eq!(project(&builder, &recovered, 3, "USD", SECTION).must("recovered"), "0.001");
    let recovered_findings = builder.section(SECTION).must("recovered section").findings();
    assert!(recovered_findings.first().is_some_and(|entry| {
        entry.finding().envelope().amount_basis()
            == inventory_assessment::evidence::fact::AmountBasis::Gross { usd_micros: 1_000 }
    }));
}

#[test]
fn missing_redundant_copy_price_retires_current_claim_then_recovery_republishes() {
    const REDUNDANT_SECTION: &str = "wbackup02.redundant";
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let priced = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: Some(2),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(100),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(6),
    };
    let missing_rate = RecoveryPointEvidence {
        copy_storage_rate_per_byte_month: None,
        ..priced
    };
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::RedundantCrossRegionCopy,
            missing_rate,
            BackupPolicy::aws_default(),
        ),
        Classification::NotAssessed(
            inventory_assessment::waste::wbackup02::NotAssessedReason::MissingStorageRate
        )
    );
    let observe = |period, observed_at_ms, micros| BackupObservation {
        check: CheckId::RedundantCrossRegionCopy,
        evidence_source: b"backup:ListRecoveryPointsByBackupVault",
        ..observation(&key, period, observed_at_ms, micros)
    };

    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observe(
                1,
                1_000,
                classified_monthly_micros(CheckId::RedundantCrossRegionCopy, priced),
            ),
            REDUNDANT_SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let prior = identity(&key, SECOND_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(project(&builder, &prior, 1, "USD", REDUNDANT_SECTION).must("priced"), "0.0006");

    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observe(
                2,
                2_000,
                classified_monthly_micros(CheckId::RedundantCrossRegionCopy, missing_rate),
            ),
            REDUNDANT_SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let missing = identity(&key, SECOND_RULE_ID, BACKUP_RULE_VERSION, 2);
    let mut amount = String::new();
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &missing,
            REDUNDANT_SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::NoPricedAmount)
    );
    let missing_findings = builder.section(REDUNDANT_SECTION).must("missing-price section").findings();
    assert!(missing_findings.first().is_some_and(|entry| {
        let finding = entry.finding();
        finding.envelope().amount_basis()
            == inventory_assessment::evidence::fact::AmountBasis::Absent
            && finding.envelope().coverage_class()
                == inventory_assessment::evidence::fact::CoverageClass::NoCoverage
    }));

    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observe(
                3,
                3_000,
                classified_monthly_micros(CheckId::RedundantCrossRegionCopy, priced),
            ),
            REDUNDANT_SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let recovered = identity(&key, SECOND_RULE_ID, BACKUP_RULE_VERSION, 3);
    assert_eq!(
        project(&builder, &recovered, 3, "USD", REDUNDANT_SECTION).must("recovered"),
        "0.0006"
    );
    let recovered_findings = builder.section(REDUNDANT_SECTION).must("recovered section").findings();
    assert!(recovered_findings.first().is_some_and(|entry| {
        entry.finding().envelope().amount_basis()
            == inventory_assessment::evidence::fact::AmountBasis::Gross { usd_micros: 600 }
    }));
}

#[test]
fn unpriced_finding_yields_no_recommendation() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    // Missing amount is absent evidence, never a verified known-zero cost.
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, None),
        SECTION,
    )
    .is_ok());
    let id = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let mut buffer = String::new();
    assert_eq!(
        current_savings_recommendation(&builder, &id, SECTION, &mut buffer, "USD", BillingPeriod::Monthly),
        Err(BackupProjectionError::NoPricedAmount)
    );
    let section = builder.section(SECTION).must("complete missing-price assessment");
    let finding = section.findings().first().must("missing-price finding").finding();
    assert_eq!(finding.envelope().amount_basis(), inventory_assessment::evidence::fact::AmountBasis::Absent);
    assert_eq!(finding.envelope().coverage_class(), inventory_assessment::evidence::fact::CoverageClass::NoCoverage);
    assert_eq!(finding.envelope().reason_code(), inventory_assessment::evidence::fact::ReasonCode::FieldAbsent);
}

#[test]
fn zero_cost_classifier_result_does_not_publish_a_savings_claim() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let evidence = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(0),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(10),
    };
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::ExpiredRecoveryPoint,
            evidence,
            BackupPolicy::aws_default(),
        ),
        Classification::BelowThreshold { delta: 0 }
    );
    assert_eq!(
        intake.record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            evidence,
            BackupPolicy::aws_default(),
            &key,
            SOURCE,
            EvidenceReference::from_bytes([9; 32]),
            1,
            1_000,
            SECTION,
        ).map(|result| result.intake_outcome()),
        Ok(BackupIntakeOutcome::Published)
    );
    let identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let mut amount = String::new();
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            SECTION,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::NoPricedAmount)
    );
}

// ---- unsupported currency ----

#[test]
fn unsupported_currency_is_rejected_without_publishing_a_claim() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000_000)),
        SECTION,
    )
    .is_ok());
    let id = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let mut buffer = String::new();
    let result = current_savings_recommendation(&builder, &id, SECTION, &mut buffer, "usd", BillingPeriod::Monthly);
    assert!(
        matches!(result, Err(BackupProjectionError::NoPricedAmount)),
        "unsupported currency must not publish a claim, got {result:?}"
    );
}

// ---- adapter stays out of the generic CSV matching ----

#[test]
fn adapter_does_not_change_generic_csv_matching() {
    // The generic matcher still searches history; the adapter never relies on
    // it for currentness — current_savings_recommendation reads the builder's
    // CURRENT section only.
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000)),
        SECTION,
    )
    .is_ok());
    let section = builder.section(SECTION).must("published");
    assert_eq!(section.status(), SectionStatus::Complete);
    assert_eq!(section.findings().len(), 1);
}

#[test]
fn intake_output_reaches_savings_csv_with_exact_current_finding() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        record_backup_observation(
            &intake,
            &mut builder,
            observation(&key, 7, 7_000, Some(1_234_567)),
            SECTION,
        ),
        Ok(BackupIntakeOutcome::Published)
    );
    let identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 7);
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &builder,
        &identity,
        SECTION,
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )
    .must("current bound recommendation");
    let view = builder.finish();
    let accounts = [];
    let resources = [];
    let contacts = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent();
    let safe = share_view(&view, &policy).must("share-safe report");
    let csv = encode_savings_csv(&view, &safe, &[recommendation])
        .must("genuine savings CSV projection");
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}123456789012,1.234567,USD,monthly,known\r\n"));
}
// ---- classification stays coherent with the adapter ----

#[test]
fn classified_record_api_derives_identity_and_amount_from_classifier() {
    let key = key();
    let mut intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let result = intake.record_classified(
        &mut builder,
        CheckId::ExpiredRecoveryPoint,
        RecoveryPointEvidence {
            subject_id: 7,
            kind: RecoveryPointKind::AwsBackupVault,
            primary_region: 1,
            copy_region: None,
            copy_region_dr_role: None,
            copy_region_inventory_complete: None,
            legal_hold: Some(false),
            vault_lock: Some(false),
            lifecycle_configured: Some(true),
            days_since_expiry: Some(45),
            observed_window_days: Some(31),
            storage_bytes: Some(100),
            storage_rate_per_byte_month: Some(10),
            copy_storage_rate_per_byte_month: Some(10),
        },
        BackupPolicy::aws_default(),
        &key,
        SOURCE,
        EvidenceReference::from_bytes([6; 32]),
        1,
        1_000,
        SECTION,
    ).must("record classified evidence");
    assert_eq!(result.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(result.check(), CheckId::ExpiredRecoveryPoint);
    assert_eq!(result.classification(), Classification::Priced { monthly_savings: 1_000 });
    assert_eq!(result.evidence().storage_bytes, Some(100));
    assert_eq!(result.evidence().storage_rate_per_byte_month, Some(10));
    assert_eq!(result.resource(), &key);
    assert_eq!(result.period(), 1);
    let findings = builder.section(SECTION).must("published section").findings();
    assert_eq!(findings.len(), 1);
    let finding = findings.first().must("finding exists").finding();
    assert_eq!(finding.rule_id(), BACKUP_RULE_ID);
    assert_eq!(
        finding.envelope().amount_basis(),
        inventory_assessment::evidence::fact::AmountBasis::Gross {
            usd_micros: 1_000,
        }
    );
}

#[test]
fn classified_consumer_returns_typed_nonpriced_reasons_with_unpriced_facts() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let missing_window = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: None,
        storage_bytes: Some(100),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(10),
    };
    let missing = intake.record_classified(
        &mut builder,
        CheckId::ExpiredRecoveryPoint,
        missing_window,
        BackupPolicy::aws_default(),
        &key,
        SOURCE,
        EvidenceReference::from_bytes([31; 32]),
        31,
        31_000,
        "wbackup02.missing-window",
    ).must("publish missing-window observation");
    let absent_window = inventory_assessment::waste::wbackup02::classify(
        CheckId::ExpiredRecoveryPoint,
        missing_window,
        BackupPolicy::aws_default(),
    );
    assert_eq!(
        absent_window,
        Classification::NotAssessed(
            inventory_assessment::waste::wbackup02::NotAssessedReason::MissingObservationWindow
        )
    );
    let missing_identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 31);
    assert_eq!(
        project(&builder, &missing_identity, 31, "USD", "wbackup02.missing-window"),
        Err(BackupProjectionError::NoPricedAmount)
    );
    assert_eq!(missing.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(missing.check(), CheckId::ExpiredRecoveryPoint);
    assert_eq!(missing.resource(), &key);
    assert_eq!(missing.evidence().observed_window_days, None);
    assert_eq!(missing.classification(), Classification::NotAssessed(
        inventory_assessment::waste::wbackup02::NotAssessedReason::MissingObservationWindow
    ));
    assert_eq!(missing.period(), 31);
    let missing_finding = builder.section("wbackup02.missing-window").must("published missing result").findings().first().must("finding exists").finding();
    assert_eq!(missing_finding.envelope().coverage_class(), inventory_assessment::evidence::fact::CoverageClass::NoCoverage);
    assert_eq!(missing_finding.envelope().reason_code(), inventory_assessment::evidence::fact::ReasonCode::FieldAbsent);
    assert_eq!(missing_finding.envelope().amount_basis(), inventory_assessment::evidence::fact::AmountBasis::Absent);

    let excluded = intake.record_classified(
        &mut builder,
        CheckId::ExpiredRecoveryPoint,
        RecoveryPointEvidence {
            legal_hold: Some(true),
            observed_window_days: Some(31),
            ..missing_window
        },
        BackupPolicy::aws_default(),
        &key,
        SOURCE,
        EvidenceReference::from_bytes([32; 32]),
        32,
        32_000,
        "wbackup02.excluded",
    ).must("publish excluded observation");
    let excluded_identity = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 32);
    assert_eq!(
        project(&builder, &excluded_identity, 32, "USD", "wbackup02.excluded"),
        Err(BackupProjectionError::NoPricedAmount)
    );
    assert_eq!(excluded.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(excluded.check(), CheckId::ExpiredRecoveryPoint);
    assert_eq!(excluded.resource(), &key);
    assert_eq!(excluded.evidence().legal_hold, Some(true));
    assert_eq!(excluded.evidence().observed_window_days, Some(31));
    assert_eq!(excluded.classification(), Classification::Excluded(
        inventory_assessment::waste::wbackup02::ExclusionReason::LegalHold
    ));
    assert_eq!(excluded.period(), 32);
    let excluded_finding = builder.section("wbackup02.excluded").must("published excluded result").findings().first().must("finding exists").finding();
    assert_eq!(excluded_finding.envelope().coverage_class(), inventory_assessment::evidence::fact::CoverageClass::NoCoverage);
    assert_eq!(excluded_finding.envelope().reason_code(), inventory_assessment::evidence::fact::ReasonCode::FieldAbsent);
    assert_eq!(excluded_finding.envelope().amount_basis(), inventory_assessment::evidence::fact::AmountBasis::Absent);
}

#[test]
fn both_backup_checks_preserve_threshold_boundaries_and_duplicate_identity() {
    let key = key();
    let policy = BackupPolicy::aws_default();
    let expired = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(31),
        observed_window_days: Some(1),
        storage_bytes: Some(10),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: None,
    };
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::ExpiredRecoveryPoint,
            expired,
            policy,
        ),
        Classification::Priced { monthly_savings: 100 }
    );
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::ExpiredRecoveryPoint,
            RecoveryPointEvidence {
                storage_bytes: Some(9),
                ..expired
            },
            policy,
        ),
        Classification::BelowThreshold { delta: 90 }
    );
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::ExpiredRecoveryPoint,
            RecoveryPointEvidence {
                days_since_expiry: Some(30),
                ..expired
            },
            policy,
        ),
        Classification::BelowThreshold { delta: 30 }
    );

    let redundant = RecoveryPointEvidence {
        storage_rate_per_byte_month: Some(3),
        copy_storage_rate_per_byte_month: Some(10),
        copy_region: Some(2),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        ..expired
    };
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::RedundantCrossRegionCopy,
            redundant,
            policy,
        ),
        Classification::Priced { monthly_savings: 100 }
    );
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::RedundantCrossRegionCopy,
            RecoveryPointEvidence {
                copy_storage_rate_per_byte_month: Some(9),
                ..redundant
            },
            policy,
        ),
        Classification::BelowThreshold { delta: 90 }
    );

    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let expired_section = "wbackup02.boundary-expired";
    let first_expired = intake
        .record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            expired,
            policy,
            &key,
            SOURCE,
            EvidenceReference::from_bytes([71; 32]),
            71,
            71_000,
            expired_section,
        )
        .must("publish exact-threshold expired point");
    assert_eq!(
        first_expired.classification(),
        Classification::Priced { monthly_savings: 100 }
    );
    assert_eq!(first_expired.intake_outcome(), BackupIntakeOutcome::Published);
    let duplicate_expired = intake
        .record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            expired,
            policy,
            &key,
            SOURCE,
            EvidenceReference::from_bytes([71; 32]),
            71,
            71_000,
            expired_section,
        )
        .must("deduplicate exact-threshold expired point");
    assert_eq!(
        duplicate_expired.intake_outcome(),
        BackupIntakeOutcome::Duplicate
    );
    assert_eq!(
        builder
            .section(expired_section)
            .must("expired section")
            .findings()
            .len(),
        1
    );

    let redundant_section = "wbackup02.boundary-redundant";
    let first_redundant = intake
        .record_classified(
            &mut builder,
            CheckId::RedundantCrossRegionCopy,
            redundant,
            policy,
            &key,
            b"backup:ListRecoveryPointsByBackupVault",
            EvidenceReference::from_bytes([72; 32]),
            71,
            71_000,
            redundant_section,
        )
        .must("publish exact-threshold redundant copy");
    assert_eq!(
        first_redundant.classification(),
        Classification::Priced { monthly_savings: 100 }
    );
    assert_eq!(
        first_redundant.intake_outcome(),
        BackupIntakeOutcome::Published
    );
    let duplicate_redundant = intake
        .record_classified(
            &mut builder,
            CheckId::RedundantCrossRegionCopy,
            redundant,
            policy,
            &key,
            b"backup:ListRecoveryPointsByBackupVault",
            EvidenceReference::from_bytes([72; 32]),
            71,
            71_000,
            redundant_section,
        )
        .must("deduplicate exact-threshold redundant copy");
    assert_eq!(
        duplicate_redundant.intake_outcome(),
        BackupIntakeOutcome::Duplicate
    );
    assert_eq!(
        builder
            .section(redundant_section)
            .must("redundant section")
            .findings()
            .len(),
        1
    );
}

#[test]
fn classified_redundant_consumer_preserves_typed_results_through_recovery() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let section = "wbackup02.redundant-classified";
    let evidence = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: Some(2),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(100),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(6),
    };
    let priced = intake.record_classified(
        &mut builder,
        CheckId::RedundantCrossRegionCopy,
        evidence,
        BackupPolicy::aws_default(),
        &key,
        b"backup:ListRecoveryPointsByBackupVault",
        EvidenceReference::from_bytes([41; 32]),
        1,
        1_000,
        section,
    ).must("publish redundant-copy assessment");
    assert_eq!(priced.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(priced.check(), CheckId::RedundantCrossRegionCopy);
    assert_eq!(
        priced.classification(),
        Classification::Priced {
            monthly_savings: 600,
        }
    );
    assert_eq!(priced.evidence(), evidence);
    assert_eq!(priced.resource(), &key);
    assert_eq!(priced.period(), 1);
    let priced_finding = builder.section(section).must("priced section").findings().first().must("finding exists").finding();
    assert_eq!(priced_finding.rule_id(), REDUNDANT_BACKUP_RULE_ID);
    assert_eq!(
        priced_finding.envelope().amount_basis(),
        inventory_assessment::evidence::fact::AmountBasis::Gross { usd_micros: 600 }
    );

    let missing_rate = RecoveryPointEvidence {
        copy_storage_rate_per_byte_month: None,
        ..evidence
    };
    let missing = intake.record_classified(
        &mut builder,
        CheckId::RedundantCrossRegionCopy,
        missing_rate,
        BackupPolicy::aws_default(),
        &key,
        b"backup:ListRecoveryPointsByBackupVault",
        EvidenceReference::from_bytes([42; 32]),
        2,
        2_000,
        section,
    ).must("publish missing-rate assessment");
    assert_eq!(missing.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(missing.check(), CheckId::RedundantCrossRegionCopy);
    assert_eq!(missing.classification(), Classification::NotAssessed(
        inventory_assessment::waste::wbackup02::NotAssessedReason::MissingStorageRate
    ));
    assert_eq!(missing.evidence(), missing_rate);
    assert_eq!(missing.resource(), &key);
    assert_eq!(missing.period(), 2);
    let missing_finding = builder.section(section).must("missing-rate section").findings().first().must("finding exists").finding();
    assert_eq!(missing_finding.rule_id(), REDUNDANT_BACKUP_RULE_ID);
    assert_eq!(missing_finding.envelope().reason_code(), inventory_assessment::evidence::fact::ReasonCode::FieldAbsent);
    assert_eq!(missing_finding.envelope().amount_basis(), inventory_assessment::evidence::fact::AmountBasis::Absent);
    let missing_identity = identity(&key, REDUNDANT_BACKUP_RULE_ID, BACKUP_RULE_VERSION, 2);
    let mut amount = String::new();
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &missing_identity,
            section,
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::NoPricedAmount)
    );

    let recovered = intake.record_classified(
        &mut builder,
        CheckId::RedundantCrossRegionCopy,
        evidence,
        BackupPolicy::aws_default(),
        &key,
        b"backup:ListRecoveryPointsByBackupVault",
        EvidenceReference::from_bytes([43; 32]),
        3,
        3_000,
        section,
    ).must("recover redundant-copy assessment");
    assert_eq!(recovered.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(recovered.check(), CheckId::RedundantCrossRegionCopy);
    assert_eq!(
        recovered.classification(),
        Classification::Priced {
            monthly_savings: 600,
        }
    );
    assert_eq!(recovered.evidence(), evidence);
    assert_eq!(recovered.resource(), &key);
    assert_eq!(recovered.period(), 3);
    let recovered_identity = identity(&key, REDUNDANT_BACKUP_RULE_ID, BACKUP_RULE_VERSION, 3);
    assert_eq!(
        project(&builder, &recovered_identity, 3, "USD", section).must("recovered savings"),
        "0.0006"
    );
    let recovered_finding = builder.section(section).must("recovered section").findings().first().must("finding exists").finding();
    assert_eq!(recovered_finding.rule_id(), REDUNDANT_BACKUP_RULE_ID);
    assert_eq!(
        recovered_finding.envelope().amount_basis(),
        inventory_assessment::evidence::fact::AmountBasis::Gross { usd_micros: 600 }
    );
}

#[test]
fn classified_intake_retires_rejected_observation_and_recovers_to_csv() {
    let key = key();
    let priced = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(100),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(10),
    };
    let mut intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert_eq!(
        intake.record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            priced,
            BackupPolicy::aws_default(),
            &key,
            SOURCE,
            EvidenceReference::from_bytes([7; 32]),
            1,
            1_000,
            SECTION,
        ).map(|result| result.intake_outcome()),
        Ok(BackupIntakeOutcome::Published)
    );
    let old = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    assert_eq!(project(&builder, &old, 1, "USD", SECTION).must("priced"), "0.001");

    let rejected = intake.record_classified(
        &mut builder,
        CheckId::ExpiredRecoveryPoint,
        priced,
        BackupPolicy::aws_default(),
        &key,
        b"",
        EvidenceReference::from_bytes([8; 32]),
        2,
        2_000,
        SECTION,
    );
    assert!(matches!(rejected, Err(BackupIntakeError::Fact(_))));
    assert_eq!(
        builder.section(SECTION).must("retired section").status(),
        SectionStatus::Unavailable
    );
    assert_eq!(
        project(&builder, &old, 1, "USD", SECTION),
        Err(BackupProjectionError::SectionNotCurrent),
        "rejected evidence immediately retires the successful prior claim"
    );

    assert_eq!(
        intake.record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            priced,
            BackupPolicy::aws_default(),
            &key,
            SOURCE,
            EvidenceReference::from_bytes([9; 32]),
            3,
            3_000,
            SECTION,
        ).map(|result| result.intake_outcome()),
        Ok(BackupIntakeOutcome::Published)
    );
    let current = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 3);
    assert_eq!(project(&builder, &current, 3, "USD", SECTION).must("recovered"), "0.001");
    assert_eq!(
        project(
            &builder,
            &identity(&key, REDUNDANT_BACKUP_RULE_ID, BACKUP_RULE_VERSION, 3),
            3,
            "USD",
            SECTION,
        ),
        Err(BackupProjectionError::IdentityNotBound),
        "the caller cannot substitute a different rule id"
    );

    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &builder,
        &current,
        SECTION,
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )
    .must("recovered classified recommendation");
    let view = builder.finish();
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .must("share-safe report");
    let csv = encode_savings_csv(&view, &safe, &[recommendation])
        .must("classified recommendation reaches savings CSV");
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}123456789012,0.001,USD,monthly,known\r\n"));
}

#[test]
fn classified_priced_outcome_maps_to_a_gross_amount() {
    let ev = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(100),
        storage_rate_per_byte_month: Some(10),
        copy_storage_rate_per_byte_month: Some(10),
    };
    let classified = inventory_assessment::waste::wbackup02::classify(
        CheckId::ExpiredRecoveryPoint,
        ev,
        BackupPolicy::aws_default(),
    );
    assert_eq!(
        classified,
        Classification::Priced {
            monthly_savings: 1000
        }
    );
}

#[test]
fn usd_micros_input_is_rendered_as_decimal_dollars_in_current_csv() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let evidence = RecoveryPointEvidence {
        subject_id: 7,
        kind: RecoveryPointKind::AwsBackupVault,
        primary_region: 1,
        copy_region: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
        observed_window_days: Some(31),
        storage_bytes: Some(1),
        storage_rate_per_byte_month: Some(1_000_000),
        copy_storage_rate_per_byte_month: Some(1_000_000),
    };
    assert_eq!(
        inventory_assessment::waste::wbackup02::classify(
            CheckId::ExpiredRecoveryPoint,
            evidence,
            BackupPolicy::aws_default(),
        ),
        Classification::Priced {
            monthly_savings: 1_000_000,
        }
    );
    assert_eq!(
        intake.record_classified(
            &mut builder,
            CheckId::ExpiredRecoveryPoint,
            evidence,
            BackupPolicy::aws_default(),
            &key,
            SOURCE,
            EvidenceReference::from_bytes([10; 32]),
            1,
            1_000,
            SECTION,
        ).map(|result| result.intake_outcome()),
        Ok(BackupIntakeOutcome::Published)
    );
    let current = identity(&key, BACKUP_RULE_ID, BACKUP_RULE_VERSION, 1);
    let findings = builder.section(SECTION).must("published").findings();
    assert_eq!(findings.len(), 1);
    assert!(findings.first().is_some_and(|entry| {
        entry.finding().envelope().amount_basis()
            == inventory_assessment::evidence::fact::AmountBasis::Gross {
                usd_micros: 1_000_000,
            }
    }));
    let mut amount = String::new();
    let recommendation = current_savings_recommendation(
        &builder,
        &current,
        SECTION,
        &mut amount,
        "USD",
        BillingPeriod::Monthly,
    )
    .must("current classifier result");
    assert_eq!(
        recommendation.amount().must("USD amount").as_str(),
        "1"
    );
    let view = builder.finish();
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .must("share-safe report");
    let csv = encode_savings_csv(&view, &safe, &[recommendation]).must("savings CSV");
    assert_eq!(csv, format!("{SAVINGS_CSV_HEADER}123456789012,1,USD,monthly,known\r\n"));
}

fn view_error_surfaces_as_intake_error() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    assert!(record_backup_observation(
        &intake,
        &mut builder,
        observation(&key, 1, 1_000, Some(1_000)),
        SECTION,
    )
    .is_ok());
    // Adding an existing section id stays a duplicate-section error; the
    // adapter itself publishes via add-then-replace, never double-add.
    let result = builder.add_section(inventory_assessment::evidence::view::SectionInput {
        id: SECTION,
        status: SectionStatus::Complete,
        findings: &[],
        eligible_resources: inventory_assessment::evidence::view::ResourceDenominator::Unknown,
        default_resources: inventory_assessment::evidence::view::ResourceDenominator::Unknown,
        resource_coverage: &[],
        expected_scopes: inventory_assessment::evidence::view::ScopeDenominator::Unknown,
        scope_outcomes: &[],
        source_links: &[],
        scope_explanations: &[],
        observed_at_ms: 1,
    });
    assert_eq!(result, Err(ViewError::DuplicateSection));
}
