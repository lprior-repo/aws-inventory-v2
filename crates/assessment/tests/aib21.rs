#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::finance::annualized_cost::{
    Annualization, AnnualizationUnavailable, FxRate, FxRateError, FxRateVerifier,
    ObservationWindow, RegionalFxRate, RegionalFxRateInput, SeriesAnnualization, SeriesUnavailable,
    annualize,
};
use inventory_assessment::finance::bill::{BillFile, reconcile_bill};
use inventory_assessment::finance::cost_trend::{
    CoverageEvidence, CoverageStatus, SourceCoverage, TrendScope, TrendScopeInput, aggregate_trend,
};
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::prices::p01::{Currency, Money};
use std::error::Error;
use std::fmt::{self, Debug};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Debug)]
enum TestError {
    Mismatch {
        context: &'static str,
        actual: String,
        expected: String,
    },
    Unexpected(&'static str),
}

impl fmt::Display for TestError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Mismatch {
                context,
                actual,
                expected,
            } => write!(formatter, "{context}: actual {actual}, expected {expected}"),
            Self::Unexpected(context) => formatter.write_str(context),
        }
    }
}

impl Error for TestError {}

fn unexpected(context: &'static str) -> Box<dyn Error> {
    Box::new(TestError::Unexpected(context))
}

fn require(condition: bool, context: &'static str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(unexpected(context))
    }
}

fn require_eq<T>(actual: &T, expected: &T, context: &'static str) -> TestResult
where
    T: PartialEq + Debug + ?Sized,
{
    if actual == expected {
        Ok(())
    } else {
        Err(Box::new(TestError::Mismatch {
            context,
            actual: format!("{actual:?}"),
            expected: format!("{expected:?}"),
        }))
    }
}

fn require_error<T, E>(result: Result<T, E>, expected: E, context: &'static str) -> TestResult
where
    E: PartialEq + Debug,
{
    match result {
        Ok(_) => Err(unexpected(context)),
        Err(actual) => require_eq(&actual, &expected, context),
    }
}

fn period(value: &'static str) -> TestResult<BillingPeriod<'static>> {
    Ok(BillingPeriod::parse(value)?)
}

fn row(
    number: usize,
    month: u8,
    amount: &'static str,
    currency: &'static str,
) -> Cur2ExportRow<'static> {
    let date = match month {
        1 => "2026-01-01T00:00:00Z",
        2 => "2026-02-01T00:00:00Z",
        3 => "2026-03-01T00:00:00Z",
        4 => "2026-04-01T00:00:00Z",
        5 => "2026-05-01T00:00:00Z",
        6 => "2026-06-01T00:00:00Z",
        7 => "2026-07-01T00:00:00Z",
        8 => "2026-08-01T00:00:00Z",
        9 => "2026-09-01T00:00:00Z",
        10 => "2026-10-01T00:00:00Z",
        11 => "2026-11-01T00:00:00Z",
        _ => "2026-12-01T00:00:00Z",
    };
    Cur2ExportRow {
        row_number: number,
        line_item_type: Some(if amount.starts_with('-') {
            "Credit"
        } else {
            "Usage"
        }),
        reservation_arn: None,
        bill_billing_period_start_date: Some(date),
        payer_account: Some("123456789012"),
        usage_account: Some("210987654321"),
        region: Some("us-east-1"),
        service: Some("AmazonEC2"),
        usage: Some("Compute"),
        usage_start: Some("2026-01-01T00:00:00Z"),
        usage_end: Some("2026-01-02T00:00:00Z"),
        usage_amount: Some("1"),
        amount: Some(amount),
        currency: Some(currency),
        resource_id: None,
        bedrock_model: None,
    }
}

fn trend<'a>(
    rows: &[Cur2ExportRow<'static>],
    periods: &'a [BillingPeriod<'static>],
    currency: Currency,
) -> TestResult<inventory_assessment::finance::cost_trend::CostTrend<'a>> {
    trend_with_coverage(rows, periods, currency, None)
}

