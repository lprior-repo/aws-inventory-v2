use inventory_assessment::finance::cur2_adapter::{Cur2ExportRow, adapt_cur2_row};
use inventory_assessment::finance::usage_estimate::{
    BillingUsageIdentity, Cur2UsageEstimateError, RateSelection, UsageRateDefinition,
    UsageRateMapping, estimate_cur2_usage_tiered,
};
use inventory_assessment::prices::p01::{Currency, Money, Unit, UsageQuantity, parse_decimal};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p03::TieredPriceError;
use inventory_assessment::prices::quote::{
    ItemPricingError, ItemRateQuery, RateCandidate, price_item_tiered_quantity,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, json};

const SKU: &str = "AIP03-SKU";
const REGION: &str = "us-east-1";
const SERVICE: &str = "AIP03Service";
const CUR_SERVICE: &str = "AIP03 CUR";
const FIRST_CODE: &str = "AIP03-SKU.TERM1.SharedRate";
const USAGE_START: &str = "2026-02-01T00:00:00Z";
const ITEM_DIMENSIONS: [(&str, &str); 2] = [("regionCode", REGION), ("servicecode", SERVICE)];
const TERM_ATTRIBUTES: [(&str, &str); 1] = [("purchaseOption", "Standard")];
const APPLICABLE_TO: [&str; 0] = [];

fn cur_hours_item_index(
    first_prices: serde_json::Value,
    second_prices: Option<serde_json::Value>,
) -> PriceIndex {
    let mut terms = Map::new();
    let mut tiers = vec![("TERM1", "0", "100", first_prices)];
    if let Some(prices) = second_prices {
        tiers.push(("TERM2", "100", "Inf", prices));
    }
    for (term_code, begin, end, prices) in tiers {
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
                    "description": "CUR hourly tier",
                    "unit": "hours",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": prices
                }}
            }),
        );
    }
    let bytes = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "regionCode": REGION,
            "servicecode": SERVICE
        }}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))
    .expect("CUR offer serializes");
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &bytes,
    )
    .expect("CUR offer indexes")
}

fn hours(value: &str) -> UsageQuantity {
    UsageQuantity::new(
        Unit::Hours,
        parse_decimal(value).expect("fixture quantity is exact"),
    )
    .expect("hour quantity is nonnegative")
}

fn consumer_total(index: &PriceIndex, currency: Currency) -> Result<Money, Cur2UsageEstimateError> {
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidates = [RateCandidate {
        sku: SKU,
        dimension_code: FIRST_CODE,
    }];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE,
        dimensions: &ITEM_DIMENSIONS,
        candidates: &candidates,
        term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO,
        term_type: "OnDemand",
        currency,
        at: PriceInstant::parse(USAGE_START).expect("usage start is valid"),
        tier: 0,
    };
    let mapping = UsageRateMapping::from_billing_catalog(
        BillingUsageIdentity {
            partition: Partition::Aws,
            cur_service: CUR_SERVICE,
            price_service_code: SERVICE,
        },
        UsageRateDefinition {
            usage: "Hours",
            unit: Unit::Hours,
            candidates: &candidates,
        },
        RateSelection {
            dimensions: &ITEM_DIMENSIONS,
            term_attributes: &TERM_ATTRIBUTES,
            applicable_to: &APPLICABLE_TO,
            term_type: "OnDemand",
            tier: 0,
        },
    );
    let currency_code = if currency == Currency::USD {
        "USD"
    } else if currency == Currency::EUR {
        "EUR"
    } else {
        panic!("unsupported fixture currency")
    };
    let row = Cur2ExportRow {
        row_number: 47,
        line_item_type: Some("Usage"),
        reservation_arn: None,
        bill_billing_period_start_date: Some(USAGE_START),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some(REGION),
        service: Some(CUR_SERVICE),
        usage: Some("Hours"),
        usage_start: Some(USAGE_START),
        usage_end: Some("2026-02-01T01:00:00Z"),
        usage_amount: Some("150"),
        amount: Some("1.25"),
        currency: Some(currency_code),
        resource_id: None,
        bedrock_model: None,
    };
    let observed = adapt_cur2_row(&row).expect("CUR hourly usage adapts");
    estimate_cur2_usage_tiered(&observed, index, query, mapping)
        .map(|estimate| estimate.offer_estimate().priced().total())
}

#[test]
fn cur_mixed_currency_transitions_fail_while_parallel_schedules_price_with_lowercase_hours() {
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidates = [RateCandidate {
        sku: SKU,
        dimension_code: FIRST_CODE,
    }];
    let query = |currency: Currency| ItemRateQuery {
        partition: Partition::Aws,
        region: &region,
        service_code: SERVICE,
        dimensions: &ITEM_DIMENSIONS,
        candidates: &candidates,
        term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO,
        term_type: "OnDemand",
        currency,
        at: PriceInstant::parse(USAGE_START).expect("usage start is valid"),
        tier: 0,
    };

    let mixed = cur_hours_item_index(
        json!({"USD": "0.001", "EUR": "0.0009"}),
        Some(json!({"EUR": "0.0005"})),
    );
    assert_eq!(
        price_item_tiered_quantity(&mixed, query(Currency::USD), hours("150")).map(|_| ()),
        Err(ItemPricingError::Tiered(TieredPriceError::MixedCurrencies)),
    );
    assert_eq!(
        consumer_total(&mixed, Currency::USD).err(),
        Some(Cur2UsageEstimateError::Pricing(ItemPricingError::Tiered(
            TieredPriceError::MixedCurrencies,
        ))),
    );
    assert_eq!(
        price_item_tiered_quantity(&mixed, query(Currency::EUR), hours("150")).map(|_| ()),
        Err(ItemPricingError::Tiered(TieredPriceError::MixedCurrencies)),
    );
    assert_eq!(
        consumer_total(&mixed, Currency::EUR).err(),
        Some(Cur2UsageEstimateError::Pricing(ItemPricingError::Tiered(
            TieredPriceError::MixedCurrencies,
        ))),
    );

    let missing = cur_hours_item_index(json!({"USD": "0.001", "EUR": "0.0009"}), None);
    assert_eq!(
        price_item_tiered_quantity(&missing, query(Currency::USD), hours("150")).map(|_| ()),
        Err(ItemPricingError::Tiered(TieredPriceError::NoApplicableTier)),
    );
    assert_eq!(
        consumer_total(&missing, Currency::USD).err(),
        Some(Cur2UsageEstimateError::Pricing(ItemPricingError::Tiered(
            TieredPriceError::NoApplicableTier,
        ))),
    );

    let parallel = cur_hours_item_index(
        json!({"USD": "0.001", "EUR": "0.0009"}),
        Some(json!({"USD": "0.0005", "EUR": "0.0004"})),
    );
    let usd = price_item_tiered_quantity(&parallel, query(Currency::USD), hours("150"))
        .expect("parallel USD schedule prices with lowercase hours");
    assert_eq!(
        usd.priced().total(),
        Money::new(1_250_000_000, Currency::USD)
    );
    let eur = price_item_tiered_quantity(&parallel, query(Currency::EUR), hours("150"))
        .expect("parallel EUR schedule prices with lowercase hours");
    assert_eq!(
        eur.priced().total(),
        Money::new(1_100_000_000, Currency::EUR)
    );
    assert_eq!(
        consumer_total(&parallel, Currency::USD).expect("CUR USD consumer recovers"),
        Money::new(1_250_000_000, Currency::USD)
    );
    assert_eq!(
        consumer_total(&parallel, Currency::EUR).expect("CUR EUR consumer recovers"),
        Money::new(1_100_000_000, Currency::EUR)
    );
}
