//! wbackup06 production boundary tests: the real savings CSV API
//! (`report::csv::savings`) projected from the wbackup06 core through the
//! public `priced_recommendation` entry point, over real findings, views and
//! share-safe reports. No fabricated pricing; an unknown, excluded or
//! below-threshold outcome never becomes a zero or a savings row.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    NextAction, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::wbackup06::{
    BackupEvidence, BackupKind, CheckId, Finding as BackupFinding, consume_savings_csv,
    consume_subjects, priced_component, priced_recommendation,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

const THRESHOLD: i128 = 100;
const LOOKBACK: i128 = 30;
const PERIOD: u64 = 17;

fn key(finding: &Finding) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Backup::RecoveryPoint")?,
        id: ResourceId::parse(std::str::from_utf8(finding.subject_key())?)?,
    })
}

/// Real report finding carrying the recovery point as subject and a proven
/// amount basis; the priced quantity itself comes from the wbackup06 core.
fn report_finding_with(
    subject: &[u8],
    rule: &[u8],
    eligibility: Eligibility,
    reason: ReasonCode,
    amount_basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let envelope = Envelope::new(
        EvidenceContext::known(eligibility, b"7")?,
        CoverageClass::Fresh,
        reason,
        1_735_689_600_000,
        1000,
        amount_basis,
    )?;
    Ok(Finding::new(
        rule,
        b"1",
        subject,
        b"backup://recovery-points",
        EvidenceReference::from_bytes([21; 32]),
        PERIOD,
        envelope,
    )?)
}

fn report_finding(subject: &[u8], rule: &[u8]) -> Result<Finding, Box<dyn Error>> {
    report_finding_with(
        subject,
        rule,
        Eligibility::Eligible,
        ReasonCode::None,
        AmountBasis::Gross {
            usd_micros: 125_000_000,
        },
    )
}

fn assessed_finding(
    check: CheckId,
    evidence: BackupEvidence,
) -> Result<BackupFinding, Box<dyn Error>> {
    let assessments = consume_subjects(&[evidence], THRESHOLD, LOOKBACK);
    let assessment = assessments.first().ok_or("one subject must be assessed")?;
    if assessments.len() != 1 {
        return Err("one input must produce exactly one subject".into());
    }
    Ok(match check {
        CheckId::TemporaryMigrationBackup => assessment.temporary_migration_backup,
        CheckId::ExpiredAmiArchive => assessment.expired_ami_archive,
    })
}

fn assessed_report_finding(
    check: CheckId,
    evidence: BackupEvidence,
) -> Result<(Finding, BackupFinding), Box<dyn Error>> {
    let assessed = assessed_finding(check, evidence)?;
    let (rule, subject) = match assessed {
        BackupFinding::Match {
            check_id,
            recovery_point_id,
            ..
        } => (check_id, format!("backup://rp/{recovery_point_id}")),
        _ => return Err("valid evidence must produce a matched backup finding".into()),
    };
    if priced_component(&assessed) != Some(12_500) {
        return Err("valid evidence must have an independently priced component".into());
    }
    Ok((
        report_finding(subject.as_bytes(), rule.as_bytes())?,
        assessed,
    ))
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let eligibility = finding.envelope().context().eligibility();
    let coverage = [ResourceCoverageEvidence::new(
        key,
        eligibility,
        true,
        finding.evidence_source(),
    )];
    let (eligible_resources, default_resources) = match eligibility {
        Eligibility::Eligible => (
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
        ),
        Eligibility::DefaultResource => (
            ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
        ),
        Eligibility::Unknown => (ResourceDenominator::Unknown, ResourceDenominator::Unknown),
    };
    let status = if finding.envelope().next_action() == NextAction::Assess {
        SectionStatus::Complete
    } else {
        SectionStatus::Partial
    };
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "wbackup06",
        status,
        findings: &[finding],
        eligible_resources,
        default_resources,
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

fn priced_ami_archive() -> BackupEvidence {
    BackupEvidence {
        recovery_point_id: Some(22),
        kind: Some(BackupKind::AmiArchive),
        scope_id: Some(7),
        temporary_migration: Some(false),
        migration_completed: Some(false),
        archive_expired: Some(true),
        dependent_resource_present: Some(false),
        protection_or_retention_active: Some(false),
        age_days: Some(91),
        stored_gib: Some(500),
        observed_days: Some(45),
        rate_per_gib_month: Some(25),
    }
}

fn priced_migration() -> BackupEvidence {
    BackupEvidence {
        recovery_point_id: Some(24),
        kind: Some(BackupKind::EbsSnapshot),
        scope_id: Some(7),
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

fn monthly_recommendation<'a>(
    check: CheckId,
    evidence: BackupEvidence,
    finding_view: inventory_assessment::evidence::view::FindingView<'a>,
    currency: &'a str,
    amount_out: &'a mut String,
) -> Result<
    Option<inventory_assessment::report::csv::savings::SavingsRecommendationInput<'a>>,
    Box<dyn Error>,
> {
    Ok(priced_recommendation(
        check,
        evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        currency,
        BillingPeriod::Monthly,
        amount_out,
    )?)
}

fn monthly_archive_recommendation<'a>(
    evidence: BackupEvidence,
    finding_view: inventory_assessment::evidence::view::FindingView<'a>,
    currency: &'a str,
    amount_out: &'a mut String,
) -> Result<
    Option<inventory_assessment::report::csv::savings::SavingsRecommendationInput<'a>>,
    Box<dyn Error>,
> {
    monthly_recommendation(
        CheckId::ExpiredAmiArchive,
        evidence,
        finding_view,
        currency,
        amount_out,
    )
}

fn monthly_migration_recommendation<'a>(
    evidence: BackupEvidence,
    finding_view: inventory_assessment::evidence::view::FindingView<'a>,
    currency: &'a str,
    amount_out: &'a mut String,
) -> Result<
    Option<inventory_assessment::report::csv::savings::SavingsRecommendationInput<'a>>,
    Box<dyn Error>,
