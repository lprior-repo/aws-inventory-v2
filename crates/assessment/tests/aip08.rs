use inventory_assessment::prices::p01::{Currency, DecimalScaled, Unit};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p08::{
    CapacityDimension, CapacityPriceError, ProvisionedCapacityQuery, ReservedHours, UnitConversion,
    price_provisioned_capacity,
};
use inventory_assessment::prices::rate::{RateQuery, RateResolveError, ResolvedRate, resolve_rate};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};

const REGION: &str = "us-east-1";
const SKU: &str = "CAPACITY-SKU";
const PRODUCT_DIMENSIONS: [(&str, &str); 1] = [("regionCode", REGION)];

fn offer_bytes(unit: &str) -> Vec<u8> {
    offer_with_terms(unit, &[("TERM", "Capacity", "0", "Inf", "0.1000000000")])
}

fn offer_with_terms(
    unit: &str,
    tiers: &[(&str, &str, &str, &str, &str)],
) -> Vec<u8> {
    let mut sku_terms = Map::new();
    for &(term_code, identity, begin, end, amount) in tiers {
        let term_key = format!("{SKU}.{term_code}");
        let code = format!("{term_key}.{identity}");
        let mut price_dimensions = Map::new();
        price_dimensions.insert(
            code.clone(),
            json!({
                "rateCode": code,
                "description": "provisioned capacity-hour",
                "unit": unit,
                "beginRange": begin,
                "endRange": end,
                "appliesTo": [],
                "pricePerUnit": {"USD": amount}
            }),
        );
        sku_terms.insert(
            term_key,
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2026-01-01T00:00:00Z",
                "termAttributes": {},
                "priceDimensions": Value::Object(price_dimensions)
            }),
        );
    }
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
    .expect("the deterministic offer fixture serializes")
}

fn indexed(unit: &str) -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &offer_bytes(unit),
    )
    .expect("the deterministic offer fixture is valid")
}

fn resolved<'a>(index: &'a PriceIndex) -> Result<ResolvedRate<'a>, RateResolveError> {
    resolved_schedule_tier(index, "TERM", "Capacity", 0)
}

fn resolved_schedule_tier<'a>(
    index: &'a PriceIndex,
    term_code: &str,
    identity: &str,
    tier: u64,
) -> Result<ResolvedRate<'a>, RateResolveError> {
    let region = Region::parse(REGION).expect("fixture region is valid");
    let at = PriceInstant::parse("2026-02-01T00:00:00Z").expect("fixture instant is valid");
    let dimension_code = format!("{SKU}.{term_code}.{identity}");
    resolve_rate(
        index,
        RateQuery {
            region: &region,
            sku: SKU,
            dimensions: &PRODUCT_DIMENSIONS,
            term_type: "OnDemand",
            dimension_code: &dimension_code,
            currency: Currency::USD,
            at,
            tier,
        },
    )
}

fn reservation<'a>(
    id: &'a str,
    start: i64,
    end: i64,
    units: i128,
) -> ReservedHours<'a> {
    ReservedHours::new(id, start, end, DecimalScaled::from_scaled(units))
        .expect("fixture reservation is valid")
}

fn price<'rates, 'reservations, 'input, 'sku>(
    rate: ResolvedRate<'rates>,
    conversion: UnitConversion<'sku>,
    reservations: &'reservations [ReservedHours<'input>],
) -> Result<inventory_assessment::prices::p08::ProvisionedCapacityPrice<'rates, 'input>, CapacityPriceError> {
    price_provisioned_capacity(
        std::slice::from_ref(&rate),
        ProvisionedCapacityQuery::new(conversion, reservations),
    )
}

fn conversion(
    dimension: CapacityDimension,
    numerator: u64,
    denominator: u64,
) -> UnitConversion<'static> {
    conversion_for(SKU, dimension, numerator, denominator)
}

fn conversion_for(
    sku: &'static str,
    dimension: CapacityDimension,
    numerator: u64,
    denominator: u64,
) -> UnitConversion<'static> {
    UnitConversion::new(sku, dimension, numerator, denominator)
        .expect("fixture conversion is valid")
}

