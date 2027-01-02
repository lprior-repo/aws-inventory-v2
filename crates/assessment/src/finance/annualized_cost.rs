use crate::finance::cost_trend::{
    CostTrend, PeriodCoverage, PointValue, TrendPoint, TrendScope, TrendSeries,
};
use crate::finance::cur_line::{BillingPeriod, PeriodLabel, month_from_ordinal, month_ordinal};
use crate::prices::p01::{Currency, DecimalScaled, Money, PriceError};
use std::ops::{AddAssign, Mul, Neg};
use thiserror::Error;

mod decision;

pub const FX_SCALE: i128 = 10_000_000_000;
pub const MAX_ANNUALIZED_SERIES: usize = 100_000;
pub const MAX_FX_RATES: usize = 128;
pub const MAX_FX_REGION_BYTES: usize = 128;

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ObservationWindow<'a> {
        start: BillingPeriod<'a> => const_take,
        end: BillingPeriod<'a> => const_take,
        zero_duration: bool,
    }
}

impl<'a> ObservationWindow<'a> {
    #[must_use]
    pub const fn new(start: BillingPeriod<'a>, end: BillingPeriod<'a>) -> Self {
        Self {
            start,
            end,
            zero_duration: false,
        }
    }

    #[must_use]
    pub const fn zero_duration(at: BillingPeriod<'a>) -> Self {
        Self {
            start: at,
            end: at,
            zero_duration: true,
        }
    }

