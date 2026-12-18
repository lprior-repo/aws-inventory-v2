use super::*;
use inventory_assessment::prices::{p01::Money, p02::PriceInstant};
use serde_json::Map;

const S3_TRANSFER_SKU: &str = "RPCW3TB93359F6M4";
const LAMBDA_ANY_SKU: &str = "ZQVCC2M69R4S79XS";
const LAMBDA_HOURS_SKU: &str = "PMC9N5C923BP22G8";
const LAMBDA_EMPTY_SHARED_SKU: &str = "LAMBDA-ANY-EMPTY-APPLIES";
const LAMBDA_OTHER_REGION_SKU: &str = "LAMBDA-OHIO-ADJACENT";
const RDS_RESERVED_SKU: &str = "D2WAMKE3KNN367FD";
const RDS_RESERVED_TERM: &str = "HU7G6KETJZ";
const S3_RATE_DATE: &str = "2026-12-01";
const LAMBDA_RATE_DATE: &str = "2026-12-01";

fn product(sku: &str, attributes: Value) -> (String, Value) {
    (
        sku.to_owned(),
        json!({"sku": sku, "attributes": attributes}),
    )
}

fn term(sku: &str, code: &str, date: &str, unit: &str, amount: &str, applies_to: &[&str]) -> Value {
    let term_key = format!("{sku}.{code}");
    let dimension_key = format!("{term_key}.SharedRate");
    json!({
        "sku": sku,
        "offerTermCode": code,
        "effectiveDate": date,
        "termAttributes": {},
        "priceDimensions": {
            (dimension_key.clone()): {
                "rateCode": dimension_key,
                "description": "AWS public price-list rate",
                "unit": unit,
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": applies_to,
                "pricePerUnit": {"USD": amount}
            }
        }
    })
}

pub(crate) fn term_group(
    sku: &str,
    code: &str,
    date: &str,
    unit: &str,
    amount: &str,
    applies_to: &[&str],
) -> (String, Value) {
    (
        sku.to_owned(),
        Value::Object(Map::from_iter([(
            format!("{sku}.{code}"),
            term(sku, code, date, unit, amount, applies_to),
        )])),
    )
}

fn offer_document(products: Map<String, Value>, terms: Map<String, Value>) -> Vec<u8> {
    bytes(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-15T00:00:00Z",
        "products": products,
        "terms": {"OnDemand": terms}
    }))
}

#[test]
fn interregion_transfer_cannot_price_a_loopback() {
    let initial = accepted_bytes("0.096", "0.104");
    let original =
        ingest_offer_file(Partition::Aws, region("us-east-1"), &initial).expect("initial rates");
    let mut active = Some(original.clone());
    for direction in ["InterRegion Inbound", "InterRegion Outbound"] {
        let products = Map::from_iter([product(
            S3_TRANSFER_SKU,
            json!({
                "fromRegionCode": "us-east-1",
                "toRegionCode": "us-east-1",
                "transferType": direction
            }),
        )]);
        let terms = Map::from_iter([term_group(
            S3_TRANSFER_SKU,
            "T",
            "2026-12-01T00:00:00Z",
            "GB",
            "1",
            &[],
        )]);
        assert_activation_rejected(
            &mut active,
            &original,
            "us-east-1",
            &offer_document(products, terms),
            OfferListError::InvalidScope,
            direction,
        );
    }
}

fn rds_reserved_quantity_offer(begin_range: Option<&str>, end_range: Option<&str>) -> Vec<u8> {
    let term_key = format!("{RDS_RESERVED_SKU}.{RDS_RESERVED_TERM}");
    let dimension_key = format!("{term_key}.Upfront");
    let mut dimension = json!({
        "rateCode": dimension_key,
        "description": "RDS Reserved upfront fee",
        "unit": "Quantity",
        "appliesTo": [],
        "pricePerUnit": {"USD": "34164"}
    });
    if let Some(begin) = begin_range {
        dimension["beginRange"] = json!(begin);
    }
    if let Some(end) = end_range {
        dimension["endRange"] = json!(end);
    }
    let dimensions = Map::from_iter([(dimension_key, dimension)]);
    let term = json!({
        "sku": RDS_RESERVED_SKU,
        "offerTermCode": RDS_RESERVED_TERM,
        "effectiveDate": "2026-12-15T22:33:19Z",
        "termAttributes": {},
        "priceDimensions": dimensions
    });
    let sku_terms = Map::from_iter([(term_key, term)]);
    let terms_by_sku = Map::from_iter([(RDS_RESERVED_SKU.to_owned(), Value::Object(sku_terms))]);
    let terms = Map::from_iter([("Reserved".to_owned(), Value::Object(terms_by_sku))]);
    let products = Map::from_iter([product(
        RDS_RESERVED_SKU,
        json!({"regionCode": "us-east-1"}),
    )]);
    bytes(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-12-15T00:00:00Z",
        "products": products,
        "terms": terms
    }))
}

