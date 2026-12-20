use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p08::{
    CapacityDimension, CapacityPriceError, ProvisionedCapacityQuery, ReservedHours, UnitConversion,
    price_provisioned_capacity,
};
use inventory_assessment::prices::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};

const REGION: &str = "us-east-1";
const SKU: &str = "CAPACITY-SKU";
const RATE_CODE: &str = "CAPACITY-SKU.TERM.Capacity";
const PRODUCT_DIMENSIONS: [(&str, &str); 1] = [("regionCode", REGION)];

macro_rules! check {
    ($condition:expr) => {
        if !$condition {
            return Err(std::io::Error::other(format!(
                "check failed: {}",
                stringify!($condition)
            ))
            .into());
        }
    };
}

macro_rules! check_eq {
    ($left:expr, $right:expr $(,)?) => {
        match (&($left), &($right)) {
            (left, right) => {
                if left != right {
                    return Err(std::io::Error::other(format!(
                        "check failed: {left:?} != {right:?}"
                    ))
                    .into());
                }
            }
        }
    };
}

fn offer_bytes(unit: &str) -> Result<Vec<u8>, serde_json::Error> {
    let mut price_dimensions = Map::new();
    price_dimensions.insert(
        RATE_CODE.to_owned(),
        json!({
            "rateCode": RATE_CODE,
            "description": "provisioned capacity-hour",
            "unit": unit,
            "beginRange": "0",
            "endRange": "Inf",
            "appliesTo": [],
            "pricePerUnit": {"USD": "0.1000000000"}
        }),
    );
    let mut sku_terms = Map::new();
    sku_terms.insert(
        "CAPACITY-SKU.TERM".to_owned(),
        json!({
            "sku": SKU,
            "offerTermCode": "TERM",
            "effectiveDate": "2026-01-01T00:00:00Z",
            "termAttributes": {},
            "priceDimensions": Value::Object(price_dimensions)
        }),
    );
    let mut sku_term_types = Map::new();
    sku_term_types.insert(SKU.to_owned(), Value::Object(sku_terms));
    let mut terms = Map::new();
    terms.insert("OnDemand".to_owned(), Value::Object(sku_term_types));
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-02-01T00:00:00Z",
        "products": {
            (SKU): {
                "sku": SKU,
                "attributes": {"regionCode": REGION}
            }
        },
        "terms": Value::Object(terms)
    }))
}

fn indexed(unit: &str) -> Result<PriceIndex, Box<dyn std::error::Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(unit)?,
    )?)
}

fn resolved<'a>(index: &'a PriceIndex) -> Result<ResolvedRate<'a>, Box<dyn std::error::Error>> {
    let region = Region::parse(REGION)?;
    let at = PriceInstant::parse("2026-02-01T00:00:00Z")?;
    Ok(resolve_rate(
        index,
        RateQuery {
            region: &region,
            sku: SKU,
            dimensions: &PRODUCT_DIMENSIONS,
            term_type: "OnDemand",
            dimension_code: RATE_CODE,
            currency: Currency::USD,
            at,
            tier: 0,
        },
    )
    .map_err(|error| std::io::Error::other(format!("{error:?}")))?)
}

fn reservation<'a>(
    id: &'a str,
    start: i64,
    end: i64,
    units: i128,
) -> Result<ReservedHours<'a>, CapacityPriceError> {
    ReservedHours::new(id, start, end, DecimalScaled::from_scaled(units))
}

fn price<'rates, 'reservations, 'input, 'sku>(
    rate: ResolvedRate<'rates>,
    conversion: UnitConversion<'sku>,
    reservations: &'reservations [ReservedHours<'input>],
) -> Result<
    inventory_assessment::prices::p08::ProvisionedCapacityPrice<'rates, 'input>,
    CapacityPriceError,
> {
    price_provisioned_capacity(
        std::slice::from_ref(&rate),
        ProvisionedCapacityQuery::new(conversion, reservations),
    )
}