> {
    monthly_recommendation(
        CheckId::TemporaryMigrationBackup,
        evidence,
        finding_view,
        currency,
        amount_out,
    )
}

#[test]
fn migration_backup_projects_real_csv_row() -> Result<(), Box<dyn Error>> {
    let (finding, assessed) =
        assessed_report_finding(CheckId::TemporaryMigrationBackup, priced_migration())?;
    let key = key(&finding)?;
    assert_eq!(priced_component(&assessed), Some(12_500));
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::new();
    assert_eq!(
        finding.rule_id(),
        CheckId::TemporaryMigrationBackup.as_str().as_bytes()
    );
    let recommendation =
        monthly_migration_recommendation(priced_migration(), finding_view, "USD", &mut amount_out)?
            .ok_or("priced migration backup must project")?;
    let safe = safe_report(&view, true)?;
    assert_eq!(recommendation.finding_id(), finding_view.stable_id());
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn expired_ami_archive_projects_real_csv_row() -> Result<(), Box<dyn Error>> {
    let (finding, assessed) =
        assessed_report_finding(CheckId::ExpiredAmiArchive, priced_ami_archive())?;
    let key = key(&finding)?;
    assert_eq!(priced_component(&assessed), Some(12_500));
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    assert_eq!(
        finding.rule_id(),
        CheckId::ExpiredAmiArchive.as_str().as_bytes()
    );
    let mut amount_out = String::new();
    let recommendation =
        monthly_archive_recommendation(priced_ami_archive(), finding_view, "USD", &mut amount_out)?
            .ok_or("priced finding must project")?;
    assert_eq!(recommendation.finding_id(), finding_view.stable_id());
    assert_eq!(recommendation.evidence_period(), PERIOD);
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n"),
    );

    // Scope is an independent binding: a matching subject from another scope
    // cannot receive the priced recovery point either.
    let mut mismatched_scope = priced_ami_archive();
    mismatched_scope.scope_id = Some(8);
    let mut mismatched_scope_amount = String::new();
    assert!(
        monthly_archive_recommendation(
            mismatched_scope,
            finding_view,
            "USD",
            &mut mismatched_scope_amount,
        )?
        .is_none()
    );
    Ok(())
}

#[test]
fn mismatched_subject_cannot_receive_recovery_point_pricing() -> Result<(), Box<dyn Error>> {
    let finding = report_finding(b"backup://rp/91", b"wbackup06.expired_ami_archive")?;
    let key = key(&finding)?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let mut amount_out = String::new();
    assert!(monthly_archive_recommendation(
        priced_ami_archive(), finding_view, "USD", &mut amount_out,
    )?.is_none());
    assert!(amount_out.is_empty());
    Ok(())
}