#[test]
fn s3_transfer_offer_uses_destination_region_and_rejects_adjacent_wrong_scope() {
    let products = Map::from_iter([product(
        S3_TRANSFER_SKU,
        json!({
            "fromRegionCode": "us-east-1",
            "toRegionCode": "us-east-2",
            "transferType": "InterRegion Inbound"
        }),
    )]);
    let terms = Map::from_iter([term_group(
        S3_TRANSFER_SKU,
        "TRANSFER",
        "2026-12-01T00:00:00Z",
        "GB",
        "0.015",
        &[],
    )]);
    let source = offer_document(products, terms);

    let index = ingest_offer_file(Partition::Aws, region("us-east-2"), &source)
        .expect("S3 transfer row without regionCode is valid in its destination region");
    assert_eq!(index.products().len(), 1);
    assert_eq!(index.rate_count(), 1);
    let offer = index
        .sku(
            S3_TRANSFER_SKU,
            &[
                ("fromRegionCode", "us-east-1"),
                ("toRegionCode", "us-east-2"),
                ("transferType", "InterRegion Inbound"),
            ],
        )
        .expect("transfer offer matches its endpoint dimensions");
    let date = PriceDate::parse(S3_RATE_DATE).expect("valid S3 rate date");
    let rate = offer
        .rates_at(date)
        .next()
        .expect("dated S3 rate is present");
    assert_eq!(rate.unit(), "GB");
    assert_eq!(rate.amount().currency(), Currency::USD);
    assert_eq!(rate.amount().scaled_units(), 150_000_000);
    assert_eq!(rate.effective_interval().starts_on(), date);
    assert_eq!(rate.effective_interval().ends_before(), None);

    let wrong_scope = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("a valid regional offer list can have no matching transfer");
    assert_eq!(wrong_scope.rate_count(), 0);
    assert!(wrong_scope.products().is_empty());
    assert!(
        wrong_scope
            .sku(
                S3_TRANSFER_SKU,
                &[
                    ("fromRegionCode", "us-east-1"),
                    ("toRegionCode", "us-east-2"),
                    ("transferType", "InterRegion Inbound"),
                ],
            )
            .is_none()
    );
}

#[test]
fn s3_outbound_transfer_offer_uses_source_region() {
    let products = Map::from_iter([product(
        S3_TRANSFER_SKU,
        json!({
            "fromRegionCode": "us-east-1",
            "toRegionCode": "us-east-2",
            "transferType": "InterRegion Outbound"
        }),
    )]);
    let terms = Map::from_iter([term_group(
        S3_TRANSFER_SKU,
        "TRANSFER-OUTBOUND",
        "2026-12-01T00:00:00Z",
        "GB",
        "0.015",
        &[],
    )]);
    let source = offer_document(products, terms);
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("outbound transfer is priced in its source region");
    let offer = index
        .sku(
            S3_TRANSFER_SKU,
            &[
                ("fromRegionCode", "us-east-1"),
                ("toRegionCode", "us-east-2"),
                ("transferType", "InterRegion Outbound"),
            ],
        )
        .expect("outbound transfer matches its endpoint dimensions");
    let date = PriceDate::parse(S3_RATE_DATE).expect("valid S3 rate date");
    let rate = offer
        .rates_at(date)
        .next()
        .expect("outbound rate is present");
    assert_eq!(rate.unit(), "GB");
    assert_eq!(rate.amount().scaled_units(), 150_000_000);

    let wrong_scope = ingest_offer_file(Partition::Aws, region("us-east-2"), &source)
        .expect("a valid regional offer list can have no matching outbound transfer");
    assert_eq!(wrong_scope.rate_count(), 0);
    assert!(wrong_scope.products().is_empty());
}

