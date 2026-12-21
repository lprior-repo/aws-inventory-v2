#![cfg(not(inventory_verus))]

//! wbackup05 production boundary tests: the real savings CSV API
//! (`report::csv::savings`) projected from the wbackup05 core through the
//! public `priced_recommendation` entry point, over real findings, views and
//! share-safe reports. No fabricated pricing; an unknown, excluded or
//! below-threshold outcome never becomes a zero or a savings row.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wbackup05::{
    AbsenceProofStatus, BackupEvidence, BackupKind, CheckId, Classification,
    ClusterOwnershipStatus, EvidenceUnavailable, ObservationInterval, ObservationStatus,
    ProtectionStatus, RecommendationError, RetentionStatus, VaultLockStatus, assess,
    priced_recommendation,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const THRESHOLD: i128 = 100;
const LOOKBACK: i128 = 30;
const PERIOD: u64 = 17;

fn key() -> ResourceKey {
    ResourceKey {
        account: AccountId::parse("123456789012").expect("fixed account id"),
        region: Region::parse("us-east-1").expect("fixed region"),
        kind: Kind::parse("AWS::EC2::Instance").expect("fixed kind"),
        id: ResourceId::parse("i-0abc1234").expect("fixed resource id"),
    }
}

/// Real report finding carrying the recovery point as subject and a proven
/// amount basis; the priced quantity itself comes from the wbackup05 core.
fn report_finding(subject: &[u8], rule: &[u8]) -> Result<Finding, Box<dyn Error>> {
    report_finding_from(subject, rule, b"backup://recovery-points")
}

fn report_finding_from(
    subject: &[u8],
    rule: &[u8],
    evidence_source: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, b"aws/123456789012")?,
        CoverageClass::Fresh,
        ReasonCode::None,
        1_735_689_600_000,
        1000,
        AmountBasis::Gross {
            usd_micros: 12_500_000_000,
        },
    )?;
    Ok(Finding::new(
        rule,
        b"1",
        subject,
        evidence_source,
        EvidenceReference::from_bytes([21; 32]),
        PERIOD,
        envelope,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        finding.evidence_source(),
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wbackup05",
        status: SectionStatus::Complete,
        findings: &[finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(key, finding.evidence_source())],
        scope_explanations: &[],
        observed_at_ms: 1_735_689_600_000,
    })?;
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = if cost_consent {
        RedactionPolicy::new(&accounts, &resources, &contacts).with_cost_consent()
    } else {
        RedactionPolicy::new(&accounts, &resources, &contacts)
    };
    Ok(share_view(view, &policy)?)
}

fn priced_orphan() -> BackupEvidence<'static> {
    BackupEvidence {
        recovery_point_id: Some("22"),
        dependency_scope: Some("backup://recovery-points"),
        kind: Some(BackupKind::ClusterSnapshot),
        observation_interval: Some(ObservationInterval {
            started_at_ms: 0,
            observed_at_ms: 45 * 86_400_000,
        }),
        observation_status: ObservationStatus::Complete,
        stored_gib: Some(500),
        rate: Some(ScopedMonthlyRate::new(
            25,
            2,
            "USD",
            "backup://recovery-points",
            0,
            i64::MAX,
            "fixture:published-backup-price",
        )?),
        vault_lock_status: VaultLockStatus::Disabled,
        cluster_absence_proof_status: AbsenceProofStatus::Trusted,
        cluster_ownership_status: ClusterOwnershipStatus::Absent,
        protection_status: ProtectionStatus::None,
        retention_status: RetentionStatus::None,
    }
}

fn monthly_recommendation<'a>(
    finding_view: inventory_assessment::evidence::view::FindingView<'a>,
    currency: &'a str,
    amount_out: &'a mut String,
) -> Result<
    Option<inventory_assessment::report::csv::savings::SavingsRecommendationInput<'a>>,
    Box<dyn Error>,
> {
    Ok(priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        priced_orphan(),
        THRESHOLD,
        LOOKBACK,
        finding_view,
        currency,
        BillingPeriod::Monthly,
        amount_out,
    )?)
}

