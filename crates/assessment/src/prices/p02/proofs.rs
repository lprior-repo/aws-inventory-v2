use super::{
    IndexedRate, OfferListError, PriceIndex, activate_offer_file,
    decision::{
        date_in_interval, effective_interval_end, price_amount_valid, publish_validated,
        scope_admitted,
    },
    ingest_offer_file,
};
use crate::prices::p01::{Currency, Money, PriceDate, PriceError, Rate, Unit};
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

const COMPETING_COMPOUND_OWNER_OFFER: &[u8] = br#"{
  "formatVersion":"v1.0",
  "publicationDate":"2026-03-01T00:00:00Z",
  "products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},
  "terms":{"OnDemand":{"S":{
    "S.t1":{
      "sku":"S","offerTermCode":"t1","effectiveDate":"2026-01-01",
      "termAttributes":{},"priceDimensions":{"S.t1.X.hourly":{
        "rateCode":"S.t1.X.hourly","description":"hourly","unit":"Hrs",
        "beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}
      }}
    },
    "S.t1.X":{
      "sku":"S","offerTermCode":"t1.X","effectiveDate":"2026-01-02",
      "termAttributes":{},"priceDimensions":{"S.t1.X.other":{
        "rateCode":"S.t1.X.other","description":"hourly","unit":"Hrs",
        "beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.02"}
      }}
    }
  }}}
}"#;

const SHARED_ONLY_OFFER: &[u8] = br#"{
  "formatVersion":"v1.0",
  "publicationDate":"2026-03-01T00:00:00Z",
  "products":{"S":{"sku":"S","attributes":{
    "regionCode":"","location":"Any","servicecode":"AWSLambda"
  }}},
  "terms":{"OnDemand":{"S":{
    "S.t1":{
      "sku":"S","offerTermCode":"t1","effectiveDate":"2026-01-01",
      "termAttributes":{},"priceDimensions":{"S.t1.requests":{
        "rateCode":"S.t1.requests","description":"requests","unit":"Requests",
        "beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0"}
      }}
    }
  }}}
}"#;

const VALID_ACTIVATION_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"S.VALID":{"sku":"S","offerTermCode":"VALID","effectiveDate":"2026-01-01","termAttributes":{},"priceDimensions":{"S.VALID.hourly":{"rateCode":"S.VALID.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}}}}}}}}"#;
const EXACT_UNKNOWN_TERM_OFFER: &[u8] = br#"
{
  "formatVersion":"v1.0",
  "publicationDate":"2026-03-01T00:00:00Z",
  "products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},
  "terms":{
    "Reserved":{"S":{"S.RESERVED":{
      "sku":"S","offerTermCode":"RESERVED","effectiveDate":"2026-01-01",
      "termAttributes":{},"priceDimensions":{"S.RESERVED.hourly":{
        "rateCode":"S.RESERVED.hourly","description":"hourly","unit":"Hrs",
        "beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}
      }}
    }}},
    "Reserved ":{"S":{"S.UNKNOWN":{
      "sku":"S","offerTermCode":"UNKNOWN","effectiveDate":"2026-01-01",
      "termAttributes":{},"priceDimensions":{"S.UNKNOWN.other":{
        "rateCode":"S.UNKNOWN.other","description":"hourly","unit":"Hrs",
        "beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.01"}
      }}
    }}}
  }
}
"#;

const MALFORMED_COMPOUND_ACTIVATION_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"S.VALID":{"sku":"S","offerTermCode":"VALID","effectiveDate":"2026-01-02","termAttributes":{},"priceDimensions":{"S.VALID.x.VALID":{"rateCode":"S.VALID.x.VALID","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.02"}}}}}}}}"#;

const VALID_RETRY_ACTIVATION_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"S.RETRY":{"sku":"S","offerTermCode":"RETRY","effectiveDate":"2026-01-02","termAttributes":{},"priceDimensions":{"S.RETRY.hourly":{"rateCode":"S.RETRY.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.02"}}}}}}}}"#;

