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

use inventory_assessment::finance::cur2_adapter::{
    Cur2AdapterError, Cur2ExportRow, RequiredField, adapt_cur2_row,
};
use inventory_assessment::finance::usage_estimate::{StorageRateMapping, estimate_cur2_storage};
use inventory_assessment::prices::p01::{
    Currency, DecimalScaled, Money, PriceError, Unit, UsageQuantity,
};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p05::{
    CUR_USAGE_TYPE_ATTRIBUTE, StorageInclusionEvidence, StoragePricingError, StorageQuery,
    StorageUnknownReason, VOLUME_API_NAME_ATTRIBUTE, excess_units, price_storage,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use serde_json::{Value, json};

const CAPACITY_SKU: &str = "STORAGE-CAPACITY-GP3";
const IOPS_SKU: &str = "STORAGE-IOPS-GP3";
const ALTERNATE_IOPS_SKU: &str = "STORAGE-IOPS-ALTERNATE";
const THROUGHPUT_SKU: &str = "STORAGE-THROUGHPUT-GP3";
const REGION: &str = "us-east-1";
const SERVICE: &str = "AmazonEC2";
const CAPACITY_USAGE: &str = "EBS:VolumeUsage.gp3";
const IOPS_USAGE: &str = "EBS:VolumeP-IOPS.gp3";
const THROUGHPUT_USAGE: &str = "EBS:VolumeP-Throughput.gp3";
const CAPACITY_CODE: &str = "STORAGE-CAPACITY-GP3.TERM.CAPACITY-RATE";
const IOPS_CODE: &str = "STORAGE-IOPS-GP3.TERM.IOPS-RATE";
const THROUGHPUT_CODE: &str = "STORAGE-THROUGHPUT-GP3.TERM.THROUGHPUT-RATE";
const CAPACITY_DIMENSIONS: [(&str, &str); 4] = [
    ("regionCode", REGION),
    ("servicecode", SERVICE),
    (CUR_USAGE_TYPE_ATTRIBUTE, CAPACITY_USAGE),
    (VOLUME_API_NAME_ATTRIBUTE, "gp3"),
];
const IOPS_DIMENSIONS: [(&str, &str); 4] = [
    ("regionCode", REGION),
    ("servicecode", SERVICE),
    (CUR_USAGE_TYPE_ATTRIBUTE, IOPS_USAGE),
    (VOLUME_API_NAME_ATTRIBUTE, "gp3"),
];
const THROUGHPUT_DIMENSIONS: [(&str, &str); 4] = [
    ("regionCode", REGION),
    ("servicecode", SERVICE),
    (CUR_USAGE_TYPE_ATTRIBUTE, THROUGHPUT_USAGE),
    (VOLUME_API_NAME_ATTRIBUTE, "gp3"),
];

fn dimension(sku: &str, code: &str, unit: &str, amount: &str) -> (String, Value) {
    let rate_code = format!("{sku}.TERM.{code}");
    (
        rate_code.clone(),
        json!({
            "rateCode": rate_code,
            "description": code,
            "unit": unit,
            "beginRange": "0",
            "endRange": "Inf",
            "appliesTo": [],
            "pricePerUnit": {"USD": amount}
        }),
    )
}

fn product(sku: &str, usage_type: &str) -> Value {
    let attributes = json!({
        "regionCode": REGION,
        "servicecode": SERVICE,
        (CUR_USAGE_TYPE_ATTRIBUTE): usage_type,
        (VOLUME_API_NAME_ATTRIBUTE): "gp3"
    });
    json!({"sku": sku, "attributes": attributes})
}

fn priced_offer(sku: &str, code: &str, unit: &str, amount: &str) -> Value {
    let (key, rate) = dimension(sku, code, unit, amount);
    json!({
        "sku": sku,
        "offerTermCode": "TERM",
        "effectiveDate": "2026-01-01T00:00:00Z",
        "termAttributes": {"purchaseOption": "Standard"},
        "priceDimensions": {(key): rate}
    })
}

fn offer_bytes(with_capacity_profile: bool, with_iops_rate: bool) -> Vec<u8> {
    let capacity = if with_capacity_profile {
        product(CAPACITY_SKU, CAPACITY_USAGE)
    } else {
        let mut value = product(CAPACITY_SKU, CAPACITY_USAGE);
        if let Some(attributes) = value.get_mut("attributes") {
            if let Some(object) = attributes.as_object_mut() {
                object.remove(VOLUME_API_NAME_ATTRIBUTE);
            }
        }
        value
    };
    let products = json!({
        (CAPACITY_SKU): capacity,
        (IOPS_SKU): product(IOPS_SKU, IOPS_USAGE),
        (ALTERNATE_IOPS_SKU): product(ALTERNATE_IOPS_SKU, IOPS_USAGE),
        (THROUGHPUT_SKU): product(THROUGHPUT_SKU, THROUGHPUT_USAGE)
    });
    let iops_offer = if with_iops_rate {
        priced_offer(IOPS_SKU, "IOPS-RATE", "IOPS-Mo", "0.005")
    } else {
        priced_offer(IOPS_SKU, "OTHER-RATE", "IOPS-Mo", "0.005")
    };
    let terms = json!({
        "OnDemand": {
            (CAPACITY_SKU): {(format!("{CAPACITY_SKU}.TERM")): priced_offer(CAPACITY_SKU, "CAPACITY-RATE", "GB-Mo", "0.10")},
            (IOPS_SKU): {(format!("{IOPS_SKU}.TERM")): iops_offer},
            (ALTERNATE_IOPS_SKU): {(format!("{ALTERNATE_IOPS_SKU}.TERM")): priced_offer(ALTERNATE_IOPS_SKU, "IOPS-RATE", "IOPS-Mo", "0.009")},
            (THROUGHPUT_SKU): {(format!("{THROUGHPUT_SKU}.TERM")): priced_offer(THROUGHPUT_SKU, "THROUGHPUT-RATE", "MBps-Mo", "0.02")}
        }
    });
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-01-15T00:00:00Z",
        "products": products,
        "terms": terms
    }))
    .expect("the synthetic AWS Price List serializes")
}

