use super::{
    BillingPeriod, CostConclusion, CoverageProvenance, EksClusterIdentity, ExtendedCostEvidence,
    estimate_eks_extended_cost,
};
use crate::ops::calendar::{CalendarDate, parse_date};
use crate::ops::eks_exposure::EksExposure;
use crate::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
use crate::prices::p01::{Currency, Money, PriceDate};
use crate::prices::p02::PriceInstant;
use crate::prices::p02::{PriceIndex, ingest_offer_file};
use crate::prices::rate::RateQuery;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use std::error::Error;

const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"M7977BSVFGDUJZ67":{"sku":"M7977BSVFGDUJZ67","productFamily":"Compute","attributes":{"servicecode":"AmazonEKS","location":"US East (N. Virginia)","locationType":"AWS Region","usagetype":"USE1-AmazonEKS-Hours:extendedSupport","operation":"ExtendedSupport","regionCode":"us-east-1","servicename":"Amazon Elastic Container Service for Kubernetes","tiertype":"HAExtended"}}},"terms":{"OnDemand":{"M7977BSVFGDUJZ67":{"M7977BSVFGDUJZ67.JRTCKXETXF":{"offerTermCode":"JRTCKXETXF","sku":"M7977BSVFGDUJZ67","effectiveDate":"2026-12-01T00:00:00Z","priceDimensions":{"M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7":{"rateCode":"M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7","description":"Amazon EKS extended support usage in US East (N. Virginia)","beginRange":"0","endRange":"Inf","unit":"hours","pricePerUnit":{"USD":"0.5000000000"},"appliesTo":[]}},"termAttributes":{}}}}}}"#;
const DIMENSIONS: &[(&str, &str)] = &[
    ("location", "US East (N. Virginia)"),
    ("locationType", "AWS Region"),
    ("operation", "ExtendedSupport"),
    ("regionCode", "us-east-1"),
    ("servicecode", "AmazonEKS"),
    (
        "servicename",
        "Amazon Elastic Container Service for Kubernetes",
    ),
    ("tiertype", "HAExtended"),
    ("usagetype", "USE1-AmazonEKS-Hours:extendedSupport"),
];
const SYNTHETIC_OVERFLOW_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"M7977BSVFGDUJZ67":{"sku":"M7977BSVFGDUJZ67","productFamily":"Compute","attributes":{"servicecode":"AmazonEKS","location":"US East (N. Virginia)","locationType":"AWS Region","usagetype":"USE1-AmazonEKS-Hours:extendedSupport","operation":"ExtendedSupport","regionCode":"us-east-1","servicename":"Amazon Elastic Container Service for Kubernetes","tiertype":"HAExtended"}}},"terms":{"OnDemand":{"M7977BSVFGDUJZ67":{"M7977BSVFGDUJZ67.JRTCKXETXF":{"offerTermCode":"JRTCKXETXF","sku":"M7977BSVFGDUJZ67","effectiveDate":"2026-12-01T00:00:00Z","priceDimensions":{"M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7":{"rateCode":"M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7","description":"Amazon EKS extended support usage in US East (N. Virginia)","beginRange":"0","endRange":"Inf","unit":"hours","pricePerUnit":{"USD":"17014118346046923173168730371.5884105727"},"appliesTo":[]}},"termAttributes":{}}}}}}"#;