fn conversion(
    dimension: CapacityDimension,
    numerator: u64,
    denominator: u64,
) -> Result<UnitConversion<'static>, CapacityPriceError> {
    conversion_for(SKU, dimension, numerator, denominator)
}

fn conversion_for(
    sku: &'static str,
    dimension: CapacityDimension,
    numerator: u64,
    denominator: u64,
) -> Result<UnitConversion<'static>, CapacityPriceError> {
    UnitConversion::new(sku, dimension, numerator, denominator)
}

fn prop_case<T, E: std::fmt::Display>(
    result: Result<T, E>,
) -> Result<T, proptest::test_runner::TestCaseError> {
    result.map_err(|error| proptest::test_runner::TestCaseError::fail(error.to_string()))
}

fn checked_scale(
    value: i128,
    factor: i128,
) -> Result<i128, proptest::test_runner::TestCaseError> {
    value.checked_mul(factor).ok_or_else(|| {
        proptest::test_runner::TestCaseError::fail("property scale overflowed")
    })
}

#[test]
fn capacity_dimensions_price_independently_and_requests_are_not_capacity() -> Result<(), Box<dyn std::error::Error>> {
    let cases = [
        (
            "Concurrency",
            CapacityDimension::Concurrency,
            Unit::ProvisionedConcurrency,
        ),
        ("Cache", CapacityDimension::Cache, Unit::CacheUnits),
        (
            "Inference",
            CapacityDimension::Inference,
            Unit::InferenceUnits,
        ),
        (
            "DatabaseThroughput",
            CapacityDimension::DatabaseThroughput,
            Unit::DatabaseThroughputUnits,
        ),
    ];
    for (indexed_unit, dimension, expected_unit) in cases {
        let index = indexed(indexed_unit)?;
        let rate = resolved(&index)?;
        let reservation = reservation("resource-1", 0, 3_600, 10_000_000_000)?;
        let result = price(rate, conversion(dimension, 1, 1)?, &[reservation])?;
        check_eq!(result.total().scaled_units(), 1_000_000_000);
        let charge = result
            .charges()
            .first()
            .ok_or_else(|| std::io::Error::other("one reservation produces one charge"))?;
        check_eq!(charge.resource_id(), "resource-1");
        check_eq!(charge.quantity().unit(), expected_unit);
        check_eq!(charge.quantity().amount().scaled_units(), 10_000_000_000);
        check_eq!(charge.amount().scaled_units(), 1_000_000_000);
        check!(std::ptr::eq(result.source(), &index));
    }

    let cache = indexed("Cache")?;
    let cache_rate = resolved(&cache)?;
    check_eq!(
        price(
            cache_rate,
            conversion(CapacityDimension::Inference, 1, 1)?,
            &[reservation("cache-mismatch", 0, 3_600, 10_000_000_000)?],
        )
        .err(),
        Some(CapacityPriceError::UnitMismatch)
    );

    let index = indexed("Requests")?;
    let rate = resolved(&index)?;
    let reservation = reservation("resource-1", 0, 3_600, 10_000_000_000)?;
    check_eq!(
        price(
            rate,
            conversion(CapacityDimension::Concurrency, 1, 1)?,
            &[reservation]
        )
        .err(),
        Some(CapacityPriceError::UnitMismatch)
    );
    let unknown_index = indexed("Quantum")?;
    let unknown_rate = resolved(&unknown_index)?;
    check_eq!(
        price(
            unknown_rate,
            conversion(CapacityDimension::Concurrency, 1, 1)?,
            &[reservation]
        )
        .err(),
        Some(CapacityPriceError::UnknownDimension)
    );
    check_eq!(
        price(
            rate,
            conversion(CapacityDimension::Concurrency, 1, 1)?,
            &[reservation]
        )
        .err(),
        Some(CapacityPriceError::UnitMismatch)
    );
    Ok(())
}

