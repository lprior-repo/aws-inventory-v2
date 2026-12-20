// Unit-mapping, unit-mismatch rejection and recovery evidence for the public
// tiered price API. Extracted from aip03.rs so both files stay under the
// 1,000-line policy; no assertions were deleted or weakened. Fallible fixture
// setup and every equality assertion return typed `Result`s; each test
// propagates them with `?`.

use inventory_assessment::prices::p01::{Currency, Unit};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p03::{TieredPriceError, price_tiered_usage};
use inventory_assessment::prices::quote::{
    ItemRateError, ItemRateQuery, RateCandidate, price_item_quantity, price_item_tiered_quantity,
    resolve_item_rate_for_quantity,
};
use inventory_assessment::prices::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, json};
use std::fmt;

const SKU: &str = "AIP03-SKU";
const REGION: &str = "us-east-1";
const FIRST_CODE: &str = "AIP03-SKU.TERM1.SharedRate";
const SECOND_CODE: &str = "AIP03-SKU.TERM2.SharedRate";
const SERVICE_CODE: &str = "AmazonEKS";

#[derive(Debug)]
enum FixtureError {
    Region,
    Instant,
    Decimal,
    Quantity,
    Serialize,
    Ingest,
    ResolveRate(inventory_assessment::prices::rate::RateResolveError),
    Tiered(TieredPriceError),
    Item(inventory_assessment::prices::quote::ItemPricingError),
    ChargeIndex,
    Assertion {
        what: &'static str,
        actual: String,
        expected: String,
    },
}

impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FixtureError::Region => f.write_str("fixture region is invalid"),
            FixtureError::Instant => f.write_str("fixture instant is invalid"),
            FixtureError::Decimal => f.write_str("fixture decimal is invalid"),
            FixtureError::Quantity => f.write_str("fixture quantity is negative"),
            FixtureError::Serialize => f.write_str("fixture offer failed to serialize"),
            FixtureError::Ingest => f.write_str("fixture offer failed to ingest"),
            FixtureError::ResolveRate(error) => write!(f, "rate resolution failed: {error:?}"),
            FixtureError::Tiered(error) => write!(f, "tiered pricing failed: {error}"),
            FixtureError::Item(error) => write!(f, "item pricing failed: {error}"),
            FixtureError::ChargeIndex => f.write_str("fixture produced too few charges"),
            FixtureError::Assertion {
                what,
                actual,
                expected,
            } => write!(
                f,
                "assertion '{what}' failed: actual={actual}, expected={expected}"
            ),
        }
    }
}

impl std::error::Error for FixtureError {}

impl From<serde_json::Error> for FixtureError {
    fn from(_: serde_json::Error) -> Self {
        FixtureError::Serialize
    }
}

impl From<inventory_assessment::prices::rate::RateResolveError> for FixtureError {
    fn from(error: inventory_assessment::prices::rate::RateResolveError) -> Self {
        FixtureError::ResolveRate(error)
    }
}

impl From<TieredPriceError> for FixtureError {
    fn from(error: TieredPriceError) -> Self {
        FixtureError::Tiered(error)
    }
}

impl From<inventory_assessment::prices::quote::ItemPricingError> for FixtureError {
    fn from(error: inventory_assessment::prices::quote::ItemPricingError) -> Self {
        FixtureError::Item(error)
    }
}

/// Fallible equality oracle: a mismatch becomes a typed error carrying the
/// actual and expected values instead of panicking inside a Result test.
fn check_eq<T: PartialEq + fmt::Debug>(
    what: &'static str,
    actual: T,
    expected: T,
) -> Result<(), FixtureError> {
    if actual == expected {
        Ok(())
    } else {
        Err(FixtureError::Assertion {
            what,
            actual: format!("{actual:?}"),
            expected: format!("{expected:?}"),
        })
    }
}