#[test]
fn capacity_dimensions_price_independently_and_requests_are_not_capacity() {
    let cases = [
        ("Concurrency", CapacityDimension::Concurrency, Unit::ProvisionedConcurrency),
        ("Cache", CapacityDimension::Cache, Unit::CacheUnits),
        ("Inference", CapacityDimension::Inference, Unit::InferenceUnits),
        (
            "DatabaseThroughput",
            CapacityDimension::DatabaseThroughput,
            Unit::DatabaseThroughputUnits,
        ),
    ];
    for (indexed_unit, dimension, expected_unit) in cases {
        let index = indexed(indexed_unit);
        let rate = resolved(&index).expect("the matching capacity SKU resolves");
        let reservation = reservation("resource-1", 0, 3_600, 10_000_000_000);
        let result = price(rate, conversion(dimension, 1, 1), &[reservation])
            .expect("each declared capacity dimension prices");
        assert_eq!(result.total().scaled_units(), 1_000_000_000);
        let charge = result.charges().first().expect("one reservation produces one charge");
        assert_eq!(charge.resource_id(), "resource-1");
        assert_eq!(charge.quantity().unit(), expected_unit);
        assert_eq!(charge.quantity().amount().scaled_units(), 10_000_000_000);
        assert_eq!(charge.amount().scaled_units(), 1_000_000_000);
        assert!(std::ptr::eq(result.source(), &index));
    }

    let cache = indexed("Cache");
    let cache_rate = resolved(&cache).expect("the cache SKU resolves");
    assert_eq!(
        price(
            cache_rate,
            conversion(CapacityDimension::Inference, 1, 1),
            &[reservation("cache-mismatch", 0, 3_600, 10_000_000_000)],
        )
        .err(),
        Some(CapacityPriceError::UnitMismatch)
    );

    let index = indexed("Requests");
    let rate = resolved(&index).expect("the request SKU resolves as a real request rate");
    let reservation = reservation("resource-1", 0, 3_600, 10_000_000_000);
    assert_eq!(
        price(rate, conversion(CapacityDimension::Concurrency, 1, 1), &[reservation])
            .err(),
        Some(CapacityPriceError::UnitMismatch)
    );
    let unknown_index = indexed("Quantum");
    let unknown_rate = resolved(&unknown_index).expect("unknown unit has a valid resolved offer");
    assert_eq!(
        price(unknown_rate, conversion(CapacityDimension::Concurrency, 1, 1), &[reservation])
            .err(),
        Some(CapacityPriceError::UnknownDimension)
    );
    assert_eq!(
        price(rate, conversion(CapacityDimension::Concurrency, 1, 1), &[reservation])
            .err(),
        Some(CapacityPriceError::UnitMismatch)
    );
}

#[test]
fn capacity_conversion_metadata_must_name_the_resolved_sku() {
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the concurrency SKU resolves");
    let reservation = reservation("lambda-1", 0, 3_600, 10_000_000_000);
    assert_eq!(
        price(
            rate,
            conversion_for("OTHER-SKU", CapacityDimension::Concurrency, 1, 1),
            &[reservation],
        )
        .err(),
        Some(CapacityPriceError::SkuMismatch)
    );
}

#[test]
fn doubled_capacity_doubles_price_and_exact_conversion_thresholds_hold() {
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the concurrency SKU resolves");
    let one = reservation("resource-1", 0, 3_600, 10_000_000_000);
    let two = reservation("resource-1", 0, 3_600, 20_000_000_000);
    let one_price = price(rate, conversion(CapacityDimension::Concurrency, 1, 1), &[one])
        .expect("one provisioned unit prices");
    let two_price = price(rate, conversion(CapacityDimension::Concurrency, 1, 1), &[two])
        .expect("two provisioned units price");
    assert_eq!(one_price.total().scaled_units(), 1_000_000_000);
    assert_eq!(two_price.total().scaled_units(), 2_000_000_000);
    assert_eq!(two_price.total().scaled_units(), 2 * one_price.total().scaled_units());

    let half_hour = reservation("resource-2", 0, 1_800, 10_000_000_000);
    let exact_factor = price(
        rate,
        conversion(CapacityDimension::Concurrency, 2, 1),
        &[half_hour],
    )
    .expect("two half-hours convert to one exact capacity-hour");
    assert_eq!(exact_factor.total().scaled_units(), 1_000_000_000);
}

