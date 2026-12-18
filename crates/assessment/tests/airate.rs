use inventory_assessment::prices::{
    p01::{Currency, PriceDate},
    p02::{OfferListError, PriceIndex, PriceInstant, activate_offer_file, ingest_offer_file},
    rate::{RateQuery, RateResolveError, ResolvedRate, resolve_rate},
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};

const SKU: &str = "PMC9N5C923BP22G8";
const REGION: &str = "us-east-1";
const DIMENSIONS: [(&str, &str); 1] = [("regionCode", REGION)];
const EARLY_CODE: &str = "PMC9N5C923BP22G8.JRTCKXETXF.Hourly";
const LATE_CODE: &str = "PMC9N5C923BP22G8.6QCMYABX3D.Hourly";
const UPPER_TIER_CODE: &str = "PMC9N5C923BP22G8.HU7G6KETJZ.Hourly";
const OVERLAPPING_STANDARD_CODE: &str = "PMC9N5C923BP22G8.JRTCKXETXF.Hourly";
const OVERLAPPING_NO_UPFRONT_CODE: &str = "PMC9N5C923BP22G8.6QCMYABX3D.Hourly";

struct FixtureRate {
    code: &'static str,
    effective_date: &'static str,
    begin_range: &'static str,
    end_range: &'static str,
    amount: &'static str,
    purchase_option: &'static str,
}

const RATES: [FixtureRate; 3] = [
    FixtureRate {
        code: "JRTCKXETXF",
        effective_date: "2026-01-01T00:00:00Z",
        begin_range: "0",
        end_range: "10",
        amount: "0.096",
        purchase_option: "Standard",
    },
    FixtureRate {
        code: "6QCMYABX3D",
        effective_date: "2026-02-01T12:00:00Z",
        begin_range: "0",
        end_range: "10",
        amount: "0.104",
        purchase_option: "Standard",
    },
    FixtureRate {
        code: "HU7G6KETJZ",
        effective_date: "2026-01-01T00:00:00Z",
        begin_range: "10",
        end_range: "Inf",
        amount: "0.200",
        purchase_option: "Standard",
    },
];

const OVERLAPPING_RATES: [FixtureRate; 2] = [
    FixtureRate {
        code: "JRTCKXETXF",
        effective_date: "2026-01-01T00:00:00Z",
        begin_range: "0",
        end_range: "Inf",
        amount: "0.096",
        purchase_option: "Standard",
    },
    FixtureRate {
        code: "6QCMYABX3D",
        effective_date: "2026-01-01T00:00:00Z",
        begin_range: "0",
        end_range: "Inf",
        amount: "0.104",
        purchase_option: "No Upfront",
    },
];

fn fixture_bytes() -> Vec<u8> {
    fixture_bytes_for(&RATES)
}

fn fixture_bytes_for(rates: &[FixtureRate]) -> Vec<u8> {
    let mut offer_terms = Map::new();
    for rate in rates {
        let term_key = format!("{SKU}.{}", rate.code);
        let dimension_code = format!("{term_key}.Hourly");
        offer_terms.insert(
            term_key,
            json!({
                "sku": SKU,
                "offerTermCode": rate.code,
                "effectiveDate": rate.effective_date,
                "termAttributes": {"purchaseOption": rate.purchase_option},
                "priceDimensions": {
                    (dimension_code.clone()): {
                        "rateCode": dimension_code,
                        "description": "hourly usage",
                        "unit": "Hrs",
                        "beginRange": rate.begin_range,
                        "endRange": rate.end_range,
                        "appliesTo": [],
                        "pricePerUnit": {"USD": rate.amount}
                    }
                }
            }),
        );
    }
    let mut sku_terms = Map::new();
    sku_terms.insert(SKU.to_owned(), Value::Object(offer_terms));
    let mut terms = Map::new();
    terms.insert("OnDemand".to_owned(), Value::Object(sku_terms));
    let mut products = Map::new();
    products.insert(
        SKU.to_owned(),
        json!({
            "sku": SKU,
            "attributes": {
                "regionCode": REGION
            }
        }),
    );
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": Value::Object(products),
        "terms": Value::Object(terms)
    }))
    .expect("fixture serializes")
}

fn indexed() -> PriceIndex {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &fixture_bytes(),
    )
    .expect("fixture offers are valid")
}

fn instant(value: &str) -> PriceInstant {
    PriceInstant::parse(value).expect("fixture instant is valid")
}

fn query<'a>(
    region: &'a Region,
    dimensions: &'a [(&'a str, &'a str)],
    term_type: &'a str,
    dimension_code: &'a str,
    currency: Currency,
    at: PriceInstant,
    tier: u64,
) -> RateQuery<'a> {
    RateQuery {
        region,
        sku: SKU,
        dimensions,
        term_type,
        dimension_code,
        currency,
        at,
        tier,
    }
}

