use std::fmt::Write as _;

use inventory_assessment::prices::{
    p01::Currency,
    p02::{
        MAX_DIMENSIONS_PER_PRODUCT, MAX_SKUS, OfferListError, PriceIndex, activate_offer_file,
        ingest_offer_file,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::json;

const INITIAL_PUBLICATION: &str = "2026-01-02T00:00:00Z";
const FRESH_PUBLICATION: &str = "2026-02-02T00:00:00Z";
const REENTRY_PUBLICATION: &str = "2026-03-02T00:00:00Z";
const TERM_TYPE_LIMIT: usize = 256;
const DIMENSIONS: [(&str, &str); 1] = [("regionCode", "us-east-1")];

fn activate(active: &mut Option<PriceIndex>, source: &str) -> Result<(), OfferListError> {
    let region = Region::parse("us-east-1").expect("valid fixture region");
    activate_offer_file(active, Partition::Aws, region, source.as_bytes())
}

fn offer_start(publication: &str) -> String {
    format!(r#"{{"formatVersion":"v1.0","publicationDate":"{publication}","products":{{"#)
}

fn single_sku_start(publication: &str) -> String {
    single_sku_start_for_region(publication, "us-east-1")
}

fn single_sku_start_for_region(publication: &str, region: &str) -> String {
    let mut source = offer_start(publication);
    write!(
        source,
        r#""S":{{"sku":"S","attributes":{{"regionCode":"{region}"}}}}}},"terms":{{"T":{{"S":{{"#,
    )
    .expect("write product and term start");
    source
}

fn write_term_start(source: &mut String, code: usize) {
    write!(
        source,
        r#""S.{code}":{{"sku":"S","offerTermCode":"{code}","effectiveDate":"2026-01-01","termAttributes":{{"#,
    )
    .expect("write term start");
}

fn write_term_end(source: &mut String, code: usize, prices: &str) {
    write!(
        source,
        concat!(
            r#"}},"priceDimensions":{{"S.{code}.D{code}":{{"rateCode":"S.{code}.D{code}","#,
            r#""description":"D","unit":"Hrs","beginRange":"0","endRange":"Inf","#,
            r#""appliesTo":[],"pricePerUnit":{{{prices}"#,
        ),
        code = code,
        prices = prices,
    )
    .expect("write term end");
    source.push_str("}}}}");
}

fn single_rate_offer(publication: &str, prices: &str) -> String {
    single_rate_offer_for_region(publication, "us-east-1", prices)
}

fn single_rate_offer_for_region(publication: &str, region: &str, prices: &str) -> String {
    let mut source = single_sku_start_for_region(publication, region);
    write_term_start(&mut source, 0);
    write_term_end(&mut source, 0, prices);
    source.push_str("}}}}");
    source
}

fn matching_product_without_terms(publication: &str) -> String {
    let mut source = offer_start(publication);
    source.push_str(r#""S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{}}"#);
    source
}

fn term_type_offer(publication: &str, term_types: usize, malformed_extra: bool) -> String {
    let mut source = single_sku_start(publication);
    write_term_start(&mut source, 0);
    write_term_end(&mut source, 0, r#""USD":"2""#);
    source.push_str("}}");
    for term_type in 1..term_types {
        write!(source, r#", "type{term_type}":{{"S":{{}}}}"#).expect("write empty term type");
    }
    if malformed_extra {
        source.push_str(r#", "extra":not-json"#);
    }
    source.push_str("}}");
    source
}

fn mixed_region_missing_terms(publication: &str) -> String {
    serde_json::to_string(&json!({
        "formatVersion": "v1.0",
        "publicationDate": publication,
        "products": {
            "S": {"sku": "S", "attributes": {"regionCode": "us-east-1"}},
            "W": {"sku": "W", "attributes": {"regionCode": "us-east-2"}}
        },
        "terms": {
            "OnDemand": {
                "W": {
                    "W.0": {
                        "sku": "W",
                        "offerTermCode": "0",
                        "effectiveDate": "2026-01-01",
                        "termAttributes": {},
                        "priceDimensions": {
                            "W.0.D0": {
                                "rateCode": "W.0.D0",
                                "description": "adjacent-region rate",
                                "unit": "Hrs",
                                "beginRange": "0",
                                "endRange": "Inf",
                                "appliesTo": [],
                                "pricePerUnit": {"USD": "2"}
                            }
                        }
                    }
                }
            }
        }
    }))
    .expect("mixed-region offer serializes")
}

fn assert_single_usd_rate(index: &PriceIndex, expected_amount: i128) {
    assert_eq!(index.rate_count(), 1);
    let offer = index.sku("S", &DIMENSIONS).expect("fixture SKU is indexed");
    let rate = offer.rates().first().expect("fixture rate is indexed");
    assert_eq!(rate.amount().currency(), Currency::USD);
    assert_eq!(rate.amount().scaled_units(), expected_amount);
}

fn reject_after_activation(source: &str, expected: OfferListError) -> Option<PriceIndex> {
    let mut active = None;
    let initial = single_rate_offer(INITIAL_PUBLICATION, r#""USD":"1""#);
    activate(&mut active, &initial).expect("initial offer activates");
    let original = active.as_ref().expect("initial offer is active").clone();
    assert_single_usd_rate(&original, 10_000_000_000);
    assert_eq!(activate(&mut active, source), Err(expected));
    assert_eq!(active.as_ref(), Some(&original));
    active
}

fn activate_fresh(mut active: Option<PriceIndex>, source: &str) -> PriceIndex {
    activate(&mut active, source).expect("valid replacement activates after rejection");
    let index = active.expect("replacement is active");
    assert_eq!(index.publication_timestamp(), FRESH_PUBLICATION);
    index
}

#[test]
fn duplicate_nested_usd_amount_rejects_without_replacing_the_active_index() {
    let duplicate = single_rate_offer(FRESH_PUBLICATION, r#""USD":"2","USD":"3""#);
    let active = reject_after_activation(&duplicate, OfferListError::Malformed);

    let fresh = single_rate_offer(FRESH_PUBLICATION, r#""USD":"3""#);
    let replacement = activate_fresh(active, &fresh);
    assert_single_usd_rate(&replacement, 30_000_000_000);
}

#[test]
fn matching_product_without_terms_rejects_activation_and_allows_recovery() {
    let mut active = None;
    let initial = single_rate_offer(INITIAL_PUBLICATION, r#""USD":"1""#);
    activate(&mut active, &initial).expect("initial offer activates");
    assert_single_usd_rate(
        active.as_ref().expect("initial offer is active"),
        10_000_000_000,
    );

    let incomplete = matching_product_without_terms(FRESH_PUBLICATION);
    assert_eq!(
        activate(&mut active, &incomplete),
        Err(OfferListError::Malformed)
    );
    let retained = active.as_ref().expect("initial offer remains active");
    assert_eq!(retained.publication_timestamp(), INITIAL_PUBLICATION);
    assert_single_usd_rate(retained, 10_000_000_000);

    let fresh = single_rate_offer(FRESH_PUBLICATION, r#""USD":"3""#);
    let replacement = activate_fresh(active, &fresh);
    assert_single_usd_rate(&replacement, 30_000_000_000);
}

#[test]
fn mixed_region_missing_terms_reject_without_replacing_active_prices_and_recover() {
    let mut active = None;
    let initial = single_rate_offer(INITIAL_PUBLICATION, r#""USD":"1""#);
    activate(&mut active, &initial).expect("initial regional offer activates");
    let original = active.as_ref().expect("initial offer is active").clone();

    assert_eq!(
        activate(&mut active, &mixed_region_missing_terms(FRESH_PUBLICATION),),
        Err(OfferListError::Malformed),
    );
    let retained = active
        .as_ref()
        .expect("rejection preserves the active offer");
    assert_eq!(retained, &original);
    assert_eq!(retained.publication_timestamp(), INITIAL_PUBLICATION);
    assert_single_usd_rate(retained, 10_000_000_000);

    let fresh = single_rate_offer(FRESH_PUBLICATION, r#""USD":"3""#);
    let replacement = activate_fresh(active, &fresh);
    assert_single_usd_rate(&replacement, 30_000_000_000);
}

#[test]
fn rates_in_a_nonmatching_product_remain_a_regional_miss() {
    let mut active = None;
    let initial = single_rate_offer(INITIAL_PUBLICATION, r#""USD":"1""#);
    activate(&mut active, &initial).expect("initial offer activates");
    let original = active.as_ref().expect("initial offer activates").clone();
    assert_single_usd_rate(&original, 10_000_000_000);

    let empty = format!(
        r#"{{"formatVersion":"v1.0","publicationDate":"{FRESH_PUBLICATION}","products":{{}},"terms":{{}}}}"#,
    );
    assert_eq!(
        activate(&mut active, &empty),
        Err(OfferListError::Malformed)
    );
    assert_eq!(active.as_ref(), Some(&original));

    let regional_miss =
        single_rate_offer_for_region(FRESH_PUBLICATION, "us-east-2", r#""USD":"2""#);
    activate(&mut active, &regional_miss).expect("regional miss is a valid offer file");

    let empty_index = active
        .as_ref()
        .expect("regional miss replaces the active index");
    assert_eq!(empty_index.publication_timestamp(), FRESH_PUBLICATION);
    assert!(empty_index.products().is_empty());
    assert_eq!(empty_index.rate_count(), 0);
    assert!(empty_index.sku("S", &DIMENSIONS).is_none());

    let reentry = single_rate_offer(REENTRY_PUBLICATION, r#""USD":"3""#);
    let mut inner_active = active;
    activate(&mut inner_active, &reentry).expect("valid offer reenters after regional miss");
    let replacement = inner_active.expect("reentry offer is active");
    assert_eq!(replacement.publication_timestamp(), REENTRY_PUBLICATION);
    assert_eq!(replacement.products().len(), 1);
    assert_single_usd_rate(&replacement, 30_000_000_000);
}

#[test]
fn term_type_limit_accepts_256_and_rejects_malformed_257th_before_decode() {
    let at_limit = term_type_offer(FRESH_PUBLICATION, TERM_TYPE_LIMIT, false);
    let mut active = None;
    activate(&mut active, &at_limit).expect("256 term types activate");
    let accepted = active.as_ref().expect("at-limit offer is active").clone();
    assert_eq!(accepted.publication_timestamp(), FRESH_PUBLICATION);
    assert_eq!(accepted.products().len(), 1);
    assert_eq!(accepted.rate_count(), 1);
    assert_single_usd_rate(&accepted, 20_000_000_000);

    let over_limit = term_type_offer(FRESH_PUBLICATION, TERM_TYPE_LIMIT, true);
    assert_eq!(
        activate(&mut active, &over_limit),
        Err(OfferListError::TooManyEntries),
    );
    assert_eq!(active.as_ref(), Some(&accepted));
}

#[test]
fn term_sku_limit_admits_max_skus_to_coverage_and_rejects_extra_before_decode() {
    let mut source = offer_start(FRESH_PUBLICATION);
    source.push_str(r#""S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}"#);
    for sku in 1..MAX_SKUS {
        write!(
            source,
            r#", "sku-{sku}":{{"sku":"sku-{sku}","attributes":{{"regionCode":"us-east-2"}}}}"#,
        )
        .expect("write product");
    }
    source.push_str(r#"},"terms":{"OnDemand":{"S":{"#);
    write_term_start(&mut source, 0);
    write_term_end(&mut source, 0, r#""USD":"2""#);
    source.push('}');
    for sku in 1..MAX_SKUS {
        write!(source, r#", "sku-{sku}":{{}}"#).expect("write empty term SKU map");
    }
    let at_limit = source.len();
    source.push_str("}}}");

    let mut active = None;
    let initial = single_rate_offer(INITIAL_PUBLICATION, r#""USD":"1""#);
    activate(&mut active, &initial).expect("initial offer activates");
    let accepted = active.as_ref().expect("initial offer is active").clone();
    assert_eq!(
        activate(&mut active, &source),
        Err(OfferListError::Malformed)
    );
    assert_eq!(active.as_ref(), Some(&accepted));

    source.truncate(at_limit);
    source.push_str(r#", "overflow":not-json}}}"#);
    assert_eq!(
        activate(&mut active, &source),
        Err(OfferListError::TooManyEntries),
    );
    assert_eq!(active.as_ref(), Some(&accepted));
}

#[test]
fn sku_dispatch_limit_counts_empty_term_maps_across_term_types() {
    let mut source = offer_start(FRESH_PUBLICATION);
    let mut dispatches = String::new();
    for sku in 0..999 {
        let separator = if sku == 0 { "" } else { "," };
        write!(
            source,
            r#"{separator}"{sku}":{{"sku":"{sku}","attributes":{{"regionCode":"us-east-2"}}}}"#,
        )
        .expect("write product");
        write!(dispatches, r#"{separator}"{sku}":{{}}"#).expect("write empty SKU map");
    }
    source.push_str(r#","S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"0":{"#);
    for sku in 0..999 {
        let owned_sku = sku.to_string();
        let (_, group) = super::publication::aws_scope::term_group(
            &owned_sku,
            "T",
            "2026-01-01T00:00:00Z",
            "Hrs",
            "1",
            &[],
        );
        write!(source, r#""{owned_sku}":{group},"#).expect("write regional rate");
    }
    source.push_str(r#""S":{"#);
    write_term_start(&mut source, 0);
    write_term_end(&mut source, 0, r#""USD":"2""#);
    source.push_str("}}");
    for term_type in 1..250 {
        write!(source, r#","{term_type}":{{{dispatches},"S":{{}}}}"#).expect("write term type");
    }
    let at_limit = source.len();
    source.push_str(r#","extra":{"S":{}}"#);
    source.push_str("}}");
    let active = reject_after_activation(&source, OfferListError::TooManyEntries);

    source.truncate(at_limit);
    source.push_str("}}");
    let replacement = activate_fresh(active, &source);
    assert_eq!(replacement.products().len(), 1);
    assert_single_usd_rate(&replacement, 20_000_000_000);
    assert!(replacement.sku("S", &DIMENSIONS).is_some());
    assert!(replacement.sku("0", &DIMENSIONS).is_none());
    assert!(replacement.sku("998", &DIMENSIONS).is_none());
}

#[test]
fn malformed_257th_dimension_is_rejected_by_the_dimension_quota() {
    let mut source = single_sku_start(FRESH_PUBLICATION);
    write_term_start(&mut source, 0);
    source.push_str(r#"},"priceDimensions":{"#);
    for dimension in 0..MAX_DIMENSIONS_PER_PRODUCT {
        let separator = if dimension == 0 { "" } else { "," };
        write!(
            source,
            concat!(
                r#"{separator}"S.0.D{dimension}":{{"rateCode":"S.0.D{dimension}","#,
                r#""description":"dimension","unit":"Hrs","beginRange":"0","#,
                r#""endRange":"Inf","appliesTo":[],"pricePerUnit":{{"USD":"1"}}}}"#,
            ),
            separator = separator,
            dimension = dimension,
        )
        .expect("write in-quota dimension");
    }
    write!(source, r#", "S.0.D{MAX_DIMENSIONS_PER_PRODUCT}":not-json"#,)
        .expect("write malformed over-quota dimension");
    source.push_str("}}}}}}");

    assert_eq!(
        ingest_offer_file(
            Partition::Aws,
            Region::parse("us-east-1").expect("valid region"),
            source.as_bytes(),
        ),
        Err(OfferListError::TooManyEntries),
    );
}

#[test]
fn product_dimensions_term_attributes_and_currency_rates_share_the_entry_limit() {
    const FULL_TERMS: usize = 968;
    const PRICES: &str = r#""USD":"1","EUR":"2""#;

    let mut attributes = String::from(r#""0":"x""#);
    for key in 1..253 {
        write!(attributes, r#","{key}":"x""#).expect("write attribute");
    }
    let tail_len = attributes.len();
    attributes.push_str(r#","253":"x","254":"x","255":"x""#);

    let mut source = single_sku_start(FRESH_PUBLICATION);
    for code in 0..FULL_TERMS {
        write_term_start(&mut source, code);
        source.push_str(&attributes);
        write_term_end(&mut source, code, PRICES);
        source.push(',');
    }
    write_term_start(&mut source, FULL_TERMS);
    source.push_str(attributes.get(..tail_len).expect("tail has 253 attributes"));
    let extra_start = source.len();
    source.push_str(r#","253":"x""#);
    let extra_end = source.len();
    write_term_end(&mut source, FULL_TERMS, PRICES);
    source.push_str("}}}}");
    let active = reject_after_activation(&source, OfferListError::TooManyEntries);

    source.replace_range(extra_start..extra_end, "");
    let replacement = activate_fresh(active, &source);
    let offer = replacement
        .sku("S", &DIMENSIONS)
        .expect("fixture SKU is indexed");
    let attribute_count: usize = offer
        .rates()
        .iter()
        .enumerate()
        .filter(|(_, rate)| rate.amount().currency() == Currency::USD)
        .map(|(position, _)| {
            offer
                .rate_metadata(position)
                .expect("fixture rate metadata is retained")
                .term_attributes()
                .len()
        })
        .sum();
    assert_eq!(offer.dimensions().len(), 1);
    assert_eq!(attribute_count, 248_061);
    assert_eq!(replacement.rate_count(), 1_938);
}
