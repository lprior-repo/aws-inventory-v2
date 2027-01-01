use super::*;
use serde_json::json;

fn offer(
    early: (&str, &str),
    late: (&str, &str),
    late_date: &str,
    late_amount: &str,
) -> Result<Vec<u8>, serde_json::Error> {
    let term = |code: &str, date: &str, (begin, end): (&str, &str), amount: &str| {
        let key = format!("S.{code}.hourly");
        json!({
            "sku": "S", "offerTermCode": code, "effectiveDate": date,
            "termAttributes": {"operation": ""},
            "priceDimensions": {
                (key.clone()): {
                    "rateCode": key, "description": "Hourly", "unit": "Hrs",
                    "beginRange": begin, "endRange": end, "appliesTo": ["S"],
                    "pricePerUnit": {"USD": amount}
                }
            }
        })
    };
    serde_json::to_vec(&json!({
        "formatVersion": "v1.0", "publicationDate": "2026-02-01T00:00:00Z",
        "products": {"S": {"sku": "S", "attributes": {"regionCode": "us-east-1"}}},
        "terms": {"OnDemand": {"S": {
            "S.a": term("a", "2026-01-01", early, "0.096"),
            "S.b": term("b", late_date, late, late_amount)
        }}}
    }))
}

#[derive(Clone, Copy)]
struct AssignmentRate {
    code: &'static str,
    purchase_option: &'static str,
    currency: &'static str,
    start: &'static str,
    begin: u64,
    end: Option<u64>,
    amount: &'static str,
    reverse_attributes: bool,
}

const fn assignment_rate(
    code: &'static str,
    purchase_option: &'static str,
    currency: &'static str,
    start: &'static str,
    begin: u64,
    end: Option<u64>,
    amount: &'static str,
    reverse_attributes: bool,
) -> AssignmentRate {
    AssignmentRate {
        code,
        purchase_option,
        currency,
        start,
        begin,
        end,
        amount,
        reverse_attributes,
    }
}

const ASSIGNMENT_RATES: [AssignmentRate; 12] = [
    assignment_rate(
        "USD-BASE",
        "Standard",
        "USD",
        "2026-01-01",
        0,
        None,
        "0.101",
        false,
    ),
    assignment_rate(
        "EUR-BASE",
        "Standard",
        "EUR",
        "2026-01-05",
        0,
        None,
        "0.102",
        true,
    ),
    assignment_rate(
        "RESERVED-BASE",
        "Reserved",
        "USD",
        "2026-01-03",
        0,
        None,
        "0.103",
        false,
    ),
    assignment_rate(
        "USD-LOWER",
        "Standard",
        "USD",
        "2026-02-01",
        0,
        Some(10),
        "0.104",
        true,
    ),
    assignment_rate(
        "RESERVED-LOWER",
        "Reserved",
        "USD",
        "2026-02-03",
        0,
        Some(10),
        "0.105",
        true,
    ),
    assignment_rate(
        "EUR-LOWER",
        "Standard",
        "EUR",
        "2026-02-10",
        0,
        Some(10),
        "0.106",
        false,
    ),
    assignment_rate(
        "USD-UPPER",
        "Standard",
        "USD",
        "2026-02-01",
        10,
        None,
        "0.107",
        false,
    ),
    assignment_rate(
        "EUR-UPPER",
        "Standard",
        "EUR",
        "2026-02-10",
        10,
        None,
        "0.108",
        true,
    ),
    assignment_rate(
        "RESERVED-UPPER",
        "Reserved",
        "USD",
        "2026-02-03",
        10,
        None,
        "0.109",
        false,
    ),
    assignment_rate(
        "USD-MERGED",
        "Standard",
        "USD",
        "2026-03-01",
        0,
        None,
        "0.110",
        true,
    ),
    assignment_rate(
        "RESERVED-MERGED",
        "Reserved",
        "USD",
        "2026-03-03",
        0,
        None,
        "0.111",
        true,
    ),
    assignment_rate(
        "EUR-MERGED",
        "Standard",
        "EUR",
        "2026-03-05",
        0,
        None,
        "0.112",
        false,
    ),
];

