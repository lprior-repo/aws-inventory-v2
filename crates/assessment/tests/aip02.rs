use inventory_assessment::prices::{
    p01::{Currency, PriceDate, PriceError},
    p02::{
        IndexedRate, MAX_OFFER_FILE_BYTES, MAX_RATES, OfferListError, PriceIndex, ingest_offer_file,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use serde_json::{Value, json};

const EARLY_DATE: &str = "2026-01-01";
const LATE_DATE: &str = "2026-02-01";
const EARLY_SCALED: i128 = 960_000_000;
const LATE_SCALED: i128 = 1_040_000_000;
const PRICE_SCALE: i128 = 10_000_000_000;
const PUBLICATION_DATE: &str = "2026-03-01T12:30:45Z";
const SKU: &str = "M5-LINUX-ONDEMAND";

fn document(early_amount: &str, late_amount: &str) -> Value {
    document_with_unit("Hrs", early_amount, late_amount)
}

fn document_with_unit(unit: &str, early_amount: &str, late_amount: &str) -> Value {
    let term = |code: &str, effective_date: &str, amount: &str| {
        let dimension_code = format!("{SKU}.{code}.m5.large-{unit}");
        json!({
            "sku": SKU,
            "offerTermCode": code,
            "effectiveDate": effective_date,
            "termAttributes": {"operation": ""},
            "priceDimensions": {
                (dimension_code.clone()): {
                    "rateCode": dimension_code,
                    "description": "Amazon EC2 running Linux/UNIX (On Demand)",
                    "unit": unit,
                    "beginRange": "0",
                    "endRange": "Inf",
                    "appliesTo": ["Linux", "Shared"],
                    "pricePerUnit": {"USD": amount}
                }
            }
        })
    };
    json!({
        "formatVersion": "v1.0",
        "publicationDate": PUBLICATION_DATE,
        "products": {
            "M5-LINUX-ONDEMAND": {
                "sku": SKU,
                "attributes": {
                    "instanceType": "m5.large",
                    "operatingSystem": "Linux",
                    "regionCode": "us-east-1",
                    "tenancy": "Shared",
                    "operation": ""
                }
            }
        },
        "terms": {
            "OnDemand": {
                "M5-LINUX-ONDEMAND": {
                    (format!("{SKU}.ABCDJRTCKXETXFAB")): term(
                        "ABCDJRTCKXETXFAB",
                        "2026-01-01T00:00:00Z",
                        early_amount
                    ),
                    (format!("{SKU}.EFGHJRTCKXETXFAB")): term(
                        "EFGHJRTCKXETXFAB",
                        "2026-02-01T00:00:00Z",
                        late_amount
                    )
                }
            }
        }
    })
}

fn rate_dimension_mut<'a>(source: &'a mut Value, code: &str, unit: &str) -> &'a mut Value {
    &mut source["terms"]["OnDemand"][SKU][&format!("{SKU}.{code}")]["priceDimensions"]
        [&format!("{SKU}.{code}.m5.large-{unit}")]
}

fn tiered_document(early: [&str; 2], late: [&str; 2], late_amount: &str) -> Value {
    let mut source = document("0.096", late_amount);
    for (code, [begin, end]) in [("ABCDJRTCKXETXFAB", early), ("EFGHJRTCKXETXFAB", late)] {
        let dimension = rate_dimension_mut(&mut source, code, "Hrs");
        dimension["beginRange"] = json!(begin);
        dimension["endRange"] = json!(end);
    }
    source
}

fn put_both_rates_on_early_date(source: &mut Value) {
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.EFGHJRTCKXETXFAB")]["effectiveDate"] =
        json!(EARLY_DATE);
}

fn bytes(value: &Value) -> Vec<u8> {
    serde_json::to_vec(value).expect("fixture serializes")
}

fn region(value: &str) -> Region {
    Region::parse(value).expect("fixture region is valid")
}

fn accepted_bytes(early_amount: &str, late_amount: &str) -> Vec<u8> {
    bytes(&document(early_amount, late_amount))
}