#[test]
fn nonunit_denominator_conversion_prices_fractional_capacity_exactly() {
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the concurrency SKU resolves");
    let exact = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 2),
        &[reservation("resource-half", 0, 3_600, 20_000_000_000)],
    )
    .expect("two capacity units at one half convert exactly to one capacity-hour");
    assert_eq!(exact.total().scaled_units(), 1_000_000_000);
    assert_eq!(
        exact.charges().first().map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );

    let fractional = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 2),
        &[reservation("resource-half", 0, 3_600, 10_000_000_000)],
    )
    .expect("a half unit is exactly representable at DecimalScaled scale 10");
    assert_eq!(fractional.total().scaled_units(), 500_000_000);
    assert_eq!(
        fractional.charges().first().map(|charge| charge.quantity().amount().scaled_units()),
        Some(5_000_000_000),
    );

    assert_eq!(
        price(
            rate,
            conversion(CapacityDimension::Concurrency, 1, 3),
            &[reservation("resource-third", 0, 3_600, 10_000_000_000)],
        )
        .err(),
        Some(CapacityPriceError::InexactConversion),
    );
}
#[test]
fn exact_capacity_conversion_thresholds_accept_only_exact_values() {
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the concurrency SKU resolves");
    for (resource_id, seconds) in [("resource-3", 1_800), ("resource-4", 1)] {
        assert_eq!(
            price(
                rate,
                conversion(CapacityDimension::Concurrency, 1, 1),
                &[reservation(resource_id, 0, seconds, 1)],
            )
            .err(),
            Some(CapacityPriceError::InexactConversion),
        );
    }
    let exact_second = price(
        rate,
        conversion(CapacityDimension::Concurrency, 3_600, 1),
        &[reservation("resource-5", 0, 1, 10_000_000_000)],
    )
    .expect("factor-adjusted one-second capacity converts exactly to one capacity-hour");
    assert_eq!(exact_second.total().scaled_units(), 1_000_000_000);
    assert_eq!(
        exact_second.charges().first().map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );
}

#[test]
fn capacity_pricing_crosses_real_tiers_and_rejects_mixed_rate_codes() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &offer_with_terms(
            "Cache",
            &[
                ("TIER0", "Capacity", "0", "1", "0.1000000000"),
                ("TIER1", "Capacity", "1", "Inf", "0.2000000000"),
                ("FOREIGN0", "Other", "0", "1", "0.1000000000"),
                ("FOREIGN1", "Other", "1", "Inf", "0.2000000000"),
            ],
        ),
    )
    .expect("the offer has two independent valid tier schedules");
    let lower = resolved_schedule_tier(&index, "TIER0", "Capacity", 0)
        .expect("the lower cache tier resolves");
    let upper = resolved_schedule_tier(&index, "TIER1", "Capacity", 1)
        .expect("the upper cache tier resolves");
    let reservation = reservation("cache-tiered", 0, 3_600, 15_000_000_000);
    let tiered = price_provisioned_capacity(
        &[lower, upper],
        ProvisionedCapacityQuery::new(
            conversion(CapacityDimension::Cache, 1, 1),
            &[reservation],
        ),
    )
    .expect("capacity charge traverses both rates in its selected tier schedule");
    assert_eq!(tiered.total().scaled_units(), 2_000_000_000);
    let charge = tiered.charges().first().expect("one resource yields one charge");
    assert_eq!(charge.tiered_price().charges().len(), 2);
    assert_eq!(
        charge.tiered_price().charges().first().map(|tier| tier.quantity().scaled_units()),
        Some(10_000_000_000),
    );
    assert_eq!(
        charge.tiered_price().charges().get(1).map(|tier| tier.quantity().scaled_units()),
        Some(5_000_000_000),
    );

    let other_lower = resolved_schedule_tier(&index, "FOREIGN0", "Other", 0)
        .expect("the other lower rate resolves");
    assert_eq!(
        price_provisioned_capacity(
            &[lower, other_lower],
            ProvisionedCapacityQuery::new(
                conversion(CapacityDimension::Cache, 1, 1),
                &[reservation],
            ),
        )
        .err(),
        Some(CapacityPriceError::MixedRateIdentities),
    );
}