fn schedule_bytes(first_unit: &str, second_unit: &str) -> Result<Vec<u8>, FixtureError> {
    let mut terms = Map::new();
    for (term_code, unit, begin, end) in [
        ("TERM1", first_unit, "0", "100"),
        ("TERM2", second_unit, "100", "Inf"),
    ] {
        let code = format!("{SKU}.{term_code}.SharedRate");
        terms.insert(
            format!("{SKU}.{term_code}"),
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "unit mapping regression rate",
                    "unit": unit,
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": if term_code == "TERM1" { "0.001" } else { "0.0005" }}
                }}
            }),
        );
    }
    Ok(serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {"regionCode": REGION}}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))?)
}

fn indexed(first_unit: &str, second_unit: &str) -> Result<PriceIndex, FixtureError> {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).map_err(|_| FixtureError::Region)?,
        &schedule_bytes(first_unit, second_unit)?,
    )
    .map_err(|_| FixtureError::Ingest)
}

fn resolved_with<'a>(
    index: &'a PriceIndex,
    code: &str,
    tier: u64,
    dimensions: &[(&str, &str)],
) -> Result<ResolvedRate<'a>, FixtureError> {
    let at = PriceInstant::parse("2025-06-01T00:00:00Z").map_err(|_| FixtureError::Instant)?;
    Ok(resolve_rate(
        index,
        RateQuery {
            region: &Region::parse(REGION).map_err(|_| FixtureError::Region)?,
            sku: SKU,
            dimensions,
            term_type: "OnDemand",
            dimension_code: code,
            currency: Currency::USD,
            at,
            tier,
        },
    )?)
}

fn tiers_with<'a>(
    index: &'a PriceIndex,
    dimensions: &[(&str, &str)],
) -> Result<[ResolvedRate<'a>; 2], FixtureError> {
    Ok([
        resolved_with(index, FIRST_CODE, 0, dimensions)?,
        resolved_with(index, SECOND_CODE, 100, dimensions)?,
    ])
}

fn tiers(index: &PriceIndex) -> Result<[ResolvedRate<'_>; 2], FixtureError> {
    tiers_with(index, &[("regionCode", REGION)])
}

fn quantity(
    unit: Unit,
    value: &str,
) -> Result<inventory_assessment::prices::p01::UsageQuantity, FixtureError> {
    let amount = inventory_assessment::prices::p01::parse_decimal(value)
        .map_err(|_| FixtureError::Decimal)?;
    inventory_assessment::prices::p01::UsageQuantity::new(unit, amount)
        .map_err(|_| FixtureError::Quantity)
}

#[test]
fn hour_gb_month_request_and_provisioned_units_use_explicit_mappings() -> Result<(), FixtureError> {
    for (source_unit, quantity_unit) in [
        ("Hrs", Unit::Hours),
        ("GB-Mo", Unit::GBMonth),
        ("Requests", Unit::Requests),
        ("Concurrency", Unit::ProvisionedConcurrency),
        ("Cache", Unit::CacheUnits),
        ("Inference", Unit::InferenceUnits),
        ("DatabaseThroughput", Unit::DatabaseThroughputUnits),
    ] {
        let index = indexed(source_unit, source_unit)?;
        let price = price_tiered_usage(&tiers(&index)?, quantity(quantity_unit, "150")?)
            .map_err(FixtureError::from)?;
        check_eq(
            "explicit unit mapping total",
            price.total().scaled_units(),
            1_250_000_000,
        )?;
    }
    Ok(())
}