#[test]
fn rds_reserved_upfront_quantity_is_fixed_fee_at_exact_instant() {
    let source = rds_reserved_quantity_offer(None, None);
    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("RDS Reserved Quantity fee without tier bounds is valid");
    let offer = index
        .sku(RDS_RESERVED_SKU, &[("regionCode", "us-east-1")])
        .expect("RDS Reserved SKU is indexed");
    let before = PriceInstant::parse("2026-12-15T22:33:18Z").expect("instant before cutover");
    assert!(offer.rates_at_instant(before).next().is_none());
    let effective = PriceInstant::parse("2026-12-15T22:33:19Z").expect("RDS effective instant");
    let rate = offer
        .rates_at_instant(effective)
        .next()
        .expect("upfront fee is active at its effective instant");
    assert_eq!(rate.effective_interval().starts_at(), effective);
    assert_eq!(rate.unit(), "Quantity");
    assert_eq!(
        rate.fixed_fee(),
        Some(Money::new(341_640_000_000_000, Currency::USD))
    );
    assert!(rate.as_rate().is_none());
}

#[test]
fn restricted_and_shared_quantity_rows_do_not_project_fixed_fees() {
    let mut restricted: Value = serde_json::from_slice(&rds_reserved_quantity_offer(None, None))
        .expect("quantity offer fixture parses");
    let term_key = format!("{RDS_RESERVED_SKU}.{RDS_RESERVED_TERM}");
    let dimension_key = format!("{term_key}.Upfront");
    restricted["terms"]["Reserved"][RDS_RESERVED_SKU][&term_key]["priceDimensions"]
        [&dimension_key]["appliesTo"] = json!(["other"]);
    let restricted_index =
        ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&restricted))
            .expect("restricted Reserved Quantity row is indexed");
    let restricted_offer = restricted_index
        .sku(RDS_RESERVED_SKU, &[("regionCode", "us-east-1")])
        .expect("restricted Reserved Quantity SKU is indexed");
    let restricted_rate = restricted_offer
        .rates()
        .first()
        .expect("restricted Quantity rate is retained");
    assert_eq!(restricted_rate.fixed_fee(), None);
    assert!(restricted_rate.as_rate().is_none());
    assert!(
        restricted_offer
            .rate_metadata(0)
            .expect("restricted applicability metadata is retained")
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["other"])
    );

    let mut shared = restricted;
    shared["products"][RDS_RESERVED_SKU]["attributes"]["regionCode"] = json!("");
    shared["products"][RDS_RESERVED_SKU]["attributes"]["location"] = json!("Any");
    shared["terms"]["Reserved"][RDS_RESERVED_SKU][&term_key]["priceDimensions"][&dimension_key]["appliesTo"] =
        json!([]);
    shared["products"][LAMBDA_HOURS_SKU] = json!({
        "sku": LAMBDA_HOURS_SKU,
        "attributes": {"regionCode": "us-east-1"}
    });
    shared["terms"]["OnDemand"] = Value::Object(Map::from_iter([term_group(
        LAMBDA_HOURS_SKU,
        "REGIONAL-ANCHOR",
        "2026-12-01T00:00:00Z",
        "Hours",
        "0.625968",
        &[],
    )]));
    let shared_index = ingest_offer_file(Partition::Aws, region("us-east-1"), &bytes(&shared))
        .expect("shared Reserved Quantity row is indexed");
    let anchor = shared_index
        .sku(LAMBDA_HOURS_SKU, &[("regionCode", "us-east-1")])
        .expect("a priced regional sibling anchors the shared SKU");
    assert_eq!(anchor.rates().len(), 1);
    assert_eq!(anchor.rates()[0].amount().scaled_units(), 6_259_680_000);
    let shared_offer = shared_index
        .sku(RDS_RESERVED_SKU, &[("location", "Any"), ("regionCode", "")])
        .expect("shared Reserved Quantity SKU is indexed");
    let shared_rate = shared_offer
        .rates()
        .first()
        .expect("shared Quantity rate is retained");
    assert_eq!(shared_rate.fixed_fee(), None);
    assert!(shared_rate.as_rate().is_none());
    assert!(
        shared_offer
            .rate_metadata(0)
            .expect("shared applicability metadata is retained")
            .applies_to()
            .is_empty()
    );
}

#[test]
fn reserved_quantity_rejects_one_sided_missing_ranges() {
    for (begin_range, end_range) in [(Some("0"), None), (None, Some("Inf"))] {
        assert_eq!(
            ingest_offer_file(
                Partition::Aws,
                region("us-east-1"),
                &rds_reserved_quantity_offer(begin_range, end_range),
            ),
            Err(OfferListError::Malformed),
        );
    }
}

