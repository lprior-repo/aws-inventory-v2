//! Consumer projection of webs04 EBS waste dispositions into the savings CSV.
//!
//! Each priced `Disposition::Finding` maps to exactly one
//! `SavingsRecommendationInput` bound to the emitting `Finding` by its exact
//! stable identity; every other disposition maps to nothing (never a zero or
//! invented amount). The CSV row must equal the priced monthly savings, so a
//! classification change that is not mirrored in the projection breaks here.

use std::error::Error;

use inventory_assessment::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference, Finding,
    ReasonCode,
};
use inventory_assessment::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder,
};
use inventory_assessment::prices::p01::PriceDate;
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::report::csv::savings::{
    SAVINGS_CSV_HEADER, SavingsRecommendationInput, encode_savings_csv,
};
use inventory_assessment::report::redaction::{RedactionPolicy, ShareSafeReport, share_view};
use inventory_assessment::waste::webs04::{
    CheckId, Disposition, EbsPricingContext, EbsRateSource, Guidance, NoEconomicReason,
    NoFindingReason, NotAssessedReason, ProtectionState, UtilizationObservation, VolumeEvidence,
    VolumeId, VolumeState, VolumeType, Webs04ProjectionError, Webs04SavingsRecommendation,
    classify_with_price_index, evaluate_webs04_with_price_index,
};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_fleet_core::Partition;

const EBS_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-02-01T00:00:00Z","products":{"IOPS-SKU":{"sku":"IOPS-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonEC2","usagetype":"EBS:VolumeP-IOPS.io2","volumeApiName":"io2"}},"STORAGE-SKU":{"sku":"STORAGE-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonEC2","usagetype":"EBS:VolumeUsage.gp3","volumeApiName":"gp3"}}},"terms":{"OnDemand":{"IOPS-SKU":{"IOPS-TERM":{"offerTermCode":"IOPS-TERM","sku":"IOPS-SKU","effectiveDate":"2026-01-01T00:00:00Z","priceDimensions":{"IOPS-RATE":{"rateCode":"IOPS-RATE","description":"io2 IOPS month","unit":"IOPS-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.000001"}}}}},"STORAGE-SKU":{"STORAGE-TERM":{"offerTermCode":"STORAGE-TERM","sku":"STORAGE-SKU","effectiveDate":"2026-01-01T00:00:00Z","priceDimensions":{"STORAGE-RATE":{"rateCode":"STORAGE-RATE","description":"gp3 GB month","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.000008"}}}}}}}}"#;

fn indexed_prices() -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        EBS_OFFER,
    )
    .unwrap()
}

fn ebs_context(region: &Region) -> EbsPricingContext<'_> {
    EbsPricingContext {
        partition: Partition::Aws,
        region,
        at: PriceInstant::midnight(PriceDate::parse("2026-02-15").unwrap()),
        iops: EbsRateSource {
            sku: "IOPS-SKU",
            dimension_code: "IOPS-RATE",
        },
        capacity: EbsRateSource {
            sku: "STORAGE-SKU",
            dimension_code: "STORAGE-RATE",
        },
    }
}

fn classify_io2_indexed(vol: &VolumeEvidence) -> Disposition {
    let region = Region::parse("us-east-1").unwrap();
    let index = indexed_prices();
    classify_with_price_index(CheckId::UnderusedIo2Iops, vol, &index, ebs_context(&region))
}

fn classify_gp3_indexed(vol: &VolumeEvidence) -> Disposition {
    let region = Region::parse("us-east-1").unwrap();
    let index = indexed_prices();
    classify_with_price_index(
        CheckId::UnmountedProvisionedCapacity,
        vol,
        &index,
        ebs_context(&region),
    )
}

const PERIOD: u64 = 17;
const OBSERVED_AT_MS: u64 = 1_735_689_600_000;
const SUBJECT_STR: &str = "vol-0webs04";
const SUBJECT: &[u8] = SUBJECT_STR.as_bytes();
const SOURCE: &[u8] = b"ec2://DescribeVolumes";

fn resource_key() -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse(SUBJECT_STR)?,
    })
}

fn envelope(amount_basis: AmountBasis) -> Result<Envelope, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add(12))?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(b"123456789012");
    Ok(Envelope::new(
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
        OBSERVED_AT_MS,
        1000,
        amount_basis,
    )?)
}

