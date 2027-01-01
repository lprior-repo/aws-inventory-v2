use inventory_assessment::prices::{
    p01::{
        Currency, DecimalScaled, Money, PriceDate, PriceError, Unit, UsageQuantity, price_quantity,
    },
    p02::{
        IndexedRate, OfferListError, PriceIndex, PriceInstant, SkuOffer, activate_offer_file,
        ingest_offer_file,
    },
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use proptest::{prelude::*, test_runner::RngSeed};
use serde_json::{Map, Value, json};
use std::{collections::BTreeMap, error::Error, fmt::Display};

const SKU: &str = "REVISION-SKU";
const REGION: &str = "us-east-1";
const DIMENSIONS: [(&str, &str); 2] = [("regionCode", REGION), ("instanceType", "m5.large")];
const EARLY: &str = "2026-01-02";
const LATE: &str = "2026-02-10";

type TestResult = Result<(), Box<dyn Error>>;

#[derive(Clone, Copy)]
struct Term<'a> {
    term_type: &'a str,
    sku: &'a str,
    code: &'a str,
    date: &'a str,
    tier: [&'a str; 2],
    usd: &'a str,
    eur: Option<&'a str>,
    unit: &'a str,
    class: &'a str,
    applies_to: &'a [&'a str],
    dimension_key: Option<&'a str>,
}

impl<'a> Term<'a> {
    fn usd(code: &'a str, date: &'a str, tier: [&'a str; 2], usd: &'a str) -> Self {
        Self {
            term_type: "OnDemand",
            sku: SKU,
            code,
            date,
            tier,
            usd,
            eur: None,
            unit: "Hrs",
            class: "Standard",
            applies_to: &[],
            dimension_key: None,
        }
    }

    fn entry(&self) -> (String, Value) {
        let term_key = format!("{}.{}", self.sku, self.code);
        let dimension_key = self
            .dimension_key
            .map_or_else(|| format!("{term_key}.SharedRate"), str::to_owned);
        let [begin, end] = self.tier;
        let prices = match self.eur {
            Some(eur) => json!({"USD": self.usd, "EUR": eur}),
            None => json!({"USD": self.usd}),
        };
        let dimension = object([
            ("rateCode", json!(dimension_key.as_str())),
            ("description", json!("shared rate")),
            ("unit", json!(self.unit)),
            ("beginRange", json!(begin)),
            ("endRange", json!(end)),
            ("appliesTo", json!(self.applies_to)),
            ("pricePerUnit", prices),
        ]);
        let dimensions = Value::Object(Map::from_iter([(dimension_key, dimension)]));
        let term = object([
            ("sku", json!(self.sku)),
            ("offerTermCode", json!(self.code)),
            ("effectiveDate", json!(self.date)),
            ("termAttributes", json!({"purchaseOption": self.class})),
            ("priceDimensions", dimensions),
        ]);
        (term_key, term)
    }

    fn quote(self, start: PriceDate, end: Option<PriceDate>, amount: Money) -> Quote<'a> {
        Quote {
            term_type: self.term_type,
            start,
            end,
            code: self.code,
            tier: self.tier,
            unit: self.unit,
            amount,
        }
    }
}

fn object<const N: usize>(fields: [(&str, Value); N]) -> Value {
    Value::Object(Map::from_iter(
        fields
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value)),
    ))
}

fn offer_bytes(terms: &[Term<'_>]) -> Result<Vec<u8>, serde_json::Error> {
    let mut grouped = BTreeMap::<&str, BTreeMap<&str, Map<String, Value>>>::new();
    let mut products = Map::new();
    for term in terms {
        let (key, value) = term.entry();
        grouped
            .entry(term.term_type)
            .or_default()
            .entry(term.sku)
            .or_default()
            .insert(key, value);
        products.entry(term.sku.to_owned()).or_insert_with(|| {
            json!({
                "sku": term.sku,
                "attributes": {"instanceType": "m5.large", "regionCode": REGION}
            })
        });
    }
    let next_terms = Value::Object(
        grouped
            .into_iter()
            .map(|(term_type, skus)| {
                (
                    term_type.to_owned(),
                    Value::Object(
                        skus.into_iter()
                            .map(|(sku, object_terms)| {
                                (sku.to_owned(), Value::Object(object_terms))
                            })
                            .collect(),
                    ),
                )
            })
            .collect(),
    );
    serde_json::to_vec(&object([
        ("formatVersion", json!("v1.0")),
        ("publicationDate", json!("2026-04-01T00:00:00Z")),
        ("products", Value::Object(products)),
        ("terms", next_terms),
    ]))
}

fn ingest(terms: &[Term<'_>]) -> Result<PriceIndex, Box<dyn Error>> {
    Ok(ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(terms)?,
    )?)
}

fn unicode_offer(attributes: &str) -> Vec<u8> {
    let prefix = br#"{"formatVersion":"v1.0","publicationDate":"2026-04-01T00:00:00Z","products":{"U":{"sku":"U","attributes":{"#;
    let suffix = br#"}}},"terms":{"OnDemand":{"U":{"U.T":{"sku":"U","offerTermCode":"T","effectiveDate":"2026-01-02","termAttributes":{},"priceDimensions":{"U.T.hourly":{"rateCode":"U.T.hourly","description":"hourly","unit":"Hrs","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"1"}}}}}}}}"#;
    let mut source = Vec::with_capacity(prefix.len() + attributes.len() + suffix.len());
    source.extend_from_slice(prefix);
    source.extend_from_slice(attributes.as_bytes());
    source.extend_from_slice(suffix);
    source
}

fn lookup(index: &PriceIndex) -> Result<&SkuOffer, &'static str> {
    index.sku(SKU, &DIMENSIONS).ok_or("exact SKU lookup failed")
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Quote<'a> {
    term_type: &'a str,
    start: PriceDate,
    end: Option<PriceDate>,
    code: &'a str,
    tier: [&'a str; 2],
    unit: &'a str,
    amount: Money,
}

impl<'a> From<&'a IndexedRate> for Quote<'a> {
    fn from(rate: &'a IndexedRate) -> Self {
        let interval = rate.effective_interval();
        Self {
            term_type: rate.term_type(),
            start: interval.starts_on(),
            end: interval.ends_before(),
            code: rate.offer_term_code(),
            tier: [rate.begin_range(), rate.end_range()],
            unit: rate.unit(),
            amount: rate.amount(),
        }
    }
}

fn usd(scaled: i128) -> Money {
    Money::new(scaled, Currency::USD)
}

fn failure(error: impl Display) -> TestCaseError {
    TestCaseError::fail(error.to_string())
}

fn date_text(date: PriceDate) -> String {
    format!("{:04}-{:02}-{:02}", date.year(), date.month(), date.day())
}

