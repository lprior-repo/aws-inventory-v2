use inventory_assessment::finance::annualized_cost::{
    Annualization, AnnualizationUnavailable, FxRate, FxRateError, ObservationWindow,
    RegionalFxRate, SeriesAnnualization, SeriesUnavailable, annualize,
};
use inventory_assessment::finance::bill::{BillFile, reconcile_bill};
use inventory_assessment::finance::cost_trend::{
    CoverageEvidence, CoverageStatus, SourceCoverage, TrendScope, aggregate_trend,
};
use inventory_assessment::finance::cur_line::BillingPeriod;
use inventory_assessment::finance::cur2_adapter::Cur2ExportRow;
use inventory_assessment::prices::p01::{Currency, Money};

fn period(value: &'static str) -> BillingPeriod<'static> {
    BillingPeriod::parse(value).expect("valid fixture period")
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
) -> inventory_assessment::finance::cost_trend::CostTrend<'a> {
    trend_with_coverage(rows, periods, currency, None)
}

fn trend_with_coverage<'a>(
    rows: &[Cur2ExportRow<'static>],
    periods: &'a [BillingPeriod<'static>],
    currency: Currency,
    partial_at: Option<usize>,
) -> inventory_assessment::finance::cost_trend::CostTrend<'a> {
    let file = BillFile::ingest("aib21-cur", rows).expect("valid CUR fixture adapts");
    let ledger = reconcile_bill(&[file]).expect("ledger reconciles");
    let scope = TrendScope::new(
        "123456789012",
        Some("210987654321"),
        "us-east-1",
        "AmazonEC2",
        "Compute",
        None,
        currency,
    );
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
    aggregate_trend(&ledger, periods, &SourceCoverage::new(&coverage)).expect("trend aggregates")
}

fn fixture_rows(
    periods: &[BillingPeriod<'static>],
    amount: &'static str,
    currency: &'static str,
) -> Vec<Cur2ExportRow<'static>> {
    periods
        .iter()
        .enumerate()
        .map(|(index, period)| row(index + 1, period.month(), amount, currency))
        .collect()
}

fn month_set() -> [BillingPeriod<'static>; 12] {
    [
        period("2026-01"),
        period("2026-02"),
        period("2026-03"),
        period("2026-04"),
        period("2026-05"),
        period("2026-06"),
        period("2026-07"),
        period("2026-08"),
        period("2026-09"),
        period("2026-10"),
        period("2026-11"),
        period("2026-12"),
    ]
}

fn estimate(result: &Annualization<'_>) -> (Money, u8) {
    let Annualization::Series(series) = result else {
        panic!("annualization keeps series")
    };
    let Some(SeriesAnnualization::Estimate(value)) = series.first() else {
        panic!("complete evidence estimates")
    };
    (value.annualized(), value.months())
}

#[test]
fn declared_currency_and_zero_converted_amount_have_exact_results() {
    let periods = month_set();
    let window = ObservationWindow::new(periods[0], periods[11]);
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR);
    let tiny_rate = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[11],
        "0.0000000001",
        "small-positive",
    )
    .expect("positive precision rate");
    let rates = [tiny_rate];
    assert_eq!(
        estimate(&annualize(&cost, &window, &FxRate::declared(&rates))).0,
        Money::new(120, Currency::USD)
    );
    assert_eq!(
        estimate(&annualize(&cost, &window, &FxRate::missing(Currency::EUR))).0,
        Money::new(1_200_000_000_000, Currency::EUR)
    );
    assert_eq!(
        RegionalFxRate::new(
            "us-east-1",
            Currency::EUR,
            Currency::USD,
            periods[0],
            periods[11],
            "0",
            "zero-rate"
        ),
        Err(FxRateError::InvalidRate)
    );
}