#[test]
fn equal_large_conversion_factors_cancel_exactly_at_the_public_boundary() {
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the concurrency SKU resolves");
    let reservation = reservation("resource-max-factor", 0, 3_600, 10_000_000_000);
    let conversion = conversion(CapacityDimension::Concurrency, u64::MAX, u64::MAX);
    let priced = price(rate, conversion, &[reservation])
        .expect("equal large factors preserve the exact one-to-one ratio");
    assert_eq!(priced.total().scaled_units(), 1_000_000_000);
    assert_eq!(
        priced.charges().first().map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );
}

#[test]
fn maximum_equal_conversion_factors_preserve_the_public_quantity() {
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the concurrency SKU resolves");
    let reservation = reservation("resource-max-factor", 0, 3_600, 10_000_000_000);
    let conversion = conversion(CapacityDimension::Concurrency, u64::MAX, u64::MAX);
    let priced = price(rate, conversion, &[reservation])
        .expect("equal maximum factors cancel to an exact one-to-one conversion");
    assert_eq!(priced.total().scaled_units(), 1_000_000_000);
    assert_eq!(
        priced.charges().first().map(|charge| charge.quantity().amount().scaled_units()),
        Some(10_000_000_000),
    );
}

#[test]
fn overlapping_and_duplicate_reserved_hours_are_union_charged_once() {
    let index = indexed("Cache");
    let rate = resolved(&index).expect("the cache SKU resolves");
    let overlap = [
        reservation("cache-1", 0, 7_200, 10_000_000_000),
        reservation("cache-1", 3_600, 10_800, 10_000_000_000),
    ];
    let overlap_price = price(rate, conversion(CapacityDimension::Cache, 1, 1), &overlap)
        .expect("overlapping intervals are priced as their union");
    assert_eq!(overlap_price.total().scaled_units(), 3_000_000_000);
    let overlap_charge = overlap_price.charges().first().expect("one interval union produces one charge");
    assert_eq!(overlap_charge.quantity().amount().scaled_units(), 30_000_000_000);
    assert_eq!(overlap_price.charges().len(), 1);

    let duplicate = [
        reservation("cache-1", 0, 7_200, 10_000_000_000),
        reservation("cache-1", 0, 7_200, 10_000_000_000),
    ];
    let duplicate_price = price(rate, conversion(CapacityDimension::Cache, 1, 1), &duplicate)
        .expect("duplicate reservation identity is charged once");
    assert_eq!(duplicate_price.total().scaled_units(), 2_000_000_000);
    assert_eq!(duplicate_price.charges().len(), 1);

    let adjacent = [
        reservation("cache-1", 0, 3_600, 10_000_000_000),
        reservation("cache-1", 3_600, 7_200, 10_000_000_000),
    ];
    assert_eq!(
        price(rate, conversion(CapacityDimension::Cache, 1, 1), &adjacent)
            .expect("adjacent intervals have an exact two-hour union")
            .total().scaled_units(),
        2_000_000_000,
    );
}

