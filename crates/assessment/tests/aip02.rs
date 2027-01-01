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

use inventory_assessment::prices::{
    p01::{Currency, DecimalScaled, PriceDate, PriceError, Unit, UsageQuantity, price_quantity},
    p02::{
        IndexedRate, MAX_RATES, OfferListError, PriceIndex, SkuOffer, activate_offer_file,
        ingest_offer_file,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Value, json};

#[path = "aip02/limits.rs"]
mod limits;
#[path = "aip02/publication.rs"]
mod publication;
#[path = "aip02/revisions.rs"]
mod revisions;
#[path = "aip02/term_type_shadow.rs"]
mod term_type_shadow;

const EARLY_DATE: &str = "2026-01-01";
const LATE_DATE: &str = "2026-02-01";
const EARLY_SCALED: i128 = 960_000_000;
const LATE_SCALED: i128 = 1_040_000_000;
const PRICE_SCALE: i128 = 10_000_000_000;
const PUBLICATION_DATE: &str = "2026-03-01T12:30:45Z";
const SKU: &str = "M5-LINUX-ONDEMAND";

const DIGEST_ORACLE_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"S.VALID":{"sku":"S","offerTermCode":"VALID","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.VALID.hourly":{"rateCode":"S.VALID.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}}}}}}}}"#;
const DIGEST_ORACLE: [u8; 32] = [
    0x6b, 0x3d, 0xc9, 0x1a, 0x56, 0x3b, 0x2f, 0x16, 0xbf, 0x61, 0xa3, 0x4d, 0x74, 0x6a, 0x3b, 0x35,
    0x49, 0xb7, 0x66, 0xa9, 0xe6, 0xdd, 0xa3, 0xad, 0x23, 0x33, 0xd6, 0xf4, 0x7c, 0x6e, 0x43, 0xd9,
];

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

fn assert_term_rates_at(
    offer: &SkuOffer,
    date: PriceDate,
    expected: &[(&str, PriceDate, Option<PriceDate>, i128)],
) {
    assert!(
        offer
            .rates_at(date)
            .map(|rate| (
                rate.term_type(),
                rate.effective_interval().starts_on(),
                rate.effective_interval().ends_before(),
                rate.amount().scaled_units(),
            ))
            .eq(expected.iter().copied())
    );
}

fn assert_rate_metadata_at(
    offer: &SkuOffer,
    position: usize,
    expected_attributes: &[(&str, &str)],
    expected_applies_to: &[&str],
) {
    let metadata = offer
        .rate_metadata(position)
        .expect("rate metadata exists at the original rate position");
    assert!(
        metadata
            .term_attributes()
            .iter()
            .map(|(key, value)| (key.as_str(), value.as_str()))
            .eq(expected_attributes.iter().copied())
    );
    assert!(
        metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(expected_applies_to.iter().copied())
    );
}

#[test]
fn accepted_offer_digest_matches_the_known_sha256_vector() {
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), DIGEST_ORACLE_OFFER)
        .expect("known accepted offer fixture is indexed");
    assert_eq!(index.source_sha256(), &DIGEST_ORACLE);
}

#[test]
fn exact_offer_bytes_have_distinct_sha256_source_provenance() {
    use sha2::{Digest, Sha256};

    let source = accepted_bytes("0.096", "0.104");
    let expected: [u8; 32] = Sha256::digest(&source).into();
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("accepted source bytes are indexed");
    assert_eq!(index.source_sha256(), &expected);

    let mut spaced = source.clone();
    spaced.push(b' ');
    let spaced_index = ingest_offer_file(Partition::Aws, region("us-east-1"), &spaced)
        .expect("JSON whitespace remains valid input");
    let original_offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("indexed SKU exists");
    let spaced_offer = spaced_index
        .sku(SKU, &aws_test_dimensions())
        .expect("equivalent indexed SKU exists");
    assert_eq!(original_offer, spaced_offer);
    assert_eq!(index.rate_count(), spaced_index.rate_count());
    assert_eq!(
        index.publication_timestamp(),
        spaced_index.publication_timestamp()
    );
    assert_ne!(index.source_sha256(), spaced_index.source_sha256());

    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("indexed SKU exists");
    let rates = offer.rates();
    assert_eq!(rates.len(), 2);
    assert_eq!(
        rates[0].effective_interval().starts_on(),
        PriceDate::parse(EARLY_DATE).expect("early date")
    );
    assert_eq!(
        rates[1].effective_interval().starts_on(),
        PriceDate::parse(LATE_DATE).expect("late date")
    );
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
    assert_rate_metadata_at(&offer, 0, &[("operation", "")], &["Linux", "Shared"]);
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
        .find(|rate| {
            rate.effective_interval().starts_on()
                == PriceDate::parse(EARLY_DATE).expect("valid early date")
        })
        .expect("compound early rate is retained");
    let late = offer
        .rates()
        .iter()
        .find(|rate| {
            rate.effective_interval().starts_on()
                == PriceDate::parse(LATE_DATE).expect("valid late date")
        })
        .expect("compound late rate is retained");
    assert_eq!(early.offer_term_code(), "JRTCKXETXF");
    assert_eq!(
        early.dimension_code(),
        "M5-LINUX-ONDEMAND.JRTCKXETXF.M5-LINUX-ONDEMAND.JRTCKXETXF.m5.large-Hrs",
    );
    assert_eq!(early.dimension_code(), early.rate_code());
    assert_eq!(
        early.effective_interval().ends_before(),
        Some(PriceDate::parse(LATE_DATE).expect("valid late date"))
    );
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
    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("SKU is indexed");
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late = PriceDate::parse(LATE_DATE).expect("valid late date");
    for (date, end_date, begin, end, amount) in [
        (early, Some(late), "0", "10", EARLY_SCALED),
        (late, None, "00", "010", LATE_SCALED),
    ] {
        assert!(
            offer
                .rates_at(date)
                .map(|rate| (
                    rate.effective_interval().starts_on(),
                    rate.effective_interval().ends_before(),
                    rate.begin_range(),
                    rate.end_range(),
                    rate.amount().scaled_units(),
                ))
                .eq([(date, end_date, begin, end, amount)])
        );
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
    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("SKU is indexed");
    let date = PriceDate::parse(EARLY_DATE).expect("valid effective date");
    let mut rates = offer.rates_at(date).map(|rate| {
        (
            rate.begin_range(),
            rate.end_range(),
            rate.amount().scaled_units(),
        )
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
        ingest_offer_file(
            Partition::Aws,
            region("us-east-1"),
            &bytes(&malformed_term_key)
        ),
        Err(OfferListError::InconsistentSku),
    );

    let mut malformed_dimension_key = document("0.096", "0.104");
    let wrong_key = "wrong-dimension-key";
    rate_dimension_mut(&mut malformed_dimension_key, "ABCDJRTCKXETXFAB", "Hrs")["rateCode"] =
        json!(wrong_key);
    assert_eq!(
        ingest_offer_file(
            Partition::Aws,
            region("us-east-1"),
            &bytes(&malformed_dimension_key)
        ),
        Err(OfferListError::InconsistentSku),
    );

    let dimensions = malformed_dimension_key["terms"]["OnDemand"][SKU]
        [&format!("{SKU}.ABCDJRTCKXETXFAB")]["priceDimensions"]
        .as_object_mut()
        .expect("fixture dimensions are an object");
    let dimension = dimensions
        .remove(&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs"))
        .expect("early AWS dimension exists");
    dimensions.insert(String::from(wrong_key), dimension);
    assert_eq!(
        ingest_offer_file(
            Partition::Aws,
            region("us-east-1"),
            &bytes(&malformed_dimension_key)
        ),
        Err(OfferListError::InconsistentSku),
    );
}

#[test]
fn negative_prices_are_rejected_and_zero_prices_are_retained() {
    let mut negative = document("0.096", "0.104");
    negative["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["priceDimensions"]
        [&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["pricePerUnit"]["USD"] = json!("-0.01");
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

    let mut published = None;
    activate_offer_file(
        &mut published,
        Partition::Aws,
        region("us-east-1"),
        &bytes(&source),
    )
    .expect("USD and EUR rates with a non-hourly unit are valid");
    let original = published.as_ref().expect("active offer");
    assert_eq!(original.rate_count(), 4);
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["effectiveDate"] =
        json!("2026-02-01T00:00:00Z");
    assert_eq!(
        activate_offer_file(
            &mut published,
            Partition::Aws,
            region("us-east-1"),
            &bytes(&source)
        ),
        Err(OfferListError::DuplicateRate),
    );
    let index = published
        .as_ref()
        .expect("rejection retained the active offer");
    assert_eq!(index.rate_count(), 4);
    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("SKU is indexed");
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
fn independently_ingested_usd_and_eur_rates_price_with_exact_totals() {
    let mut source = document("0.096", "0.104");
    for (code, eur) in [
        ("ABCDJRTCKXETXFAB", "0.0960000001"),
        ("EFGHJRTCKXETXFAB", "0.1040000002"),
    ] {
        let dimension = rate_dimension_mut(&mut source, code, "Hrs");
        dimension["appliesTo"] = json!([]);
        dimension["pricePerUnit"]["EUR"] = json!(eur);
    }
    let raw = bytes(&source);
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(20_000_000_000))
        .expect("two hours");
    let mut active_index = None;
    activate_offer_file(&mut active_index, Partition::Aws, region("us-east-1"), &raw)
        .expect("valid two-currency offer activates");
    let original_index = active_index
        .as_ref()
        .expect("offer index is active")
        .clone();
    let replayed_index = ingest_offer_file(Partition::Aws, region("us-east-1"), &raw)
        .expect("repeated two-currency ingestion");
    assert_eq!(active_index.as_ref(), Some(&replayed_index));
    assert_eq!(
        active_index.as_ref().map(PriceIndex::source_sha256),
        Some(replayed_index.source_sha256())
    );
    for index in [
        active_index.as_ref().expect("first offer run is active"),
        &replayed_index,
    ] {
        let offer = index.sku(SKU, &aws_test_dimensions()).expect("indexed SKU");
        for (date, usd, eur) in [
            (EARLY_DATE, 1_920_000_000, 1_920_000_002),
            (LATE_DATE, 2_080_000_000, 2_080_000_004),
        ] {
            let day = PriceDate::parse(date).expect("valid usage date");
            let mut totals = offer.rates_at(day).map(|row| {
                let rate = row.as_rate().expect("unrestricted hourly rate");
                let total = price_quantity(rate, quantity).expect("exact two-hour charge");
                (
                    total.amount().currency(),
                    total.amount().scaled_units(),
                    total.rate_date(),
                )
            });
            let priced = [totals.next(), totals.next()];
            assert!(totals.next().is_none());
            assert!(priced.contains(&Some((Currency::USD, usd, day))));
            assert!(priced.contains(&Some((Currency::parse("EUR").expect("EUR"), eur, day))));
        }
    }

    let mut duplicate_date = source;
    duplicate_date["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["effectiveDate"] =
        json!(LATE_DATE);
    assert_eq!(
        activate_offer_file(
            &mut active_index,
            Partition::Aws,
            region("us-east-1"),
            &bytes(&duplicate_date),
        ),
        Err(OfferListError::DuplicateRate),
    );
    assert_eq!(active_index.as_ref(), Some(&original_index));
}

#[test]
fn misspelled_term_type_retains_dated_currency_metadata_without_scalar_or_fixed_fee() {
    let mut source = document("0.096", "0.104");
    for (code, eur) in [
        ("ABCDJRTCKXETXFAB", "0.0960000001"),
        ("EFGHJRTCKXETXFAB", "0.1040000002"),
    ] {
        let dimension = rate_dimension_mut(&mut source, code, "Hrs");
        dimension["appliesTo"] = json!([]);
        dimension["pricePerUnit"]["EUR"] = json!(eur);
    }
    {
        let terms = source["terms"]
            .as_object_mut()
            .expect("fixture terms are an object");
        let on_demand = terms
            .remove("OnDemand")
            .expect("fixture has OnDemand terms");
        terms.insert("OnDemnad".to_owned(), on_demand);
    }

    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("misspelled term type remains available as raw price metadata");
    let offer = index.sku(SKU, &aws_test_dimensions()).expect("indexed SKU");
    assert_eq!(offer.rates().len(), 4);

    let euro = Currency::parse("EUR").expect("valid currency");
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late = PriceDate::parse(LATE_DATE).expect("valid late date");
    for (date, end, usd_scaled, eur_scaled) in [
        (early, Some(late), EARLY_SCALED, 960_000_001),
        (late, None, LATE_SCALED, 1_040_000_002),
    ] {
        let mut rates = offer.rates_at(date).map(|rate| {
            assert_eq!(rate.term_type(), "OnDemnad");
            assert!(rate.as_rate().is_none());
            assert!(rate.fixed_fee().is_none());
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
        assert!(active.contains(&Some((date, end, "Hrs", Currency::USD, usd_scaled))));
        assert!(active.contains(&Some((date, end, "Hrs", euro, eur_scaled))));
    }
}

#[test]
fn aggregate_raw_applies_to_entries_are_bounded_before_duplicate_values_are_removed() {
    let mut source = document("0.096", "0.104");
    rate_dimension_mut(&mut source, "ABCDJRTCKXETXFAB", "Hrs")["appliesTo"] =
        Value::Array(vec![json!("Linux"); MAX_RATES]);
    rate_dimension_mut(&mut source, "EFGHJRTCKXETXFAB", "Hrs")["appliesTo"] = json!([]);
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("aggregate applicability exactly at the quota is accepted");
    assert_eq!(index.rate_count(), 2);

    rate_dimension_mut(&mut source, "EFGHJRTCKXETXFAB", "Hrs")["appliesTo"] = json!(["Linux"]);
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)),
        Err(OfferListError::TooManyEntries),
    );
}

#[test]
fn restricted_and_unrestricted_scalar_rows_are_observably_unequal() {
    let restricted_source = document("0.096", "0.104");
    let mut unrestricted_source = document("0.096", "0.104");
    for code in ["ABCDJRTCKXETXFAB", "EFGHJRTCKXETXFAB"] {
        rate_dimension_mut(&mut unrestricted_source, code, "Hrs")["appliesTo"] = json!([]);
    }

    let restricted_index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &bytes(&restricted_source),
    )
    .expect("restricted offer list is indexed");
    let unrestricted_index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &bytes(&unrestricted_source),
    )
    .expect("unrestricted offer list is indexed");
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let restricted_offer = restricted_index
        .sku(SKU, &aws_test_dimensions())
        .expect("restricted SKU offer exists");
    let unrestricted_offer = unrestricted_index
        .sku(SKU, &aws_test_dimensions())
        .expect("unrestricted SKU offer exists");
    let (restricted_position, restricted) = restricted_offer
        .rate_positions_at(early)
        .next()
        .expect("restricted scalar row exists");
    let (unrestricted_position, unrestricted) = unrestricted_offer
        .rate_positions_at(early)
        .next()
        .expect("unrestricted scalar row exists");

    let restricted_metadata = restricted_offer
        .rate_metadata(restricted_position)
        .expect("restricted scalar row metadata exists");
    let unrestricted_metadata = unrestricted_offer
        .rate_metadata(unrestricted_position)
        .expect("unrestricted scalar row metadata exists");
    assert_ne!(restricted_metadata, unrestricted_metadata);
    assert!(restricted.as_rate().is_none());
    assert!(unrestricted.as_rate().is_some());
}

#[test]
fn equal_length_rates_with_different_term_attributes_and_applies_to_are_unequal_and_survive_rejection()
 {
    let mut original_source = document("0.096", "0.104");
    let mut changed_source = original_source.clone();
    for code in ["ABCDJRTCKXETXFAB", "EFGHJRTCKXETXFAB"] {
        original_source["terms"]["OnDemand"][SKU][&format!("{SKU}.{code}")]["termAttributes"] =
            json!({"purchaseOption": "Standard"});
        rate_dimension_mut(&mut original_source, code, "Hrs")["appliesTo"] =
            json!(["Linux", "Shared"]);
        changed_source["terms"]["OnDemand"][SKU][&format!("{SKU}.{code}")]["termAttributes"] =
            json!({"purchaseOption": "Reserved"});
        rate_dimension_mut(&mut changed_source, code, "Hrs")["appliesTo"] =
            json!(["Solar", "Public"]);
    }

    let original_index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &bytes(&original_source),
    )
    .expect("original restricted offer list is indexed");
    let changed_index =
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&changed_source))
            .expect("changed restricted offer list is indexed");
    let original_offer = original_index
        .sku(SKU, &aws_test_dimensions())
        .expect("original SKU offer is indexed");
    let changed_offer = changed_index
        .sku(SKU, &aws_test_dimensions())
        .expect("changed SKU offer is indexed");

    assert_eq!(original_offer.rates().len(), 2);
    assert_eq!(changed_offer.rates().len(), original_offer.rates().len());
    assert_ne!(original_offer, changed_offer);
    for position in 0..original_offer.rates().len() {
        assert_ne!(
            original_offer.rate_metadata(position),
            changed_offer.rate_metadata(position),
        );
        assert_rate_metadata_at(
            &original_offer,
            position,
            &[("purchaseOption", "Standard")],
            &["Linux", "Shared"],
        );
        assert_rate_metadata_at(
            &changed_offer,
            position,
            &[("purchaseOption", "Reserved")],
            &["Public", "Solar"],
        );
    }

    let mut equivalent_source = original_source.clone();
    for code in ["ABCDJRTCKXETXFAB", "EFGHJRTCKXETXFAB"] {
        rate_dimension_mut(&mut equivalent_source, code, "Hrs")["appliesTo"] =
            json!(["Shared", "Linux"]);
    }
    let equivalent_index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &reverse_effective_term_wire(&equivalent_source),
    )
    .expect("reordered equivalent offer list is indexed");
    let equivalent_offer = equivalent_index
        .sku(SKU, &aws_test_dimensions())
        .expect("equivalent SKU offer is indexed");
    assert_eq!(original_offer, equivalent_offer);
    for position in 0..equivalent_offer.rates().len() {
        assert_rate_metadata_at(
            &equivalent_offer,
            position,
            &[("purchaseOption", "Standard")],
            &["Linux", "Shared"],
        );
    }

    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-1"),
        &bytes(&original_source),
    )
    .expect("original metadata offer activates");
    let active_offer_before = active
        .as_ref()
        .and_then(|index| index.sku(SKU, &aws_test_dimensions()))
        .expect("active SKU offer is available")
        .clone();
    let mut corrupt_source = changed_source;
    rate_dimension_mut(&mut corrupt_source, "EFGHJRTCKXETXFAB", "Hrs")["pricePerUnit"]["USD"] =
        json!("not-a-decimal");
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            region("us-east-1"),
            &bytes(&corrupt_source),
        ),
        Err(OfferListError::InvalidPrice(PriceError::InvalidDecimal)),
    );
    let active_offer_after = active
        .as_ref()
        .and_then(|index| index.sku(SKU, &aws_test_dimensions()))
        .expect("rejected reload preserves the active SKU offer");
    assert_eq!(active_offer_after, &active_offer_before);
    for position in 0..active_offer_after.rates().len() {
        assert_rate_metadata_at(
            active_offer_after,
            position,
            &[("purchaseOption", "Standard")],
            &["Linux", "Shared"],
        );
    }
}

