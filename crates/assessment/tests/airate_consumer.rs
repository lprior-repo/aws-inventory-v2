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
    Cur2AdapterError, Cur2ExportRow, Cur2Line, RequiredField, adapt_cur2_row,
};
use inventory_assessment::finance::usage_estimate::{
    BillingUsageIdentity, Cur2UsageEstimateError, RateSelection, UsageRateDefinition,
    UsageRateMapping, estimate_cur2_usage, estimate_cur2_usage_tiered,
};
use inventory_assessment::prices::p01::{Currency, Money, PriceDate, Unit};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::p03::TieredPriceError;
use inventory_assessment::prices::quote::{
    ItemPricingError, ItemRateError, RateCandidate, UnpricedReason,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

const REGION: &str = "us-east-1";
const CUR_SERVICE: &str = "AWS Lambda";
const SERVICE: &str = "AWSLambda";
const OTHER_SERVICE: &str = "AWSComputeOptimizer";
const SKU: &str = "USAGE-ESTIMATE-SKU";
const OTHER_SKU: &str = "USAGE-ESTIMATE-OTHER-SKU";
const EARLY_CODE: &str = "EARLY";
const LATE_CODE: &str = "LATE";
const ALT_CODE: &str = "ALT";
const EARLY_DIMENSION: &str = "USAGE-ESTIMATE-SKU.EARLY.SharedRate";
const LATE_DIMENSION: &str = "USAGE-ESTIMATE-SKU.LATE.SharedRate";
const ALT_DIMENSION: &str = "USAGE-ESTIMATE-SKU.ALT.SharedRate";
const OTHER_DIMENSION: &str = "USAGE-ESTIMATE-OTHER-SKU.EARLY.SharedRate";
const LOWER_TIER_DIMENSION: &str = "USAGE-ESTIMATE-SKU.TERM-A.SharedRate";
const EARLY_LOWER_DIMENSION: &str = "USAGE-ESTIMATE-SKU.TIER-EARLY-LOW.SharedRate";
const LATE_LOWER_DIMENSION: &str = "USAGE-ESTIMATE-SKU.TIER-LATE-LOW.SharedRate";
#[path = "../test_support/tests_mqr_support.rs"]
mod tests_mqr_support;
use tests_mqr_support::{APPLICABLE_TO, DIMENSIONS, TERM_ATTRIBUTES, query};
const BEFORE_CUTOVER: &str = "2026-01-01T11:59:59Z";
const USAGE_SOURCE: &str = "2026-01-01T12:00:00Z";

type FixtureRate<'a> = (&'a str, &'a str, &'a str);

fn offer_bytes(rates: &[FixtureRate<'_>]) -> Vec<u8> {
    let mut sku_terms = Map::new();
    for (code, effective, amount) in rates {
        let term_key = format!("{SKU}.{code}");
        let dimension_code = format!("{term_key}.SharedRate");
        sku_terms.insert(
            term_key.clone(),
            json!({
                "sku": SKU,
                "offerTermCode": code,
                "effectiveDate": effective,
                "termAttributes": {"operation": "", "purchaseOption": "Standard"},
                "priceDimensions": {
                    (dimension_code.clone()): {
                        "rateCode": dimension_code,
                        "description": "request usage",
                        "unit": "Requests",
                        "beginRange": "0",
                        "endRange": "Inf",
                        "appliesTo": [],
                        "pricePerUnit": {"USD": amount}
                    }
                }
            }),
        );
    }
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {
            (SKU): {
                "sku": SKU,
                "attributes": {"location": "US East (N. Virginia)", "regionCode": REGION, "servicecode": SERVICE}
            }
        },
        "terms": {"OnDemand": {(SKU): Value::Object(sku_terms)}}
    }))
    .expect("offer fixture serializes")
}

fn index(rates: &[FixtureRate<'_>]) -> (PriceIndex, Vec<u8>) {
    let source = offer_bytes(rates);
    index_from_source(source)
}

fn index_from_source(source: Vec<u8>) -> (PriceIndex, Vec<u8>) {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("region fixture is valid"),
        &source,
    )
    .expect("offer fixture ingests");
    (index, source)
}

