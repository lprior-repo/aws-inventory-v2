use inventory_assessment::prices::{
    p01::{Currency, PriceDate},
    p02::{OfferListError, PriceInstant, ingest_offer_file},
    rate::{RateQuery, RateResolveError, resolve_rate},
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, Value, json};

const SKU: &str = "S";
const REGION: &str = "us-east-1";
const EARLY: &str = "2026-01-02";
const LATE: &str = "2026-02-10";

#[derive(Clone, Copy)]
struct TermFixture<'a> {
    term_type: &'a str,
    code: &'a str,
    date: &'a str,
    dimension_key: &'a str,
    amount: &'a str,
}

fn offer_bytes(terms: &[TermFixture<'_>], term_type_order: &[&str]) -> Vec<u8> {
    let mut terms_wire = Map::new();
    for term_type in term_type_order {
        let mut offer_terms = Map::new();
        for term in terms.iter().filter(|term| term.term_type == *term_type) {
            let dimension = json!({
                "rateCode": term.dimension_key,
                "description": "term-type prefix regression",
                "unit": "Hrs",
                "beginRange": "0",
                "endRange": "Inf",
                "appliesTo": [],
                "pricePerUnit": {"USD": term.amount}
            });
            let mut dimensions = Map::new();
            dimensions.insert(term.dimension_key.to_owned(), dimension);
            offer_terms.insert(
                format!("{SKU}.{}", term.code),
                json!({
                    "sku": SKU,
                    "offerTermCode": term.code,
                    "effectiveDate": term.date,
                    "termAttributes": {},
                    "priceDimensions": Value::Object(dimensions)
                }),
            );
        }
        let mut sku_terms = Map::new();
        sku_terms.insert(SKU.to_owned(), Value::Object(offer_terms));
        terms_wire.insert((*term_type).to_owned(), Value::Object(sku_terms));
    }

    let mut products = Map::new();
    products.insert(
        SKU.to_owned(),
        json!({
            "sku": SKU,
            "attributes": {
                "regionCode": REGION,
                "instanceType": "m5.large"
            }
        }),
    );
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-04-01T00:00:00Z",
        "products": Value::Object(products),
        "terms": Value::Object(terms_wire)
    }))
    .expect("fixture serializes")
}

fn region() -> Region {
    Region::parse(REGION).expect("fixture region is valid")
}

fn independent_terms() -> [TermFixture<'static>; 2] {
    [
        TermFixture {
            term_type: "OnDemand",
            code: "t1",
            date: EARLY,
            dimension_key: "S.t1.X.hourly",
            amount: "0.01",
        },
        TermFixture {
            term_type: "Reserved",
            code: "t1.X",
            date: LATE,
            dimension_key: "S.t1.X.other",
            amount: "0.02",
        },
    ]
}