fn check_split_and_merge(
    [early_day, split_day, merge_day]: [u8; 3],
    amounts: [u32; 4],
    [early_rank, lower_rank, upper_rank, merge_rank]: [u8; 4],
) -> Result<(), TestCaseError> {
    let date = |month, day| PriceDate::new(2026, month, day).map_err(failure);
    let early = date(1, early_day)?;
    let split = date(2, split_day)?;
    let merge = date(3, merge_day)?;
    let [early_text, split_text, merge_text] = [early, split, merge].map(date_text);
    let [first, low, high, last] = amounts.map(|amount| format!("0.{amount:010}"));
    let original = Term::usd("B-ORIGINAL", &early_text, ["0", "Inf"], &first);
    let lower = Term::usd("C-LOWER", &split_text, ["0", "10"], &low);
    let upper = Term::usd("D-UPPER", &split_text, ["010", "Inf"], &high);
    let merged_key = format!("{SKU}.A-MERGED.{SKU}.A-MERGED.SharedRate");
    let merged = Term {
        dimension_key: Some(&merged_key),
        ..Term::usd("A-MERGED", &merge_text, ["0", "Inf"], &last)
    };
    let mut input = [
        (early_rank, original),
        (lower_rank, lower),
        (upper_rank, upper),
        (merge_rank, merged),
    ];
    input.sort_unstable_by_key(|(rank, term)| (*rank, term.code));
    let index = ingest(&input.map(|(_, term)| term)).map_err(failure)?;
    let offer = lookup(&index).map_err(failure)?;
    let [
        converted_first,
        converted_low,
        converted_high,
        converted_last,
    ] = amounts.map(|amount| usd(i128::from(amount)));
    let inner_original = original.quote(early, Some(split), converted_first);
    let inner_lower = lower.quote(split, Some(merge), converted_low);
    let inner_upper = upper.quote(split, Some(merge), converted_high);
    let inner_merged = merged.quote(merge, None, converted_last);
    let expected = [inner_original, inner_lower, inner_upper, inner_merged];
    prop_assert_eq!(index.rate_count(), expected.len());
    prop_assert!(offer.rates().iter().map(Quote::from).eq(expected));
    for (on, current_expected) in [
        (date(1, 1)?, [].as_slice()),
        (early, [inner_original].as_slice()),
        (
            date(2, split_day.saturating_sub(1))?,
            [inner_original].as_slice(),
        ),
        (split, [inner_lower, inner_upper].as_slice()),
        (
            date(3, merge_day.saturating_sub(1))?,
            [inner_lower, inner_upper].as_slice(),
        ),
        (merge, [inner_merged].as_slice()),
        (date(3, 31)?, [inner_merged].as_slice()),
    ] {
        prop_assert!(
            offer
                .rates_at(on)
                .map(Quote::from)
                .eq(current_expected.iter().copied()),
            "unexpected prices on {:?}; expected {:?}",
            on,
            current_expected
        );
    }
    Ok(())
}

#[test]
fn rate_metadata_keeps_original_positions_and_wire_values_across_date_boundaries() -> TestResult {
    let early_key = format!("{SKU}.EARLY.SharedRate");
    let late_key = format!("{SKU}.LATE.SharedRate");
    let early_targets = ["EarlyTarget"];
    let late_targets = ["LateTarget"];
    let early = Term {
        dimension_key: Some(&early_key),
        applies_to: &early_targets,
        class: "EarlyPurchase",
        ..Term::usd("EARLY", EARLY, ["0", "Inf"], "0.11")
    };
    let late = Term {
        dimension_key: Some(&late_key),
        applies_to: &late_targets,
        class: "LatePurchase",
        ..Term::usd("LATE", LATE, ["0", "Inf"], "0.22")
    };
    let index = ingest(&[early, late])?;
    let offer = lookup(&index)?;
    let early_date = PriceDate::parse(EARLY)?;
    let late_date = PriceDate::parse(LATE)?;

    assert_eq!(offer.sku(), SKU);
    assert_eq!(offer.dimensions().len(), 2);
    assert!(
        offer
            .dimensions()
            .iter()
            .any(|(key, value)| { key == "regionCode" && value == REGION })
    );
    assert!(
        offer
            .dimensions()
            .iter()
            .any(|(key, value)| { key == "instanceType" && value == "m5.large" })
    );

    let mut early_positions = offer.rate_positions_at(early_date);
    let (early_position, early_rate) = early_positions.next().ok_or("missing early rate")?;
    assert!(early_positions.next().is_none());
    assert!(
        offer
            .rates()
            .get(early_position)
            .is_some_and(|rate| std::ptr::eq(rate, early_rate))
    );
    assert_eq!(early_rate.offer_term_code(), "EARLY");
    assert_eq!(early_rate.rate_code(), early_key);
    assert_eq!(early_rate.amount(), usd(1_100_000_000));
    let early_metadata = offer
        .rate_metadata(early_position)
        .ok_or("missing early rate metadata")?;
    assert_eq!(
        early_metadata.term_attributes(),
        [(
            String::from("purchaseOption"),
            String::from("EarlyPurchase")
        )]
    );
    assert!(
        early_metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["EarlyTarget"])
    );

    let mut late_positions = offer.rate_positions_at(late_date);
    let (position, rate) = late_positions
        .next()
        .ok_or("missing still-effective early rate")?;
    assert_eq!(position, early_position);
    assert!(std::ptr::eq(rate, early_rate));
    let (late_position, late_rate) = late_positions.next().ok_or("missing late rate")?;
    assert!(late_positions.next().is_none());
    assert!(
        offer
            .rates()
            .get(late_position)
            .is_some_and(|item_rate| std::ptr::eq(item_rate, late_rate))
    );
    assert_ne!(early_position, late_position);
    assert_eq!(late_rate.offer_term_code(), "LATE");
    assert_eq!(late_rate.rate_code(), late_key);
    assert_eq!(late_rate.amount(), usd(2_200_000_000));
    let late_metadata = offer
        .rate_metadata(late_position)
        .ok_or("missing late rate metadata")?;
    assert_eq!(
        late_metadata.term_attributes(),
        [(String::from("purchaseOption"), String::from("LatePurchase"))]
    );
    assert!(
        late_metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["LateTarget"])
    );
    Ok(())
}

#[test]
fn hours_alias_cutover_preserves_wire_units_and_prices_at_exact_instants() -> TestResult {
    let early_text = "2026-01-02T22:33:19Z";
    let late_text = "2026-02-10T22:33:19Z";
    let early = Term {
        unit: "Hrs",
        ..Term::usd("EARLY-HRS", early_text, ["0", "Inf"], "0.11")
    };
    let late = Term {
        unit: "Hours",
        ..Term::usd("LATE-HOURS", late_text, ["0", "Inf"], "0.22")
    };
    let index = ingest(&[late, early])?;
    let offer = lookup(&index)?;
    let early_start = PriceInstant::parse(early_text)?;
    let late_start = PriceInstant::parse(late_text)?;
    let early_before = PriceInstant::parse("2026-01-02T22:33:18Z")?;
    let late_before = PriceInstant::parse("2026-02-10T22:33:18Z")?;
    let late_after = PriceInstant::parse("2026-02-10T22:33:20Z")?;
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(10_000_000_000))?;

    assert!(offer.rates_at_instant(early_before).next().is_none());

    let mut active = offer.rates_at_instant(early_start);
    let early_rate = active.next().ok_or("missing rate at the exact Hrs start")?;
    assert!(active.next().is_none());
    assert_eq!(early_rate.unit(), "Hrs");
    assert_eq!(early_rate.effective_interval().starts_at(), early_start);
    assert_eq!(early_rate.effective_interval().ends_at(), Some(late_start));
    let early_total = price_quantity(
        early_rate.as_rate().ok_or("Hrs rate is not hourly")?,
        quantity,
    )?;
    assert_eq!(early_total.amount(), usd(1_100_000_000));
    assert_eq!(early_total.rate_date(), early_start.date());

    let mut next_active = offer.rates_at_instant(late_before);
    let prior_rate = next_active
        .next()
        .ok_or("missing Hrs rate before cutover")?;
    assert!(next_active.next().is_none());
    assert_eq!(prior_rate.unit(), "Hrs");
    let prior_total = price_quantity(
        prior_rate.as_rate().ok_or("prior Hrs rate is not hourly")?,
        quantity,
    )?;
    assert_eq!(prior_total.amount(), usd(1_100_000_000));
    assert_eq!(prior_total.rate_date(), early_start.date());

    for instant in [late_start, late_after] {
        let mut active_at_instant = offer.rates_at_instant(instant);
        let late_rate = active_at_instant
            .next()
            .ok_or("missing Hours rate at or after cutover")?;
        assert!(active_at_instant.next().is_none());
        assert_eq!(late_rate.unit(), "Hours");
        assert_eq!(late_rate.effective_interval().starts_at(), late_start);
        let late_total = price_quantity(
            late_rate.as_rate().ok_or("Hours rate is not hourly")?,
            quantity,
        )?;
        assert_eq!(late_total.amount(), usd(2_200_000_000));
        assert_eq!(late_total.rate_date(), late_start.date());
    }
    Ok(())
}