#[test]
fn monthly_storage_units_remain_distinct_and_recover_after_mismatch() -> Result<(), FixtureError> {
    let iops = indexed("IOPS-Mo", "IOPS-Mo")?;
    let iops_tiers = tiers(&iops)?;
    let monthly_iops = price_tiered_usage(&iops_tiers, quantity(Unit::MonthlyIOPS, "150")?)
        .map_err(FixtureError::from)?;
    check_eq(
        "monthly IOPS total",
        monthly_iops.total().scaled_units(),
        1_250_000_000,
    )?;
    check_eq(
        "IOPS unit mismatch",
        price_tiered_usage(&iops_tiers, quantity(Unit::IOPS, "150")?),
        Err(TieredPriceError::UnitMismatch),
    )?;
    check_eq(
        "IOPS throughput mismatch",
        price_tiered_usage(&iops_tiers, quantity(Unit::MonthlyThroughput, "150")?),
        Err(TieredPriceError::UnitMismatch),
    )?;
    check_eq(
        "IOPS replay total",
        price_tiered_usage(&iops_tiers, quantity(Unit::MonthlyIOPS, "150")?)
            .map_err(FixtureError::from)?
            .total()
            .scaled_units(),
        1_250_000_000,
    )?;

    let throughput = indexed("MBps-Mo", "MBps-Mo")?;
    let throughput_tiers = tiers(&throughput)?;
    check_eq(
        "monthly throughput total",
        price_tiered_usage(&throughput_tiers, quantity(Unit::MonthlyThroughput, "150")?)
            .map_err(FixtureError::from)?
            .total()
            .scaled_units(),
        1_250_000_000,
    )?;
    check_eq(
        "throughput unit mismatch",
        price_tiered_usage(&throughput_tiers, quantity(Unit::Throughput, "150")?),
        Err(TieredPriceError::UnitMismatch),
    )?;
    check_eq(
        "throughput IOPS mismatch",
        price_tiered_usage(&throughput_tiers, quantity(Unit::MonthlyIOPS, "150")?),
        Err(TieredPriceError::UnitMismatch),
    )?;
    check_eq(
        "throughput replay total",
        price_tiered_usage(&throughput_tiers, quantity(Unit::MonthlyThroughput, "150")?)
            .map_err(FixtureError::from)?
            .total()
            .scaled_units(),
        1_250_000_000,
    )?;
    Ok(())
}

#[test]
fn unit_mismatch_is_rejected_and_valid_replay_recovers_without_stale_price()
-> Result<(), FixtureError> {
    let valid_index = indexed("Requests", "Requests")?;
    let valid_tiers = tiers(&valid_index)?;
    check_eq(
        "valid usage total",
        price_tiered_usage(&valid_tiers, quantity(Unit::Requests, "150")?)
            .map_err(FixtureError::from)?
            .total()
            .scaled_units(),
        1_250_000_000,
    )?;

    check_eq(
        "hours unit mismatch",
        price_tiered_usage(&valid_tiers, quantity(Unit::Hours, "150")?),
        Err(TieredPriceError::UnitMismatch),
    )?;
    let replay = price_tiered_usage(&valid_tiers, quantity(Unit::Requests, "150")?)
        .map_err(FixtureError::from)?;
    check_eq(
        "replay total",
        replay.total().scaled_units(),
        1_250_000_000,
    )?;
    check_eq(
        "replay first charge rate",
        replay
            .charges()
            .first()
            .ok_or(FixtureError::ChargeIndex)?
            .rate()
            .dimension_code(),
        FIRST_CODE,
    )?;
    Ok(())
}

/// Offer fixture carrying a `servicecode` product attribute so the quote
/// item-rate path can resolve it. `tiered` selects the shared two-tier
/// schedule; otherwise a single unrestricted 0-Inf rate is emitted.
fn quote_schedule_bytes(unit: &str, tiered: bool) -> Result<Vec<u8>, FixtureError> {
    let mut terms = Map::new();
    let segments: &[(&str, &str, &str, &str)] = if tiered {
        &[
            ("TERM1", "0", "100", "0.001"),
            ("TERM2", "100", "Inf", "0.0005"),
        ]
    } else {
        &[("TERM1", "0", "Inf", "0.001")]
    };
    for (term_code, begin, end, amount) in segments {
        let code = format!("{SKU}.{term_code}.SharedRate");
        terms.insert(
            format!("{SKU}.{term_code}"),
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "lowercase hours contract rate",
                    "unit": unit,
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    Ok(serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {"regionCode": REGION, "servicecode": SERVICE_CODE}}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))?)
}

fn quote_index(unit: &str, tiered: bool) -> Result<PriceIndex, FixtureError> {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).map_err(|_| FixtureError::Region)?,
        &quote_schedule_bytes(unit, tiered)?,
    )
    .map_err(|_| FixtureError::Ingest)
}

