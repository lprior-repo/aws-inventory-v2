use inventory_assessment::prices::p01::{
    Currency, DecimalScaled, Money, PriceDate, PriceError, Unit, UsageQuantity,
};
use inventory_assessment::prices::p02::{PriceIndex, PriceInstant, ingest_offer_file};
use inventory_assessment::prices::quote::{
    ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason,
    price_item_quantity, resolve_item_rate_for_quantity,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};
use sha2::{Digest, Sha256};

const REGION: &str = "us-east-1";
const SKU: &str = "PMC9N5C923BP22G8";
const SECOND_SKU: &str = "ZQVCC2M69R4S79XS";
const SERVICE: &str = "AWSLambda";
const EARLY_CODE: &str = "JRTCKXETXF";
const LATE_CODE: &str = "6QCMYABX3D";
const EARLY_DIMENSION: &str = "PMC9N5C923BP22G8.JRTCKXETXF.SharedRate";
const LATE_DIMENSION: &str = "PMC9N5C923BP22G8.6QCMYABX3D.SharedRate";
const SECOND_DIMENSION: &str = "ZQVCC2M69R4S79XS.JRTCKXETXF.SharedRate";
const DIMENSIONS: [(&str, &str); 3] = [
    ("location", "US East (N. Virginia)"),
    ("regionCode", REGION),
    ("servicecode", SERVICE),
];
const TERM_ATTRIBUTES: [(&str, &str); 2] = [("operation", ""), ("purchaseOption", "Standard")];
const APPLICABLE_TO: [&str; 0] = [];

type FixtureRate<'a> = (&'a str, &'a str, &'a str, &'a str, &'a str, &'a str);

fn rate_term(sku: &str, fixture: FixtureRate<'_>) -> Value {
    let (code, effective, amount, unit, begin, end) = fixture;
    let term_key = format!("{sku}.{code}");
    let dimension_code = format!("{term_key}.SharedRate");
    json!({
        "sku": sku,
        "offerTermCode": code,
        "effectiveDate": effective,
        "termAttributes": {"operation": "", "purchaseOption": "Standard"},
        "priceDimensions": {
            (dimension_code.clone()): {
                "rateCode": dimension_code,
                "description": "AWS Lambda item rate",
                "unit": unit,
                "beginRange": begin,
                "endRange": end,
                "appliesTo": [],
                "pricePerUnit": {"USD": amount}
            }
        }
    })
}

fn sku_terms(sku: &str, rates: &[FixtureRate<'_>]) -> Value {
    Value::Object(Map::from_iter(rates.iter().map(|rate| {
        let (code, _, _, _, _, _) = rate;
        (format!("{sku}.{code}"), rate_term(sku, *rate))
    })))
}

fn offer_bytes(rates: &[FixtureRate<'_>], include_second_sku: bool) -> Vec<u8> {
    let products = [SKU, SECOND_SKU]
        .into_iter()
        .filter(|sku| *sku == SKU || include_second_sku)
        .map(|sku| {
            (
                sku.to_owned(),
                json!({
                    "sku": sku,
                    "attributes": {
                        "location": "US East (N. Virginia)",
                        "regionCode": REGION,
                        "servicecode": SERVICE
                    }
                }),
            )
        })
        .collect::<Map<_, _>>();
    let mut terms = Map::from_iter([(SKU.to_owned(), sku_terms(SKU, rates))]);
    if include_second_sku {
        terms.insert(
            SECOND_SKU.to_owned(),
            sku_terms(
                SECOND_SKU,
                &[(
                    EARLY_CODE,
                    "2026-01-01T00:00:00Z",
                    "0.096",
                    "Requests",
                    "0",
                    "Inf",
                )],
            ),
        );
    }
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": products,
        "terms": {"OnDemand": terms}
    }))
    .expect("test offer serializes")
}

fn index_for(rates: &[FixtureRate<'_>], include_second_sku: bool) -> (PriceIndex, Vec<u8>) {
    let source = offer_bytes(rates, include_second_sku);
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &source,
    )
    .expect("the producer accepts the fixture offer");
    (index, source)
}

fn query<'a>(
    region: &'a Region,
    candidates: &'a [RateCandidate<'a>],
    at: PriceInstant,
) -> ItemRateQuery<'a> {
    ItemRateQuery {
        partition: Partition::Aws,
        region,
        service_code: SERVICE,
        dimensions: &DIMENSIONS,
        candidates,
        term_attributes: &TERM_ATTRIBUTES,
        applicable_to: &APPLICABLE_TO,
        term_type: "OnDemand",
        currency: Currency::USD,
        at,
        tier: 0,
    }
}