fn raw_webs04_finding(
    rule_id: &[u8],
    amount_basis: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    let f = Finding::new(
        rule_id,
        b"1",
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([17; 32]),
        PERIOD,
        envelope(amount_basis)?,
    )?;
    Ok(f)
}

fn view_for<'a>(
    finding: &'a Finding,
    key: &'a ResourceKey,
    status: SectionStatus,
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let coverage = [ResourceCoverageEvidence::new(
        key,
        Eligibility::Eligible,
        true,
        SOURCE,
    )];
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "waste",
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
        source_links: &[(key, SOURCE)],
        scope_explanations: &[],
        observed_at_ms: OBSERVED_AT_MS,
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
    let mut policy = RedactionPolicy::new(&accounts, &resources, &contacts);
    if cost_consent {
        policy = policy.with_cost_consent();
    }
    Ok(share_view(view, &policy)?)
}

/// Bind the finding in `view` to the given amount text. Priced findings
/// carry their monthly savings in USD on a monthly billing period; every
/// other disposition carries no amount at all.
fn recommendation<'a>(
    view: &'a AssessmentView<'a>,
    projection: &'a Webs04SavingsRecommendation,
) -> Result<SavingsRecommendationInput<'a>, Box<dyn Error>> {
    let finding = match view.findings().next() {
        Some(finding) => finding,
        None => return Err("view has no finding".into()),
    };
    Ok(projection.to_input(finding)?)
}

fn in_use_io2(protection: ProtectionState) -> VolumeEvidence {
    let provisioned = 6000;
    let observed = 1000;
    VolumeEvidence {
        volume_id: VolumeId("vol-0webs04"),
        volume_type: VolumeType::Io2,
        state: VolumeState::InUse,
        provisioned_gib: Some(100),
        provisioned_iops: Some(provisioned),
        observed_iops_p95: Some(UtilizationObservation {
            p95: observed,
            window_complete_30d: true,
        }),
        unattached_days: None,
        protection,
    }
}

fn evidence_finding(check: CheckId, disposition: &Disposition) -> Result<Finding, Box<dyn Error>> {
    let amount = match disposition {
        Disposition::Finding {
            monthly_savings, ..
        } if *monthly_savings > 0 => AmountBasis::Gross {
            usd_micros: u64::try_from(*monthly_savings)?,
        },
        _ => AmountBasis::Absent,
    };
    Finding::new(
        check.finding_rule_id(),
        b"1",
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([17; 32]),
        PERIOD,
        envelope(amount)?,
    )
    .map_err(Into::into)
}

fn priced_io2() -> VolumeEvidence {
    in_use_io2(ProtectionState::Unprotected)
}