fn assignment_offer(rows: &[AssignmentRate]) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    use std::fmt::Write as _;

    let mut source = String::from(
        r#"{"formatVersion":"v1.0","publicationDate":"2026-04-01T00:00:00Z","products":{"S":{"sku":"S","attributes":{"regionCode":"us-east-1"}}},"terms":{"OnDemand":{"S":{"#,
    );
    for (position, row) in rows.iter().enumerate() {
        if position != 0 {
            source.push(',');
        }
        write!(
            &mut source,
            r#""S.{}":{{"sku":"S","offerTermCode":"{}","effectiveDate":"{}","termAttributes":{{"#,
            row.code, row.code, row.start
        )?;
        if row.reverse_attributes {
            write!(
                &mut source,
                r#""leaseContractLength":"1yr","purchaseOption":"{}""#,
                row.purchase_option
            )?;
        } else {
            write!(
                &mut source,
                r#""purchaseOption":"{}","leaseContractLength":"1yr""#,
                row.purchase_option
            )?;
        }
        write!(
            &mut source,
            r#"}},"priceDimensions":{{"S.{}.hourly":{{"rateCode":"S.{}.hourly","description":"Hourly","unit":"Hrs","beginRange":"{}","endRange":""#,
            row.code, row.code, row.begin
        )?;
        match row.end {
            Some(end) => write!(&mut source, "{end}")?,
            None => source.push_str("Inf"),
        }
        write!(
            &mut source,
            r#"","appliesTo":[],"pricePerUnit":{{"{}":"{}"}}}}}}}}"#,
            row.currency, row.amount
        )?;
    }
    source.push_str("}}}}");
    Ok(source.into_bytes())
}

fn assignment_tiers_overlap(left: &AssignmentRate, right: &AssignmentRate) -> bool {
    left.end.map_or(true, |end| right.begin < end) && right.end.map_or(true, |end| left.begin < end)
}

fn same_assignment_family(left: &AssignmentRate, right: &AssignmentRate) -> bool {
    left.purchase_option == right.purchase_option && left.currency == right.currency
}

fn reference_assignment_interval(
    rows: &[AssignmentRate],
    row: &AssignmentRate,
) -> (&'static str, Option<&'static str>) {
    let end = rows
        .iter()
        .filter(|next| {
            same_assignment_family(row, next)
                && next.start > row.start
                && assignment_tiers_overlap(row, next)
        })
        .map(|next| next.start)
        .min();
    (row.start, end)
}

fn assert_assignment_matches_reference(
    rows: &[AssignmentRate],
) -> Result<(), Box<dyn std::error::Error>> {
    let source = assignment_offer(rows)?;
    let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, &source)?;
    let product = index
        .sku("S", &[("regionCode", "us-east-1")])
        .ok_or("missing assignment SKU")?;
    assert_eq!(index.rate_count(), rows.len());
    assert_eq!(product.rates().len(), rows.len());

    for row in rows {
        let mut matches = product
            .rates()
            .iter()
            .enumerate()
            .filter(|(_, rate)| rate.offer_term_code() == row.code);
        let (position, rate) = matches.next().ok_or("dropped assignment")?;
        assert!(
            matches.next().is_none(),
            "duplicate assignment {}",
            row.code
        );

        let (start, end) = reference_assignment_interval(rows, row);
        let expected_start = PriceDate::parse(start)?;
        let expected_end = end.map(PriceDate::parse).transpose()?;
        let interval = rate.effective_interval();
        assert_eq!(
            interval.starts_on(),
            expected_start,
            "wrong start for {}",
            row.code
        );
        assert_eq!(
            interval.ends_before(),
            expected_end,
            "wrong end for {}",
            row.code
        );
        let begin = row.begin.to_string();
        let end_text = row
            .end
            .map_or_else(|| "Inf".to_owned(), |item_end| item_end.to_string());
        assert_eq!(rate.begin_range(), begin);
        assert_eq!(rate.end_range(), end_text);
        assert_eq!(
            rate.amount(),
            Money::new(
                DecimalScaled::parse(row.amount)?.scaled_units(),
                Currency::parse(row.currency)?,
            ),
            "wrong amount for {}",
            row.code,
        );
        assert_eq!(rate.unit(), "Hrs");
        let dimension = format!("S.{}.hourly", row.code);
        assert_eq!(rate.dimension_code(), dimension);
        let metadata = product
            .rate_metadata(position)
            .ok_or("missing assignment metadata")?;
        assert_eq!(
            metadata.term_attributes(),
            [
                ("leaseContractLength".to_owned(), "1yr".to_owned()),
                ("purchaseOption".to_owned(), row.purchase_option.to_owned()),
            ],
            "wrong family attributes for {}",
            row.code,
        );
    }
    Ok(())
}