    #[must_use]
    pub const fn is_zero_duration(self) -> bool {
        self.zero_duration
    }

    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.zero_duration
    }

    #[must_use]
    pub fn months(self) -> Option<u8> {
        if !self.start.is_canonical(PeriodLabel::Required)
            || !self.end.is_canonical(PeriodLabel::Required)
        {
            return None;
        }
        decision::window_months(
            self.start.year(),
            self.start.month(),
            self.end.year(),
            self.end.month(),
            self.zero_duration,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum FxRateError {
    #[error("regional FX scope must be nonempty and bounded")]
    InvalidRegion,
    #[error("FX rate authentication does not match the trusted verifier")]
    InvalidAuthentication,
    #[error("FX rate must be a positive exact decimal")]
    InvalidRate,
    #[error("FX rate interval is invalid")]
    InvalidInterval,
    #[error(transparent)]
    Decimal(#[from] PriceError),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RegionalFxRateInput<'a, 'decimal> {
    pub region: &'a str,
    pub source: Currency,
    pub destination: Currency,
    pub effective_start: BillingPeriod<'a>,
    pub effective_end: BillingPeriod<'a>,
    pub exact_decimal: &'decimal str,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct RegionalFxRate<'a> {
        region: &'a str => const_take,
        source: Currency => const_take,
        destination: Currency => const_take,
        effective_start: BillingPeriod<'a> => const_take,
        effective_end: BillingPeriod<'a> => const_take,
        rate: DecimalScaled => const_take,
        authenticator: [u8; 32] => const_take,
    }
}

impl<'a> RegionalFxRate<'a> {
    pub fn new(
        input: &RegionalFxRateInput<'a, '_>,
        authenticator: [u8; 32],
    ) -> Result<Self, FxRateError> {
        let RegionalFxRateInput {
            region,
            source,
            destination,
            effective_start,
            effective_end,
            exact_decimal,
        } = *input;
        if region.is_empty() || region.len() > MAX_FX_REGION_BYTES {
            return Err(FxRateError::InvalidRegion);
        }
        if !effective_start.is_canonical(PeriodLabel::Required)
            || !effective_end.is_canonical(PeriodLabel::Required)
            || compare_period(&effective_start, &effective_end).is_gt()
        {
            return Err(FxRateError::InvalidInterval);
        }
        let rate = DecimalScaled::parse(exact_decimal)?;
        if rate.scaled_units() <= 0 {
            return Err(FxRateError::InvalidRate);
        }
        Ok(Self {
            region,
            source,
            destination,
            effective_start,
            effective_end,
            rate,
            authenticator,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FxRateVerifier([u8; 32]);

impl FxRateVerifier {
    #[must_use]
    pub const fn new(key: [u8; 32]) -> Self {
        Self(key)
    }

    pub fn seal<'a>(
        &self,
        input: &RegionalFxRateInput<'a, '_>,
    ) -> Result<RegionalFxRate<'a>, FxRateError> {
        let mut rate = RegionalFxRate::new(input, [0; 32])?;
        rate.authenticator = self.authentication_tag(&rate);
        Ok(rate)
    }

    fn verify(&self, rate: &RegionalFxRate<'_>) -> Result<(), FxRateError> {
        let expected = self.authentication_tag(rate);
        let mut difference = 0u8;
        for (actual, current_expected) in rate.authenticator.iter().zip(expected.iter()) {
            difference |= *actual ^ *current_expected;
        }
        if difference == 0 {
            Ok(())
        } else {
            Err(FxRateError::InvalidAuthentication)
        }
    }

    fn authentication_tag(&self, rate: &RegionalFxRate<'_>) -> [u8; 32] {
        let mut hasher = blake3::Hasher::new_keyed(&self.0);
        hasher.update(b"inventory-assessment/regional-fx-rate/v1\0");
        let region_len = u64::try_from(rate.region.len()).unwrap_or(u64::MAX);
        hasher.update(&region_len.to_le_bytes());
        hasher.update(rate.region.as_bytes());
        hasher.update(&rate.source.code());
        hasher.update(&rate.destination.code());
        hasher.update(&rate.effective_start.year().to_le_bytes());
        hasher.update(&rate.effective_start.month().to_le_bytes());
        hasher.update(&rate.effective_end.year().to_le_bytes());
        hasher.update(&rate.effective_end.month().to_le_bytes());
        hasher.update(&rate.rate.scaled_units().to_le_bytes());
        *hasher.finalize().as_bytes()
    }
}

impl std::fmt::Debug for FxRateVerifier {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str("FxRateVerifier(..)")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxRate<'a> {
    NotRequired,
    Missing {
        destination: Currency,
    },
    Verified {
        rates: &'a [RegionalFxRate<'a>],
        verifier: &'a FxRateVerifier,
    },
}

impl<'a> FxRate<'a> {
    #[must_use]
    pub const fn not_required() -> Self {
        Self::NotRequired
    }
    #[must_use]
    pub const fn missing(destination: Currency) -> Self {
        Self::Missing { destination }
    }
    #[must_use]
    pub const fn verified(rates: &'a [RegionalFxRate<'a>], verifier: &'a FxRateVerifier) -> Self {
        Self::Verified { rates, verifier }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum AnnualizationUnavailable {
    #[error("cost trend contains no annualizable series")]
    EmptyTrend,
    #[error("observation window is invalid or exceeds twelve months")]
    InvalidWindow,
    #[error("input exceeds bounded annualization limits")]
    InputTooLarge,
    #[error("could not reserve memory for bounded annualization output")]
    AllocationFailure,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SeriesUnavailable {
    IncompleteWindow,
    MissingFxRate,
    FxScopeMismatch,
    FxPeriodMismatch,
    ConflictingFxRate,
    InvalidFxRate,
    UnsupportedCurrency,
    Overflow,
    AllocationFailure,
}

record! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct AnnualizedPeriod<'a> {
        period: BillingPeriod<'a> => const_take,
        observed: Money => const_take,
        fx_rate_scaled_units: i128 => const_take,
        destination: Currency => const_take,
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct AnnualizedEstimate<'a> {
        scope: TrendScope<'a> => const_value,
        window: ObservationWindow<'a> => const_value,
        source_total: Money => const_value,
        annualized: Money => const_value,
        months: u8 => const_value,
        periods: Vec<AnnualizedPeriod<'a>> => borrow &[AnnualizedPeriod<'a>],
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SeriesAnnualization<'a> {
    Estimate(AnnualizedEstimate<'a>),
    Unavailable {
        scope: TrendScope<'a>,
        reason: SeriesUnavailable,
    },
    Incomparable {
        scope: TrendScope<'a>,
        reason: SeriesUnavailable,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Annualization<'a> {
    Unavailable(AnnualizationUnavailable),
    Series(Vec<SeriesAnnualization<'a>>),
}

impl<'a> CostTrend<'a> {
    #[must_use]
    pub fn annualize(&self, window: &ObservationWindow<'a>, fx: &FxRate<'_>) -> Annualization<'a> {
        let Some(months) = window.months() else {
            return Annualization::Unavailable(AnnualizationUnavailable::InvalidWindow);
        };
        if self.series().is_empty() {
            return Annualization::Unavailable(AnnualizationUnavailable::EmptyTrend);
        }
        if self.series().len() > MAX_ANNUALIZED_SERIES
            || matches!(fx, FxRate::Verified { rates, .. } if rates.len() > MAX_FX_RATES)
        {
            return Annualization::Unavailable(AnnualizationUnavailable::InputTooLarge);
        }
        let fx_authentication_valid = match fx {
            FxRate::Verified { rates, verifier } => {
                rates.iter().all(|rate| verifier.verify(rate).is_ok())
            }
            FxRate::NotRequired | FxRate::Missing { .. } => true,
        };
        let mut results = Vec::new();
        if results.try_reserve_exact(self.series().len()).is_err() {
            return Annualization::Unavailable(AnnualizationUnavailable::AllocationFailure);
        }
        for series in self.series() {
            if !fx_authentication_valid {
                results.push(SeriesAnnualization::Unavailable {
                    scope: series.scope(),
                    reason: SeriesUnavailable::InvalidFxRate,
                });
                continue;
            }
            results.push(annualize_series(series, window, fx, months));
        }
        Annualization::Series(results)
    }
}

#[must_use]
pub fn annualize<'a>(
    trend: &CostTrend<'a>,
    window: &ObservationWindow<'a>,
    fx: &FxRate<'_>,
) -> Annualization<'a> {
    trend.annualize(window, fx)
}

fn annualize_series<'a>(
    series: &TrendSeries<'a>,
    window: &ObservationWindow<'a>,
    fx: &FxRate<'_>,
    months: u8,
) -> SeriesAnnualization<'a> {
    let scope = series.scope();
    let data = match collect_window(series.points(), &scope, window, fx, months) {
        Ok(data) => data,
        Err(reason) => return classify_unavailability(&scope, reason),
    };
    let Some(scale) = annualized_scale(
        data.periods
            .iter()
            .map(|period| (period.observed.scaled_units(), period.fx_rate_scaled_units)),
        data.periods.len(),
        months,
    ) else {
        return SeriesAnnualization::Unavailable {
            scope,
            reason: SeriesUnavailable::Overflow,
        };
    };
    let basis = decision::WindowBasis {
        start_year: window.start().year(),
        start_month: window.start().month(),
        end_year: window.end().year(),
        end_month: window.end().month(),
        zero_duration: window.is_zero_duration(),
        months,
        observed_complete: data.complete_months == usize::from(months)
            && data.periods.len() == data.complete_months,
    };
    let Some(publication) =
        decision::publication_with_scale(data.complete_months, months, scale, basis)
    else {
        let basis_valid =
            decision::publication_with_basis(data.complete_months, months, Some(0), basis)
                .is_some();
        return SeriesAnnualization::Unavailable {
            scope,
            reason: if basis_valid {
                SeriesUnavailable::Overflow
            } else {
                SeriesUnavailable::IncompleteWindow
            },
        };
    };
    SeriesAnnualization::Estimate(AnnualizedEstimate {
        scope,
        window: *window,
        source_total: data.source_total,
        annualized: Money::new(publication.annualized_units, data.destination),
        months: publication.window.months,
        periods: data.periods,
    })
}

struct WindowData<'a> {
    source_total: Money,
    destination: Currency,
    periods: Vec<AnnualizedPeriod<'a>>,
    complete_months: usize,
}

fn collect_window<'a>(
    points: &[TrendPoint<'a>],
    scope: &TrendScope<'a>,
    window: &ObservationWindow<'a>,
    fx: &FxRate<'_>,
    months: u8,
) -> Result<WindowData<'a>, SeriesUnavailable> {
    let mut complete_months = 0usize;
    let mut periods =
        crate::try_vec_exact(usize::from(months), SeriesUnavailable::AllocationFailure)?;
    let mut cursor = first_point(points, &window.start)?;
    let mut destination = None;
    for offset in 0..months {
        let point = points
            .get(cursor)
            .ok_or(SeriesUnavailable::IncompleteWindow)?;
        let (year, month) =
            period_at(window.start(), offset).ok_or(SeriesUnavailable::IncompleteWindow)?;
        let period = point.period();
        let period_matches = period.year() == year
            && period.month() == month
            && period.is_canonical(PeriodLabel::Optional);
        let has_value = matches!(point.value(), PointValue::Observed(_));
        if !decision::accept_month(
            point.coverage() == PeriodCoverage::Complete,
            has_value,
            period_matches,
        ) {
            return Err(SeriesUnavailable::IncompleteWindow);
        }
        let PointValue::Observed(amount) = point.value() else {
            return Err(SeriesUnavailable::IncompleteWindow);
        };
        if amount.currency() != scope.currency() {
            return Err(SeriesUnavailable::IncompleteWindow);
        }
        let rate = period_rate(scope, (year, month), fx)?;
        if !decision::rate_is_positive(rate.factor) {
            return Err(SeriesUnavailable::InvalidFxRate);
        }
        if destination.is_some_and(|current| current != rate.destination) {
            return Err(SeriesUnavailable::FxScopeMismatch);
        }
        destination = Some(rate.destination);
        periods.push(AnnualizedPeriod {
            period,
            observed: amount,
            fx_rate_scaled_units: rate.factor,
            destination: rate.destination,
        });
        complete_months = complete_months
            .checked_add(1)
            .ok_or(SeriesUnavailable::Overflow)?;
        cursor = cursor
            .checked_add(1)
            .ok_or(SeriesUnavailable::IncompleteWindow)?;
    }
    let source_units = crate::finance::account_allocation::exact_signed_sum(
        periods.iter().map(|period| period.observed.scaled_units()),
    )
    .ok_or(SeriesUnavailable::Overflow)?;
    let source_total = Money::new(source_units, scope.currency());
    let resolved_destination = match destination {
        Some(currency) => currency,
        None => scope.currency(),
    };
    Ok(WindowData {
        source_total,
        destination: resolved_destination,
        periods,
        complete_months,
    })
}