#[test]
fn upper_unicode_surrogate_pairs_resolve_through_public_lookup_and_duplicate_keys_reject()
-> TestResult {
    let index = ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION)?,
        &unicode_offer(r#""regionCode":"us-east-1","\uD840\uDC00":"\uD840\uDC00""#),
    )?;
    let offer = index
        .sku("U", &[("𠀀", "𠀀"), ("regionCode", REGION)])
        .ok_or("escaped upper Unicode attribute did not match its literal lookup")?;
    assert_eq!(offer.rates().len(), 1);
    assert_eq!(offer.rates()[0].unit(), "Hrs");

    assert_eq!(
        ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION)?,
            &unicode_offer(r#""regionCode":"us-east-1","𠀀":"literal","\uD840\uDC00":"escaped""#),
        ),
        Err(OfferListError::Malformed),
    );
    Ok(())
}

#[test]
fn ten_place_usd_last_tick_keeps_its_public_active_index_position_and_metadata() -> TestResult {
    let base_targets = ["BaseTarget"];
    let tick_targets = ["LastTickTarget"];
    let base = Term {
        applies_to: &base_targets,
        class: "A-BASE",
        ..Term::usd("BASE", EARLY, ["0", "Inf"], "0.25")
    };
    let last_tick = Term {
        applies_to: &tick_targets,
        class: "Z-LAST-TICK",
        ..Term::usd("LAST-TICK", EARLY, ["0", "Inf"], "0.0000000001")
    };
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[last_tick, base])?,
    )?;
    let offer = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    let date = PriceDate::parse(EARLY)?;
    let mut positions = offer.rate_positions_at(date);
    let (base_position, base_rate) = positions.next().ok_or("missing base rate")?;
    let (tick_position, tick_rate) = positions.next().ok_or("missing last-tick rate")?;

    assert!(positions.next().is_none());
    assert_eq!(base_position, 0);
    assert_eq!(base_rate.offer_term_code(), "BASE");
    assert_eq!(base_rate.amount(), usd(2_500_000_000));
    assert_eq!(tick_position, 1);
    assert!(
        offer
            .rates()
            .get(tick_position)
            .is_some_and(|rate| std::ptr::eq(rate, tick_rate))
    );
    assert_eq!(tick_rate.offer_term_code(), "LAST-TICK");
    assert_eq!(tick_rate.amount(), usd(1));
    let base_metadata = offer
        .rate_metadata(base_position)
        .ok_or("missing base metadata")?;
    assert_eq!(
        base_metadata.term_attributes(),
        [(String::from("purchaseOption"), String::from("A-BASE"))]
    );
    assert!(
        base_metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["BaseTarget"])
    );
    let tick_metadata = offer
        .rate_metadata(tick_position)
        .ok_or("missing last-tick metadata")?;
    assert_eq!(
        tick_metadata.term_attributes(),
        [(String::from("purchaseOption"), String::from("Z-LAST-TICK"))]
    );
    assert!(
        tick_metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["LastTickTarget"])
    );
    Ok(())
}

#[test]
fn eleven_place_usd_rejection_preserves_active_index_and_allows_distinct_recovery() -> TestResult {
    let original = Term::usd("ORIGINAL", EARLY, ["0", "Inf"], "0.0000000001");
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[original])?,
    )?;
    let original_index = active.as_ref().ok_or(OfferListError::Malformed)?.clone();
    let partial = Term::usd("PARTIAL", LATE, ["0", "Inf"], "0.0000000002");
    let invalid = Term::usd("TOO-PRECISE", LATE, ["0", "Inf"], "0.00000000001");
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[partial, invalid])?,
        ),
        Err(OfferListError::InvalidPrice(PriceError::TooPrecise)),
    );
    assert_eq!(active.as_ref(), Some(&original_index));
    let original_offer = lookup(&original_index)?;
    assert!(
        original_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([original.quote(PriceDate::parse(EARLY)?, None, usd(1)),])
    );

    let recovered_targets = ["RecoveredTarget"];
    let recovered = Term {
        class: "RECOVERED",
        applies_to: &recovered_targets,
        ..Term::usd("RECOVERED", LATE, ["0", "Inf"], "0.0000000003")
    };
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[recovered])?,
    )?;
    let recovered_index = active.as_ref().ok_or(OfferListError::Malformed)?;
    assert_ne!(recovered_index, &original_index);
    let recovered_offer = lookup(recovered_index)?;
    let recovered_date = PriceDate::parse(LATE)?;
    assert!(
        recovered_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([recovered.quote(recovered_date, None, usd(3)),])
    );
    let metadata = recovered_offer
        .rate_metadata(0)
        .ok_or("missing recovery metadata")?;
    assert_eq!(
        metadata.term_attributes(),
        [(String::from("purchaseOption"), String::from("RECOVERED"))]
    );
    assert!(
        metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["RecoveredTarget"])
    );
    assert!(
        recovered_offer
            .rates_at(PriceDate::parse(EARLY)?)
            .next()
            .is_none()
    );
    Ok(())
}

#[test]
fn dated_split_and_merge_replace_all_tiers_of_the_same_suffix() -> Result<(), TestCaseError> {
    check_split_and_merge([2, 10, 22], [11, 22, 33, 44], [2, 3, 0, 1])
}

#[test]
fn same_date_tiers_allow_touching_but_reject_overlap_and_duplicates() -> TestResult {
    let date = PriceDate::parse(EARLY)?;
    let lower = Term::usd("A-LOWER", EARLY, ["0", "10"], "0.01");
    let upper = Term::usd("Z-UPPER", EARLY, ["010", "Inf"], "0.02");
    let index = ingest(&[upper, lower])?;
    assert!(lookup(&index)?.rates_at(date).map(Quote::from).eq([
        lower.quote(date, None, usd(100_000_000)),
        upper.quote(date, None, usd(200_000_000)),
    ]));

    for (tier, error) in [
        (["09", "Inf"], OfferListError::InvalidRange),
        (["00", "010"], OfferListError::DuplicateRate),
    ] {
        let invalid = Term { tier, ..upper };
        assert_eq!(
            ingest_offer_file(
                Partition::Aws,
                Region::parse(REGION)?,
                &offer_bytes(&[invalid, lower])?,
            ),
            Err(error),
            "same-date tier {tier:?}",
        );
    }
    Ok(())
}

#[test]
fn same_date_duplicate_applicability_order_rejects_without_replacing_and_recovers() -> TestResult {
    let original_targets = ["S", "M", "S"];
    let original = Term {
        applies_to: &original_targets,
        ..Term::usd("ORIGINAL", EARLY, ["0", "Inf"], "0.01")
    };
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[original])?,
    )?;
    let original_index = active.as_ref().ok_or(OfferListError::Malformed)?.clone();
    let original_date = PriceDate::parse(EARLY)?;
    let original_quote = original.quote(original_date, None, usd(100_000_000));
    let original_offer = lookup(&original_index)?;
    assert!(
        original_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([original_quote])
    );
    let metadata = original_offer
        .rate_metadata(0)
        .ok_or("missing original rate metadata")?;
    assert!(
        metadata
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["M", "S"])
    );

    let first_targets = ["S", "M", "S"];
    let second_targets = ["M", "S"];
    let first = Term {
        applies_to: &first_targets,
        ..Term::usd("DUPLICATE-A", LATE, ["0", "Inf"], "0.02")
    };
    let second = Term {
        applies_to: &second_targets,
        ..Term::usd("DUPLICATE-B", LATE, ["0", "Inf"], "0.03")
    };
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[first, second])?,
        ),
        Err(OfferListError::DuplicateRate),
    );
    assert_eq!(active.as_ref(), Some(&original_index));
    let retained_offer = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert!(
        retained_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([original_quote])
    );
    assert!(
        retained_offer
            .rate_metadata(0)
            .ok_or("missing retained rate metadata")?
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["M", "S"])
    );

    let recovered_targets = ["RecoveredTarget"];
    let recovered = Term {
        applies_to: &recovered_targets,
        ..Term::usd("RECOVERED", LATE, ["0", "Inf"], "0.04")
    };
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[recovered])?,
    )?;
    let recovered_offer = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    let recovered_date = PriceDate::parse(LATE)?;
    assert!(
        recovered_offer
            .rates_at(recovered_date)
            .map(Quote::from)
            .eq([recovered.quote(recovered_date, None, usd(400_000_000))])
    );
    assert!(recovered_offer.rates_at(original_date).next().is_none());
    assert!(
        recovered_offer
            .rate_metadata(0)
            .ok_or("missing recovered rate metadata")?
            .applies_to()
            .iter()
            .map(String::as_str)
            .eq(["RecoveredTarget"])
    );
    Ok(())
}

