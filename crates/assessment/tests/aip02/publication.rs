use super::*;
use inventory_assessment::prices::p02::{
    MAX_DIMENSIONS_PER_PRODUCT, MAX_OFFER_FILE_BYTES, MAX_RATES, PriceIndex,
};
use proptest::prelude::*;
use sha2::{Digest, Sha256};
#[path = "aws_scope.rs"]
pub(super) mod aws_scope;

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
fn matching_duplicate_dimension_is_not_selected() {
    let index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &accepted_bytes("0.096", "0.104"),
    )
    .expect("well-formed offer is indexed");
    let expected = index
        .products()
        .first()
        .expect("indexed product is retained");
    assert_eq!(index.sku(SKU, &aws_test_dimensions()), Some(expected));
    let duplicate = [
        ("instanceType", "m5.large"),
        ("instanceType", "m5.large"),
        ("operatingSystem", "Linux"),
        ("regionCode", "us-east-1"),
        ("operation", ""),
    ];
    assert!(index.sku(SKU, &duplicate).is_none());
    assert_eq!(index.sku(SKU, &aws_test_dimensions()), Some(expected));
}

#[test]
fn complete_dimensions_match_in_permuted_order() {
    let index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &accepted_bytes("0.096", "0.104"),
    )
    .expect("well-formed offer is indexed");
    let expected = index
        .products()
        .first()
        .expect("indexed product is retained");
    let mut permuted = aws_test_dimensions();
    permuted.reverse();

    let selected = index
        .sku(SKU, &permuted)
        .expect("permuted complete dimensions select the offer");
    assert_eq!(selected, expected);
    assert_eq!(selected.sku(), SKU);
    assert_eq!(selected.rates().len(), 2);
}

#[test]
fn maximum_dimensions_with_long_common_prefixes_reject_oversized_keys() {
    let common_prefix = "x".repeat(4_080);
    let mut source = document("0.096", "0.104");
    let long_dimensions = (0..251)
        .map(|index| {
            (
                format!("{common_prefix}-{index:03}"),
                format!("value-{index:03}"),
            )
        })
        .collect::<Vec<_>>();
    for (key, value) in &long_dimensions {
        source["products"][SKU]["attributes"][key] = json!(value);
    }

    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("indexed dimensions with a long common prefix are valid");
    let mut dimensions = long_dimensions
        .iter()
        .map(|(key, value)| (key.as_str(), value.as_str()))
        .collect::<Vec<_>>();
    dimensions.extend(aws_test_dimensions());
    assert_eq!(dimensions.len(), MAX_DIMENSIONS_PER_PRODUCT);
    dimensions.reverse();
    let selected = index
        .sku(SKU, &dimensions)
        .expect("permuted maximum-size dimensions select the offer");
    let expected = index
        .products()
        .first()
        .expect("indexed product is retained");
    assert_eq!(selected, expected);
    assert_eq!(selected.sku(), SKU);
    assert_eq!(selected.rates().len(), 2);

    let original_dimension = dimensions[0];
    let oversized_key = format!("{}-000", "x".repeat(4_096));
    dimensions[0] = (oversized_key.as_str(), original_dimension.1);
    assert!(index.sku(SKU, &dimensions).is_none());
    dimensions[0] = original_dimension;

    let repeated_dimension = dimensions[1];
    dimensions[0] = repeated_dimension;
    assert!(index.sku(SKU, &dimensions).is_none());
    dimensions[0] = (repeated_dimension.0, "conflicting-value");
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
            (
                key,
                if key == "regionCode" {
                    requested
                } else {
                    value
                },
            )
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
    let original = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &accepted_bytes("0.096", "0.104"),
    )
    .expect("initial offer");
    let mut active = Some(original.clone());
    for requested in ["us-east-1", "us-west-1"] {
        assert_activation_rejected(
            &mut active,
            &original,
            requested,
            &bytes(&source),
            OfferListError::Malformed,
            "missing terms outside the requested region",
        );
    }
    let (sku, terms) = aws_scope::term_group(
        "OTHER-SKU",
        "REGIONAL",
        "2026-12-01T00:00:00Z",
        "Hrs",
        "1",
        &[],
    );
    source["terms"]["OnDemand"][sku] = terms;
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))
        .expect("well-formed products from other regions are excluded");
    assert_eq!(index.products().len(), 1);
    assert_eq!(index.products()[0].sku(), SKU);
    assert_eq!(index.rate_count(), 2);
    assert!(index.sku(SKU, &aws_test_dimensions()).is_some());
    assert!(index.sku("OTHER-SKU", &[]).is_none());
}

