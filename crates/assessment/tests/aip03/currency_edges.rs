// Currency, boundary and recovery evidence for the public tiered price API.
//
// Typed inputs only: every amount comes from an ingested offer file through
// `resolve_rate`, and every expected total is computed independently from the
// fixture's stated unit prices and tier bounds. Fallible fixture setup,
// oracle arithmetic and every equality assertion return typed `Result`s; each
// test propagates them with `?` and returns `Result`.

use inventory_assessment::prices::p01::{Currency, Money, Unit, parse_decimal};
use inventory_assessment::prices::p02::{PriceIndex, ingest_offer_file};
use inventory_assessment::prices::p03::{TieredPrice, TieredPriceError, price_tiered_usage};
use inventory_assessment::prices::rate::{RateQuery, ResolvedRate, resolve_rate};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use serde_json::{Map, json};
use std::fmt;

const SKU: &str = "AIP03-SKU";
const REGION: &str = "us-east-1";
const FIRST_CODE: &str = "AIP03-SKU.TERM1.SharedRate";
const SECOND_CODE: &str = "AIP03-SKU.TERM2.SharedRate";
const BOUND: &str = "100";
const SCALE: i128 = 10_000_000_000;

#[derive(Debug)]
enum FixtureError {
    Region,
    Instant,
    Decimal,
    Quantity,
    Serialize,
    Ingest,
    Resolve,
    ChargeIndex,
    Overflow,
    InexactFixture,
    Assertion {
        what: &'static str,
        actual: String,
        expected: String,
    },
}

impl fmt::Display for FixtureError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FixtureError::Region => f.write_str("fixture region is invalid"),
            FixtureError::Instant => f.write_str("fixture instant is invalid"),
            FixtureError::Decimal => f.write_str("fixture decimal is invalid"),
            FixtureError::Quantity => f.write_str("fixture quantity is negative"),
            FixtureError::Serialize => f.write_str("fixture offer failed to serialize"),
            FixtureError::Ingest => f.write_str("fixture offer failed to ingest"),
            FixtureError::Resolve => f.write_str("fixture rate failed to resolve"),
            FixtureError::ChargeIndex => f.write_str("fixture produced too few charges"),
            FixtureError::Overflow => f.write_str("fixture oracle arithmetic overflowed"),
            FixtureError::InexactFixture => f.write_str("fixture oracle amount is inexact"),
            FixtureError::Assertion {
                what,
                actual,
                expected,
            } => write!(
                f,
                "assertion '{what}' failed: actual={actual}, expected={expected}"
            ),
        }
    }
}

impl std::error::Error for FixtureError {}

impl From<serde_json::Error> for FixtureError {
    fn from(_: serde_json::Error) -> Self {
        FixtureError::Serialize
    }
}

/// Fallible equality oracle: a mismatch becomes a typed error carrying the
/// actual and expected values instead of panicking inside a Result test.
fn check_eq<T: PartialEq + fmt::Debug>(
    what: &'static str,
    actual: T,
    expected: T,
) -> Result<(), FixtureError> {
    if actual == expected {
        Ok(())
    } else {
        Err(FixtureError::Assertion {
            what,
            actual: format!("{actual:?}"),
            expected: format!("{expected:?}"),
        })
    }
}

fn currency_schedule_bytes(
    first_currency: &str,
    second_currency: &str,
    first_amount: &str,
    second_amount: &str,
) -> Result<Vec<u8>, FixtureError> {
    let mut terms = Map::new();
    for (term_code, currency, begin, end, amount) in [
        ("TERM1", first_currency, "0", BOUND, first_amount),
        ("TERM2", second_currency, BOUND, "Inf", second_amount),
    ] {
        let code = format!("{SKU}.{term_code}.SharedRate");
        terms.insert(
            format!("{SKU}.{term_code}"),
            json!({
                "sku": SKU,
                "offerTermCode": term_code,
                "effectiveDate": "2025-01-01T00:00:00Z",
                "termAttributes": {"purchaseOption": "Standard"},
                "priceDimensions": {(code.clone()): {
                    "rateCode": code,
                    "description": "currency regression rate",
                    "unit": "Requests",
                    "beginRange": begin,
                    "endRange": end,
                    "appliesTo": [],
                    "pricePerUnit": {(currency): amount}
                }}
            }),
        );
    }
    Ok(serde_json::to_vec(&json!({
        "formatVersion": "v1.0",
        "publicationDate": "2026-03-01T12:30:45Z",
        "products": {(SKU): {"sku": SKU, "attributes": {"regionCode": REGION}}},
        "terms": {"OnDemand": {(SKU): terms}}
    }))?)
}

