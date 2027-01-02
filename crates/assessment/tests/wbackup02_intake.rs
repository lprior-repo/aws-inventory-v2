#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::evidence::fact::EvidenceReference;
use inventory_assessment::evidence::view::{SectionStatus, ViewBuilder};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, share_view};
use inventory_assessment::waste::wbackup01::{EconomicEffect, NoEconomicClaimReason};
use inventory_assessment::waste::wbackup02::intake::{
    BACKUP_RULE_ID, BACKUP_RULE_VERSION, BackupFindingIdentity, BackupIntake, BackupIntakeOutcome,
    BackupProjectionError, ClassifiedRecord, REDUNDANT_BACKUP_RULE_ID,
    current_savings_recommendation, resource_key,
};
use inventory_assessment::waste::wbackup02::{
    BackupPolicy, CheckId, Classification, ExclusionReason, NotAssessedReason,
    RecoveryPointEvidence, RecoveryPointKind,
};

trait Must<T> {
    fn must(self, reason: &str) -> T;
}

impl<T, E: std::fmt::Debug> Must<T> for Result<T, E> {
    fn must(self, reason: &str) -> T {
        match self {
            Ok(value) => value,
            Err(error) => panic!("{reason}: {error:?}"),
        }
    }
}

impl<T> Must<T> for Option<T> {
    fn must(self, reason: &str) -> T {
        match self {
            Some(value) => value,
            None => panic!("{reason}: missing value"),
        }
    }
}

fn key() -> inventory_core::inventory::ResourceKey {
    resource_key(
        "123456789012",
        "us-east-1",
        "AWS::Backup::RecoveryPoint",
        "rp-1",
    )
    .must("valid resource key")
}

fn evidence() -> RecoveryPointEvidence {
    RecoveryPointEvidence {
        subject: key(),
        kind: RecoveryPointKind::AwsBackupVault,
        copy_subject: None,
        copy_region_dr_role: None,
        copy_region_inventory_complete: None,
        legal_hold: Some(false),
        vault_lock: Some(false),
        lifecycle_configured: Some(true),
        days_since_expiry: Some(45),
    }
}

#[test]
fn classified_backup_observation_is_hygiene_only_and_emits_no_savings_amount() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let result = intake
        .record_classified(
            &mut builder,
            ClassifiedRecord {
                check: CheckId::ExpiredRecoveryPoint,
                evidence: evidence(),
                policy: BackupPolicy::aws_default(),
                resource: &key,
                evidence_source: b"backup:DescribeRecoveryPoint",
                evidence_reference: EvidenceReference::from_bytes([6; 32]),
                period: 1,
                observed_at_ms: 1_000,
                section_id: "wbackup02.current",
            },
        )
        .must("record classified backup observation");

    assert_eq!(result.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(result.classification(), Classification::Finding);
    assert_eq!(
        result.economic_effect(),
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    let section = builder
        .section("wbackup02.current")
        .must("published section");
    assert_eq!(section.status(), SectionStatus::Partial);
    assert_eq!(section.findings().len(), 1);

    let identity = BackupFindingIdentity {
        rule_id: BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    let recommendation = current_savings_recommendation(
        &builder,
        &identity,
        "wbackup02.current",
        "USD",
        BillingPeriod::Monthly,
    )
    .must("current hygiene finding");
    assert_eq!(recommendation.amount(), None);

    let view = builder.finish();
    let safe = share_view(
        &view,
        &RedactionPolicy::new(&[], &[], &[]).with_cost_consent(),
    )
    .must("share-safe report");
    let csv = encode_savings_csv(&view, &safe, &[recommendation]).must("savings CSV");
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
}

#[test]
fn current_savings_requires_usd_and_monthly() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let result = intake
        .record_classified(
            &mut builder,
            ClassifiedRecord {
                check: CheckId::ExpiredRecoveryPoint,
                evidence: evidence(),
                policy: BackupPolicy::aws_default(),
                resource: &key,
                evidence_source: b"backup:DescribeRecoveryPoint",
                evidence_reference: EvidenceReference::from_bytes([6; 32]),
                period: 1,
                observed_at_ms: 1_000,
                section_id: "wbackup02.current",
            },
        )
        .must("record classified backup observation");
    assert_eq!(result.intake_outcome(), BackupIntakeOutcome::Published);
    let identity = BackupFindingIdentity {
        rule_id: BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "wbackup02.current",
            "EUR",
            BillingPeriod::Monthly
        ),
        Err(BackupProjectionError::UnsupportedCurrency)
    );
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "wbackup02.current",
            "USD",
            BillingPeriod::Annual
        ),
        Err(BackupProjectionError::UnsupportedBillingPeriod)
    );
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "wbackup02.current",
            "usd",
            BillingPeriod::Monthly
        ),
        Err(BackupProjectionError::UnsupportedCurrency)
    );
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "wbackup02.current",
            "EUR",
            BillingPeriod::Annual
        ),
        Err(BackupProjectionError::UnsupportedCurrency)
    );
    assert!(
        current_savings_recommendation(
            &builder,
            &identity,
            "wbackup02.current",
            "USD",
            BillingPeriod::Monthly
        )
        .is_ok()
    );
}