#[test]
fn sparse_tier_revision_preserves_non_overlapping_active_tier() -> TestResult {
    let revised_date = "2026-03-15";
    let lower = Term::usd("A-LOWER", EARLY, ["0", "10"], "0.01");
    let upper = Term::usd("M-UPPER", LATE, ["10", "Inf"], "0.02");
    let revised = Term::usd("Z-REVISED", revised_date, ["20", "Inf"], "0.03");
    let index = ingest(&[revised, upper, lower])?;
    let offer = lookup(&index)?;
    let early = PriceDate::parse(EARLY)?;
    let late = PriceDate::parse(LATE)?;
    let revision = PriceDate::parse(revised_date)?;
    let inner_lower = lower.quote(early, None, usd(100_000_000));
    let inner_upper = upper.quote(late, Some(revision), usd(200_000_000));
    let inner_revised = revised.quote(revision, None, usd(300_000_000));

    assert!(
        offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([inner_lower, inner_upper, inner_revised])
    );
    assert!(offer.rates_at(early).map(Quote::from).eq([inner_lower]));
    assert!(
        offer
            .rates_at(late)
            .map(Quote::from)
            .eq([inner_lower, inner_upper])
    );
    assert!(
        offer
            .rates_at(revision)
            .map(Quote::from)
            .eq([inner_lower, inner_revised])
    );
    assert!(
        offer
            .rates_at(PriceDate::parse("2026-04-01")?)
            .map(Quote::from)
            .eq([inner_lower, inner_revised])
    );
    Ok(())
}

#[test]
fn revising_one_currency_unit_and_term_attribute_combination_leaves_others_active() -> TestResult {
    let original = Term {
        eur: Some("0.02"),
        ..Term::usd("Z-ORIGINAL", EARLY, ["0", "10"], "0.01")
    };
    let other_unit = Term {
        unit: "GB",
        ..Term::usd("X-UNIT", EARLY, ["0", "10"], "0.03")
    };
    let other_class = Term {
        class: "Alternate",
        ..Term::usd("Y-CLASS", EARLY, ["0", "10"], "0.04")
    };
    let revised = Term::usd("A-REVISED", LATE, ["0", "20"], "0.05");
    let index = ingest(&[revised, original, other_unit, other_class])?;
    let offer = lookup(&index)?;
    assert_eq!(
        index.sku(SKU, &[("instanceType", "m5.large"), ("regionCode", REGION)]),
        Some(offer),
    );
    assert_eq!(
        index.sku(
            SKU,
            &[("regionCode", REGION), ("instanceType", "m5.xlarge")]
        ),
        None,
    );
    let early = PriceDate::parse(EARLY)?;
    let late = PriceDate::parse(LATE)?;
    let class = other_class.quote(early, None, usd(400_000_000));
    let unit = other_unit.quote(early, None, usd(300_000_000));
    let eur = original.quote(early, None, Money::new(200_000_000, Currency::EUR));
    let inner_original = original.quote(early, Some(late), usd(100_000_000));
    let inner_revised = revised.quote(late, None, usd(500_000_000));
    assert!(
        offer
            .rates_at(early)
            .map(Quote::from)
            .eq([class, unit, eur, inner_original])
    );
    assert!(
        offer
            .rates_at(late)
            .map(Quote::from)
            .eq([class, unit, eur, inner_revised])
    );
    Ok(())
}

#[test]
fn on_demand_and_reserved_revisions_keep_independent_effective_windows() -> TestResult {
    let reserved_revision_date = "2026-03-15";
    let on_demand_original = Term::usd("OD-ORIGINAL", EARLY, ["0", "Inf"], "0.01");
    let reserved_original = Term {
        term_type: "Reserved",
        ..Term::usd("R-ORIGINAL", EARLY, ["0", "Inf"], "0.02")
    };
    let on_demand_revision = Term::usd("OD-REVISION", LATE, ["0", "Inf"], "0.03");
    let reserved_revision = Term {
        term_type: "Reserved",
        ..Term::usd("R-REVISION", reserved_revision_date, ["0", "Inf"], "0.04")
    };
    let index = ingest(&[
        reserved_revision,
        on_demand_original,
        reserved_original,
        on_demand_revision,
    ])?;
    let offer = lookup(&index)?;
    let early = PriceDate::parse(EARLY)?;
    let late = PriceDate::parse(LATE)?;
    let parsed_reserved_revision_date = PriceDate::parse(reserved_revision_date)?;
    let on_demand_original_quote = on_demand_original.quote(early, Some(late), usd(100_000_000));
    let reserved_original_quote =
        reserved_original.quote(early, Some(parsed_reserved_revision_date), usd(200_000_000));
    let on_demand_revision_quote = on_demand_revision.quote(late, None, usd(300_000_000));
    let reserved_revision_quote =
        reserved_revision.quote(parsed_reserved_revision_date, None, usd(400_000_000));

    assert!(offer.rates().iter().map(Quote::from).eq([
        on_demand_original_quote,
        reserved_original_quote,
        on_demand_revision_quote,
        reserved_revision_quote,
    ]));
    assert!(
        offer
            .rates_at(early)
            .map(Quote::from)
            .eq([on_demand_original_quote, reserved_original_quote,])
    );
    assert!(
        offer
            .rates_at(late)
            .map(Quote::from)
            .eq([reserved_original_quote, on_demand_revision_quote,])
    );
    assert!(
        offer
            .rates_at(parsed_reserved_revision_date)
            .map(Quote::from)
            .eq([on_demand_revision_quote, reserved_revision_quote])
    );
    assert!(
        offer
            .rates_at(PriceDate::parse("2026-04-01")?)
            .map(Quote::from)
            .eq([on_demand_revision_quote, reserved_revision_quote])
    );
    Ok(())
}

#[test]
fn disjoint_applicability_sets_keep_independent_effective_cutovers() -> TestResult {
    let s = ["S", "M", "S"];
    let s_reversed = ["M", "S"];
    let m = ["M"];
    let s_original = Term {
        applies_to: &s,
        ..Term::usd("A-S-ORIGINAL", EARLY, ["0", "Inf"], "0.01")
    };
    let m_original = Term {
        applies_to: &m,
        ..Term::usd("B-M-ORIGINAL", "2026-01-15", ["0", "Inf"], "0.02")
    };
    let s_revised = Term {
        applies_to: &s_reversed,
        ..Term::usd("C-S-REVISED", LATE, ["0", "Inf"], "0.03")
    };
    let m_revised = Term {
        applies_to: &m,
        ..Term::usd("D-M-REVISED", "2026-03-01", ["0", "Inf"], "0.04")
    };
    let index = ingest(&[m_revised, s_original, m_original, s_revised])?;
    let offer = lookup(&index)?;
    let jan_2 = PriceDate::parse(EARLY)?;
    let jan_15 = PriceDate::parse("2026-01-15")?;
    let feb_10 = PriceDate::parse(LATE)?;
    let mar_1 = PriceDate::parse("2026-03-01")?;
    let s_original_quote = s_original.quote(jan_2, Some(feb_10), usd(100_000_000));
    let m_original_quote = m_original.quote(jan_15, Some(mar_1), usd(200_000_000));
    let s_revised_quote = s_revised.quote(feb_10, None, usd(300_000_000));
    let m_revised_quote = m_revised.quote(mar_1, None, usd(400_000_000));

    assert!(offer.rates().iter().map(Quote::from).eq([
        s_original_quote,
        m_original_quote,
        s_revised_quote,
        m_revised_quote,
    ]));
    assert!(offer.rates().iter().enumerate().all(|(position, _)| {
        offer.rate_metadata(position).is_some_and(|metadata| {
            metadata
                .term_attributes()
                .iter()
                .map(|(key, value)| (key.as_str(), value.as_str()))
                .eq([("purchaseOption", "Standard")])
                && if position == 0 || position == 2 {
                    metadata
                        .applies_to()
                        .iter()
                        .map(String::as_str)
                        .eq(["M", "S"])
                } else {
                    metadata.applies_to().iter().map(String::as_str).eq(["M"])
                }
        })
    }));
    assert!(
        offer
            .rates_at(jan_2)
            .map(Quote::from)
            .eq([s_original_quote])
    );
    assert!(
        offer
            .rates_at(jan_15)
            .map(Quote::from)
            .eq([s_original_quote, m_original_quote])
    );
    assert!(
        offer
            .rates_at(feb_10)
            .map(Quote::from)
            .eq([m_original_quote, s_revised_quote])
    );
    assert!(
        offer
            .rates_at(mar_1)
            .map(Quote::from)
            .eq([s_revised_quote, m_revised_quote])
    );
    Ok(())
}