fn rate_projection(
    rate: &IndexedRate,
) -> (PriceDate, Option<PriceDate>, i128, Currency, &str, &str) {
    (
        rate.effective_interval().starts_on(),
        rate.effective_interval().ends_before(),
        rate.amount().scaled_units(),
        rate.amount().currency(),
        rate.rate_code(),
        rate.unit(),
    )
}

fn aws_test_dimensions() -> [(&'static str, &'static str); 5] {
    [
        ("instanceType", "m5.large"),
        ("operatingSystem", "Linux"),
        ("operation", ""),
        ("regionCode", "us-east-1"),
        ("tenancy", "Shared"),
    ]
}

#[test]
fn accepts_aws_compound_keys_timestamps_and_empty_operation_attributes() {
    let source = accepted_bytes("0.096", "0.104");
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("AWS offer keys and timestamps are accepted");
    assert_eq!(index.publication_timestamp(), PUBLICATION_DATE);
    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("empty operation remains a SKU dimension");
    assert_eq!(offer.rates().len(), 2);
    let first = offer.rates().first().expect("first rate is retained");
    assert!(first
        .term_attributes()
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .eq([("operation", "")]));
    assert_eq!(first.dimension_code(), first.rate_code());
}

#[test]
fn accepts_real_aws_compound_dimension_shape_and_retains_effective_dates() {
    let mut source = document("0.096", "0.104");
    let terms = source["terms"]["OnDemand"][SKU]
        .as_object_mut()
        .expect("fixture terms are an object");
    for (original_code, aws_code) in [
        ("ABCDJRTCKXETXFAB", "JRTCKXETXF"),
        ("EFGHJRTCKXETXFAB", "EFGHJRTCKXETXFAB"),
    ] {
        let mut term = terms
            .remove(&format!("{SKU}.{original_code}"))
            .expect("fixture term exists");
        term["offerTermCode"] = json!(aws_code);
        let dimension_key = format!("{SKU}.{aws_code}.{SKU}.{aws_code}.m5.large-Hrs");
        let dimensions = term["priceDimensions"]
            .as_object_mut()
            .expect("fixture dimensions are an object");
        let mut dimension = dimensions
            .remove(&format!("{SKU}.{original_code}.m5.large-Hrs"))
            .expect("fixture dimension exists");
        dimension["rateCode"] = json!(dimension_key);
        dimensions.insert(dimension_key, dimension);
        terms.insert(format!("{SKU}.{aws_code}"), term);
    }
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("compound AWS offer term and dimension keys are accepted");
    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("compound AWS SKU is indexed");
    assert_eq!(offer.rates().len(), 2);
    let early = offer
        .rates()
        .iter()
        .find(|rate| rate.effective_interval().starts_on() == PriceDate::parse(EARLY_DATE).expect("valid early date"))
        .expect("compound early rate is retained");
    let late = offer
        .rates()
        .iter()
        .find(|rate| rate.effective_interval().starts_on() == PriceDate::parse(LATE_DATE).expect("valid late date"))
        .expect("compound late rate is retained");
    assert_eq!(early.offer_term_code(), "JRTCKXETXF");
    assert_eq!(
        early.dimension_code(),
        "M5-LINUX-ONDEMAND.JRTCKXETXF.M5-LINUX-ONDEMAND.JRTCKXETXF.m5.large-Hrs",
    );
    assert_eq!(early.dimension_code(), early.rate_code());
    assert_eq!(early.effective_interval().ends_before(), Some(PriceDate::parse(LATE_DATE).expect("valid late date")));
    assert_eq!(late.effective_interval().ends_before(), None);
}

#[test]
fn duplicate_effective_rates_are_rejected() {
    let mut source = document("0.096", "0.104");
    put_both_rates_on_early_date(&mut source);
    let raw = bytes(&source);
    for requested in ["us-east-1", "us-east-2"] {
        assert_eq!(
            ingest_offer_file(Partition::Aws, region(requested), &raw),
            Err(OfferListError::DuplicateRate),
            "duplicate rates must be rejected for request region {requested}",
        );
    }
}

