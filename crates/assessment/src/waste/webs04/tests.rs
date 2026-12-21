//! Consumer-visible tests for the webs04 waste checks.

use super::*;
use crate::prices::p01::PriceDate;
use crate::prices::p02::ingest_offer_file;
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use std::error::Error;

const EBS_OFFER: &[u8] = br#"{
  "formatVersion":"v1.0",
  "publicationDate":"2026-02-01T00:00:00Z",
  "products":{
    "IOPS-SKU":{"sku":"IOPS-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonEC2","usagetype":"EBS:VolumeP-IOPS.io2","volumeApiName":"io2"}},
    "STORAGE-SKU":{"sku":"STORAGE-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonEC2","usagetype":"EBS:VolumeUsage.gp3","volumeApiName":"gp3"}}
  },
  "terms":{"OnDemand":{
    "IOPS-SKU":{"IOPS-TERM":{"offerTermCode":"IOPS-TERM","sku":"IOPS-SKU","effectiveDate":"2026-01-01T00:00:00Z","priceDimensions":{"IOPS-RATE":{"rateCode":"IOPS-RATE","description":"io2 provisioned IOPS-month","unit":"IOPS-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.000001"}}}}},
    "STORAGE-SKU":{"STORAGE-TERM":{"offerTermCode":"STORAGE-TERM","sku":"STORAGE-SKU","effectiveDate":"2026-01-01T00:00:00Z","priceDimensions":{"STORAGE-RATE":{"rateCode":"STORAGE-RATE","description":"gp3 GB-month","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.000008"}}}}}
  }}
}"#;

fn pricing_context(region: &Region) -> Result<EbsPricingContext<'_>, Box<dyn Error>> {
    Ok(EbsPricingContext {
        partition: Partition::Aws,
        account: "123456789012",
        region,
        at: PriceInstant::midnight(PriceDate::parse("2026-02-15")?),
        iops: EbsRateSource {
            sku: "IOPS-SKU",
            dimension_code: "IOPS-RATE",
        },
        capacity: EbsRateSource {
            sku: "STORAGE-SKU",
            dimension_code: "STORAGE-RATE",
        },
    })
}

fn indexed_ebs_prices(region: Region) -> Result<PriceIndex, Box<dyn Error>> {
    ingest_offer_file(Partition::Aws, region, EBS_OFFER)
}

fn scoped_input(volume: VolumeEvidence) -> Result<EbsVolumeInput, Box<dyn Error>> {
    scoped_input_in(volume, "123456789012", "us-east-1")?
}

fn scoped_input_in(
    volume: VolumeEvidence,
    account: &str,
    region: &str,
) -> Result<EbsVolumeInput, Box<dyn Error>> {
    Ok(EbsVolumeInput {
        partition: Partition::Aws,
        resource: inventory_core::inventory::ResourceKey {
            account: inventory_core::inventory::AccountId::parse(account)?,
            region: Region::parse(region)?,
            kind: inventory_core::inventory::Kind::parse("AWS::EC2::Volume")?,
            id: inventory_core::inventory::ResourceId::parse(volume.volume_id.0)?,
        },
        evidence: volume,
    })
}

fn obs(p95: i128) -> UtilizationObservation {
    UtilizationObservation {
        p95,
        window_complete_30d: true,
    }
}

fn io2_vol(
    gib: i128,
    provisioned_iops: Option<i128>,
    observed_iops: Option<i128>,
) -> VolumeEvidence {
    VolumeEvidence {
        volume_id: VolumeId("vol-0webs04"),
        volume_type: VolumeType::Io2,
        state: VolumeState::InUse,
        provisioned_gib: Some(gib),
        provisioned_iops,
        observed_iops_p95: observed_iops.map(obs),
        unattached_days: Some(30),
        protection: ProtectionState::Unprotected,
        iops_rate_per_unit_month: Some(1),
        storage_rate_per_gib_month: Some(9),
    }
}

fn gp3_vol(gib: i128) -> VolumeEvidence {
    VolumeEvidence {
        volume_id: VolumeId("vol-1webs04"),
        volume_type: VolumeType::Gp3,
        state: VolumeState::Available,
        provisioned_gib: Some(gib),
        provisioned_iops: None,
        observed_iops_p95: None,
        unattached_days: Some(30),
        protection: ProtectionState::Unprotected,
        iops_rate_per_unit_month: None,
        storage_rate_per_gib_month: Some(8),
    }
}