fn index(with_capacity_profile: bool) -> PriceIndex {
    index_with_iops_rate(with_capacity_profile, true)
}

fn index_with_iops_rate(with_capacity_profile: bool, with_iops_rate: bool) -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("test region is valid"),
        &offer_bytes(with_capacity_profile, with_iops_rate),
    )
    .expect("four AWS storage offers are valid")
}

fn index_from_bytes(bytes: &[u8]) -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("test region is valid"),
        bytes,
    )
    .expect("synthetic AWS storage offers are valid")
}

fn tiered_capacity_index_with_foreign_unit(foreign_unit: bool) -> PriceIndex {
    let mut offer: Value =
        serde_json::from_slice(&offer_bytes(true, true)).expect("base storage offer serializes");
    let terms = offer
        .pointer_mut(&format!("/terms/OnDemand/{CAPACITY_SKU}"))
        .and_then(Value::as_object_mut)
        .expect("capacity terms exist");
    let first_term = terms
        .get_mut(&format!("{CAPACITY_SKU}.TERM"))
        .and_then(|term| term.pointer_mut(&format!("/priceDimensions/{CAPACITY_CODE}")))
        .expect("first capacity tier exists");
    first_term["endRange"] = json!("2");
    let second_code = format!("{CAPACITY_SKU}.TERM2.CAPACITY-RATE");
    terms.insert(
        format!("{CAPACITY_SKU}.TERM2"),
        json!({
            "sku": CAPACITY_SKU,
            "offerTermCode": "TERM2",
            "effectiveDate": "2026-01-01T00:00:00Z",
            "termAttributes": {"purchaseOption": "Standard"},
            "priceDimensions": {
                (second_code.clone()): {
                    "rateCode": second_code,
                    "description": "CAPACITY-RATE",
                    "unit": "GB-Mo",
                    "beginRange": "2",
                    "endRange": "Inf",
                    "appliesTo": [],
                    "pricePerUnit": {"USD": "0.20"}
                }
            }
        }),
    );
    if foreign_unit {
        let code = format!("{CAPACITY_SKU}.OTHER.CAPACITY-RATE");
        terms.insert(
            format!("{CAPACITY_SKU}.OTHER"),
            json!({
                "sku": CAPACITY_SKU,
                "offerTermCode": "OTHER",
                "effectiveDate": "2026-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {
                    (code.clone()): {
                        "rateCode": code,
                        "description": "CAPACITY-RATE",
                        "unit": "Hrs",
                        "beginRange": "0",
                        "endRange": "Inf",
                        "appliesTo": [],
                        "pricePerUnit": {"USD": "2.0"}
                    }
                }
            }),
        );
    }
    let bytes = serde_json::to_vec(&offer).expect("tiered storage offer serializes");
    index_from_bytes(&bytes)
}