#[test]
fn capacity_conversion_metadata_must_name_the_resolved_sku() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let reservation = reservation("lambda-1", 0, 3_600, 10_000_000_000)?;
    check_eq!(
        price(
            rate,
            conversion_for("OTHER-SKU", CapacityDimension::Concurrency, 1, 1)?,
            &[reservation],
        )
        .err(),
        Some(CapacityPriceError::SkuMismatch)
    );
    Ok(())
}

#[test]
fn doubled_capacity_doubles_price_and_exact_conversion_thresholds_hold() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let one = reservation("resource-1", 0, 3_600, 10_000_000_000)?;
    let two = reservation("resource-1", 0, 3_600, 20_000_000_000)?;
    let one_price = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1)?,
        &[one],
    )?;
    let two_price = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1)?,
        &[two],
    )?;
    check_eq!(one_price.total().scaled_units(), 1_000_000_000);
    check_eq!(two_price.total().scaled_units(), 2_000_000_000);
    check_eq!(
        two_price.total().scaled_units(),
        one_price
            .total()
            .scaled_units()
            .checked_mul(2)
            .ok_or_else(|| std::io::Error::other("doubled subtotal overflowed"))?,
    );

    let half_hour = reservation("resource-2", 0, 1_800, 10_000_000_000)?;
    let exact_factor = price(
        rate,
        conversion(CapacityDimension::Concurrency, 2, 1)?,
        &[half_hour],
    )?;
    check_eq!(exact_factor.total().scaled_units(), 1_000_000_000);
    Ok(())
}

#[test]
fn exact_capacity_conversion_thresholds_accept_only_exact_values() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    for (resource_id, seconds) in [("resource-3", 1_800), ("resource-4", 1)] {
        check_eq!(
            price(
                rate,
                conversion(CapacityDimension::Concurrency, 1, 1)?,
                &[reservation(resource_id, 0, seconds, 1)?],
            )
            .err(),
            Some(CapacityPriceError::InexactConversion),
        );
    }
    let exact_second = price(
        rate,
        conversion(CapacityDimension::Concurrency, 3_600, 1)?,
        &[reservation("resource-5", 0, 1, 10_000_000_000)?],
    )?;
    check_eq!(exact_second.total().scaled_units(), 1_000_000_000);
    check_eq!(
        exact_second
            .charges()
            .first()
            .map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );
    Ok(())
}

#[test]
fn equal_large_conversion_factors_cancel_exactly_at_the_public_boundary() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let reservation = reservation("resource-max-factor", 0, 3_600, 10_000_000_000)?;
    let conversion = conversion(CapacityDimension::Concurrency, u64::MAX, u64::MAX)?;
    let priced = price(rate, conversion, &[reservation])?;
    check_eq!(priced.total().scaled_units(), 1_000_000_000);
    check_eq!(
        priced
            .charges()
            .first()
            .map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );
    Ok(())
}

#[test]
fn conversion_overflow_is_rejected_without_publishing_a_partial_price() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let reservation = reservation(
        "lambda-overflow",
        0,
        9_223_372_036_854_774_000,
        1_000_000_000_000_000,
    )?;
    check_eq!(
        price(
            rate,
            conversion(CapacityDimension::Concurrency, u64::MAX, 1)?,
            &[reservation],
        )
        .err(),
        Some(CapacityPriceError::Overflow),
    );
    Ok(())
}

#[test]
fn maximum_equal_conversion_factors_preserve_the_public_quantity() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let reservation = reservation("resource-max-factor", 0, 3_600, 10_000_000_000)?;
    let conversion = conversion(CapacityDimension::Concurrency, u64::MAX, u64::MAX)?;
    let priced = price(rate, conversion, &[reservation])?;
    check_eq!(priced.total().scaled_units(), 1_000_000_000);
    check_eq!(
        priced
            .charges()
            .first()
            .map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );
    Ok(())
}