#[test]
fn shared_only_documents_cannot_replay_across_partitions_or_replace_active_index() {
    let shared_only = offer_document(
        Map::from_iter([
            product(
                LAMBDA_ANY_SKU,
                json!({
                    "regionCode": "",
                    "location": "Any",
                    "servicecode": "AWSLambda"
                }),
            ),
            product("GLOBAL-ONLY", json!({"regionCode": "global"})),
        ]),
        Map::from_iter([
            term_group(
                LAMBDA_ANY_SKU,
                "SHARED-ONLY",
                "2026-12-01T00:00:00Z",
                "Requests",
                "0",
                &[],
            ),
            term_group(
                "GLOBAL-ONLY",
                "GLOBAL-RATE",
                "2026-12-01T00:00:00Z",
                "Hours",
                "0.5",
                &[],
            ),
        ]),
    );

    for (partition, region_code) in [
        (Partition::Aws, "us-east-1"),
        (Partition::AwsCn, "cn-north-1"),
    ] {
        let initial = offer_document(
            Map::from_iter([product(
                LAMBDA_HOURS_SKU,
                json!({"regionCode": region_code}),
            )]),
            Map::from_iter([term_group(
                LAMBDA_HOURS_SKU,
                "INITIAL-REGIONAL",
                "2026-12-01T00:00:00Z",
                "Hours",
                "0.625968",
                &[],
            )]),
        );
        let mut active = None;
        activate_offer_file(&mut active, partition, region(region_code), &initial)
            .expect("partition-local regional index activates");
        let original = active.as_ref().expect("index is active").clone();

        assert_eq!(
            activate_offer_file(&mut active, partition, region(region_code), &shared_only),
            Err(OfferListError::InvalidScope),
            "a global row is not a partition-valid regional or transfer anchor"
        );
        assert_eq!(active.as_ref(), Some(&original));
    }
}