#[test]
fn missing_price_keeps_identity_and_recovers_at_public_consumer() -> Result<(), Box<dyn Error>> {
    let evidence = priced_ami_archive();
    let (finding, assessed) = assessed_report_finding(CheckId::ExpiredAmiArchive, evidence)?;
    assert_eq!(priced_component(&assessed), Some(12_500));
    let key = key(&finding)?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has a finding")?;
    let safe = safe_report(&view, true)?;

    let mut missing_price = evidence;
    missing_price.rate_per_gib_month = None;
    let missing = assessed_finding(CheckId::ExpiredAmiArchive, missing_price)?;
    assert!(matches!(missing, BackupFinding::Unknown {
        check_id,
        recovery_point_id: Some(22),
        scope_id: Some(7),
        reason: inventory_assessment::waste::wbackup06::NotAssessedReason::MissingPrice,
    } if check_id == CheckId::ExpiredAmiArchive.as_str()));
    assert_eq!(priced_component(&missing), None);
    let mut amount_out = String::from("stale");
    assert!(
        monthly_archive_recommendation(missing_price, finding_view, "USD", &mut amount_out,)?
            .is_none()
    );
    assert!(amount_out.is_empty());
    assert_eq!(encode_savings_csv(&view, &safe, &[])?, SAVINGS_CSV_HEADER);

    let recovered = assessed_finding(CheckId::ExpiredAmiArchive, evidence)?;
    assert!(matches!(
        recovered,
        BackupFinding::Match {
            recovery_point_id: 22,
            scope_id: 7,
            outcome: inventory_assessment::waste::wbackup06::Classification::Priced {
                monthly_savings: 12_500
            },
            ..
        }
    ));
    let mut recovered_amount = String::new();
    let recommendation =
        monthly_archive_recommendation(evidence, finding_view, "USD", &mut recovered_amount)?
            .ok_or("restored price must recover the same identified finding")?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recommendation])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n")
    );
    assert_eq!(recovered_amount, "125.00");
    Ok(())
}
#[test]
fn unknown_and_excluded_findings_project_no_row() -> Result<(), Box<dyn Error>> {
    let (finding, _) = assessed_report_finding(CheckId::ExpiredAmiArchive, priced_ami_archive())?;
    let key = key(&finding)?;
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;

    // Excluded: a dependent resource blocks cleanup, so no savings row at all.
    let mut excluded = priced_ami_archive();
    excluded.dependent_resource_present = Some(true);
    let mut amount_out = String::new();
    let excluded_recommendation = priced_recommendation(
        CheckId::ExpiredAmiArchive,
        excluded,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?;
    assert!(excluded_recommendation.is_none());

    // Unknown: without proven stored size there is no pricing and no row.
    let mut unknown = priced_ami_archive();
    unknown.stored_gib = None;
    let mut unknown_amount_out = String::new();
    let unknown_recommendation = priced_recommendation(
        CheckId::ExpiredAmiArchive,
        unknown,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut unknown_amount_out,
    )?;
    assert!(unknown_recommendation.is_none());

    let mut protected = priced_ami_archive();
    protected.protection_or_retention_active = Some(true);
    let mut protected_amount_out = String::new();
    assert!(
        priced_recommendation(
            CheckId::ExpiredAmiArchive,
            protected,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut protected_amount_out
        )?
        .is_none()
    );

    let mut missing_protection = priced_ami_archive();
    missing_protection.protection_or_retention_active = None;
    let mut missing_protection_amount_out = String::new();
    assert!(
        priced_recommendation(
            CheckId::ExpiredAmiArchive,
            missing_protection,
            THRESHOLD,
            LOOKBACK,
            finding_view,
            "USD",
            BillingPeriod::Monthly,
            &mut missing_protection_amount_out
        )?
        .is_none()
    );
    Ok(())
}

fn assert_valid_rejected_recovered(
    check: CheckId,
    valid_evidence: BackupEvidence,
    rejected_evidence: BackupEvidence,
    missing_evidence: BackupEvidence,
) -> Result<(), Box<dyn Error>> {
    let (finding, assessed) = assessed_report_finding(check, valid_evidence)?;
    let key = key(&finding)?;
    assert_eq!(priced_component(&assessed), Some(12_500));
    let view = view_for(&finding, &key)?;
    let finding_view = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let expected_csv = format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n");
    let mut amount_out = String::new();

    let valid_recommendation = priced_recommendation(
        check,
        valid_evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?
    .ok_or("valid case must project")?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[valid_recommendation])?,
        expected_csv
    );
    assert_eq!(amount_out, "125.00");

    let rejected = assessed_finding(check, rejected_evidence)?;
    assert_eq!(priced_component(&rejected), None);
    let rejected_recommendation = priced_recommendation(
        check,
        rejected_evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?;
    assert!(rejected_recommendation.is_none());
    let rejected_csv = encode_savings_csv(&view, &safe, rejected_recommendation.as_slice())?;
    assert!(amount_out.is_empty());
    assert_eq!(rejected_csv, SAVINGS_CSV_HEADER);
    assert!(!rejected_csv.contains(UNKNOWN_SAVINGS_COVERAGE));

    let recovered = assessed_finding(check, valid_evidence)?;
    assert_eq!(priced_component(&recovered), Some(12_500));
    let recovered_recommendation = priced_recommendation(
        check,
        valid_evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?
    .ok_or("recovered case must project")?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recovered_recommendation])?,
        expected_csv
    );
    assert_eq!(amount_out, "125.00");

    let missing = assessed_finding(check, missing_evidence)?;
    assert!(matches!(missing, BackupFinding::Unknown {
        reason: inventory_assessment::waste::wbackup06::NotAssessedReason::MissingEvidence,
        recovery_point_id: Some(point),
        scope_id: None,
        ..
    } if Some(point) == missing_evidence.recovery_point_id));
    assert_eq!(priced_component(&missing), None);
    let missing_recommendation = priced_recommendation(
        check,
        missing_evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?;
    assert!(missing_recommendation.is_none());
    let missing_csv = encode_savings_csv(&view, &safe, missing_recommendation.as_slice())?;
    assert!(amount_out.is_empty());
    assert_eq!(missing_csv, SAVINGS_CSV_HEADER);
    assert!(!missing_csv.contains(UNKNOWN_SAVINGS_COVERAGE));

    let recovered_after_missing_assessment = assessed_finding(check, valid_evidence)?;
    assert_eq!(
        priced_component(&recovered_after_missing_assessment),
        Some(12_500)
    );
    let recovered_after_missing = priced_recommendation(
        check,
        valid_evidence,
        THRESHOLD,
        LOOKBACK,
        finding_view,
        "USD",
        BillingPeriod::Monthly,
        &mut amount_out,
    )?
    .ok_or("recovery after missing evidence must project")?;
    assert_eq!(
        encode_savings_csv(&view, &safe, &[recovered_after_missing])?,
        expected_csv
    );
    assert_eq!(amount_out, "125.00");
    Ok(())
}

