use super::{
    OfferListError,
    decision::{date_in_interval, effective_interval_end, price_amount_valid, scope_admitted},
    ingest_offer_file,
};
use crate::prices::p01::{Currency, PriceDate};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;

const OFFER_FILE: &[u8] = br#"
{
  "formatVersion": "v1.0",
  "publicationDate": "2026-03-01T00:00:00Z",
  "products": {
    "S": {
      "sku": "S",
      "attributes": {"instanceType": "m5.large", "regionCode": "us-east-1"}
    }
  },
  "terms": {
    "OnDemand": {
      "S": {
        "S.t1": {
          "sku": "S",
          "offerTermCode": "t1",
          "effectiveDate": "2026-01-01",
          "termAttributes": {},
          "priceDimensions": {
            "S.t1.S.t1.hourly": {
              "rateCode": "S.t1.S.t1.hourly",
              "description": "hourly",
              "unit": "Hrs",
              "beginRange": "0",
              "endRange": "Inf",
              "appliesTo": [],
              "pricePerUnit": {"USD": "0.096"}
            }
          }
        },
        "S.t2": {
          "sku": "S",
          "offerTermCode": "t2",
          "effectiveDate": "2026-01-02",
          "termAttributes": {},
          "priceDimensions": {
            "S.t2.S.t2.hourly": {
              "rateCode": "S.t2.S.t2.hourly",
              "description": "hourly",
              "unit": "Hrs",
              "beginRange": "0",
              "endRange": "Inf",
              "appliesTo": [],
              "pricePerUnit": {"USD": "0.104"}
            }
          }
        }
      }
    }
  }
}
"#;

const INVALID_REGION_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"not-a-region"}}},"terms":{}}"#;

#[kani::proof]
#[kani::unwind(8)]
fn adjacent_effective_dates_are_disjoint_and_repeatable() {
    let earlier: u32 = kani::any();
    let later: u32 = kani::any();
    kani::assume(earlier < later);
    let at_earlier = date_in_interval(earlier, earlier, later);
    let at_later = date_in_interval(later, earlier, later);
    assert!(at_earlier);
    assert!(!at_later);
    assert_eq!(at_earlier, date_in_interval(earlier, earlier, later));
    kani::cover!(later.checked_sub(earlier) == Some(1), "adjacent date boundary is reachable");
}

#[kani::proof]
#[kani::unwind(8)]
fn interval_end_is_only_the_later_distinct_date() {
    let earlier: u32 = kani::any();
    let later: u32 = kani::any();
    let end = effective_interval_end(earlier, later);
    if earlier < later {
        assert_eq!(end, Some(later));
        assert!(date_in_interval(earlier, earlier, later));
        assert!(!date_in_interval(later, earlier, later));
    } else {
        assert_eq!(end, None);
    }
    kani::cover!(earlier == later, "duplicate effective dates are represented");
    kani::cover!(earlier < later, "ordered effective dates are represented");
}

#[kani::proof]
#[kani::unwind(8)]
fn only_nonnegative_prices_are_admitted() {
    let amount: i128 = kani::any();
    let accepted = price_amount_valid(amount);
    assert_eq!(accepted, amount >= 0);
    kani::cover!(amount < 0, "negative price rejected");
    kani::cover!(amount == 0, "zero price accepted");
    kani::cover!(amount > 0, "positive price accepted");
}