#[test]
fn numeric_tier_aliases_are_duplicates_even_with_identical_prices_or_an_unselected_region() {
    for (early, late, late_amount) in [
        (["0", "Inf"], ["00", "Inf"], "0.104"),
        (["0", "Inf"], ["00", "Inf"], "0.096"),
        (["1", "10"], ["01", "10"], "0.104"),
        (["1", "10"], ["1", "010"], "0.104"),
        (["1", "10"], ["01", "010"], "0.096"),
    ] {
        let mut source = tiered_document(early, late, late_amount);
        put_both_rates_on_early_date(&mut source);
        let raw = bytes(&source);
        for requested_region in ["us-east-1", "us-east-2"] {
            assert_eq!(
                ingest_offer_file(Partition::Aws, region(requested_region), &raw),
                Err(OfferListError::DuplicateRate),
                "{early:?} vs {late:?} at {late_amount} for {requested_region}",
            );
        }
    }
}

#[test]
fn numeric_tier_aliases_on_different_dates_cut_over_without_losing_source_spelling() {
    let source = tiered_document(["0", "10"], ["00", "010"], "0.104");
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("same tier on distinct dates is valid");
    let offer = index.sku(SKU, &aws_test_dimensions()).expect("SKU is indexed");
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late = PriceDate::parse(LATE_DATE).expect("valid late date");
    for (date, end_date, begin, end, amount) in [
        (early, Some(late), "0", "10", EARLY_SCALED),
        (late, None, "00", "010", LATE_SCALED),
    ] {
        assert!(offer
            .rates_at(date)
            .map(|rate| (
                rate.effective_interval().starts_on(),
                rate.effective_interval().ends_before(),
                rate.begin_range(),
                rate.end_range(),
                rate.amount().scaled_units(),
            ))
            .eq([(date, end_date, begin, end, amount)]));
    }
}

#[test]
fn same_date_overlapping_tiers_are_rejected_but_touching_tiers_are_retained() {
    let mut overlapping = tiered_document(["0", "10"], ["09", "Inf"], "0.104");
    put_both_rates_on_early_date(&mut overlapping);
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&overlapping)),
        Err(OfferListError::InvalidRange),
    );

    let mut touching = tiered_document(["0", "10"], ["010", "Inf"], "0.104");
    put_both_rates_on_early_date(&mut touching);
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&touching))
        .expect("touching half-open tiers do not overlap");
    let offer = index.sku(SKU, &aws_test_dimensions()).expect("SKU is indexed");
    let date = PriceDate::parse(EARLY_DATE).expect("valid effective date");
    let mut rates = offer.rates_at(date).map(|rate| {
        (rate.begin_range(), rate.end_range(), rate.amount().scaled_units())
    });
    let active = [rates.next(), rates.next()];
    assert!(rates.next().is_none());
    assert!(active.contains(&Some(("0", "10", EARLY_SCALED))));
    assert!(active.contains(&Some(("010", "Inf", LATE_SCALED))));
}

#[test]
fn missing_or_malformed_product_region_is_not_a_regional_miss() {
    for region_attribute in [None, Some(json!("invalid_region"))] {
        let mut source = document("0.096", "0.104");
        match region_attribute {
            Some(value) => source["products"][SKU]["attributes"]["regionCode"] = value,
            None => {
                source["products"][SKU]["attributes"]
                    .as_object_mut()
                    .expect("fixture attributes are an object")
                    .remove("regionCode");
            }
        }
        assert_eq!(
            ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)),
            Err(OfferListError::InvalidScope),
        );
    }
}

