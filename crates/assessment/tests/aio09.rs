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

use inventory_assessment::ops::calendar::{CalendarDate, parse_date};
use inventory_assessment::ops::eks_exposure::{EksExposure, EksExposureUnknownReason};
use inventory_assessment::ops::eks_extended_cost::{
    BillingPeriod, CostConclusion, CostInputError, CoverageProvenance, EksClusterIdentity,
    EksExtendedSupportCostInput, ExtendedCostEvidence, assess_eks_extended_support_cost,
    estimate_eks_extended_cost,
};
use inventory_assessment::ops::eks_lifecycle::{EksCalendarRow, EksMilestone, parse_eks_milestone};
use inventory_assessment::prices::p01::{Currency, Money, PriceDate};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::rate::RateQuery;
use inventory_core::inventory::{
    AccountId, EpochMillis, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey,
    ScopeOutcome, ServiceId,
};
use inventory_fleet_core::Partition;
use sha2::{Digest, Sha256};
use std::error::Error;

struct PublishedOfferSource {
    url: &'static str,
    publication: &'static str,
    version: &'static str,
    whole_payload_sha256: &'static str,
}

const PUBLISHED_SOURCE: PublishedOfferSource = PublishedOfferSource {
    url: "https://pricing.us-east-1.amazonaws.com/offers/v1.0/aws/AmazonEKS/20261215231041/us-east-1/index.json",
    publication: "2026-12-15T23:10:41Z",
    version: "20261215231041",
    whole_payload_sha256: "3a0518ba6c0b8fb97896997fbab7dce69a75832398b81fd2644aab71ff1b8c63",
};
const OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"M7977BSVFGDUJZ67":{"sku":"M7977BSVFGDUJZ67","productFamily":"Compute","attributes":{"servicecode":"AmazonEKS","location":"US East (N. Virginia)","locationType":"AWS Region","usagetype":"USE1-AmazonEKS-Hours:extendedSupport","operation":"ExtendedSupport","regionCode":"us-east-1","servicename":"Amazon Elastic Container Service for Kubernetes","tiertype":"HAExtended"}}},"terms":{"OnDemand":{"M7977BSVFGDUJZ67":{"M7977BSVFGDUJZ67.JRTCKXETXF":{"offerTermCode":"JRTCKXETXF","sku":"M7977BSVFGDUJZ67","effectiveDate":"2026-12-01T00:00:00Z","priceDimensions":{"M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7":{"rateCode":"M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7","description":"Amazon EKS extended support usage in US East (N. Virginia)","beginRange":"0","endRange":"Inf","unit":"hours","pricePerUnit":{"USD":"0.5000000000"},"appliesTo":[]}} ,"termAttributes":{}}}}}}"#;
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
const RATE_EFFECTIVE_START: &str = "2026-12-01T00:00:00Z";
const RATE_CODE: &str = "M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7";
const RATE_SKU: &str = "M7977BSVFGDUJZ67";

fn calendar_date(value: &str) -> Result<CalendarDate, Box<dyn Error>> {
    Ok(parse_date(value)?)
}

fn epoch(value: &str) -> Result<EpochMillis, Box<dyn Error>> {
    let timestamp = calendar_date(value)?
        .midnight()
        .assume_utc()
        .unix_timestamp_nanos()
        / 1_000_000;
    Ok(EpochMillis::new(i64::try_from(timestamp)?)?)
}

fn region() -> Result<Region, Box<dyn Error>> {
    Ok(Region::parse("us-east-1")?)
}

fn make_synthetic_cluster(region: Region, id: &str) -> Result<EksClusterIdentity, Box<dyn Error>> {
    let key = ResourceKey {
        account: AccountId::parse("123456789012")?,
        region,
        kind: Kind::parse("AWS::EKS::Cluster")?,
        id: ResourceId::parse(id)?,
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

fn price_index(region: Region) -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(Partition::Aws, region, OFFER)?)
}