fn trend_with_coverage<'a>(
    rows: &[Cur2ExportRow<'static>],
    periods: &'a [BillingPeriod<'static>],
    currency: Currency,
    partial_at: Option<usize>,
) -> TestResult<inventory_assessment::finance::cost_trend::CostTrend<'a>> {
    let file = BillFile::ingest("aib21-cur", rows)?;
    let ledger = reconcile_bill(&[file])?;
    let scope = TrendScope::new(TrendScopeInput {
        payer_account: "123456789012",
        usage_account: Some("210987654321"),
        region: "us-east-1",
        service: "AmazonEC2",
        usage: "Compute",
        resource_id: None,
        currency,
    });
    let coverage: Vec<_> = periods
        .iter()
        .copied()
        .enumerate()
        .map(|(index, period)| {
            let status = if Some(index) == partial_at {
                CoverageStatus::Partial
            } else {
                CoverageStatus::Complete
            };
            CoverageEvidence::new(scope, period, status)
        })
        .collect();
    Ok(aggregate_trend(
        &ledger,
        periods,
        &SourceCoverage::new(&coverage),
    )?)
}

fn fixture_rows(
    periods: &[BillingPeriod<'static>],
    amount: &'static str,
    currency: &'static str,
) -> Vec<Cur2ExportRow<'static>> {
    periods
        .iter()
        .enumerate()
        .map(|(index, period)| row(index.saturating_add(1), period.month(), amount, currency))
        .collect()
}

fn month_set() -> TestResult<[BillingPeriod<'static>; 12]> {
    Ok([
        period("2026-01")?,
        period("2026-02")?,
        period("2026-03")?,
        period("2026-04")?,
        period("2026-05")?,
        period("2026-06")?,
        period("2026-07")?,
        period("2026-08")?,
        period("2026-09")?,
        period("2026-10")?,
        period("2026-11")?,
        period("2026-12")?,
    ])
}

fn estimate(result: &Annualization<'_>) -> TestResult<(Money, u8)> {
    let Annualization::Series(series) = result else {
        return Err(unexpected("annualization keeps series"));
    };
    let Some(SeriesAnnualization::Estimate(value)) = series.first() else {
        return Err(unexpected("complete evidence estimates"));
    };
    Ok((value.annualized(), value.months()))
}

#[test]
fn verified_currency_and_zero_converted_amount_have_exact_results() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let periods = month_set()?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR)?;
    let tiny_rate = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "0.0000000001",
    })?;
    let rates = [tiny_rate];
    require_eq(
        &estimate(&annualize(
            &cost,
            &window,
            &FxRate::verified(&rates, &verifier),
        ))?
        .0,
        &Money::new(120, Currency::USD),
        "tiny verified rate conversion",
    )?;
    require_eq(
        &estimate(&annualize(&cost, &window, &FxRate::missing(Currency::EUR)))?.0,
        &Money::new(1_200_000_000_000, Currency::EUR),
        "same-currency annualization",
    )?;
    require_error(
        verifier.seal(&RegionalFxRateInput {
            region: "us-east-1",
            source: Currency::EUR,
            destination: Currency::USD,
            effective_start: periods[0],
            effective_end: periods[11],
            exact_decimal: "0",
        }),
        FxRateError::InvalidRate,
        "zero rate rejection",
    )?;
    Ok(())
}