#[test]
fn priced_finding_and_duplicate_observation_project_one_row_per_assessment()
-> Result<(), Box<dyn Error>> {
    let key = key();
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::new();
    let recommendation = monthly_recommendation(finding_view, "USD", &mut amount_out)?
        .ok_or("priced finding must project")?;
    assert_eq!(recommendation.finding_id(), finding_view.stable_id());
    assert_eq!(recommendation.evidence_period(), PERIOD);
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n"),
    );

    let mut duplicate_amount_out = String::new();
    let duplicate = monthly_recommendation(finding_view, "USD", &mut duplicate_amount_out)?
        .ok_or("duplicate observation must project")?;
    let duplicate_csv = encode_savings_csv(&view, &safe, &[duplicate])?;
    assert_eq!(duplicate_csv, csv);
    assert_eq!(duplicate_csv.matches("123456789012,125.00").count(), 1);
    Ok(())
}

#[test]
fn unknown_and_excluded_findings_project_no_row() -> Result<(), Box<dyn Error>> {
    let key = key();
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;

    // Protection, retention, and locks block cleanup without a partial amount.
    for excluded in [
        BackupEvidence {
            protection_status: ProtectionStatus::Enforced,
            ..priced_orphan()
        },
        BackupEvidence {
            retention_status: RetentionStatus::Locked,
            ..priced_orphan()
        },
        BackupEvidence {
            vault_lock_status: VaultLockStatus::Enabled,
            ..priced_orphan()
        },
        BackupEvidence {
            vault_lock_status: VaultLockStatus::NotConfigured,
            ..priced_orphan()
        },
    ] {
        let assessment = assess(excluded, THRESHOLD, LOOKBACK);
        assert_eq!(assessment.findings[1].outcome, Classification::Excluded);
        let mut amount_out = String::from("stale");
        let excluded_recommendation = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            excluded,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        )?;
        assert!(excluded_recommendation.is_none());
        assert!(amount_out.is_empty());
    }

    // Unknown or actively unmatched evidence never becomes a row or a zero.
    let missing = Classification::NotAssessed(EvidenceUnavailable::MissingEvidence);
    let active = BackupEvidence {
        cluster_ownership_status: ClusterOwnershipStatus::Active,
        ..priced_orphan()
    };
    let rejected_cases = [
        (
            BackupEvidence {
                stored_gib: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                observation_interval: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                dependency_scope: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                kind: None,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                kind: Some(BackupKind::RecoveryPoint),
                ..priced_orphan()
            },
            Classification::NotMatched,
        ),
        (active, Classification::NotMatched),
        (
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Enabled,
                ..active
            },
            Classification::NotMatched,
        ),
        (
            BackupEvidence {
                protection_status: ProtectionStatus::Enforced,
                ..active
            },
            Classification::NotMatched,
        ),
        (
            BackupEvidence {
                retention_status: RetentionStatus::Locked,
                ..active
            },
            Classification::NotMatched,
        ),
        (
            BackupEvidence {
                observation_status: ObservationStatus::Missing,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                protection_status: ProtectionStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                retention_status: RetentionStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                cluster_absence_proof_status: AbsenceProofStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                cluster_ownership_status: ClusterOwnershipStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Unknown,
                ..priced_orphan()
            },
            missing,
        ),
        (
            BackupEvidence {
                vault_lock_status: VaultLockStatus::Unknown,
                ..active
            },
            missing,
        ),
    ];
    for (rejected, expected) in rejected_cases {
        assert_eq!(
            assess(rejected, THRESHOLD, LOOKBACK).findings[1].outcome,
            expected
        );
        let mut amount_out = String::from("stale");
        let recommendation = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            rejected,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        )?;
        assert!(recommendation.is_none());
        assert!(amount_out.is_empty());
    }
    Ok(())
}