fn currency_index(
    first_currency: &str,
    second_currency: &str,
    first_amount: &str,
    second_amount: &str,
) -> Result<PriceIndex, FixtureError> {
    ingest_offer_file(
        Partition::Aws,
        Region::parse(REGION).map_err(|_| FixtureError::Region)?,
        &currency_schedule_bytes(first_currency, second_currency, first_amount, second_amount)?,
    )
    .map_err(|_| FixtureError::Ingest)
}

fn resolved_in<'a>(
    index: &'a PriceIndex,
    code: &str,
    tier: u64,
    currency: Currency,
) -> Result<ResolvedRate<'a>, FixtureError> {
    let at = inventory_assessment::prices::p02::PriceInstant::parse("2025-06-01T00:00:00Z")
        .map_err(|_| FixtureError::Instant)?;
    resolve_rate(
        index,
        RateQuery {
            region: &Region::parse(REGION).map_err(|_| FixtureError::Region)?,
            sku: SKU,
            dimensions: &[("regionCode", REGION)],
            term_type: "OnDemand",
            dimension_code: code,
            currency,
            at,
            tier,
        },
    )
    .map_err(|_| FixtureError::Resolve)
}

fn quantity(value: &str) -> Result<inventory_assessment::prices::p01::UsageQuantity, FixtureError> {
    let amount = parse_decimal(value).map_err(|_| FixtureError::Decimal)?;
    inventory_assessment::prices::p01::UsageQuantity::new(Unit::Requests, amount)
        .map_err(|_| FixtureError::Quantity)
}

/// Independent arithmetic for the shared schedule: tier 1 charges the first
/// 100 requests, tier 2 charges the remainder. All arithmetic stays in scaled
/// units (scale 1e10) so fractional quanta are never truncated; the final
/// division yields minor units and must be exact for these fixtures. Values
/// are derived here, never copied from the implementation.
fn expected_minor_units(
    first_amount: &str,
    second_amount: &str,
    total: &str,
) -> Result<i128, FixtureError> {
    let bound = BOUND
        .parse::<i128>()
        .map_err(|_| FixtureError::Decimal)?
        .checked_mul(SCALE)
        .ok_or(FixtureError::Overflow)?;
    let total_quantity = parse_decimal(total)
        .map_err(|_| FixtureError::Decimal)?
        .scaled_units();
    let first_rate = parse_decimal(first_amount)
        .map_err(|_| FixtureError::Decimal)?
        .scaled_units();
    let second_rate = parse_decimal(second_amount)
        .map_err(|_| FixtureError::Decimal)?
        .scaled_units();
    let first_quantity = total_quantity.min(bound);
    let second_quantity = total_quantity
        .checked_sub(first_quantity)
        .ok_or(FixtureError::Overflow)?
        .max(0);
    let first_scaled = first_quantity
        .checked_mul(first_rate)
        .ok_or(FixtureError::Overflow)?;
    let second_scaled = second_quantity
        .checked_mul(second_rate)
        .ok_or(FixtureError::Overflow)?;
    let scaled = first_scaled
        .checked_add(second_scaled)
        .ok_or(FixtureError::Overflow)?;
    if scaled % SCALE != 0 {
        return Err(FixtureError::InexactFixture);
    }
    Ok(scaled / SCALE)
}

fn charge<'a, 'b>(
    priced: &'b TieredPrice<'a>,
    index: usize,
) -> Result<&'b inventory_assessment::prices::p03::TieredCharge<'a>, FixtureError> {
    priced.charges().get(index).ok_or(FixtureError::ChargeIndex)
}

#[test]
fn mixed_currency_tiers_are_rejected_then_single_currency_replay_succeeds()
-> Result<(), FixtureError> {
    let mixed = currency_index("USD", "EUR", "0.001", "0.0005")?;
    let mixed_tiers = [
        resolved_in(&mixed, FIRST_CODE, 0, Currency::USD)?,
        resolved_in(&mixed, SECOND_CODE, 100, Currency::EUR)?,
    ];
    check_eq(
        "mixed currencies rejected",
        price_tiered_usage(&mixed_tiers, quantity("150")?),
        Err(TieredPriceError::MixedCurrencies),
    )?;

    let uniform = currency_index("EUR", "EUR", "0.001", "0.0005")?;
    let replay = price_tiered_usage(
        &[
            resolved_in(&uniform, FIRST_CODE, 0, Currency::EUR)?,
            resolved_in(&uniform, SECOND_CODE, 100, Currency::EUR)?,
        ],
        quantity("150")?,
    )
    .map_err(|_| FixtureError::Resolve)?;
    check_eq(
        "EUR replay total",
        replay.total(),
        Money::new(
            expected_minor_units("0.001", "0.0005", "150")?,
            Currency::EUR,
        ),
    )?;
    check_eq("EUR replay charge count", replay.charges().len(), 2)?;
    check_eq(
        "first replay charge",
        charge(&replay, 0)?.rate().dimension_code(),
        FIRST_CODE,
    )?;
    check_eq(
        "second replay charge",
        charge(&replay, 1)?.rate().dimension_code(),
        SECOND_CODE,
    )?;
    Ok(())
}