fn tiered_index(upper_unit: &str) -> (PriceIndex, Vec<u8>) {
    tiered_index_with_upper(upper_unit, true)
}

fn tiered_index_with_upper(upper_unit: &str, include_upper: bool) -> (PriceIndex, Vec<u8>) {
    let mut terms = Map::new();
    for (code, begin, end, amount, unit) in [
        ("TERM-A", "0", "100", "0.001", "Requests"),
        ("TERM-B", "100", "Inf", "0.0005", upper_unit),
    ] {
        if code == "TERM-B" && !include_upper {
            continue;
        }
        let term_key = format!("{SKU}.{code}");
        let dimension_code = format!("{term_key}.SharedRate");
        terms.insert(
            term_key.clone(),
            json!({
                "sku": SKU,
                "offerTermCode": code,
                "effectiveDate": "2026-01-01T00:00:00Z",
                "termAttributes": {"operation": "", "purchaseOption": "Standard"},
                "priceDimensions": {(dimension_code.clone()): {
                    "rateCode": dimension_code,
                    "description": "progressive request usage",
                    "unit": unit,
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    let source = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "location": "US East (N. Virginia)",
            "regionCode": REGION,
            "servicecode": SERVICE
        }}},
        "terms": {"OnDemand": {(SKU): Value::Object(terms)}}
    }))
    .expect("tiered offer fixture serializes");
    index_from_source(source)
}

fn tiered_cutover_index(include_early_upper: bool) -> (PriceIndex, Vec<u8>) {
    let mut terms = Map::new();
    for (code, effective, begin, end, amount) in [
        (
            "TIER-EARLY-LOW",
            "2026-01-01T00:00:00Z",
            "0",
            "100",
            "0.001",
        ),
        (
            "TIER-EARLY-HIGH",
            "2026-01-01T00:00:00Z",
            "100",
            "Inf",
            "0.0005",
        ),
        ("TIER-LATE-LOW", "2026-01-01T12:00:00Z", "0", "100", "0.002"),
        (
            "TIER-LATE-HIGH",
            "2026-01-01T12:00:00Z",
            "100",
            "Inf",
            "0.001",
        ),
    ] {
        if code == "TIER-EARLY-HIGH" && !include_early_upper {
            continue;
        }
        let term_key = format!("{SKU}.{code}");
        let dimension_code = format!("{term_key}.SharedRate");
        terms.insert(
            term_key,
            json!({
                "sku": SKU,
                "offerTermCode": code,
                "effectiveDate": effective,
                "termAttributes": {"operation": "", "purchaseOption": "Standard"},
                "priceDimensions": {(dimension_code.clone()): {
                    "rateCode": dimension_code,
                    "description": "progressive request usage at date cutover",
                    "unit": "Requests",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {"USD": amount}
                }}
            }),
        );
    }
    let source = serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T00:00:00Z",
        "products": {(SKU): {"sku": SKU, "attributes": {
            "location": "US East (N. Virginia)",
            "regionCode": REGION,
            "servicecode": SERVICE
        }}},
        "terms": {"OnDemand": {(SKU): Value::Object(terms)}}
    }))
    .expect("tiered cutover offer serializes");
    index_from_source(source)
}

fn observed_line(
    actual: &'static str,
    start: &'static str,
    end: &'static str,
) -> Cur2Line<'static> {
    observed_line_type("Usage", actual, start, end)
}

fn progressive_line(start: &'static str, end: &'static str) -> Cur2Line<'static> {
    let mut row = observed_row("Usage", "0.125", start, end);
    row.usage_amount = Some("150");
    adapt_cur2_row(&row).expect("progressive CUR usage fixture adapts")
}

fn observed_line_type(
    line_item_type: &'static str,
    actual: &'static str,
    start: &'static str,
    end: &'static str,
) -> Cur2Line<'static> {
    adapt_cur2_row(&observed_row(line_item_type, actual, start, end))
        .expect("CUR2 observed usage fixture adapts")
}