#[kani::proof]
#[kani::unwind(8)]
fn adjacent_effective_dates_are_disjoint_and_repeatable() {
    let earlier: u64 = kani::any();
    let later: u64 = kani::any();
    kani::assume(earlier < later);
    let at_earlier = date_in_interval(earlier, earlier, later);
    let at_later = date_in_interval(later, earlier, later);
    assert!(at_earlier);
    assert!(!at_later);
    assert_eq!(at_earlier, date_in_interval(earlier, earlier, later));
    kani::cover!(
        later.checked_sub(earlier) == Some(1),
        "adjacent date boundary is reachable"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn interval_end_is_only_the_later_distinct_date() {
    let earlier: u64 = kani::any();
    let later: u64 = kani::any();
    let end = effective_interval_end(earlier, later);
    if earlier < later {
        assert_eq!(end, Some(later));
        assert!(date_in_interval(earlier, earlier, later));
        assert!(!date_in_interval(later, earlier, later));
    } else {
        assert_eq!(end, None);
    }
    kani::cover!(
        earlier == later,
        "duplicate effective dates are represented"
    );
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
    let offered: bool = kani::any();
    let neighboring: bool = kani::any();
    let requested_region = match (offered, neighboring) {
        (true, _) => "us-east-1",
        (false, true) => "us-east-2",
        (false, false) => "us-west-2",
    };
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(requested_region).unwrap(),
        OFFER_FILE,
    )
    .unwrap();
    assert_eq!(index.partition(), Partition::Aws);
    assert_eq!(index.region().as_str(), requested_region);

    let (year, month, day) = match (kani::any::<bool>(), kani::any::<bool>()) {
        (false, false) => (2025, 12, 31),
        (false, true) => (2026, 1, 1),
        (true, false) => (2026, 1, 2),
        (true, true) => (2026, 1, 3),
    };
    let date = PriceDate::new(year, month, day).unwrap();
    let lookup = |region: &'static str| [("instanceType", "m5.large"), ("regionCode", region)];
    let offer = index.sku("S", &lookup(requested_region));
    let selected = offer.and_then(|offer| {
        let mut rates = offer.rates_at(date);
        let rate = rates.next()?;
        assert!(rates.next().is_none());
        Some(rate)
    });

    if offered {
        assert_eq!(index.rate_count(), 2);
        assert_eq!(index.products().len(), 1);
        assert_eq!(offer.unwrap().rates().len(), 2);
        assert_offered_day(day, selected);
    } else {
        assert_eq!(index.rate_count(), 0);
        assert!(index.products().is_empty());
        assert!(offer.is_none());
        assert!(index.sku("S", &lookup("us-east-1")).is_none());
        assert_unoffered_day(neighboring, day, selected);
    }
}

fn assert_offered_day(day: u8, selected: Option<&IndexedRate>) {
    if day == 31 {
        assert!(selected.is_none());
        kani::cover!(
            selected.is_none(),
            "offered SKU has no rate the day before start"
        );
        return;
    }

    kani::cover!(day == 1 && selected.is_some(), "first rate on day one");
    kani::cover!(day == 2 && selected.is_some(), "second rate at cutover");
    kani::cover!(day == 3 && selected.is_some(), "second rate after cutover");
    let selected = selected.unwrap();
    let early = PriceDate::new(2026, 1, 1).unwrap();
    let late = PriceDate::new(2026, 1, 2).unwrap();
    let (start, end, code, scaled) = if day == 1 {
        (early, Some(late), "S.t1.S.t1.hourly", 960_000_000)
    } else {
        (late, None, "S.t2.S.t2.hourly", 1_040_000_000)
    };
    assert_eq!(selected.rate_code(), code);
    assert_eq!(selected.amount(), Money::new(scaled, Currency::USD));
    assert_eq!(selected.unit(), "Hrs");
    assert_eq!(selected.effective_interval().starts_on(), start);
    assert_eq!(selected.effective_interval().ends_before(), end);
}

fn assert_unoffered_day(neighboring: bool, day: u8, selected: Option<&IndexedRate>) {
    let unpriced = selected.is_none();
    assert!(unpriced);
    kani::cover!(
        neighboring && day == 31 && unpriced,
        "neighbor unpriced before start"
    );
    kani::cover!(
        neighboring && day == 1 && unpriced,
        "neighbor unpriced on day one"
    );
    kani::cover!(
        neighboring && day == 2 && unpriced,
        "neighbor unpriced at cutover"
    );
    kani::cover!(
        neighboring && day == 3 && unpriced,
        "neighbor unpriced after cutover"
    );
    kani::cover!(
        !neighboring && day == 31 && unpriced,
        "west unpriced before start"
    );
    kani::cover!(
        !neighboring && day == 1 && unpriced,
        "west unpriced on day one"
    );
    kani::cover!(
        !neighboring && day == 2 && unpriced,
        "west unpriced at cutover"
    );
    kani::cover!(
        !neighboring && day == 3 && unpriced,
        "west unpriced after cutover"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_intake_projects_only_the_exact_reserved_term_as_a_scalar_rate() {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        EXACT_UNKNOWN_TERM_OFFER,
    )
    .unwrap();
    assert_eq!(index.region().as_str(), "us-east-1");
    assert_eq!(index.rate_count(), 2);

    let date = PriceDate::new(2026, 1, 1).unwrap();
    let offer = index.sku("S", &[("regionCode", "us-east-1")]).unwrap();
    let mut rates = offer.rates_at(date);
    let first = rates.next().unwrap();
    let second = rates.next().unwrap();
    assert!(rates.next().is_none());
    let (reserved, unknown) = if first.term_type() == "Reserved" {
        (first, second)
    } else {
        (second, first)
    };

    let amount = Money::new(100_000_000, Currency::USD);
    assert_eq!(reserved.term_type(), "Reserved");
    assert_eq!(unknown.term_type(), "Reserved ");
    assert_eq!(reserved.amount(), amount);
    assert_eq!(unknown.amount(), amount);
    assert_eq!(reserved.effective_interval().starts_on(), date);
    assert_eq!(unknown.effective_interval().starts_on(), date);
    assert_eq!(
        reserved.as_rate(),
        Some(Rate::new(amount, Unit::Hours, date))
    );
    assert_eq!(unknown.as_rate(), None);
    kani::cover!(
        unknown.term_type() == "Reserved ",
        "adjacent unsupported term spelling is retained exactly"
    );
    kani::cover!(
        reserved.as_rate().is_some(),
        "exact Reserved term projects to a rate"
    );
    kani::cover!(
        unknown.as_rate().is_none(),
        "unknown term does not project to a rate"
    );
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
    kani::cover!(
        result.is_err(),
        "invalid product region is rejected by public intake"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_intake_rejects_competing_compound_owners() {
    let result = ingest_offer_file(
        Partition::Aws,
        Region::parse("us-east-1").unwrap(),
        COMPETING_COMPOUND_OWNER_OFFER,
    );
    let rejected = matches!(result, Err(OfferListError::InconsistentSku));
    assert!(rejected);
    kani::cover!(
        rejected,
        "competing t1 and t1.X owners return InconsistentSku"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_intake_rejects_shared_only_offer_without_partition_evidence() {
    let china: bool = kani::any();
    let (partition, region) = if china {
        (Partition::AwsCn, "cn-north-1")
    } else {
        (Partition::Aws, "us-east-1")
    };
    let result = ingest_offer_file(partition, Region::parse(region).unwrap(), SHARED_ONLY_OFFER);
    let rejected = matches!(result, Err(OfferListError::InvalidScope));
    assert!(rejected);
    kani::cover!(!china && rejected, "shared-only offer is rejected in Aws");
    kani::cover!(china && rejected, "shared-only offer is rejected in AwsCn");
}

#[kani::proof]
#[kani::unwind(32)]
fn public_intake_rejects_invalid_scope_and_offer_bytes() {
    assert!(OFFER_FILE.len() <= 4096);
    let global = ingest_offer_file(Partition::Aws, Region::parse("global").unwrap(), OFFER_FILE);
    assert_eq!(global, Err(OfferListError::InvalidScope));
    kani::cover!(global.is_err(), "global request scope is rejected");

    let cross_partition = ingest_offer_file(
        Partition::AwsCn,
        Region::parse("cn-north-1").unwrap(),
        OFFER_FILE,
    );
    assert_eq!(cross_partition, Err(OfferListError::InvalidScope));
    kani::cover!(
        cross_partition.is_err(),
        "offer outside requested partition is rejected"
    );

    let malformed = ingest_offer_file(Partition::Aws, Region::parse("us-east-1").unwrap(), b"{");
    assert_eq!(malformed, Err(OfferListError::Malformed));
    let invalid_region = Region::parse("invalid");
    assert!(invalid_region.is_err());
    kani::cover!(
        invalid_region.is_err(),
        "invalid raw region cannot enter typed scope"
    );
}

#[kani::proof]
#[kani::unwind(16)]
fn public_intake_rejects_all_raw_inputs_bounded_to_eight_bytes() {
    let bytes: Vec<u8> = kani::bounded_any::<_, 8>();
    assert!(bytes.len() <= 8);
    let result = ingest_offer_file(Partition::Aws, Region::parse("us-east-1").unwrap(), &bytes);
    assert_eq!(result, Err(OfferListError::Malformed));
    kani::cover!(bytes.is_empty(), "empty bounded raw input is covered");
    kani::cover!(
        bytes.len() == 8,
        "maximum bounded raw input length is covered"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_activation_preserves_active_offer_and_recovers_after_price_byte_mutation() {
    let mut bytes = *br#"{
"formatVersion":"v1.0","publicationDate":"2026-03-01T00:00:00Z",
"products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},
"terms":{"OnDemand":{"S":{"S.t1":{
  "sku":"S","offerTermCode":"t1","effectiveDate":"2026-01-01",
  "termAttributes":{},"priceDimensions":{"S.t1.hourly":{
    "rateCode":"S.t1.hourly","description":"hourly","unit":"Hrs",
    "beginRange":"0","endRange":"Inf","appliesTo":[],
    "pricePerUnit":{"USD":"1","EUR":"?"}
  }}
}}}}
}"#;
    assert!(bytes.len() <= 512);
    let euro_digit = bytes.iter().rposition(|&byte| byte == b'?').unwrap();
    let activate = |active: &mut Option<PriceIndex>, candidate: &[u8]| {
        activate_offer_file(
            active,
            Partition::Aws,
            Region::parse("us-east-1").unwrap(),
            candidate,
        )
    };
    *bytes.get_mut(euro_digit).unwrap() = b'0';
    let mut active = None;
    assert_eq!(activate(&mut active, &bytes), Ok(()));
    assert_activated_currency_prices(active.as_ref().unwrap(), 0);

    let mutation: u8 = kani::any();
    kani::assume(matches!(mutation, b'1'..=b'9' | b'a'..=b'z' | b'\n'));
    let expected_error = match mutation {
        b'\n' => Some(OfferListError::Malformed),
        b'a'..=b'z' => Some(OfferListError::InvalidPrice(PriceError::InvalidDecimal)),
        _ => None,
    };
    let valid_digit = if let Some(error) = expected_error {
        let original = active.as_ref().unwrap().clone();
        *bytes.get_mut(euro_digit).unwrap() = mutation;
        assert_eq!(activate(&mut active, &bytes), Err(error));
        assert_eq!(active.as_ref(), Some(&original));
        b'9'
    } else {
        mutation
    };
    *bytes.get_mut(euro_digit).unwrap() = valid_digit;
    assert_eq!(activate(&mut active, &bytes), Ok(()));
    let euros = i128::from(valid_digit.checked_sub(b'0').unwrap());
    assert_activated_currency_prices(
        active.as_ref().unwrap(),
        euros.checked_mul(10_000_000_000).unwrap(),
    );
    kani::cover!(mutation == b'1', "smallest replacement digit is published");
    kani::cover!(mutation == b'9', "largest replacement digit is published");
    kani::cover!(mutation == b'\n', "publish succeeds after malformed JSON");
    kani::cover!(
        mutation.is_ascii_lowercase(),
        "publish succeeds after invalid EUR price"
    );
}

#[kani::proof]
#[kani::unwind(8)]
fn consumed_publication_decision_replaces_or_retains_exact_state() {
    let original: Option<u8> = kani::any();
    let mut active = original;
    let candidate: Result<u8, u8> = kani::any();
    let outcome = publish_validated(&mut active, candidate);

    match candidate {
        Ok(value) => {
            assert_eq!(outcome, Ok(()));
            assert_eq!(active, Some(value));
        }
        Err(error) => {
            assert_eq!(outcome, Err(error));
            assert_eq!(active, original);
        }
    }
    kani::cover!(candidate.is_ok(), "validated success replaces active state");
    kani::cover!(candidate.is_err(), "validation error retains active state");
}

#[kani::proof]
#[kani::unwind(32)]
fn public_activation_rejects_malformed_compound_and_retries_valid_candidate() {
    let mut active = None;
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse("us-east-1").unwrap(),
            VALID_ACTIVATION_OFFER,
        ),
        Ok(()),
    );
    let initial = active.as_ref().unwrap();
    assert_eq!(initial.rate_count(), 1);
    let initial_offer = initial.sku("S", &[("regionCode", "us-east-1")]).unwrap();
    let initial_date = PriceDate::parse("2026-01-01").unwrap();
    let mut initial_rates = initial_offer.rates_at(initial_date);
    let initial_rate = initial_rates.next().unwrap();
    assert!(initial_rates.next().is_none());
    assert_eq!(initial_rate.rate_code(), "S.VALID.hourly");
    assert_eq!(
        initial_rate.amount(),
        Money::new(100_000_000, Currency::USD)
    );
    assert_eq!(initial_rate.effective_interval().starts_on(), initial_date);

    let retained = active.clone();
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse("us-east-1").unwrap(),
            MALFORMED_COMPOUND_ACTIVATION_OFFER,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(active, retained);

    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse("us-east-1").unwrap(),
            VALID_RETRY_ACTIVATION_OFFER,
        ),
        Ok(()),
    );
    let replacement = active.as_ref().unwrap();
    assert_ne!(active, retained);
    assert_eq!(replacement.rate_count(), 1);
    let replacement_offer = replacement
        .sku("S", &[("regionCode", "us-east-1")])
        .unwrap();
    let replacement_date = PriceDate::parse("2026-01-02").unwrap();
    let mut replacement_rates = replacement_offer.rates_at(replacement_date);
    let replacement_rate = replacement_rates.next().unwrap();
    assert!(replacement_rates.next().is_none());
    assert_eq!(replacement_rate.rate_code(), "S.RETRY.hourly");
    assert_eq!(
        replacement_rate.amount(),
        Money::new(200_000_000, Currency::USD)
    );
    assert_eq!(
        replacement_rate.effective_interval().starts_on(),
        replacement_date
    );
    kani::cover!(active.is_some(), "valid retry is activated after rejection");
}

fn assert_activated_currency_prices(index: &PriceIndex, eur_scaled: i128) {
    assert_eq!(index.rate_count(), 2);
    let offer = index.sku("S", &[("regionCode", "us-east-1")]).unwrap();
    let date = PriceDate::parse("2026-01-01").unwrap();
    let mut amounts = offer.rates_at(date).map(IndexedRate::amount);
    let first = amounts.next().unwrap();
    let second = amounts.next().unwrap();
    assert!(amounts.next().is_none());
    let (usd, eur) = if first.currency() == Currency::USD {
        (first, second)
    } else {
        (second, first)
    };
    assert_eq!(usd, Money::new(10_000_000_000, Currency::USD));
    assert_eq!(eur, Money::new(eur_scaled, Currency::EUR));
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