#[test]
fn single_currency_schedule_reports_eur_total_exactly() -> Result<(), FixtureError> {
    let index = currency_index("EUR", "EUR", "0.0015", "0.0004")?;
    let tiers = [
        resolved_in(&index, FIRST_CODE, 0, Currency::EUR)?,
        resolved_in(&index, SECOND_CODE, 100, Currency::EUR)?,
    ];
    let priced =
        price_tiered_usage(&tiers, quantity("1234")?).map_err(|_| FixtureError::Resolve)?;
    check_eq(
        "EUR total",
        priced.total(),
        Money::new(
            expected_minor_units("0.0015", "0.0004", "1234")?,
            Currency::EUR,
        ),
    )?;
    check_eq(
        "first EUR charge quantity",
        charge(&priced, 0)?.quantity().scaled_units(),
        1_000_000_000_000,
    )?;
    check_eq(
        "first EUR charge amount",
        charge(&priced, 0)?
            .amount()
            .map_err(|_| FixtureError::InexactFixture)?,
        Money::new(1_500_000_000, Currency::EUR),
    )?;
    let second_expected = expected_minor_units("0.0015", "0.0004", "1234")?
        .checked_sub(1_500_000_000)
        .ok_or(FixtureError::Overflow)?;
    check_eq(
        "second EUR charge amount",
        charge(&priced, 1)?
            .amount()
            .map_err(|_| FixtureError::InexactFixture)?,
        Money::new(second_expected, Currency::EUR),
    )?;
    Ok(())
}

#[test]
fn adjacent_tier_boundary_belongs_to_exactly_one_tier() -> Result<(), FixtureError> {
    let index = currency_index("USD", "USD", "0.001", "0.0005")?;
    let at_boundary = price_tiered_usage(
        &[
            resolved_in(&index, FIRST_CODE, 0, Currency::USD)?,
            resolved_in(&index, SECOND_CODE, 100, Currency::USD)?,
        ],
        quantity("100")?,
    )
    .map_err(|_| FixtureError::Resolve)?;
    check_eq(
        "boundary total",
        at_boundary.total(),
        Money::new(
            expected_minor_units("0.001", "0.0005", "100")?,
            Currency::USD,
        ),
    )?;
    check_eq("boundary charge count", at_boundary.charges().len(), 1)?;
    check_eq(
        "boundary charge rate",
        charge(&at_boundary, 0)?.rate().dimension_code(),
        FIRST_CODE,
    )?;

    // 2,000 quanta (2e-7 requests) at 0.0005 give exactly 1 minor unit;
    // fewer quanta leave an inexact remainder the API reports as
    // PriceError::InexactAmount instead of a rounded total.
    let one_past = price_tiered_usage(
        &[
            resolved_in(&index, FIRST_CODE, 0, Currency::USD)?,
            resolved_in(&index, SECOND_CODE, 100, Currency::USD)?,
        ],
        quantity("100.0000002")?,
    )
    .map_err(|_| FixtureError::Resolve)?;
    let one_past_expected = expected_minor_units("0.001", "0.0005", "100")?
        .checked_add(1)
        .ok_or(FixtureError::Overflow)?;
    check_eq(
        "one-past total",
        one_past.total(),
        Money::new(one_past_expected, Currency::USD),
    )?;
    check_eq("one-past charge count", one_past.charges().len(), 2)?;
    check_eq(
        "one-past second charge quantity",
        charge(&one_past, 1)?.quantity().scaled_units(),
        2_000,
    )?;
    check_eq(
        "one-past second charge amount",
        charge(&one_past, 1)?
            .amount()
            .map_err(|_| FixtureError::InexactFixture)?,
        Money::new(1, Currency::USD),
    )?;
    Ok(())
}