fn date(value: &str) -> Result<CalendarDate, Box<dyn Error>> {
    Ok(parse_date(value)?)
}
fn epoch(value: &str) -> Result<EpochMillis, Box<dyn Error>> {
    let nanos = date(value)?.midnight().assume_utc().unix_timestamp_nanos();
    Ok(EpochMillis::new(i64::try_from(nanos / 1_000_000)?)?)
}
fn region() -> Result<Region, Box<dyn Error>> {
    Ok(Region::parse("us-east-1")?)
}
fn identity(region: Region) -> Result<EksClusterIdentity, Box<dyn Error>> {
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region,
        kind: Kind::parse("AWS::EKS::Cluster")?,
        id: ResourceId::parse("cluster-a")?,
    };
    let version = parse_eks_milestone(&EksCalendarRow {
        version: "1.99",
        standard_support_end: "2026-12-14",
        extended_support_end: Some("2027-06-14"),
    })?
    .version();
    Ok(EksClusterIdentity::new(key, version)?)
}
fn make_scope(cluster: &EksClusterIdentity) -> Result<ScopeKey, Box<dyn Error>> {
    Ok(ScopeKey::new(
        cluster.key().account.clone(),
        cluster.key().region.clone(),
        ServiceId::parse("eks")?,
        OperationId::parse("DescribeCluster")?,
        Some(cluster.key().clone()),
    )?)
}
fn index() -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(Partition::Aws, region()?, OFFER)?)
}
fn evidence<'a>(
    region: &'a Region,
    scope: &'a ScopeKey,
    cluster: &'a EksClusterIdentity,
    start: EpochMillis,
    end: EpochMillis,
    exposure: EksExposure,
    at: PriceInstant,
) -> Result<ExtendedCostEvidence<'a>, Box<dyn Error>> {
    Ok(ExtendedCostEvidence {
        region,
        cluster,
        exposure,
        period: BillingPeriod::new(start, end)?,
        coverage: CoverageProvenance::new(
            scope,
            cluster,
            ScopeOutcome::Complete,
            b"eks:DescribeCluster lifecycle source",
        ),
        rate_query: RateQuery {
            region,
            sku: "M7977BSVFGDUJZ67",
            dimensions: DIMENSIONS,
            term_type: "OnDemand",
            dimension_code: "M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7",
            currency: Currency::USD,
            at,
            tier: 0,
        },
    })
}
fn exposure(standard_end: &str, extended_end: &str) -> Result<EksExposure, Box<dyn Error>> {
    Ok(EksExposure::ExtendedSupport {
        standard_support_end: date(standard_end)?,
        extended_support_end: date(extended_end)?,
    })
}

#[test]
fn exact_overlap_uses_the_local_extended_support_rate_and_keeps_coverage_provenance()
-> Result<(), Box<dyn Error>> {
    let index = index()?;
    let region = region()?;
    let cluster = identity(region.clone())?;
    let scope = make_scope(&cluster)?;
    let input = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    let result = estimate_eks_extended_cost(&index, input)?;
    assert_eq!(result.conclusion(), CostConclusion::Estimated);
    assert_eq!(result.billable_millis(), Some(86_400_000));
    assert_eq!(
        result.amount(),
        Some(Money::new(120_000_000_000, Currency::USD))
    );
    assert_eq!(result.rate_date(), Some(PriceDate::parse("2026-12-01")?));
    assert_eq!(result.coverage(), ScopeOutcome::Complete);
    assert_eq!(
        result.coverage_provenance().source(),
        b"eks:DescribeCluster lifecycle source"
    );
    assert!(result.rate_source_digest().is_some());
    let rate = result.rate_provenance().ok_or("missing rate provenance")?;
    assert_eq!(rate.region(), &region);
    assert_eq!(rate.sku(), "M7977BSVFGDUJZ67");
    assert_eq!(rate.term_type(), "OnDemand");
    assert_eq!(
        rate.dimension_code(),
        "M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7"
    );
    assert_eq!(rate.dimensions(), DIMENSIONS);
    assert_eq!(rate.tier(), 0);
    assert_eq!(rate.currency(), Currency::USD);
    assert_eq!(rate.evaluated_at(), PriceInstant::parse("2026-12-16")?);
    assert_eq!(rate.effective_start(), PriceInstant::parse("2026-12-01")?);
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
    let no_charge = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2027-06-16")?,
            epoch("2027-06-17")?,
            exposure("2026-12-15", "2027-06-15")?,
            PriceInstant::parse("2027-06-16")?,
        )?,
    )?;
    assert_eq!(no_charge.conclusion(), CostConclusion::NoCharge);
    assert_eq!(no_charge.billable_millis(), Some(0));
    let begins_at_period_end = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2026-12-14")?,
            epoch("2026-12-15")?,
            exposure("2026-12-14", "2027-06-14")?,
            PriceInstant::parse("2026-12-14")?,
        )?,
    )?;
    assert_eq!(begins_at_period_end.conclusion(), CostConclusion::NoCharge);
    assert_eq!(begins_at_period_end.billable_millis(), Some(0));
    let boundary = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2026-12-16")?,
            epoch("2026-12-17")?,
            exposure("2026-12-14", "2027-06-14")?,
            PriceInstant::parse("2026-12-16")?,
        )?,
    )?;
    assert_eq!(boundary.conclusion(), CostConclusion::Estimated);
    assert_eq!(boundary.billable_millis(), Some(86_400_000));
    assert_eq!(
        boundary.amount(),
        Some(Money::new(120_000_000_000, Currency::USD))
    );
    let half_hour = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2026-12-16")?,
            EpochMillis::new(
                epoch("2026-12-16")?
                    .value()
                    .checked_add(1_800_000)
                    .ok_or("timestamp overflow")?,
            )?,
            exposure("2026-12-14", "2027-06-14")?,
            PriceInstant::parse("2026-12-16")?,
        )?,
    )?;
    assert_eq!(half_hour.conclusion(), CostConclusion::Estimated);
    assert_eq!(half_hour.billable_millis(), Some(1_800_000));
    assert_eq!(
        half_hour.amount(),
        Some(Money::new(2_500_000_000, Currency::USD))
    );
    let unknown = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2026-12-15")?,
            epoch("2026-12-17")?,
            EksExposure::Unknown(
                crate::ops::eks_exposure::EksExposureUnknownReason::IncompleteSupportCalendar,
            ),
            PriceInstant::parse("2026-12-15")?,
        )?,
    )?;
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
    let one_millisecond = epoch("2026-12-15")?
        .value()
        .checked_add(1)
        .ok_or("timestamp overflow")?;
    let resolved_one_millisecond = EpochMillis::new(one_millisecond)?;
    let inexact = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-15")?,
        resolved_one_millisecond,
        exposure("2026-12-14", "2026-12-17")?,
        PriceInstant::parse("2026-12-15")?,
    )?;
    assert!(matches!(
        estimate_eks_extended_cost(&index, inexact),
        Err(super::CostInputError::InexactHours)
    ));

    let maximum_rate = ingest_offer_file(Partition::Aws, region.clone(), SYNTHETIC_OVERFLOW_OFFER)?;
    let full_day = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert!(matches!(
        estimate_eks_extended_cost(&maximum_rate, full_day),
        Err(super::CostInputError::Arithmetic(
            crate::prices::p01::PriceError::Overflow
        ))
    ));
    Ok(())
}