fn instant(value: &str) -> PriceInstant {
    PriceInstant::parse(value).expect("fixture instant is valid")
}

fn candidates() -> [RateCandidate<'static>; 2] {
    [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_DIMENSION,
        },
        RateCandidate {
            sku: SECOND_SKU,
            dimension_code: SECOND_DIMENSION,
        },
    ]
}

fn quantity(unit: Unit) -> UsageQuantity {
    UsageQuantity::new(unit, DecimalScaled::from_scaled(10_000_000_000))
        .expect("one unit of usage is valid")
}

#[test]
fn item_price_uses_local_rate_and_recovers_after_rejections() {
    let rates = [(
        EARLY_CODE,
        "2026-01-01T00:00:00Z",
        "0.096",
        "Requests",
        "0",
        "Inf",
    )];
    let (index, source) = index_for(&rates, true);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidates = candidates();
    let valid = query(&region, &candidates[..1], instant("2026-01-15T00:00:00Z"));
    let priced = price_item_quantity(&index, valid, quantity(Unit::Requests))
        .expect("the known regional tier prices one request");
    assert_eq!(priced.selected().rate().dimension_code(), EARLY_DIMENSION);
    assert_eq!(
        priced.priced().amount(),
        Money::new(960_000_000, Currency::USD)
    );
    assert_eq!(priced.source().region(), &region);
    assert_eq!(
        priced.source().source_date(),
        PriceDate::parse("2026-03-01").expect("fixture source date is valid")
    );
    assert_eq!(
        priced.source().publication_timestamp(),
        "2026-03-01T12:30:45Z"
    );
    let expected_digest: [u8; 32] = Sha256::digest(&source).into();
    assert_eq!(priced.source().source_sha256(), &expected_digest);

    let duplicate_term_keys = [("operation", ""), ("operation", "")];
    let mut invalid_term = valid;
    invalid_term.term_attributes = &duplicate_term_keys;
    assert_eq!(
        price_item_quantity(&index, invalid_term, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::TermAbsent
        )))
    );
    let recovered = price_item_quantity(&index, valid, quantity(Unit::Requests))
        .expect("valid pricing recovers after an invalid term query");
    assert_eq!(
        recovered.priced().amount(),
        Money::new(960_000_000, Currency::USD)
    );

    assert_eq!(
        price_item_quantity(
            &index,
            query(&region, &candidates, instant("2026-01-15T00:00:00Z")),
            quantity(Unit::Requests),
        )
        .map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::AmbiguousSku
        )))
    );
    let recovered_after_ambiguity = price_item_quantity(&index, valid, quantity(Unit::Requests))
        .expect("valid pricing recovers after ambiguous SKU rejection");
    assert_eq!(
        recovered_after_ambiguity.priced().amount(),
        Money::new(960_000_000, Currency::USD)
    );
}

#[test]
fn item_price_preserves_typed_partition_region_and_missing_rate_failures() {
    let rates = [(
        EARLY_CODE,
        "2026-01-01T00:00:00Z",
        "0.096",
        "Requests",
        "0",
        "10",
    )];
    let (index, _) = index_for(&rates, false);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidate = candidates()[0];
    let only_candidate = [candidate];
    let at = instant("2026-01-15T00:00:00Z");
    let valid = query(&region, &only_candidate, at);
    let mut wrong_partition = valid;
    wrong_partition.partition = Partition::AwsCn;
    assert_eq!(
        price_item_quantity(&index, wrong_partition, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::Selection(
            ItemRateError::PartitionMismatch
        ))
    );
    let wrong_region = Region::parse("us-east-2").expect("fixture region is valid");
    assert_eq!(
        price_item_quantity(
            &index,
            query(&wrong_region, &[candidate], at),
            quantity(Unit::Requests)
        )
        .map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::RegionAbsent))
    );
    let unknown_sku = [RateCandidate {
        sku: "UNKNOWN",
        ..candidate
    }];
    assert_eq!(
        price_item_quantity(
            &index,
            query(&region, &unknown_sku, at),
            quantity(Unit::Requests)
        )
        .map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::SkuAbsent
        )))
    );
    let unknown_dimension = [RateCandidate {
        dimension_code: "UNKNOWN.RATE",
        ..candidate
    }];
    assert_eq!(
        price_item_quantity(
            &index,
            query(&region, &unknown_dimension, at),
            quantity(Unit::Requests)
        )
        .map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::UnknownDimension
        )))
    );
    let mut unknown_term = valid;
    unknown_term.term_type = "Reserved";
    assert_eq!(
        price_item_quantity(&index, unknown_term, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::TermAbsent
        )))
    );
    let mut unknown_currency = valid;
    unknown_currency.currency = Currency::EUR;
    assert_eq!(
        price_item_quantity(&index, unknown_currency, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::CurrencyAbsent
        )))
    );
    let mut unknown_tier = valid;
    unknown_tier.tier = 10;
    assert_eq!(
        price_item_quantity(&index, unknown_tier, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::TierAbsent
        )))
    );
    let before_effective = query(&region, &only_candidate, instant("2025-12-31T23:59:59Z"));
    assert_eq!(
        price_item_quantity(&index, before_effective, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::EffectiveDateAbsent
        )))
    );
}