#[test]
fn complete_year_is_annualized_through_ledger_trend_and_public_consumer() {
    let periods = month_set();
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let cost = trend(&rows, &periods, Currency::USD);
    let window = ObservationWindow::new(periods[0], periods[11]);
    let annualized = cost.annualize(&window, &FxRate::not_required());
    assert_eq!(
        estimate(&annualized),
        (Money::new(1_200_000_000_000, Currency::USD), 12)
    );
    let Annualization::Series(series) = &annualized else {
        panic!("annualization keeps series")
    };
    let Some(SeriesAnnualization::Estimate(value)) = series.first() else {
        panic!("complete evidence estimates")
    };
    assert_eq!(value.window().start(), periods[0]);
    assert_eq!(value.window().end(), periods[11]);

    let shifted_periods = [
        period("2026-02"),
        period("2026-03"),
        period("2026-04"),
        period("2026-05"),
        period("2026-06"),
        period("2026-07"),
        period("2026-08"),
        period("2026-09"),
        period("2026-10"),
        period("2026-11"),
        period("2026-12"),
    ];
    let shifted_rows = fixture_rows(&shifted_periods, "10.0000000000", "USD");
    let shifted_cost = trend(&shifted_rows, &shifted_periods, Currency::USD);
    let shifted_window = ObservationWindow::new(shifted_periods[0], shifted_periods[10]);
    let shifted_annualized = shifted_cost.annualize(&shifted_window, &FxRate::not_required());
    assert_eq!(
        estimate(&shifted_annualized).0,
        Money::new(1_200_000_000_000, Currency::USD)
    );
    let Annualization::Series(shifted_series) = shifted_annualized else {
        panic!("annualization keeps series")
    };
    let Some(SeriesAnnualization::Estimate(shifted_value)) = shifted_series.first() else {
        panic!("complete evidence estimates")
    };
    assert_eq!(shifted_value.window().start(), shifted_periods[0]);
    assert_eq!(shifted_value.window().end(), shifted_periods[10]);
}

#[test]
fn unsupported_currency_is_unavailable_through_ledger_trend_and_consumer() {
    let periods = month_set();
    let unsupported = Currency::parse("ZZZ").expect("syntactically valid currency code");
    let rows = fixture_rows(&periods, "10.0000000000", "ZZZ");
    let cost = trend(&rows, &periods, unsupported);
    let window = ObservationWindow::new(periods[0], periods[11]);

    assert!(matches!(
        cost.annualize(&window, &FxRate::not_required()),
        Annualization::Series(series)
            if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                reason: SeriesUnavailable::UnsupportedCurrency,
                ..
            }))
    ));

    let eur_rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let eur_cost = trend(&eur_rows, &periods, Currency::EUR);
    assert!(matches!(
        annualize(&eur_cost, &window, &FxRate::missing(unsupported)),
        Annualization::Series(series)
            if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                reason: SeriesUnavailable::UnsupportedCurrency,
                ..
            }))
    ));
    let unknown_destination = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        unsupported,
        periods[0],
        periods[11],
        "1",
        "unknown-destination",
    )
    .expect("a syntactically valid rate declaration may name an unsupported currency");
    assert!(matches!(
        annualize(&eur_cost, &window, &FxRate::declared(&[unknown_destination])),
        Annualization::Series(series)
            if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
                reason: SeriesUnavailable::UnsupportedCurrency,
                ..
            }))
    ));
}

#[test]
fn incomplete_input_after_success_never_retains_the_previous_estimate() {
    let periods = month_set();
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let cost = trend(&rows, &periods, Currency::USD);
    let window = ObservationWindow::new(periods[0], periods[11]);
    assert_eq!(
        estimate(&annualize(&cost, &window, &FxRate::not_required())).0,
        Money::new(1_200_000_000_000, Currency::USD)
    );
    let partial = trend_with_coverage(&rows, &periods, Currency::USD, Some(11));
    assert!(
        matches!(partial.annualize(&window, &FxRate::not_required()),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::IncompleteWindow, ..
        })))
    );
}

#[test]
fn zero_reversed_and_overlong_windows_are_explicitly_unavailable() {
    let periods = month_set();
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let cost = trend(&rows, &periods, Currency::USD);
    let invalid = [
        ObservationWindow::new(period("2026-02"), period("2026-01")),
        ObservationWindow::new(period("2026-01"), period("2027-01")),
        ObservationWindow::zero_duration(period("2026-01")),
    ];
    for window in invalid {
        assert!(matches!(
            annualize(&cost, &window, &FxRate::not_required()),
            Annualization::Unavailable(AnnualizationUnavailable::InvalidWindow)
        ));
    }
    let single_month = ObservationWindow::new(period("2026-01"), period("2026-01"));
    assert_eq!(single_month.months(), Some(1));
    let one_month_rows = fixture_rows(&periods[..1], "10.0000000000", "USD");
    let one_month_cost = trend(&one_month_rows, &periods[..1], Currency::USD);
    assert_eq!(
        estimate(&annualize(
            &one_month_cost,
            &single_month,
            &FxRate::not_required()
        )),
        (Money::new(1_200_000_000_000, Currency::USD), 1)
    );
    assert_eq!(
        ObservationWindow::new(period("2026-01"), period("2026-12")).months(),
        Some(12)
    );
    assert_eq!(
        ObservationWindow::new(period("2026-01"), period("2026-11")).months(),
        Some(11)
    );
    assert_eq!(
        ObservationWindow::new(period("2026-12"), period("2027-01")).months(),
        Some(2)
    );
}