#[test]
fn stable_check_ids_and_table_are_distinct_and_complete() {
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_eq!(
        CheckId::UnderusedIo2Iops.as_str(),
        "webs04.underused_io2_iops"
    );
    assert_eq!(
        CheckId::UnderusedIo2Iops.finding_rule_id(),
        b"webs04.underused_io2_iops"
    );
    assert_eq!(
        CheckId::UnmountedProvisionedCapacity.as_str(),
        "webs04.unmounted_provisioned_capacity"
    );
    assert_eq!(
        CheckId::UnmountedProvisionedCapacity.finding_rule_id(),
        b"webs04.unmounted_provisioned_capacity"
    );
    assert_ne!(CHECK_TABLE[0].id, CHECK_TABLE[1].id);
    assert_eq!(
        CHECK_TABLE[0].remediation,
        Remediation::ReduceProvisionedIops
    );
    assert_eq!(CHECK_TABLE[1].remediation, Remediation::DeleteVolume);
}

// ---- underused io2 IOPS: happy path ----

#[test]
fn price_index_rejects_wrong_billing_unit() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let bad_unit_offer = br#"{"formatVersion":"v1.0","publicationDate":"2026-02-01T00:00:00Z","products":{"IOPS-SKU":{"sku":"IOPS-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonEC2","usagetype":"EBS:VolumeP-IOPS.io2","volumeApiName":"io2"}}},"terms":{"OnDemand":{"IOPS-SKU":{"IOPS-TERM":{"offerTermCode":"IOPS-TERM","sku":"IOPS-SKU","effectiveDate":"2026-01-01T00:00:00Z","priceDimensions":{"IOPS-RATE":{"rateCode":"IOPS-RATE","description":"wrong iops rate unit","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.000001"}}}}}}}}"#;
    let index = ingest_offer_file(Partition::Aws, region.clone(), bad_unit_offer)?;
    let volume = io2_vol(100, Some(6000), Some(1000));
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(volume)?,
            &index,
            pricing_context(&region)?
        ),
        Disposition::NotAssessed(NotAssessedReason::InvalidPriceUnitOrCurrency)
    );
    Ok(())
}

#[test]
fn price_index_scopes_currency_units_effective_date_and_publication() -> Result<(), Box<dyn Error>>
{
    let region = Region::parse("us-east-1")?;
    let index = indexed_ebs_prices(region.clone())?;
    let context = pricing_context(&region)?;
    let io2 = io2_vol(100, Some(6000), Some(1000));
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(io2)?,
            &index,
            context
        ),
        Disposition::Finding {
            removable_quantity: 4750,
            monthly_savings: 4750,
            guidance: Guidance::Available
        }
    );
    let unmounted = gp3_vol(100);
    assert_eq!(
        classify_with_price_index(
            CheckId::UnmountedProvisionedCapacity,
            &scoped_input(unmounted)?,
            &index,
            context
        ),
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available
        }
    );
    let wrong_region = Region::parse("us-west-2")?;
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input_in(io2, "123456789012", "us-west-2")?,
            &index,
            pricing_context(&wrong_region)?
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingPricingScope)
    );
    let early_context = EbsPricingContext {
        at: PriceInstant::midnight(PriceDate::parse("2025-12-31")?),
        ..context
    };
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(io2)?,
            &index,
            early_context
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingPricingScope)
    );
    let missing_price = EbsPricingContext {
        iops: EbsRateSource {
            sku: "ABSENT-SKU",
            dimension_code: "ABSENT-RATE",
        },
        ..context
    };
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(io2)?,
            &index,
            missing_price
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    );
    let missing_fields = VolumeEvidence {
        provisioned_iops: None,
        ..io2
    };
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(missing_fields)?,
            &index,
            context
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
    Ok(())
}

#[test]
fn production_batch_prices_iops_and_available_capacity() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_ebs_prices(region.clone())?;
    let context = pricing_context(&region)?;
    let io2 = io2_vol(100, Some(6000), Some(1000));
    let available = gp3_vol(100);
    let findings = evaluate_webs04(
        &[scoped_input(io2)?, scoped_input(available)?],
        &index,
        context,
    );
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0].check, CheckId::UnderusedIo2Iops);
    assert_eq!(
        findings[0].disposition,
        Disposition::Finding {
            removable_quantity: 4750,
            monthly_savings: 4750,
            guidance: Guidance::Available,
        }
    );
    assert_eq!(findings[1].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(
        findings[1].disposition,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        }
    );
    Ok(())
}