fn assert_rate(
    resolved: ResolvedRate<'_>,
    index: &PriceIndex,
    code: &str,
    amount: i128,
    begin_range: &str,
    end_range: &str,
) {
    let rate = resolved.rate();
    assert!(std::ptr::eq(resolved.source(), index));
    assert_eq!(resolved.offer().sku(), SKU);
    assert_eq!(rate.term_type(), "OnDemand");
    assert_eq!(rate.dimension_code(), code);
    assert_eq!(rate.amount().currency(), Currency::USD);
    assert_eq!(rate.amount().scaled_units(), amount);
    assert_eq!(rate.unit(), "Hrs");
    assert_eq!(rate.begin_range(), begin_range);
    assert_eq!(rate.end_range(), end_range);
}

#[test]
fn resolves_overlapping_rates_by_unique_dimension_code() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &fixture_bytes_for(&OVERLAPPING_RATES),
    )
    .expect("valid overlapping rate families are indexed");
    assert_eq!(index.rate_count(), 2);
    let offer = index
        .sku(SKU, &DIMENSIONS)
        .expect("the concrete SKU matches its unique region dimension");
    let overlapping = offer
        .rates_at(PriceDate::parse("2026-01-15").expect("fixture date is valid"))
        .collect::<Vec<_>>();
    assert_eq!(overlapping.len(), 2);
    assert!(
        overlapping
            .iter()
            .all(|rate| rate.begin_range() == "0" && rate.end_range() == "Inf")
    );

    let region = Region::parse(REGION).expect("fixture region is valid");
    let at = instant("2026-01-15T00:00:00Z");
    let standard = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            OVERLAPPING_STANDARD_CODE,
            Currency::USD,
            at,
            0,
        ),
    )
    .expect("the standard overlapping rate resolves independently");
    assert_rate(
        standard,
        &index,
        OVERLAPPING_STANDARD_CODE,
        960_000_000,
        "0",
        "Inf",
    );
    assert_eq!(standard.rate().offer_term_code(), "JRTCKXETXF");

    let no_upfront = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            OVERLAPPING_NO_UPFRONT_CODE,
            Currency::USD,
            at,
            0,
        ),
    )
    .expect("the no-upfront overlapping rate resolves independently");
    assert_rate(
        no_upfront,
        &index,
        OVERLAPPING_NO_UPFRONT_CODE,
        1_040_000_000,
        "0",
        "Inf",
    );
    assert_eq!(no_upfront.rate().offer_term_code(), "6QCMYABX3D");
}

#[test]
fn resolves_local_rate_across_effective_and_tier_boundaries() {
    let index = indexed();
    let original = index.clone();
    assert_eq!(
        index.source_date(),
        PriceDate::parse("2026-03-01").expect("fixture source date is valid")
    );
    let region = Region::parse(REGION).expect("fixture region is valid");
    let before_cutover = instant("2026-02-01T11:59:59Z");
    let cutover = instant("2026-02-01T12:00:00Z");
    let after_cutover = instant("2026-02-01T12:00:01Z");

    let early = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            EARLY_CODE,
            Currency::USD,
            instant("2026-01-01T00:00:00Z"),
            0,
        ),
    )
    .expect("the inclusive start of the early effective interval resolves");
    assert_rate(early, &index, EARLY_CODE, 960_000_000, "0", "10");
    assert_eq!(
        early.rate().effective_interval().starts_at(),
        instant("2026-01-01T00:00:00Z")
    );
    assert_eq!(early.rate().effective_interval().ends_at(), Some(cutover));

    let early_before_cutover = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            EARLY_CODE,
            Currency::USD,
            before_cutover,
            9,
        ),
    )
    .expect("the earlier dimension resolves while the later term is not yet effective");
    assert_rate(
        early_before_cutover,
        &index,
        EARLY_CODE,
        960_000_000,
        "0",
        "10",
    );
    assert!(matches!(
        resolve_rate(
            &index,
            query(
                &region,
                &DIMENSIONS,
                "OnDemand",
                LATE_CODE,
                Currency::USD,
                before_cutover,
                9,
            ),
        ),
        Err(RateResolveError::Unpriced)
    ));
    let late = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            LATE_CODE,
            Currency::USD,
            cutover,
            9,
        ),
    )
    .expect("the new term resolves at its exact effective instant");
    assert_rate(late, &index, LATE_CODE, 1_040_000_000, "0", "10");
    assert_eq!(late.rate().effective_interval().starts_at(), cutover);
    assert_eq!(late.rate().effective_interval().ends_at(), None);
    assert!(matches!(
        resolve_rate(
            &index,
            query(
                &region,
                &DIMENSIONS,
                "OnDemand",
                EARLY_CODE,
                Currency::USD,
                after_cutover,
                9,
            ),
        ),
        Err(RateResolveError::Unpriced)
    ));

    assert!(matches!(
        resolve_rate(
            &index,
            query(
                &region,
                &DIMENSIONS,
                "OnDemand",
                EARLY_CODE,
                Currency::USD,
                before_cutover,
                10,
            ),
        ),
        Err(RateResolveError::Unpriced)
    ));
    let upper_tier = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            UPPER_TIER_CODE,
            Currency::USD,
            before_cutover,
            10,
        ),
    )
    .expect("the adjacent tier includes its lower boundary");
    assert_rate(
        upper_tier,
        &index,
        UPPER_TIER_CODE,
        2_000_000_000,
        "10",
        "Inf",
    );
    assert_eq!(index, original);
}

