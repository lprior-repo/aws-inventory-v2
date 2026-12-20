use crate::finance::cost_trend::{
    CostTrend, PeriodCoverage, PointValue, TrendPoint, TrendScope, TrendSeries,
};
use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, DecimalScaled, Money, PriceError};
use std::ops::{AddAssign, Mul, Neg};
use thiserror::Error;

mod decision;

pub const MAX_ANNUALIZATION_MONTHS: u8 = 12;
pub const FX_SCALE: i128 = 10_000_000_000;
pub const MAX_ANNUALIZED_SERIES: usize = 100_000;
pub const MAX_FX_RATES: usize = 128;
pub const MAX_FX_REGION_BYTES: usize = 128;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationWindow<'a> {
    start: BillingPeriod<'a>,
    end: BillingPeriod<'a>,
    zero_duration: bool,
}

impl<'a> ObservationWindow<'a> {
    pub const fn new(start: BillingPeriod<'a>, end: BillingPeriod<'a>) -> Self {
        Self {
            start,
            end,
            zero_duration: false,
        }
    }

    pub const fn zero_duration(at: BillingPeriod<'a>) -> Self {
        Self {
            start: at,
            end: at,
            zero_duration: true,
        }
    }

    pub const fn start(self) -> BillingPeriod<'a> {
        self.start
    }
    pub const fn end(self) -> BillingPeriod<'a> {
        self.end
    }

    pub const fn is_zero_duration(self) -> bool {
        self.zero_duration
    }

    pub const fn is_empty(self) -> bool {
        self.zero_duration
    }

    pub fn months(self) -> Option<u8> {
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
pub struct RegionalFxRate<'a> {
    region: &'a str,
    source: Currency,
    destination: Currency,
    effective_start: BillingPeriod<'a>,
    effective_end: BillingPeriod<'a>,
    rate: DecimalScaled,
    authenticator: [u8; 32],
}

impl<'a> RegionalFxRate<'a> {
    pub fn new(
        region: &'a str,
        source: Currency,
        destination: Currency,
        effective_start: BillingPeriod<'a>,
        effective_end: BillingPeriod<'a>,
        exact_decimal: &str,
        authenticator: [u8; 32],
    ) -> Result<Self, FxRateError> {
        if region.is_empty() || region.len() > MAX_FX_REGION_BYTES {
            return Err(FxRateError::InvalidRegion);
        }
        if compare_period(effective_start, effective_end).is_gt() {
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

    pub const fn region(self) -> &'a str {
        self.region
    }
    pub const fn source(self) -> Currency {
        self.source
    }
    pub const fn destination(self) -> Currency {
        self.destination
    }
    pub const fn effective_start(self) -> BillingPeriod<'a> {
        self.effective_start
    }
    pub const fn effective_end(self) -> BillingPeriod<'a> {
        self.effective_end
    }
    pub const fn rate(self) -> DecimalScaled {
        self.rate
    }
    pub const fn authenticator(self) -> [u8; 32] {
        self.authenticator
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FxRateVerifier([u8; 32]);

impl FxRateVerifier {
    pub const fn new(key: [u8; 32]) -> Self {
        Self(key)
    }

    pub fn seal<'a>(
        &self,
        region: &'a str,
        source: Currency,
        destination: Currency,
        effective_start: BillingPeriod<'a>,
        effective_end: BillingPeriod<'a>,
        exact_decimal: &str,
    ) -> Result<RegionalFxRate<'a>, FxRateError> {
        let mut rate = RegionalFxRate::new(
            region,
            source,
            destination,
            effective_start,
            effective_end,
            exact_decimal,
            [0; 32],
        )?;
        rate.authenticator = self.authentication_tag(&rate);
        Ok(rate)
    }

    fn verify(&self, rate: &RegionalFxRate<'_>) -> Result<(), FxRateError> {
        let expected = self.authentication_tag(rate);
        let mut difference = 0u8;
        for (actual, expected) in rate.authenticator.iter().zip(expected.iter()) {
            difference |= *actual ^ *expected;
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
        hasher.update(
            &u64::try_from(rate.region.len())
                .unwrap_or(u64::MAX)
                .to_le_bytes(),
        );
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
    pub const fn not_required() -> Self {
        Self::NotRequired
    }
    pub const fn missing(destination: Currency) -> Self {
        Self::Missing { destination }
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnnualizedPeriod<'a> {
    period: BillingPeriod<'a>,
    observed: Money,
    fx_rate_scaled_units: i128,
    destination: Currency,
}

impl<'a> AnnualizedPeriod<'a> {
    pub const fn period(self) -> BillingPeriod<'a> {
        self.period
    }
    pub const fn observed(self) -> Money {
        self.observed
    }
    pub const fn fx_rate_scaled_units(self) -> i128 {
        self.fx_rate_scaled_units
    }
    pub const fn destination(self) -> Currency {
        self.destination
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnualizedEstimate<'a> {
    scope: TrendScope<'a>,
    window: ObservationWindow<'a>,
    source_total: Money,
    annualized: Money,
    months: u8,
    periods: Vec<AnnualizedPeriod<'a>>,
}

impl<'a> AnnualizedEstimate<'a> {
    pub const fn scope(&self) -> TrendScope<'a> {
        self.scope
    }
    pub const fn window(&self) -> ObservationWindow<'a> {
        self.window
    }
    pub const fn source_total(&self) -> Money {
        self.source_total
    }
    pub const fn annualized(&self) -> Money {
        self.annualized
    }
    pub const fn months(&self) -> u8 {
        self.months
    }
    pub fn periods(&self) -> &[AnnualizedPeriod<'a>] {
        &self.periods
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
    pub fn annualize(&self, window: &ObservationWindow<'a>, fx: &FxRate<'_>) -> Annualization<'a> {
        annualize(self, window, fx)
    }
}