fn observed_row(
    line_item_type: &'static str,
    actual: &'static str,
    start: &'static str,
    end: &'static str,
) -> Cur2ExportRow<'static> {
    Cur2ExportRow {
        row_number: 47,
        line_item_type: Some(line_item_type),
        reservation_arn: None,
        bill_billing_period_start_date: Some("2026-01-01T00:00:00Z"),
        payer_account: Some("123456789012"),
        usage_account: Some("123456789012"),
        region: Some(REGION),
        service: Some(CUR_SERVICE),
        usage: Some("Requests"),
        usage_start: Some(start),
        usage_end: Some(end),
        usage_amount: Some("2"),
        amount: Some(actual),
        currency: Some("USD"),
        resource_id: None,
        bedrock_model: None,
    }
}

fn instant(value: &str) -> PriceInstant {
    PriceInstant::parse(value).expect("price instant fixture is valid")
}

fn mapping<'a>(candidates: &'a [RateCandidate<'a>]) -> UsageRateMapping<'a> {
    mapping_for(candidates, &APPLICABLE_TO)
}

fn mapping_for<'a>(
    candidates: &'a [RateCandidate<'a>],
    applicable_to: &'a [&'a str],
) -> UsageRateMapping<'a> {
    UsageRateMapping::from_billing_catalog(
        BillingUsageIdentity {
            partition: Partition::Aws,
            cur_service: "AWS Lambda",
            price_service_code: SERVICE,
        },
        UsageRateDefinition {
            usage: "Requests",
            unit: Unit::Requests,
            candidates,
        },
        RateSelection {
            dimensions: &DIMENSIONS,
            term_attributes: &TERM_ATTRIBUTES,
            applicable_to,
            term_type: "OnDemand",
            tier: 0,
        },
    )
}

fn multi_sku_index() -> (PriceIndex, Vec<u8>) {
    let mut source = serde_json::from_slice::<Value>(&offer_bytes(&[(
        EARLY_CODE,
        "2026-01-01T00:00:00Z",
        "0.10",
    )]))
    .expect("single-SKU offer fixture parses");
    let original = source["terms"]["OnDemand"][SKU][&format!("{SKU}.{EARLY_CODE}")].clone();
    let original_dimension =
        original["priceDimensions"][&format!("{SKU}.{EARLY_CODE}.SharedRate")].clone();
    let other_dimension_key = format!("{OTHER_SKU}.{EARLY_CODE}.SharedRate");
    let mut other_dimension = original_dimension;
    other_dimension["rateCode"] = json!(OTHER_DIMENSION);
    let mut other_term = original;
    other_term["sku"] = json!(OTHER_SKU);
    other_term["priceDimensions"] = json!({(other_dimension_key): other_dimension});
    source["products"][OTHER_SKU] = source["products"][SKU].clone();
    source["products"][OTHER_SKU]["sku"] = json!(OTHER_SKU);
    source["terms"]["OnDemand"][OTHER_SKU] = json!({
        (format!("{OTHER_SKU}.{EARLY_CODE}")): other_term
    });
    index_from_source(serde_json::to_vec(&source).expect("multi-SKU offer fixture serializes"))
}

fn cutover_index() -> (PriceIndex, Vec<u8>) {
    let rates = [
        (EARLY_CODE, "2026-01-01T00:00:00Z", "0.10"),
        (LATE_CODE, "2026-01-01T12:00:00Z", "0.20"),
        (ALT_CODE, "2026-01-01T12:00:00Z", "0.25"),
    ];
    let mut source =
        serde_json::from_slice::<Value>(&offer_bytes(&rates)).expect("fixture offer bytes parse");
    let term_key = format!("{SKU}.{ALT_CODE}");
    let dimension_key = format!("{term_key}.SharedRate");
    source["terms"]["OnDemand"][SKU][&term_key]["priceDimensions"][&dimension_key]["appliesTo"] =
        json!(["Windows"]);
    let inner_source = serde_json::to_vec(&source).expect("fixture offer serializes");
    index_from_source(inner_source)
}