fn index_with_iops_usage_type(usage_type: &str) -> PriceIndex {
    let mut offer: Value =
        serde_json::from_slice(&offer_bytes(true, true)).expect("base storage offer serializes");
    offer
        .pointer_mut(&format!("/products/{IOPS_SKU}/attributes"))
        .and_then(Value::as_object_mut)
        .expect("IOPS product attributes exist")
        .insert(CUR_USAGE_TYPE_ATTRIBUTE.to_owned(), json!(usage_type));
    let bytes = serde_json::to_vec(&offer).expect("usage type offer serializes");
    index_from_bytes(&bytes)
}

fn query<'a>(
    capacity: Option<UsageQuantity>,
    inclusions: Option<&'a StorageInclusionEvidence<'a>>,
    region: &'a Region,
) -> StorageQuery<'a> {
    StorageQuery {
        partition: Partition::Aws,
        region,
        service_code: SERVICE,
        capacity_sku: CAPACITY_SKU,
        iops_sku: IOPS_SKU,
        throughput_sku: THROUGHPUT_SKU,
        term_type: "OnDemand",
        capacity_dimension: CAPACITY_CODE,
        capacity_usage_type: CAPACITY_USAGE,
        iops_dimension: IOPS_CODE,
        iops_usage_type: IOPS_USAGE,
        throughput_dimension: THROUGHPUT_CODE,
        throughput_usage_type: THROUGHPUT_USAGE,
        capacity_dimensions: &CAPACITY_DIMENSIONS,
        iops_dimensions: &IOPS_DIMENSIONS,
        throughput_dimensions: &THROUGHPUT_DIMENSIONS,
        inclusions,
        currency: Currency::USD,
        at: PriceInstant::parse("2026-01-15T00:00:00Z").expect("test instant is valid"),
        capacity,
        provisioned_iops: Some(quantity(Unit::MonthlyIOPS, 50_000_000_000_000)),
        provisioned_throughput: Some(quantity(Unit::MonthlyThroughput, 2_000_000_000_000)),
    }
}

fn evidence<'a>(index: &'a PriceIndex) -> StorageInclusionEvidence<'a> {
    StorageInclusionEvidence::from_price_list_attributes(index, CAPACITY_SKU, SERVICE)
        .expect("fixture has SKU-bound inclusion metadata")
}

fn quantity(unit: Unit, amount: i128) -> UsageQuantity {
    UsageQuantity::new(unit, DecimalScaled::from_scaled(amount)).expect("test usage is valid")
}
fn storage_mapping<'a>(evidence: &'a StorageInclusionEvidence<'a>) -> StorageRateMapping<'a> {
    StorageRateMapping {
        partition: Partition::Aws,
        cur_service: "AmazonEC2",
        price_service_code: "AmazonEC2",
        capacity_sku: CAPACITY_SKU,
        iops_sku: IOPS_SKU,
        throughput_sku: THROUGHPUT_SKU,
        term_type: "OnDemand",
        capacity_dimension: CAPACITY_CODE,
        capacity_usage_type: CAPACITY_USAGE,
        iops_dimension: IOPS_CODE,
        iops_usage_type: IOPS_USAGE,
        throughput_dimension: THROUGHPUT_CODE,
        throughput_usage_type: THROUGHPUT_USAGE,
        cur_usage: CAPACITY_USAGE,
        capacity_unit: Unit::GBMonth,
        capacity_dimensions: &CAPACITY_DIMENSIONS,
        iops_dimensions: &IOPS_DIMENSIONS,
        throughput_dimensions: &THROUGHPUT_DIMENSIONS,
        inclusions: Some(evidence),
        currency: Currency::USD,
    }
}