#[test]
fn lambda_any_shared_rate_keeps_sku_applicability_and_excludes_wrong_region() {
    let products = Map::from_iter([
        product(
            LAMBDA_ANY_SKU,
            json!({
                "regionCode": "",
                "location": "Any",
                "servicecode": "AWSLambda",
                "group": "AWS Lambda Free Tier"
            }),
        ),
        product(
            LAMBDA_EMPTY_SHARED_SKU,
            json!({
                "regionCode": "",
                "location": "Any",
                "servicecode": "AWSLambda"
            }),
        ),
        product(
            LAMBDA_HOURS_SKU,
            json!({
                "regionCode": "us-east-1",
                "location": "US East (N. Virginia)",
                "servicecode": "AWSLambda"
            }),
        ),
        product(
            LAMBDA_OTHER_REGION_SKU,
            json!({
                "regionCode": "us-east-2",
                "location": "US East (Ohio)",
                "servicecode": "AWSLambda"
            }),
        ),
    ]);
    let terms = Map::from_iter([
        term_group(
            LAMBDA_ANY_SKU,
            "SHARED-FREE-TIER",
            "2026-12-01T00:00:00Z",
            "Requests",
            "0",
            &[LAMBDA_HOURS_SKU],
        ),
        term_group(
            LAMBDA_EMPTY_SHARED_SKU,
            "SHARED-EMPTY-APPLIES",
            "2026-12-01T00:00:00Z",
            "Hours",
            "0.625968",
            &[],
        ),
        term_group(
            LAMBDA_HOURS_SKU,
            "REGIONAL-ANCHOR",
            "2026-12-01T00:00:00Z",
            "Hours",
            "0.625968",
            &[],
        ),
        term_group(
            LAMBDA_OTHER_REGION_SKU,
            "OHIO-ONLY",
            "2026-12-01T00:00:00Z",
            "Requests",
            "0",
            &[],
        ),
    ]);
    let source = offer_document(products, terms);

    let index = ingest_offer_file(Partition::Aws, region("us-east-1"), &source)
        .expect("Lambda Any shared applicability is valid in a regional list");
    assert_eq!(index.products().len(), 3);
    assert_eq!(index.rate_count(), 3);
    let offer = index
        .sku(
            LAMBDA_ANY_SKU,
            &[
                ("group", "AWS Lambda Free Tier"),
                ("location", "Any"),
                ("regionCode", ""),
                ("servicecode", "AWSLambda"),
            ],
        )
        .expect("shared Lambda offer is indexed by its source SKU");
    let rate = offer.rates().first().expect("shared rate is retained");
    assert_eq!(rate.unit(), "Requests");
    assert_eq!(rate.amount().currency(), Currency::USD);
    assert_eq!(rate.amount().scaled_units(), 0);
    assert!(rate.as_rate().is_none());
    let metadata = offer
        .rate_metadata(0)
        .expect("shared applicability metadata is retained");
    assert!(
        metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq([LAMBDA_HOURS_SKU])
    );
    let empty_shared_offer = index
        .sku(
            LAMBDA_EMPTY_SHARED_SKU,
            &[
                ("location", "Any"),
                ("regionCode", ""),
                ("servicecode", "AWSLambda"),
            ],
        )
        .expect("shared Lambda offer with empty applicability is indexed");
    let empty_shared_rate = empty_shared_offer
        .rates()
        .first()
        .expect("shared Lambda rate with empty applicability is retained");
    assert!(
        empty_shared_offer
            .rate_metadata(0)
            .expect("empty applicability metadata is retained")
            .applies_to()
            .is_empty()
    );
    assert!(empty_shared_rate.as_rate().is_none());
    assert!(
        index
            .sku(
                LAMBDA_OTHER_REGION_SKU,
                &[
                    ("location", "US East (Ohio)"),
                    ("regionCode", "us-east-2"),
                    ("servicecode", "AWSLambda"),
                ],
            )
            .is_none()
    );
    assert!(
        index
            .sku(
                LAMBDA_HOURS_SKU,
                &[
                    ("location", "US East (N. Virginia)"),
                    ("regionCode", "us-east-1"),
                    ("servicecode", "AWSLambda"),
                ],
            )
            .is_some()
    );
    let adjacent = ingest_offer_file(Partition::Aws, region("us-east-2"), &source)
        .expect("Any Lambda offer remains applicable in the adjacent region");
    assert_eq!(adjacent.rate_count(), 3);
    assert!(
        adjacent
            .sku(
                LAMBDA_ANY_SKU,
                &[
                    ("group", "AWS Lambda Free Tier"),
                    ("location", "Any"),
                    ("regionCode", ""),
                    ("servicecode", "AWSLambda"),
                ],
            )
            .is_some()
    );
    assert!(
        adjacent
            .sku(
                LAMBDA_OTHER_REGION_SKU,
                &[
                    ("location", "US East (Ohio)"),
                    ("regionCode", "us-east-2"),
                    ("servicecode", "AWSLambda"),
                ],
            )
            .is_some()
    );
    let regional_miss = ingest_offer_file(Partition::Aws, region("us-west-2"), &source)
        .expect("partition-valid regional rows can miss the requested region");
    assert_eq!(regional_miss.products().len(), 2);
    assert_eq!(regional_miss.rate_count(), 2);
    assert!(
        regional_miss
            .sku(
                LAMBDA_ANY_SKU,
                &[
                    ("group", "AWS Lambda Free Tier"),
                    ("location", "Any"),
                    ("regionCode", ""),
                    ("servicecode", "AWSLambda"),
                ],
            )
            .is_some()
    );
    assert!(
        regional_miss
            .sku(
                LAMBDA_EMPTY_SHARED_SKU,
                &[
                    ("location", "Any"),
                    ("regionCode", ""),
                    ("servicecode", "AWSLambda"),
                ],
            )
            .is_some()
    );
    for lookup in [&index, &adjacent, &regional_miss] {
        assert!(
            lookup
                .sku(
                    LAMBDA_ANY_SKU,
                    &[
                        ("location", "Any"),
                        ("regionCode", ""),
                        ("servicecode", "AWSLambda"),
                    ],
                )
                .is_none()
        );
        assert!(
            lookup
                .sku(
                    LAMBDA_ANY_SKU,
                    &[
                        ("group", "AWS Lambda Free Tier"),
                        ("location", "Any"),
                        ("regionCode", ""),
                    ],
                )
                .is_none()
        );
    }
    let date = PriceDate::parse(LAMBDA_RATE_DATE).expect("valid Lambda rate date");
    assert_eq!(rate.effective_interval().starts_on(), date);
}