fn annualized_scale(
    periods: impl IntoIterator<Item = (i128, i128)>,
    period_count: usize,
    months: u8,
) -> Option<decision::ScaleBasis> {
    if !decision::period_count_matches(period_count, usize::from(months)) {
        return None;
    }
    let mut converted_total = num_bigint::BigInt::from(0u8);
    for (amount, rate) in periods {
        if rate <= 0 {
            return None;
        }
        let product = Mul::mul(
            num_bigint::BigInt::from(amount),
            num_bigint::BigInt::from(rate),
        );
        AddAssign::add_assign(&mut converted_total, product);
    }
    let numerator = Mul::mul(converted_total, num_bigint::BigInt::from(12u8));
    let denominator = Mul::mul(
        num_bigint::BigInt::from(FX_SCALE),
        num_bigint::BigInt::from(months),
    );
    let negative = numerator < num_bigint::BigInt::from(0u8);
    let magnitude = if negative {
        Neg::neg(numerator)
    } else {
        numerator
    };
    let (quotient, remainder) = num_integer::Integer::div_rem(&magnitude, &denominator);
    let converted_quotient = u128::try_from(quotient).ok()?;
    let converted_remainder = u128::try_from(remainder).ok()?;
    let converted_denominator = u128::try_from(denominator).ok()?;
    Some(decision::ScaleBasis {
        quotient: converted_quotient,
        remainder: converted_remainder,
        denominator: converted_denominator,
        negative,
    })
}