#[test]
fn cur_usage_estimate_prices_progressive_tiers_through_consumer_and_recovers_after_unit_mismatch() {
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidates = [RateCandidate {
        sku: SKU,
        dimension_code: LOWER_TIER_DIMENSION,
    }];
    let query = query(&region, &candidates, instant(USAGE_SOURCE));
    let mapping = mapping(&candidates);
    let mut row = observed_row("Usage", "0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    row.usage_amount = Some("150");
    let observed = adapt_cur2_row(&row).expect("progressive CUR usage fixture adapts");

    let (index, source) = tiered_index("Requests");
    let estimate = estimate_cur2_usage_tiered(&observed, &index, query, mapping)
        .expect("compatible progressive tiers price through the CUR consumer");
    let priced = estimate.offer_estimate().priced();
    assert_eq!(
        estimate.observed_actual().usage_amount().scaled_units(),
        1_500_000_000_000
    );
    assert_eq!(
        estimate.observed_actual().amount(),
        Money::new(1_700_000_000, Currency::USD)
    );
    assert_eq!(
        estimate
            .offer_estimate()
            .selected()
            .candidate()
            .dimension_code,
        LOWER_TIER_DIMENSION
    );
    assert_eq!(priced.total(), Money::new(1_250_000_000, Currency::USD));
    assert_eq!(priced.charges().len(), 2);
    assert_eq!(priced.charges()[0].rate().offer_term_code(), "TERM-A");
    assert_eq!(priced.charges()[1].rate().offer_term_code(), "TERM-B");
    assert!(std::ptr::eq(estimate.offer_estimate().source(), &index));
    assert!(std::ptr::eq(priced.source(), &index));
    let observed_amount_before_rejection = estimate.observed_actual().amount();
    let observed_usage_before_rejection = estimate.observed_actual().usage_amount();

    let (incompatible, _) = tiered_index("Hrs");
    assert_eq!(
        estimate_cur2_usage_tiered(&observed, &incompatible, query, mapping).err(),
        Some(Cur2UsageEstimateError::Pricing(ItemPricingError::Tiered(
            TieredPriceError::UnitMismatch,
        ))),
    );
    assert_eq!(observed.amount(), observed_amount_before_rejection);
    assert_eq!(observed.usage_amount(), observed_usage_before_rejection);

    let replay = estimate_cur2_usage_tiered(&observed, &index, query, mapping)
        .expect("valid progressive quote recovers after unit mismatch");
    assert_eq!(
        replay.observed_actual().amount(),
        Money::new(1_700_000_000, Currency::USD)
    );
    assert_eq!(
        replay.observed_actual().usage_amount().scaled_units(),
        1_500_000_000_000
    );
    assert_eq!(
        replay.offer_estimate().priced().total(),
        Money::new(1_250_000_000, Currency::USD)
    );
    assert_eq!(replay.offer_estimate().priced().charges().len(), 2);
    assert_eq!(
        replay
            .offer_estimate()
            .selected()
            .candidate()
            .dimension_code,
        LOWER_TIER_DIMENSION
    );
    assert!(std::ptr::eq(replay.offer_estimate().source(), &index));
    assert!(std::ptr::eq(
        replay.offer_estimate().priced().source(),
        &index
    ));
    let expected_digest: [u8; 32] = Sha256::digest(&source).into();
    assert_eq!(index.source_sha256(), &expected_digest);
}

#[test]
fn cur_usage_estimate_prices_tiered_usage_across_exact_cutover_and_rejects_incomplete_schedule() {
    let (index, _) = tiered_cutover_index(true);
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidates = [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_LOWER_DIMENSION,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: LATE_LOWER_DIMENSION,
        },
    ];
    let mapping = mapping(&candidates);

    let ending_at_cutover = progressive_line("2026-01-01T11:00:00Z", "2026-01-01T12:00:00Z");
    let before_query = query(&region, &candidates, instant("2026-01-01T11:00:00Z"));
    let before = estimate_cur2_usage_tiered(&ending_at_cutover, &index, before_query, mapping)
        .expect("usage ending at cutover uses the complete prior tier schedule");
    assert_eq!(
        before.offer_estimate().priced().total(),
        Money::new(1_250_000_000, Currency::USD)
    );
    assert_eq!(
        before.offer_estimate().priced().charges()[0]
            .rate()
            .offer_term_code(),
        "TIER-EARLY-LOW"
    );
    assert_eq!(
        before.offer_estimate().priced().charges()[1]
            .rate()
            .offer_term_code(),
        "TIER-EARLY-HIGH"
    );
    assert!(
        before
            .offer_estimate()
            .priced()
            .charges()
            .iter()
            .all(|charge| {
                charge.rate().effective_interval().ends_at()
                    == Some(instant("2026-01-01T12:00:00Z"))
            })
    );

    let crossing = progressive_line("2026-01-01T11:59:59Z", "2026-01-01T12:00:01Z");
    let crossing_query = query(&region, &candidates, instant("2026-01-01T11:59:59Z"));
    assert_eq!(
        estimate_cur2_usage_tiered(&crossing, &index, crossing_query, mapping).err(),
        Some(Cur2UsageEstimateError::IntervalCrossesPriceChange),
    );

    let beginning_at_cutover = progressive_line("2026-01-01T12:00:00Z", "2026-01-01T13:00:00Z");
    let after_query = query(&region, &candidates, instant("2026-01-01T12:00:00Z"));
    let after = estimate_cur2_usage_tiered(&beginning_at_cutover, &index, after_query, mapping)
        .expect("usage starting at cutover uses the complete new tier schedule");
    assert_eq!(
        after.offer_estimate().priced().total(),
        Money::new(2_500_000_000, Currency::USD)
    );
    assert_eq!(
        after.offer_estimate().priced().charges()[0]
            .rate()
            .offer_term_code(),
        "TIER-LATE-LOW"
    );
    assert_eq!(
        after.offer_estimate().priced().charges()[1]
            .rate()
            .offer_term_code(),
        "TIER-LATE-HIGH"
    );
    assert!(
        after
            .offer_estimate()
            .priced()
            .charges()
            .iter()
            .all(|charge| {
                charge.rate().effective_interval().starts_at() == instant("2026-01-01T12:00:00Z")
            })
    );

    let (partial_index, _) = tiered_cutover_index(false);
    let partial_error =
        estimate_cur2_usage_tiered(&ending_at_cutover, &partial_index, before_query, mapping);
    assert_eq!(
        partial_error.err(),
        Some(Cur2UsageEstimateError::Pricing(ItemPricingError::Tiered(
            TieredPriceError::NoApplicableTier,
        ))),
    );
    let recovered = estimate_cur2_usage_tiered(&ending_at_cutover, &index, before_query, mapping)
        .expect("complete schedule recovers after incomplete schedule rejection");
    assert_eq!(
        recovered.offer_estimate().priced().total(),
        Money::new(1_250_000_000, Currency::USD)
    );
}

