//! Consumer projection of webs04 EBS waste dispositions into the savings CSV.
//!
//! Evaluator savings are bound to exact current report findings and pass
//! through the share-safe CSV projection. The integration fixture's report
//! evidence is independently supplied; stale or mismatched amounts cannot be
//! echoed into consumer output.

use std::error::Error;

use proptest::prelude::*;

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
    CheckId, Disposition, EbsPricingContext, EbsRateSource, EbsVolumeInput, Guidance,
    NoEconomicReason, NoFindingReason, NotAssessedReason, ProtectionState, UtilizationObservation,
    VolumeEvidence, VolumeId, VolumeState, VolumeType, Webs04ProjectionError, Webs04ReportError,
    Webs04SavingsRecommendation, classify_with_price_index, encode_webs04_savings_csv,
    evaluate_webs04, evaluate_webs04_report_csv,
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

fn ebs_volume(volume: VolumeEvidence, region: &str) -> EbsVolumeInput {
    EbsVolumeInput {
        partition: Partition::Aws,
        resource: resource_key_for_region(volume.volume_id.0, region).unwrap(),
        evidence: volume,
    }
}

fn ebs_volume_for_account(volume: VolumeEvidence, account: &str, region: &str) -> EbsVolumeInput {
    EbsVolumeInput {
        partition: Partition::Aws,
        resource: resource_key_for_scope(volume.volume_id.0, account, region).unwrap(),
        evidence: volume,
    }
}

fn ebs_context(region: &Region) -> EbsPricingContext<'_> {
    EbsPricingContext {
        partition: Partition::Aws,
        account: "123456789012",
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
    classify_with_price_index(
        CheckId::UnderusedIo2Iops,
        &ebs_volume(*vol, region.as_str()),
        &index,
        ebs_context(&region),
    )
}

fn classify_gp3_indexed(vol: &VolumeEvidence) -> Disposition {
    let region = Region::parse("us-east-1").unwrap();
    let index = indexed_prices();
    classify_with_price_index(
        CheckId::UnmountedProvisionedCapacity,
        &ebs_volume(*vol, region.as_str()),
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
    resource_key_for(SUBJECT_STR)
}

fn resource_key_for(subject: &str) -> Result<ResourceKey, Box<dyn Error>> {
    resource_key_for_region(subject, "us-east-1")
}

fn resource_key_for_region(subject: &str, region: &str) -> Result<ResourceKey, Box<dyn Error>> {
    resource_key_for_scope(subject, "123456789012", region)
}

fn resource_key_for_scope(
    subject: &str,
    account: &str,
    region: &str,
) -> Result<ResourceKey, Box<dyn Error>> {
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse("AWS::EC2::Volume")?,
        id: ResourceId::parse(subject)?,
    })
}

fn envelope(amount_basis: AmountBasis) -> Result<Envelope, Box<dyn Error>> {
    envelope_for_account(amount_basis, "123456789012")
}