fn cur2_row(
    usage_start: &'static str,
    usage_end: &'static str,
    usage_amount: &'static str,
) -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number: 91,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some(REGION),
        service: Some("AmazonEC2"),
        usage: Some(CAPACITY_USAGE),
        usage_start: Some(usage_start),
        usage_end: Some(usage_end),
        usage_amount: Some(usage_amount),
        amount: Some("0.00"),
        currency: Some("USD"),
        resource_id: None,
        bedrock_model: None,
    }
}

#[test]
fn storage_pricing_separates_capacity_and_excess_capacity_components() {
    let index = index(true);
    let region = Region::parse(REGION).expect("test region is valid");
    let evidence = evidence(&index);
    let priced = price_storage(
        &index,
        query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&evidence),
            &region,
        ),
    )
    .expect("known SKU evidence and capacity are priced");
    assert_eq!(
        priced.capacity().total(),
        Money::new(500_000_000_000, Currency::USD)
    );
    assert_eq!(
        priced.excess_iops().total(),
        Money::new(100_000_000_000, Currency::USD)
    );
    assert_eq!(
        priced.excess_throughput().total(),
        Money::new(15_000_000_000, Currency::USD)
    );
    assert_eq!(priced.total(), Money::new(615_000_000_000, Currency::USD));
    assert_eq!(
        priced.inclusions().included_iops(),
        DecimalScaled::from_scaled(30_000_000_000_000)
    );
    assert_eq!(priced.source().region(), &region);
    assert_eq!(priced.capacity_offer().sku(), CAPACITY_SKU);
    assert_eq!(priced.iops_offer().sku(), IOPS_SKU);
    assert_eq!(priced.throughput_offer().sku(), THROUGHPUT_SKU);
}

#[test]
fn storage_capacity_prices_usage_across_distinct_dimension_code_tiers() {
    let index = tiered_capacity_index_with_foreign_unit(false);
    let region = Region::parse(REGION).expect("test region is valid");
    let inclusion_evidence = evidence(&index);
    let priced = price_storage(
        &index,
        query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&inclusion_evidence),
            &region,
        ),
    )
    .expect("capacity usage above tier zero is priced across both tiers");

    assert_eq!(
        priced.capacity().total(),
        Money::new(998_000_000_000, Currency::USD)
    );
    assert_eq!(priced.total(), Money::new(1_113_000_000_000, Currency::USD));
}

#[test]
fn storage_rejects_usage_type_with_extra_volume_suffix() {
    let malformed_usage_type = "EBS:VolumeP-IOPS.io2.gp3";
    let index = index_with_iops_usage_type(malformed_usage_type);
    let region = Region::parse(REGION).expect("test region is valid");
    let inclusion_evidence = evidence(&index);
    let malformed_dimensions = [
        ("regionCode", REGION),
        ("servicecode", SERVICE),
        (CUR_USAGE_TYPE_ATTRIBUTE, malformed_usage_type),
        (VOLUME_API_NAME_ATTRIBUTE, "gp3"),
    ];
    let mut request = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&inclusion_evidence),
        &region,
    );
    request.iops_usage_type = malformed_usage_type;
    request.iops_dimensions = &malformed_dimensions;

    assert_eq!(
        price_storage(&index, request).map(|_| ()),
        Err(StoragePricingError::InvalidEvidence)
    );
}