#[test]
fn malformed_offer_term_and_dimension_keys_are_rejected() {
    let mut malformed_term_key = document("0.096", "0.104");
    let terms = malformed_term_key["terms"]["OnDemand"][SKU]
        .as_object_mut()
        .expect("fixture terms are an object");
    let term = terms
        .remove(&format!("{SKU}.ABCDJRTCKXETXFAB"))
        .expect("early AWS term exists");
    terms.insert(String::from("wrong-term-key"), term);
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&malformed_term_key)),
        Err(OfferListError::InconsistentSku),
    );

    let mut malformed_dimension_key = document("0.096", "0.104");
    let dimensions = malformed_dimension_key["terms"]["OnDemand"][SKU]
        [&format!("{SKU}.ABCDJRTCKXETXFAB")]["priceDimensions"]
        .as_object_mut()
        .expect("fixture dimensions are an object");
    let dimension = dimensions
        .remove(&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs"))
        .expect("early AWS dimension exists");
    dimensions.insert(String::from("wrong-dimension-key"), dimension);
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&malformed_dimension_key)),
        Err(OfferListError::InconsistentSku),
    );
}

#[test]
fn negative_prices_are_rejected_and_zero_prices_are_retained() {
    let mut negative = document("0.096", "0.104");
    negative["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]
        ["priceDimensions"][&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]
        ["pricePerUnit"]["USD"] = json!("-0.01");
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&negative)),
        Err(OfferListError::NegativePrice),
    );

    let zero = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &accepted_bytes("0", "0.104"),
    )
    .expect("zero price remains valid evidence");
    let early = zero
        .sku(SKU, &aws_test_dimensions())
        .and_then(|offer| offer.rates().first())
        .expect("zero-valued early rate is retained");
    assert_eq!(early.amount().scaled_units(), 0);
}

#[test]
fn non_usd_and_non_hourly_rates_retain_currency_unit_and_exact_amounts() {
    let unit = "Seconds";
    let mut source = document_with_unit(unit, "0.096", "0.104");
    for (code, amount) in [
        ("ABCDJRTCKXETXFAB", "0.0000000001"),
        ("EFGHJRTCKXETXFAB", "0.1234567891"),
    ] {
        rate_dimension_mut(&mut source, code, unit)["pricePerUnit"]["EUR"] = json!(amount);
    }

    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("USD and EUR rates with a non-hourly unit are valid");
    assert_eq!(index.rate_count(), 4);
    let offer = index.sku(SKU, &aws_test_dimensions()).expect("SKU is indexed");
    let euro = Currency::parse("EUR").expect("valid currency");
    assert_ne!(euro, Currency::USD);
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late = PriceDate::parse(LATE_DATE).expect("valid late date");
    for (date, end, usd_scaled, eur_scaled) in [
        (early, Some(late), EARLY_SCALED, 1),
        (late, None, LATE_SCALED, 1_234_567_891),
    ] {
        let mut rates = offer.rates_at(date).map(|rate| {
            (
                rate.effective_interval().starts_on(),
                rate.effective_interval().ends_before(),
                rate.unit(),
                rate.amount().currency(),
                rate.amount().scaled_units(),
            )
        });
        let active = [rates.next(), rates.next()];
        assert!(rates.next().is_none());
        assert!(active.contains(&Some((date, end, unit, Currency::USD, usd_scaled))));
        assert!(active.contains(&Some((date, end, unit, euro, eur_scaled))));
    }
}

#[test]
fn aws_effective_timestamps_preserve_day_precision_only() {
    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]
        ["effectiveDate"] = json!("2026-01-01T00:00:00Z");
    assert!(ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)).is_ok());
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]
        ["effectiveDate"] = json!("2026-01-01T00:00:01Z");
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)),
        Err(OfferListError::InvalidEffectiveDate),
    );
}

#[test]
fn invalid_tier_ranges_are_rejected() {
    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]
        ["priceDimensions"][&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["beginRange"] = json!("20");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]
        ["priceDimensions"][&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["endRange"] = json!("10");
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)),
        Err(OfferListError::InvalidRange),
    );
}