#[test]
fn missing_requested_period_is_not_filled_from_adjacent_observations() {
    let periods = month_set();
    let observed: Vec<_> = periods
        .iter()
        .enumerate()
        .filter(|(index, _)| *index != 5)
        .map(|(_, period)| *period)
        .collect();
    let rows = fixture_rows(&periods, "10.0000000000", "USD");
    let incomplete = trend(&rows, &observed, Currency::USD);
    let year = ObservationWindow::new(periods[0], periods[11]);
    assert!(
        matches!(annualize(&incomplete, &year, &FxRate::not_required()),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::IncompleteWindow, ..
        })))
    );
}

#[test]
fn same_currency_needs_no_conversion_but_unknown_destination_does_not_guess() {
    let periods = month_set();
    let window = ObservationWindow::new(periods[0], periods[11]);
    let eur_rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let eur_cost = trend(&eur_rows, &periods, Currency::EUR);
    assert_eq!(
        estimate(&annualize(&eur_cost, &window, &FxRate::not_required())).0,
        Money::new(1_200_000_000_000, Currency::EUR)
    );
    assert!(
        matches!(annualize(&eur_cost, &window, &FxRate::missing(Currency::USD)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::MissingFxRate, ..
        })))
    );
}

#[test]
fn declared_period_rates_are_applied_per_month_and_require_full_coverage() {
    let periods = month_set();
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR);
    let window = ObservationWindow::new(periods[0], periods[11]);
    let first_half = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[5],
        "2",
        "source-first-half",
    )
    .expect("valid first interval");
    let second_half = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[6],
        periods[11],
        "1",
        "source-second-half",
    )
    .expect("valid second interval");
    let rates = [first_half, second_half];
    assert_eq!(
        estimate(&annualize(&cost, &window, &FxRate::declared(&rates))).0,
        Money::new(1_800_000_000_000, Currency::USD)
    );
    let expired = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[10],
        "2",
        "expired-fixture",
    )
    .expect("valid partial interval");
    assert!(
        matches!(annualize(&cost, &window, &FxRate::declared(&[expired])),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::FxPeriodMismatch, ..
        })))
    );
}

#[test]
fn conversion_rounds_once_symmetrically_to_nearest_even() {
    let periods = month_set();
    let window = ObservationWindow::new(periods[0], periods[11]);
    let rate = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[11],
        "0.5",
        "rounding-fixture",
    )
    .expect("valid exact rate");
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
                    index + 1,
                    period.month(),
                    if index == 0 { amount } else { "0" },
                    "EUR",
                )
            })
            .collect();
        let cost = trend(&rows, &periods, Currency::EUR);
        assert_eq!(
            estimate(&annualize(&cost, &window, &FxRate::declared(&rates))).0,
            Money::new(expected, Currency::USD)
        );
    }
}

#[test]
fn signed_totals_and_adjacent_window_length_are_preserved() {
    let periods = month_set();
    let eleven_rows = fixture_rows(&periods[..11], "10.0000000000", "USD");
    let cost = trend(&eleven_rows, &periods[..11], Currency::USD);
    let eleven_window = ObservationWindow::new(periods[0], periods[10]);
    assert_eq!(
        estimate(&annualize(&cost, &eleven_window, &FxRate::not_required())),
        (Money::new(1_200_000_000_000, Currency::USD), 11)
    );
    let negative_rows = fixture_rows(&periods, "-10.0000000000", "USD");
    let negative = trend(&negative_rows, &periods, Currency::USD);
    let year = ObservationWindow::new(periods[0], periods[11]);
    assert_eq!(
        estimate(&annualize(&negative, &year, &FxRate::not_required())).0,
        Money::new(-1_200_000_000_000, Currency::USD)
    );
}