#[test]
fn redundant_copy_uses_separate_rule_identity_and_hygiene_effect() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let redundant = RecoveryPointEvidence {
        copy_subject: Some(
            resource_key(
                "123456789012",
                "us-west-2",
                "AWS::Backup::RecoveryPoint",
                "rp-1",
            )
            .must("cross-region copy key"),
        ),
        copy_region_dr_role: Some(false),
        copy_region_inventory_complete: Some(true),
        ..evidence()
    };
    let result = intake
        .record_classified(
            &mut builder,
            ClassifiedRecord {
                check: CheckId::RedundantCrossRegionCopy,
                evidence: redundant,
                policy: BackupPolicy {
                    redundant_copy_policy_enabled: true,
                    ..BackupPolicy::aws_default()
                },
                resource: &key,
                evidence_source: b"backup:ListRecoveryPointsByBackupVault",
                evidence_reference: EvidenceReference::from_bytes([7; 32]),
                period: 1,
                observed_at_ms: 1_000,
                section_id: "wbackup02.redundant",
            },
        )
        .must("record redundant copy observation");
    assert_eq!(result.classification(), Classification::Finding);
    assert_eq!(
        result.economic_effect(),
        EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::HygieneOnly)
    );
    let identity = BackupFindingIdentity {
        rule_id: REDUNDANT_BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    let recommendation = current_savings_recommendation(
        &builder,
        &identity,
        "wbackup02.redundant",
        "USD",
        BillingPeriod::Monthly,
    )
    .must("current redundant finding");
    assert_eq!(recommendation.amount(), None);
}

#[test]
fn rejected_classification_retires_a_previously_published_section() {
    let key = key();
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let published = intake
        .record_classified(
            &mut builder,
            ClassifiedRecord {
                check: CheckId::ExpiredRecoveryPoint,
                evidence: evidence(),
                policy: BackupPolicy::aws_default(),
                resource: &key,
                evidence_source: b"backup:DescribeRecoveryPoint",
                evidence_reference: EvidenceReference::from_bytes([11; 32]),
                period: 1,
                observed_at_ms: 1_000,
                section_id: "wbackup02.current",
            },
        )
        .must("publish valid finding");
    assert_eq!(published.intake_outcome(), BackupIntakeOutcome::Published);

    let mut missing_lifecycle = evidence();
    missing_lifecycle.lifecycle_configured = None;
    let rejected = intake
        .record_classified(
            &mut builder,
            ClassifiedRecord {
                check: CheckId::ExpiredRecoveryPoint,
                evidence: missing_lifecycle,
                policy: BackupPolicy::aws_default(),
                resource: &key,
                evidence_source: b"backup:DescribeRecoveryPoint",
                evidence_reference: EvidenceReference::from_bytes([12; 32]),
                period: 1,
                observed_at_ms: 2_000,
                section_id: "wbackup02.current",
            },
        )
        .must("retire result when required evidence is missing");

    assert_eq!(
        rejected.classification(),
        Classification::NotAssessed(
            inventory_assessment::waste::wbackup02::NotAssessedReason::MissingLifecycleConfig
        )
    );
    assert_eq!(rejected.intake_outcome(), BackupIntakeOutcome::NotPublished);
    assert_eq!(
        builder
            .section("wbackup02.current")
            .must("retired section")
            .status(),
        SectionStatus::Unavailable
    );
    let identity = BackupFindingIdentity {
        rule_id: BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "wbackup02.current",
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::SectionNotCurrent)
    );
}