#[test]
fn applicability_only_a_b_a_rates_keep_their_effective_cutover_in_public_date_lookups() -> TestResult
{
    let a = ["A"];
    let b = ["B"];
    let a_early = Term {
        applies_to: &a,
        ..Term::usd("A-EARLY", EARLY, ["0", "Inf"], "0.01")
    };
    let b_middle = Term {
        applies_to: &b,
        ..Term::usd("B-MIDDLE", "2026-01-15", ["0", "Inf"], "0.02")
    };
    let a_late = Term {
        applies_to: &a,
        ..Term::usd("C-LATE", LATE, ["0", "Inf"], "0.03")
    };
    let index = ingest(&[a_late, b_middle, a_early])?;
    let offer = lookup(&index)?;
    let early = PriceDate::parse(EARLY)?;
    let middle = PriceDate::parse("2026-01-15")?;
    let late = PriceDate::parse(LATE)?;
    let a_early_quote = a_early.quote(early, Some(late), usd(100_000_000));
    let b_middle_quote = b_middle.quote(middle, None, usd(200_000_000));
    let a_late_quote = a_late.quote(late, None, usd(300_000_000));

    assert!(offer.rates().iter().map(Quote::from).eq([
        a_early_quote,
        b_middle_quote,
        a_late_quote,
    ]));
    for (position, expected) in [(0, "A"), (1, "B"), (2, "A")] {
        assert!(offer.rate_metadata(position).is_some_and(|metadata| {
            metadata
                .applies_to()
                .iter()
                .map(String::as_str)
                .eq([expected])
        }));
    }
    assert!(offer.rates_at(early).map(Quote::from).eq([a_early_quote]));
    assert!(
        offer
            .rates_at(middle)
            .map(Quote::from)
            .eq([a_early_quote, b_middle_quote])
    );
    assert!(
        offer
            .rates_at(late)
            .map(Quote::from)
            .eq([b_middle_quote, a_late_quote])
    );
    Ok(())
}

#[test]
fn malformed_compound_keys_reject_without_replacing_active_offer_and_allow_recovery() -> TestResult
{
    let original_key = format!("{SKU}.VALID.{SKU}.VALID.SharedRate");
    let original = Term {
        dimension_key: Some(&original_key),
        ..Term::usd("VALID", EARLY, ["0", "Inf"], "0.01")
    };
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[original])?,
    )?;
    let original_date = PriceDate::parse(EARLY)?;
    let original_quote = original.quote(original_date, None, usd(100_000_000));
    let before_rejection = (*lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?).clone();
    assert!(
        before_rejection
            .rates_at(original_date)
            .map(Quote::from)
            .eq([original_quote])
    );

    let malformed_keys = [
        format!("{SKU}.VALID.wrong-sku.WRONG-TERM.SharedRate"),
        format!("{SKU}.VALID.Wrong-Sku.WRONG-TERM.SharedRate"),
        format!("{SKU}.VALID.WRONG-SKU.WRONG-TERM.SharedRate"),
        format!("{SKU}.VALID.{SKU}.WRONG-TERM.SharedRate"),
        format!("{SKU}.WRONG-TERM.SharedRate"),
    ];
    for key in &malformed_keys {
        let malformed = Term {
            dimension_key: Some(key),
            ..Term::usd("VALID", LATE, ["0", "Inf"], "0.02")
        };
        assert_eq!(
            activate_offer_file(
                &mut active,
                Partition::Aws,
                Region::parse(REGION)?,
                &offer_bytes(&[malformed])?,
            ),
            Err(OfferListError::InconsistentSku),
            "malformed dimension key {key:?}",
        );
        let after_rejection = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
        assert_eq!(after_rejection, &before_rejection);
        assert!(
            after_rejection
                .rates_at(original_date)
                .map(Quote::from)
                .eq([original_quote]),
            "default SKU lookup changed after rejecting {key:?}",
        );
    }

    let recovered = Term::usd("RECOVERED", LATE, ["0", "Inf"], "0.03");
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[recovered])?,
    )?;
    let recovered_offer = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    let recovered_date = PriceDate::parse(LATE)?;
    assert!(
        recovered_offer
            .rates_at(recovered_date)
            .map(Quote::from)
            .eq([recovered.quote(recovered_date, None, usd(300_000_000))])
    );
    assert!(recovered_offer.rates_at(original_date).next().is_none());
    Ok(())
}

#[test]
fn matching_rate_code_and_dimension_key_still_require_a_valid_compound_key() -> TestResult {
    let term = Term::usd("VALID", EARLY, ["0", "Inf"], "0.01");
    let compound = format!("{SKU}.VALID.{SKU}.VALID.SharedRate");
    let control = Term {
        dimension_key: Some(&compound),
        ..term
    };
    let index = ingest(&[control])?;
    let date = PriceDate::parse(EARLY)?;
    let offer = lookup(&index)?;
    assert!(
        offer
            .rates_at(date)
            .map(IndexedRate::rate_code)
            .eq([compound.as_str()])
    );
    assert!(offer.rates_at(date).map(Quote::from).eq([control.quote(
        date,
        None,
        usd(100_000_000)
    )]));

    for key in [
        String::from("WRONG-SKU.VALID.SharedRate"),
        String::from("WRONG-SKU.WRONG-TERM"),
        format!("{SKU}.VALID.WRONG-SKU.VALID.SharedRate"),
        format!("{SKU}.WRONG-TERM.SharedRate"),
        format!("{SKU}.VALID.{SKU}.WRONG-TERM.SharedRate"),
        format!("{SKU}.VALID.WRONG-SKU.WRONG-TERM.SharedRate"),
        format!("{SKU}.VALID.WRONG-SKU.WRONG-TERM"),
        format!("{SKU}.VALID."),
    ] {
        let invalid = Term {
            dimension_key: Some(&key),
            ..term
        };
        assert_eq!(
            ingest_offer_file(
                Partition::Aws,
                Region::parse(REGION)?,
                &offer_bytes(&[invalid])?,
            ),
            Err(OfferListError::InconsistentSku),
            "dimension key and rateCode both equal {key:?}",
        );
    }
    Ok(())
}