#[test]
fn same_day_cutover_preserves_the_exact_utc_second() {
    use inventory_assessment::prices::p02::PriceInstant;

    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.EFGHJRTCKXETXFAB")]["effectiveDate"] =
        json!("2026-01-01T00:00:01Z");
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("same-day cutover");
    let offer = index.sku(SKU, &aws_test_dimensions()).expect("offer");
    let midnight = PriceDate::parse("2026-01-01").expect("day");
    let boundary = PriceInstant::parse("2026-01-01T00:00:01Z").expect("cutover");
    let mut before = offer.rates_at(midnight);
    let early = before.next().expect("earlier rate");
    assert_eq!(early.amount().scaled_units(), 960_000_000);
    assert_eq!(early.effective_interval().ends_at(), Some(boundary));
    assert!(before.next().is_none());
    let mut after = offer.rates_at_instant(boundary);
    let late = after.next().expect("later rate");
    assert_eq!(late.amount().scaled_units(), 1_040_000_000);
    assert_eq!(late.effective_interval().starts_at(), boundary);
    assert!(after.next().is_none());
}

#[test]
fn invalid_tier_ranges_are_rejected() {
    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["priceDimensions"]
        [&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["beginRange"] = json!("20");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["priceDimensions"]
        [&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["endRange"] = json!("10");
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
    let source = bytes(&document("0.096", "0.104"));
    let first = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("valid offer list is indexed");
    let repeated = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("repeated valid offer list is indexed");
    assert_eq!(first, repeated);
    assert_eq!(first.partition(), Partition::Aws);
    assert_eq!(first.region(), &region("us-east-1"));
    assert_eq!(first.publication_timestamp(), PUBLICATION_DATE);
    assert_eq!(
        first.source_date(),
        PriceDate::parse("2026-03-01").expect("valid source date")
    );
    assert_eq!(first.rate_count(), 2);

    let offer = first
        .sku(SKU, &aws_test_dimensions())
        .expect("exact SKU dimensions match");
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
    assert!(
        offer
            .rates()
            .iter()
            .map(rate_projection)
            .eq([expected_early, expected_late])
    );
    let prior = PriceDate::parse("2025-12-31").expect("valid prior date");
    let day_before_cutover = PriceDate::parse("2026-01-31").expect("valid pre-cutover date");
    let after_cutover = PriceDate::parse("2026-02-02").expect("valid later date");
    assert!(offer.rates_at(prior).next().is_none());
    for date in [early_date, day_before_cutover] {
        assert!(
            offer
                .rate_positions_at(date)
                .map(|(position, rate)| (position, rate_projection(rate)))
                .eq([(0, expected_early)])
        );
    }
    for date in [late_date, after_cutover] {
        assert!(
            offer
                .rate_positions_at(date)
                .map(|(position, rate)| (position, rate_projection(rate)))
                .eq([(1, expected_late)])
        );
    }
    let early = offer.rates().first().expect("early rate retained");
    assert_eq!(early.term_type(), "OnDemand");
    assert_eq!(early.offer_term_code(), "ABCDJRTCKXETXFAB");
    assert_eq!(early.rate_code(), early.dimension_code());
    assert_rate_metadata_at(&offer, 0, &[("operation", "")], &["Linux", "Shared"]);
    assert_eq!(
        early.description(),
        "Amazon EC2 running Linux/UNIX (On Demand)"
    );
    assert_eq!(early.begin_range(), "0");
    assert_eq!(early.end_range(), "Inf");
    assert_rate_metadata_at(&offer, 1, &[("operation", "")], &["Linux", "Shared"]);
    assert!(
        first
            .sku(
                SKU,
                &[
                    ("instanceType", "other"),
                    ("operatingSystem", "Linux"),
                    ("operation", ""),
                    ("regionCode", "us-east-1"),
                    ("tenancy", "Shared")
                ]
            )
            .is_none()
    );
    assert!(first.sku(SKU, &[("instanceType", "m5.large")]).is_none());
}

#[test]
fn typed_rates_preserve_source_dates_and_leave_unmatched_dimensions_unpriced()
-> Result<(), Box<dyn std::error::Error>> {
    for (text, expected) in [
        ("Hrs", Some(Unit::Hours)),
        ("GB-Mo", Some(Unit::GBMonth)),
        ("Requests", Some(Unit::Requests)),
        ("Bytes", Some(Unit::Bytes)),
        ("GB-Hrs", None),
        ("HrsX", None),
    ] {
        let mut source = document_with_unit(text, "0.096", "0.104");
        for code in ["ABCDJRTCKXETXFAB", "EFGHJRTCKXETXFAB"] {
            rate_dimension_mut(&mut source, code, text)["appliesTo"] = json!([]);
        }
        if text == "Hrs" {
            for (code, amount) in [
                ("ABCDJRTCKXETXFAB", "0.0960000001"),
                ("EFGHJRTCKXETXFAB", "0.1040000002"),
            ] {
                rate_dimension_mut(&mut source, code, text)["pricePerUnit"]["EUR"] = json!(amount);
            }
        }
        let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))?;
        let offer = index
            .sku(SKU, &aws_test_dimensions())
            .ok_or("missing SKU")?;
        for (date, effective_date, amount, eur_amount) in [
            (EARLY_DATE, EARLY_DATE, EARLY_SCALED, 960_000_001),
            ("2026-01-31", EARLY_DATE, EARLY_SCALED, 960_000_001),
            (LATE_DATE, LATE_DATE, LATE_SCALED, 1_040_000_002),
            ("2026-02-02", LATE_DATE, LATE_SCALED, 1_040_000_002),
        ] {
            let day = PriceDate::parse(date)?;
            let source_date = PriceDate::parse(effective_date)?;
            let rate = offer
                .rates_at(day)
                .find(|rate| rate.amount().currency() == Currency::USD)
                .ok_or("missing USD rate")?;
            assert_eq!(rate.unit(), text);
            assert_eq!(
                rate.as_rate().map(|r| (
                    r.unit(),
                    r.rate_date(),
                    r.amount().scaled_units(),
                    r.amount().currency()
                )),
                expected.map(|unit| (unit, source_date, amount, Currency::USD))
            );
            if text == "Hrs" {
                let quantity =
                    UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(20_000_000_000))?;
                let incompatible_quantity =
                    UsageQuantity::new(Unit::Bytes, DecimalScaled::from_scaled(20_000_000_000))?;
                for (currency, rate_amount) in
                    [(Currency::USD, amount), (Currency::EUR, eur_amount)]
                {
                    let hourly_rate = offer
                        .rates_at(day)
                        .find(|item_rate| item_rate.amount().currency() == currency)
                        .and_then(|item_rate| item_rate.as_rate())
                        .ok_or("missing typed hourly rate")?;
                    let priced = price_quantity(hourly_rate, quantity)?;
                    assert_eq!(
                        (
                            priced.amount().currency(),
                            priced.amount().scaled_units(),
                            priced.rate_date(),
                        ),
                        (currency, rate_amount * 2, source_date)
                    );
                    assert_eq!(
                        price_quantity(hourly_rate, incompatible_quantity),
                        Err(PriceError::UnitMismatch)
                    );
                }
            }
        }
    }
    Ok(())
}