#[test]
fn production_batch_rejects_volumes_outside_pricing_account_and_region()
-> Result<(), Box<dyn Error>> {
    let context_region = Region::parse("us-east-1")?;
    let index = indexed_ebs_prices(context_region.clone())?;
    let volume = gp3_vol(100);
    let findings = evaluate_webs04(
        &[
            scoped_input(volume)?,
            scoped_input_in(volume, "123456789012", "us-west-2")?,
            scoped_input_in(volume, "210987654321", "us-east-1")?,
        ],
        &index,
        pricing_context(&context_region)?,
    );
    assert_eq!(findings.len(), 3);
    assert_eq!(findings[0].resource.region.as_str(), "us-east-1");
    assert_eq!(
        findings[0].disposition,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        }
    );
    for finding in &findings[1..] {
        assert_eq!(
            finding.disposition,
            Disposition::NotAssessed(NotAssessedReason::MissingPricingScope)
        );
        assert!(monthly_savings_usd_text(&finding.disposition).is_none());
    }
    assert_eq!(findings[1].resource.region.as_str(), "us-west-2");
    assert_eq!(findings[2].resource.account.as_str(), "210987654321");
    Ok(())
}

#[test]
fn production_batch_rejects_missing_unmounted_quote_and_recovers() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_ebs_prices(region.clone())?;
    let context = pricing_context(&region)?;
    let volume = gp3_vol(100);
    let missing = EbsPricingContext {
        capacity: EbsRateSource {
            sku: "MISSING-SKU",
            dimension_code: "MISSING-RATE",
        },
        ..context
    };
    let rejected = evaluate_webs04(&[scoped_input(volume)?], &index, missing);
    assert_eq!(rejected.len(), 1);
    assert_eq!(
        rejected[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    );
    assert!(monthly_savings_usd_text(&rejected[0].disposition).is_none());

    let recovered = evaluate_webs04(&[scoped_input(volume)?], &index, context);
    assert_eq!(recovered.len(), 1);
    assert_eq!(
        recovered[0].disposition,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        }
    );
    Ok(())
}

#[test]
fn production_batch_rejects_conflicting_duplicate_volume_observations() -> Result<(), Box<dyn Error>>
{
    let region = Region::parse("us-east-1")?;
    let index = indexed_ebs_prices(region.clone())?;
    let context = pricing_context(&region)?;
    let first = io2_vol(100, Some(6000), Some(1000));
    let conflicting = VolumeEvidence {
        provisioned_iops: Some(7500),
        observed_iops_p95: Some(obs(6000)),
        ..first
    };
    let recovered = io2_vol(100, Some(6000), Some(1000));
    let rejected = evaluate_webs04(
        &[scoped_input(first)?, scoped_input(conflicting)?],
        &index,
        context,
    );
    assert_eq!(rejected.len(), 1);
    assert_eq!(
        rejected[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)
    );
    let recovered = evaluate_webs04(&[scoped_input(recovered)?], &index, context);
    assert_eq!(recovered.len(), 1);
    assert!(matches!(
        recovered[0].disposition,
        Disposition::Finding {
            monthly_savings: 4750,
            ..
        }
    ));
    Ok(())
}

#[test]
fn production_batch_keeps_identical_duplicate_observations_single() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_ebs_prices(region.clone())?;
    let context = pricing_context(&region)?;
    let vol = io2_vol(100, Some(6000), Some(1000));
    let findings = evaluate_webs04(&[scoped_input(vol)?, scoped_input(vol)?], &index, context);
    assert_eq!(findings.len(), 1);
    assert!(matches!(
        findings[0].disposition,
        Disposition::Finding {
            monthly_savings: 4750,
            ..
        }
    ));
    Ok(())
}