#[test]
fn dotted_short_suffix_is_accepted_and_ambiguous_suffix_rejects_without_blocking_recovery()
-> TestResult {
    const DOTTED: &str = "REVISION-SKU.VALID.rate.v2";
    const PATCHED: &str = "REVISION-SKU.VALID.rate.v2.patch";

    let accepted = Term {
        dimension_key: Some(DOTTED),
        ..Term::usd("VALID", EARLY, ["0", "Inf"], "0.01")
    };
    let intake = ingest(&[accepted])?;
    let early = PriceDate::parse(EARLY)?;
    let intake_offer = lookup(&intake)?;
    assert!(
        intake_offer
            .rates_at(early)
            .map(IndexedRate::rate_code)
            .eq([DOTTED])
    );
    assert!(
        intake_offer
            .rates_at(early)
            .map(Quote::from)
            .eq([accepted.quote(early, None, usd(100_000_000)),])
    );

    let short_multi_suffix_key = PATCHED.to_owned();
    let short_multi_suffix = Term {
        dimension_key: Some(&short_multi_suffix_key),
        ..Term::usd("VALID", EARLY, ["0", "Inf"], "0.01")
    };
    let short_multi_index = ingest(&[short_multi_suffix])?;
    assert!(
        lookup(&short_multi_index)?
            .rates_at(early)
            .map(IndexedRate::rate_code)
            .eq([short_multi_suffix_key.as_str()])
    );
    assert!(
        lookup(&short_multi_index)?
            .rates_at(early)
            .map(Quote::from)
            .eq([short_multi_suffix.quote(early, None, usd(100_000_000))])
    );

    let compound_multi_suffix_key = format!("{SKU}.VALID.{SKU}.VALID.rate.v2.patch");
    let compound_multi_suffix = Term {
        dimension_key: Some(&compound_multi_suffix_key),
        ..Term::usd("VALID", EARLY, ["0", "Inf"], "0.01")
    };
    let compound_multi_index = ingest(&[compound_multi_suffix])?;
    assert!(
        lookup(&compound_multi_index)?
            .rates_at(early)
            .map(IndexedRate::rate_code)
            .eq([compound_multi_suffix_key.as_str()])
    );

    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[accepted])?,
    )?;
    let before_rejection = (*lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?).clone();
    assert!(
        before_rejection
            .rates_at(early)
            .map(IndexedRate::rate_code)
            .eq([DOTTED])
    );

    let ambiguous_key = format!("{SKU}.VALID.x.VALID");
    let ambiguous = Term {
        dimension_key: Some(&ambiguous_key),
        ..Term::usd("VALID", LATE, ["0", "Inf"], "0.02")
    };
    assert_eq!(
        ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[ambiguous])?,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[ambiguous])?,
        ),
        Err(OfferListError::InconsistentSku),
    );
    let after_rejection = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert_eq!(after_rejection, &before_rejection);
    assert!(
        after_rejection
            .rates_at(early)
            .map(Quote::from)
            .eq([accepted.quote(early, None, usd(100_000_000)),])
    );
    assert!(
        after_rejection
            .rates()
            .iter()
            .map(Quote::from)
            .eq([accepted.quote(early, None, usd(100_000_000))])
    );

    let wrong_inner_key = format!("{SKU}.VALID.WRONG-SKU.WRONG-TERM.SharedRate");
    let wrong_inner = Term {
        dimension_key: Some(&wrong_inner_key),
        ..Term::usd("VALID", LATE, ["0", "Inf"], "0.02")
    };
    assert_eq!(
        ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[wrong_inner])?,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[wrong_inner])?,
        ),
        Err(OfferListError::InconsistentSku),
    );
    let after_wrong_inner_rejection = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert_eq!(after_wrong_inner_rejection, &before_rejection);
    assert!(
        after_wrong_inner_rejection
            .rates_at(early)
            .map(Quote::from)
            .eq([accepted.quote(early, None, usd(100_000_000)),])
    );
    assert!(
        after_wrong_inner_rejection
            .rates()
            .iter()
            .map(Quote::from)
            .eq([accepted.quote(early, None, usd(100_000_000))])
    );

    let missing_leaf_key = format!("{SKU}.VALID.WRONG-SKU.WRONG-TERM");
    let missing_leaf = Term {
        dimension_key: Some(&missing_leaf_key),
        ..Term::usd("VALID", LATE, ["0", "Inf"], "0.02")
    };
    assert_eq!(
        ingest_offer_file(
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[missing_leaf])?,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &offer_bytes(&[missing_leaf])?,
        ),
        Err(OfferListError::InconsistentSku),
    );
    let after_missing_leaf_rejection = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert_eq!(after_missing_leaf_rejection, &before_rejection);
    assert!(
        after_missing_leaf_rejection
            .rates_at(early)
            .map(Quote::from)
            .eq([accepted.quote(early, None, usd(100_000_000)),])
    );
    assert!(
        after_missing_leaf_rejection
            .rates()
            .iter()
            .map(Quote::from)
            .eq([accepted.quote(early, None, usd(100_000_000))]),
        "the leafless two-component suffix must retain the open-ended rate",
    );

    let recovered = Term {
        dimension_key: Some(PATCHED),
        ..Term::usd("VALID", LATE, ["0", "Inf"], "0.03")
    };
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[recovered])?,
    )?;
    let recovered_date = PriceDate::parse(LATE)?;
    let recovered_offer = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert!(
        recovered_offer
            .rates_at(recovered_date)
            .map(IndexedRate::rate_code)
            .eq([PATCHED])
    );
    assert!(
        recovered_offer
            .rates_at(recovered_date)
            .map(Quote::from)
            .eq([recovered.quote(recovered_date, None, usd(300_000_000)),])
    );
    assert!(
        recovered_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([recovered.quote(recovered_date, None, usd(300_000_000))])
    );
    assert!(recovered_offer.rates_at(early).next().is_none());
    Ok(())
}

#[test]
fn dotted_term_rejects_nested_foreign_sku_after_success_and_recovers() -> TestResult {
    const OWNER: &str = "S";

    let accepted_key = format!("{OWNER}.t1.X.rate.v2");
    let accepted = Term {
        sku: OWNER,
        dimension_key: Some(&accepted_key),
        ..Term::usd("t1.X", EARLY, ["0", "Inf"], "0.01")
    };
    let accepted_file = offer_bytes(&[accepted])?;
    let accepted_index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &accepted_file)?;
    let accepted_date = PriceDate::parse(EARLY)?;
    let accepted_quote = accepted.quote(accepted_date, None, usd(100_000_000));
    let accepted_offer = accepted_index
        .sku(OWNER, &DIMENSIONS)
        .ok_or("exact dotted SKU lookup failed")?;
    assert_eq!(accepted_index.rate_count(), 1);
    assert_eq!(accepted_index.products().len(), 1);
    assert!(
        accepted_offer
            .rates_at(accepted_date)
            .map(IndexedRate::rate_code)
            .eq([accepted_key.as_str()])
    );
    assert!(
        accepted_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([accepted_quote])
    );

    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &accepted_file,
    )?;
    assert_eq!(active.as_ref(), Some(&accepted_index));

    let nested_foreign_key = format!("{OWNER}.t1.X.Y.t1.X.hourly");
    let nested_foreign = Term {
        sku: OWNER,
        dimension_key: Some(&nested_foreign_key),
        ..Term::usd("t1.X", LATE, ["0", "Inf"], "0.02")
    };
    let invalid_file = offer_bytes(&[nested_foreign])?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &invalid_file,),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &invalid_file,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(active.as_ref(), Some(&accepted_index));
    let retained_offer = active
        .as_ref()
        .and_then(|index| index.sku(OWNER, &DIMENSIONS))
        .ok_or("accepted dotted SKU was not retained")?;
    assert_eq!(retained_offer, accepted_offer);
    assert!(
        retained_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([accepted_quote])
    );

    let recovery_key = format!("{OWNER}.RECOVERED.rate.v2");
    let recovered = Term {
        sku: OWNER,
        dimension_key: Some(&recovery_key),
        ..Term::usd("RECOVERED", LATE, ["0", "Inf"], "0.03")
    };
    let recovery_file = offer_bytes(&[recovered])?;
    let recovery_index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &recovery_file)?;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &recovery_file,
    )?;
    assert_ne!(recovery_index, accepted_index);
    assert_eq!(active.as_ref(), Some(&recovery_index));
    let recovery_date = PriceDate::parse(LATE)?;
    let recovered_offer = active
        .as_ref()
        .and_then(|index| index.sku(OWNER, &DIMENSIONS))
        .ok_or("recovered dotted SKU lookup failed")?;
    let recovered_quote = recovered.quote(recovery_date, None, usd(300_000_000));
    assert!(
        recovered_offer
            .rates_at(recovery_date)
            .map(IndexedRate::rate_code)
            .eq([recovery_key.as_str()])
    );
    assert!(
        recovered_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([recovered_quote])
    );
    assert!(recovered_offer.rates_at(accepted_date).next().is_none());
    Ok(())
}