#[test]
fn cur_usage_estimate_rejects_mapping_candidate_start_currency_region_and_service() {
    let (index, _) = index(&[(EARLY_CODE, "2026-01-01T00:00:00Z", "0.10")]);
    let observed = observed_line("0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let valid = query(&region, &candidate, instant(USAGE_SOURCE));
    let other_candidate = [RateCandidate {
        sku: SKU,
        dimension_code: LATE_DIMENSION,
    }];
    assert_eq!(
        estimate_cur2_usage(
            &observed,
            &index,
            query(&region, &other_candidate, instant(USAGE_SOURCE)),
            mapping(&candidate)
        )
        .err(),
        Some(Cur2UsageEstimateError::CandidateMismatch)
    );
    assert_eq!(
        estimate_cur2_usage(
            &observed,
            &index,
            query(&region, &candidate, instant(BEFORE_CUTOVER)),
            mapping(&candidate)
        )
        .err(),
        Some(Cur2UsageEstimateError::UsageStartMismatch)
    );
    let mut wrong_currency = valid;
    wrong_currency.currency = Currency::EUR;
    assert_eq!(
        estimate_cur2_usage(&observed, &index, wrong_currency, mapping(&candidate)).err(),
        Some(Cur2UsageEstimateError::CurrencyMismatch)
    );
    let other_region = Region::parse("us-west-2").expect("alternate region is valid");
    assert_eq!(
        estimate_cur2_usage(
            &observed,
            &index,
            query(&other_region, &candidate, instant(USAGE_SOURCE)),
            mapping(&candidate)
        )
        .err(),
        Some(Cur2UsageEstimateError::RegionMismatch)
    );
    let mut wrong_service = valid;
    wrong_service.service_code = OTHER_SERVICE;
    assert_eq!(
        estimate_cur2_usage(&observed, &index, wrong_service, mapping(&candidate)).err(),
        Some(Cur2UsageEstimateError::ServiceMismatch)
    );
}

#[test]
fn cur_usage_estimate_rejects_non_usage_and_adapter_rejects_invalid_interval_end() {
    let (index, _) = index(&[(EARLY_CODE, "2026-01-01T00:00:00Z", "0.10")]);
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let valid = query(&region, &candidate, instant(USAGE_SOURCE));
    let non_usage = observed_line_type("Credit", "0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    assert_eq!(
        estimate_cur2_usage(&non_usage, &index, valid, mapping(&candidate)).err(),
        Some(Cur2UsageEstimateError::NotUsage),
    );

    let invalid_end = observed_row("Usage", "0.17", USAGE_SOURCE, "2026-01-01T13:00:00.1+00:00");
    assert_eq!(
        adapt_cur2_row(&invalid_end),
        Err(Cur2AdapterError::InvalidValue {
            row_number: 47,
            field: RequiredField::UsageEnd,
        }),
    );
}

#[test]
fn scalar_and_tiered_estimates_reject_empty_usage_intervals() {
    let (scalar_index, _) = index(&[(EARLY_CODE, "2026-01-01T00:00:00Z", "0.10")]);
    let (tier_index, _) = tiered_index("Requests");
    let region = Region::parse(REGION).expect("region fixture is valid");
    let scalar = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let tiered = [RateCandidate {
        sku: SKU,
        dimension_code: LOWER_TIER_DIMENSION,
    }];
    let scalar_query = query(&region, &scalar, instant(USAGE_SOURCE));
    let tiered_query = query(&region, &tiered, instant(USAGE_SOURCE));
    let mut scalar_line = observed_line("0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    let mut tiered_line = progressive_line(USAGE_SOURCE, "2026-01-01T13:00:00Z");
    for end in [USAGE_SOURCE, "2026-01-01T12:00:00.0Z"] {
        let empty = observed_line_type("Credit", "0.17", USAGE_SOURCE, end).interval;
        scalar_line.interval = empty;
        tiered_line.interval = empty;
        assert_eq!(
            estimate_cur2_usage(&scalar_line, &scalar_index, scalar_query, mapping(&scalar)).err(),
            Some(Cur2UsageEstimateError::InvalidUsageEnd)
        );
        assert_eq!(
            estimate_cur2_usage_tiered(&tiered_line, &tier_index, tiered_query, mapping(&tiered))
                .err(),
            Some(Cur2UsageEstimateError::InvalidUsageEnd)
        );
    }
    let positive = observed_line("0.17", USAGE_SOURCE, "2026-01-01T12:00:00.1Z").interval;
    scalar_line.interval = positive;
    tiered_line.interval = positive;
    assert!(
        estimate_cur2_usage(&scalar_line, &scalar_index, scalar_query, mapping(&scalar)).is_ok()
    );
    assert!(
        estimate_cur2_usage_tiered(&tiered_line, &tier_index, tiered_query, mapping(&tiered))
            .is_ok()
    );
}

#[test]
fn cur_usage_estimate_rejects_fractional_cutover_end() {
    let (index, _) = cutover_index();
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let before = query(&region, &candidate, instant(BEFORE_CUTOVER));
    let fractional_end = observed_line("0.17", BEFORE_CUTOVER, "2026-01-01T12:00:00.1Z");
    assert_eq!(
        estimate_cur2_usage(&fractional_end, &index, before, mapping(&candidate)).err(),
        Some(Cur2UsageEstimateError::IntervalCrossesPriceChange)
    );
}

#[test]
fn cur_usage_estimate_rejects_distinct_sku_ambiguity_then_recovers() {
    let (index, _) = multi_sku_index();
    let observed = observed_line("0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidates = [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_DIMENSION,
        },
        RateCandidate {
            sku: OTHER_SKU,
            dimension_code: OTHER_DIMENSION,
        },
    ];
    let all_candidates_query = query(&region, &candidates, instant(USAGE_SOURCE));
    assert_eq!(
        estimate_cur2_usage(
            &observed,
            &index,
            all_candidates_query,
            mapping(&candidates),
        )
        .err(),
        Some(Cur2UsageEstimateError::Pricing(
            ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::AmbiguousSku),)
        )),
    );
    let candidate = [candidates[0]];
    let recovered_query = query(&region, &candidate, instant(USAGE_SOURCE));
    let recovered = estimate_cur2_usage(&observed, &index, recovered_query, mapping(&candidate))
        .expect("single-SKU query recovers after ambiguity");
    assert_eq!(recovered.offer_estimate().selected().candidate().sku, SKU);
    assert_eq!(
        recovered.offer_estimate().priced().amount(),
        Money::new(2_000_000_000, Currency::USD)
    );
}