fn reverse_effective_term_wire(source: &Value) -> Vec<u8> {
    let terms = &source["terms"]["OnDemand"][SKU];
    let cutover_code = "ABCDJRTCKXETXFAB";
    let initial_code = "EFGHJRTCKXETXFAB";
    let cutover_key = format!("{SKU}.{cutover_code}");
    let initial_key = format!("{SKU}.{initial_code}");
    let cutover = serde_json::to_string(&terms[&cutover_key]).expect("cutover term serializes");
    let initial = serde_json::to_string(&terms[&initial_key]).expect("initial term serializes");
    let publication = serde_json::to_string(
        source["publicationDate"]
            .as_str()
            .expect("fixture publication timestamp is text"),
    )
    .expect("publication timestamp serializes");
    let products = serde_json::to_string(&source["products"]).expect("fixture products serialize");
    let mut wire = String::new();
    wire.push_str("{\"formatVersion\":\"v1.0\",\"publicationDate\":");
    wire.push_str(&publication);
    wire.push_str(",\"products\":");
    wire.push_str(&products);
    wire.push_str(",\"terms\":{\"OnDemand\":{");
    wire.push_str(&serde_json::to_string(SKU).expect("fixture SKU serializes"));
    wire.push_str(":{");
    wire.push_str(&serde_json::to_string(&cutover_key).expect("cutover key serializes"));
    wire.push(':');
    wire.push_str(&cutover);
    wire.push(',');
    wire.push_str(&serde_json::to_string(&initial_key).expect("initial key serializes"));
    wire.push(':');
    wire.push_str(&initial);
    wire.push_str("}}}}");
    wire.into_bytes()
}