#[test]
fn storage_rejects_missing_capacity_and_inclusions_then_recovers() {
    let region = Region::parse(REGION).expect("test region is valid");
    let complete_index = index(true);
    let complete_evidence = evidence(&complete_index);
    let initial_success = price_storage(
        &complete_index,
        query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&complete_evidence),
            &region,
        ),
    )
    .expect("valid storage request produces a complete price");
    assert_eq!(
        initial_success.total(),
        Money::new(615_000_000_000, Currency::USD)
    );
    let missing_capacity = query(None, Some(&complete_evidence), &region);
    assert_eq!(
        price_storage(&complete_index, missing_capacity).map(|_| ()),
        Err(StoragePricingError::Unknown(
            StorageUnknownReason::MissingCapacity
        ))
    );
    let recovered = price_storage(
        &complete_index,
        query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&complete_evidence),
            &region,
        ),
    )
    .expect("valid evidence recovers after missing capacity");
    assert_eq!(
        recovered.total(),
        Money::new(615_000_000_000, Currency::USD)
    );

    let missing_inclusions = index(false);
    let mut missing_inclusion_query = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        None,
        &region,
    );
    let missing_dimensions = missing_capacity_dimensions();
    missing_inclusion_query.capacity_dimensions = &missing_dimensions;
    assert_eq!(
        price_storage(&missing_inclusions, missing_inclusion_query).map(|_| ()),
        Err(StoragePricingError::Unknown(
            StorageUnknownReason::MissingInclusions
        ))
    );
    let recovered_again = price_storage(
        &complete_index,
        query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&complete_evidence),
            &region,
        ),
    )
    .expect("valid storage evidence recovers after absent inclusion metadata");
    assert_eq!(
        recovered_again.total(),
        Money::new(615_000_000_000, Currency::USD)
    );
}

fn missing_capacity_dimensions() -> [(&'static str, &'static str); 3] {
    [
        ("regionCode", REGION),
        ("servicecode", SERVICE),
        (CUR_USAGE_TYPE_ATTRIBUTE, CAPACITY_USAGE),
    ]
}

#[test]
fn storage_does_not_fallback_to_another_sku_when_iops_rate_is_unpriced() {
    let adverse_index = index_with_iops_rate(true, false);
    let region = Region::parse(REGION).expect("test region is valid");
    let adverse_evidence = evidence(&adverse_index);
    let alternate_offer = adverse_index
        .sku(ALTERNATE_IOPS_SKU, &IOPS_DIMENSIONS)
        .expect("the other SKU has matching gp3 IOPS metadata");
    assert!(alternate_offer.rates().iter().any(|rate| {
        rate.dimension_code() == format!("{ALTERNATE_IOPS_SKU}.TERM.IOPS-RATE")
            && rate.as_rate().is_some()
    }));
    let request = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&adverse_evidence),
        &region,
    );
    assert_eq!(
        price_storage(&adverse_index, request).map(|_| ()),
        Err(StoragePricingError::Unknown(
            StorageUnknownReason::UnpricedDimension
        ))
    );

    let complete_index = index(true);
    let complete_evidence = evidence(&complete_index);
    let recovered = price_storage(
        &complete_index,
        query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&complete_evidence),
            &region,
        ),
    )
    .expect("the correctly priced requested IOPS SKU recovers the consumer request");
    assert_eq!(
        recovered.total(),
        Money::new(615_000_000_000, Currency::USD)
    );
    assert_eq!(recovered.iops_offer().sku(), IOPS_SKU);
}