#[test]
fn equal_numeric_tier_bounds_are_rejected_even_with_distinct_spellings() {
    let mut source = tiered_document(["0", "01"], ["1", "Inf"], "0.104");
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("the nonempty tier and its touching neighbor are valid");
    assert_eq!(index.rate_count(), 2);

    rate_dimension_mut(&mut source, "ABCDJRTCKXETXFAB", "Hrs")["endRange"] = json!("00");
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)),
        Err(OfferListError::InvalidRange),
    );
}

#[test]
fn accepted_rates_retain_distinct_dates_at_the_consumer_boundary() {
    let source = accepted_bytes("0.096", "0.104");
    let first = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("valid offer list is indexed");
    let repeated = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("repeated valid offer list is indexed");
    assert_eq!(first, repeated);
    assert_eq!(first.partition(), Partition::Aws);
    assert_eq!(first.region(), &region("us-east-1"));
    assert_eq!(first.publication_timestamp(), PUBLICATION_DATE);
    assert_eq!(first.source_date(), PriceDate::parse("2026-03-01").expect("valid source date"));
    assert_eq!(first.rate_count(), 2);

    let offer = first.sku(SKU, &aws_test_dimensions()).expect("exact SKU dimensions match");
    assert_eq!(offer.sku(), SKU);
    assert_eq!(offer.rates().len(), 2);
    let early_date = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late_date = PriceDate::parse(LATE_DATE).expect("valid late date");
    let expected_early = (
        early_date,
        Some(late_date),
        EARLY_SCALED,
        Currency::USD,
        "M5-LINUX-ONDEMAND.ABCDJRTCKXETXFAB.m5.large-Hrs",
        "Hrs",
    );
    let expected_late = (
        late_date,
        None,
        LATE_SCALED,
        Currency::USD,
        "M5-LINUX-ONDEMAND.EFGHJRTCKXETXFAB.m5.large-Hrs",
        "Hrs",
    );
    assert!(offer.rates().iter().map(rate_projection).eq([expected_early, expected_late]));
    let prior = PriceDate::parse("2025-12-31").expect("valid prior date");
    let day_before_cutover = PriceDate::parse("2026-01-31").expect("valid pre-cutover date");
    let after_cutover = PriceDate::parse("2026-02-02").expect("valid later date");
    assert!(offer.rates_at(prior).next().is_none());
    for date in [early_date, day_before_cutover] {
        assert!(offer.rates_at(date).map(rate_projection).eq([expected_early]));
    }
    for date in [late_date, after_cutover] {
        assert!(offer.rates_at(date).map(rate_projection).eq([expected_late]));
    }
    let early = offer.rates().first().expect("early rate retained");
    assert_eq!(early.term_type(), "OnDemand");
    assert_eq!(early.offer_term_code(), "ABCDJRTCKXETXFAB");
    assert_eq!(early.rate_code(), early.dimension_code());
    assert!(early
        .term_attributes()
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .eq([("operation", "")]));
    assert_eq!(early.description(), "Amazon EC2 running Linux/UNIX (On Demand)");
    assert_eq!(early.begin_range(), "0");
    assert_eq!(early.end_range(), "Inf");
    assert!(early.applies_to().iter().map(String::as_str).eq(["Linux", "Shared"]));
    assert!(first.sku(SKU, &[("instanceType", "other"), ("operatingSystem", "Linux"), ("operation", ""), ("regionCode", "us-east-1"), ("tenancy", "Shared")]).is_none());
    assert!(first.sku(SKU, &[("instanceType", "m5.large")]).is_none());
    assert!(first.sku(
        SKU,
        &[
            ("instanceType", "m5.large"),
            ("instanceType", "m5.large"),
            ("operatingSystem", "Linux"),
            ("regionCode", "us-east-1"),
            ("operation", ""),
        ],
    ).is_none());
}