#[test]
fn asymmetric_numerator_above_i64_max_converts_exactly_at_the_boundary() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let reservation = reservation("resource-num-wide", 0, 1, 129_600_000)?;
    let priced = price(
        rate,
        conversion(CapacityDimension::Concurrency, u64::MAX, 3_600)?,
        &[reservation],
    )?;
    check_eq!(priced.total().scaled_units(), 18_446_744_073_709_551_615);
    check_eq!(
        priced
            .charges()
            .first()
            .map(|charge| charge.quantity().amount().scaled_units()),
        Some(184_467_440_737_095_516_150),
    );
    Ok(())
}

#[test]
fn asymmetric_denominator_above_i64_max_converts_exactly_at_the_boundary() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let reservation = reservation(
        "resource-den-wide",
        0,
        1_229_782_938_247_303_441,
        540_000_000_000_000,
    )?;
    let priced = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, u64::MAX)?,
        &[reservation],
    )?;
    check_eq!(priced.total().scaled_units(), 1_000_000_000);
    check_eq!(
        priced
            .charges()
            .first()
            .map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );
    Ok(())
}

#[test]
fn overlapping_and_duplicate_reserved_hours_are_union_charged_once() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Cache")?;
    let rate = resolved(&index)?;
    let overlap = [
        reservation("cache-1", 0, 7_200, 10_000_000_000)?,
        reservation("cache-1", 3_600, 10_800, 10_000_000_000)?,
    ];
    let overlap_price = price(rate, conversion(CapacityDimension::Cache, 1, 1)?, &overlap)?;
    check_eq!(overlap_price.total().scaled_units(), 3_000_000_000);
    let overlap_charge = overlap_price
        .charges()
        .first()
        .ok_or_else(|| std::io::Error::other("one interval union produces one charge"))?;
    check_eq!(
        overlap_charge.quantity().amount().scaled_units(),
        30_000_000_000
    );
    check_eq!(overlap_price.charges().len(), 1);

    let duplicate = [
        reservation("cache-1", 0, 7_200, 10_000_000_000)?,
        reservation("cache-1", 0, 7_200, 10_000_000_000)?,
    ];
    let duplicate_price = price(rate, conversion(CapacityDimension::Cache, 1, 1)?, &duplicate)?;
    check_eq!(duplicate_price.total().scaled_units(), 2_000_000_000);
    check_eq!(duplicate_price.charges().len(), 1);

    let adjacent = [
        reservation("cache-1", 0, 3_600, 10_000_000_000)?,
        reservation("cache-1", 3_600, 7_200, 10_000_000_000)?,
    ];
    check_eq!(
        price(rate, conversion(CapacityDimension::Cache, 1, 1)?, &adjacent)?
            .total()
            .scaled_units(),
        2_000_000_000,
    );
    Ok(())
}

#[test]
fn overlapping_capacity_conflicts_reject_and_distinct_capacities_price_separately() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Cache")?;
    let rate = resolved(&index)?;
    let conflicting = [
        reservation("cache-1", 0, 3_600, 10_000_000_000)?,
        reservation("cache-1", 1_800, 5_400, 20_000_000_000)?,
    ];
    check_eq!(
        price(
            rate,
            conversion(CapacityDimension::Cache, 1, 1)?,
            &conflicting
        )
        .err(),
        Some(CapacityPriceError::OverlappingCapacityConflict)
    );
    let adjacent = [
        reservation("cache-1", 0, 3_600, 10_000_000_000)?,
        reservation("cache-1", 3_600, 7_200, 20_000_000_000)?,
    ];
    let priced = price(rate, conversion(CapacityDimension::Cache, 1, 1)?, &adjacent)?;
    check_eq!(priced.charges().len(), 2);
    check_eq!(priced.total().scaled_units(), 3_000_000_000);
    Ok(())
}