pub fn annualize<'a>(
    trend: &CostTrend<'a>,
    window: &ObservationWindow<'a>,
    fx: &FxRate<'_>,
) -> Annualization<'a> {
    let Some(months) = window.months() else {
        return Annualization::Unavailable(AnnualizationUnavailable::InvalidWindow);
    };
    if trend.series().is_empty() {
        return Annualization::Unavailable(AnnualizationUnavailable::EmptyTrend);
    }
    if trend.series().len() > MAX_ANNUALIZED_SERIES
        || matches!(fx, FxRate::Verified { rates, .. } if rates.len() > MAX_FX_RATES)
    {
        return Annualization::Unavailable(AnnualizationUnavailable::InputTooLarge);
    }
    let fx_authentication_valid = match fx {
        FxRate::Verified { rates, verifier } => {
            rates.iter().all(|rate| verifier.verify(rate).is_ok())
        }
        _ => true,
    };
    let mut results = Vec::new();
    if results.try_reserve_exact(trend.series().len()).is_err() {
        return Annualization::Unavailable(AnnualizationUnavailable::AllocationFailure);
    }
    for series in trend.series() {
        if !fx_authentication_valid {
            results.push(SeriesAnnualization::Unavailable {
                scope: series.scope(),
                reason: SeriesUnavailable::InvalidFxRate,
            });
            continue;
        }
        results.push(annualize_series(series, *window, *fx, months));
    }
    Annualization::Series(results)
}

