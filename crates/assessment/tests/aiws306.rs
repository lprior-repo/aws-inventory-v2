use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, Finding, FindingLog, ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder, scoped_resource_subject_key,
};
use inventory_assessment::report::csv::savings::{
    BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::ws306::{
    CheckId, Classification, NotAssessedReason, ObjectSignal, S3ObjectEvidence,
    S3ObjectObservation, SavingsBinding, StorageTier, TierRates, assess_object, classify,
    encode_savings_csv_for_check, record_finding,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use proptest::prelude::*;

const ARN: &str = "arn:aws:s3:us-east-1:123456789012:bucket/exports/current.csv";

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse(ARN)?,
    })
}

fn finding(
    source: &[u8],
    check: CheckId,
    amount_basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(16)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice("123456789012".as_bytes());
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, &scope)?,
        if amount_basis == AmountBasis::Absent {
            CoverageClass::NoCoverage
        } else {
            CoverageClass::Fresh
        },
        if amount_basis == AmountBasis::Absent {
            ReasonCode::FieldAbsent
        } else {
            ReasonCode::None
        },
        1_735_689_600_000,
        1000,
        amount_basis,
    )?;
    let resource = resource_key()?;
    let subject_key = scoped_resource_subject_key(&resource);
    // The subject key is the canonical scoped resource digest; the rule ID
    // carries this exact check's identity.
    Ok(Finding::new(
        check.rule_id(),
        b"2",
        &subject_key,
        source,
        EvidenceReference::from_bytes([29; 32]),
        17,
        envelope,
    )?)
}

fn view_for<'a>(
    findings: &'a [Finding],
    key: &'a ResourceKey,
    source: &'a [u8],
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        source,
    )];
    let bindings: Vec<_> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new_scoped(finding, key))
        .collect();
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "ws306",
            status,
            findings,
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
            source_links: &[(key, source)],
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_000,
        },
        &bindings,
    )?;
    Ok(builder.finish())
}

fn safe_report<'view, 'data>(
    view: &'view AssessmentView<'data>,
    cost_consent: bool,
) -> Result<ShareSafeReport<'data>, Box<dyn Error>> {
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    let policy = if cost_consent {
        policy.with_cost_consent()
    } else {
        policy
    };
    Ok(share_view(view, &policy)?)
}

/// The projected row is constructed only from classified evidence and a
/// current finding bound to its exact subject, source, ID, resource and period.
fn project(
    view: &AssessmentView<'_>,
    evidence: S3ObjectEvidence,
    check: CheckId,
    rates: TierRates,
    cost_consent: bool,
) -> Result<String, Box<dyn Error>> {
    project_at_threshold(view, evidence, check, rates, cost_consent, 100)
}

fn project_for_period(
    view: &AssessmentView<'_>,
    evidence: S3ObjectEvidence,
    check: CheckId,
    rates: TierRates,
    cost_consent: bool,
    report_period: u64,
) -> Result<String, Box<dyn Error>> {
    let finding = view
        .findings()
        .find(|finding| finding.finding().period() == report_period)
        .ok_or("view has no finding for report period")?;
    let safe = safe_report(view, cost_consent)?;
    Ok(encode_savings_csv_for_check(
        view,
        &safe,
        SavingsBinding {
            resource: finding.resource(),
            report_period,
            source: finding.finding().evidence_source(),
            finding_id: finding.stable_id(),
        },
        check,
        evidence,
        rates,
        100,
        BillingPeriod::Monthly,
    )?)
}

fn project_at_threshold(
    view: &AssessmentView<'_>,
    evidence: S3ObjectEvidence,
    check: CheckId,
    rates: TierRates,
    cost_consent: bool,
    threshold: i128,
) -> Result<String, Box<dyn Error>> {
    let finding = view.findings().next().ok_or("view has no finding")?;
    let finding_id = finding.stable_id();
    let safe = safe_report(view, cost_consent)?;
    Ok(encode_savings_csv_for_check(
        view,
        &safe,
        SavingsBinding {
            resource: finding.resource(),
            report_period: finding.finding().period(),
            source: finding.finding().evidence_source(),
            finding_id,
        },
        check,
        evidence,
        rates,
        threshold,
        BillingPeriod::Monthly,
    )?)
}

fn rates() -> TierRates {
    TierRates::unavailable()
}

fn replica(gib: i128) -> S3ObjectEvidence {
    S3ObjectEvidence {
        signal: ObjectSignal::Replica,
        age_ms: 1_000,
        observation_interval_ms: Some(1_000),
        retention_ttl_ms: None,
        replica_tier: Some(StorageTier::Standard),
        source_tier: Some(StorageTier::InfrequentAccess),
        tiered_gib: Some(gib),
    }
}