fn envelope_for_account(
    amount_basis: AmountBasis,
    account: &str,
) -> Result<Envelope, Box<dyn Error>> {
    let mut scope = Vec::new();
    scope.try_reserve_exact(4usize.saturating_add(account.len()))?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(account.as_bytes());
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

fn batch_view<'a>(
    findings: &'a [Finding],
    keys: &'a [ResourceKey],
    status: SectionStatus,
    evidence_source: &'a [u8],
) -> Result<AssessmentView<'a>, Box<dyn Error>> {
    let finding_refs = findings.iter().collect::<Vec<_>>();
    let coverage = keys
        .iter()
        .map(|key| ResourceCoverageEvidence::new(key, Eligibility::Eligible, true, evidence_source))
        .collect::<Vec<_>>();
    let source_links = keys
        .iter()
        .map(|key| (key, evidence_source))
        .collect::<Vec<_>>();
    let observed = u32::try_from(keys.len())?;
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: "waste",
        status,
        findings: &finding_refs,
        eligible_resources: ResourceDenominator::Known {
            eligible: observed,
            observed,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &source_links,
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

/// Construct a direct projection only for the focused projection contract tests.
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

/// Build independent report evidence with caller-chosen facts, never from an evaluator result.
fn report_fixture(
    check: CheckId,
    volume_id: VolumeId,
    amount: AmountBasis,
) -> Result<Finding, Box<dyn Error>> {
    report_fixture_with_scope(check, volume_id, amount, SOURCE, "123456789012")
}

fn report_fixture_with_scope(
    check: CheckId,
    volume_id: VolumeId,
    amount: AmountBasis,
    evidence_source: &[u8],
    account: &str,
) -> Result<Finding, Box<dyn Error>> {
    Finding::new(
        check.finding_rule_id(),
        b"1",
        volume_id.0.as_bytes(),
        evidence_source,
        EvidenceReference::from_bytes([18; 32]),
        PERIOD,
        envelope_for_account(amount, account)?,
    )
    .map_err(Into::into)
}

fn report_fixture_with_source(
    check: CheckId,
    volume_id: VolumeId,
    amount: AmountBasis,
    evidence_source: &[u8],
) -> Result<Finding, Box<dyn Error>> {
    report_fixture_with_scope(check, volume_id, amount, evidence_source, "123456789012")
}

fn report_finding_without_amount(
    check: CheckId,
    volume_id: VolumeId,
) -> Result<Finding, Box<dyn Error>> {
    Finding::new(
        check.finding_rule_id(),
        b"1",
        volume_id.0.as_bytes(),
        SOURCE,
        EvidenceReference::from_bytes([19; 32]),
        PERIOD,
        envelope(AmountBasis::Absent)?,
    )
    .map_err(Into::into)
}

fn priced_io2() -> VolumeEvidence {
    in_use_io2(ProtectionState::Unprotected)
}

#[test]
fn indexed_report_boundary_rejects_missing_unmounted_quote_then_recovers()
-> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let volume = VolumeEvidence {
        volume_id: VolumeId("vol-recover-webs04"),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: Some(100),
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(7),
        protection: ProtectionState::Unprotected,
    };
    let missing = EbsPricingContext {
        capacity: EbsRateSource {
            sku: "NO-SUCH-SKU",
            dimension_code: "NO-SUCH-RATE",
        },
        ..ebs_context(&region)
    };
    let rejected = evaluate_webs04(&[ebs_volume(volume, "us-east-1")], &index, missing);
    assert_eq!(rejected.len(), 1);
    assert_eq!(
        rejected[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    );
    let west_key = resource_key_for_region(volume.volume_id.0, "us-west-2")?;
    let west_finding = report_fixture(
        rejected[0].check,
        rejected[0].volume_id,
        AmountBasis::Gross { usd_micros: 800 },
    )?;
    let west_view = view_for(&west_finding, &west_key, SectionStatus::Complete)?;
    let west_safe = safe_report(&west_view, true)?;
    assert!(matches!(
        evaluate_webs04_report_csv(
            &[ebs_volume(volume, "us-east-1")],
            &index,
            ebs_context(&region),
            PERIOD,
            &west_view,
            &west_safe,
        ),
        Err(Webs04ReportError::MissingReportFinding)
    ));
    let foreign_account_key =
        resource_key_for_scope(volume.volume_id.0, "210987654321", region.as_str())?;
    let foreign_account_finding = report_fixture_with_scope(
        rejected[0].check,
        rejected[0].volume_id,
        AmountBasis::Gross { usd_micros: 800 },
        SOURCE,
        "210987654321",
    )?;
    let foreign_account_view = view_for(
        &foreign_account_finding,
        &foreign_account_key,
        SectionStatus::Complete,
    )?;
    let foreign_account_safe = safe_report(&foreign_account_view, true)?;
    assert!(matches!(
        evaluate_webs04_report_csv(
            &[ebs_volume(volume, "us-east-1")],
            &index,
            ebs_context(&region),
            PERIOD,
            &foreign_account_view,
            &foreign_account_safe,
        ),
        Err(Webs04ReportError::MissingReportFinding)
    ));
    let stale_priced = report_fixture(
        rejected[0].check,
        rejected[0].volume_id,
        AmountBasis::Gross { usd_micros: 800 },
    )?;
    let key = resource_key_for(rejected[0].volume_id.0)?;
    let stale_view = view_for(&stale_priced, &key, SectionStatus::Complete)?;
    let stale_safe = safe_report(&stale_view, true)?;
    assert!(matches!(
        evaluate_webs04_report_csv(
            &[ebs_volume(volume, "us-east-1")],
            &index,
            missing,
            PERIOD,
            &stale_view,
            &stale_safe,
        ),
        Err(Webs04ReportError::Projection(
            Webs04ProjectionError::AmountMismatch
        ))
    ));
    let absent = report_finding_without_amount(rejected[0].check, rejected[0].volume_id)?;
    let rejected_view = view_for(&absent, &key, SectionStatus::Partial)?;
    let rejected_safe = safe_report(&rejected_view, true)?;
    assert_eq!(
        evaluate_webs04_report_csv(
            &[ebs_volume(volume, "us-east-1")],
            &index,
            missing,
            PERIOD,
            &rejected_view,
            &rejected_safe,
        )?,
        SAVINGS_CSV_HEADER
    );

    let recovered = evaluate_webs04(
        &[ebs_volume(volume, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    assert_eq!(recovered.len(), 1);
    assert_eq!(
        recovered[0].disposition,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        }
    );
    let priced = report_fixture(
        recovered[0].check,
        recovered[0].volume_id,
        AmountBasis::Gross { usd_micros: 800 },
    )?;
    let recovered_view = view_for(&priced, &key, SectionStatus::Complete)?;
    let recovered_safe = safe_report(&recovered_view, true)?;
    assert_eq!(
        evaluate_webs04_report_csv(
            &[ebs_volume(volume, "us-east-1")],
            &index,
            ebs_context(&region),
            PERIOD,
            &recovered_view,
            &recovered_safe,
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000800,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn indexed_io2_report_boundary_recovers_after_incomplete_window() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let volume = in_use_io2(ProtectionState::Unprotected);
    let key = resource_key_for(volume.volume_id.0)?;
    let priced_finding = report_fixture(
        CheckId::UnderusedIo2Iops,
        volume.volume_id,
        AmountBasis::Gross { usd_micros: 4_750 },
    )?;
    let priced_view = view_for(&priced_finding, &key, SectionStatus::Complete)?;
    let priced_safe = safe_report(&priced_view, true)?;
    let context = ebs_context(&region);
    let accepted = evaluate_webs04_report_csv(
        &[ebs_volume(volume, "us-east-1")],
        &index,
        context,
        PERIOD,
        &priced_view,
        &priced_safe,
    )?;
    assert_eq!(
        accepted,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.004750,USD,monthly,known\r\n")
    );

    let incomplete = VolumeEvidence {
        observed_iops_p95: Some(UtilizationObservation {
            p95: 1_000,
            window_complete_30d: false,
        }),
        ..volume
    };
    let absent_finding =
        report_finding_without_amount(CheckId::UnderusedIo2Iops, volume.volume_id)?;
    let absent_view = view_for(&absent_finding, &key, SectionStatus::Partial)?;
    let absent_safe = safe_report(&absent_view, true)?;
    let rejected = evaluate_webs04_report_csv(
        &[ebs_volume(incomplete, "us-east-1")],
        &index,
        context,
        PERIOD,
        &absent_view,
        &absent_safe,
    )?;
    assert_eq!(
        rejected,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );

    let recovered = evaluate_webs04_report_csv(
        &[ebs_volume(volume, "us-east-1")],
        &index,
        context,
        PERIOD,
        &priced_view,
        &priced_safe,
    )?;
    assert_eq!(recovered, accepted);
    Ok(())
}

#[test]
fn mismatched_volume_scope_cannot_bind_report_savings() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let volume = VolumeEvidence {
        volume_id: VolumeId("vol-foreign-scope-webs04"),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: Some(100),
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(7),
        protection: ProtectionState::Unprotected,
    };
    let foreign_input = ebs_volume(volume, "us-west-2");
    let stale_finding = report_fixture(
        CheckId::UnmountedProvisionedCapacity,
        volume.volume_id,
        AmountBasis::Gross { usd_micros: 800 },
    )?;
    let foreign_key = resource_key_for_region(volume.volume_id.0, "us-west-2")?;
    let view = view_for(&stale_finding, &foreign_key, SectionStatus::Complete)?;
    let safe = safe_report(&view, true)?;

    assert!(matches!(
        evaluate_webs04_report_csv(
            &[foreign_input],
            &index,
            ebs_context(&region),
            PERIOD,
            &view,
            &safe,
        ),
        Err(Webs04ReportError::MissingReportFinding)
    ));
    Ok(())
}

#[test]
fn identical_unmounted_gp3_duplicates_publish_once_at_report_boundary() -> Result<(), Box<dyn Error>>
{
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let volume = VolumeEvidence {
        volume_id: VolumeId("vol-duplicate-gp3-webs04"),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: Some(100),
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(7),
        protection: ProtectionState::Unprotected,
    };
    let input = ebs_volume(volume, "us-east-1");
    let key = resource_key_for(volume.volume_id.0)?;
    let finding = report_fixture(
        CheckId::UnmountedProvisionedCapacity,
        volume.volume_id,
        AmountBasis::Gross { usd_micros: 800 },
    )?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let safe = safe_report(&view, true)?;

    let csv = evaluate_webs04_report_csv(
        &[input.clone(), input],
        &index,
        ebs_context(&region),
        PERIOD,
        &view,
        &safe,
    )?;
    assert_eq!(
        csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.000800,USD,monthly,known\r\n")
    );
    Ok(())
}

#[test]
fn indexed_batch_flows_through_report_boundary() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let io2 = in_use_io2(ProtectionState::Unprotected);
    let available = VolumeEvidence {
        volume_id: VolumeId("vol-1webs04"),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: Some(100),
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(7),
        protection: ProtectionState::Unprotected,
    };
    let findings = evaluate_webs04(
        &[
            ebs_volume(io2, "us-east-1"),
            ebs_volume(available, "us-east-1"),
        ],
        &index,
        ebs_context(&region),
    );
    assert_eq!(findings.len(), 2);

    let keys = [
        resource_key_for(findings[0].volume_id.0)?,
        resource_key_for(findings[1].volume_id.0)?,
    ];
    let evidence_findings = [
        report_fixture(
            findings[0].check,
            findings[0].volume_id,
            AmountBasis::Gross { usd_micros: 4_750 },
        )?,
        report_fixture(
            findings[1].check,
            findings[1].volume_id,
            AmountBasis::Gross { usd_micros: 800 },
        )?,
    ];
    let stale_report_finding = report_fixture(
        findings[0].check,
        findings[0].volume_id,
        AmountBasis::Gross { usd_micros: 4_751 },
    )?;
    let stale_view = view_for(&stale_report_finding, &keys[0], SectionStatus::Complete)?;
    let stale_safe = safe_report(&stale_view, true)?;
    assert!(matches!(
        encode_webs04_savings_csv(
            &findings[..1],
            ebs_context(&region),
            PERIOD,
            &stale_view,
            &stale_safe
        ),
        Err(Webs04ReportError::Projection(
            Webs04ProjectionError::AmountMismatch
        ))
    ));
    let view = batch_view(&evidence_findings, &keys, SectionStatus::Complete, SOURCE)?;
    let safe = safe_report(&view, true)?;
    assert_eq!(
        encode_webs04_savings_csv(&findings, ebs_context(&region), PERIOD, &view, &safe)?,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,0.004750,USD,monthly,known\r\n123456789012,0.000800,USD,monthly,known\r\n"
        )
    );
    let bad_source = b"cloudwatch://GetMetricData";
    let bad_source_findings = [
        report_fixture_with_source(
            findings[0].check,
            findings[0].volume_id,
            AmountBasis::Gross { usd_micros: 4_750 },
            bad_source,
        )?,
        report_fixture_with_source(
            findings[1].check,
            findings[1].volume_id,
            AmountBasis::Gross { usd_micros: 800 },
            bad_source,
        )?,
    ];
    let bad_source_view = batch_view(
        &bad_source_findings,
        &keys,
        SectionStatus::Complete,
        bad_source,
    )?;
    let bad_source_safe = safe_report(&bad_source_view, true)?;
    assert!(matches!(
        encode_webs04_savings_csv(
            &findings,
            ebs_context(&region),
            PERIOD,
            &bad_source_view,
            &bad_source_safe
        ),
        Err(Webs04ReportError::MissingReportFinding)
    ));
    assert!(matches!(
        evaluate_webs04_report_csv(
            &[
                ebs_volume(io2, "us-east-1"),
                ebs_volume(available, "us-east-1")
            ],
            &index,
            ebs_context(&region),
            PERIOD,
            &bad_source_view,
            &bad_source_safe,
        ),
        Err(Webs04ReportError::MissingReportFinding)
    ));
    assert_eq!(
        evaluate_webs04_report_csv(
            &[
                ebs_volume(io2, "us-east-1"),
                ebs_volume(available, "us-east-1")
            ],
            &index,
            ebs_context(&region),
            PERIOD,
            &view,
            &safe,
        )?,
        format!(
            "{SAVINGS_CSV_HEADER}123456789012,0.004750,USD,monthly,known\r\n123456789012,0.000800,USD,monthly,known\r\n"
        )
    );
    Ok(())
}

#[test]
fn conflicting_duplicates_reach_report_without_savings() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let mut first = in_use_io2(ProtectionState::Unprotected);
    first.provisioned_iops = Some(6_000);
    first.observed_iops_p95 = Some(UtilizationObservation {
        p95: 1_000,
        window_complete_30d: true,
    });
    let conflicting = VolumeEvidence {
        provisioned_iops: Some(7_500),
        observed_iops_p95: Some(UtilizationObservation {
            p95: 6_000,
            window_complete_30d: true,
        }),
        ..first
    };
    let findings = evaluate_webs04(
        &[
            ebs_volume(first, "us-east-1"),
            ebs_volume(conflicting, "us-east-1"),
        ],
        &index,
        ebs_context(&region),
    );
    assert_eq!(findings.len(), 1);
    assert_eq!(
        findings[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)
    );

    let key = resource_key_for(findings[0].volume_id.0)?;
    let stale_report_finding = report_fixture(
        findings[0].check,
        findings[0].volume_id,
        AmountBasis::Gross { usd_micros: 1_000 },
    )?;
    let stale_view = view_for(&stale_report_finding, &key, SectionStatus::Complete)?;
    let safe_stale = safe_report(&stale_view, true)?;
    assert!(matches!(
        encode_webs04_savings_csv(
            &findings,
            ebs_context(&region),
            PERIOD,
            &stale_view,
            &safe_stale
        ),
        Err(Webs04ReportError::Projection(
            Webs04ProjectionError::AmountMismatch
        ))
    ));
    let raw = report_finding_without_amount(findings[0].check, findings[0].volume_id)?;
    let view = view_for(&raw, &key, SectionStatus::Partial)?;
    let safe = safe_report(&view, true)?;
    let csv = evaluate_webs04_report_csv(
        &[
            ebs_volume(first, "us-east-1"),
            ebs_volume(conflicting, "us-east-1"),
        ],
        &index,
        ebs_context(&region),
        PERIOD,
        &view,
        &safe,
    )?;
    assert_eq!(csv, SAVINGS_CSV_HEADER);
    Ok(())
}

#[test]
fn priced_disposition_projects_its_savings_into_the_csv() -> Result<(), Box<dyn Error>> {
    let key = resource_key()?;
    let vol = priced_io2();
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let findings = evaluate_webs04(
        &[ebs_volume(vol, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    let disposition = classify_io2_indexed(&vol);
    assert_eq!(
        disposition,
        Disposition::Finding {
            removable_quantity: 4_750,
            monthly_savings: 4_750,
            guidance: Guidance::Available,
        },
    );
    let finding = report_fixture(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        AmountBasis::Gross { usd_micros: 4_750 },
    )?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let safe = safe_report(&view, true)?;
    let csv = encode_webs04_savings_csv(&findings, ebs_context(&region), PERIOD, &view, &safe)?;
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
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let valid_results = evaluate_webs04(
        &[ebs_volume(valid_volume, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    let valid = classify_io2_indexed(&valid_volume);
    let valid_amount = match valid {
        Disposition::Finding {
            monthly_savings, ..
        } => monthly_savings,
        other => return Err(format!("expected priced EBS disposition, got {other:?}").into()),
    };
    assert_eq!(valid_amount, 4_750);
    let valid_finding = report_fixture(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        AmountBasis::Gross { usd_micros: 4_750 },
    )?;
    let valid_view = view_for(&valid_finding, &key, SectionStatus::Complete)?;
    let valid_safe = safe_report(&valid_view, true)?;
    assert_eq!(
        encode_webs04_savings_csv(
            &valid_results,
            ebs_context(&region),
            PERIOD,
            &valid_view,
            &valid_safe
        )?,
        format!("{SAVINGS_CSV_HEADER}123456789012,0.004750,USD,monthly,known\r\n")
    );

    let missing_window = VolumeEvidence {
        observed_iops_p95: Some(UtilizationObservation {
            p95: 1000,
            window_complete_30d: false,
        }),
        ..in_use_io2(ProtectionState::Unprotected)
    };
    let adverse_results = evaluate_webs04(
        &[ebs_volume(missing_window, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    assert_eq!(
        classify_io2_indexed(&missing_window),
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
    let adverse_finding =
        report_finding_without_amount(CheckId::UnderusedIo2Iops, VolumeId(SUBJECT_STR))?;
    let adverse_view = view_for(&adverse_finding, &key, SectionStatus::Partial)?;
    let adverse_safe = safe_report(&adverse_view, true)?;
    let adverse_csv = encode_webs04_savings_csv(
        &adverse_results,
        ebs_context(&region),
        PERIOD,
        &adverse_view,
        &adverse_safe,
    )?;
    assert_eq!(
        adverse_csv,
        format!("{SAVINGS_CSV_HEADER}123456789012,,USD,monthly,unknown\r\n")
    );
    assert!(!adverse_csv.contains(",0.004750,"));
    assert!(!adverse_csv.contains(",0,"));

    let missing_capacity = VolumeEvidence {
        volume_id: VolumeId(SUBJECT_STR),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: None,
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(7),
        protection: ProtectionState::Unprotected,
    };
    let capacity_results = evaluate_webs04(
        &[ebs_volume(missing_capacity, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    assert_eq!(
        classify_gp3_indexed(&missing_capacity),
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
    let capacity_finding = report_finding_without_amount(
        CheckId::UnmountedProvisionedCapacity,
        VolumeId(SUBJECT_STR),
    )?;
    let capacity_view = view_for(&capacity_finding, &key, SectionStatus::Partial)?;
    let capacity_safe = safe_report(&capacity_view, true)?;
    let capacity_csv = encode_webs04_savings_csv(
        &capacity_results,
        ebs_context(&region),
        PERIOD,
        &capacity_view,
        &capacity_safe,
    )?;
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
    let finding = report_fixture(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        AmountBasis::Gross { usd_micros: 4_750 },
    )?;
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
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let findings = evaluate_webs04(
        &[ebs_volume(vol, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    let finding = report_fixture(
        CheckId::UnderusedIo2Iops,
        VolumeId(SUBJECT_STR),
        AmountBasis::Gross { usd_micros: 4_750 },
    )?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let safe = safe_report(&view, false)?;
    let csv = encode_webs04_savings_csv(&findings, ebs_context(&region), PERIOD, &view, &safe)?;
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
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
    let missing_obs = VolumeEvidence {
        observed_iops_p95: None,
        ..in_use_io2(ProtectionState::Unprotected)
    };
    let adverse_results = evaluate_webs04(
        &[ebs_volume(missing_obs, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    let adverse = classify_io2_indexed(&missing_obs);
    let finding = report_finding_without_amount(CheckId::UnderusedIo2Iops, VolumeId(SUBJECT_STR))?;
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
    let region = Region::parse("us-east-1")?;
    let index = indexed_prices();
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
    let findings = evaluate_webs04(
        &[ebs_volume(vol, "us-east-1")],
        &index,
        ebs_context(&region),
    );
    let disposition = classify_gp3_indexed(&vol);
    assert_eq!(
        disposition,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        },
    );
    let finding = report_fixture(
        CheckId::UnmountedProvisionedCapacity,
        VolumeId(SUBJECT_STR),
        AmountBasis::Gross { usd_micros: 800 },
    )?;
    let view = view_for(&finding, &key, SectionStatus::Complete)?;
    let safe = safe_report(&view, true)?;
    let csv = encode_webs04_savings_csv(&findings, ebs_context(&region), PERIOD, &view, &safe)?;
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
    let items = evaluate_webs04(
        &[
            ebs_volume(vol, "us-east-1"),
            ebs_volume(vol, "us-east-1"),
            ebs_volume(vol, "us-east-1"),
        ],
        &index,
        ebs_context(&region),
    );
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].check, CheckId::UnderusedIo2Iops);
    assert!(matches!(items[0].disposition, Disposition::Finding { .. }));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xE0B5_0401),
        ..ProptestConfig::default()
    })]

    #[test]
    fn public_ebs_report_prices_only_each_policy_component(
        p95 in 1i128..=10_000,
        excess_iops in 1i128..=10_000,
        provisioned_gib in 1i128..=500,
    ) -> Result<(), TestCaseError> {
        let region = Region::parse("us-east-1")
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let index = indexed_prices();
        let iops_target = (p95 * 5 + 3) / 4;
        let io2 = VolumeEvidence {
            volume_id: VolumeId("vol-property-io2-webs04"),
            volume_type: VolumeType::Io2,
            state: VolumeState::InUse,
            provisioned_gib: Some(100),
            provisioned_iops: Some(iops_target + excess_iops),
            observed_iops_p95: Some(UtilizationObservation {
                p95,
                window_complete_30d: true,
            }),
            unattached_days: None,
            protection: ProtectionState::Unprotected,
        };
        let gp3 = VolumeEvidence {
            volume_id: VolumeId("vol-property-gp3-webs04"),
            volume_type: VolumeType::Gp3,
            state: VolumeState::Available,
            provisioned_gib: Some(provisioned_gib),
            provisioned_iops: None,
            observed_iops_p95: None,
            unattached_days: Some(7),
            protection: ProtectionState::Unprotected,
        };
        let io2_savings_micros = excess_iops;
        let gp3_savings_micros = provisioned_gib * 8;
        let findings = [
            report_fixture(
                CheckId::UnderusedIo2Iops,
                io2.volume_id,
                AmountBasis::Gross {
                    usd_micros: u64::try_from(io2_savings_micros)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?,
                },
            )
            .map_err(|error| TestCaseError::fail(error.to_string()))?,
            report_fixture(
                CheckId::UnmountedProvisionedCapacity,
                gp3.volume_id,
                AmountBasis::Gross {
                    usd_micros: u64::try_from(gp3_savings_micros)
                        .map_err(|error| TestCaseError::fail(error.to_string()))?,
                },
            )
            .map_err(|error| TestCaseError::fail(error.to_string()))?,
        ];
        let keys = [
            resource_key_for(io2.volume_id.0)
                .map_err(|error| TestCaseError::fail(error.to_string()))?,
            resource_key_for(gp3.volume_id.0)
                .map_err(|error| TestCaseError::fail(error.to_string()))?,
        ];
        let view = batch_view(&findings, &keys, SectionStatus::Complete, SOURCE)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let safe = safe_report(&view, true)
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let report = evaluate_webs04_report_csv(
            &[
                ebs_volume(io2, "us-east-1"),
                ebs_volume(gp3, "us-east-1"),
            ],
            &index,
            ebs_context(&region),
            PERIOD,
            &view,
            &safe,
        )
        .map_err(|error| TestCaseError::fail(error.to_string()))?;
        let expected = format!(
            "{SAVINGS_CSV_HEADER}123456789012,{}.{:06},USD,monthly,known\r\n123456789012,{}.{:06},USD,monthly,known\r\n",
            io2_savings_micros / 1_000_000,
            io2_savings_micros % 1_000_000,
            gp3_savings_micros / 1_000_000,
            gp3_savings_micros % 1_000_000,
        );
        prop_assert_eq!(report, expected);
        Ok(())
    }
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