fn assert_dated_rate_amounts(index: &PriceIndex, date: PriceDate, expected: &[(Currency, i128)]) {
    let offer = index
        .sku(SKU, &aws_test_dimensions())
        .expect("SKU is indexed");
    assert_eq!(offer.rates_at(date).count(), expected.len());
    for &(currency, scaled) in expected {
        assert!(offer.rates_at(date).any(|rate| {
            rate.effective_interval().starts_on() == date
                && rate.amount().currency() == currency
                && rate.amount().scaled_units() == scaled
        }));
    }
}

fn assert_activation_rejected(
    active: &mut Option<PriceIndex>,
    original: &PriceIndex,
    requested: &str,
    candidate: &[u8],
    expected: OfferListError,
    case: &str,
) {
    assert_eq!(
        activate_offer_file(active, Partition::Aws, region(requested), candidate),
        Err(expected),
        "{case}"
    );
    assert_eq!(active.as_ref(), Some(original), "{case}");
    assert_eq!(
        active.as_ref().map(PriceIndex::source_sha256),
        Some(original.source_sha256()),
    );
}

#[test]
fn corrupt_offer_activation_preserves_the_index_and_allows_replacement() {
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late = PriceDate::parse(LATE_DATE).expect("valid late date");
    let euro = Currency::parse("EUR").expect("valid currency");
    let mut source = document("0.096", "0.104");
    rate_dimension_mut(&mut source, "EFGHJRTCKXETXFAB", "Hrs")["pricePerUnit"]["EUR"] =
        json!("0.12");
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-1"),
        &bytes(&source),
    )
    .expect("initial USD and EUR offer is activated");
    let original = active.as_ref().expect("active offer").clone();
    assert_eq!(original.publication_timestamp(), PUBLICATION_DATE);
    assert_eq!(original.rate_count(), 3);
    assert_dated_rate_amounts(&original, early, &[(Currency::USD, EARLY_SCALED)]);
    assert_dated_rate_amounts(
        &original,
        late,
        &[(Currency::USD, LATE_SCALED), (euro, 1_200_000_000)],
    );

    let mut invalid_usd = document("0.201", "not-a-decimal");
    invalid_usd["publicationDate"] = json!("2026-03-02T12:30:45Z");
    let inner_invalid_usd = bytes(&invalid_usd);

    let fresh_publication = "2026-03-03T12:30:45Z";
    let mut fresh = document("0.302", "0.403");
    fresh["publicationDate"] = json!(fresh_publication);
    rate_dimension_mut(&mut fresh, "EFGHJRTCKXETXFAB", "Hrs")["pricePerUnit"]["EUR"] =
        json!("0.24");
    let replacement = bytes(&fresh);
    let (_, truncated) = replacement.split_last().expect("closing JSON delimiter");
    rate_dimension_mut(&mut fresh, "EFGHJRTCKXETXFAB", "Hrs")["pricePerUnit"]["EUR"] =
        json!("1.12345678901");
    let invalid_eur = bytes(&fresh);

    for (case, candidate, error) in [
        ("truncated JSON", truncated, OfferListError::Malformed),
        (
            "invalid late EUR",
            invalid_eur.as_slice(),
            OfferListError::InvalidPrice(PriceError::TooPrecise),
        ),
        (
            "invalid late USD",
            inner_invalid_usd.as_slice(),
            OfferListError::InvalidPrice(PriceError::InvalidDecimal),
        ),
    ] {
        assert_activation_rejected(&mut active, &original, "us-east-1", candidate, error, case);
    }

    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-1"),
        &replacement,
    )
    .expect("the valid replacement is activated after rejection");
    let next = active.as_ref().expect("replacement offer is active");
    assert_eq!(next.publication_timestamp(), fresh_publication);
    assert_eq!(
        next.source_date(),
        PriceDate::parse("2026-03-03").expect("valid source date")
    );
    assert_eq!(next.rate_count(), 3);
    assert_dated_rate_amounts(next, early, &[(Currency::USD, 3_020_000_000)]);
    let expected_replacement_digest: [u8; 32] = Sha256::digest(&replacement).into();
    assert_eq!(next.source_sha256(), &expected_replacement_digest);
    assert_dated_rate_amounts(
        next,
        late,
        &[(Currency::USD, 4_030_000_000), (euro, 2_400_000_000)],
    );

    let historical_publication = "2026-02-28T12:30:45Z";
    let mut historical = document("0.502", "0.603");
    historical["publicationDate"] = json!(historical_publication);
    let inner_historical = bytes(&historical);
    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-1"),
        &inner_historical,
    )
    .expect("an explicitly selected historical file replaces the active index");
    let restored = active.as_ref().expect("historical index is active");
    assert_eq!(restored.publication_timestamp(), historical_publication);
    assert_eq!(
        restored.source_date(),
        PriceDate::parse("2026-02-28").expect("valid historical date")
    );
    let expected_historical_digest: [u8; 32] = Sha256::digest(&inner_historical).into();
    assert_eq!(restored.source_sha256(), &expected_historical_digest);
    assert_dated_rate_amounts(restored, early, &[(Currency::USD, 5_020_000_000)]);
    assert_dated_rate_amounts(restored, late, &[(Currency::USD, 6_030_000_000)]);
}