#[test]
fn reservation_union_is_independent_of_input_order() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Cache")?;
    let rate = resolved(&index)?;
    let unsorted = [
        reservation("cache-1", 3_600, 7_200, 10_000_000_000)?,
        reservation("cache-1", 0, 3_600, 10_000_000_000)?,
    ];
    let priced = price(rate, conversion(CapacityDimension::Cache, 1, 1)?, &unsorted)?;
    check_eq!(priced.total().scaled_units(), 2_000_000_000);
    Ok(())
}

#[test]
fn separate_resource_ids_do_not_merge_capacity_hours() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Cache")?;
    let rate = resolved(&index)?;
    let reservations = [
        reservation("cache-1", 0, 3_600, 10_000_000_000)?,
        reservation("cache-2", 0, 3_600, 10_000_000_000)?,
    ];
    let priced = price(
        rate,
        conversion(CapacityDimension::Cache, 1, 1)?,
        &reservations,
    )?;
    check_eq!(priced.total().scaled_units(), 2_000_000_000);
    check_eq!(priced.charges().len(), 2);
    Ok(())
}

#[test]
fn rejected_unknown_dimension_cannot_reuse_the_previous_success() -> Result<(), Box<dyn std::error::Error>> {
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let reservation = reservation("lambda-1", 0, 3_600, 20_000_000_000)?;
    let accepted = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1)?,
        &[reservation],
    )?;
    check_eq!(accepted.total().scaled_units(), 2_000_000_000);
    check_eq!(accepted.charges().len(), 1);

    let unknown_index = indexed("Quantum")?;
    let unknown_rate = resolved(&unknown_index)?;
    let rejected = price(
        unknown_rate,
        conversion(CapacityDimension::Concurrency, 1, 1)?,
        &[reservation],
    );
    check_eq!(rejected.err(), Some(CapacityPriceError::UnknownDimension));

    let recovered = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1)?,
        &[reservation],
    )?;
    check_eq!(recovered.total(), accepted.total());
    check_eq!(recovered.dimension(), CapacityDimension::Concurrency);
    check_eq!(recovered.charges().len(), 1);
    Ok(())
}

#[test]
fn invalid_intervals_factors_and_negative_capacity_are_rejected() -> Result<(), Box<dyn std::error::Error>> {
    check_eq!(
        UnitConversion::new("", CapacityDimension::Concurrency, 1, 1).err(),
        Some(CapacityPriceError::InvalidSku)
    );
    check_eq!(
        UnitConversion::new(SKU, CapacityDimension::Concurrency, 0, 1).err(),
        Some(CapacityPriceError::InvalidConversion)
    );
    check_eq!(
        UnitConversion::new(SKU, CapacityDimension::Concurrency, 1, 0).err(),
        Some(CapacityPriceError::InvalidConversion)
    );
    check_eq!(
        UnitConversion::new(SKU, CapacityDimension::Concurrency, u64::MAX, u64::MAX,).err(),
        None
    );
    check_eq!(
        ReservedHours::new("resource", 4, 4, DecimalScaled::from_scaled(1)).err(),
        Some(CapacityPriceError::InvalidInterval)
    );
    check_eq!(
        ReservedHours::new("resource", 0, 1, DecimalScaled::from_scaled(-1)).err(),
        Some(CapacityPriceError::NegativeQuantity)
    );
    check_eq!(
        ReservedHours::new(
            "resource",
            0,
            1,
            DecimalScaled::from_scaled(1_000_000_000_000_001)
        )
        .err(),
        Some(CapacityPriceError::QuantityTooLarge)
    );
    check_eq!(
        ReservedHours::new("", 0, 3_600, DecimalScaled::from_scaled(0)).err(),
        Some(CapacityPriceError::InvalidInterval)
    );
    let index = indexed("Concurrency")?;
    let rate = resolved(&index)?;
    let zero_capacity = reservation("lambda-0", 0, 3_600, 0)?;
    let zero_price = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1)?,
        &[zero_capacity],
    )?;
    check_eq!(zero_price.total().scaled_units(), 0);
    check_eq!(zero_price.charges().len(), 1);
    check_eq!(
        zero_price
            .charges()
            .first()
            .map(|charge| charge.quantity().amount().scaled_units()),
        Some(0)
    );
    Ok(())
}