#[test]
fn valid_then_rejected_then_recovered_keeps_one_row_per_subject() -> Result<(), Box<dyn Error>> {
    let mut rejected_archive = priced_ami_archive();
    rejected_archive.dependent_resource_present = Some(true);
    let mut missing_archive = priced_ami_archive();
    missing_archive.observed_days = None;
    assert_valid_rejected_recovered(
        CheckId::ExpiredAmiArchive,
        priced_ami_archive(),
        rejected_archive,
        missing_archive,
    )?;

    let mut rejected_migration = priced_migration();
    rejected_migration.migration_completed = Some(false);
    assert!(matches!(
        assessed_finding(CheckId::TemporaryMigrationBackup, rejected_migration)?,
        BackupFinding::NoMatch { .. }
    ));
    let mut missing_migration = priced_migration();
    missing_migration.scope_id = None;
    assert_valid_rejected_recovered(
        CheckId::TemporaryMigrationBackup,
        priced_migration(),
        rejected_migration,
        missing_migration,
    )?;
    Ok(())
}

#[test]
fn batch_consumer_projects_each_policy_and_recovers_after_adverse_evidence()
-> Result<(), Box<dyn Error>> {
    for (check, evidence) in [
        (CheckId::TemporaryMigrationBackup, priced_migration()),
        (CheckId::ExpiredAmiArchive, priced_ami_archive()),
    ] {
        let (finding, assessed) = assessed_report_finding(check, evidence)?;
        assert_eq!(priced_component(&assessed), Some(12_500));
        let key = key(&finding)?;
        let view = view_for(&finding, &key)?;
        let safe = safe_report(&view, true)?;
        let expected = format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n");

        assert_eq!(
            consume_savings_csv(&[evidence], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            expected,
            "{} current priced evidence must produce one public consumer row",
            check.as_str()
        );

        let mut adverse = evidence;
        adverse.dependent_resource_present = Some(true);
        let adverse_assessment = assessed_finding(check, adverse)?;
        assert_eq!(priced_component(&adverse_assessment), None);
        assert_eq!(
            consume_savings_csv(&[adverse], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            SAVINGS_CSV_HEADER,
            "{} adverse evidence must produce no public consumer row",
            check.as_str()
        );

        let recovered = assessed_finding(check, evidence)?;
        assert_eq!(priced_component(&recovered), Some(12_500));
        assert_eq!(
            consume_savings_csv(&[evidence], &view, &safe, THRESHOLD, LOOKBACK, "USD")?,
            expected,
            "{} recovered evidence must preserve the current finding and row",
            check.as_str()
        );
    }
    Ok(())
}

#[test]
fn current_disposition_and_amount_basis_bind_each_priced_id() -> Result<(), Box<dyn Error>> {
    let expected_basis = AmountBasis::Gross {
        usd_micros: 125_000_000,
    };
    let expected_csv = format!("{SAVINGS_CSV_HEADER}123456789012,125.00,USD,monthly,known\r\n");

    for check in CheckId::ALL {
        let evidence = match check {
            CheckId::TemporaryMigrationBackup => priced_migration(),
            CheckId::ExpiredAmiArchive => priced_ami_archive(),
        };
        let point = evidence
            .recovery_point_id
            .ok_or("priced evidence has a recovery point")?;
        let subject = format!("backup://rp/{point}");
        let valid = report_finding(subject.as_bytes(), check.as_str().as_bytes())?;
        let key = key(&valid)?;
        let valid_view = view_for(&valid, &key)?;
        let valid_finding = valid_view
            .findings()
            .next()
            .ok_or("valid view has a finding")?;
        assert_eq!(valid_finding.next_action(), NextAction::Assess);

        let unknown = report_finding_with(
            subject.as_bytes(),
            check.as_str().as_bytes(),
            Eligibility::Unknown,
            ReasonCode::None,
            expected_basis,
        )?;
        let excluded = report_finding_with(
            subject.as_bytes(),
            check.as_str().as_bytes(),
            Eligibility::Eligible,
            ReasonCode::SuppressionExpired,
            expected_basis,
        )?;
        let unbound_amount = report_finding_with(
            subject.as_bytes(),
            check.as_str().as_bytes(),
            Eligibility::Eligible,
            ReasonCode::None,
            AmountBasis::Gross {
                usd_micros: 12_499_999_999,
            },
        )?;

        for (label, finding, expected_action) in [
            ("unknown", unknown, NextAction::ReviewEligibility),
            ("excluded", excluded, NextAction::ReviewSuppression),
            ("unbound amount", unbound_amount, NextAction::Assess),
        ] {
            let view = view_for(&finding, &key)?;
            let finding_view = view
                .findings()
                .next()
                .ok_or("counterexample view has a finding")?;
            assert_eq!(finding_view.next_action(), expected_action, "{label}");
            if label != "unbound amount" {
                assert_eq!(finding_view.amount_basis(), expected_basis, "{label}");
            }
            let mut amount_out = String::from("stale");
            assert!(
                monthly_recommendation(check, evidence, finding_view, "USD", &mut amount_out)?
                    .is_none(),
                "{label} view must not publish for {}",
                check.as_str(),
            );
            assert!(amount_out.is_empty(), "{label}");
        }

        let mut amount_out = String::new();
        let recovered =
            monthly_recommendation(check, evidence, valid_finding, "USD", &mut amount_out)?
                .ok_or("valid recovery must project")?;
        let safe = safe_report(&valid_view, true)?;
        assert_eq!(
            encode_savings_csv(&valid_view, &safe, &[recovered])?,
            expected_csv
        );
        assert_eq!(amount_out, "125.00");
    }
    Ok(())
}