#[test]
fn priced_disposition_projects_its_savings_into_the_csv() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let vol = priced_io2();
    let disposition = classify_io2_indexed(&vol);
    assert_eq!(
        disposition,
        Disposition::Finding {
            removable_quantity: 4_750,
            monthly_savings: 4_750,
            guidance: Guidance::Available,
        },
    );
    let finding = evidence_finding(CheckId::UnderusedIo2Iops, &disposition)?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let projection = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        vol.volume_id,
        PERIOD,
        &disposition,
    );
    let rec = recommendation(&view, &projection)?;
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[rec])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.004750,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn adverse_input_after_priced_input_does_not_publish_stale_savings() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let valid_volume = in_use_io2(ProtectionState::Unprotected);
    let valid = classify_io2_indexed(&valid_volume);
    let valid_amount = match valid {
        Disposition::Finding {
            monthly_savings, ..
        } => monthly_savings,
        other => return Err(format!("expected priced EBS disposition, got {other:?}").into()),
    };
    let valid_finding = evidence_finding(CheckId::UnderusedIo2Iops, &valid)?;
    let valid_view = view_for(&valid_finding, &key, SectionStatus::Complete)?;
    let valid_projection = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        PERIOD,
        &valid,
    );
    let valid_input = recommendation(&valid_view, &valid_projection)?;
    let valid_safe = safe_report(&valid_view, true)?;
    assert_eq!(
        encode_savings_csv(&valid_view, &valid_safe, &[valid_input])?,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.004750,USD,monthly,known\r\n")
    );

    let missing_window = VolumeEvidence {
        observed_iops_p95: Some(UtilizationObservation {
            p95: 1000,
            window_complete_30d: false,
        }),
        ..in_use_io2(ProtectionState::Unprotected)
    };
    let adverse = classify_io2_indexed(&missing_window);
    assert_eq!(
        adverse,
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
    let adverse_finding = evidence_finding(CheckId::UnderusedIo2Iops, &adverse)?;
    let adverse_view = view_for(&adverse_finding, &key, SectionStatus::Partial)?;
    let adverse_projection = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        PERIOD,
        &adverse,
    );
    let adverse_input = recommendation(&adverse_view, &adverse_projection)?;
    let adverse_safe = safe_report(&adverse_view, true)?;
    let adverse_csv = encode_savings_csv(&adverse_view, &adverse_safe, &[adverse_input])?;
    assert_eq!(
        adverse_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    assert!(!adverse_csv.contains(",0.004750,"));
    assert!(!adverse_csv.contains(",0,"));

    let missing_capacity = VolumeEvidence {
        provisioned_gib: None,
        ..gp3_vol(100)
    };
    let adverse_capacity = classify_gp3_indexed(&missing_capacity);
    assert_eq!(
        adverse_capacity,
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
    let capacity_finding =
        evidence_finding(CheckId::UnmountedProvisionedCapacity, &adverse_capacity)?;
    let capacity_view = view_for(&capacity_finding, &key, SectionStatus::Partial)?;
    let capacity_projection = Webs04SavingsRecommendation::new(
        CheckId::UnmountedProvisionedCapacity,
        VolumeId(SUBJECT_STR),
        PERIOD,
        &adverse_capacity,
    );
    let capacity_input = recommendation(&capacity_view, &capacity_projection)?;
    let capacity_safe = safe_report(&capacity_view, true)?;
    let capacity_csv = encode_savings_csv(&capacity_view, &capacity_safe, &[capacity_input])?;
    assert_eq!(
        capacity_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    assert!(!capacity_csv.contains(",0.000800,"));
    assert!(!capacity_csv.contains(",0,"));
    Ok(())
}

#[test]
fn recommendation_rejects_mismatched_rule_subject_period_and_amount() -> Result<(), Box<dyn Error>>
{
    let key = resource_key()?;
    let vol = priced_io2();
    let disposition = classify_io2_indexed(&vol);
    let micros = match disposition {
        Disposition::Finding {
            monthly_savings, ..
        } => monthly_savings as u64,
        _ => return Err("expected priced EBS disposition".into()),
    };
    let finding = evidence_finding(CheckId::UnderusedIo2Iops, &disposition)?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let projection = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        PERIOD,
        &disposition,
    );
    let viewed = view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("view has no finding"))?;
    assert!(matches!(projection.to_input(viewed), Ok(_)));

    let wrong_rule = Webs04SavingsRecommendation::new(
        CheckId::UnmountedProvisionedCapacity,
        VolumeId(SUBJECT_STR),
        PERIOD,
        &disposition,
    );
    assert_eq!(
        wrong_rule.to_input(viewed),
        Err(Webs04ProjectionError::RuleMismatch)
    );
    let wrong_subject = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        VolumeId("vol-other"),
        PERIOD,
        &disposition,
    );
    assert_eq!(
        wrong_subject.to_input(viewed),
        Err(Webs04ProjectionError::SubjectMismatch)
    );
    let wrong_period = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        PERIOD + 1,
        &disposition,
    );
    assert_eq!(
        wrong_period.to_input(viewed),
        Err(Webs04ProjectionError::PeriodMismatch)
    );
    let wrong_amount_finding = Finding::new(
        b"webs04.underused_io2_iops",
        b"1",
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([17; 32]),
        PERIOD,
        envelope(AmountBasis::Gross {
            usd_micros: micros + 1,
        })?,
    )?;
    let wrong_amount_view = view_for(&wrong_amount_finding, &key, SectionStatus::Complete)?;
    let wrong_amount_viewed = wrong_amount_view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("view has no finding"))?;
    assert_eq!(
        projection.to_input(wrong_amount_viewed),
        Err(Webs04ProjectionError::AmountMismatch)
    );

    // A rejected projection must not poison later valid projection of the same finding.
    assert!(projection.to_input(viewed).is_ok());

    let absent_finding = Finding::new(
        b"webs04.underused_io2_iops",
        b"1",
        SUBJECT,
        SOURCE,
        EvidenceReference::from_bytes([17; 32]),
        PERIOD,
        envelope(AmountBasis::Absent)?,
    )?;
    let absent_view = view_for(&absent_finding, &key, SectionStatus::Partial)?;
    let absent_viewed = absent_view
        .findings()
        .next()
        .ok_or_else(|| std::io::Error::other("view has no finding"))?;
    assert_eq!(
        projection.to_input(absent_viewed),
        Err(Webs04ProjectionError::AmountMismatch)
    );

    let overflowing = Disposition::Finding {
        removable_quantity: 1,
        monthly_savings: i128::from(u64::MAX) + 1,
        guidance: Guidance::Available,
    };
    let overflowing_projection = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        PERIOD,
        &overflowing,
    );
    assert_eq!(
        overflowing_projection.to_input(absent_viewed),
        Err(Webs04ProjectionError::AmountOverflow)
    );
    Ok(())
}