#[test]
fn price_index_batch_preserves_separate_positive_checks_and_active_no_match()
-> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let index = indexed_ebs_prices(region.clone())?;
    let context = pricing_context(&region)?;
    let io2 = io2_vol(100, Some(6000), Some(1000));
    let mut active = io2;
    active.volume_id = VolumeId("vol-active-webs04");
    active.provisioned_iops = Some(7500);
    active.observed_iops_p95 = Some(obs(6000));
    let unmounted = gp3_vol(100);
    let findings = evaluate_webs04(
        &[
            scoped_input(io2)?,
            scoped_input(unmounted)?,
            scoped_input(active)?,
        ],
        &index,
        context,
    );
    assert_eq!(findings.len(), 4);
    assert!(matches!(
        findings[0].disposition,
        Disposition::Finding {
            monthly_savings: 4750,
            ..
        }
    ));
    assert!(matches!(
        findings[1].disposition,
        Disposition::Finding {
            monthly_savings: 800,
            ..
        }
    ));
    assert_eq!(
        findings[2].disposition,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    assert_eq!(findings[2].volume_id, active.volume_id);
    assert_eq!(findings[3].disposition, Disposition::NotEligible);
    Ok(())
}

#[test]
fn underused_io2_priced_when_removable_meets_headroom() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    // target = max(ceil(1.25 * 1000), 0) = 1250; 6000 - 1250 = 4750.
    let c = classify_with_price_index(
        CheckId::UnderusedIo2Iops,
        &scoped_input(io2_vol(100, Some(6000), Some(1000)))?,
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    assert_eq!(
        c,
        Disposition::Finding {
            removable_quantity: 4750,
            monthly_savings: 4750,
            guidance: Guidance::Available,
        }
    );
    Ok(())
}

#[test]
fn underused_io2_iops_positive_quantity_missing_price_is_not_assessed() -> Result<(), Box<dyn Error>>
{
    let volume = io2_vol(100, Some(6000), Some(1000));
    let region = Region::parse("us-east-1")?;
    let missing_sku = EbsPricingContext {
        iops: EbsRateSource {
            sku: "MISSING-SKU",
            dimension_code: "IOPS-RATE",
        },
        ..pricing_context(&region)?
    };
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(volume)?,
            &indexed_ebs_prices(region.clone())?,
            missing_sku,
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    );
    let missing_interval = VolumeEvidence {
        observed_iops_p95: Some(UtilizationObservation {
            p95: 1000,
            window_complete_30d: false,
        }),
        ..volume
    };
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(missing_interval)?,
            &indexed_ebs_prices(region.clone())?,
            pricing_context(&region)?,
        ),
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
    Ok(())
}

#[test]
fn underused_io2_scales_with_rate_and_usage() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    // target = ceil(1.25 * 2000) = 2500; 8000 - 2500 = 5500 × 2 = 11000.
    let vol = io2_vol(200, Some(8000), Some(2000));
    let c = classify_with_price_index(
        CheckId::UnderusedIo2Iops,
        &scoped_input(vol)?,
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    assert_eq!(
        c,
        Disposition::Finding {
            removable_quantity: 5500,
            monthly_savings: 11000,
            guidance: Guidance::Available,
        }
    );
    Ok(())
}

#[test]
fn underused_io2_boundary_exact_flags() {
    // target = max(ceil(1.25 * 5000), 0) = 6250; 6250 - 6250 = 0 => NoFinding.
    let c = classify_test(
        CheckId::UnderusedIo2Iops,
        &io2_vol(100, Some(6250), Some(5000)),
    );
    assert_eq!(
        c,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
}

#[test]
fn underused_io2_one_above_headroom_flags() {
    // 6251 - 6250 = 1 removable => Priced with savings 1.
    let c = classify_test(
        CheckId::UnderusedIo2Iops,
        &io2_vol(100, Some(6251), Some(5000)),
    );
    assert_eq!(
        c,
        Disposition::Finding {
            removable_quantity: 1,
            monthly_savings: 1,
            guidance: Guidance::Available,
        }
    );
}

#[test]
fn underused_io2_active_usage_is_no_match() {
    // Observed exactly provisioned: removable 0 => no savings claim.
    let c = classify_test(
        CheckId::UnderusedIo2Iops,
        &io2_vol(100, Some(1000), Some(1000)),
    );
    assert_eq!(
        c,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
}

#[test]
fn underused_io2_observed_above_provisioned_never_claims_savings() {
    // 1000 - 1250 <= 0 => NoFinding, never a negative claim.
    let c = classify_test(
        CheckId::UnderusedIo2Iops,
        &io2_vol(100, Some(1000), Some(1500)),
    );
    assert_eq!(
        c,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
}

#[test]
fn gp3_free_baseline_raises_target_above_headroom() {
    // gp3 free baseline 3000 > headroom ceil(1.25 * 1000) = 1250.
    let vol = VolumeEvidence {
        volume_type: VolumeType::Gp3,
        ..io2_vol(100, Some(6000), Some(1000))
    };
    let c = classify_test(CheckId::UnderusedIo2Iops, &vol);
    assert_eq!(c, Disposition::NotEligible);
}

#[test]
fn non_io2_volume_is_not_eligible_for_underused_check() {
    let gp3 = gp3_vol(100);
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &gp3),
        Disposition::NotEligible
    );
    let io1 = VolumeEvidence {
        volume_id: VolumeId("vol-2webs04"),
        volume_type: VolumeType::Io1,
        ..gp3_vol(100)
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &io1),
        Disposition::NotEligible
    );
}