#[test]
fn cur_usage_estimate_rejects_cutover_crossing_but_prices_pre_cutover() {
    let (index, _) = cutover_index();
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let before_query = query(&region, &candidate, instant(BEFORE_CUTOVER));
    let before_line = observed_line("0.17", BEFORE_CUTOVER, USAGE_SOURCE);
    let estimate = estimate_cur2_usage(&before_line, &index, before_query, mapping(&candidate))
        .expect("usage before cutover uses the earlier rate");
    assert_eq!(
        estimate
            .offer_estimate()
            .selected()
            .rate()
            .offer_term_code(),
        EARLY_CODE
    );
    assert_eq!(
        estimate.offer_estimate().priced().amount(),
        Money::new(2_000_000_000, Currency::USD)
    );

    let crossing_line = observed_line("0.17", BEFORE_CUTOVER, "2026-01-01T12:00:01Z");
    assert_eq!(
        estimate_cur2_usage(&crossing_line, &index, before_query, mapping(&candidate)).err(),
        Some(Cur2UsageEstimateError::IntervalCrossesPriceChange),
    );
}

#[test]
fn cur_usage_estimate_preserves_actual_across_ambiguous_rejection_and_recovery() {
    let (index, source) = cutover_index();
    let observed = observed_line("0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    let actual = observed.amount();
    let region = Region::parse(REGION).expect("region fixture is valid");
    let before_candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let late_candidate = [RateCandidate {
        sku: SKU,
        dimension_code: LATE_DIMENSION,
    }];
    let both_candidates = [before_candidate[0], late_candidate[0]];
    let applicable_linux = ["Linux"];
    let mut valid = query(&region, &both_candidates, instant(USAGE_SOURCE));
    valid.applicable_to = &applicable_linux;
    let valid_mapping = mapping_for(&both_candidates, &applicable_linux);
    let estimate = estimate_cur2_usage(&observed, &index, valid, valid_mapping)
        .expect("mapped usage at cutover gets the later offer rate");
    assert_eq!(estimate.observed_actual().amount(), actual);
    assert_eq!(
        estimate.observed_actual().usage_amount().scaled_units(),
        20_000_000_000
    );
    assert_eq!(
        estimate.observed_actual().usage_interval().start(),
        USAGE_SOURCE
    );
    assert_eq!(
        estimate.observed_actual().usage_interval().end(),
        "2026-01-01T13:00:00Z"
    );
    assert_eq!(
        estimate.offer_estimate().priced().amount(),
        Money::new(4_000_000_000, Currency::USD)
    );
    assert_eq!(
        estimate
            .offer_estimate()
            .selected()
            .rate()
            .offer_term_code(),
        LATE_CODE
    );
    assert!(std::ptr::eq(estimate.offer_estimate().source(), &index));
    let expected_digest: [u8; 32] = Sha256::digest(&source).into();
    assert_eq!(
        estimate.offer_estimate().source().source_sha256(),
        &expected_digest
    );
    assert_eq!(
        estimate.offer_estimate().source().source_date(),
        PriceDate::parse("2026-03-01").expect("publication date is valid"),
    );
    assert_eq!(
        estimate.offer_estimate().source().publication_timestamp(),
        "2026-03-01T00:00:00Z"
    );

    let ambiguous = [
        RateCandidate {
            sku: SKU,
            dimension_code: LATE_DIMENSION,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: ALT_DIMENSION,
        },
    ];
    let applicable_to = ["Windows"];
    let mut adverse = query(&region, &ambiguous, instant(USAGE_SOURCE));
    adverse.applicable_to = &applicable_to;
    assert_eq!(
        estimate_cur2_usage(
            &observed,
            &index,
            adverse,
            mapping_for(&ambiguous, &applicable_to)
        )
        .err(),
        Some(Cur2UsageEstimateError::Pricing(
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::AmbiguousDimension
            ),)
        )),
    );
    let recovered = estimate_cur2_usage(&observed, &index, valid, valid_mapping)
        .expect("valid quote recovers after ambiguous candidate rejection");
    assert_eq!(
        recovered.offer_estimate().priced().amount(),
        Money::new(4_000_000_000, Currency::USD)
    );
    assert_eq!(
        recovered
            .offer_estimate()
            .selected()
            .rate()
            .offer_term_code(),
        LATE_CODE
    );
    assert_eq!(recovered.observed_actual().amount(), actual);
}