#[test]
fn item_price_rejects_empty_or_oversized_candidate_sets() {
    let rates = [(
        EARLY_CODE,
        "2026-01-01T00:00:00Z",
        "0.096",
        "Requests",
        "0",
        "Inf",
    )];
    let (index, _) = index_for(&rates, false);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidate_pool = candidates();
    let valid = query(
        &region,
        &candidate_pool[..1],
        instant("2026-01-15T00:00:00Z"),
    );
    let no_candidates = [];
    assert_eq!(
        price_item_quantity(
            &index,
            query(&region, &no_candidates, valid.at),
            quantity(Unit::Requests),
        )
        .map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::SkuAbsent
        )))
    );
    let too_many = [
        candidates()[0],
        candidates()[1],
        RateCandidate {
            sku: "THIRD",
            dimension_code: "THIRD.RATE",
        },
        RateCandidate {
            sku: "FOURTH",
            dimension_code: "FOURTH.RATE",
        },
    ];
    assert_eq!(
        price_item_quantity(
            &index,
            query(&region, &too_many, valid.at),
            quantity(Unit::Requests),
        )
        .map(|_| ()),
        Err(ItemPricingError::Selection(
            ItemRateError::TooManyCandidates
        ))
    );
}

#[test]
fn item_price_rejects_negative_quantity_then_recovers() {
    let rates = [(
        EARLY_CODE,
        "2026-01-01T00:00:00Z",
        "0.096",
        "Requests",
        "0",
        "Inf",
    )];
    let (index, _) = index_for(&rates, false);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let candidate = [candidates()[0]];
    let valid = query(&region, &candidate, instant("2026-01-15T00:00:00Z"));
    assert_eq!(
        UsageQuantity::new(Unit::Requests, DecimalScaled::from_scaled(-1)),
        Err(PriceError::NegativeQuantity)
    );
    let priced = price_item_quantity(&index, valid, quantity(Unit::Requests))
        .expect("a valid request prices after negative usage is rejected");
    assert_eq!(
        priced.priced().amount(),
        Money::new(960_000_000, Currency::USD)
    );
}

#[test]
fn item_pricing_selects_coeffective_same_sku_dimension_by_quantity_unit() {
    let rates = [
        (
            EARLY_CODE,
            "2026-01-01T00:00:00Z",
            "0.096",
            "Hrs",
            "0",
            "Inf",
        ),
        (
            LATE_CODE,
            "2026-01-01T00:00:00Z",
            "0.104",
            "Requests",
            "0",
            "Inf",
        ),
    ];
    let (index, _) = index_for(&rates, false);
    assert_eq!(index.rate_count(), 2);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let dimensions = [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_DIMENSION,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: LATE_DIMENSION,
        },
    ];
    let request = query(&region, &dimensions, instant("2026-01-15T00:00:00Z"));
    let request_price = price_item_quantity(&index, request, quantity(Unit::Requests))
        .expect("request units select the compatible co-effective dimension");
    assert_eq!(
        request_price.selected().candidate().dimension_code,
        LATE_DIMENSION
    );
    assert_eq!(
        request_price.priced().amount(),
        Money::new(1_040_000_000, Currency::USD)
    );
    let hours_price = price_item_quantity(&index, request, quantity(Unit::Hours))
        .expect("hour units select the other compatible co-effective dimension");
    assert_eq!(
        hours_price.selected().candidate().dimension_code,
        EARLY_DIMENSION
    );
    assert_eq!(hours_price.priced().unit(), Unit::Hours);
}