fn make_synthetic_milestones(
    standard_end: &str,
    extended_end: Option<&str>,
) -> Result<Vec<EksMilestone>, Box<dyn Error>> {
    Ok(vec![parse_eks_milestone(&EksCalendarRow {
        version: "1.99",
        standard_support_end: standard_end,
        extended_support_end: extended_end,
    })?])
}

fn complete_coverage<'a>(
    scope: &'a ScopeKey,
    cluster: &EksClusterIdentity,
) -> CoverageProvenance<'a> {
    CoverageProvenance::new(
        scope,
        cluster,
        ScopeOutcome::Complete,
        b"eks:DescribeCluster lifecycle source",
    )
}

fn assess_via_ops_boundary<'a>(
    index: &PriceIndex,
    cluster: &'a EksClusterIdentity,
    region: &'a Region,
    start: EpochMillis,
    end: EpochMillis,
    milestones: &'a [EksMilestone],
    coverage: CoverageProvenance<'a>,
    rate_at: PriceInstant,
) -> Result<
    inventory_assessment::ops::eks_extended_cost::EksExtendedSupportAssessment<'a>,
    Box<dyn Error>,
> {
    if !milestones
        .iter()
        .any(|item| item.version() == cluster.version())
    {
        return Err("cluster version not present in supplied lifecycle evidence".into());
    }
    let rate_query = RateQuery {
        region,
        sku: RATE_SKU,
        dimensions: DIMENSIONS,
        term_type: "OnDemand",
        dimension_code: RATE_CODE,
        currency: Currency::USD,
        at: rate_at,
        tier: 0,
    };
    Ok(assess_eks_extended_support_cost(
        index,
        EksExtendedSupportCostInput {
            cluster,
            release_date: Some(calendar_date("2025-01-23")?),
            milestones,
            assessment_date: calendar_date("2026-12-16")?,
            period: BillingPeriod::new(start, end)?,
            coverage,
            rate_query,
        },
    )?)
}

fn evidence<'a>(
    region: &'a Region,
    scope: &'a ScopeKey,
    cluster: &'a EksClusterIdentity,
    period_start: EpochMillis,
    period_end: EpochMillis,
    exposure: EksExposure,
    rate_at: PriceInstant,
) -> Result<ExtendedCostEvidence<'a>, Box<dyn Error>> {
    Ok(ExtendedCostEvidence {
        region,
        cluster,
        exposure,
        period: BillingPeriod::new(period_start, period_end)?,
        coverage: CoverageProvenance::new(
            scope,
            cluster,
            ScopeOutcome::Complete,
            b"eks:DescribeCluster lifecycle source",
        ),
        rate_query: RateQuery {
            region,
            sku: RATE_SKU,
            dimensions: DIMENSIONS,
            term_type: "OnDemand",
            dimension_code: RATE_CODE,
            currency: Currency::USD,
            at: rate_at,
            tier: 0,
        },
    })
}

fn exposure(standard_end: &str, extended_end: &str) -> Result<EksExposure, Box<dyn Error>> {
    Ok(EksExposure::ExtendedSupport {
        standard_support_end: calendar_date(standard_end)?,
        extended_support_end: calendar_date(extended_end)?,
    })
}