fn export(age_ms: i128, ttl: Option<i128>) -> S3ObjectEvidence {
    S3ObjectEvidence {
        signal: ObjectSignal::TemporaryExport,
        age_ms,
        observation_interval_ms: None,
        retention_ttl_ms: ttl,
        replica_tier: None,
        source_tier: None,
        tiered_gib: None,
    }
}

#[test]
fn replica_with_unavailable_quote_projects_unknown_current_period_row() -> Result<(), Box<dyn Error>>
{
    // Complete inventory without a scoped S3 offer still has no proven price.
    let classification = classify(
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        rates(),
        100,
    );
    assert_eq!(
        classification,
        Classification::NotAssessed(NotAssessedReason::MissingTierRate)
    );

    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        std::slice::from_ref(&finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    let csv = project(
        &view,
        replica(100),
        CheckId::DuplicateReplicaTierPremium,
        rates(),
        true,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn adapter_never_supplies_a_price_for_absent_or_unassessed_evidence() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        std::slice::from_ref(&finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Partial,
    )?;
    let safe = safe_report(&view, true)?;
    let selected = view.findings().next().ok_or("view has no finding")?;
    let csv = encode_savings_csv_for_check(
        &view,
        &safe,
        SavingsBinding {
            resource: &key,
            report_period: selected.finding().period(),
            source: selected.finding().evidence_source(),
            finding_id: selected.stable_id(),
        },
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        TierRates::unavailable(),
        100,
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    let still_unassessed = encode_savings_csv_for_check(
        &view,
        &safe,
        SavingsBinding {
            resource: &key,
            report_period: selected.finding().period(),
            source: selected.finding().evidence_source(),
            finding_id: selected.stable_id(),
        },
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        rates(),
        100,
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        still_unassessed,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn rejected_evidence_is_not_assessed_and_projects_no_amount() -> Result<(), Box<dyn Error>> {
    // The production adapter cannot resolve a scoped S3 rate for either tier.
    let missing_rates = TierRates::unavailable();
    let classification = classify(
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        missing_rates,
        100,
    );
    assert_eq!(
        classification,
        Classification::NotAssessed(NotAssessedReason::MissingTierRate)
    );

    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        std::slice::from_ref(&finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Partial,
    )?;
    assert_eq!(
        project(
            &view,
            replica(100),
            CheckId::DuplicateReplicaTierPremium,
            missing_rates,
            true,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn observation_interval_rejection_and_recovery_without_quote_stays_unknown()
-> Result<(), Box<dyn Error>> {
    let missing = S3ObjectEvidence {
        observation_interval_ms: None,
        ..replica(100)
    };
    let zero = S3ObjectEvidence {
        observation_interval_ms: Some(0),
        ..replica(100)
    };
    let invalid = S3ObjectEvidence {
        observation_interval_ms: Some(-1),
        ..replica(100)
    };
    assert_eq!(
        classify(CheckId::DuplicateReplicaTierPremium, missing, rates(), 100),
        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
    assert_eq!(
        classify(CheckId::DuplicateReplicaTierPremium, zero, rates(), 100),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    assert_eq!(
        classify(CheckId::DuplicateReplicaTierPremium, invalid, rates(), 100),
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    );

    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        std::slice::from_ref(&finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    let accepted = project(
        &view,
        replica(100),
        CheckId::DuplicateReplicaTierPremium,
        rates(),
        true,
    )?;
    assert_eq!(
        accepted,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    for evidence in [missing, zero, invalid] {
        assert_eq!(
            project(
                &view,
                evidence,
                CheckId::DuplicateReplicaTierPremium,
                rates(),
                true,
            )?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
        let recovered = S3ObjectEvidence {
            observation_interval_ms: Some(1_000),
            ..evidence
        };
        assert_eq!(
            project(
                &view,
                recovered,
                CheckId::DuplicateReplicaTierPremium,
                rates(),
                true,
            )?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
    }
    let counterexample = export(10_000, Some(5_000));
    assert_eq!(
        classify(
            CheckId::DuplicateReplicaTierPremium,
            counterexample,
            rates(),
            100,
        ),
        Classification::NotEligible
    );
    assert_eq!(
        project(
            &view,
            counterexample,
            CheckId::DuplicateReplicaTierPremium,
            rates(),
            true,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn typed_adapter_ignores_external_amounts_and_binds_report_identity() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        std::slice::from_ref(&finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    let safe = safe_report(&view, true)?;
    let selected = view.findings().next().ok_or("view has no finding")?;
    let binding = SavingsBinding {
        resource: &key,
        report_period: selected.finding().period(),
        source: selected.finding().evidence_source(),
        finding_id: selected.stable_id(),
    };
    assert!(
        encode_savings_csv_for_check(
            &view,
            &safe,
            SavingsBinding {
                report_period: binding.report_period.saturating_add(1),
                ..binding
            },
            CheckId::DuplicateReplicaTierPremium,
            replica(100),
            rates(),
            100,
            BillingPeriod::Monthly,
        )
        .is_err()
    );
    let csv = encode_savings_csv_for_check(
        &view,
        &safe,
        binding,
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        rates(),
        100,
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn expired_export_is_a_hygiene_flag_without_a_billing_claim() -> Result<(), Box<dyn Error>> {
    let valid = export(10_000, Some(5_000));
    let classification = classify(CheckId::TemporaryExportExpiry, valid, rates(), 100);
    assert_eq!(classification, Classification::HygieneFlag);

    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::TemporaryExportExpiry,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        std::slice::from_ref(&finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    // The expiry flag must not be priced: projecting it carries no amount.
    let selected = view.findings().next().ok_or("view has no finding")?;
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv_for_check(
        &view,
        &safe,
        SavingsBinding {
            resource: &key,
            report_period: selected.finding().period(),
            source: selected.finding().evidence_source(),
            finding_id: selected.stable_id(),
        },
        CheckId::TemporaryExportExpiry,
        export(10_000, Some(5_000)),
        rates(),
        100,
        BillingPeriod::Monthly,
    )?;
    // Hygiene expiry yields no billing amount, even when the report has no
    // amount basis for this finding.
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let missing_ttl = export(10_000, None);
    assert_eq!(
        classify(CheckId::TemporaryExportExpiry, missing_ttl, rates(), 100),
        Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl)
    );
    let adverse = project(
        &view,
        missing_ttl,
        CheckId::TemporaryExportExpiry,
        rates(),
        true,
    )?;
    let unknown_row =
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n");
    assert_eq!(adverse, unknown_row);

    let counterexample = replica(100);
    assert_eq!(
        classify(CheckId::TemporaryExportExpiry, counterexample, rates(), 100),
        Classification::NotEligible
    );
    assert_eq!(
        project(
            &view,
            counterexample,
            CheckId::TemporaryExportExpiry,
            rates(),
            true,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let recovered_evidence = export(10_000, Some(5_000));
    assert_eq!(
        classify(
            CheckId::TemporaryExportExpiry,
            recovered_evidence,
            rates(),
            100,
        ),
        Classification::HygieneFlag
    );
    let recovered = project(
        &view,
        recovered_evidence,
        CheckId::TemporaryExportExpiry,
        rates(),
        true,
    )?;
    assert_eq!(recovered, csv);
    assert_eq!(recovered, unknown_row);
    assert!(!recovered.contains(",0,"));
    let mut log = FindingLog::new();
    let observation = S3ObjectObservation {
        resource: &key,
        source: b"inventory://s3-object",
        evidence_reference: EvidenceReference::from_bytes([29; 32]),
        report_period: 17,
        observed_at_ms: 1_735_689_600_001,
        evidence: recovered_evidence,
        check: CheckId::TemporaryExportExpiry,
    };
    let assessed = assess_object(&mut log, &observation, rates(), 100)?;
    assert_eq!(assessed.classification, Classification::HygieneFlag);
    assert!(matches!(assessed.finding, Some(DedupOutcome::Added)));
    let recovered_finding = log.entries().first().ok_or("missing hygiene finding")?;
    assert_eq!(
        recovered_finding.envelope().coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(recovered_finding.envelope().reason_code(), ReasonCode::None);
    Ok(())
}

#[test]
fn replica_interval_does_not_contaminate_export_hygiene() {
    for interval in [Some(0), Some(-1)] {
        let expired = S3ObjectEvidence {
            observation_interval_ms: interval,
            ..export(10_000, Some(5_000))
        };
        assert_eq!(
            classify(CheckId::TemporaryExportExpiry, expired, rates(), 100),
            Classification::HygieneFlag
        );

        let fresh = S3ObjectEvidence {
            observation_interval_ms: interval,
            ..export(1_000, Some(5_000))
        };
        assert_eq!(
            classify(CheckId::TemporaryExportExpiry, fresh, rates(), 100),
            Classification::BelowThreshold { premium: 0 }
        );
    }
}

#[test]
fn cross_check_projection_is_rejected_at_the_csv_boundary() -> Result<(), Box<dyn Error>> {
    // A finding produced for the replica-premium check must never be
    // projected as the export-expiry check for the same resource.
    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        std::slice::from_ref(&finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    let safe = safe_report(&view, true)?;
    let selected = view.findings().next().ok_or("view has no finding")?;
    let result = encode_savings_csv_for_check(
        &view,
        &safe,
        SavingsBinding {
            resource: &key,
            report_period: selected.finding().period(),
            source: selected.finding().evidence_source(),
            finding_id: selected.stable_id(),
        },
        CheckId::TemporaryExportExpiry,
        export(10_000, Some(5_000)),
        rates(),
        100,
        BillingPeriod::Monthly,
    );
    assert!(result.is_err());

    let export_finding = finding(
        b"inventory://s3-object",
        CheckId::TemporaryExportExpiry,
        AmountBasis::Absent,
    )?;
    let export_view = view_for(
        std::slice::from_ref(&export_finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    let export_safe = safe_report(&export_view, true)?;
    let export_selected = export_view.findings().next().ok_or("view has no finding")?;
    let reverse = encode_savings_csv_for_check(
        &export_view,
        &export_safe,
        SavingsBinding {
            resource: &key,
            report_period: export_selected.finding().period(),
            source: export_selected.finding().evidence_source(),
            finding_id: export_selected.stable_id(),
        },
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        rates(),
        100,
        BillingPeriod::Monthly,
    );
    assert!(reverse.is_err());
    Ok(())
}

#[test]
fn unknown_ttl_is_never_recast_as_expired() {
    let classification = classify(
        CheckId::TemporaryExportExpiry,
        export(10_000, None),
        rates(),
        100,
    );
    assert_eq!(
        classification,
        Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl)
    );
}

#[test]
fn production_finding_adapter_records_report_objects_and_recovers_without_price()
-> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let source = b"inventory://s3-object";
    let reference = EvidenceReference::from_bytes([29; 32]);
    let mut replica_log = FindingLog::new();
    let valid = replica(100);
    assert_eq!(
        record_finding(
            &mut replica_log,
            &key,
            source,
            reference,
            17,
            1_735_689_600_000,
            valid,
            CheckId::DuplicateReplicaTierPremium,
            rates(),
            100,
        )?,
        Some(DedupOutcome::Added),
    );
    let replica_key = replica_log
        .entries()
        .first()
        .ok_or("missing finding")?
        .observation_key();
    assert_eq!(
        record_finding(
            &mut replica_log,
            &key,
            source,
            reference,
            17,
            1_735_689_600_001,
            valid,
            CheckId::DuplicateReplicaTierPremium,
            rates(),
            100,
        )?,
        Some(DedupOutcome::Duplicate {
            observation_key: replica_key
        }),
    );
    let missing_interval = S3ObjectEvidence {
        observation_interval_ms: None,
        ..valid
    };
    assert!(
        record_finding(
            &mut replica_log,
            &key,
            source,
            reference,
            17,
            1_735_689_600_002,
            missing_interval,
            CheckId::DuplicateReplicaTierPremium,
            rates(),
            100,
        )?
        .is_some()
    );
    let recovered = S3ObjectEvidence {
        observation_interval_ms: Some(2_000),
        ..missing_interval
    };
    assert!(
        record_finding(
            &mut replica_log,
            &key,
            source,
            reference,
            17,
            1_735_689_600_003,
            recovered,
            CheckId::DuplicateReplicaTierPremium,
            rates(),
            100,
        )?
        .is_some()
    );
    assert_eq!(
        replica_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        replica_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .amount_basis(),
        AmountBasis::Absent
    );
    assert_eq!(replica_log.len(), 1);
    assert_eq!(
        replica_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .next_action(),
        inventory_assessment::evidence::fact::NextAction::CollectMissing,
    );
    assert_eq!(
        replica_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .period(),
        17
    );
    let replica_view = view_for(replica_log.entries(), &key, source, SectionStatus::Complete)?;
    let row = project_for_period(
        &replica_view,
        recovered,
        CheckId::DuplicateReplicaTierPremium,
        rates(),
        true,
        17,
    )?;
    assert_eq!(row.lines().count(), 2);
    assert_eq!(
        row,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

    let mut export_log = FindingLog::new();
    let expired = export(10_000, Some(5_000));
    let expired_observation = S3ObjectObservation {
        resource: &key,
        source,
        evidence_reference: reference,
        report_period: 18,
        observed_at_ms: 1_735_689_600_000,
        evidence: expired,
        check: CheckId::TemporaryExportExpiry,
    };
    let initial = assess_object(&mut export_log, &expired_observation, rates(), 100)?;
    assert_eq!(initial.classification, Classification::HygieneFlag);
    assert_eq!(initial.finding, Some(DedupOutcome::Added));
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .reason_code(),
        ReasonCode::None
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .amount_basis(),
        AmountBasis::KnownZero
    );
    let duplicate = assess_object(&mut export_log, &expired_observation, rates(), 100)?;
    assert_eq!(duplicate.classification, Classification::HygieneFlag);
    assert!(matches!(
        duplicate.finding,
        Some(DedupOutcome::Duplicate { .. })
    ));
    let unknown_ttl = export(10_002, None);
    let unknown_observation = S3ObjectObservation {
        evidence: unknown_ttl,
        observed_at_ms: 1_735_689_600_002,
        ..expired_observation
    };
    let recovered_export = export(10_003, Some(5_000));
    let recovered_observation = S3ObjectObservation {
        evidence: recovered_export,
        observed_at_ms: 1_735_689_600_003,
        ..expired_observation
    };
    let second = assess_object(&mut export_log, &unknown_observation, rates(), 100)?;
    assert_eq!(
        second.classification,
        Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl),
    );
    assert!(second.finding.is_some());
    let adverse_view = view_for(export_log.entries(), &key, source, SectionStatus::Complete)?;
    assert_eq!(
        adverse_view
            .findings()
            .next()
            .map(|finding| finding.next_action()),
        Some(inventory_assessment::evidence::fact::NextAction::CollectMissing),
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .coverage_class(),
        CoverageClass::NoCoverage
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .amount_basis(),
        AmountBasis::Absent
    );
    let adverse_row = project_for_period(
        &adverse_view,
        unknown_ttl,
        CheckId::TemporaryExportExpiry,
        rates(),
        true,
        18,
    )?;
    assert_eq!(adverse_row.lines().count(), 2);
    assert_eq!(
        adverse_row,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
    );
    let third = assess_object(&mut export_log, &recovered_observation, rates(), 100)?;
    assert_eq!(third.classification, Classification::HygieneFlag);
    assert!(matches!(third.finding, Some(DedupOutcome::Replaced { .. })));
    assert_eq!(export_log.len(), 1);
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .period(),
        18
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .reason_code(),
        ReasonCode::None
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .amount_basis(),
        AmountBasis::KnownZero
    );
    let export_view = view_for(export_log.entries(), &key, source, SectionStatus::Complete)?;
    let row = project_for_period(
        &export_view,
        recovered_export,
        CheckId::TemporaryExportExpiry,
        rates(),
        true,
        18,
    )?;
    assert_eq!(row.lines().count(), 2);
    let fresh_export = export(1_000, Some(5_000));
    let fresh_observation = S3ObjectObservation {
        evidence: fresh_export,
        report_period: 18,
        observed_at_ms: 1_735_689_600_004,
        evidence_reference: EvidenceReference::from_bytes([30; 32]),
        ..recovered_observation
    };
    let resolved = assess_object(&mut export_log, &fresh_observation, rates(), 100)?;
    assert_eq!(
        resolved.classification,
        Classification::BelowThreshold { premium: 0 }
    );
    assert!(matches!(
        resolved.finding,
        Some(DedupOutcome::Replaced { .. })
    ));
    assert_eq!(export_log.len(), 1);
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .period(),
        18
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .coverage_class(),
        CoverageClass::Fresh
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .amount_basis(),
        AmountBasis::KnownZero
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .observed_at_ms(),
        fresh_observation.observed_at_ms
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .envelope()
            .period(),
        fresh_observation.report_period
    );
    assert_eq!(
        export_log
            .entries()
            .first()
            .ok_or("missing finding")?
            .period(),
        fresh_observation.report_period
    );
    let fresh_view = view_for(export_log.entries(), &key, source, SectionStatus::Complete)?;
    let fresh_row = project_for_period(
        &fresh_view,
        fresh_export,
        CheckId::TemporaryExportExpiry,
        rates(),
        true,
        18,
    )?;
    assert_eq!(fresh_row.lines().count(), 2);
    assert_eq!(
        fresh_row,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    assert_eq!(
        row,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    Ok(())
}

#[test]
fn scoped_identity_separates_same_local_id_and_preserves_replay_recovery()
-> Result<(), Box<dyn Error>> {
    let first = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Object")?,
        id: ResourceId::parse("bucket/key")?,
    };
    let second = ResourceKey {
        account: AccountId::parse("210987654321")?,
        ..first.clone()
    };
    let resources = [first.clone(), second.clone()];
    let source = b"inventory://s3-object";
    let adverse = export(10_000, None);
    let observation = S3ObjectObservation {
        resource: &resources[0],
        source,
        evidence_reference: EvidenceReference::from_bytes([71; 32]),
        report_period: 717,
        observed_at_ms: 1_735_689_600_000,
        evidence: adverse,
        check: CheckId::TemporaryExportExpiry,
    };
    let other_scope = S3ObjectObservation {
        resource: &resources[1],
        source,
        evidence_reference: observation.evidence_reference,
        report_period: observation.report_period,
        observed_at_ms: observation.observed_at_ms,
        evidence: adverse,
        check: observation.check,
    };
    let mut log = FindingLog::new();
    assert_eq!(
        assess_object(&mut log, &observation, rates(), 100)?.finding,
        Some(DedupOutcome::Added)
    );
    assert_eq!(
        assess_object(&mut log, &other_scope, rates(), 100)?.finding,
        Some(DedupOutcome::Added)
    );
    assert_eq!(log.len(), 2);
    assert!(matches!(
        assess_object(&mut log, &observation, rates(), 100)?.finding,
        Some(DedupOutcome::Duplicate { .. })
    ));

    let mut reversed = FindingLog::new();
    assert_eq!(
        assess_object(&mut reversed, &other_scope, rates(), 100)?.finding,
        Some(DedupOutcome::Added)
    );
    assert_eq!(
        assess_object(&mut reversed, &observation, rates(), 100)?.finding,
        Some(DedupOutcome::Added)
    );
    assert_eq!(reversed.len(), 2);

    let conflicting_other_scope = S3ObjectObservation {
        resource: other_scope.resource,
        source: other_scope.source,
        evidence_reference: EvidenceReference::from_bytes([72; 32]),
        report_period: other_scope.report_period,
        observed_at_ms: other_scope.observed_at_ms,
        evidence: adverse,
        check: other_scope.check,
    };
    let mut conflicts_first = FindingLog::new();
    assert_eq!(
        assess_object(&mut conflicts_first, &observation, rates(), 100)?.finding,
        Some(DedupOutcome::Added)
    );
    assert_eq!(
        assess_object(&mut conflicts_first, &conflicting_other_scope, rates(), 100)?.finding,
        Some(DedupOutcome::Added)
    );
    let mut conflicts_second = FindingLog::new();
    assert_eq!(
        assess_object(
            &mut conflicts_second,
            &conflicting_other_scope,
            rates(),
            100
        )?
        .finding,
        Some(DedupOutcome::Added)
    );
    assert_eq!(
        assess_object(&mut conflicts_second, &observation, rates(), 100)?.finding,
        Some(DedupOutcome::Added)
    );
    assert_eq!(conflicts_first.len(), 2);
    assert_eq!(conflicts_second.len(), 2);

    let recovered = S3ObjectObservation {
        resource: observation.resource,
        source: observation.source,
        evidence_reference: observation.evidence_reference,
        report_period: observation.report_period,
        observed_at_ms: 1_735_689_600_001,
        evidence: export(10_001, Some(5_000)),
        check: observation.check,
    };
    assert!(matches!(
        assess_object(&mut log, &recovered, rates(), 100)?.finding,
        Some(DedupOutcome::Replaced { .. })
    ));
    assert_eq!(log.len(), 2);

    let findings = log.entries();
    let bindings: Vec<_> = findings
        .iter()
        .map(|finding| {
            let resource = resources
                .iter()
                .find(|resource| {
                    scoped_resource_subject_key(resource).as_slice() == finding.subject_key()
                })
                .ok_or("finding has no scoped resource")?;
            Ok(FindingResourceBinding::new_scoped(finding, resource))
        })
        .collect::<Result<_, Box<dyn Error>>>()?;
    let coverage: Vec<_> = resources
        .iter()
        .map(|resource| {
            ResourceCoverageEvidence::new(resource, Eligibility::Eligible, true, source)
        })
        .collect();
    let links: Vec<_> = resources
        .iter()
        .map(|resource| (resource, source as &[u8]))
        .collect();
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "ws306-scoped",
            status: SectionStatus::Complete,
            findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 2,
                observed: 2,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &links,
            scope_explanations: &[],
            observed_at_ms: 1_735_689_600_002,
        },
        &bindings,
    )?;
    let view = builder.finish();
    assert_eq!(view.findings().count(), 2);
    assert_eq!(
        view.findings()
            .filter(|finding| finding.resource() == &first)
            .count(),
        1
    );
    assert_eq!(
        view.findings()
            .filter(|finding| finding.resource() == &second)
            .count(),
        1
    );
    let safe = safe_report(&view, true)?;
    for candidate in view.findings() {
        let row = encode_savings_csv_for_check(
            &view,
            &safe,
            SavingsBinding {
                resource: candidate.resource(),
                report_period: candidate.finding().period(),
                source: candidate.finding().evidence_source(),
                finding_id: candidate.stable_id(),
            },
            CheckId::TemporaryExportExpiry,
            adverse,
            rates(),
            100,
            BillingPeriod::Monthly,
        )?;
        assert!(row.contains(candidate.resource().account.as_str()));
    }

    let correct_resource = resources
        .iter()
        .find(|resource| {
            scoped_resource_subject_key(resource).as_slice() == findings[0].subject_key()
        })
        .ok_or("finding has no scoped resource")?;
    let wrong_scope = resources
        .iter()
        .find(|resource| {
            scoped_resource_subject_key(resource).as_slice() != findings[0].subject_key()
        })
        .ok_or("second scoped resource is missing")?;
    let wrong_binding = [FindingResourceBinding::new_scoped(
        &findings[0],
        wrong_scope,
    )];
    let mut rejected = ViewBuilder::new();
    assert!(
        rejected
            .add_section_with_finding_resources(
                SectionInput {
                    id: "ws306-wrong-binding",
                    status: SectionStatus::Complete,
                    findings: &findings[..1],
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &links,
                    scope_explanations: &[],
                    observed_at_ms: 1_735_689_600_002,
                },
                &wrong_binding
            )
            .is_err()
    );
    let wrong_subject_binding = [FindingResourceBinding::new(&findings[0], correct_resource)];
    let mut rejected_subject = ViewBuilder::new();
    assert!(
        rejected_subject
            .add_section_with_finding_resources(
                SectionInput {
                    id: "ws306-wrong-subject",
                    status: SectionStatus::Complete,
                    findings: &findings[..1],
                    eligible_resources: ResourceDenominator::Known {
                        eligible: 1,
                        observed: 1
                    },
                    default_resources: ResourceDenominator::Known {
                        eligible: 0,
                        observed: 0
                    },
                    resource_coverage: &coverage,
                    expected_scopes: ScopeDenominator::Known { expected: 0 },
                    scope_outcomes: &[],
                    source_links: &links,
                    scope_explanations: &[],
                    observed_at_ms: 1_735_689_600_002,
                },
                &wrong_subject_binding
            )
            .is_err()
    );
    Ok(())
}

#[test]
fn duplicate_matching_findings_project_once_per_subject_and_check() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let source = b"inventory://s3-object";
    for check in [
        CheckId::DuplicateReplicaTierPremium,
        CheckId::TemporaryExportExpiry,
    ] {
        let finding = finding(source, check, AmountBasis::Absent)?;
        let duplicates = [finding, finding];
        let view = view_for(&duplicates, &key, source, SectionStatus::Complete)?;
        let evidence = match check {
            CheckId::DuplicateReplicaTierPremium => replica(100),
            CheckId::TemporaryExportExpiry => export(10_000, Some(5_000)),
        };
        let csv = project(&view, evidence, check, rates(), true)?;
        assert_eq!(csv.lines().count(), 2);
        let mut log = FindingLog::new();
        let observation = S3ObjectObservation {
            resource: &key,
            source,
            evidence_reference: EvidenceReference::from_bytes([29; 32]),
            report_period: 17,
            observed_at_ms: 1_735_689_600_000,
            evidence,
            check,
        };
        assert_eq!(
            assess_object(&mut log, &observation, rates(), 100)?.finding,
            Some(DedupOutcome::Added),
        );
        assert!(matches!(
            assess_object(&mut log, &observation, rates(), 100)?.finding,
            Some(DedupOutcome::Duplicate { .. }),
        ));
        assert_eq!(log.len(), 1);
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n"),
        );
    }
    Ok(())
}

#[test]
fn consumer_without_quote_projects_unknown_and_retention_blocks_cleanup()
-> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let replica_finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let replica_view = view_for(
        std::slice::from_ref(&replica_finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    assert_eq!(
        classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(100),
            rates(),
            1_100,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingTierRate),
    );
    let at_threshold = project_at_threshold(
        &replica_view,
        replica(100),
        CheckId::DuplicateReplicaTierPremium,
        rates(),
        true,
        1_100,
    )?;
    let duplicate = project_at_threshold(
        &replica_view,
        replica(100),
        CheckId::DuplicateReplicaTierPremium,
        rates(),
        true,
        1_100,
    )?;
    assert_eq!(duplicate, at_threshold);
    assert_eq!(
        classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(100),
            rates(),
            1_101,
        ),
        Classification::NotAssessed(NotAssessedReason::MissingTierRate),
    );
    assert_eq!(at_threshold.lines().count(), 2);
    assert_eq!(
        at_threshold,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    assert_eq!(
        project_at_threshold(
            &replica_view,
            replica(100),
            CheckId::DuplicateReplicaTierPremium,
            rates(),
            true,
            1_101,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );
    // No production S3 quote source exists; the consumer contract is only
    // that a missing rate cannot become a priced report claim.

    let export_finding = finding(
        b"inventory://s3-object",
        CheckId::TemporaryExportExpiry,
        AmountBasis::Absent,
    )?;
    let export_view = view_for(
        std::slice::from_ref(&export_finding),
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
    for age_ms in [4_999, 5_000] {
        let retained = export(age_ms, Some(5_000));
        assert_eq!(
            classify(CheckId::TemporaryExportExpiry, retained, rates(), 100),
            Classification::BelowThreshold { premium: 0 }
        );
        assert_eq!(
            project(
                &export_view,
                retained,
                CheckId::TemporaryExportExpiry,
                rates(),
                true,
            )?,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
        );
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_30_06),
        ..ProptestConfig::default()
    })]

    /// An object observation cannot create a finding under the sibling policy ID.
    #[test]
    fn consumer_rejects_evidence_for_the_sibling_policy(
        expiry_check in prop::bool::ANY,
        age_ms in 0u32..=100_000,
        ttl_ms in 0u32..=100_000,
        gib in 0u32..=10_000,
    ) {
        let key = resource_key()
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        let source = b"inventory://s3-object";
        let (check, evidence) = if expiry_check {
            (
                CheckId::TemporaryExportExpiry,
                replica(i128::from(gib)),
            )
        } else {
            (
                CheckId::DuplicateReplicaTierPremium,
                export(i128::from(age_ms), Some(i128::from(ttl_ms))),
            )
        };
        let observation = S3ObjectObservation {
            resource: &key,
            source,
            evidence_reference: EvidenceReference::from_bytes([31; 32]),
            report_period: 17,
            observed_at_ms: 1_735_689_600_001,
            evidence,
            check,
        };
        let mut log = FindingLog::new();
        let assessed = assess_object(&mut log, &observation, rates(), 100)
            .map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))?;
        prop_assert_eq!(assessed.classification, Classification::NotEligible);
        prop_assert_eq!(assessed.finding, None);
        prop_assert_eq!(log.len(), 0);
    }
}

proptest! {
    /// The threshold decision is exact on both sides for every premium and
    /// threshold: priced iff premium > 0 and premium >= threshold, and the
    /// priced amount equals the premium exactly.
    #[test]
    fn threshold_is_exact_either_side(
        premium in -1_000_000i128..=1_000_000,
        threshold in -1_000i128..=1_000_000,
    ) {
        let c = inventory_assessment::waste::ws306::threshold_classification(premium, threshold);
        match c {
            Classification::Priced { monthly_premium } => {
                prop_assert_eq!(monthly_premium, premium);
                prop_assert!(premium > 0 && premium >= threshold);
            }
            Classification::BelowThreshold { premium: p } => {
                prop_assert_eq!(p, premium);
                prop_assert!(premium <= 0 || premium < threshold);
            }
            other => prop_assert!(matches!(
                other,
                Classification::NotEligible | Classification::NotAssessed(_)
            )),
        }
    }

    /// Missing evidence never yields a priced claim: absent tiers, quantities
    /// or rates map to NotAssessed, never to a computed premium.
    #[test]
    fn missing_evidence_never_prices(
        gib in -10i128..=10_000,
        age_ms in 0i128..=100_000,
        ttl in -10i128..=100_000,
        drop_replica_tier in prop::bool::ANY,
        drop_source_tier in prop::bool::ANY,
        drop_gib in prop::bool::ANY,
        drop_ttl in prop::bool::ANY,
        drop_interval in prop::bool::ANY,
        interval in -1i128..=100_000,
    ) {
        let evidence = S3ObjectEvidence {
            signal: ObjectSignal::Replica,
            age_ms,
            observation_interval_ms: (!drop_interval).then_some(interval),
            retention_ttl_ms: (!drop_ttl || ttl >= 0).then_some(ttl),
            replica_tier: (!drop_replica_tier).then_some(StorageTier::Standard),
            source_tier: (!drop_source_tier).then_some(StorageTier::InfrequentAccess),
            tiered_gib: (!drop_gib).then_some(gib),
        };
        let premium = classify(
            CheckId::DuplicateReplicaTierPremium,
            evidence,
            rates(),
            100,
        );
        if drop_replica_tier
            || drop_source_tier
            || drop_gib
            || drop_interval
            || gib < 0
            || interval <= 0
        {
            prop_assert!(matches!(
                premium,
                Classification::NotAssessed(
                    NotAssessedReason::MissingReplicaTier
                        | NotAssessedReason::MissingSourceTier
                        | NotAssessedReason::MissingTieredQuantity
                        | NotAssessedReason::MissingObservationInterval
                        | NotAssessedReason::InvalidQuantity
                ) | Classification::NotEligible
            ));
        }

        let expiry = classify(
            CheckId::TemporaryExportExpiry,
            export(age_ms, (!drop_ttl).then_some(ttl)),
            rates(),
            100,
        );
        if drop_ttl && ttl >= 0 {
            prop_assert_eq!(
                expiry,
                Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl)
            );
        }
        if let Classification::Priced { monthly_premium } = expiry {
            prop_assert_eq!(monthly_premium, 0);
        }
    }
}