#[test]
fn item_pricing_selects_unit_compatible_tier_at_both_range_boundaries() {
    let rates = [
        (
            EARLY_CODE,
            "2026-01-01T00:00:00Z",
            "0.096",
            "Hrs",
            "0",
            "10",
        ),
        (
            LATE_CODE,
            "2026-01-01T00:00:00Z",
            "0.104",
            "Requests",
            "10",
            "Inf",
        ),
    ];
    let (index, _) = index_for(&rates, false);
    assert_eq!(index.rate_count(), 2);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let dimensions = [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_DIMENSION,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: LATE_DIMENSION,
        },
    ];
    let base = query(&region, &dimensions, instant("2026-01-15T00:00:00Z"));
    let at_tier = |tier| ItemRateQuery { tier, ..base };
    let lower = resolve_item_rate_for_quantity(&index, at_tier(9), Unit::Hours)
        .expect("tier 9 selects the Hours row");
    assert_eq!(lower.candidate().dimension_code, EARLY_DIMENSION);
    assert_eq!(lower.rate().begin_range(), "0");
    assert_eq!(lower.rate().end_range(), "10");
    let upper = resolve_item_rate_for_quantity(&index, at_tier(10), Unit::Requests)
        .expect("tier 10 selects the Requests row at its inclusive start");
    assert_eq!(upper.candidate().dimension_code, LATE_DIMENSION);
    assert_eq!(upper.rate().begin_range(), "10");
    assert_eq!(upper.rate().end_range(), "Inf");
    assert_eq!(
        resolve_item_rate_for_quantity(&index, at_tier(9), Unit::Requests).map(|_| ()),
        Err(ItemRateError::UnitMismatch)
    );
    assert_eq!(
        resolve_item_rate_for_quantity(&index, at_tier(10), Unit::Hours).map(|_| ()),
        Err(ItemRateError::UnitMismatch)
    );
    assert_eq!(
        price_item_quantity(&index, at_tier(9), quantity(Unit::Hours)).map(|_| ()),
        Err(ItemPricingError::ProgressiveTierTotalRequired)
    );
    assert_eq!(
        price_item_quantity(&index, at_tier(10), quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::ProgressiveTierTotalRequired)
    );
}

#[test]
fn item_pricing_switches_terms_at_cutover() {
    let rates = [
        (
            EARLY_CODE,
            "2026-01-01T00:00:00Z",
            "0.096",
            "Requests",
            "0",
            "Inf",
        ),
        (
            LATE_CODE,
            "2026-02-01T12:00:00Z",
            "0.104",
            "Requests",
            "0",
            "Inf",
        ),
    ];
    let (index, _) = index_for(&rates, false);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let dimensions = [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_DIMENSION,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: LATE_DIMENSION,
        },
    ];
    let before = price_item_quantity(
        &index,
        query(&region, &dimensions[..1], instant("2026-02-01T11:59:59Z")),
        quantity(Unit::Requests),
    )
    .expect("early rate remains effective immediately before cutover");
    assert_eq!(before.selected().rate().offer_term_code(), EARLY_CODE);
    let at = price_item_quantity(
        &index,
        query(&region, &dimensions[1..], instant("2026-02-01T12:00:00Z")),
        quantity(Unit::Requests),
    )
    .expect("late rate starts inclusively at cutover");
    assert_eq!(at.selected().rate().offer_term_code(), LATE_CODE);
    assert_eq!(
        at.priced().amount(),
        Money::new(1_040_000_000, Currency::USD)
    );
    let after = price_item_quantity(
        &index,
        query(&region, &dimensions[1..], instant("2026-02-01T12:00:01Z")),
        quantity(Unit::Requests),
    )
    .expect("late rate remains effective after cutover");
    assert_eq!(after.selected().rate().offer_term_code(), LATE_CODE);
}

/// Fallible equality check for Result-returning tests: a mismatch returns an
/// informative error carrying the actual and expected values instead of
/// panicking. Expectations are identical to the assert_eq! they replace.
fn check_eq<T: PartialEq + std::fmt::Debug>(
    what: &str,
    actual: T,
    expected: T,
) -> Result<(), Box<dyn std::error::Error>> {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("check '{what}' failed: actual={actual:?}, expected={expected:?}").into())
    }
}