fn annualize_series<'a>(
    series: &TrendSeries<'a>,
    window: ObservationWindow<'a>,
    fx: FxRate<'_>,
    months: u8,
) -> SeriesAnnualization<'a> {
    let scope = series.scope();
    let data = match collect_window(series.points(), scope, window, fx, months) {
        Ok(data) => data,
        Err(reason) => return classify_unavailability(scope, reason),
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
        // The combined helper also validates the window basis. Recheck only
        // that basis on failure so signed rounding overflow is not reported
        // as incomplete observed coverage.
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
        window,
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
    scope: TrendScope<'a>,
    window: ObservationWindow<'a>,
    fx: FxRate<'_>,
    months: u8,
) -> Result<WindowData<'a>, SeriesUnavailable> {
    let mut source_total = Money::new(0, scope.currency());
    let mut complete_months = 0usize;
    let mut periods = Vec::new();
    periods
        .try_reserve_exact(usize::from(months))
        .map_err(|_| SeriesUnavailable::AllocationFailure)?;
    let mut cursor = first_point(points, window.start())?;
    let mut destination = None;
    for offset in 0..months {
        let point = points
            .get(cursor)
            .ok_or(SeriesUnavailable::IncompleteWindow)?;
        let (year, month) =
            period_at(window.start(), offset).ok_or(SeriesUnavailable::IncompleteWindow)?;
        let period_matches = point.period().year() == year && point.period().month() == month;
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
        source_total = source_total
            .checked_add(amount)
            .map_err(|_| SeriesUnavailable::Overflow)?;
        periods.push(AnnualizedPeriod {
            period: point.period(),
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
    Ok(WindowData {
        source_total,
        destination: destination.unwrap_or(scope.currency()),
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
    let quotient = u128::try_from(quotient).ok()?;
    let remainder = u128::try_from(remainder).ok()?;
    let denominator = u128::try_from(denominator).ok()?;
    Some(decision::ScaleBasis {
        quotient,
        remainder,
        denominator,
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
    start: BillingPeriod<'_>,
) -> Result<usize, SeriesUnavailable> {
    let cursor = points.partition_point(|point| compare_period(point.period(), start).is_lt());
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
    scope: TrendScope<'_>,
    period: (u16, u8),
    fx: FxRate<'_>,
) -> Result<PeriodRate, SeriesUnavailable> {
    if !supported_currency(scope.currency()) {
        return Err(SeriesUnavailable::UnsupportedCurrency);
    }
    match fx {
        FxRate::NotRequired => Ok(identity_rate(scope.currency())),
        FxRate::Missing { destination } => {
            if !supported_currency(destination) {
                return Err(SeriesUnavailable::UnsupportedCurrency);
            }
            if destination == scope.currency() {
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

fn supported_currency(currency: Currency) -> bool {
    matches!(currency, Currency::USD | Currency::EUR)
}

fn identity_rate(currency: Currency) -> PeriodRate {
    PeriodRate {
        destination: currency,
        factor: FX_SCALE,
    }
}

fn verified_period_rate(
    scope: TrendScope<'_>,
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
        if let Some(previous) = selected {
            if previous.destination != rate.destination || previous.rate != rate.rate {
                return Err(SeriesUnavailable::ConflictingFxRate);
            }
        } else {
            selected = Some(rate);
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
    let month_index = u32::from(start.year())
        .checked_mul(12)?
        .checked_add(u32::from(start.month().checked_sub(1)?))?
        .checked_add(u32::from(offset))?;
    Some((
        u16::try_from(month_index / 12).ok()?,
        u8::try_from(month_index.checked_rem(12)?.checked_add(1)?).ok()?,
    ))
}

fn classify_unavailability<'a>(
    scope: TrendScope<'a>,
    reason: SeriesUnavailable,
) -> SeriesAnnualization<'a> {
    match reason {
        SeriesUnavailable::FxScopeMismatch
        | SeriesUnavailable::FxPeriodMismatch
        | SeriesUnavailable::ConflictingFxRate => {
            SeriesAnnualization::Incomparable { scope, reason }
        }
        _ => SeriesAnnualization::Unavailable { scope, reason },
    }
}

fn compare_period(left: BillingPeriod<'_>, right: BillingPeriod<'_>) -> std::cmp::Ordering {
    (left.year(), left.month()).cmp(&(right.year(), right.month()))
}