fn reverse_mixed_term_type_wire(source: &Value) -> Vec<u8> {
    let format_version =
        serde_json::to_string(&source["formatVersion"]).expect("format version serializes");
    let publication = serde_json::to_string(&source["publicationDate"])
        .expect("publication timestamp serializes");
    let products = serde_json::to_string(&source["products"]).expect("fixture products serialize");
    let reserved =
        serde_json::to_string(&source["terms"]["Reserved"]).expect("reserved terms serialize");
    let on_demand =
        serde_json::to_string(&source["terms"]["OnDemand"]).expect("on-demand terms serialize");
    let mut wire = String::new();
    wire.push_str("{\"formatVersion\":");
    wire.push_str(&format_version);
    wire.push_str(",\"publicationDate\":");
    wire.push_str(&publication);
    wire.push_str(",\"products\":");
    wire.push_str(&products);
    wire.push_str(",\"terms\":{\"Reserved\":");
    wire.push_str(&reserved);
    wire.push_str(",\"OnDemand\":");
    wire.push_str(&on_demand);
    wire.push_str("}}");
    wire.into_bytes()
}

#[test]
fn interval_assignment_uses_effective_order_not_aws_key_order() {
    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["effectiveDate"] =
        json!(LATE_DATE);
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["priceDimensions"]
        [&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["description"] =
        json!("Amazon EC2 running Linux/UNIX (Cutover)");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.EFGHJRTCKXETXFAB")]["effectiveDate"] =
        json!(EARLY_DATE);
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.EFGHJRTCKXETXFAB")]["priceDimensions"]
        [&format!("{SKU}.EFGHJRTCKXETXFAB.m5.large-Hrs")]["description"] =
        json!("Amazon EC2 running Linux/UNIX (Initial)");

    let raw = reverse_effective_term_wire(&source);
    let normal_wire = bytes(&source);
    let normal_index = ingest_offer_file(Partition::Aws, region("us-east-1"), &normal_wire)
        .expect("canonical effective-date wire order in one rate family is accepted");
    let normal_offer = normal_index
        .sku(SKU, &aws_test_dimensions())
        .expect("matching SKU is indexed");
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &raw)
        .expect("reverse effective-date wire order in one rate family is accepted");
    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("matching SKU is indexed");
    let projection = |next_offer: &SkuOffer| {
        next_offer
            .rates()
            .iter()
            .map(|rate| {
                (
                    rate.effective_interval().starts_on(),
                    rate.effective_interval().ends_before(),
                    rate.term_type().to_owned(),
                    rate.offer_term_code().to_owned(),
                    rate.rate_code().to_owned(),
                    rate.description().to_owned(),
                    rate.amount().scaled_units(),
                    rate.amount().currency(),
                    rate.unit().to_owned(),
                    rate.begin_range().to_owned(),
                    rate.end_range().to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(projection(normal_offer), projection(offer));
    let early_date = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let cutover_date = PriceDate::parse(LATE_DATE).expect("valid cutover date");
    let previous_day = PriceDate::parse("2026-01-31").expect("valid day before cutover");
    let replay = [
        (
            early_date,
            "EFGHJRTCKXETXFAB",
            "M5-LINUX-ONDEMAND.EFGHJRTCKXETXFAB.m5.large-Hrs",
            "Amazon EC2 running Linux/UNIX (Initial)",
            LATE_SCALED,
        ),
        (
            cutover_date,
            "ABCDJRTCKXETXFAB",
            "M5-LINUX-ONDEMAND.ABCDJRTCKXETXFAB.m5.large-Hrs",
            "Amazon EC2 running Linux/UNIX (Cutover)",
            EARLY_SCALED,
        ),
    ];

    assert!(
        offer
            .rates()
            .iter()
            .map(|rate| (
                rate.effective_interval().starts_on(),
                rate.effective_interval().ends_before(),
                rate.term_type(),
                rate.offer_term_code(),
                rate.rate_code(),
                rate.description(),
                rate.amount().scaled_units(),
                rate.amount().currency(),
                rate.unit(),
                rate.begin_range(),
                rate.end_range(),
            ))
            .eq(replay.iter().enumerate().map(|(position, row)| (
                row.0,
                replay.get(position + 1).map(|next| next.0),
                "OnDemand",
                row.1,
                row.2,
                row.3,
                row.4,
                Currency::USD,
                "Hrs",
                "0",
                "Inf",
            )))
    );

    for date in [previous_day, cutover_date] {
        let position = replay
            .iter()
            .rposition(|row| row.0 <= date)
            .expect("replay has an effective rate by the requested date");
        let row = replay.get(position).expect("replayed rate position exists");
        let expected = (
            row.0,
            replay.get(position + 1).map(|next| next.0),
            "OnDemand",
            row.1,
            row.2,
            row.3,
            row.4,
            Currency::USD,
            "Hrs",
            "0",
            "Inf",
        );
        let mut actual = offer
            .rate_positions_at(date)
            .map(|(active_position, rate)| {
                (
                    active_position,
                    (
                        rate.effective_interval().starts_on(),
                        rate.effective_interval().ends_before(),
                        rate.term_type(),
                        rate.offer_term_code(),
                        rate.rate_code(),
                        rate.description(),
                        rate.amount().scaled_units(),
                        rate.amount().currency(),
                        rate.unit(),
                        rate.begin_range(),
                        rate.end_range(),
                    ),
                )
            });
        assert_eq!(actual.next(), Some((position, expected)));
        assert!(actual.next().is_none());
        assert_rate_metadata_at(&offer, position, &[("operation", "")], &["Linux", "Shared"]);
    }
}

#[test]
fn term_types_keep_independent_effective_intervals_at_the_consumer_boundary() {
    let mut source = document("0.096", "0.104");
    let mut reserved_terms = serde_json::Map::new();
    for (code, date, amount) in [
        ("RESERVED-EARLY", "2026-01-15T00:00:00Z", "0.21"),
        ("RESERVED-LATE", "2026-02-15T00:00:00Z", "0.31"),
    ] {
        let term_key = format!("{SKU}.{code}");
        let dimension_key = format!("{term_key}.m5.large-Hrs");
        reserved_terms.insert(
            term_key,
            json!({
                "sku": SKU,
                "offerTermCode": code,
                "effectiveDate": date,
                "termAttributes": {"operation": ""},
                "priceDimensions": {
                    (dimension_key.clone()): {
                        "rateCode": dimension_key,
                        "description": "Amazon EC2 reserved Linux/UNIX",
                        "unit": "Hrs",
                        "beginRange": "0",
                        "endRange": "Inf",
                        "appliesTo": ["Linux", "Shared"],
                        "pricePerUnit": {"USD": amount}
                    }
                }
            }),
        );
    }
    source["terms"]["Reserved"][SKU] = Value::Object(reserved_terms);

    let normal_wire = bytes(&source);
    let reverse_wire = reverse_mixed_term_type_wire(&source);
    let normal_index = ingest_offer_file(Partition::Aws, region("us-east-1"), &normal_wire)
        .expect("canonical mixed term type order is accepted");
    let normal_offer = normal_index
        .sku(SKU, &aws_test_dimensions())
        .expect("complete SKU dimensions select the offer");
    let reverse_index = ingest_offer_file(Partition::Aws, region("us-east-1"), &reverse_wire)
        .expect("independent term types may have overlapping effective dates");
    let reverse_offer = reverse_index
        .sku(SKU, &aws_test_dimensions())
        .expect("complete SKU dimensions select the offer");
    let projection = |offer: &SkuOffer| {
        offer
            .rates()
            .iter()
            .map(|rate| {
                (
                    rate.term_type().to_owned(),
                    rate.effective_interval().starts_on(),
                    rate.effective_interval().ends_before(),
                    rate.offer_term_code().to_owned(),
                    rate.rate_code().to_owned(),
                    rate.description().to_owned(),
                    rate.amount().scaled_units(),
                    rate.amount().currency(),
                    rate.unit().to_owned(),
                    rate.begin_range().to_owned(),
                    rate.end_range().to_owned(),
                )
            })
            .collect::<Vec<_>>()
    };
    let normal_projection = projection(normal_offer);
    assert_eq!(normal_projection, projection(reverse_offer));
    for expected in [normal_offer, reverse_offer] {
        assert_eq!(expected.sku(), SKU);
        assert_eq!(expected.rates().len(), 4);

        let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
        let reserved_early = PriceDate::parse("2026-01-15").expect("valid reserved date");
        let late = PriceDate::parse(LATE_DATE).expect("valid late date");
        let reserved_late = PriceDate::parse("2026-02-15").expect("valid reserved date");
        let rates = [
            ("OnDemand", early, Some(late), EARLY_SCALED),
            (
                "Reserved",
                reserved_early,
                Some(reserved_late),
                2_100_000_000,
            ),
            ("OnDemand", late, None, LATE_SCALED),
            ("Reserved", reserved_late, None, 3_100_000_000),
        ];
        assert!(
            expected
                .rates()
                .iter()
                .map(|rate| (
                    rate.term_type(),
                    rate.effective_interval().starts_on(),
                    rate.effective_interval().ends_before(),
                    rate.amount().scaled_units(),
                ))
                .eq(rates)
        );
        assert_eq!(projection(expected), normal_projection);
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-01-10").expect("valid date"),
            &rates[..1],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-01-14").expect("valid date"),
            &rates[..1],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-01-15").expect("valid date"),
            &rates[..2],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-01-20").expect("valid date"),
            &rates[..2],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-01-31").expect("valid date"),
            &rates[..2],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-02-01").expect("valid date"),
            &rates[1..3],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-02-10").expect("valid date"),
            &rates[1..3],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-02-14").expect("valid date"),
            &rates[1..3],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-02-15").expect("valid date"),
            &rates[2..],
        );
        assert_term_rates_at(
            expected,
            PriceDate::parse("2026-02-20").expect("valid date"),
            &rates[2..],
        );
    }
}

#[test]
fn numeric_zero_infinite_tiers_project_to_scalar_rates() {
    use inventory_assessment::prices::p01::Money;

    for (begin, end, scalar_expected) in [
        ("0", "Inf", true),
        ("0.0", "Inf", true),
        ("0.0000000000", "Inf", true),
        ("0.1", "Inf", false),
        ("0", "100", false),
    ] {
        let mut doc: Value = serde_json::from_slice(DIGEST_ORACLE_OFFER).unwrap();
        let dim =
            &mut doc["terms"]["OnDemand"]["S"]["S.VALID"]["priceDimensions"]["S.VALID.hourly"];
        dim["beginRange"] = json!(begin);
        dim["endRange"] = json!(end);
        let bytes = serde_json::to_vec(&doc).unwrap();
        let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes).unwrap();
        let rate = &index.products()[0].rates()[0];
        assert_eq!(rate.begin_range(), begin);
        assert_eq!(rate.end_range(), end);
        assert_eq!(rate.as_rate().is_some(), scalar_expected, "{begin}..{end}");
        if scalar_expected {
            assert_eq!(
                rate.as_rate().unwrap().amount(),
                Money::new(100_000_000, Currency::USD)
            );
        }
    }
}