/// Fallible inequality check: identical values return an informative error.
fn check_ne<T: PartialEq + std::fmt::Debug>(
    what: &str,
    left: T,
    right: T,
) -> Result<(), Box<dyn std::error::Error>> {
    if left != right {
        Ok(())
    } else {
        Err(format!("check '{what}' failed: both sides were {left:?}").into())
    }
}

#[test]
fn item_pricing_reports_unmatched_dimensions_then_recovers_when_applicability_admits_dimension()
-> Result<(), Box<dyn std::error::Error>> {
    let rates = [(
        EARLY_CODE,
        "2026-01-01T00:00:00Z",
        "0.096",
        "Requests",
        "0",
        "Inf",
    )];
    let mut source = serde_json::from_slice::<Value>(&offer_bytes(&rates, false))?;
    let term_key = format!("{SKU}.{EARLY_CODE}");
    let dimension_key = format!("{term_key}.SharedRate");
    let dimensions = source
        .get_mut("terms")
        .and_then(|terms| terms.get_mut("OnDemand"))
        .and_then(|on_demand| on_demand.get_mut(SKU))
        .and_then(|sku_terms| sku_terms.get_mut(&term_key))
        .and_then(|term| term.get_mut("priceDimensions"))
        .and_then(|price_dimensions| price_dimensions.get_mut(&dimension_key))
        .and_then(|dimension| dimension.get_mut("appliesTo"))
        .ok_or("fixture price dimension appliesTo is present")?;
    *dimensions = json!(["Linux"]);
    let bytes = serde_json::to_vec(&source)?;
    let region = Region::parse(REGION)?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &bytes)?;
    check_eq("restricted index rate count", index.rate_count(), 1)?;

    let candidate = [RateCandidate {
        sku: SKU,
        dimension_code: EARLY_DIMENSION,
    }];
    let mut refused = query(&region, &candidate, instant("2026-01-15T00:00:00Z"));
    refused.applicable_to = &[];
    check_eq(
        "empty applicability refuses resolution",
        resolve_item_rate_for_quantity(&index, refused, Unit::Requests).map(|_| ()),
        Err(ItemRateError::Unpriced(UnpricedReason::UnmatchedDimensions)),
    )?;
    check_eq(
        "empty applicability refuses pricing",
        price_item_quantity(&index, refused, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::UnmatchedDimensions,
        ))),
    )?;

    let windows = ["Windows"];
    refused.applicable_to = &windows;
    check_eq(
        "wrong platform refuses resolution",
        resolve_item_rate_for_quantity(&index, refused, Unit::Requests).map(|_| ()),
        Err(ItemRateError::Unpriced(UnpricedReason::UnmatchedDimensions)),
    )?;

    let linux = ["Linux"];
    let admitted = ItemRateQuery {
        applicable_to: &linux,
        ..refused
    };
    // Applicability exactly naming the required platform selects the restricted
    // rate, but a platform-scoped rate is not a plain shared rate, so quoting it
    // must report UnsupportedRate rather than silently pricing it.
    let resolved = resolve_item_rate_for_quantity(&index, admitted, Unit::Requests)?;
    check_eq(
        "admitted candidate dimension",
        resolved.candidate().dimension_code,
        EARLY_DIMENSION,
    )?;
    check_eq(
        "admitted offer term code",
        resolved.rate().offer_term_code(),
        EARLY_CODE,
    )?;
    check_eq("admitted rate unit", resolved.rate().unit(), "Requests")?;
    check_eq("admitted begin range", resolved.rate().begin_range(), "0")?;
    check_eq("admitted end range", resolved.rate().end_range(), "Inf")?;
    check_eq(
        "platform-scoped rate is not silently priced",
        price_item_quantity(&index, admitted, quantity(Unit::Requests)).map(|_| ()),
        Err(ItemPricingError::UnsupportedRate),
    )?;

    // Recovery: a plain offer without the platform restriction, independently
    // ingested, prices the same term, date, tier, region and currency at the
    // exact rate; the restricted index cannot serve it.
    let plain_bytes = offer_bytes(&rates, false);
    let plain_index = ingest_offer_file(Partition::Aws, region.clone(), &plain_bytes)?;
    check_eq("plain index rate count", plain_index.rate_count(), 1)?;
    let unrestricted = ItemRateQuery {
        applicable_to: &APPLICABLE_TO,
        ..refused
    };
    let priced = price_item_quantity(&plain_index, unrestricted, quantity(Unit::Requests))?;
    check_eq(
        "priced dimension code",
        priced.selected().rate().dimension_code(),
        EARLY_DIMENSION,
    )?;
    check_eq(
        "priced offer term code",
        priced.selected().rate().offer_term_code(),
        EARLY_CODE,
    )?;
    check_eq(
        "priced amount",
        priced.priced().amount(),
        Money::new(960_000_000, Currency::USD),
    )?;
    check_eq("priced source region", priced.source().region(), &region)?;
    check_eq(
        "priced source date",
        priced.source().source_date(),
        PriceDate::parse("2026-03-01")?,
    )?;
    check_eq(
        "priced publication timestamp",
        priced.source().publication_timestamp(),
        "2026-03-01T12:30:45Z",
    )?;
    let plain_digest: [u8; 32] = Sha256::digest(&plain_bytes).into();
    let restricted_digest: [u8; 32] = Sha256::digest(&bytes).into();
    check_eq(
        "priced source digest",
        priced.source().source_sha256(),
        &plain_digest,
    )?;
    check_ne(
        "restricted and plain digests differ",
        plain_digest,
        restricted_digest,
    )?;

    let recovered = price_item_quantity(&plain_index, unrestricted, quantity(Unit::Requests))?;
    check_eq(
        "recovered dimension code",
        recovered.selected().rate().dimension_code(),
        EARLY_DIMENSION,
    )?;
    check_eq(
        "recovered amount",
        recovered.priced().amount(),
        Money::new(960_000_000, Currency::USD),
    )?;
    check_eq(
        "recovered source digest",
        recovered.source().source_sha256(),
        &plain_digest,
    )?;

    let mixed = [
        RateCandidate {
            sku: "UNKNOWN",
            dimension_code: "UNKNOWN.RATE",
        },
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_DIMENSION,
        },
    ];
    let mut both = ItemRateQuery {
        candidates: &mixed,
        ..refused
    };
    both.applicable_to = &[];
    check_eq(
        "unknown candidate does not mask unmatched dimensions",
        resolve_item_rate_for_quantity(&index, both, Unit::Requests).map(|_| ()),
        Err(ItemRateError::Unpriced(UnpricedReason::UnmatchedDimensions)),
    )?;
    Ok(())
}