#[test]
fn overlapping_capacity_conflicts_reject_and_distinct_capacities_price_separately() {
    let index = indexed("Cache");
    let rate = resolved(&index).expect("the cache SKU resolves");
    let conflicting = [
        reservation("cache-1", 0, 3_600, 10_000_000_000),
        reservation("cache-1", 1_800, 5_400, 20_000_000_000),
    ];
    assert_eq!(
        price(rate, conversion(CapacityDimension::Cache, 1, 1), &conflicting).err(),
        Some(CapacityPriceError::OverlappingCapacityConflict)
    );
    let adjacent = [
        reservation("cache-1", 0, 3_600, 10_000_000_000),
        reservation("cache-1", 3_600, 7_200, 20_000_000_000),
    ];
    let priced = price(rate, conversion(CapacityDimension::Cache, 1, 1), &adjacent)
        .expect("adjacent intervals with distinct capacities are charged separately");
    assert_eq!(priced.charges().len(), 2);
    assert_eq!(priced.total().scaled_units(), 3_000_000_000);
}

#[test]
fn reservation_union_is_independent_of_input_order() {
    let index = indexed("Cache");
    let rate = resolved(&index).expect("the cache SKU resolves");
    let unsorted = [
        reservation("cache-1", 3_600, 7_200, 10_000_000_000),
        reservation("cache-1", 0, 3_600, 10_000_000_000),
    ];
    let priced = price(rate, conversion(CapacityDimension::Cache, 1, 1), &unsorted)
        .expect("reservation order does not change the union price");
    assert_eq!(priced.total().scaled_units(), 2_000_000_000);
}

#[test]
fn separate_resource_ids_do_not_merge_capacity_hours() {
    let index = indexed("Cache");
    let rate = resolved(&index).expect("the cache SKU resolves");
    let reservations = [
        reservation("cache-1", 0, 3_600, 10_000_000_000),
        reservation("cache-2", 0, 3_600, 10_000_000_000),
    ];
    let priced = price(rate, conversion(CapacityDimension::Cache, 1, 1), &reservations)
        .expect("separate resource identities keep independent charges");
    assert_eq!(priced.total().scaled_units(), 2_000_000_000);
    assert_eq!(priced.charges().len(), 2);
}

#[test]
fn rejected_unknown_dimension_cannot_reuse_the_previous_success() {
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the initial valid dimension resolves");
    let reservation = reservation("lambda-1", 0, 3_600, 20_000_000_000);
    let accepted = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1),
        &[reservation],
    )
    .expect("initial capacity is priced");
    assert_eq!(accepted.total().scaled_units(), 2_000_000_000);
    assert_eq!(accepted.charges().len(), 1);

    let unknown_index = indexed("Quantum");
    let unknown_rate = resolved(&unknown_index).expect("the unknown-unit SKU still resolves");
    let rejected = price(
        unknown_rate,
        conversion(CapacityDimension::Concurrency, 1, 1),
        &[reservation],
    );
    assert_eq!(rejected.err(), Some(CapacityPriceError::UnknownDimension));

    let recovered = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1),
        &[reservation],
    )
    .expect("the valid rate recovers after the adverse attempt");
    assert_eq!(recovered.total(), accepted.total());
    assert_eq!(recovered.dimension(), CapacityDimension::Concurrency);
    assert_eq!(recovered.charges().len(), 1);
}