#[test]
fn cur_usage_estimate_switches_rate_after_cutover_and_rejects_stale_rate() {
    let (index, _) = cutover_index();
    let region = Region::parse(REGION).expect("region fixture is valid");
    let before_candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let late_candidate = [RateCandidate {
        sku: SKU,
        dimension_code: LATE_DIMENSION,
    }];
    let after_line = observed_line("0.17", "2026-01-01T12:00:01Z", "2026-01-01T12:01:00Z");
    let after_query = query(&region, &late_candidate, instant("2026-01-01T12:00:01Z"));
    let after_estimate =
        estimate_cur2_usage(&after_line, &index, after_query, mapping(&late_candidate))
            .expect("usage after cutover keeps the later rate");
    assert_eq!(
        after_estimate
            .offer_estimate()
            .selected()
            .rate()
            .offer_term_code(),
        LATE_CODE
    );
    assert_eq!(
        after_estimate.offer_estimate().priced().amount(),
        Money::new(4_000_000_000, Currency::USD)
    );

    let observed = observed_line("0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    let stale = query(&region, &before_candidate, instant(USAGE_SOURCE));
    assert_eq!(
        estimate_cur2_usage(&observed, &index, stale, mapping(&before_candidate)).err(),
        Some(Cur2UsageEstimateError::Pricing(
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::EffectiveDateAbsent
            ),)
        )),
    );
}