pub(crate) fn recompute_annualized_units(periods: &[(i128, i128)], months: u8) -> Option<i128> {
    let scale = annualized_scale(periods.iter().copied(), periods.len(), months)?;
    decision::round_rational(
        scale.quotient,
        scale.remainder,
        scale.denominator,
        scale.negative,
    )
}

fn first_point(
    points: &[TrendPoint<'_>],
    start: &BillingPeriod<'_>,
) -> Result<usize, SeriesUnavailable> {
    let cursor = points.partition_point(|point| compare_period(&point.period(), start).is_lt());
    if cursor < points.len() {
        Ok(cursor)
    } else {
        Err(SeriesUnavailable::IncompleteWindow)
    }
}

struct PeriodRate {
    destination: Currency,
    factor: i128,
}

fn period_rate(
    scope: &TrendScope<'_>,
    period: (u16, u8),
    fx: &FxRate<'_>,
) -> Result<PeriodRate, SeriesUnavailable> {
    if !supported_currency(scope.currency()) {
        return Err(SeriesUnavailable::UnsupportedCurrency);
    }
    match fx {
        FxRate::NotRequired => Ok(identity_rate(scope.currency())),
        FxRate::Missing { destination } => {
            if !supported_currency(*destination) {
                return Err(SeriesUnavailable::UnsupportedCurrency);
            }
            if *destination == scope.currency() {
                Ok(identity_rate(scope.currency()))
            } else {
                Err(SeriesUnavailable::MissingFxRate)
            }
        }
        FxRate::Verified { rates, .. } => {
            let rate = verified_period_rate(scope, period, rates)?;
            if !supported_currency(rate.destination) {
                return Err(SeriesUnavailable::UnsupportedCurrency);
            }
            if scope.currency() == rate.destination && rate.factor != FX_SCALE {
                return Err(SeriesUnavailable::InvalidFxRate);
            }
            Ok(rate)
        }
    }
}

const fn supported_currency(currency: Currency) -> bool {
    matches!(currency, Currency::USD | Currency::EUR)
}

const fn identity_rate(currency: Currency) -> PeriodRate {
    PeriodRate {
        destination: currency,
        factor: FX_SCALE,
    }
}

fn verified_period_rate(
    scope: &TrendScope<'_>,
    period: (u16, u8),
    rates: &[RegionalFxRate<'_>],
) -> Result<PeriodRate, SeriesUnavailable> {
    let mut selected: Option<&RegionalFxRate<'_>> = None;
    let mut matching_scope = false;
    let period_cmp =
        |candidate: BillingPeriod<'_>| (candidate.year(), candidate.month()).cmp(&period);
    for rate in rates {
        if rate.region != scope.region() || rate.source != scope.currency() {
            continue;
        }
        matching_scope = true;
        if period_cmp(rate.effective_start).is_gt() || period_cmp(rate.effective_end).is_lt() {
            continue;
        }
        let previous = match selected {
            Some(previous) => previous,
            None => {
                selected = Some(rate);
                continue;
            }
        };
        if previous.destination != rate.destination || previous.rate != rate.rate {
            return Err(SeriesUnavailable::ConflictingFxRate);
        }
    }
    let Some(rate) = selected else {
        return Err(if matching_scope {
            SeriesUnavailable::FxPeriodMismatch
        } else {
            SeriesUnavailable::FxScopeMismatch
        });
    };
    let factor = rate.rate.scaled_units();
    if factor <= 0 || (rate.source == rate.destination && factor != FX_SCALE) {
        return Err(SeriesUnavailable::InvalidFxRate);
    }
    Ok(PeriodRate {
        destination: rate.destination,
        factor,
    })
}

fn period_at(start: BillingPeriod<'_>, offset: u8) -> Option<(u16, u8)> {
    month_ordinal(start.year(), start.month())?
        .checked_add(u32::from(offset))
        .and_then(month_from_ordinal)
}

const fn classify_unavailability<'a>(
    scope: &TrendScope<'a>,
    reason: SeriesUnavailable,
) -> SeriesAnnualization<'a> {
    match reason {
        SeriesUnavailable::FxScopeMismatch
        | SeriesUnavailable::FxPeriodMismatch
        | SeriesUnavailable::ConflictingFxRate => SeriesAnnualization::Incomparable {
            scope: *scope,
            reason,
        },
        SeriesUnavailable::IncompleteWindow
        | SeriesUnavailable::MissingFxRate
        | SeriesUnavailable::InvalidFxRate
        | SeriesUnavailable::UnsupportedCurrency
        | SeriesUnavailable::Overflow
        | SeriesUnavailable::AllocationFailure => SeriesAnnualization::Unavailable {
            scope: *scope,
            reason,
        },
    }
}