#[test]
fn invalid_intervals_factors_and_negative_capacity_are_rejected() {
    assert_eq!(
        UnitConversion::new("", CapacityDimension::Concurrency, 1, 1).err(),
        Some(CapacityPriceError::InvalidSku)
    );
    assert_eq!(
        UnitConversion::new(SKU, CapacityDimension::Concurrency, 0, 1).err(),
        Some(CapacityPriceError::InvalidConversion)
    );
    assert_eq!(
        UnitConversion::new(SKU, CapacityDimension::Concurrency, 1, 0).err(),
        Some(CapacityPriceError::InvalidConversion)
    );
    assert!(UnitConversion::new(
        SKU,
        CapacityDimension::Concurrency,
        u64::MAX,
        u64::MAX,
    ).is_ok());
    assert_eq!(
        ReservedHours::new("resource", 4, 4, DecimalScaled::from_scaled(1)).err(),
        Some(CapacityPriceError::InvalidInterval)
    );
    assert_eq!(
        ReservedHours::new("resource", 0, 1, DecimalScaled::from_scaled(-1)).err(),
        Some(CapacityPriceError::NegativeQuantity)
    );
    assert_eq!(
        ReservedHours::new("resource", 0, 1, DecimalScaled::from_scaled(1_000_000_000_000_001)).err(),
        Some(CapacityPriceError::QuantityTooLarge)
    );
    assert_eq!(
        ReservedHours::new("", 0, 3_600, DecimalScaled::from_scaled(0)).err(),
        Some(CapacityPriceError::InvalidInterval)
    );
    let index = indexed("Concurrency");
    let rate = resolved(&index).expect("the zero-capacity SKU resolves");
    let zero_capacity = reservation("lambda-0", 0, 3_600, 0);
    let zero_price = price(
        rate,
        conversion(CapacityDimension::Concurrency, 1, 1),
        &[zero_capacity],
    )
    .expect("observed zero provisioned capacity is explicitly priceable");
    assert_eq!(zero_price.total().scaled_units(), 0);
    assert_eq!(zero_price.charges().len(), 1);
    assert_eq!(zero_price.charges().first().map(|charge| charge.quantity().amount().scaled_units()), Some(0));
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
            let index = indexed(indexed_unit);
            let rate = resolved(&index).expect("the capacity SKU resolves");
            let unit = i128::from(units) * 10_000_000_000;
            let baseline = reservation("baseline", 0, 3_600, unit);
            let doubled = reservation("doubled", 0, 3_600, unit * 2);
            let baseline_price = price(rate, conversion(dimension, 1, 1), &[baseline])
                .expect("baseline provisioned capacity prices");
            let doubled_price = price(rate, conversion(dimension, 1, 1), &[doubled])
                .expect("doubled provisioned capacity prices");
            proptest::prop_assert_eq!(
                baseline_price.total().scaled_units(),
                i128::from(units) * 1_000_000_000,
            );
            proptest::prop_assert_eq!(
                doubled_price.total().scaled_units(),
                baseline_price.total().scaled_units() * 2,
            );
        }
    }
    #[test]
    fn public_consumer_preserves_linear_capacity_price(units in 0_u8..=32) {
        let index = indexed("Inference");
        let rate = resolved(&index).expect("the inference SKU resolves");
        let amount = i128::from(units) * 10_000_000_000;
        let reservation = reservation("model-1", 0, 3_600, amount);
        let result = price(rate, conversion(CapacityDimension::Inference, 1, 1), &[reservation])
            .expect("bounded whole provisioned capacity prices");
        proptest::prop_assert_eq!(result.total().scaled_units(), i128::from(units) * 1_000_000_000);
        proptest::prop_assert_eq!(result.charges().len(), 1);
        let charge = result.charges().first().expect("one reservation produces one capacity charge");
        proptest::prop_assert_eq!(charge.quantity().unit(), Unit::InferenceUnits);
    }

    #[test]
    fn factor_scaled_half_hour_matches_one_capacity_hour(units in 1_u8..=32) {
        let index = indexed("DatabaseThroughput");
        let rate = resolved(&index).expect("database throughput SKU resolves");
        let capacity = i128::from(units) * 10_000_000_000;
        let half_hour = reservation("db-1", 0, 1_800, capacity);
        let one_hour = reservation("db-2", 0, 3_600, capacity);
        let adjusted = price(
            rate,
            conversion(CapacityDimension::DatabaseThroughput, 2, 1),
            &[half_hour],
        )
        .expect("factor-adjusted half-hour amount is exact");
        let baseline = price(
            rate,
            conversion(CapacityDimension::DatabaseThroughput, 1, 1),
            &[one_hour],
        )
        .expect("one whole database throughput hour prices");
        proptest::prop_assert_eq!(adjusted.total(), baseline.total());
        proptest::prop_assert_eq!(adjusted.total().scaled_units(), i128::from(units) * 1_000_000_000);
    }
}