#[test]
fn wrong_region_rate_and_incomplete_coverage_are_unknown_after_success()
-> Result<(), Box<dyn Error>> {
    let index = index()?;
    let region = region()?;
    let cluster = identity(region.clone())?;
    let scope = make_scope(&cluster)?;
    let valid = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2026-12-16")?,
            epoch("2026-12-17")?,
            exposure("2026-12-14", "2026-12-17")?,
            PriceInstant::parse("2026-12-15")?,
        )?,
    )?;
    assert_eq!(valid.conclusion(), CostConclusion::Estimated);

    let wrong_date = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2026-12-15")?,
            epoch("2026-12-17")?,
            exposure("2026-12-15", "2027-06-30")?,
            PriceInstant::parse("2026-12-17")?,
        )?,
    )?;
    assert_eq!(wrong_date.conclusion(), CostConclusion::Unknown);
    assert_eq!(wrong_date.amount(), None);
    let other = Region::parse("us-west-2")?;
    let other_cluster = identity(other.clone())?;
    let other_scope = make_scope(&other_cluster)?;
    let wrong_region = estimate_eks_extended_cost(
        &index,
        evidence(
            &other,
            &other_scope,
            &other_cluster,
            epoch("2026-12-15")?,
            epoch("2026-12-17")?,
            exposure("2026-12-15", "2027-06-30")?,
            PriceInstant::parse("2026-12-15")?,
        )?,
    )?;
    assert_eq!(wrong_region.conclusion(), CostConclusion::Unknown);
    assert_eq!(wrong_region.amount(), None);
    let mut incomplete_input = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-15")?,
        epoch("2026-12-17")?,
        exposure("2026-12-15", "2027-06-30")?,
        PriceInstant::parse("2026-12-15")?,
    )?;
    incomplete_input.coverage =
        CoverageProvenance::new(&scope, &cluster, ScopeOutcome::Partial, b"partial source");
    let incomplete = estimate_eks_extended_cost(&index, incomplete_input)?;
    assert_eq!(incomplete.conclusion(), CostConclusion::Unknown);
    assert_eq!(incomplete.amount(), None);
    assert_eq!(incomplete.coverage(), ScopeOutcome::Partial);
    Ok(())
}