#[test]
fn wrong_partition_requests_and_products_do_not_replace_the_active_offer() {
    let mut source = document("0.096", "0.104");
    let commercial = bytes(&source);
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-1"),
        &commercial,
    )
    .expect("commercial offer is activated");
    let original = active.as_ref().expect("active offer").clone();

    for other_region in ["eu-isoe-west-1", "eusc-de-east-1"] {
        assert_activation_rejected(
            &mut active,
            &original,
            other_region,
            &commercial,
            OfferListError::InvalidScope,
            "wrong partition in request",
        );

        source["products"][SKU]["attributes"]["regionCode"] = json!(other_region);
        assert_activation_rejected(
            &mut active,
            &original,
            "us-east-1",
            &bytes(&source),
            OfferListError::InvalidScope,
            "wrong partition in product",
        );
    }

    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-2"),
        &commercial,
    )
    .expect("a valid in-partition request can replace the offer even without a matching product");
    let index = active.as_ref().expect("empty regional index is active");
    assert_eq!(index.region().as_str(), "us-east-2");
    assert!(index.products().is_empty());
    assert_eq!(index.rate_count(), 0);
}

#[test]
fn raw_applies_to_entries_are_bounded_before_duplicate_values_are_removed() {
    let mut source = document("0.096", "0.104");
    source["terms"]["OnDemand"][SKU][&format!("{SKU}.ABCDJRTCKXETXFAB")]["priceDimensions"]
        [&format!("{SKU}.ABCDJRTCKXETXFAB.m5.large-Hrs")]["appliesTo"] =
        Value::Array(vec![json!("Linux"); MAX_RATES + 1]);
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source)),
        Err(OfferListError::TooManyEntries),
    );
}

#[test]
fn exact_offer_file_byte_limit_is_accepted_and_one_byte_over_is_rejected() {
    let mut source = bytes(&document("0.096", "0.104"));
    source.resize(MAX_OFFER_FILE_BYTES + 1, b' ');
    let (at_limit, _) = source.split_at(MAX_OFFER_FILE_BYTES);
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), at_limit)
        .expect("offer file at the byte limit is accepted");
    let mut active = None;
    activate_offer_file(&mut active, Partition::Aws, region("us-east-1"), at_limit)
        .expect("offer file at the byte limit activates");
    assert_eq!(active.as_ref(), Some(&index));
    let original = active.as_ref().expect("bounded offer is active").clone();
    assert_eq!(
        activate_offer_file(&mut active, Partition::Aws, region("us-east-1"), &source,),
        Err(OfferListError::FileTooLarge),
    );
    assert_eq!(active.as_ref(), Some(&original));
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