#[test]
fn lowercase_hours_unit_matches_across_scalar_tiered_and_quote_paths()
-> Result<(), FixtureError> {
    let region = Region::parse(REGION).map_err(|_| FixtureError::Region)?;
    let at = PriceInstant::parse("2025-06-01T00:00:00Z").map_err(|_| FixtureError::Instant)?;
    let dimensions = [("regionCode", REGION), ("servicecode", SERVICE_CODE)];
    let term_attributes = [("purchaseOption", "Standard")];

    // Real AWS offer files (for example EKS extended support) publish the
    // lowercase "hours" unit; p02 as_rate already accepts it, so the tiered
    // p03 path and both quote caller paths must agree.
    let tiered = quote_index("hours", true)?;
    let priced = price_tiered_usage(
        &tiers_with(&tiered, &dimensions)?,
        quantity(Unit::Hours, "150")?,
    )
    .map_err(FixtureError::from)?;
    check_eq(
        "lowercase hours tiered total",
        priced.total().scaled_units(),
        1_250_000_000,
    )?;

    let tiered_candidates = [RateCandidate {
        sku: SKU,
        dimension_code: FIRST_CODE,
    }];
    let tiered_query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE_CODE,
        dimensions: &dimensions,
        candidates: &tiered_candidates,
        term_attributes: &term_attributes,
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at,
        tier: 0,
    };
    let item = price_item_tiered_quantity(&tiered, tiered_query, quantity(Unit::Hours, "150")?)
        .map_err(FixtureError::from)?;
    check_eq(
        "lowercase hours quote tiered total",
        item.priced().total().scaled_units(),
        1_250_000_000,
    )?;

    let scalar = quote_index("hours", false)?;
    let scalar_rate = resolved_with(&scalar, FIRST_CODE, 0, &dimensions)?;
    check_eq(
        "lowercase hours as_rate unit",
        scalar_rate.rate().as_rate().map(|rate| rate.unit()),
        Some(Unit::Hours),
    )?;
    let scalar_candidates = [RateCandidate {
        sku: SKU,
        dimension_code: FIRST_CODE,
    }];
    let scalar_query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE_CODE,
        dimensions: &dimensions,
        candidates: &scalar_candidates,
        term_attributes: &term_attributes,
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at,
        tier: 0,
    };
    let scalar_item =
        price_item_quantity(&scalar, scalar_query, quantity(Unit::Hours, "150")?)
            .map_err(FixtureError::from)?;
    check_eq(
        "lowercase hours scalar total",
        scalar_item.priced().amount().scaled_units(),
        1_500_000_000,
    )?;

    // Unknown units remain rejected on every path; the lowercase alias must
    // not widen the accepted contract beyond the real AWS spelling.
    let invalid_tiered = quote_index("Hourly", true)?;
    check_eq(
        "invalid unit tiered rejection",
        price_tiered_usage(
            &tiers_with(&invalid_tiered, &dimensions)?,
            quantity(Unit::Hours, "150")?,
        ),
        Err(TieredPriceError::UnitMismatch),
    )?;
    let invalid_candidates = [RateCandidate {
        sku: SKU,
        dimension_code: FIRST_CODE,
    }];
    let invalid_query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE_CODE,
        dimensions: &dimensions,
        candidates: &invalid_candidates,
        term_attributes: &term_attributes,
        applicable_to: &[],
        term_type: "OnDemand",
        currency: Currency::USD,
        at,
        tier: 0,
    };
    check_eq(
        "invalid unit quote rejection",
        resolve_item_rate_for_quantity(&invalid_tiered, invalid_query, Unit::Hours).map(|_| ()),
        Err(ItemRateError::UnitMismatch),
    )?;
    let invalid_scalar = quote_index("Hourly", false)?;
    check_eq(
        "invalid unit as_rate rejection",
        resolved_with(&invalid_scalar, FIRST_CODE, 0, &dimensions)?
            .rate()
            .as_rate()
            .map(|rate| rate.unit()),
        None,
    )?;
    Ok(())
}
