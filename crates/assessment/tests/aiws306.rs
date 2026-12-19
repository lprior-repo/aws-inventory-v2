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
    BillingPeriod, SAVINGS_CSV_HEADER, UNKNOWN_SAVINGS_COVERAGE,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::ws306::{
    CheckId, Classification, NotAssessedReason, ObjectSignal, S3ObjectEvidence, StorageTier,
    SavingsBinding, TierRates, classify, encode_savings_csv_for_check,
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
    scope.try_reserve_exact(4usize.saturating_add(ARN.len()))?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(ARN.as_bytes());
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
    // subject_key is the resource ID the view's coverage binding matches;
    // the rule ID carries this exact check's identity.
    Ok(Finding::new(
        check.rule_id(),
        b"2",
        ARN.as_bytes(),
        source,
        EvidenceReference::from_bytes([29; 32]),
        17,
        envelope,
    )?)
}

fn view_for<'a>(
    finding: &'a Finding,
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
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "ws306",
        status,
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
        source_links: &[(key, source)],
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
    TierRates {
        standard_per_gib_month: Some(23),
        infrequent_access_per_gib_month: Some(12),
    }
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
fn valid_replica_premium_projects_a_real_current_period_row() -> Result<(), Box<dyn Error>> {
    // 100 GiB standard @23 vs IA @12 => monthly premium 1100.
    let classification = classify(
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        rates(),
        100,
    );
    assert_eq!(
        classification,
        Classification::Priced {
            monthly_premium: 1100
        }
    );

    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Gross {
            usd_micros: 1_100_000_000,
        },
    )?;
    let view = view_for(
        &finding,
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
        format!("{SAVINGS_CSV_HEADER}123456789012,1100.000000,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn adapter_never_supplies_a_price_for_absent_or_unassessed_evidence(
) -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Absent,
    )?;
    let view = view_for(
        &finding,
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
        TierRates {
            standard_per_gib_month: Some(23),
            infrequent_access_per_gib_month: None,
        },
        100,
        BillingPeriod::Monthly,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    let positive_result = encode_savings_csv_for_check(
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
        positive_result,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    Ok(())
}

#[test]
fn rejected_evidence_is_not_assessed_and_projects_no_amount() -> Result<(), Box<dyn Error>> {
    // The infrequent-access rate is unresolved: no premium may be claimed.
    let missing_rates = TierRates {
        standard_per_gib_month: Some(23),
        infrequent_access_per_gib_month: None,
    };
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
        &finding,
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
fn recovered_evidence_projects_the_premium_again() -> Result<(), Box<dyn Error>> {
    let classification = classify(
        CheckId::DuplicateReplicaTierPremium,
        replica(100),
        rates(),
        100,
    );
    assert!(matches!(classification, Classification::Priced { .. }));

    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Gross {
            usd_micros: 1_100_000_000,
        },
    )?;
    let view = view_for(
        &finding,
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
        format!("{SAVINGS_CSV_HEADER}123456789012,1100.000000,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn observation_interval_rejection_projects_unknown_and_recovery_restores_amount(
) -> Result<(), Box<dyn Error>> {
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
        AmountBasis::Gross {
            usd_micros: 1_100_000_000,
        },
    )?;
    let view = view_for(
        &finding,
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
        format!("{SAVINGS_CSV_HEADER}123456789012,1100.000000,USD,monthly,known\r\n")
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
            format!("{SAVINGS_CSV_HEADER}123456789012,1100.000000,USD,monthly,known\r\n")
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
fn typed_adapter_ignores_external_amounts_and_binds_report_identity(
) -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Gross {
            usd_micros: 1_100_000_000,
        },
    )?;
    let view = view_for(
        &finding,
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
    assert!(encode_savings_csv_for_check(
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
    .is_err());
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
        format!("{SAVINGS_CSV_HEADER}123456789012,1100.000000,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn expired_export_is_a_hygiene_flag_without_a_billing_claim() -> Result<(), Box<dyn Error>> {
    let classification = classify(
        CheckId::TemporaryExportExpiry,
        export(10_000, Some(5_000)),
        rates(),
        100,
    );
    assert_eq!(
        classification,
        Classification::Priced {
            monthly_premium: 0
        }
    );

    let key = resource_key()?;
    let finding = finding(
        b"inventory://s3-object",
        CheckId::TemporaryExportExpiry,
        AmountBasis::Gross {
            usd_micros: 0,
        },
    )?;
    let view = view_for(
        &finding,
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
    // Explicit unpriced row: an empty amount with unknown coverage, even
    // though the finding's own basis was Gross { usd_micros: 0 }.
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
    assert_eq!(
        adverse,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,{UNKNOWN_SAVINGS_COVERAGE}\r\n")
    );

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

    let recovered = project(
        &view,
        export(10_000, Some(5_000)),
        CheckId::TemporaryExportExpiry,
        rates(),
        true,
    )?;
    assert_eq!(recovered, csv);
    assert!(!recovered.contains(",0,"));
    Ok(())
}

#[test]
fn replica_interval_does_not_contaminate_export_expiry() {
    for interval in [Some(0), Some(-1)] {
        let expired = S3ObjectEvidence {
            observation_interval_ms: interval,
            ..export(10_000, Some(5_000))
        };
        assert_eq!(
            classify(CheckId::TemporaryExportExpiry, expired, rates(), 100),
            Classification::Priced { monthly_premium: 0 }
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
        AmountBasis::Gross {
            usd_micros: 1_100_000_000,
        },
    )?;
    let view = view_for(
        &finding,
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
        AmountBasis::Gross { usd_micros: 0 },
    )?;
    let export_view = view_for(
        &export_finding,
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
fn consumer_threshold_duplicate_observations_and_retention_are_exact(
) -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let replica_finding = finding(
        b"inventory://s3-object",
        CheckId::DuplicateReplicaTierPremium,
        AmountBasis::Gross {
            usd_micros: 1_100_000_000,
        },
    )?;
    let replica_view = view_for(
        &replica_finding,
        &key,
        b"inventory://s3-object",
        SectionStatus::Complete,
    )?;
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
    assert_eq!(at_threshold.lines().count(), 2);
    assert_eq!(
        at_threshold,
        format!("{SAVINGS_CSV_HEADER}123456789012,1100.000000,USD,monthly,known\r\n")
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

    let export_finding = finding(
        b"inventory://s3-object",
        CheckId::TemporaryExportExpiry,
        AmountBasis::Gross { usd_micros: 0 },
    )?;
    let export_view = view_for(
        &export_finding,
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