#[test]
fn invalid_fx_scope_and_conversion_overflow_are_unavailable() {
    let periods = month_set();
    let window = ObservationWindow::new(periods[0], periods[11]);
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR);
    let wrong_region = RegionalFxRate::new(
        "eu-west-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[11],
        "1",
        "wrong-region",
    )
    .expect("valid declaration");
    assert!(
        matches!(annualize(&cost, &window, &FxRate::declared(&[wrong_region])),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::FxScopeMismatch, ..
        })))
    );

    let overflow_amount = "17014118346046923173168730371.0000000000";
    let overflow_rows: Vec<_> = periods
        .iter()
        .enumerate()
        .map(|(index, period)| {
            row(
                index + 1,
                period.month(),
                if index == 0 { overflow_amount } else { "0" },
                "EUR",
            )
        })
        .collect();
    let overflow = trend(&overflow_rows, &periods, Currency::EUR);
    let huge = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[11],
        "10",
        "overflow",
    )
    .expect("valid exact rate");
    assert!(
        matches!(annualize(&overflow, &window, &FxRate::declared(&[huge])),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Unavailable {
            reason: SeriesUnavailable::Overflow, ..
        })))
    );
}

#[test]
fn empty_trend_and_oversized_series_are_explicitly_unavailable() {
    let periods = month_set();
    let observed_rows = [row(1, 1, "0", "USD")];
    let file = BillFile::ingest("empty-trend", &observed_rows).expect("valid source row adapts");
    let ledger = reconcile_bill(&[file]).expect("valid ledger is observed");
    let scope = TrendScope::new(
        "123456789012",
        Some("210987654321"),
        "us-east-1",
        "AmazonEC2",
        "Compute",
        None,
        Currency::USD,
    );
    let coverage: Vec<_> = periods
        .iter()
        .copied()
        .map(|period| CoverageEvidence::new(scope, period, CoverageStatus::Complete))
        .collect();
    let cost = aggregate_trend(&ledger, &periods, &SourceCoverage::new(&coverage))
        .expect("coverage-only complete series is a real series");
    let window = ObservationWindow::new(periods[0], periods[11]);
    assert!(matches!(annualize(&cost, &window, &FxRate::not_required()),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Estimate(_)))));

    let empty_periods: [BillingPeriod<'static>; 0] = [];
    let empty_coverage: [CoverageEvidence<'static>; 0] = [];
    let empty_trend = aggregate_trend(
        &ledger,
        &empty_periods,
        &SourceCoverage::new(&empty_coverage),
    )
    .expect("empty declared period set is valid");
    assert!(matches!(
        annualize(&empty_trend, &window, &FxRate::not_required()),
        Annualization::Unavailable(AnnualizationUnavailable::EmptyTrend)
    ));
}

#[test]
fn regional_rates_must_cover_the_exact_window_and_oversized_inputs_are_rejected() {
    let periods = month_set();
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR);
    let window = ObservationWindow::new(periods[0], periods[11]);
    let too_late = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        period("2026-02"),
        periods[11],
        "1",
        "starts-late",
    )
    .expect("valid partial-window declaration");
    assert!(
        matches!(annualize(&cost, &window, &FxRate::declared(&[too_late])),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::FxPeriodMismatch, ..
        })))
    );
    let mut too_many = Vec::new();
    for _ in 0..=inventory_assessment::finance::annualized_cost::MAX_FX_RATES {
        too_many.push(
            RegionalFxRate::new(
                "us-east-1",
                Currency::EUR,
                Currency::USD,
                periods[0],
                periods[11],
                "1",
                "bounded",
            )
            .expect("valid declaration"),
        );
    }
    assert!(matches!(
        annualize(&cost, &window, &FxRate::declared(&too_many)),
        Annualization::Unavailable(AnnualizationUnavailable::InputTooLarge)
    ));
}

#[test]
fn conflicting_fx_and_invalid_rate_declarations_are_not_comparable() {
    let periods = month_set();
    let rows = fixture_rows(&periods, "10.0000000000", "EUR");
    let cost = trend(&rows, &periods, Currency::EUR);
    let window = ObservationWindow::new(periods[0], periods[11]);
    let first = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[11],
        "2",
        "source-a",
    )
    .expect("valid declaration");
    let second = RegionalFxRate::new(
        "us-east-1",
        Currency::EUR,
        Currency::USD,
        periods[0],
        periods[11],
        "3",
        "source-b",
    )
    .expect("valid declaration");
    let conflicting = [first, second];
    assert!(
        matches!(annualize(&cost, &window, &FxRate::declared(&conflicting)),
        Annualization::Series(series) if matches!(series.first(), Some(SeriesAnnualization::Incomparable {
            reason: SeriesUnavailable::ConflictingFxRate, ..
        })))
    );
    assert_eq!(
        RegionalFxRate::new(
            "us-east-1",
            Currency::EUR,
            Currency::USD,
            periods[2],
            periods[1],
            "2",
            "source"
        ),
        Err(FxRateError::InvalidInterval)
    );
}