#[test]
fn china_and_govcloud_activation_preserves_partition_and_dated_lookup() {
    for (partition, region_code) in [
        (Partition::AwsCn, "cn-north-1"),
        (Partition::AwsUsGov, "us-gov-west-1"),
    ] {
        let mut source = document("0.096", "0.104");
        source["products"][SKU]["attributes"]["regionCode"] = json!(region_code);
        let inner_source = bytes(&source);
        assert!(inner_source.len() <= MAX_OFFER_FILE_BYTES);

        let mut active = None;
        activate_offer_file(&mut active, partition, region(region_code), &inner_source)
            .expect("partition-local offer activates");
        let index = active.as_ref().expect("offer index is active");
        assert_eq!(index.partition(), partition);
        assert_eq!(index.region().as_str(), region_code);
        assert_eq!(index.rate_count(), 2);
        let dimensions = aws_test_dimensions().map(|(key, value)| {
            (
                key,
                if key == "regionCode" {
                    region_code
                } else {
                    value
                },
            )
        });
        let offer = index
            .sku(SKU, &dimensions)
            .expect("partition-local product dimensions match");
        let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
        let late = PriceDate::parse(LATE_DATE).expect("valid late date");
        assert_term_rates_at(
            offer,
            early,
            &[("OnDemand", early, Some(late), EARLY_SCALED)],
        );
        assert_term_rates_at(offer, late, &[("OnDemand", late, None, LATE_SCALED)]);
    }
}

fn owner_term(code: &str, date: &str, amount: &str, dimension_key: &str) -> Value {
    json!({
        "sku": SKU,
        "offerTermCode": code,
        "effectiveDate": date,
        "termAttributes": {},
        "priceDimensions": {
            (dimension_key): {
                "rateCode": dimension_key,
                "description": "owner-prefix regression",
                "unit": "Hrs",
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": amount}
            }
        }
    })
}

fn owner_document(publication: &str, terms: &[(&str, &str, &str, &str)]) -> Value {
    let mut source = document("0.096", "0.104");
    source["publicationDate"] = json!(publication);
    let mut entries = serde_json::Map::new();
    for (code, date, amount, dimension_key) in terms {
        entries.insert(
            format!("{SKU}.{code}"),
            owner_term(code, date, amount, dimension_key),
        );
    }
    source["terms"]["OnDemand"][SKU] = Value::Object(entries);
    source
}

#[test]
fn scalar_prices_require_unrestricted_quantities_and_applicability()
-> Result<(), Box<dyn std::error::Error>> {
    for (begin, end, applies_to, eligible) in [
        ("20", "Inf", json!([]), false),
        ("0", "20", json!([]), false),
        ("0", "Inf", json!(["Linux"]), false),
        ("0", "Inf", json!([]), true),
    ] {
        let mut source = document("0.096", "0.104");
        let dimension = rate_dimension_mut(&mut source, "ABCDJRTCKXETXFAB", "Hrs");
        dimension["beginRange"] = json!(begin);
        dimension["endRange"] = json!(end);
        dimension["appliesTo"] = applies_to;
        let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&source))?;
        let offer = index
            .sku(SKU, &aws_test_dimensions())
            .ok_or("missing offer")?;
        let row = offer
            .rates_at(PriceDate::parse(EARLY_DATE)?)
            .next()
            .ok_or("missing early tier")?;
        assert_eq!(row.as_rate().is_some(), eligible);
    }
    Ok(())
}