#[test]
fn dotted_sku_rejects_undeclared_reparented_term_and_recovers_on_exact_date() -> TestResult {
    const DOTTED_SKU: &str = "S.X";
    const INVALID_RATE_CODE: &str = "S.X.t1.S.X.t2.hourly";

    let accepted_key = format!("{DOTTED_SKU}.t1.hourly");
    let accepted = Term {
        sku: DOTTED_SKU,
        dimension_key: Some(&accepted_key),
        ..Term::usd("t1", EARLY, ["0", "Inf"], "0.01")
    };
    let accepted_file = offer_bytes(&[accepted])?;
    let accepted_index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &accepted_file)?;
    let accepted_date = PriceDate::parse(EARLY)?;
    let accepted_quote = accepted.quote(accepted_date, None, usd(100_000_000));
    let accepted_offer = accepted_index
        .sku(DOTTED_SKU, &DIMENSIONS)
        .ok_or("exact dotted SKU lookup failed")?;
    assert_eq!(accepted_index.rate_count(), 1);
    assert!(
        accepted_offer
            .rates_at(accepted_date)
            .map(IndexedRate::rate_code)
            .eq([accepted_key.as_str()])
    );
    assert!(
        accepted_offer
            .rates_at(accepted_date)
            .map(Quote::from)
            .eq([accepted_quote])
    );

    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &accepted_file,
    )?;
    assert_eq!(active.as_ref(), Some(&accepted_index));

    let invalid = Term {
        sku: DOTTED_SKU,
        dimension_key: Some(INVALID_RATE_CODE),
        ..Term::usd("t1", LATE, ["0", "Inf"], "0.02")
    };
    let invalid_file = offer_bytes(&[invalid])?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &invalid_file,),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &invalid_file,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(active.as_ref(), Some(&accepted_index));
    let retained_offer = active
        .as_ref()
        .and_then(|index| index.sku(DOTTED_SKU, &DIMENSIONS))
        .ok_or("accepted dotted SKU was not retained")?;
    assert!(
        retained_offer
            .rates_at(accepted_date)
            .map(Quote::from)
            .eq([accepted_quote])
    );
    assert!(
        retained_offer
            .rates_at(PriceDate::parse(LATE)?)
            .map(Quote::from)
            .eq([accepted_quote])
    );

    let recovered_key = format!("{DOTTED_SKU}.t3.hourly");
    let recovered = Term {
        sku: DOTTED_SKU,
        dimension_key: Some(&recovered_key),
        ..Term::usd("t3", LATE, ["0", "Inf"], "0.03")
    };
    let recovered_file = offer_bytes(&[recovered])?;
    let recovered_index =
        ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &recovered_file)?;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &recovered_file,
    )?;
    assert_ne!(recovered_index, accepted_index);
    assert_eq!(active.as_ref(), Some(&recovered_index));

    let recovered_date = PriceDate::parse(LATE)?;
    let recovered_quote = recovered.quote(recovered_date, None, usd(300_000_000));
    let recovered_offer = active
        .as_ref()
        .and_then(|index| index.sku(DOTTED_SKU, &DIMENSIONS))
        .ok_or("recovered dotted SKU lookup failed")?;
    assert!(
        recovered_offer
            .rates_at(recovered_date)
            .map(IndexedRate::rate_code)
            .eq([recovered_key.as_str()])
    );
    assert!(
        recovered_offer
            .rates_at(recovered_date)
            .map(Quote::from)
            .eq([recovered_quote])
    );
    assert!(recovered_offer.rates_at(accepted_date).next().is_none());
    Ok(())
}

#[test]
fn declared_short_nested_pair_rejects_without_partial_activation_and_allows_recovery() -> TestResult
{
    let original = Term::usd("t1", EARLY, ["0", "Inf"], "0.01");
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[original])?,
    )?;
    let original_date = PriceDate::parse(EARLY)?;
    let original_quote = original.quote(original_date, None, usd(100_000_000));
    let before_rejection = (*lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?).clone();
    assert!(
        before_rejection
            .rates()
            .iter()
            .map(Quote::from)
            .eq([original_quote])
    );

    let updated = Term::usd("UPDATED", LATE, ["0", "Inf"], "0.02");
    let nested_key = format!("{SKU}.t1.X.t2.hourly");
    let nested = Term {
        dimension_key: Some(&nested_key),
        ..Term::usd("t1", LATE, ["0", "Inf"], "0.03")
    };
    let declared_pair = Term {
        sku: "X",
        ..Term::usd("t2", EARLY, ["0", "Inf"], "0.04")
    };
    let candidate = offer_bytes(&[updated, nested, declared_pair])?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &candidate),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &candidate,
        ),
        Err(OfferListError::InconsistentSku),
    );
    let after_rejection = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert_eq!(after_rejection, &before_rejection);
    assert!(
        after_rejection
            .rates()
            .iter()
            .map(Quote::from)
            .eq([original_quote]),
        "the rejected short nested pair must retain the original open-ended rate",
    );

    let recovered = Term::usd("RECOVERED", LATE, ["0", "Inf"], "0.05");
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[recovered])?,
    )?;
    let recovered_date = PriceDate::parse(LATE)?;
    let recovered_offer = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert!(
        recovered_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([recovered.quote(recovered_date, None, usd(500_000_000))])
    );
    assert!(recovered_offer.rates_at(original_date).next().is_none());
    Ok(())
}

#[test]
fn repeated_owner_prefix_rejects_longer_declared_prefix_and_recovers() -> TestResult {
    let repeated_key = format!("{SKU}.t1.{SKU}.t1.X.hourly");
    let repeated_owner = Term {
        dimension_key: Some(&repeated_key),
        ..Term::usd("t1", EARLY, ["0", "Inf"], "0.01")
    };
    let accepted_file = offer_bytes(&[repeated_owner])?;
    let accepted_index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &accepted_file)?;
    let accepted_date = PriceDate::parse(EARLY)?;
    let accepted_quote = repeated_owner.quote(accepted_date, None, usd(100_000_000));
    let accepted_offer = lookup(&accepted_index)?;
    assert_eq!(accepted_index.rate_count(), 1);
    assert_eq!(accepted_index.products().len(), 1);
    assert_eq!(accepted_offer.rates().len(), 1);
    assert!(
        accepted_offer
            .rates_at(accepted_date)
            .map(IndexedRate::rate_code)
            .eq([repeated_key.as_str()])
    );
    assert!(
        accepted_offer
            .rates_at(accepted_date)
            .map(Quote::from)
            .eq([accepted_quote])
    );
    assert!(
        accepted_offer
            .rates()
            .iter()
            .map(Quote::from)
            .eq([accepted_quote])
    );

    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &accepted_file,
    )?;
    assert_eq!(active.as_ref(), Some(&accepted_index));

    let competing_declaration = Term::usd("t1.X", EARLY, ["0", "Inf"], "0.02");
    let ambiguous_file = offer_bytes(&[repeated_owner, competing_declaration])?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &ambiguous_file,),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &ambiguous_file,
        ),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(active.as_ref(), Some(&accepted_index));

    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &accepted_file,
    )?;
    assert_eq!(active.as_ref(), Some(&accepted_index));

    let recovered = Term::usd("RECOVERED", LATE, ["0", "Inf"], "0.03");
    let recovery_file = offer_bytes(&[recovered])?;
    let recovery_index = ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &recovery_file)?;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &recovery_file,
    )?;
    assert_eq!(active.as_ref(), Some(&recovery_index));
    let recovery_date = PriceDate::parse(LATE)?;
    let recovered_offer = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert_eq!(recovery_index.rate_count(), 1);
    assert!(
        recovered_offer
            .rates_at(recovery_date)
            .map(Quote::from)
            .eq([recovered.quote(recovery_date, None, usd(300_000_000))])
    );
    assert!(recovered_offer.rates_at(accepted_date).next().is_none());
    Ok(())
}