#[test]
fn assignment_tracks_permuted_attributes_and_reunited_tiers()
-> Result<(), Box<dyn std::error::Error>> {
    assert_assignment_matches_reference(&ASSIGNMENT_RATES)?;

    let mut permuted = ASSIGNMENT_RATES;
    permuted.reverse();
    for row in &mut permuted {
        row.reverse_attributes = !row.reverse_attributes;
    }
    assert_assignment_matches_reference(&permuted)
}

#[test]
fn numeric_aliases_are_duplicates_in_both_regions() -> Result<(), Box<dyn std::error::Error>> {
    for (end, end_alias, amount) in [("10", "010", "0.096"), ("Inf", "Inf", "0.104")] {
        let source = offer(("0", end), ("00", end_alias), "2026-01-01", amount)?;
        for region in ["us-east-1", "us-east-2"] {
            assert_eq!(
                ingest_offer_file(Partition::Aws, Region::parse(region)?, &source),
                Err(OfferListError::DuplicateRate),
            );
        }
    }
    Ok(())
}

#[test]
fn numeric_aliases_share_cutover_and_keep_source_text() -> Result<(), Box<dyn std::error::Error>> {
    let source = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "0.104")?;
    let index = ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, &source)?;
    let product = index
        .sku("S", &[("regionCode", "us-east-1")])
        .ok_or("missing SKU")?;
    let start = PriceDate::parse("2026-01-01")?;
    let before = PriceDate::parse("2026-01-31")?;
    let cutover = PriceDate::parse("2026-02-01")?;
    let retained = |rate: &IndexedRate| {
        let interval = rate.effective_interval();
        (interval.starts_on(), interval.ends_before(), rate.amount())
    };
    assert!(product.rates_at(before).map(retained).eq([(
        start,
        Some(cutover),
        Money::new(960_000_000, Currency::USD),
    )]));
    assert!(product.rates_at(cutover).map(retained).eq([(
        cutover,
        None,
        Money::new(1_040_000_000, Currency::USD),
    )]));
    assert!(
        product
            .rates()
            .iter()
            .map(|rate| (rate.begin_range(), rate.end_range()))
            .eq([("0", "Inf"), ("00", "Inf")])
    );
    let other_region = Region::parse("us-east-2")?;
    let miss = ingest_offer_file(Partition::Aws, other_region.clone(), &source)?;
    assert_eq!(miss.rate_count(), 0);
    assert!(miss.sku("S", &[("regionCode", "us-east-1")]).is_none());
    let corrupt = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "not-a-decimal")?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, other_region, &corrupt),
        Err(OfferListError::InvalidPrice(PriceError::InvalidDecimal)),
    );
    Ok(())
}

#[test]
fn activation_keeps_the_previous_index_on_rejection() -> Result<(), Box<dyn std::error::Error>> {
    let region = Region::parse("us-east-1")?;
    let source = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "0.104")?;
    let prior = ingest_offer_file(Partition::Aws, region.clone(), &source)?;
    let mut active = None;
    activate_offer_file(&mut active, Partition::Aws, region.clone(), &source)?;
    assert_eq!(active.as_ref(), Some(&prior));

    for (date, amount, expected) in [
        (
            "2026-02-01",
            "not-a-decimal",
            OfferListError::InvalidPrice(PriceError::InvalidDecimal),
        ),
        ("2026-01-01", "0.201", OfferListError::DuplicateRate),
    ] {
        let rejected = offer(("000", "Inf"), ("00", "Inf"), date, amount)?;
        assert_eq!(
            activate_offer_file(&mut active, Partition::Aws, region.clone(), &rejected),
            Err(expected),
        );
        assert_eq!(active.as_ref(), Some(&prior));
    }

    let fresh = offer(("0", "Inf"), ("00", "Inf"), "2026-02-01", "0.403")?;
    activate_offer_file(&mut active, Partition::Aws, region, &fresh)?;
    let offer = active
        .as_ref()
        .and_then(|index| index.sku("S", &[("regionCode", "us-east-1")]))
        .ok_or("missing active SKU")?;
    assert!(
        offer
            .rates_at(PriceDate::parse("2026-02-01")?)
            .map(IndexedRate::amount)
            .eq([Money::new(4_030_000_000, Currency::USD)])
    );
    Ok(())
}