#[test]
fn complete_year_is_annualized_through_ledger_trend_and_public_consumer() -> TestResult {
    let periods = month_set()?;
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let cost = trend(&rows, &periods, Currency::USD)?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let annualized = cost.annualize(&window, &FxRate::not_required());
    require_eq(
        &estimate(&annualized)?,
        &(Money::new(1_200_000_000_000, Currency::USD), 12),
        "complete year estimate",
    )?;
    let Annualization::Series(series) = &annualized else {
        return Err(unexpected("annualization keeps series"));
    };
    let Some(SeriesAnnualization::Estimate(value)) = series.first() else {
        return Err(unexpected("complete evidence estimates"));
    };
    require_eq(&value.window().start(), &periods[0], "estimate start")?;
    require_eq(&value.window().end(), &periods[11], "estimate end")?;

    let shifted_periods = [
        period("2026-02")?,
        period("2026-03")?,
        period("2026-04")?,
        period("2026-05")?,
        period("2026-06")?,
        period("2026-07")?,
        period("2026-08")?,
        period("2026-09")?,
        period("2026-10")?,
        period("2026-11")?,
        period("2026-12")?,
    ];
    let shifted_rows = fixture_rows(&shifted_periods, "10.0000000000", "USD");
    let shifted_cost = trend(&shifted_rows, &shifted_periods, Currency::USD)?;
    let shifted_window = ObservationWindow::new(shifted_periods[0], shifted_periods[10]);
    let shifted_annualized = shifted_cost.annualize(&shifted_window, &FxRate::not_required());
    require_eq(
        &estimate(&shifted_annualized)?.0,
        &Money::new(1_200_000_000_000, Currency::USD),
        "shifted complete year estimate",
    )?;
    let Annualization::Series(shifted_series) = shifted_annualized else {
        return Err(unexpected("annualization keeps series"));
    };
    let Some(SeriesAnnualization::Estimate(shifted_value)) = shifted_series.first() else {
        return Err(unexpected("complete evidence estimates"));
    };
    require_eq(
        &shifted_value.window().start(),
        &shifted_periods[0],
        "shifted estimate start",
    )?;
    require_eq(
        &shifted_value.window().end(),
        &shifted_periods[10],
        "shifted estimate end",
    )?;
    Ok(())
}

#[test]
fn unsupported_currency_is_unavailable_through_ledger_trend_and_consumer() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let periods = month_set()?;
    let unsupported = Currency::parse("ZZZ")?;
    let rows = fixture_rows(&periods, "10.0000000000", "ZZZ");
    let cost = trend(&rows, &periods, unsupported)?;
    let window = ObservationWindow::new(periods[0], periods[11]);

    require(
        matches!(
            cost.annualize(&window, &FxRate::not_required()),
            Annualization::Series(series)
                if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                    reason: SeriesUnavailable::UnsupportedCurrency,
                    ..
                }))
        ),
        "unsupported ledger currency is unavailable",
    )?;

    let eur_rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let eur_cost = trend(&eur_rows, &periods, Currency::EUR)?;
    require(
        matches!(
            annualize(&eur_cost, &window, &FxRate::missing(unsupported)),
            Annualization::Series(series)
                if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                    reason: SeriesUnavailable::UnsupportedCurrency,
                    ..
                }))
        ),
        "unsupported destination is unavailable",
    )?;
    let unknown_destination = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: unsupported,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "1",
    })?;
    require(
        matches!(
            annualize(
                &eur_cost,
                &window,
                &FxRate::verified(&[unknown_destination], &verifier),
            ),
            Annualization::Series(series)
                if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                    reason: SeriesUnavailable::UnsupportedCurrency,
                    ..
                }))
        ),
        "verified unsupported destination remains unavailable",
    )?;
    Ok(())
}

#[test]
fn incomplete_input_after_success_never_retains_the_previous_estimate() -> TestResult {
    let periods = month_set()?;
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let cost = trend(&rows, &periods, Currency::USD)?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    require_eq(
        &estimate(&annualize(&cost, &window, &FxRate::not_required()))?.0,
        &Money::new(1_200_000_000_000, Currency::USD),
        "initial complete estimate",
    )?;
    let partial = trend_with_coverage(&rows, &periods, Currency::USD, Some(11))?;
    require(
        matches!(partial.annualize(&window, &FxRate::not_required()),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::IncompleteWindow, ..
        }))),
        "incomplete input invalidates prior estimate",
    )?;
    Ok(())
}