#[test]
fn dotted_m5_rate_rejects_wrong_nested_neighbor_without_partial_activation() -> TestResult {
    let original_key = format!("{SKU}.VALID.m5.large-Hrs");
    let original = Term {
        dimension_key: Some(&original_key),
        ..Term::usd("VALID", EARLY, ["0", "Inf"], "0.01")
    };
    let mut active = None;
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[original])?,
    )?;
    let original_date = PriceDate::parse(EARLY)?;
    let original_quote = original.quote(original_date, None, usd(100_000_000));
    let before_rejection = (*lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?).clone();
    assert!(
        before_rejection
            .rates_at(original_date)
            .map(Quote::from)
            .eq([original_quote])
    );

    let updated_key = format!("{SKU}.NEXT.m5.large-Hrs");
    let updated = Term {
        dimension_key: Some(&updated_key),
        ..Term::usd("NEXT", LATE, ["0", "Inf"], "0.02")
    };
    let wrong_nested_key = format!("{SKU}.WRONG-TERM.WRONG-SKU.WRONG-TERM.SharedRate");
    let wrong_nested = Term {
        dimension_key: Some(&wrong_nested_key),
        ..Term::usd("WRONG-TERM", LATE, ["0", "Inf"], "0.03")
    };
    let invalid_candidate = offer_bytes(&[updated, wrong_nested])?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, Region::parse(REGION)?, &invalid_candidate),
        Err(OfferListError::InconsistentSku),
    );
    assert_eq!(
        activate_offer_file(
            &mut active,
            Partition::Aws,
            Region::parse(REGION)?,
            &invalid_candidate,
        ),
        Err(OfferListError::InconsistentSku),
    );
    let after_rejection = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert_eq!(after_rejection, &before_rejection);
    let updated_date = PriceDate::parse(LATE)?;
    for date in [original_date, updated_date] {
        assert!(
            after_rejection
                .rates_at(date)
                .map(Quote::from)
                .eq([original_quote])
        );
    }
    activate_offer_file(
        &mut active,
        Partition::Aws,
        Region::parse(REGION)?,
        &offer_bytes(&[updated])?,
    )?;
    let recovered = lookup(active.as_ref().ok_or(OfferListError::Malformed)?)?;
    assert!(recovered.rates_at(original_date).next().is_none());
    assert!(
        recovered
            .rates_at(updated_date)
            .map(Quote::from)
            .eq([updated.quote(updated_date, None, usd(200_000_000))])
    );
    Ok(())
}

fn check_seeded_overlap_oracle(
    begin_values: [u8; 4],
    spans: [u8; 4],
    padded_begin: [bool; 4],
    padded_end: [bool; 3],
    open_third: bool,
    order: [u8; 4],
) -> Result<(), TestCaseError> {
    let begins = begin_values.map(u64::from);
    let ends: [u64; 4] = std::array::from_fn(|index| begins[index] + u64::from(spans[index]));
    let finite_ends = [
        Some(ends[0]),
        Some(ends[1]),
        (!open_third).then_some(ends[2]),
        None,
    ];
    let begin_texts: [String; 4] = std::array::from_fn(|index| {
        if padded_begin[index] {
            format!("0{}", begins[index])
        } else {
            begins[index].to_string()
        }
    });
    let end_texts: [String; 4] = std::array::from_fn(|index| match index {
        2 if open_third => String::from("Inf"),
        3 => String::from("Inf"),
        0..=2 if padded_end[index] => format!("0{}", ends[index]),
        _ => ends[index].to_string(),
    });
    let dates = [
        PriceDate::new(2026, 1, 2).map_err(failure)?,
        PriceDate::new(2026, 1, 3).map_err(failure)?,
        PriceDate::new(2026, 1, 4).map_err(failure)?,
        PriceDate::new(2026, 1, 5).map_err(failure)?,
    ];
    let date_texts = dates.map(date_text);
    let codes = ["A-ORIGINAL", "B-REVISION", "C-REVISION", "D-REVISION"];
    let amounts = [100_000_000, 200_000_000, 300_000_000, 400_000_000];
    let amount_texts = ["0.01", "0.02", "0.03", "0.04"];
    let terms: [Term<'_>; 4] = std::array::from_fn(|index| {
        Term::usd(
            codes[index],
            &date_texts[index],
            [&begin_texts[index], &end_texts[index]],
            amount_texts[index],
        )
    });
    let overlaps = |left: usize, right: usize| {
        finite_ends[left].map_or(true, |end| begins[right] < end)
            && finite_ends[right].map_or(true, |end| begins[left] < end)
    };
    let expected_ends: [Option<PriceDate>; 4] = std::array::from_fn(|index| {
        (index + 1..4)
            .find(|&later| overlaps(index, later))
            .map(|later| dates[later])
    });
    let expected: [Quote<'_>; 4] = std::array::from_fn(|index| {
        terms[index].quote(dates[index], expected_ends[index], usd(amounts[index]))
    });
    let mut input: [(u8, Term<'_>); 4] = std::array::from_fn(|index| (order[index], terms[index]));
    input.sort_unstable_by_key(|(rank, term)| (*rank, term.code));
    let inner_input = input.map(|(_, term)| term);
    let index = ingest(&inner_input).map_err(failure)?;
    let offer = lookup(&index).map_err(failure)?;

    prop_assert_eq!(index.rate_count(), expected.len());
    prop_assert!(offer.rates().iter().map(Quote::from).eq(expected));
    for on in [
        PriceDate::new(2026, 1, 1).map_err(failure)?,
        dates[0],
        dates[1],
        dates[2],
        dates[3],
    ] {
        prop_assert!(
            offer.rates_at(on).map(Quote::from).eq(expected
                .iter()
                .copied()
                .filter(|rate| { rate.start <= on && rate.end.map_or(true, |end| on < end) })),
            "unexpected active tiers on {:?}",
            on,
        );
    }
    Ok(())
}

#[test]
fn crossing_tiers_match_independent_overlap_oracle() -> Result<(), TestCaseError> {
    check_seeded_overlap_oracle(
        [0, 10, 5, 0],
        [10, 10, 10, 20],
        [true, false, true, false],
        [true, false, true],
        false,
        [3, 2, 1, 0],
    )
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 64,
        rng_seed: RngSeed::Fixed(0xA102),
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_tier_revisions_match_independent_half_open_overlap_oracle(
        begin_values in prop::array::uniform4(0u8..=30),
        spans in prop::array::uniform4(1u8..=20),
        padded_begin in prop::array::uniform4(any::<bool>()),
        padded_end in prop::array::uniform3(any::<bool>()),
        open_third in any::<bool>(),
        order in prop::array::uniform4(any::<u8>()),
    ) {
        check_seeded_overlap_oracle(
            begin_values,
            spans,
            padded_begin,
            padded_end,
            open_third,
            order,
        )?;
    }

    #[test]
    fn dated_revisions_follow_effective_dates_for_generated_dates_amounts_and_input_order(
        early in 2u8..=27,
        split in 2u8..=27,
        merge in 2u8..=27,
        first in 1u32..=999_999,
        low in 1_000_000u32..=1_999_999,
        high in 2_000_000u32..=2_999_999,
        last in 3_000_000u32..=3_999_999,
        order in prop::array::uniform4(any::<u8>()),
    ) {
        check_split_and_merge([early, split, merge], [first, low, high, last], order)?;
    }
}