#[test]
fn in_use_volume_is_not_eligible_for_unmounted_check() {
    let c = classify_test(
        CheckId::UnmountedProvisionedCapacity,
        &io2_vol(100, Some(6000), Some(1000)),
    );
    assert_eq!(c, Disposition::NotEligible);
}

// ---- unmounted provisioned capacity: happy path ----

#[test]
fn unmounted_priced_storage_only() -> Result<(), Box<dyn Error>> {
    // 100 GiB × 8 = 800.
    let region = Region::parse("us-east-1")?;
    let c = classify_with_price_index(
        CheckId::UnmountedProvisionedCapacity,
        &scoped_input(gp3_vol(100))?,
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    assert_eq!(
        c,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        }
    );
    Ok(())
}

#[test]
fn unmounted_boundary_exact_flags() -> Result<(), Box<dyn Error>> {
    // 100 GiB × 1 = 100 exactly at the observed 7-day horizon and priced.
    let vol = VolumeEvidence {
        unattached_days: Some(7),
        ..gp3_vol(100)
    };
    let region = Region::parse("us-east-1")?;
    let c = classify_with_price_index(
        CheckId::UnmountedProvisionedCapacity,
        &scoped_input(vol)?,
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    assert_eq!(
        c,
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::Available,
        }
    );
    Ok(())
}