#[test]
fn zero_reversed_and_overlong_windows_are_explicitly_unavailable() -> TestResult {
    let periods = month_set()?;
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let cost = trend(&rows, &periods, Currency::USD)?;
    let invalid = [
        ObservationWindow::new(period("2026-02")?, period("2026-01")?),
        ObservationWindow::new(period("2026-01")?, period("2027-01")?),
        ObservationWindow::zero_duration(period("2026-01")?),
    ];
    for window in invalid {
        require(
            matches!(
                annualize(&cost, &window, &FxRate::not_required()),
                Annualization::Unavailable(AnnualizationUnavailable::InvalidWindow)
            ),
            "invalid window is unavailable",
        )?;
    }
    let single_month = ObservationWindow::new(period("2026-01")?, period("2026-01")?);
    require_eq(&single_month.months(), &Some(1), "single-month length")?;
    let one_month_rows = fixture_rows(&periods[..1], "10.0000000000", "USD");
    let one_month_cost = trend(&one_month_rows, &periods[..1], Currency::USD)?;
    require_eq(
        &estimate(&annualize(
            &one_month_cost,
            &single_month,
            &FxRate::not_required(),
        ))?,
        &(Money::new(1_200_000_000_000, Currency::USD), 1),
        "single-month annualization",
    )?;
    require_eq(
        &ObservationWindow::new(period("2026-01")?, period("2026-12")?).months(),
        &Some(12),
        "twelve-month length",
    )?;
    require_eq(
        &ObservationWindow::new(period("2026-01")?, period("2026-11")?).months(),
        &Some(11),
        "eleven-month length",
    )?;
    require_eq(
        &ObservationWindow::new(period("2026-12")?, period("2027-01")?).months(),
        &Some(2),
        "cross-year length",
    )?;
    Ok(())
}

#[test]
fn inconsistent_observation_window_identity_is_unavailable() -> TestResult {
    let january = period("2026-01")?;
    let periods = [january];
    let cost = trend(&[row(1, 1, "10", "USD")], &periods, Currency::USD)?;
    let mut mislabeled = january;
    mislabeled.raw = "2026-02";
    let mut wrong_year = january;
    wrong_year.year = 2027;
    let mut invalid_raw = january;
    invalid_raw.raw = "invalid";
    for endpoint in [mislabeled, wrong_year, invalid_raw] {
        for window in [
            ObservationWindow::new(endpoint, january),
            ObservationWindow::new(january, endpoint),
            ObservationWindow::new(endpoint, endpoint),
        ] {
            require_eq(&window.months(), &None, "inconsistent endpoint identity")?;
            require(
                matches!(
                    annualize(&cost, &window, &FxRate::not_required()),
                    Annualization::Unavailable(AnnualizationUnavailable::InvalidWindow)
                ),
                "inconsistent endpoint must not publish an estimate",
            )?;
        }
    }
    let canonical = ObservationWindow::new(january, january);
    require_eq(&canonical.months(), &Some(1), "canonical window length")?;
    require_eq(
        &estimate(&annualize(&cost, &canonical, &FxRate::not_required()))?,
        &(Money::new(1_200_000_000_000, Currency::USD), 1),
        "canonical window still annualizes",
    )?;
    Ok(())
}

#[test]
fn missing_requested_period_is_not_filled_from_adjacent_observations() -> TestResult {
    let periods = month_set()?;
    let observed: Vec<_> = periods
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != 5)
        .map(|(_, period)| *period)
        .collect();
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let incomplete = trend(&rows, &observed, Currency::USD)?;
    let year = ObservationWindow::new(periods[0], periods[11]);
    require(
        matches!(annualize(&incomplete, &year, &FxRate::not_required()),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::IncompleteWindow, ..
        }))),
        "missing requested period remains incomplete",
    )?;
    Ok(())
}

#[test]
fn same_currency_needs_no_conversion_but_unknown_destination_does_not_guess() -> TestResult {
    let periods = month_set()?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let eur_rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let eur_cost = trend(&eur_rows, &periods, Currency::EUR)?;
    require_eq(
        &estimate(&annualize(&eur_cost, &window, &FxRate::not_required()))?.0,
        &Money::new(1_200_000_000_000, Currency::EUR),
        "same-currency estimate",
    )?;
    require(
        matches!(annualize(&eur_cost, &window, &FxRate::missing(Currency::USD)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::MissingFxRate, ..
        }))),
        "unknown destination does not guess a rate",
    )?;
    Ok(())
}

#[test]
fn verified_period_rates_are_applied_per_month_and_require_full_coverage() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let periods = month_set()?;
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR)?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let first_half = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[5],
        exact_decimal: "2",
    })?;
    let second_half = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[6],
        effective_end: periods[11],
        exact_decimal: "1",
    })?;
    let rates = [first_half, second_half];
    require_eq(
        &estimate(&annualize(
            &cost,
            &window,
            &FxRate::verified(&rates, &verifier),
        ))?
        .0,
        &Money::new(1_800_000_000_000, Currency::USD),
        "monthly verified rates",
    )?;
    let expired = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[10],
        exact_decimal: "2",
    })?;
    require(
        matches!(annualize(&cost, &window, &FxRate::verified(&[expired], &verifier)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::FxPeriodMismatch, ..
        }))),
        "partial rate coverage is incomparable",
    )?;
    Ok(())
}