#[test]
fn storage_rejects_absent_performance_and_mismatched_sku_dimensions() {
    let region = Region::parse(REGION).expect("test region is valid");
    let index = index(true);
    let inclusion_evidence = evidence(&index);
    let mut missing_iops = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&inclusion_evidence),
        &region,
    );
    missing_iops.provisioned_iops = None;
    assert_eq!(
        price_storage(&index, missing_iops).map(|_| ()),
        Err(StoragePricingError::Unknown(
            StorageUnknownReason::MissingProvisionedIops
        ))
    );
    let mut missing_throughput = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&inclusion_evidence),
        &region,
    );
    missing_throughput.provisioned_throughput = None;
    assert_eq!(
        price_storage(&index, missing_throughput).map(|_| ()),
        Err(StoragePricingError::Unknown(
            StorageUnknownReason::MissingProvisionedThroughput
        ))
    );
    let mut wrong_dimension = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&inclusion_evidence),
        &region,
    );
    wrong_dimension.provisioned_iops = Some(quantity(Unit::MonthlyThroughput, 30_000_000_000_000));
    let wrong_dimensions = [
        ("regionCode", REGION),
        ("servicecode", SERVICE),
        (CUR_USAGE_TYPE_ATTRIBUTE, "EBS:VolumeP-IOPS.io2"),
        (VOLUME_API_NAME_ATTRIBUTE, "gp3"),
    ];
    wrong_dimension.iops_dimensions = &wrong_dimensions;
    assert_eq!(
        price_storage(&index, wrong_dimension).map(|_| ()),
        Err(StoragePricingError::InvalidEvidence)
    );
    wrong_dimension.iops_dimensions = &IOPS_DIMENSIONS;
    assert_eq!(
        price_storage(&index, wrong_dimension).map(|_| ()),
        Err(StoragePricingError::Arithmetic(PriceError::UnitMismatch))
    );
}

#[test]
fn cur2_storage_estimate_accepts_positive_subsecond_interval() {
    let index = index(true);
    let region = Region::parse(REGION).expect("test region is valid");
    let inclusion_evidence = evidence(&index);
    let mapping = storage_mapping(&inclusion_evidence);
    let subsecond_end = cur2_row("2026-01-15T00:00:00Z", "2026-01-15T00:00:00.500Z", "500");
    let observed = adapt_cur2_row(&subsecond_end).expect("subsecond usage interval is valid");
    let request = query(None, Some(&inclusion_evidence), &region);
    let priced = estimate_cur2_storage(&observed, &index, request, mapping)
        .expect("positive subsecond usage interval prices");
    assert_eq!(
        priced.observed_actual().usage_amount().scaled_units(),
        5_000_000_000_000
    );
    assert_eq!(
        priced.estimate().total(),
        Money::new(615_000_000_000, Currency::USD)
    );
}

#[test]
fn cur2_storage_price_uses_validated_actual_usage_and_rejects_bad_intervals() {
    let index = index(true);
    let region = Region::parse(REGION).expect("test region is valid");
    let inclusion_evidence = evidence(&index);
    let mapping = storage_mapping(&inclusion_evidence);
    let good = cur2_row("2026-01-15T00:00:00Z", "2026-02-15T00:00:00Z", "500");
    let observed = adapt_cur2_row(&good).expect("storage CUR row is valid");
    let request = query(None, Some(&inclusion_evidence), &region);
    let priced = estimate_cur2_storage(&observed, &index, request, mapping)
        .expect("CUR quantity and SKU-bound rates price together");
    assert_eq!(
        priced.observed_actual().usage_amount().scaled_units(),
        5_000_000_000_000
    );
    assert_eq!(
        priced.estimate().total(),
        Money::new(615_000_000_000, Currency::USD)
    );

    let invalid_interval = cur2_row("2026-01-15T00:00:00Z", "2026-01-14T00:00:00Z", "500");
    assert_eq!(
        adapt_cur2_row(&invalid_interval),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 91,
            field: RequiredField::UsageEnd,
        }),
    );
    let recovered = estimate_cur2_storage(&observed, &index, request, mapping)
        .expect("valid CUR source recovers after an invalid row");
    assert_eq!(
        recovered.estimate().total(),
        Money::new(615_000_000_000, Currency::USD)
    );
}