#[test]
fn interval_assignment_uses_effective_order_not_aws_key_order() {
    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]
        ["effectiveDate"] = json!(LATE_DATE);
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.EFGHJRTCKXETXFAB")]
        ["effectiveDate"] = json!(EARLY_DATE);
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("input key ordering does not determine interval order");
    let offer = index.sku(SKU, &aws_test_dimensions()).expect("matching SKU is indexed");
    let early = offer
        .rates_at(PriceDate::parse(EARLY_DATE).expect("valid early date"))
        .next()
        .expect("effective early rate is active");
    let late = offer
        .rates_at(PriceDate::parse(LATE_DATE).expect("valid late date"))
        .next()
        .expect("effective late rate is active");
    assert_eq!(early.amount().scaled_units(), LATE_SCALED);
    assert_eq!(early.effective_interval().ends_before(), Some(late.effective_interval().starts_on()));
    assert_eq!(late.amount().scaled_units(), EARLY_SCALED);
}

#[test]
fn same_length_wrong_dimension_query_is_unpriced() {
    let index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &accepted_bytes("0.096", "0.104"),
    )
    .expect("well-formed offer is indexed");
    let mut dimensions = aws_test_dimensions();
    dimensions[0] = ("instanceType", "m5.xlarge");
    assert!(index.sku(SKU, &dimensions).is_none());
}

#[test]
fn region_without_a_matching_offer_remains_unpriced() {
    let source = accepted_bytes("0.096", "0.104");
    for requested in ["us-east-2", "us-west-2"] {
        let index = ingest_offer_file(Partition::Aws, region(requested), &source)
            .expect("well-formed regional list may have no matching offer");
        assert_eq!(index.region().as_str(), requested);
        assert_eq!(index.rate_count(), 0);
        assert!(index.products().is_empty());
        assert!(index.sku(SKU, &aws_test_dimensions()).is_none());
        let requested_dimensions = aws_test_dimensions().map(|(key, value)| {
            (key, if key == "regionCode" { requested } else { value })
        });
        assert!(index.sku(SKU, &requested_dimensions).is_none());
    }
}

#[test]
fn regional_filter_drops_only_unmatched_products() {
    let mut source = document("0.096", "0.104");
    let mut other_product = source["products"][SKU].clone();
    other_product["sku"] = json!("OTHER-SKU");
    other_product["attributes"]["regionCode"] = json!("us-west-2");
    source["products"]["OTHER-SKU"] = other_product;
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("well-formed products from other regions are excluded");
    assert_eq!(index.products().len(), 1);
    assert_eq!(index.products()[0].sku(), SKU);
    assert_eq!(index.rate_count(), 2);
    assert!(index.sku(SKU, &aws_test_dimensions()).is_some());
    assert!(index.sku("OTHER-SKU", &[]).is_none());
}

fn assert_single_usd_rate(index: &PriceIndex, date: PriceDate, scaled: i128) {
    let offer = index.sku(SKU, &aws_test_dimensions()).expect("SKU is indexed");
    assert!(offer
        .rates_at(date)
        .map(|rate| (
            rate.effective_interval().starts_on(),
            rate.amount().currency(),
            rate.amount().scaled_units(),
        ))
        .eq([(date, Currency::USD, scaled)]));
}

#[test]
fn malformed_input_is_rejected_and_the_next_index_has_fresh_rates() {
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late = PriceDate::parse(LATE_DATE).expect("valid late date");
    let valid = accepted_bytes("0.096", "0.104");
    let first = ingest_offer_file(Partition::Aws, region("us-east-1"), &valid)
        .expect("valid file succeeds");
    assert_eq!(first.publication_timestamp(), PUBLICATION_DATE);
    assert_single_usd_rate(&first, early, EARLY_SCALED);
    assert_single_usd_rate(&first, late, LATE_SCALED);

    let mut corrupt = document("0.201", "not-a-decimal");
    corrupt["publicationDate"] = json!("2026-03-02T12:30:45Z");
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&corrupt)),
        Err(OfferListError::InvalidPrice(PriceError::InvalidDecimal)),
    );

    let fresh_publication = "2026-03-03T12:30:45Z";
    let mut fresh = document("0.302", "0.403");
    fresh["publicationDate"] = json!(fresh_publication);
    let next = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&fresh))
        .expect("subsequent valid file succeeds");
    assert_eq!(next.publication_timestamp(), fresh_publication);
    assert_eq!(next.source_date(), PriceDate::parse("2026-03-03").expect("valid source date"));
    assert_single_usd_rate(&next, early, 3_020_000_000);
    assert_single_usd_rate(&next, late, 4_030_000_000);
}