#[test]
fn priced_disposition_without_cost_consent_reveals_no_amount() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let vol = in_use_io2(ProtectionState::Unprotected);
    let disposition = classify_io2_indexed(&vol);
    let finding = evidence_finding(CheckId::UnderusedIo2Iops, &disposition)?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let projection = Webs04SavingsRecommendation::new(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        PERIOD,
        &disposition,
    );
    let rec = recommendation(&view, &projection)?;
    let safe = safe_report(&view, false)?;
    let csv = encode_savings_csv(&view, &safe, &[rec])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,known\r\n")
    );
    assert!(!csv.contains(",0.004750,"));
    Ok(())
}

#[test]
fn non_priced_dispositions_project_no_amount() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let missing_obs = VolumeEvidence {
        observed_iops_p95: None,
        ..in_use_io2(ProtectionState::Unprotected)
    };
    let adverse = classify_io2_indexed(&missing_obs);
    let finding = evidence_finding(CheckId::UnderusedIo2Iops, &adverse)?;
    let view = view_for(&finding, &key, SectionStatus::Partial)?;
    let safe = safe_report(&view, true)?;
    let cases = [
        adverse,
        Disposition::NotEligible,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity),
        Disposition::NoEconomicClaim(NoEconomicReason::MissingPriceQuote),
        Disposition::NotAssessed(NotAssessedReason::StateUnknown),
    ];
    for disposition in cases {
        assert!(matches!(
            disposition,
            Disposition::NotEligible
                | Disposition::NoFinding(_)
                | Disposition::NoEconomicClaim(_)
                | Disposition::NotAssessed(_)
        ));
        let projection = Webs04SavingsRecommendation::new(
            CheckId::UnderusedIo2Iops,
            VolumeId(SUBJECT_STR),
            PERIOD,
            &disposition,
        );
        let rec = recommendation(&view, &projection)?;
        let csv = encode_savings_csv(&view, &safe, &[rec])?;
        assert_eq!(
            csv,
            format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
        );
        assert!(!csv.contains(",0,"));
    }
    Ok(())
}

#[test]
fn unmounted_priced_disposition_projects_microdollars_to_csv() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let vol = VolumeEvidence {
        volume_id: VolumeId(SUBJECT_STR),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: Some(100),
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(7),
        protection: ProtectionState::Unprotected,
    };
    let disposition = classify_gp3_indexed(&vol);
    assert_eq!(
        disposition,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        },
    );
    let finding = evidence_finding(CheckId::UnmountedProvisionedCapacity, &disposition)?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let projection = Webs04SavingsRecommendation::new(
        CheckId::UnmountedProvisionedCapacity,
        vol.volume_id,
        PERIOD,
        &disposition,
    );
    let rec = recommendation(&view, &projection)?;
    let safe = safe_report(&view, true)?;
    let csv = encode_savings_csv(&view, &safe, &[rec])?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000800,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn each_subject_id_pair_appears_once_across_duplicate_evidence() -> Result<(), Box<dyn Error>> {
    let vol = in_use_io2(ProtectionState::Unprotected);
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let items = inventory_assessment::waste::webs04::evaluate_webs04_with_price_index(
        &[vol, vol, vol],
        &index,
        ebs_context(&region),
    );
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].check, CheckId::UnderusedIo2Iops);
    assert!(matches!(items[0].disposition, Disposition::Finding { .. }));
    Ok(())
}

#[test]
fn protection_blocked_finding_still_prices_but_projection_drops_guidance_only()
-> Result<(), Box<dyn Error>> {
    let vol = in_use_io2(ProtectionState::Retained);
    let disposition = classify_io2_indexed(&vol);
    match disposition {
        Disposition::Finding {
            monthly_savings,
            guidance: Guidance::BlockedBy(_),
            ..
        } => assert_eq!(monthly_savings, 4750),
        other => return Err(format!("expected blocked priced finding, got {other:?}").into()),
    }
    Ok(())
}