#[test]
fn item_pricing_rejects_same_sku_dimension_ambiguity_in_both_orders() {
    let rates = [
        (
            EARLY_CODE,
            "2026-01-01T00:00:00Z",
            "0.096",
            "Requests",
            "0",
            "Inf",
        ),
        (
            LATE_CODE,
            "2026-01-01T00:00:00Z",
            "0.104",
            "Requests",
            "0",
            "Inf",
        ),
    ];
    let mut source = serde_json::from_slice::<Value>(&offer_bytes(&rates, false))
        .expect("fixture offer bytes parse");
    for (code, applies_to) in [(EARLY_CODE, "Linux"), (LATE_CODE, "Windows")] {
        let term_key = format!("{SKU}.{code}");
        let dimension_key = format!("{term_key}.SharedRate");
        source["terms"]["OnDemand"][SKU][&term_key]["priceDimensions"][&dimension_key]["appliesTo"] =
            json!([applies_to]);
    }
    let bytes = serde_json::to_vec(&source).expect("fixture offer serializes");
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).expect("fixture region is valid"),
        &bytes,
    )
    .expect("distinct applicability offers form a producer-valid source");
    assert_eq!(index.rate_count(), 2);
    let region = Region::parse(REGION).expect("fixture region is valid");
    let ordered = [
        RateCandidate {
            sku: SKU,
            dimension_code: EARLY_DIMENSION,
        },
        RateCandidate {
            sku: SKU,
            dimension_code: LATE_DIMENSION,
        },
    ];
    let applicable_to = ["Linux", "Windows"];
    for candidates in [ordered, [ordered[1], ordered[0]]] {
        let mut request = query(&region, &candidates, instant("2026-01-15T00:00:00Z"));
        request.applicable_to = &applicable_to;
        assert_eq!(
            price_item_quantity(&index, request, quantity(Unit::Requests),).map(|_| ()),
            Err(ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::AmbiguousDimension
            )))
        );
    }
}