#[test]
fn storage_at_or_below_included_capacity_is_zero_without_erasing_capacity_charge() {
    let index = index(true);
    let region = Region::parse(REGION).expect("test region is valid");
    let evidence = evidence(&index);
    let mut exact = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&evidence),
        &region,
    );
    exact.provisioned_iops = Some(quantity(Unit::MonthlyIOPS, 30_000_000_000_000));
    exact.provisioned_throughput = Some(quantity(Unit::MonthlyThroughput, 1_250_000_000_000));
    let priced = price_storage(&index, exact).expect("included quantities remain valid");
    assert_eq!(priced.excess_iops().total(), Money::new(0, Currency::USD));
    assert_eq!(
        priced.excess_throughput().total(),
        Money::new(0, Currency::USD)
    );
    assert_eq!(
        priced.capacity().total(),
        Money::new(500_000_000_000, Currency::USD)
    );
    let below = excess_units(29_999_999_999_999, 30_000_000_000_000);
    assert_eq!(below, Some(0));
    assert_eq!(excess_units(0, 0), Some(0));
    assert_eq!(excess_units(i128::MAX, 0), Some(i128::MAX));
    assert_eq!(excess_units(-1, 0), None);
    assert_eq!(excess_units(0, -1), None);
}

#[test]
fn storage_arithmetic_handles_adjacent_and_maximum_inclusion_boundaries() {
    assert_eq!(excess_units(i128::MAX, 0), Some(i128::MAX));
    assert_eq!(excess_units(i128::MAX, i128::MAX - 1), Some(1));
    assert_eq!(excess_units(i128::MAX - 1, i128::MAX), Some(0));
    assert_eq!(excess_units(i128::MIN, 0), None);
    assert_eq!(excess_units(0, i128::MIN), None);
}

#[test]
fn storage_charges_the_first_excess_tick_for_each_dimension() {
    let index = index(true);
    let region = Region::parse(REGION).expect("test region is valid");
    let inclusion_evidence = evidence(&index);
    let mut request = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&inclusion_evidence),
        &region,
    );
    request.provisioned_iops = Some(quantity(Unit::MonthlyIOPS, 30_010_000_000_000));
    request.provisioned_throughput = Some(quantity(Unit::MonthlyThroughput, 1_260_000_000_000));
    let priced = price_storage(&index, request).expect("both dimensions extend by one unit");
    assert_eq!(
        priced.excess_iops().total(),
        Money::new(50_000_000, Currency::USD)
    );
    assert_eq!(
        priced.excess_throughput().total(),
        Money::new(200_000_000, Currency::USD)
    );
    assert_eq!(
        priced.capacity().total(),
        Money::new(500_000_000_000, Currency::USD)
    );
}