#[test]
fn conversion_rounds_once_symmetrically_to_nearest_even() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let periods = month_set()?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let rate = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "0.5",
    })?;
    let rates = [rate];
    for (amount, expected) in [
        ("0.0000000001", 0),
        ("0.0000000003", 2),
        ("0.0000000005", 2),
        ("-0.0000000001", 0),
        ("-0.0000000003", -2),
        ("-0.0000000005", -2),
    ] {
        let rows: Vec<_> = periods
            .iter()
            .enumerate()
            .map(|(index, period)| {
                row(
                    index.saturating_add(1),
                    period.month(),
                    if index == 0 { amount } else { "0" },
                    "EUR",
                )
            })
            .collect();
        let cost = trend(&rows, &periods, Currency::EUR)?;
        require_eq(
            &estimate(&annualize(
                &cost,
                &window,
                &FxRate::verified(&rates, &verifier),
            ))?
            .0,
            &Money::new(expected, Currency::USD),
            "symmetric nearest-even conversion",
        )?;
    }
    Ok(())
}

#[test]
fn identity_rate_annualization_matches_signed_model_rounding_controls() -> TestResult {
    let all_periods = month_set()?;
    for (months, amounts, expected) in [
        (8, ["0.0000000001", "0", "0", "0"], 2),
        (8, ["0.0000000003", "0", "0", "0"], 4),
        (8, ["-0.0000000001", "0", "0", "0"], -2),
        (8, ["-0.0000000003", "0", "0", "0"], -4),
        (7, ["0.0000000020", "0.0000000020", "0", "0"], 69),
        (7, ["-0.0000000010"; 4], -69),
        (7, ["0.0000000010", "0", "0", "0"], 17),
        (7, ["-0.0000000010", "0", "0", "0"], -17),
    ] {
        let periods = &all_periods[..months];
        let rows = periods
            .iter()
            .enumerate()
            .map(|(index, period)| {
                row(
                    index.saturating_add(1),
                    period.month(),
                    amounts.get(index).copied().unwrap_or("0"),
                    "USD",
                )
            })
            .collect::<Vec<_>>();
        let cost = trend(&rows, periods, Currency::USD)?;
        let window = ObservationWindow::new(periods[0], periods[months - 1]);
        require_eq(
            &estimate(&annualize(&cost, &window, &FxRate::not_required()))?,
            &(Money::new(expected, Currency::USD), u8::try_from(months)?),
            "signed identity-rate nearest-even model witness",
        )?;
    }
    Ok(())
}

#[test]
fn signed_totals_and_adjacent_window_length_are_preserved() -> TestResult {
    let periods = month_set()?;
    let eleven_rows = fixture_rows(&periods[..11], "10.0000000000", "USD");
    let cost = trend(&eleven_rows, &periods[..11], Currency::USD)?;
    let eleven_window = ObservationWindow::new(periods[0], periods[10]);
    require_eq(
        &estimate(&annualize(&cost, &eleven_window, &FxRate::not_required()))?,
        &(Money::new(1_200_000_000_000, Currency::USD), 11),
        "eleven-month signed total",
    )?;
    let negative_rows = fixture_rows(&periods, "-10.0000000000", "USD");
    let negative = trend(&negative_rows, &periods, Currency::USD)?;
    let year = ObservationWindow::new(periods[0], periods[11]);
    require_eq(
        &estimate(&annualize(&negative, &year, &FxRate::not_required()))?.0,
        &Money::new(-1_200_000_000_000, Currency::USD),
        "negative annualized total",
    )?;
    Ok(())
}

#[test]
fn one_month_signed_range_overflow_is_not_incomplete_coverage() -> TestResult {
    let january = period("2026-01")?;
    let periods = [january];
    let window = ObservationWindow::new(january, january);
    for (amount, context) in [
        (
            "2000000000000000000000000000.0000000000",
            "positive signed annualization overflow",
        ),
        (
            "-2000000000000000000000000000.0000000000",
            "negative signed annualization overflow",
        ),
    ] {
        let rows = [row(1, 1, amount, "USD")];
        let cost = trend(&rows, &periods, Currency::USD)?;
        require(
            matches!(annualize(&cost, &window, &FxRate::not_required()),
            Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                reason: SeriesUnavailable::Overflow,
                ..
            }))),
            context,
        )?;
    }
    Ok(())
}