#[test]
fn numeric_aliases_cannot_form_an_empty_tier() -> Result<(), Box<dyn std::error::Error>> {
    let source = offer(("0", "00"), ("0", "Inf"), "2026-02-01", "0.104")?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, Region::parse("us-east-1")?, &source),
        Err(OfferListError::InvalidRange),
    );
    Ok(())
}

#[test]
fn negative_tier_bounds_are_rejected_before_interval_indexing()
-> Result<(), Box<dyn std::error::Error>> {
    let region = Region::parse("us-east-1")?;
    let negative_begin = offer(("-1", "0"), ("0", "Inf"), "2026-02-01", "0.104")?;
    let negative_end = offer(("0", "-1"), ("-1", "Inf"), "2026-02-01", "0.104")?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, region.clone(), &negative_begin),
        Err(OfferListError::InvalidRange),
    );
    assert_eq!(
        ingest_offer_file(Partition::Aws, region, &negative_end),
        Err(OfferListError::InvalidRange),
    );
    Ok(())
}

#[test]
fn exact_tiers_allow_touching_bounds_but_reject_overlap() -> Result<(), Box<dyn std::error::Error>>
{
    let region = Region::parse("us-east-1")?;
    let max = "18446744073709551615";
    let below_max = "18446744073709551614";
    let touching = offer((below_max, max), (max, "Inf"), "2026-01-01", "0.104")?;
    let index = ingest_offer_file(Partition::Aws, region, &touching)?;
    let product = index
        .sku("S", &[("regionCode", "us-east-1")])
        .ok_or("missing SKU")?;
    assert!(
        product
            .rates_at(PriceDate::parse("2026-01-01")?)
            .map(IndexedRate::begin_range)
            .eq([below_max, max])
    );
    {
        let date = "2026-01-01";
        let overlap = offer((below_max, max), (below_max, "Inf"), date, "0.104")?;
        for current_region in ["us-east-1", "us-east-2"] {
            assert_eq!(
                ingest_offer_file(Partition::Aws, Region::parse(current_region)?, &overlap),
                Err(OfferListError::InvalidRange),
            );
        }
    }
    Ok(())
}

#[test]
fn fractional_tier_bounds_preserve_the_smallest_exact_tick()
-> Result<(), Box<dyn std::error::Error>> {
    let region = Region::parse("us-east-1")?;
    let date = "2026-01-01";
    let touching = offer(
        ("0", "0.0000000001"),
        ("0.0000000001", "Inf"),
        date,
        "0.104",
    )?;
    let index = ingest_offer_file(Partition::Aws, region.clone(), &touching)?;
    let product = index
        .sku("S", &[("regionCode", "us-east-1")])
        .ok_or("missing SKU")?;
    assert!(
        product
            .rates_at(PriceDate::parse(date)?)
            .map(|rate| (rate.begin_range(), rate.end_range()))
            .eq([("0", "0.0000000001"), ("0.0000000001", "Inf")])
    );
    let overlap = offer(("0", "1.0000000001"), ("1", "Inf"), date, "0.104")?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, region.clone(), &overlap),
        Err(OfferListError::InvalidRange)
    );
    let alias = offer(
        ("0.1", "0.2"),
        ("0.1000000000", "0.2000000000"),
        date,
        "0.104",
    )?;
    assert_eq!(
        ingest_offer_file(Partition::Aws, region, &alias),
        Err(OfferListError::DuplicateRate)
    );
    Ok(())
}