#[test]
fn raw_applies_to_entries_are_bounded_before_duplicate_values_are_removed() {
    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]
        ["priceDimensions"][&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["appliesTo"] =
        Value::Array(vec![json!("Linux"); MAX_RATES + 1]);
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)),
        Err(OfferListError::TooManyEntries),
    );
}

#[test]
fn exact_offer_file_byte_limit_is_accepted_and_one_byte_over_is_rejected() {
    let mut source = bytes(&json!({
        "formatVersion": "v1.0",
        "publicationDate": PUBLICATION_DATE,
        "products": {},
        "terms": {}
    }));
    source.resize(MAX_OFFER_FILE_BYTES + 1, b' ');
    let (at_limit, _) = source.split_at(MAX_OFFER_FILE_BYTES);
    assert!(ingest_offer_file(Partition::Aws, region("us-east-1"), at_limit).is_ok());
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &source),
        Err(OfferListError::FileTooLarge),
    );
}

proptest! {
    #[test]
    fn accepted_rates_retain_distinct_dates_and_invalid_later_prices_are_rejected(
        early_amount in 1u16..=1000,
        late_amount in 1001u16..=2000,
    ) {
        let early_text = format!("{early_amount}.25");
        let late_text = format!("{late_amount}.75");
        let accepted = accepted_bytes(&early_text, &late_text);
        let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &accepted)
            .expect("generated prices are exact decimal values");
        let offer = index.sku(SKU, &aws_test_dimensions()).expect("generated SKU is available");
        let early_date = PriceDate::parse(EARLY_DATE).expect("valid early date");
        let late_date = PriceDate::parse(LATE_DATE).expect("valid late date");
        let mut early_rates = offer.rates_at(early_date);
        let early = early_rates.next().expect("early rate is active");
        let mut late_rates = offer.rates_at(late_date);
        let late = late_rates.next().expect("late rate is active");
        prop_assert!(early_rates.next().is_none());
        prop_assert!(late_rates.next().is_none());
        prop_assert_eq!(early.amount().scaled_units(), i128::from(early_amount) * PRICE_SCALE + 2_500_000_000);
        prop_assert_eq!(late.amount().scaled_units(), i128::from(late_amount) * PRICE_SCALE + 7_500_000_000);
        prop_assert_eq!(early.amount().currency(), Currency::USD);
        prop_assert_eq!(late.amount().currency(), Currency::USD);
        prop_assert_eq!(early.effective_interval().starts_on(), early_date);
        prop_assert_eq!(late.effective_interval().starts_on(), late_date);
        prop_assert_eq!(early.effective_interval().ends_before(), Some(late_date));
        prop_assert_eq!(late.effective_interval().ends_before(), None);
        let repeated = ingest_offer_file(Partition::Aws, region("us-east-1"), &accepted);
        prop_assert_eq!(repeated.as_ref(), Ok(&index));

        let mut corrupt_document = document(&early_text, &late_text);
        corrupt_document["terms"]["OnDemand"][SKU][&format!("{SKU}.EFGHJRTCKXETXFAB")]
            ["priceDimensions"][&format!("{SKU}.EFGHJRTCKXETXFAB.m5.large-Hrs")]
            ["pricePerUnit"]["USD"] = json!("1.12345678901");
        let corrupt = bytes(&corrupt_document);
        prop_assert!(matches!(
            ingest_offer_file(Partition::Aws, region("us-east-1"), &corrupt),
            Err(OfferListError::InvalidPrice(PriceError::TooPrecise)),
        ));
        let after_rejection = ingest_offer_file(Partition::Aws, region("us-east-1"), &accepted);
        prop_assert_eq!(after_rejection.as_ref(), Ok(&index));
    }
}
