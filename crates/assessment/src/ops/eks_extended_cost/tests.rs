use super::{
    BillingPeriod, CostConclusion, CoverageProvenance, EksClusterIdentity,
    ExtendedCostEvidence, estimate_eks_extended_cost,
};
use crate::ops::calendar::{CalendarDate, parse_date};
use crate::ops::eks_exposure::EksExposure;
use crate::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use crate::prices::p01::{Currency, Money, PriceDate};
use crate::prices::p02::{PriceIndex, ingest_offer_file};
use crate::prices::p02::PriceInstant;
use crate::prices::rate::RateQuery;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use std::error::Error;

const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2031-04-01T00:00:00Z","products":{"EKS-HOURLY":{"sku":"EKS-HOURLY","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"EKS-HOURLY":{"EKS-HOURLY.hourly":{"sku":"EKS-HOURLY","offerTermCode":"hourly","effectiveDate":"2031-04-05","termAttributes":{},"priceDimensions":{"EKS-HOURLY.hourly.amount":{"rateCode":"EKS-HOURLY.hourly.amount","description":"EKS extended support per hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1.25"}}}}}}}}"#;
const DIMENSIONS: &[(&str, &str)] = &[("regionCode", "us-east-1")];
const OVERFLOW_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2031-04-01T00:00:00Z","products":{"EKS-HOURLY":{"sku":"EKS-HOURLY","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"EKS-HOURLY":{"EKS-HOURLY.hourly":{"sku":"EKS-HOURLY","offerTermCode":"hourly","effectiveDate":"2031-04-05","termAttributes":{},"priceDimensions":{"EKS-HOURLY.hourly.amount":{"rateCode":"EKS-HOURLY.hourly.amount","description":"EKS extended support per hour","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"17014118346046923173168730371.5884105727"}}}}}}}}"#;

fn date(value: &str) -> Result<CalendarDate, Box<dyn Error>> { Ok(parse_date(value)?) }
fn epoch(value: &str) -> Result<EpochMillis, Box<dyn Error>> {
    let nanos = date(value)?.midnight().assume_utc().unix_timestamp_nanos();
    Ok(EpochMillis::new(i64::try_from(nanos / 1_000_000)?)?)
}
fn region() -> Result<Region, Box<dyn Error>> { Ok(Region::parse("us-east-1")?) }
fn identity(region: Region) -> Result<EksClusterIdentity, Box<dyn Error>> {
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region,
        kind: Kind::parse("AWS::EKS::Cluster")?,
        id: ResourceId::parse("cluster-a")?,
    };
    let version = parse_eks_milestone(&EksCalendarRow {
        version: "1.99",
        standard_support_end: "2031-04-04",
        extended_support_end: Some("2031-04-06"),
    })?.version();
    Ok(EksClusterIdentity::new(key, version)?)
}
fn make_scope(cluster: &EksClusterIdentity) -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(cluster.key().account.clone(), cluster.key().region.clone(),
        ServiceId::parse("eks")?, OperationId::parse("DescribeCluster")?,
        Some(cluster.key().clone()))?)
}
fn index() -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(Partition::Aws, region()?, OFFER)?)
}
fn evidence<'a>(region: &'a Region, scope: &'a ScopeKey, cluster: &'a EksClusterIdentity,
    start: EpochMillis, end: EpochMillis, exposure: EksExposure, at: PriceInstant)
    -> Result<ExtendedCostEvidence<'a>, Box<dyn Error>> {
    Ok(ExtendedCostEvidence {
        region,
        cluster,
        exposure,
        period: BillingPeriod::new(start, end)?,
        coverage: CoverageProvenance::new(scope, cluster, ScopeOutcome::Complete, b"eks:DescribeCluster lifecycle source"),
        rate_query: RateQuery { region, sku: "EKS-HOURLY", dimensions: DIMENSIONS,
            term_type: "OnDemand", dimension_code: "EKS-HOURLY.hourly.amount",
            currency: Currency::USD, at, tier: 0 },
    })
}
fn exposure(standard_end: &str, extended_end: &str) -> Result<EksExposure, Box<dyn Error>> {
    Ok(EksExposure::ExtendedSupport { standard_support_end: date(standard_end)?,
        extended_support_end: date(extended_end)? })
}