fn compare_period(left: &BillingPeriod<'_>, right: &BillingPeriod<'_>) -> std::cmp::Ordering {
    (left.year(), left.month()).cmp(&(right.year(), right.month()))
}

#[cfg(all(test, not(inventory_verus), not(flux)))]
mod tests {
    use super::*;

    #[test]
    fn window_and_fx_intervals_require_canonical_endpoints()
    -> Result<(), Box<dyn std::error::Error>> {
        let jan = BillingPeriod::parse("2026-01")?;
        for invalid in [
            BillingPeriod { raw: "", ..jan },
            BillingPeriod {
                raw: "2026-1",
                ..jan
            },
            BillingPeriod {
                raw: "2026-02",
                ..jan
            },
            BillingPeriod { year: 2025, ..jan },
            BillingPeriod {
                year: 0,
                raw: "0000-01",
                ..jan
            },
            BillingPeriod {
                year: 10_000,
                raw: "10000-01",
                ..jan
            },
            BillingPeriod {
                month: 0,
                raw: "2026-00",
                ..jan
            },
            BillingPeriod {
                month: 13,
                raw: "2026-13",
                ..jan
            },
        ] {
            for (start, end) in [(invalid, jan), (jan, invalid)] {
                assert_eq!(ObservationWindow::new(start, end).months(), None);
                assert_eq!(
                    RegionalFxRate::new(
                        &RegionalFxRateInput {
                            region: "us-east-1",
                            source: Currency::USD,
                            destination: Currency::EUR,
                            effective_start: start,
                            effective_end: end,
                            exact_decimal: "1",
                        },
                        [0; 32],
                    ),
                    Err(FxRateError::InvalidInterval),
                );
            }
        }
        Ok(())
    }

    #[test]
    fn canonical_windows_include_both_endpoints_across_year_boundaries()
    -> Result<(), Box<dyn std::error::Error>> {
        let first = BillingPeriod::parse("0001-01")?;
        let dec = BillingPeriod::parse("9998-12")?;
        let jan = BillingPeriod::parse("9999-01")?;
        let last = BillingPeriod::parse("9999-12")?;
        assert_eq!(ObservationWindow::new(first, first).months(), Some(1));
        assert_eq!(ObservationWindow::new(dec, jan).months(), Some(2));
        assert_eq!(period_at(dec, 1), Some((9999, 1)));
        assert_eq!(ObservationWindow::new(jan, last).months(), Some(12));
        assert_eq!(ObservationWindow::new(dec, last).months(), None);
        Ok(())
    }
}