#[test]
fn cur_usage_estimate_rejects_mismatched_mapping_without_changing_observed_actual() {
    let (index, _) = index(&[(EARLY_CODE, "2026-01-01T00:00:00Z", "0.10")]);
    let observed = observed_line("0.17", USAGE_SOURCE, "2026-01-01T13:00:00Z");
    let actual = observed.amount();
    let region = Region::parse(REGION).expect("region fixture is valid");
    let candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let valid = query(&region, &candidate, instant(USAGE_SOURCE));
    assert_eq!(
        estimate_cur2_usage(
            &observed,
            &index,
            valid,
            UsageRateMapping::from_billing_catalog(
                BillingUsageIdentity {
                    partition: Partition::Aws,
                    cur_service: "AWS Lambda",
                    price_service_code: SERVICE,
                },
                UsageRateDefinition {
                    usage: "Requests",
                    unit: Unit::Hours,
                    candidates: &candidate,
                },
                RateSelection {
                    dimensions: &DIMENSIONS,
                    term_attributes: &TERM_ATTRIBUTES,
                    applicable_to: &APPLICABLE_TO,
                    term_type: "OnDemand",
                    tier: 0,
                },
            ),
        )
        .err(),
        Some(Cur2UsageEstimateError::Pricing(
            ItemPricingError::Selection(ItemRateError::UnitMismatch,)
        )),
    );
    assert_eq!(observed.amount(), actual);

    let fractional = observed_line("0.17", "2026-01-01T12:00:00.5Z", "2026-01-01T13:00:00Z");
    let fractional_query = query(&region, &candidate, instant(USAGE_SOURCE));
    assert_eq!(
        estimate_cur2_usage(&fractional, &index, fractional_query, mapping(&candidate)).err(),
        Some(Cur2UsageEstimateError::InvalidUsageStart),
    );
    assert_eq!(fractional.amount(), actual);

    let mut wrong_partition = valid;
    wrong_partition.partition = Partition::AwsCn;
    assert_eq!(
        estimate_cur2_usage(&observed, &index, wrong_partition, mapping(&candidate)).err(),
        Some(Cur2UsageEstimateError::PartitionMismatch),
    );
}