#[kani::proof]
#[kani::unwind(32)]
fn public_intake_selects_adjacent_rates_and_rejects_unoffered_region() {
    assert!(OFFER_FILE.len() <= 4096);
    let region_case: u8 = kani::any();
    let day: u8 = kani::any();
    kani::assume(region_case <= 2 && (1..=3).contains(&day));
    let requested_region = match region_case {
        0 => "us-east-1",
        1 => "us-east-2",
        _ => "us-west-2",
    };
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(requested_region).unwrap(),
        OFFER_FILE,
    )
    .unwrap();
    assert_eq!(index.partition(), Partition::Aws);
    assert_eq!(index.region().as_str(), requested_region);

    let lookup = |region: &'static str| [("instanceType", "m5.large"), ("regionCode", region)];
    if region_case != 0 {
        assert_eq!(index.rate_count(), 0);
        assert!(index.products().is_empty());
        assert!(index.sku("S", &lookup(requested_region)).is_none());
        assert!(index.sku("S", &lookup("us-east-1")).is_none());
        kani::cover!(region_case == 1 && day == 1, "neighboring region misses on day one");
        kani::cover!(region_case == 1 && day == 2, "neighboring region misses at cutover");
        kani::cover!(region_case == 1 && day == 3, "neighboring region misses after cutover");
        kani::cover!(region_case == 2 && day == 1, "western region misses on day one");
        kani::cover!(region_case == 2 && day == 2, "western region misses at cutover");
        kani::cover!(region_case == 2 && day == 3, "western region misses after cutover");
        return;
    }

    assert_eq!(index.rate_count(), 2);
    assert_eq!(index.products().len(), 1);
    let offer = index.sku("S", &lookup(requested_region)).unwrap();
    assert_eq!(offer.rates().len(), 2);
    let early = PriceDate::parse("2026-01-01").unwrap();
    let late = PriceDate::parse("2026-01-02").unwrap();
    let (date, start, end, code, scaled) = match day {
        1 => (early, early, Some(late), "S.t1.S.t1.hourly", 960_000_000),
        2 => (late, late, None, "S.t2.S.t2.hourly", 1_040_000_000),
        _ => (
            PriceDate::parse("2026-01-03").unwrap(),
            late,
            None,
            "S.t2.S.t2.hourly",
            1_040_000_000,
        ),
    };
    let mut selected_rates = offer.rates_at(date);
    let selected = selected_rates.next().unwrap();
    assert!(selected_rates.next().is_none());
    assert_eq!(selected.rate_code(), code);
    assert_eq!(selected.amount().scaled_units(), scaled);
    assert_eq!(selected.amount().currency(), Currency::USD);
    assert_eq!(selected.unit(), "Hrs");
    assert_eq!(selected.effective_interval().starts_on(), start);
    assert_eq!(selected.effective_interval().ends_before(), end);
    kani::cover!(day == 1, "offered region selects the first rate on day one");
    kani::cover!(day == 2, "offered region selects the second rate at cutover");
    kani::cover!(day == 3, "offered region still selects the second rate after cutover");
}

#[kani::proof]
#[kani::unwind(32)]
fn public_intake_rejects_invalid_product_region() {
    let result = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        INVALID_REGION_OFFER,
    );
    assert_eq!(result, Err(OfferListError::InvalidScope));
    kani::cover!(result.is_err(), "invalid product region is rejected by public intake");
}

#[kani::proof]
#[kani::unwind(32)]
fn public_intake_rejects_invalid_scope_and_offer_bytes() {
    assert!(OFFER_FILE.len() <= 4096);
    let global = ingest_offer_file(
        Partition::Aws,
        Region::parse("global").unwrap(),
        OFFER_FILE,
    );
    assert_eq!(global, Err(OfferListError::InvalidScope));
    kani::cover!(global.is_err(), "global request scope is rejected");

    let cross_partition = ingest_offer_file(
        Partition::AwsCn,
        Region::parse("cn-north-1").unwrap(),
        OFFER_FILE,
    );
    assert_eq!(cross_partition, Err(OfferListError::InvalidScope));
    kani::cover!(cross_partition.is_err(), "offer outside requested partition is rejected");

    let malformed = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        b"{",
    );
    assert_eq!(malformed, Err(OfferListError::Malformed));
    let invalid_region = Region::parse("invalid");
    assert!(invalid_region.is_err());
    kani::cover!(invalid_region.is_err(), "invalid raw region cannot enter typed scope");
}

#[kani::proof]
#[kani::unwind(16)]
fn public_intake_rejects_all_raw_inputs_bounded_to_eight_bytes() {
    let bytes: Vec<u8> = kani::bounded_any::<_, 8>();
    assert!(bytes.len() <= 8);
    let result = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        &bytes,
    );
    assert_eq!(result, Err(OfferListError::Malformed));
    kani::cover!(bytes.is_empty(), "empty bounded raw input is covered");
    kani::cover!(bytes.len() == 8, "maximum bounded raw input length is covered");
}

#[kani::proof]
#[kani::unwind(8)]
fn invalid_regions_never_admit_request_scope() {
    let partition_accepts: bool = kani::any();
    let is_regional: bool = kani::any();
    let admitted = scope_admitted(partition_accepts, is_regional);
    assert_eq!(admitted, partition_accepts && is_regional);
    kani::cover!(!partition_accepts, "partition rejects region");
    kani::cover!(!is_regional, "global region rejected");
    kani::cover!(admitted, "valid regional request is admitted");
}