#[test]
fn invalid_fx_scope_and_conversion_overflow_are_unavailable() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let periods = month_set()?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR)?;
    let wrong_region = verifier.seal(&RegionalFxRateInput {
        region: "eu-west-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "1",
    })?;
    require(
        matches!(annualize(&cost, &window, &FxRate::verified(&[wrong_region], &verifier)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::FxScopeMismatch, ..
        }))),
        "wrong-region rate is incomparable",
    )?;

    let overflow_amount = "17014118346046923173168730371.0000000000";
    let overflow_rows: Vec<_> = periods
        .iter()
        .enumerate()
        .map(|(index, period)| {
            row(
                index.saturating_add(1),
                period.month(),
                if index == 0 { overflow_amount } else { "0" },
                "EUR",
            )
        })
        .collect();
    let overflow = trend(&overflow_rows, &periods, Currency::EUR)?;
    let huge = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "10",
    })?;
    require(
        matches!(annualize(&overflow, &window, &FxRate::verified(&[huge], &verifier)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::Overflow, ..
        }))),
        "conversion overflow is unavailable",
    )?;
    Ok(())
}

#[test]
fn empty_trend_and_oversized_series_are_explicitly_unavailable() -> TestResult {
    let periods = month_set()?;
    let observed_rows = [row(1, 1, "0", "USD")];
    let file = BillFile::ingest("empty-trend", &observed_rows)?;
    let ledger = reconcile_bill(&[file])?;
    let scope = TrendScope::new(TrendScopeInput {
        payer_account: "123456789012",
        usage_account: Some("210987654321"),
        region: "us-east-1",
        service: "AmazonEC2",
        usage: "Compute",
        resource_id: None,
        currency: Currency::USD,
    });
    let coverage: Vec<_> = periods
        .iter()
        .copied()
        .map(|period| CoverageEvidence::new(scope, period, CoverageStatus::Complete))
        .collect();
    let cost = aggregate_trend(&ledger, &periods, &SourceCoverage::new(&coverage))?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    require(
        matches!(annualize(&cost, &window, &FxRate::not_required()),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Estimate(_)))),
        "coverage-only complete series has an estimate",
    )?;

    let empty_periods: [BillingPeriod<'static>; 0] = [];
    let empty_coverage: [CoverageEvidence<'static>; 0] = [];
    let empty_trend = aggregate_trend(
        &ledger,
        &empty_periods,
        &SourceCoverage::new(&empty_coverage),
    )?;
    require(
        matches!(
            annualize(&empty_trend, &window, &FxRate::not_required()),
            Annualization::Unavailable(AnnualizationUnavailable::EmptyTrend)
        ),
        "empty trend is explicitly unavailable",
    )?;
    Ok(())
}

#[test]
fn regional_rates_must_cover_the_exact_window_and_oversized_inputs_are_rejected() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let periods = month_set()?;
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR)?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let too_late = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: period("2026-02")?,
        effective_end: periods[11],
        exact_decimal: "1",
    })?;
    require(
        matches!(annualize(&cost, &window, &FxRate::verified(&[too_late], &verifier)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::FxPeriodMismatch, ..
        }))),
        "late rate interval is incomparable",
    )?;
    let mut too_many = Vec::new();
    for _ in 0..=inventory_assessment::finance::annualized_cost::MAX_FX_RATES {
        too_many.push(verifier.seal(&RegionalFxRateInput {
            region: "us-east-1",
            source: Currency::EUR,
            destination: Currency::USD,
            effective_start: periods[0],
            effective_end: periods[11],
            exact_decimal: "1",
        })?);
    }
    require(
        matches!(
            annualize(&cost, &window, &FxRate::verified(&too_many, &verifier)),
            Annualization::Unavailable(AnnualizationUnavailable::InputTooLarge)
        ),
        "oversized rate input is rejected",
    )?;
    Ok(())
}