#[test]
fn mismatched_recovery_point_is_rejected_then_exact_key_recovers() {
    let resource = key();
    let other = resource_key(
        "123456789012",
        "us-east-1",
        "AWS::Backup::RecoveryPoint",
        "rp-2",
    )
    .must("different recovery-point key");
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();

    let rejected = intake
        .record_classified(
            &mut builder,
            ClassifiedRecord {
                check: CheckId::ExpiredRecoveryPoint,
                evidence: evidence(),
                policy: BackupPolicy::aws_default(),
                resource: &other,
                evidence_source: b"backup:DescribeRecoveryPoint",
                evidence_reference: EvidenceReference::from_bytes([21; 32]),
                period: 1,
                observed_at_ms: 1_000,
                section_id: "wbackup02.identity",
            },
        )
        .must("reject mismatched recovery-point identity");
    assert_eq!(
        rejected.classification(),
        Classification::NotAssessed(NotAssessedReason::ResourceIdentityMismatch)
    );
    assert_eq!(rejected.intake_outcome(), BackupIntakeOutcome::NotPublished);
    assert!(builder.section("wbackup02.identity").is_none());

    let recovered = intake
        .record_classified(
            &mut builder,
            ClassifiedRecord {
                check: CheckId::ExpiredRecoveryPoint,
                evidence: evidence(),
                policy: BackupPolicy::aws_default(),
                resource: &resource,
                evidence_source: b"backup:DescribeRecoveryPoint",
                evidence_reference: EvidenceReference::from_bytes([22; 32]),
                period: 1,
                observed_at_ms: 2_000,
                section_id: "wbackup02.identity",
            },
        )
        .must("publish matching recovery-point identity");
    assert_eq!(recovered.classification(), Classification::Finding);
    assert_eq!(recovered.intake_outcome(), BackupIntakeOutcome::Published);
    assert_eq!(
        builder
            .section("wbackup02.identity")
            .must("recovered section")
            .status(),
        SectionStatus::Partial
    );
}

#[test]
fn identity_mismatch_on_account_or_kind_is_rejected() {
    let intake = BackupIntake::new();
    let mut builder = ViewBuilder::new();
    let other_account = resource_key(
        "210987654321",
        "us-east-1",
        "AWS::Backup::RecoveryPoint",
        "rp-1",
    )
    .must("other account key");
    let other_kind = resource_key("123456789012", "us-east-1", "AWS::EC2::Snapshot", "rp-1")
        .must("other kind key");
    for resource in [&other_account, &other_kind] {
        let rejected = intake
            .record_classified(
                &mut builder,
                ClassifiedRecord {
                    check: CheckId::ExpiredRecoveryPoint,
                    evidence: evidence(),
                    policy: BackupPolicy::aws_default(),
                    resource,
                    evidence_source: b"backup:DescribeRecoveryPoint",
                    evidence_reference: EvidenceReference::from_bytes([31; 32]),
                    period: 1,
                    observed_at_ms: 1_000,
                    section_id: "wbackup02.identity",
                },
            )
            .must("reject identity mismatch");
        assert_eq!(
            rejected.classification(),
            Classification::NotAssessed(NotAssessedReason::ResourceIdentityMismatch)
        );
        assert_eq!(rejected.intake_outcome(), BackupIntakeOutcome::NotPublished);
        assert!(builder.section("wbackup02.identity").is_none());
    }
}

#[test]
fn current_savings_projection_requires_a_published_matching_finding() {
    let key = key();
    let builder = ViewBuilder::new();
    let identity = BackupFindingIdentity {
        rule_id: BACKUP_RULE_ID,
        rule_version: BACKUP_RULE_VERSION,
        resource: &key,
        period: 1,
    };
    assert_eq!(
        current_savings_recommendation(
            &builder,
            &identity,
            "missing",
            "USD",
            BillingPeriod::Monthly,
        ),
        Err(BackupProjectionError::SectionNotCurrent)
    );
}