#[test]
fn repeated_long_owner_and_short_declaration_reject_bad_component_then_recover() {
    let long_key = format!("{SKU}.t1.X.{SKU}.t1.X.hourly");
    let short_key = format!("{SKU}.t1.{SKU}.t1.hourly");
    let initial = owner_document(
        "2026-03-01T12:30:45Z",
        &[
            ("t1.X", EARLY_DATE, "0.01", &long_key),
            ("t1", LATE_DATE, "0.02", &short_key),
        ],
    );
    let initial_bytes = bytes(&initial);
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-1"),
        &initial_bytes,
    )
    .expect("repeated t1.X owner and shorter t1 declaration are valid");
    let original = active.as_ref().expect("initial index is active").clone();
    let dimensions = aws_test_dimensions();
    let offer = original
        .sku(SKU, &dimensions)
        .expect("initial SKU is indexed");
    let early = PriceDate::parse(EARLY_DATE).expect("valid early date");
    let late = PriceDate::parse(LATE_DATE).expect("valid late date");
    assert_eq!(original.rate_count(), 2);
    assert_term_rates_at(
        offer,
        early,
        &[("OnDemand", early, Some(late), 100_000_000)],
    );
    assert_term_rates_at(offer, late, &[("OnDemand", late, None, 200_000_000)]);

    let nested_foreign = format!("{SKU}.t1.{SKU}.t1.{SKU}.t2.hourly");
    let foreign = format!("{SKU}.t2.hourly");
    let ambiguous_key = format!("{SKU}.t1.X.hourly");
    let bad_component = format!("{SKU}.t1.X!.hourly");
    for invalid in [
        owner_document(
            "2026-03-02T12:30:45Z",
            &[
                ("t1", EARLY_DATE, "0.01", &nested_foreign),
                ("t2", LATE_DATE, "0.02", &foreign),
            ],
        ),
        owner_document(
            "2026-03-02T12:30:45Z",
            &[
                ("t1", EARLY_DATE, "0.01", &ambiguous_key),
                ("t1.X", LATE_DATE, "0.02", &ambiguous_key),
            ],
        ),
        owner_document(
            "2026-03-02T12:30:45Z",
            &[("t1.X!", LATE_DATE, "0.99", &bad_component)],
        ),
    ] {
        assert_eq!(
            activate_offer_file(
                &mut active,
                Partition::Aws,
                region("us-east-1"),
                &bytes(&invalid)
            ),
            Err(OfferListError::InconsistentSku),
        );
        assert_eq!(active.as_ref(), Some(&original));
    }

    let malformed_key = format!("{SKU}..t1.hourly");
    let malformed = owner_document(
        "2026-03-02T12:30:45Z",
        &[(".t1", LATE_DATE, "0.99", &malformed_key)],
    );
    let malformed_bytes = bytes(&malformed);
    assert_eq!(
        ingest_offer_file(Partition::Aws, region("us-east-1"), &malformed_bytes,),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            region("us-east-1"),
            &malformed_bytes,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(active.as_ref(), Some(&original));
    let retained = active
        .as_ref()
        .and_then(|index| index.sku(SKU, &dimensions))
        .expect("rejected input retains the accepted index");
    assert_term_rates_at(
        retained,
        early,
        &[("OnDemand", early, Some(late), 100_000_000)],
    );
    assert_term_rates_at(retained, late, &[("OnDemand", late, None, 200_000_000)]);

    let recovered_key = format!("{SKU}.RECOVERED.{SKU}.RECOVERED.hourly");
    let recovered = owner_document(
        "2026-03-03T12:30:45Z",
        &[("RECOVERED", "2026-03-03", "0.03", &recovered_key)],
    );
    activate_offer_file(
        &mut active,
        Partition::Aws,
        region("us-east-1"),
        &bytes(&recovered),
    )
    .expect("valid replacement activates after malformed input");
    let replacement = active.as_ref().expect("replacement is active");
    assert_eq!(replacement.publication_timestamp(), "2026-03-03T12:30:45Z");
    assert_eq!(replacement.rate_count(), 1);
    let replacement_offer = replacement
        .sku(SKU, &dimensions)
        .expect("replacement SKU is indexed");
    assert!(replacement_offer.rates_at(early).next().is_none());
    assert!(replacement_offer.rates_at(late).next().is_none());
    assert_term_rates_at(
        replacement_offer,
        PriceDate::parse("2026-03-03").expect("valid recovery date"),
        &[(
            "OnDemand",
            PriceDate::parse("2026-03-03").expect("valid recovery date"),
            None,
            300_000_000,
        )],
    );
}