#[test]
fn estimates_exact_extended_support_overlap_from_the_regional_local_rate()
-> Result<(), Box<dyn Error>> {
    let region = region()?;
    let cluster = make_synthetic_cluster(region.clone(), "cluster-a")?;
    let scope = make_scope(&cluster)?;
    let index = price_index(region.clone())?;
    let milestones = make_synthetic_milestones("2026-12-14", Some("2027-06-14"))?;
    let report = assess_via_ops_boundary(
        &index,
        &cluster,
        &region,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        &milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-16")?,
    )?;
    let result = &report.cost;
    assert!(report.lifecycle.is_some());
    assert_eq!(index.publication_timestamp(), PUBLISHED_SOURCE.publication);
    let projected_offer_digest: [u8; 32] = Sha256::digest(OFFER).into();
    assert_eq!(index.source_sha256(), &projected_offer_digest);
    assert!(PUBLISHED_SOURCE.url.ends_with("/index.json"));
    assert_eq!(PUBLISHED_SOURCE.version, "20261215231041");
    assert!(PUBLISHED_SOURCE.url.contains(PUBLISHED_SOURCE.version));
    assert_eq!(RATE_SKU, "M7977BSVFGDUJZ67");
    assert_eq!(RATE_CODE, "M7977BSVFGDUJZ67.JRTCKXETXF.6YS6EN2CT7");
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
    assert_eq!(result.coverage_provenance().scope(), &scope);
    assert_eq!(
        result.coverage_provenance().cluster_hash(),
        cluster.key_hash()
    );
    assert!(result.rate_source_digest().is_some());
    let rate = result
        .rate_provenance()
        .ok_or("resolved rate provenance was absent")?;
    assert_eq!(rate.region(), &region);
    assert_eq!(rate.sku(), RATE_SKU);
    assert_eq!(rate.term_type(), "OnDemand");
    assert_eq!(rate.dimension_code(), RATE_CODE);
    assert_eq!(rate.dimensions(), DIMENSIONS);
    assert_eq!(rate.tier(), 0);
    assert_eq!(rate.currency(), Currency::USD);
    assert_eq!(rate.evaluated_at(), PriceInstant::parse("2026-12-16")?);
    assert_eq!(
        rate.effective_start(),
        PriceInstant::parse(RATE_EFFECTIVE_START)?
    );
    assert_eq!(rate.effective_end(), None);
    assert_eq!(
        rate.source_sha256(),
        index.source_sha256(),
        "PriceIndex SHA covers the embedded subset; published whole-payload SHA label: {}",
        PUBLISHED_SOURCE.whole_payload_sha256
    );
    Ok(())
}

#[test]
fn excludes_the_exclusive_extended_end_and_withholds_unknown_exposure() -> Result<(), Box<dyn Error>>
{
    let region = region()?;
    let cluster = make_synthetic_cluster(region.clone(), "cluster-a")?;
    let scope = make_scope(&cluster)?;
    let index = price_index(region.clone())?;
    let no_overlap = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2027-06-15")?,
        epoch("2027-06-16")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2027-06-15")?,
    )?;
    let no_charge = estimate_eks_extended_cost(&index, no_overlap)?;
    assert_eq!(no_charge.conclusion(), CostConclusion::NoCharge);
    assert_eq!(no_charge.billable_millis(), Some(0));

    let begins_at_period_end = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-14")?,
        epoch("2026-12-15")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-14")?,
    )?;
    let boundary_no_charge = estimate_eks_extended_cost(&index, begins_at_period_end)?;
    assert_eq!(boundary_no_charge.conclusion(), CostConclusion::NoCharge);
    assert_eq!(boundary_no_charge.billable_millis(), Some(0));

    let boundary = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    let boundary_result = estimate_eks_extended_cost(&index, boundary)?;
    assert_eq!(boundary_result.conclusion(), CostConclusion::Estimated);
    assert_eq!(boundary_result.billable_millis(), Some(86_400_000));
    let milestones = make_synthetic_milestones("2026-12-14", Some("2027-06-14"))?;
    let partial_hour_result = assess_via_ops_boundary(
        &index,
        &cluster,
        &region,
        epoch("2026-12-16")?,
        EpochMillis::new(
            epoch("2026-12-16")?
                .value()
                .checked_add(1_800_000)
                .ok_or("timestamp overflow")?,
        )?,
        &milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert_eq!(
        partial_hour_result.cost.conclusion(),
        CostConclusion::Estimated
    );
    assert_eq!(partial_hour_result.cost.billable_millis(), Some(1_800_000));
    assert_eq!(
        partial_hour_result.cost.amount(),
        Some(Money::new(2_500_000_000, Currency::USD))
    );

    let unknown_input = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        EksExposure::Unknown(EksExposureUnknownReason::IncompleteSupportCalendar),
        PriceInstant::parse("2026-12-16")?,
    )?;
    let unknown = estimate_eks_extended_cost(&index, unknown_input)?;
    assert_eq!(unknown.conclusion(), CostConclusion::Unknown);
    assert_eq!(unknown.amount(), None);
    assert_eq!(unknown.billable_millis(), None);

    let mut incomplete_input = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    incomplete_input.coverage =
        CoverageProvenance::new(&scope, &cluster, ScopeOutcome::Partial, b"partial source");
    let incomplete = estimate_eks_extended_cost(&index, incomplete_input)?;
    assert_eq!(incomplete.conclusion(), CostConclusion::Unknown);
    assert_eq!(incomplete.amount(), None);
    assert_eq!(incomplete.coverage(), ScopeOutcome::Partial);
    Ok(())
}