#[test]
fn exact_overlap_uses_local_hourly_cost_and_keeps_coverage_provenance() -> Result<(), Box<dyn Error>> {
    let index = index()?;
    let region = region()?;
    let cluster = identity(region.clone())?;
    let scope = make_scope(&cluster)?;
    let input = evidence(&region, &scope, &cluster, epoch("2031-04-04")?, epoch("2031-04-06")?,
        exposure("2031-04-04", "2031-04-06")?, PriceInstant::parse("2031-04-05")?)?;
    let result = estimate_eks_extended_cost(&index, input)?;
    assert_eq!(result.conclusion(), CostConclusion::Estimated);
    assert_eq!(result.billable_millis(), Some(86_400_000));
    assert_eq!(result.amount(), Some(Money::new(300_000_000_000, Currency::USD)));
    assert_eq!(result.rate_date(), Some(PriceDate::parse("2031-04-05")?));
    assert_eq!(result.coverage(), ScopeOutcome::Complete);
    assert_eq!(result.coverage_provenance().source(), b"eks:DescribeCluster lifecycle source");
    assert!(result.rate_source_digest().is_some());
    let rate = result.rate_provenance().ok_or("missing rate provenance")?;
    assert_eq!(rate.region(), &region);
    assert_eq!(rate.sku(), "EKS-HOURLY");
    assert_eq!(rate.term_type(), "OnDemand");
    assert_eq!(rate.dimension_code(), "EKS-HOURLY.hourly.amount");
    assert_eq!(rate.dimensions(), DIMENSIONS);
    assert_eq!(rate.tier(), 0);
    assert_eq!(rate.currency(), Currency::USD);
    assert_eq!(rate.evaluated_at(), PriceInstant::parse("2031-04-05")?);
    assert_eq!(rate.effective_start(), PriceInstant::parse("2031-04-05")?);
    assert_eq!(rate.effective_end(), None);
    assert_eq!(rate.source_sha256(), index.source_sha256());
    Ok(())
}

#[test]
fn excludes_end_boundary_and_unknown_exposure_withholds_cost() -> Result<(), Box<dyn Error>> {
    let index = index()?;
    let region = region()?;
    let cluster = identity(region.clone())?;
    let scope = make_scope(&cluster)?;
    let no_charge = estimate_eks_extended_cost(&index, evidence(&region, &scope, &cluster,
        epoch("2031-04-08")?, epoch("2031-04-09")?,
        exposure("2031-04-05", "2031-04-07")?, PriceInstant::parse("2031-04-07")?)?)?;
    assert_eq!(no_charge.conclusion(), CostConclusion::NoCharge);
    assert_eq!(no_charge.billable_millis(), Some(0));
    let begins_at_period_end = estimate_eks_extended_cost(&index, evidence(&region, &scope, &cluster,
        epoch("2031-04-04")?, epoch("2031-04-05")?,
        exposure("2031-04-04", "2031-04-06")?, PriceInstant::parse("2031-04-05")?)?)?;
    assert_eq!(begins_at_period_end.conclusion(), CostConclusion::NoCharge);
    assert_eq!(begins_at_period_end.billable_millis(), Some(0));
    let boundary = estimate_eks_extended_cost(&index, evidence(&region, &scope, &cluster,
        epoch("2031-04-05")?, epoch("2031-04-06")?,
        exposure("2031-04-04", "2031-04-06")?, PriceInstant::parse("2031-04-05")?)?)?;
    assert_eq!(boundary.conclusion(), CostConclusion::Estimated);
    assert_eq!(boundary.billable_millis(), Some(86_400_000));
    assert_eq!(boundary.amount(), Some(Money::new(300_000_000_000, Currency::USD)));
    let half_hour = estimate_eks_extended_cost(&index, evidence(&region, &scope, &cluster,
        epoch("2031-04-05")?, EpochMillis::new(epoch("2031-04-05")?.value() + 1_800_000)?,
        exposure("2031-04-04", "2031-04-06")?, PriceInstant::parse("2031-04-05")?)?)?;
    assert_eq!(half_hour.conclusion(), CostConclusion::Estimated);
    assert_eq!(half_hour.billable_millis(), Some(1_800_000));
    assert_eq!(half_hour.amount(), Some(Money::new(6_250_000_000, Currency::USD)));
    let unknown = estimate_eks_extended_cost(&index, evidence(&region, &scope, &cluster,
        epoch("2031-04-05")?, epoch("2031-04-06")?,
        EksExposure::Unknown(crate::ops::eks_exposure::EksExposureUnknownReason::IncompleteSupportCalendar),
        PriceInstant::parse("2031-04-05")?)?)?;
    assert_eq!(unknown.conclusion(), CostConclusion::Unknown);
    assert_eq!(unknown.amount(), None);
    assert_eq!(unknown.billable_millis(), None);
    Ok(())
}