#[test]
fn vault_hygiene_boundary_preserves_its_explicit_unpriced_reason() -> Result<(), Box<dyn Error>> {
    let evidence = BackupEvidence {
        kind: Some(BackupKind::RecoveryPoint),
        vault_lock_status: VaultLockStatus::Enabled,
        ..priced_orphan()
    };
    let assessment = assess(evidence, THRESHOLD, LOOKBACK);
    let vault = &assessment.findings[0];
    let orphan = &assessment.findings[1];
    assert_eq!(vault.check_id, CheckId::VaultLockExcludedCleanup.as_str());
    assert_eq!(vault.outcome, Classification::Excluded);
    assert!(vault.unpriced_reason.is_some());
    assert_eq!(orphan.outcome, Classification::NotMatched);

    let key = key();
    let finding = report_finding(b"backup://rp/22", b"backup.vault_lock_excluded_cleanup")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let recommendation = priced_recommendation(
        CheckId::VaultLockExcludedCleanup,
        evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?;
    assert!(recommendation.is_none());
    assert!(amount_out.is_empty());
    let safe = safe_report(&view, true)?;
    assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn valid_then_rejected_then_recovered_keeps_one_row_per_subject() -> Result<(), Box<dyn Error>> {
    let key = key();

    // Valid: a priced orphan projects exactly one real savings row.
    let valid_finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let valid_view = view_for(&valid_finding, &key)?;
    let valid_finding_view = valid_view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::new();
    let valid_recommendation = monthly_recommendation(valid_finding_view, "USD", &mut amount_out)?
        .ok_or("valid case must project")?;
    let valid_safe = safe_report(&valid_view, true)?;
    assert_eq!(
        encode_savings_csv(&valid_view, &valid_safe, &[valid_recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n"),
    );

    // Rejected immediately after: without trusted cluster-absence proof the
    // affected ID is unknown. No row or partial amount survives from the valid case.
    let mut rejected_ev = priced_orphan();
    rejected_ev.cluster_absence_proof_status = AbsenceProofStatus::Unknown;
    let rejected_assessment = assess(rejected_ev, THRESHOLD, LOOKBACK);
    assert_eq!(
        rejected_assessment.findings[1].outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingEvidence)
    );
    let rejected_finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let rejected_view = view_for(&rejected_finding, &key)?;
    let rejected_finding_view = rejected_view
        .findings()
        .next()
        .ok_or("view has no finding")?;
    let mut rejected_amount_out = String::from("stale");
    let rejected_recommendation = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        rejected_ev,
        THRESHOLD,
        LOOKBACK,
        rejected_finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut rejected_amount_out,
    )?;
    assert!(rejected_recommendation.is_none());
    assert!(rejected_amount_out.is_empty());
    let rejected_safe = safe_report(&rejected_view, true)?;
    let rejected_csv = encode_savings_csv(&rejected_view, &rejected_safe, &[])?;
    assert_eq!(rejected_csv, SAVINGS_CSV_HEADER);
    assert!(!rejected_csv.contains(UNKNOWN_SAVINGS_COVERAGE));

    // Recovered: the same valid evidence again projects the same row.
    let recovered_finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let recovered_view = view_for(&recovered_finding, &key)?;
    let recovered_finding_view = recovered_view
        .findings()
        .next()
        .ok_or("view has no finding")?;
    let mut amount_out = String::new();
    let recovered_recommendation =
        monthly_recommendation(recovered_finding_view, "USD", &mut amount_out)?
            .ok_or("recovered case must project")?;
    let recovered_safe = safe_report(&recovered_view, true)?;
    assert_eq!(
        encode_savings_csv(
            &recovered_view,
            &recovered_safe,
            &[recovered_recommendation]
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n"),
    );
    Ok(())
}

#[test]
fn exact_threshold_projects_only_qualifying_amounts() -> Result<(), Box<dyn Error>> {
    let key = key();
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;

    for (stored_gib, expected) in [(9, None), (10, Some("1.00")), (11, Some("1.10"))] {
        let mut evidence = priced_orphan();
        evidence.stored_gib = Some(stored_gib);
        evidence.rate = Some(ScopedMonthlyRate::new(
            10,
            2,
            "USD",
            "backup://recovery-points",
            0,
            i64::MAX,
            "fixture:published-backup-price",
        )?);
        let mut amount_out = String::from("stale");
        let recommendation = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            evidence,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        )?;
        match (recommendation, expected) {
            (Some(recommendation), Some(expected)) => {
                assert_eq!(
                    recommendation.amount().map(|amount| amount.as_str()),
                    Some(expected)
                );
            }
            (None, None) => assert!(amount_out.is_empty()),
            _ => panic!("unexpected threshold projection"),
        }
    }
    Ok(())
}

#[test]
fn mismatched_evidence_links_are_rejected_without_partial_amounts() -> Result<(), Box<dyn Error>> {
    let key = key();
    let cases: [(&[u8], &[u8], &[u8]); 3] = [
        (
            b"backup://rp/other",
            b"backup.orphaned_cluster_snapshot",
            b"backup://recovery-points",
        ),
        (
            b"backup://rp/22",
            b"backup.vault_lock_excluded_cleanup",
            b"backup://recovery-points",
        ),
        (
            b"backup://rp/22",
            b"backup.orphaned_cluster_snapshot",
            b"backup://other-scope",
        ),
    ];
    for (subject, rule, source) in cases {
        let finding = report_finding_from(subject, rule, source)?;
        let view = view_for(&finding, &key)?;
        let finding_view = view.findings().next().ok_or("view has no finding")?;
        let mut amount_out = String::from("stale");
        let result = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            priced_orphan(),
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut amount_out,
        );
        assert!(matches!(
            result,
            Err(RecommendationError::EvidenceLinkMismatch)
        ));
        assert!(amount_out.is_empty());
    }
    Ok(())
}

#[test]
fn invalid_currency_leaves_no_partial_amount() -> Result<(), Box<dyn Error>> {
    let key = key();
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let result = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        priced_orphan(),
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "usd",
        BillingPeriod::Monthly,
        &mut amount_out,
    );
    assert!(matches!(result, Err(RecommendationError::SavingsInput(_))));
    assert!(amount_out.is_empty());
    Ok(())
}