#[test]
fn independent_term_types_do_not_shadow_dotted_leaves_in_either_wire_order() {
    for term_type_order in [["OnDemand", "Reserved"], ["Reserved", "OnDemand"]] {
        let index = ingest_offer_file(
            Partition::Aws,
            region(),
            &offer_bytes(&independent_terms(), &term_type_order),
        )
        .expect("a term key in another type does not shadow a dotted dimension leaf");
        let offer = index
            .sku(SKU, &[("regionCode", REGION), ("instanceType", "m5.large")])
            .expect("matching product is indexed");
        assert_eq!(index.rate_count(), 2);
        assert_eq!(offer.rates().len(), 2);
        let early = inventory_assessment::prices::p01::PriceDate::parse(EARLY)
            .expect("early date is valid");
        let late =
            inventory_assessment::prices::p01::PriceDate::parse(LATE).expect("late date is valid");
        assert!(
            offer
                .rates()
                .iter()
                .map(|rate| (
                    rate.term_type(),
                    rate.offer_term_code(),
                    rate.rate_code(),
                    rate.effective_interval().starts_on(),
                    rate.effective_interval().ends_before(),
                    rate.amount().scaled_units(),
                ))
                .eq([
                    ("OnDemand", "t1", "S.t1.X.hourly", early, None, 100_000_000),
                    ("Reserved", "t1.X", "S.t1.X.other", late, None, 200_000_000),
                ])
        );
        assert!(
            offer
                .rates_at(early)
                .map(|rate| (
                    rate.term_type(),
                    rate.rate_code(),
                    rate.amount().scaled_units()
                ))
                .eq([("OnDemand", "S.t1.X.hourly", 100_000_000)])
        );
        assert!(
            offer
                .rates_at(late)
                .map(|rate| (
                    rate.term_type(),
                    rate.rate_code(),
                    rate.amount().scaled_units()
                ))
                .eq([
                    ("OnDemand", "S.t1.X.hourly", 100_000_000),
                    ("Reserved", "S.t1.X.other", 200_000_000),
                ])
        );
        let region = region();
        let dimensions = [("instanceType", "m5.large"), ("regionCode", REGION)];
        let early_at = PriceInstant::parse("2026-01-02T00:00:00Z").expect("early instant is valid");
        let late_at = PriceInstant::parse("2026-02-10T00:00:00Z").expect("late instant is valid");
        let early_rate = resolve_rate(
            &index,
            RateQuery {
                region: &region,
                sku: SKU,
                dimensions: &dimensions,
                term_type: "OnDemand",
                dimension_code: "S.t1.X.hourly",
                currency: Currency::USD,
                at: early_at,
                tier: 0,
            },
        )
        .expect("the OnDemand term resolves through the published consumer");
        assert_eq!(
            (
                early_rate.rate().term_type(),
                early_rate.rate().offer_term_code(),
                early_rate.rate().dimension_code(),
                early_rate.rate().effective_interval().starts_on(),
                early_rate.rate().amount().scaled_units(),
            ),
            (
                "OnDemand",
                "t1",
                "S.t1.X.hourly",
                PriceDate::parse(EARLY).expect("early date is valid"),
                100_000_000,
            ),
        );
        assert!(matches!(
            resolve_rate(
                &index,
                RateQuery {
                    region: &region,
                    sku: SKU,
                    dimensions: &dimensions,
                    term_type: "Reserved",
                    dimension_code: "S.t1.X.other",
                    currency: Currency::USD,
                    at: early_at,
                    tier: 0,
                },
            ),
            Err(RateResolveError::Unpriced)
        ));
        let late_rate = resolve_rate(
            &index,
            RateQuery {
                region: &region,
                sku: SKU,
                dimensions: &dimensions,
                term_type: "Reserved",
                dimension_code: "S.t1.X.other",
                currency: Currency::USD,
                at: late_at,
                tier: 0,
            },
        )
        .expect("the Reserved term resolves after the rejected early request");
        assert_eq!(
            (
                late_rate.rate().term_type(),
                late_rate.rate().offer_term_code(),
                late_rate.rate().dimension_code(),
                late_rate.rate().effective_interval().starts_on(),
                late_rate.rate().amount().scaled_units(),
            ),
            (
                "Reserved",
                "t1.X",
                "S.t1.X.other",
                PriceDate::parse(LATE).expect("late date is valid"),
                200_000_000,
            ),
        );
    }
}

#[test]
fn a_competing_prefix_within_one_term_type_is_rejected_in_either_wire_order() {
    let first = TermFixture {
        term_type: "OnDemand",
        code: "t1",
        date: EARLY,
        dimension_key: "S.t1.X.hourly",
        amount: "0.01",
    };
    let second = TermFixture {
        term_type: "OnDemand",
        code: "t1.X",
        date: LATE,
        dimension_key: "S.t1.X.other",
        amount: "0.02",
    };
    for ordered_terms in [[first, second], [second, first]] {
        assert_eq!(
            ingest_offer_file(
                Partition::Aws,
                region(),
                &offer_bytes(&ordered_terms, &["OnDemand"]),
            ),
            Err(OfferListError::InconsistentSku),
        );
    }
}