#[test]
fn unmounted_one_below_threshold_does_not_flag() {
    // 6 days < 7 => NoFinding.
    let vol = VolumeEvidence {
        unattached_days: Some(6),
        ..gp3_vol(100)
    };
    let c = classify_test(CheckId::UnmountedProvisionedCapacity, &vol);
    assert_eq!(
        c,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
}

#[test]
fn unmounted_missing_required_capacity_is_not_assessed_even_below_threshold() {
    let vol = VolumeEvidence {
        provisioned_gib: None,
        unattached_days: Some(6),
        ..gp3_vol(100)
    };
    assert_eq!(
        classify_test(CheckId::UnmountedProvisionedCapacity, &vol),
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
}

#[test]
fn unmounted_zero_size_volume_never_claims_savings() {
    let c = classify_test(CheckId::UnmountedProvisionedCapacity, &gp3_vol(0));
    assert_eq!(
        c,
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
}

// ---- missing evidence: not assessed, never a guess ----

#[test]
fn underused_missing_usage_observation_is_not_assessed() {
    let vol = VolumeEvidence {
        observed_iops_p95: None,
        ..io2_vol(100, Some(6000), None)
    };
    let c = classify_test(CheckId::UnderusedIo2Iops, &vol);
    assert_eq!(
        c,
        Disposition::NotAssessed(NotAssessedReason::MissingUtilizationEvidence)
    );
}

#[test]
fn underused_incomplete_window_is_not_assessed() {
    let vol = VolumeEvidence {
        observed_iops_p95: Some(UtilizationObservation {
            p95: 1000,
            window_complete_30d: false,
        }),
        ..io2_vol(100, Some(6000), Some(1000))
    };
    let c = classify_test(CheckId::UnderusedIo2Iops, &vol);
    assert_eq!(
        c,
        Disposition::NotAssessed(NotAssessedReason::ObservationIncomplete)
    );
}

#[test]
fn underused_missing_provisioned_iops_is_not_assessed() {
    let vol = VolumeEvidence {
        provisioned_iops: None,
        ..io2_vol(100, None, Some(1000))
    };
    let c = classify_test(CheckId::UnderusedIo2Iops, &vol);
    assert_eq!(
        c,
        Disposition::NotAssessed(NotAssessedReason::MissingRequiredField)
    );
}

#[test]
fn unmounted_below_threshold_does_not_require_price() -> Result<(), Box<dyn Error>> {
    let volume = VolumeEvidence {
        unattached_days: Some(6),
        ..gp3_vol(100)
    };
    let region = Region::parse("us-east-1")?;
    let mut context = pricing_context(&region)?;
    context.capacity = EbsRateSource {
        sku: "MISSING-SKU",
        dimension_code: "MISSING-RATE",
    };
    assert_eq!(
        classify_with_price_index(
            CheckId::UnmountedProvisionedCapacity,
            &scoped_input(volume)?,
            &indexed_ebs_prices(region.clone())?,
            context,
        ),
        Disposition::NoFinding(NoFindingReason::NoRemovableCapacity)
    );
    Ok(())
}

#[test]
fn underused_missing_iops_rate_is_no_economic_claim() -> Result<(), Box<dyn Error>> {
    let vol = io2_vol(100, Some(6000), Some(1000));
    let region = Region::parse("us-east-1")?;
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(vol)?,
            &indexed_ebs_prices(region.clone())?,
            EbsPricingContext {
                iops: EbsRateSource {
                    sku: "ABSENT-SKU",
                    dimension_code: "ABSENT-RATE"
                },
                ..pricing_context(&region)?
            },
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    );
    Ok(())
}

#[test]
fn unmounted_missing_unattached_interval_is_not_assessed() {
    let vol = VolumeEvidence {
        unattached_days: None,
        ..gp3_vol(100)
    };
    let c = classify_test(CheckId::UnmountedProvisionedCapacity, &vol);
    assert_eq!(
        c,
        Disposition::NotAssessed(NotAssessedReason::MissingObservationInterval)
    );
}

#[test]
fn unmounted_missing_storage_rate_is_no_economic_claim() -> Result<(), Box<dyn Error>> {
    let vol = gp3_vol(100);
    let region = Region::parse("us-east-1")?;
    assert_eq!(
        classify_with_price_index(
            CheckId::UnmountedProvisionedCapacity,
            &scoped_input(vol)?,
            &indexed_ebs_prices(region.clone())?,
            EbsPricingContext {
                capacity: EbsRateSource {
                    sku: "ABSENT-SKU",
                    dimension_code: "ABSENT-RATE"
                },
                ..pricing_context(&region)?
            },
        ),
        Disposition::NotAssessed(NotAssessedReason::MissingPriceEvidence)
    );
    Ok(())
}

#[test]
fn unknown_state_is_not_assessed_for_both_checks() {
    let vol = VolumeEvidence {
        state: VolumeState::Unknown,
        ..io2_vol(100, Some(6000), Some(1000))
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &vol),
        Disposition::NotAssessed(NotAssessedReason::StateUnknown)
    );
    assert_eq!(
        classify_test(CheckId::UnmountedProvisionedCapacity, &vol),
        Disposition::NotAssessed(NotAssessedReason::StateUnknown)
    );
}

// ---- invalid values ----

#[test]
fn negative_quantities_are_not_assessed() {
    let negative_gib = VolumeEvidence {
        provisioned_gib: Some(-5),
        ..io2_vol(-5, Some(6000), Some(1000))
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &negative_gib),
        Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_iops = VolumeEvidence {
        provisioned_iops: Some(-6000),
        ..io2_vol(100, Some(-6000), Some(1000))
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &negative_iops),
        Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_obs = VolumeEvidence {
        observed_iops_p95: Some(UtilizationObservation {
            p95: -1000,
            window_complete_30d: true,
        }),
        ..io2_vol(100, Some(6000), Some(-1000))
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &negative_obs),
        Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
    let negative_days = VolumeEvidence {
        unattached_days: Some(-1),
        ..gp3_vol(100)
    };
    assert_eq!(
        classify_test(CheckId::UnmountedProvisionedCapacity, &negative_days),
        Disposition::NotAssessed(NotAssessedReason::InvalidQuantity)
    );
}

#[test]
fn underused_io2_positive_quantity_zero_price_is_no_economic_claim() -> Result<(), Box<dyn Error>> {
    let region = Region::parse("us-east-1")?;
    let zero_offer = br#"{"formatVersion":"v1.0","publicationDate":"2026-02-01T00:00:00Z","products":{"IOPS-SKU":{"sku":"IOPS-SKU","attributes":{"regionCode":"us-east-1","servicecode":"AmazonEC2","usagetype":"EBS:VolumeP-IOPS.io2","volumeApiName":"io2"}}},"terms":{"OnDemand":{"IOPS-SKU":{"IOPS-TERM":{"offerTermCode":"IOPS-TERM","sku":"IOPS-SKU","effectiveDate":"2026-01-01T00:00:00Z","priceDimensions":{"IOPS-RATE":{"rateCode":"IOPS-RATE","description":"io2 IOPS-month","unit":"IOPS-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0"}}}}}}}}"#;
    let index = ingest_offer_file(Partition::Aws, region.clone(), zero_offer)?;
    assert_eq!(
        classify_with_price_index(
            CheckId::UnderusedIo2Iops,
            &scoped_input(io2_vol(100, Some(6000), Some(1000)))?,
            &index,
            pricing_context(&region)?,
        ),
        Disposition::NoEconomicClaim(NoEconomicReason::ZeroMonthlySavings)
    );
    Ok(())
}

fn negative_rates_are_not_assessed() {
    let iops_rate = VolumeEvidence {
        iops_rate_per_unit_month: Some(-1),
        ..io2_vol(100, Some(6000), Some(1000))
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &iops_rate),
        Disposition::NotAssessed(NotAssessedReason::InvalidRate)
    );
    let storage_rate = VolumeEvidence {
        storage_rate_per_gib_month: Some(-9),
        ..gp3_vol(100)
    };
    assert_eq!(
        classify_test(CheckId::UnmountedProvisionedCapacity, &storage_rate),
        Disposition::NotAssessed(NotAssessedReason::InvalidRate)
    );
}