#[test]
fn scoped_pricing_is_required_before_boundary_publication() -> Result<(), Box<dyn Error>> {
    let key = key();
    let finding = report_finding(b"backup://rp/22", b"backup.orphaned_cluster_snapshot")?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::from("stale");
    let mut evidence = priced_orphan();
    evidence.rate = None;
    assert_eq!(
        assess(evidence, THRESHOLD, LOOKBACK).findings[1].outcome,
        Classification::NotAssessed(EvidenceUnavailable::MissingPrice)
    );
    let result = priced_recommendation(
        CheckId::OrphanedClusterSnapshot,
        evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    );
    assert!(matches!(
        result,
        Err(RecommendationError::MissingPricingEvidence)
    ));
    assert!(amount_out.is_empty());

    for (invalid, requested_currency) in [
        (
            ScopedMonthlyRate {
                dependency_scope: "other-scope",
                ..priced_orphan().rate.unwrap()
            },
            "USD",
        ),
        (
            ScopedMonthlyRate {
                currency: "EUR",
                ..priced_orphan().rate.unwrap()
            },
            "USD",
        ),
        (
            ScopedMonthlyRate {
                fractional_digits: 11,
                ..priced_orphan().rate.unwrap()
            },
            "USD",
        ),
    ] {
        let evidence = BackupEvidence {
            rate: Some(invalid),
            ..priced_orphan()
        };
        assert_eq!(
            assess(evidence, THRESHOLD, LOOKBACK).findings[1].outcome,
            Classification::NotAssessed(EvidenceUnavailable::InvalidPricingEvidence)
        );
        amount_out.push_str("stale");
        let result = priced_recommendation(
            CheckId::OrphanedClusterSnapshot,
            evidence,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            requested_currency,
            BillingPeriod::Monthly,
            &mut amount_out,
        );
        assert!(result.is_ok());
        assert!(result.unwrap().is_none());
        assert!(amount_out.is_empty());
    }
    Ok(())
}