#[test]
fn rejects_inexact_hours_and_checked_cost_overflow() -> Result<(), Box<dyn Error>> {
    let region = region()?;
    let cluster = identity(region.clone())?;
    let scope = make_scope(&cluster)?;
    let index = index()?;
    let one_millisecond = epoch("2031-04-05")?
        .value()
        .checked_add(1)
        .ok_or("timestamp overflow")?;
    let one_millisecond = EpochMillis::new(one_millisecond)?;
    let inexact = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2031-04-05")?,
        one_millisecond,
        exposure("2031-04-04", "2031-04-06")?,
        PriceInstant::parse("2031-04-05")?,
    )?;
    assert!(matches!(
        estimate_eks_extended_cost(&index, inexact),
        Err(super::CostInputError::InexactHours)
    ));

    let maximum_rate = ingest_offer_file(Partition::Aws, region.clone(), OVERFLOW_OFFER)?;
    let full_day = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2031-04-05")?,
        epoch("2031-04-06")?,
        exposure("2031-04-04", "2031-04-06")?,
        PriceInstant::parse("2031-04-05")?,
    )?;
    assert!(matches!(
        estimate_eks_extended_cost(&maximum_rate, full_day),
        Err(super::CostInputError::Arithmetic(crate::prices::p01::PriceError::Overflow))
    ));
    Ok(())
}

#[test]
fn wrong_region_rate_and_incomplete_coverage_are_unknown_after_success() -> Result<(), Box<dyn Error>> {
    let index = index()?;
    let region = region()?;
    let cluster = identity(region.clone())?;
    let scope = make_scope(&cluster)?;
    let valid = estimate_eks_extended_cost(&index, evidence(&region, &scope, &cluster,
        epoch("2031-04-04")?, epoch("2031-04-06")?,
        exposure("2031-04-04", "2031-04-06")?, PriceInstant::parse("2031-04-05")?)?)?;
    assert_eq!(valid.conclusion(), CostConclusion::Estimated);

    let wrong_date = estimate_eks_extended_cost(&index, evidence(&region, &scope, &cluster,
        epoch("2031-04-05")?, epoch("2031-04-06")?,
        exposure("2031-04-04", "2031-04-07")?, PriceInstant::parse("2031-04-06")?)?)?;
    assert_eq!(wrong_date.conclusion(), CostConclusion::Unknown);
    assert_eq!(wrong_date.amount(), None);
    let other = Region::parse("us-west-2")?;
    let other_cluster = identity(other.clone())?;
    let other_scope = make_scope(&other_cluster)?;
    let wrong_region = estimate_eks_extended_cost(&index, evidence(&other, &other_scope, &other_cluster,
        epoch("2031-04-05")?, epoch("2031-04-06")?,
        exposure("2031-04-04", "2031-04-07")?, PriceInstant::parse("2031-04-05")?)?)?;
    assert_eq!(wrong_region.conclusion(), CostConclusion::Unknown);
    assert_eq!(wrong_region.amount(), None);
    let mut incomplete_input = evidence(&region, &scope, &cluster, epoch("2031-04-05")?, epoch("2031-04-06")?,
        exposure("2031-04-04", "2031-04-07")?, PriceInstant::parse("2031-04-05")?)?;
    incomplete_input.coverage = CoverageProvenance::new(&scope, &cluster, ScopeOutcome::Partial, b"partial source");
    let incomplete = estimate_eks_extended_cost(&index, incomplete_input)?;
    assert_eq!(incomplete.conclusion(), CostConclusion::Unknown);
    assert_eq!(incomplete.amount(), None);
    assert_eq!(incomplete.coverage(), ScopeOutcome::Partial);
    Ok(())
}