#[test]
fn lambda_any_missing_out_of_region_terms_rolls_back_activation() {
    let initial = offer_document(
        Map::from_iter([product(
            LAMBDA_HOURS_SKU,
            json!({"regionCode": "us-east-1"}),
        )]),
        Map::from_iter([term_group(
            LAMBDA_HOURS_SKU,
            "INITIAL-REGIONAL",
            "2026-12-01T00:00:00Z",
            "Hours",
            "0.625968",
            &[],
        )]),
    );
    let mut active = None;
    activate_offer_file(&mut active, Partition::Aws, region("us-east-1"), &initial)
        .expect("initial regional index activates");
    let original = active.as_ref().expect("initial index is active").clone();

    let candidate = offer_document(
        Map::from_iter([
            product(
                LAMBDA_ANY_SKU,
                json!({
                    "regionCode": "",
                    "location": "Any",
                    "servicecode": "AWSLambda",
                    "group": "AWS Lambda Free Tier"
                }),
            ),
            product(LAMBDA_HOURS_SKU, json!({"regionCode": "us-east-1"})),
            product(
                LAMBDA_OTHER_REGION_SKU,
                json!({
                    "regionCode": "us-east-2",
                    "location": "US East (Ohio)",
                    "servicecode": "AWSLambda"
                }),
            ),
        ]),
        Map::from_iter([
            term_group(
                LAMBDA_ANY_SKU,
                "SHARED-FREE-TIER",
                "2026-12-01T00:00:00Z",
                "Requests",
                "0",
                &[LAMBDA_HOURS_SKU],
            ),
            term_group(
                LAMBDA_HOURS_SKU,
                "REGIONAL-ANCHOR",
                "2026-12-01T00:00:00Z",
                "Hours",
                "0.625968",
                &[],
            ),
        ]),
    );

    assert_eq!(
        activate_offer_file(&mut active, Partition::Aws, region("us-east-1"), &candidate),
        Err(OfferListError::Malformed),
    );
    assert_eq!(active.as_ref(), Some(&original));
}

#[test]
fn lambda_hours_unit_maps_to_hourly_rate_at_consumer_boundary() {
    let products = Map::from_iter([product(
        LAMBDA_HOURS_SKU,
        json!({
            "regionCode": "us-east-1",
            "location": "US East (N. Virginia)",
            "servicecode": "AWSLambda"
        }),
    )]);
    let terms = Map::from_iter([term_group(
        LAMBDA_HOURS_SKU,
        "LAMBDA-HOURS",
        "2026-12-01T00:00:00Z",
        "Hours",
        "0.625968",
        &[],
    )]);
    let index = ingest_offer_file(
        Partition::Aws,
        region("us-east-1"),
        &offer_document(products, terms),
    )
    .expect("regional Lambda Hours offer is valid");
    let offer = index
        .sku(
            LAMBDA_HOURS_SKU,
            &[
                ("location", "US East (N. Virginia)"),
                ("regionCode", "us-east-1"),
                ("servicecode", "AWSLambda"),
            ],
        )
        .expect("Lambda Hours SKU is indexed");
    let date = PriceDate::parse(LAMBDA_RATE_DATE).expect("valid Lambda rate date");
    let rate = offer
        .rates_at(date)
        .next()
        .expect("dated Hours rate is present");
    assert_eq!(rate.unit(), "Hours");
    let typed = rate.as_rate().expect("AWS Hours alias maps to Unit::Hours");
    assert_eq!(typed.unit(), Unit::Hours);
    assert_eq!(typed.rate_date(), date);
    assert_eq!(typed.amount().currency(), Currency::USD);
    assert_eq!(typed.amount().scaled_units(), 6_259_680_000);

    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(20_000_000_000))
        .expect("two hours");
    let total = price_quantity(typed, quantity).expect("two-hour Lambda charge is exact");
    assert_eq!(total.amount().currency(), Currency::USD);
    assert_eq!(total.amount().scaled_units(), 12_519_360_000);
    assert_eq!(total.rate_date(), date);
    let adjacent = ingest_offer_file(
        Partition::Aws,
        region("us-east-2"),
        &offer_document(
            Map::from_iter([product(
                LAMBDA_HOURS_SKU,
                json!({
                    "regionCode": "us-east-1",
                    "location": "US East (N. Virginia)",
                    "servicecode": "AWSLambda"
                }),
            )]),
            Map::from_iter([term_group(
                LAMBDA_HOURS_SKU,
                "LAMBDA-HOURS",
                "2026-12-01T00:00:00Z",
                "Hours",
                "0.625968",
                &[],
            )]),
        ),
    )
    .expect("offer list from a neighbouring region remains valid");
    assert_eq!(adjacent.rate_count(), 0);
    assert!(adjacent.products().is_empty());
    assert!(
        adjacent
            .sku(
                LAMBDA_HOURS_SKU,
                &[
                    ("location", "US East (N. Virginia)"),
                    ("regionCode", "us-east-1"),
                    ("servicecode", "AWSLambda"),
                ],
            )
            .is_none()
    );
}