#[test]
fn overflow_is_not_assessed_not_panicked() {
    let exact = VolumeEvidence {
        ..io2_vol(100, Some(i128::MAX), Some(0))
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &exact),
        Disposition::Finding {
            removable_quantity: i128::MAX,
            monthly_savings: i128::MAX,
            guidance: Guidance::Available,
        }
    );
    let overflowing = VolumeEvidence {
        ..io2_vol(100, Some(i128::MAX), Some(0))
    };
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &overflowing),
        Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
    let c = classify_test(
        CheckId::UnmountedProvisionedCapacity,
        &io2_vol(i128::MAX, None, None),
    );
    assert_eq!(c, Disposition::NotEligible);
    let unmounted = VolumeEvidence {
        volume_id: VolumeId("vol-3webs04"),
        state: VolumeState::Available,
        ..gp3_vol(i128::MAX)
    };
    let c = classify_test(CheckId::UnmountedProvisionedCapacity, &unmounted);
    assert_eq!(
        c,
        Disposition::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    );
}

// ---- protection blocks cleanup guidance ----

#[test]
fn protection_blocks_cleanup_guidance_on_priced_items() {
    let base = io2_vol(100, Some(6000), Some(1000));
    for protection in [ProtectionState::Protected, ProtectionState::Retained] {
        let vol = VolumeEvidence { protection, ..base };
        assert_eq!(
            classify_test(CheckId::UnderusedIo2Iops, &vol),
            Disposition::Finding {
                removable_quantity: 4750,
                monthly_savings: 4750,
                guidance: Guidance::BlockedBy(protection),
            }
        );
    }
    assert_eq!(
        classify_test(CheckId::UnderusedIo2Iops, &base),
        Disposition::Finding {
            removable_quantity: 4750,
            monthly_savings: 4750,
            guidance: Guidance::Available,
        }
    );
}

#[test]
fn unmounted_protected_volume_is_priced_but_guidance_blocked() {
    let vol = VolumeEvidence {
        protection: ProtectionState::Retained,
        ..gp3_vol(100)
    };
    assert_eq!(
        classify_test(CheckId::UnmountedProvisionedCapacity, &vol),
        Disposition::Finding {
            removable_quantity: 100,
            monthly_savings: 800,
            guidance: Guidance::BlockedBy(ProtectionState::Retained),
        }
    );
}