#[test]
fn rejects_cluster_scope_identity_mismatches() -> Result<(), Box<dyn Error>> {
    let region = region()?;
    let cluster = make_synthetic_cluster(region.clone(), "cluster-a")?;
    let index = price_index(region.clone())?;
    let wrong_operation = ScopeKey::new(
        cluster.key().account.clone(),
        region.clone(),
        ServiceId::parse("eks")?,
        OperationId::parse("ListClusters")?,
        Some(cluster.key().clone()),
    )?;
    let wrong_account = ScopeKey::new(
        AccountId::parse("210987654321")?,
        region.clone(),
        ServiceId::parse("eks")?,
        OperationId::parse("DescribeCluster")?,
        None,
    )?;
    let no_parent = ScopeKey::new(
        cluster.key().account.clone(),
        region.clone(),
        ServiceId::parse("eks")?,
        OperationId::parse("DescribeCluster")?,
        None,
    )?;
    for invalid_scope in [&wrong_operation, &wrong_account, &no_parent] {
        let input = evidence(
            &region,
            invalid_scope,
            &cluster,
            epoch("2026-12-15")?,
            epoch("2026-12-16")?,
            exposure("2026-12-14", "2027-06-14")?,
            PriceInstant::parse("2026-12-15")?,
        )?;
        assert!(matches!(
            estimate_eks_extended_cost(&index, input),
            Err(CostInputError::InvalidClusterIdentity)
        ));
    }
    Ok(())
}