#[test]
fn storage_rejects_capacity_unit_mismatch_and_wrong_region_without_fallback() {
    let index = index(true);
    let region = Region::parse(REGION).expect("test region is valid");
    let evidence = evidence(&index);
    let mut wrong_iops_unit = query(
        Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
        Some(&evidence),
        &region,
    );
    wrong_iops_unit.provisioned_iops = Some(quantity(Unit::MonthlyThroughput, 5_000_000_000_000));
    assert_eq!(
        price_storage(&index, wrong_iops_unit).map(|_| ()),
        Err(StoragePricingError::Arithmetic(PriceError::UnitMismatch))
    );
    assert_eq!(
        price_storage(
            &index,
            query(
                Some(quantity(Unit::Hours, 5_000_000_000_000)),
                Some(&evidence),
                &region
            ),
        )
        .map(|_| ()),
        Err(StoragePricingError::Arithmetic(PriceError::UnitMismatch))
    );
    let wrong_region = Region::parse("us-east-2").expect("second test region is valid");
    assert_eq!(
        price_storage(
            &index,
            query(
                Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
                Some(&evidence),
                &wrong_region
            ),
        )
        .map(|_| ()),
        Err(StoragePricingError::Selection(
            inventory_assessment::prices::rate::RateResolveError::RegionMismatch
        ))
    );
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 128, rng_seed: proptest::test_runner::RngSeed::Fixed(0xA1_0505), ..ProptestConfig::default() })]

    #[test]
    fn excess_iops_arithmetic_obeys_inclusion_boundary(provisioned in 0u64..1_000_001, included in 0u64..1_000_001) {
        let expected = match provisioned.checked_sub(included) {
            Some(excess) => excess,
            None => 0,
        };
        prop_assert_eq!(excess_units(i128::from(provisioned), i128::from(included)), Some(i128::from(expected)));
    }

    #[test]
    fn excess_matches_exact_inclusion_and_one_tick_adjacent_to_i128_limit(included in 0i128..=i128::MAX - 1) {
        prop_assert_eq!(excess_units(included, included), Some(0));
        prop_assert_eq!(
            included.checked_add(1).and_then(|above| excess_units(above, included)),
            Some(1),
        );
        let below = match included.checked_sub(1) {
            Some(value) => excess_units(value, included),
            None => Some(0),
        };
        prop_assert_eq!(below, Some(0));
    }

    #[test]
    fn excess_iops_and_throughput_decisions_keep_their_units_separate(
        iops in 0u64..3011,
        throughput in 0u64..136,
    ) {
        let index = index(true);
        let region = Region::parse(REGION).expect("test region is valid");
        let evidence = evidence(&index);
        let mut request = query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&evidence),
            &region,
        );
        request.provisioned_iops = Some(quantity(Unit::MonthlyIOPS, i128::from(iops) * 10_000_000_000));
        request.provisioned_throughput = Some(quantity(
            Unit::MonthlyThroughput,
            i128::from(throughput) * 10_000_000_000,
        ));
        let priced = price_storage(&index, request).expect("bounded quantities fit the indexed rates");
        let expected_iops = if iops > 3000 { i128::from(iops - 3000) } else { 0 };
        let expected_throughput = if throughput > 125 {
            i128::from(throughput - 125)
        } else {
            0
        };
        let inner_expected_iops = expected_iops * 50_000_000;
        let inner_expected_throughput = expected_throughput * 200_000_000;
        prop_assert_eq!(priced.excess_iops().total(), Money::new(inner_expected_iops, Currency::USD));
        prop_assert_eq!(priced.excess_throughput().total(), Money::new(inner_expected_throughput, Currency::USD));
        prop_assert_eq!(priced.capacity().total(), Money::new(500_000_000_000, Currency::USD));
        prop_assert_eq!(priced.total(), Money::new(
            500_000_000_000 + inner_expected_iops + inner_expected_throughput,
            Currency::USD,
        ));
    }

    #[test]
    fn storage_consumer_prices_capacity_even_when_no_iops_are_excess(provisioned in 0u64..3_001) {
        let index = index(true);
        let region = Region::parse(REGION).expect("test region is valid");
        let evidence = evidence(&index);
        let mut request = query(Some(quantity(Unit::GBMonth, 5_000_000_000_000)), Some(&evidence), &region);
        request.provisioned_iops = Some(quantity(Unit::MonthlyIOPS,
            i128::from(provisioned) * 10_000_000_000));
        request.provisioned_throughput = Some(quantity(Unit::MonthlyThroughput,
            1_250_000_000_000));
        let priced = price_storage(&index, request).expect("all generated usage remains valid");
        prop_assert_eq!(priced.excess_iops().total(), Money::new(0, Currency::USD));
        prop_assert_eq!(priced.excess_throughput().total(), Money::new(0, Currency::USD));
        prop_assert_eq!(priced.capacity().total(), Money::new(500_000_000_000, Currency::USD));
        prop_assert_eq!(priced.total(), Money::new(500_000_000_000, Currency::USD));
    }
}

#[test]
fn storage_capacity_ignores_tiers_from_another_unit_family() {
    let index = tiered_capacity_index_with_foreign_unit(true);
    let region = Region::parse(REGION).expect("test region is valid");
    let inclusion_evidence = evidence(&index);
    let priced = price_storage(
        &index,
        query(
            Some(quantity(Unit::GBMonth, 5_000_000_000_000)),
            Some(&inclusion_evidence),
            &region,
        ),
    )
    .expect("an hourly sibling must not enter a GB-month schedule");

    assert_eq!(
        priced.capacity().total(),
        Money::new(998_000_000_000, Currency::USD)
    );
    assert_eq!(priced.total(), Money::new(1_113_000_000_000, Currency::USD));
}