proptest::proptest! {
    #[test]
    fn doubling_capacity_doubles_the_public_subtotal(units in 0_u8..=32) {
        let cases = [
            ("Concurrency", CapacityDimension::Concurrency),
            ("Cache", CapacityDimension::Cache),
            ("Inference", CapacityDimension::Inference),
            ("DatabaseThroughput", CapacityDimension::DatabaseThroughput),
        ];
        for (indexed_unit, dimension) in cases {
            let index = prop_case(indexed(indexed_unit))?;
            let rate = prop_case(resolved(&index))?;
            let unit = checked_scale(i128::from(units), 10_000_000_000)?;
            let doubled_unit = checked_scale(unit, 2)?;
            let baseline = prop_case(reservation("baseline", 0, 3_600, unit))?;
            let doubled = prop_case(reservation("doubled", 0, 3_600, doubled_unit))?;
            let conversion = prop_case(conversion(dimension, 1, 1))?;
            let baseline_price = prop_case(price(rate, conversion, &[baseline]))?;
            let doubled_price = prop_case(price(rate, conversion, &[doubled]))?;
            proptest::prop_assert_eq!(
                baseline_price.total().scaled_units(),
                checked_scale(i128::from(units), 1_000_000_000)?,
            );
            proptest::prop_assert_eq!(
                doubled_price.total().scaled_units(),
                checked_scale(baseline_price.total().scaled_units(), 2)?,
            );
        }
    }
    #[test]
    fn public_consumer_preserves_linear_capacity_price(units in 0_u8..=32) {
        let index = prop_case(indexed("Inference"))?;
        let rate = prop_case(resolved(&index))?;
        let amount = checked_scale(i128::from(units), 10_000_000_000)?;
        let reservation = prop_case(reservation("model-1", 0, 3_600, amount))?;
        let conversion = prop_case(conversion(CapacityDimension::Inference, 1, 1))?;
        let result = prop_case(price(rate, conversion, &[reservation]))?;
        proptest::prop_assert_eq!(
            result.total().scaled_units(),
            checked_scale(i128::from(units), 1_000_000_000)?,
        );
        proptest::prop_assert_eq!(result.charges().len(), 1);
        let charge = result.charges().first().ok_or_else(|| proptest::test_runner::TestCaseError::fail("one reservation produces one capacity charge"))?;
        proptest::prop_assert_eq!(charge.quantity().unit(), Unit::InferenceUnits);
    }

    #[test]
    fn factor_scaled_half_hour_matches_one_capacity_hour(units in 1_u8..=32) {
        let index = prop_case(indexed("DatabaseThroughput"))?;
        let rate = prop_case(resolved(&index))?;
        let capacity = checked_scale(i128::from(units), 10_000_000_000)?;
        let half_hour = prop_case(reservation("db-1", 0, 1_800, capacity))?;
        let one_hour = prop_case(reservation("db-2", 0, 3_600, capacity))?;
        let adjusted_conversion = prop_case(conversion(CapacityDimension::DatabaseThroughput, 2, 1))?;
        let baseline_conversion = prop_case(conversion(CapacityDimension::DatabaseThroughput, 1, 1))?;
        let adjusted = prop_case(price(rate, adjusted_conversion, &[half_hour]))?;
        let baseline = prop_case(price(rate, baseline_conversion, &[one_hour]))?;
        proptest::prop_assert_eq!(adjusted.total(), baseline.total());
        proptest::prop_assert_eq!(
            adjusted.total().scaled_units(),
            checked_scale(i128::from(units), 1_000_000_000)?,
        );
    }
}