#[test]
fn non_finding_classifications_are_not_published_and_retire_the_section() {
    let key = key();
    let dr_copy = resource_key(
        "123456789012",
        "us-west-2",
        "AWS::Backup::RecoveryPoint",
        "rp-1",
    )
    .must("dr copy key");
    let legal_hold = RecoveryPointEvidence {
        legal_hold: Some(true),
        ..evidence()
    };
    let vault_lock = RecoveryPointEvidence {
        vault_lock: Some(true),
        ..evidence()
    };
    let dr_role = RecoveryPointEvidence {
        copy_subject: Some(dr_copy),
        copy_region_dr_role: Some(true),
        copy_region_inventory_complete: Some(true),
        ..evidence()
    };
    let below_threshold = RecoveryPointEvidence {
        days_since_expiry: Some(30),
        ..evidence()
    };
    let manual_snapshot = RecoveryPointEvidence {
        kind: RecoveryPointKind::ManualSnapshot,
        ..evidence()
    };
    let redundant_policy = BackupPolicy {
        redundant_copy_policy_enabled: true,
        ..BackupPolicy::aws_default()
    };
    let cases = [
        (
            "legal hold",
            CheckId::ExpiredRecoveryPoint,
            legal_hold,
            BackupPolicy::aws_default(),
            Classification::Excluded(ExclusionReason::LegalHold),
        ),
        (
            "vault lock",
            CheckId::ExpiredRecoveryPoint,
            vault_lock,
            BackupPolicy::aws_default(),
            Classification::Excluded(ExclusionReason::VaultLock),
        ),
        (
            "dr role",
            CheckId::RedundantCrossRegionCopy,
            dr_role,
            redundant_policy,
            Classification::Excluded(ExclusionReason::DrRole),
        ),
        (
            "below threshold",
            CheckId::ExpiredRecoveryPoint,
            below_threshold,
            BackupPolicy::aws_default(),
            Classification::BelowThreshold {
                days_since_expiry: 30,
            },
        ),
        (
            "manual snapshot",
            CheckId::ExpiredRecoveryPoint,
            manual_snapshot,
            BackupPolicy::aws_default(),
            Classification::NotEligible,
        ),
    ];
    for (name, check, rejected_evidence, policy, expected) in cases {
        let intake = BackupIntake::new();
        let mut builder = ViewBuilder::new();
        let published = intake
            .record_classified(
                &mut builder,
                ClassifiedRecord {
                    check: CheckId::ExpiredRecoveryPoint,
                    evidence: evidence(),
                    policy: BackupPolicy::aws_default(),
                    resource: &key,
                    evidence_source: b"backup:DescribeRecoveryPoint",
                    evidence_reference: EvidenceReference::from_bytes([41; 32]),
                    period: 1,
                    observed_at_ms: 1_000,
                    section_id: "wbackup02.current",
                },
            )
            .must("publish valid finding before rejection");
        assert_eq!(published.intake_outcome(), BackupIntakeOutcome::Published);
        let findings_before = intake.log().len();

        let rejected = intake
            .record_classified(
                &mut builder,
                ClassifiedRecord {
                    check,
                    evidence: rejected_evidence,
                    policy,
                    resource: &key,
                    evidence_source: b"backup:DescribeRecoveryPoint",
                    evidence_reference: EvidenceReference::from_bytes([42; 32]),
                    period: 1,
                    observed_at_ms: 2_000,
                    section_id: "wbackup02.current",
                },
            )
            .must(name);

        assert_eq!(rejected.classification(), expected, "{name}");
        assert_eq!(
            rejected.intake_outcome(),
            BackupIntakeOutcome::NotPublished,
            "{name}"
        );
        assert_eq!(intake.log().len(), findings_before, "{name}");
        assert_eq!(
            builder.section("wbackup02.current").must(name).status(),
            SectionStatus::Unavailable,
            "{name}"
        );
    }
}