#[test]
fn rejects_duplicate_sku_dimensions_without_fallback_and_recovers() {
    let index = indexed();
    let original = index.clone();
    let region = Region::parse(REGION).expect("fixture region is valid");
    let duplicate_dimensions = [
        ("instanceType", "m5.large"),
        ("regionCode", REGION),
        ("regionCode", REGION),
    ];
    let at = instant("2026-01-15T00:00:00Z");

    let valid = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            EARLY_CODE,
            Currency::USD,
            at,
            9,
        ),
    )
    .expect("the exact SKU and dimensions resolve before the adverse request");
    assert_rate(valid, &index, EARLY_CODE, 960_000_000, "0", "10");

    assert!(index.sku(SKU, &duplicate_dimensions).is_none());
    assert!(matches!(
        resolve_rate(
            &index,
            query(
                &region,
                &duplicate_dimensions,
                "OnDemand",
                EARLY_CODE,
                Currency::USD,
                at,
                9,
            ),
        ),
        Err(RateResolveError::Unpriced)
    ));

    let wrong_region = Region::parse("us-west-2").expect("fixture region is valid");
    assert!(matches!(
        resolve_rate(
            &index,
            query(
                &wrong_region,
                &DIMENSIONS,
                "OnDemand",
                EARLY_CODE,
                Currency::USD,
                at,
                9,
            ),
        ),
        Err(RateResolveError::RegionMismatch)
    ));

    let recovered = resolve_rate(
        &index,
        query(
            &region,
            &DIMENSIONS,
            "OnDemand",
            EARLY_CODE,
            Currency::USD,
            at,
            9,
        ),
    )
    .expect("a rejected request does not leave stale failure state");
    assert_rate(recovered, &index, EARLY_CODE, 960_000_000, "0", "10");
    assert_eq!(index, original);
}

#[test]
fn unmatched_term_dimension_currency_and_effective_date_are_unpriced() {
    let index = indexed();
    let region = Region::parse(REGION).expect("fixture region is valid");
    let at = instant("2026-01-15T00:00:00Z");
    for (term_type, dimension_code, currency, at) in [
        ("Reserved", EARLY_CODE, Currency::USD, at),
        ("OnDemand", "AIRATE-SKU.UNKNOWN.Hourly", Currency::USD, at),
        ("OnDemand", EARLY_CODE, Currency::EUR, at),
        (
            "OnDemand",
            EARLY_CODE,
            Currency::USD,
            instant("2025-12-31T23:59:59Z"),
        ),
    ] {
        assert!(matches!(
            resolve_rate(
                &index,
                query(
                    &region,
                    &DIMENSIONS,
                    term_type,
                    dimension_code,
                    currency,
                    at,
                    9,
                ),
            ),
            Err(RateResolveError::Unpriced)
        ));
    }
}

#[test]
fn rejected_activation_preserves_prior_source_and_resolution() {
    let bytes = fixture_bytes();
    let region = Region::parse(REGION).expect("fixture region is valid");
    let mut active = None;
    activate_offer_file(&mut active, Partition::Aws, region, &bytes)
        .expect("valid local price source activates");
    let original = active.as_ref().expect("active index exists").clone();

    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION).expect("fixture region is valid"),
            b"{",
        ),
        Err(OfferListError::Malformed),
    );
    assert_eq!(active.as_ref(), Some(&original));

    let index = active
        .as_ref()
        .expect("rejected activation preserves source");
    let query_region = Region::parse(REGION).expect("fixture region is valid");
    let resolved = resolve_rate(
        index,
        query(
            &query_region,
            &DIMENSIONS,
            "OnDemand",
            EARLY_CODE,
            Currency::USD,
            instant("2026-01-15T00:00:00Z"),
            9,
        ),
    )
    .expect("the prior verified price remains resolvable");
    assert_rate(resolved, index, EARLY_CODE, 960_000_000, "0", "10");
    assert_eq!(resolved.source(), &original);
    assert_eq!(index.publication_timestamp(), "2026-03-01T12:30:45Z");
}