#[test]
fn conflicting_fx_and_invalid_rate_declarations_are_not_comparable() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let periods = month_set()?;
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR)?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let first = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "2",
    })?;
    let second = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "3",
    })?;
    let conflicting = [first, second];
    require(
        matches!(annualize(&cost, &window, &FxRate::verified(&conflicting, &verifier)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::ConflictingFxRate, ..
        }))),
        "conflicting verified rates are incomparable",
    )?;
    require_error(
        verifier.seal(&RegionalFxRateInput {
            region: "us-east-1",
            source: Currency::EUR,
            destination: Currency::USD,
            effective_start: periods[2],
            effective_end: periods[1],
            exact_decimal: "2",
        }),
        FxRateError::InvalidInterval,
        "reversed rate interval",
    )?;
    Ok(())
}

#[test]
fn converted_estimates_require_authentic_rate_evidence_under_the_trusted_key() -> TestResult {
    let verifier = FxRateVerifier::new([7; 32]);
    let wrong_verifier = FxRateVerifier::new([8; 32]);
    let periods = month_set()?;
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR)?;
    let window = ObservationWindow::new(periods[0], periods[11]);
    let authenticated = verifier.seal(&RegionalFxRateInput {
        region: "us-east-1",
        source: Currency::EUR,
        destination: Currency::USD,
        effective_start: periods[0],
        effective_end: periods[11],
        exact_decimal: "2",
    })?;
    let tampered = RegionalFxRate::new(
        &RegionalFxRateInput {
            region: "us-east-1",
            source: Currency::EUR,
            destination: Currency::USD,
            effective_start: periods[0],
            effective_end: periods[11],
            exact_decimal: "3",
        },
        authenticated.authenticator(),
    )?;
    require(
        matches!(
            annualize(&cost, &window, &FxRate::verified(&[tampered], &verifier)),
            Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                reason: SeriesUnavailable::InvalidFxRate,
                ..
            }))
        ),
        "tampered rate evidence is rejected",
    )?;
    require(
        matches!(
            annualize(
                &cost,
                &window,
                &FxRate::verified(&[authenticated], &wrong_verifier),
            ),
            Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                reason: SeriesUnavailable::InvalidFxRate,
                ..
            }))
        ),
        "wrong-key rate evidence is rejected",
    )?;
    Ok(())
}

#[test]
fn annualization_cancels_overflowing_monthly_prefixes() -> TestResult {
    let periods = [
        period("2026-01")?,
        period("2026-02")?,
        period("2026-03")?,
        period("2026-04")?,
    ];
    let window = ObservationWindow::new(periods[0], periods[3]);
    let positive = "10000000000000000000000000000.0000000000";
    let negative = "-10000000000000000000000000000.0000000000";
    for amounts in [
        [positive, positive, negative, negative],
        [negative, negative, positive, positive],
    ] {
        let rows = [
            row(1, 1, amounts[0], "USD"),
            row(2, 2, amounts[1], "USD"),
            row(3, 3, amounts[2], "USD"),
            row(4, 4, amounts[3], "USD"),
        ];
        let cost = trend(&rows, &periods, Currency::USD)?;
        let result = annualize(&cost, &window, &FxRate::not_required());
        let Annualization::Series(series) = result else {
            return Err(unexpected("annualization keeps series"));
        };
        let Some(SeriesAnnualization::Estimate(value)) = series.first() else {
            return Err(unexpected("cancelled prefix must estimate"));
        };
        require_eq(
            &value.source_total(),
            &Money::new(0, Currency::USD),
            "exact source total",
        )?;
        require_eq(
            &value.annualized(),
            &Money::new(0, Currency::USD),
            "exact annualized total",
        )?;
        require_eq(&value.months(), &4, "four observed months")?;
    }
    let rows = [row(1, 1, positive, "USD"), row(2, 2, positive, "USD")];
    let short_window = ObservationWindow::new(periods[0], periods[1]);
    let cost = trend(&rows, &periods[..2], Currency::USD)?;
    require(
        matches!(annualize(&cost, &short_window, &FxRate::not_required()), Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable { reason: SeriesUnavailable::Overflow, .. }))),
        "true final source overflow",
    )?;
    Ok(())
}