// ---- item surface: one item per subject and ID ----

#[test]
fn duplicate_available_gp3_evidence_is_rejected_by_the_batch_evaluator()
-> Result<(), Box<dyn Error>> {
    let first = gp3_vol(100);
    let conflicting = VolumeEvidence {
        provisioned_gib: Some(200),
        ..first
    };
    let region = Region::parse("us-east-1")?;
    let items = evaluate_webs04(
        &[scoped_input(first)?, scoped_input(conflicting)?],
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    assert_eq!(items.len(), 1);
    assert_eq!(items[0].volume_id, first.volume_id);
    assert_eq!(items[0].check, CheckId::UnmountedProvisionedCapacity);
    assert_eq!(
        items[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)
    );
    Ok(())
}

#[test]
fn duplicate_conflicting_evidence_never_keeps_first_savings() -> Result<(), Box<dyn Error>> {
    let first = io2_vol(100, Some(6000), Some(1000));
    let conflicting = VolumeEvidence {
        provisioned_iops: Some(7500),
        observed_iops_p95: Some(obs(6000)),
        ..first
    };
    let region = Region::parse("us-east-1")?;
    let items = evaluate_webs04(
        &[scoped_input(first)?, scoped_input(conflicting)?],
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    assert_eq!(items.len(), 1);
    assert_eq!(
        items[0].disposition,
        Disposition::NotAssessed(NotAssessedReason::ConflictingObservations)
    );
    Ok(())
}

#[test]
fn duplicate_evidence_yields_one_item_per_subject_and_id() -> Result<(), Box<dyn Error>> {
    let vol = io2_vol(100, Some(6000), Some(1000));
    let region = Region::parse("us-east-1")?;
    let items = evaluate_webs04(
        &[scoped_input(vol)?, scoped_input(vol)?],
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    let count = items
        .iter()
        .filter(|f| f.volume_id == vol.volume_id && f.check == CheckId::UnderusedIo2Iops)
        .count();
    assert_eq!(count, 1);
    assert_eq!(items.len(), 1);
    Ok(())
}

#[test]
fn each_check_is_independent_and_single() -> Result<(), Box<dyn Error>> {
    // An in-use io2 volume prices under the IOPS ID only; an available gp3
    // volume prices under the unmounted ID only.
    let io2 = io2_vol(100, Some(6000), Some(1000));
    let gp3 = gp3_vol(100);
    let region = Region::parse("us-east-1")?;
    let items = evaluate_webs04(
        &[scoped_input(io2)?, scoped_input(gp3)?],
        &indexed_ebs_prices(region.clone())?,
        pricing_context(&region)?,
    );
    let mut priced = Vec::new();
    for f in &items {
        if let Disposition::Finding {
            monthly_savings, ..
        } = f.disposition
        {
            priced.push((f.check, monthly_savings));
        }
    }
    assert_eq!(items.len(), 2);
    assert_eq!(
        priced,
        vec![
            (CheckId::UnderusedIo2Iops, 4750),
            (CheckId::UnmountedProvisionedCapacity, 800),
        ]
    );
    Ok(())
}

#[test]
fn check_id_strings_are_stable() {
    assert_eq!(
        CheckId::UnderusedIo2Iops.as_str(),
        "webs04.underused_io2_iops"
    );
    assert_eq!(
        CheckId::UnmountedProvisionedCapacity.as_str(),
        "webs04.unmounted_provisioned_capacity"
    );
}

#[test]
fn policy_table_has_one_row_per_stable_id() {
    assert_eq!(CHECK_TABLE.len(), 2);
    assert_eq!(
        spec_for(CheckId::UnderusedIo2Iops).id,
        CheckId::UnderusedIo2Iops
    );
    assert_eq!(
        spec_for(CheckId::UnmountedProvisionedCapacity).id,
        CheckId::UnmountedProvisionedCapacity
    );
    assert_eq!(
        IO2_IOPS_SPEC.remediation,
        Remediation::ReduceProvisionedIops
    );
    assert_eq!(
        UNMOUNTED_CAPACITY_SPEC.remediation,
        Remediation::DeleteVolume
    );
}