#[test]
fn stale_date_and_missing_rate_after_success_are_unknown() -> Result<(), Box<dyn Error>> {
    let region = region()?;
    let cluster = make_synthetic_cluster(region.clone(), "cluster-a")?;
    let scope = make_scope(&cluster)?;
    let index = price_index(region.clone())?;
    let valid_milestones = make_synthetic_milestones("2026-12-14", Some("2027-06-14"))?;
    let valid = assess_via_ops_boundary(
        &index,
        &cluster,
        &region,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        &valid_milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert_eq!(valid.cost.conclusion(), CostConclusion::Estimated);
    assert!(valid.lifecycle.is_some());
    assert_eq!(
        valid.cost.amount(),
        Some(Money::new(120_000_000_000, Currency::USD))
    );

    let stale = estimate_eks_extended_cost(
        &index,
        evidence(
            &region,
            &scope,
            &cluster,
            epoch("2026-12-15")?,
            epoch("2026-12-16")?,
            exposure("2026-12-14", "2027-06-14")?,
            PriceInstant::parse("2026-12-16")?,
        )?,
    )?;
    assert_eq!(stale.conclusion(), CostConclusion::Unknown);
    assert_eq!(stale.amount(), None);

    let mut foreign_currency_input = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    foreign_currency_input.rate_query.currency = Currency::EUR;
    let foreign_currency = estimate_eks_extended_cost(&index, foreign_currency_input)?;
    assert_eq!(foreign_currency.conclusion(), CostConclusion::Unknown);
    assert_eq!(foreign_currency.amount(), None);

    let missing_index = ingest_offer_file(
        Partition::Aws,
        region.clone(),
        br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"UNRELATED":{"sku":"UNRELATED","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"UNRELATED":{"UNRELATED.hourly":{"sku":"UNRELATED","offerTermCode":"hourly","effectiveDate":"2026-12-01T00:00:00Z","termAttributes":{},"priceDimensions":{"UNRELATED.hourly.amount":{"rateCode":"UNRELATED.hourly.amount","description":"unrelated rate","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"4.00"}}}}}}}}"#,
    )?;
    let missing_rate = assess_via_ops_boundary(
        &missing_index,
        &cluster,
        &region,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        &valid_milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert_eq!(missing_rate.cost.conclusion(), CostConclusion::Unknown);
    let lifecycle = missing_rate
        .lifecycle
        .as_ref()
        .ok_or("lifecycle result was absent")?;
    assert!(matches!(
        lifecycle.exposure,
        EksExposure::ExtendedSupport { .. }
    ));
    assert_eq!(
        lifecycle.dates.standard_support_end,
        Some(calendar_date("2026-12-14")?)
    );
    assert_eq!(
        lifecycle.dates.extended_support_end,
        Some(calendar_date("2027-06-14")?)
    );
    assert_eq!(missing_rate.cost.amount(), None);
    assert_eq!(missing_rate.cost.billable_millis(), None);
    assert_eq!(missing_rate.cost.coverage_provenance().scope(), &scope);
    assert_eq!(
        missing_rate.cost.coverage_provenance().cluster_hash(),
        cluster.key_hash()
    );

    let incomplete_milestones = make_synthetic_milestones("2026-12-15", None)?;
    let support_unknown = assess_via_ops_boundary(
        &index,
        &cluster,
        &region,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        &incomplete_milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert_eq!(support_unknown.cost.conclusion(), CostConclusion::Unknown);
    assert_eq!(support_unknown.cost.amount(), None);
    assert_eq!(support_unknown.cost.billable_millis(), None);
    let next_lifecycle = support_unknown
        .lifecycle
        .ok_or("lifecycle result was absent")?;
    assert!(matches!(
        next_lifecycle.exposure,
        EksExposure::Unknown(EksExposureUnknownReason::IncompleteSupportCalendar)
    ));
    assert_eq!(next_lifecycle.dates.extended_support_end, None);

    let recovered = assess_via_ops_boundary(
        &index,
        &cluster,
        &region,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        &valid_milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert_eq!(recovered.cost.conclusion(), CostConclusion::Estimated);
    assert!(recovered.lifecycle.is_some());
    assert_eq!(
        recovered.cost.amount(),
        Some(Money::new(120_000_000_000, Currency::USD))
    );
    Ok(())
}

#[test]
fn mismatched_region_and_support_dates_withhold_cost() -> Result<(), Box<dyn Error>> {
    let region = region()?;
    let cluster = make_synthetic_cluster(region.clone(), "cluster-a")?;
    let scope = make_scope(&cluster)?;
    let index = price_index(region.clone())?;
    let valid_milestones = make_synthetic_milestones("2026-12-14", Some("2027-06-14"))?;
    let valid = assess_via_ops_boundary(
        &index,
        &cluster,
        &region,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        &valid_milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert_eq!(valid.cost.conclusion(), CostConclusion::Estimated);
    assert_eq!(
        valid.cost.amount(),
        Some(Money::new(120_000_000_000, Currency::USD))
    );

    let unusable_price_file = ingest_offer_file(
        Partition::Aws, region.clone(), br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"UNRELATED":{"sku":"UNRELATED","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"UNRELATED":{"UNRELATED.hourly":{"sku":"UNRELATED","offerTermCode":"hourly","effectiveDate":"2026-12-01T00:00:00Z","termAttributes":{},"priceDimensions":{"UNRELATED.hourly.amount":{"rateCode":"UNRELATED.hourly.amount","description":"unrelated rate","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"4.00"}}}}}}}}"#,
    )?;
    let unavailable = assess_via_ops_boundary(
        &unusable_price_file,
        &cluster,
        &region,
        epoch("2026-12-15")?,
        epoch("2026-12-16")?,
        &valid_milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-15")?,
    )?;
    let lifecycle = unavailable
        .lifecycle
        .as_ref()
        .ok_or("lifecycle result was absent")?;
    assert!(matches!(
        lifecycle.exposure,
        EksExposure::ExtendedSupport { .. }
    ));
    assert_eq!(
        lifecycle.dates.standard_support_end,
        Some(calendar_date("2026-12-14")?)
    );
    assert_eq!(
        lifecycle.dates.extended_support_end,
        Some(calendar_date("2027-06-14")?)
    );
    assert_eq!(unavailable.cost.conclusion(), CostConclusion::Unknown);
    assert_eq!(unavailable.cost.amount(), None);

    let recovered = assess_via_ops_boundary(
        &index,
        &cluster,
        &region,
        epoch("2026-12-15")?,
        epoch("2026-12-16")?,
        &valid_milestones,
        complete_coverage(&scope, &cluster),
        PriceInstant::parse("2026-12-15")?,
    )?;
    assert_eq!(recovered.cost.conclusion(), CostConclusion::Estimated);
    assert_eq!(
        recovered.cost.amount(),
        Some(Money::new(120_000_000_000, Currency::USD))
    );
    assert_eq!(valid.cost.conclusion(), CostConclusion::Estimated);

    let other_region = Region::parse("us-west-2")?;
    let other_cluster = make_synthetic_cluster(other_region.clone(), "cluster-other-region")?;
    let other_scope = make_scope(&other_cluster)?;
    let wrong_region = evidence(
        &other_region,
        &other_scope,
        &other_cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    let unknown_region = estimate_eks_extended_cost(&index, wrong_region)?;

    let other_same_region_cluster = make_synthetic_cluster(region.clone(), "cluster-b")?;
    let unrelated_scope = make_scope(&other_same_region_cluster)?;
    let crossed = evidence(
        &region,
        &unrelated_scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    assert!(matches!(
        estimate_eks_extended_cost(&index, crossed),
        Err(CostInputError::InvalidClusterIdentity)
    ));
    assert_eq!(unknown_region.conclusion(), CostConclusion::Unknown);
    assert_eq!(unknown_region.amount(), None);
    let invalid_support_window = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-15")?,
        epoch("2026-12-17")?,
        exposure("2026-12-16", "2026-12-15")?,
        PriceInstant::parse("2026-12-15")?,
    )?;
    assert!(matches!(
        estimate_eks_extended_cost(&index, invalid_support_window),
        Err(CostInputError::InvalidSupportPeriod)
    ));

    let partial = CoverageProvenance::new(
        &scope,
        &cluster,
        ScopeOutcome::Partial,
        b"partial lifecycle source",
    );
    let mut incomplete_input = evidence(
        &region,
        &scope,
        &cluster,
        epoch("2026-12-16")?,
        epoch("2026-12-17")?,
        exposure("2026-12-14", "2027-06-14")?,
        PriceInstant::parse("2026-12-16")?,
    )?;
    incomplete_input.coverage = partial;
    let incomplete = estimate_eks_extended_cost(&index, incomplete_input)?;
    assert_eq!(incomplete.conclusion(), CostConclusion::Unknown);
    assert_eq!(incomplete.amount(), None);
    assert_eq!(incomplete.coverage(), ScopeOutcome::Partial);
    Ok(())
}
