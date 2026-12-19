use crate::finance::cost_trend::{
    CostTrend, PeriodCoverage, PointValue, TrendPoint, TrendScope, TrendSeries,
};
use crate::finance::cur_line::BillingPeriod;
use crate::prices::p01::{Currency, DecimalScaled, Money, PriceError};
use std::ops::{AddAssign, Mul, Neg};
use thiserror::Error;

mod decision;

pub const MAX_ANNUALIZATION_MONTHS: u8 = 12;
pub const MAX_ANNUALIZED_SERIES: usize = 100_000;
pub const MAX_FX_RATES: usize = 128;
pub const MAX_FX_REGION_BYTES: usize = 128;
pub const MAX_FX_PROVENANCE_BYTES: usize = 4096;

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
    #[error("FX rate provenance must be nonempty and bounded")]
    InvalidProvenance,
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
    provenance: &'a str,
}

impl<'a> RegionalFxRate<'a> {
    pub fn new(
        region: &'a str,
        source: Currency,
        destination: Currency,
        effective_start: BillingPeriod<'a>,
        effective_end: BillingPeriod<'a>,
        exact_decimal: &str,
        provenance: &'a str,
    ) -> Result<Self, FxRateError> {
        if region.is_empty() || region.len() > MAX_FX_REGION_BYTES {
            return Err(FxRateError::InvalidRegion);
        }
        if provenance.is_empty() || provenance.len() > MAX_FX_PROVENANCE_BYTES {
            return Err(FxRateError::InvalidProvenance);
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
            provenance,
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
    pub const fn provenance(self) -> &'a str {
        self.provenance
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxRate<'a> {
    NotRequired,
    Missing { destination: Currency },
    Declared(&'a [RegionalFxRate<'a>]),
}

impl<'a> FxRate<'a> {
    pub const fn not_required() -> Self {
        Self::NotRequired
    }
    pub const fn missing(destination: Currency) -> Self {
        Self::Missing { destination }
    }
    pub const fn declared(rates: &'a [RegionalFxRate<'a>]) -> Self {
        Self::Declared(rates)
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AnnualizedEstimate<'a> {
    scope: TrendScope<'a>,
    window: ObservationWindow<'a>,
    source_total: Money,
    annualized: Money,
    months: u8,
    fx_provenance: Vec<&'a str>,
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
    pub fn fx_provenance(&self) -> &[&'a str] {
        &self.fx_provenance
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
    pub fn annualize(&self, window: &ObservationWindow<'a>, fx: &FxRate<'a>) -> Annualization<'a> {
        annualize(self, window, fx)
    }
}

pub fn annualize<'a>(
    trend: &CostTrend<'a>,
    window: &ObservationWindow<'a>,
    fx: &FxRate<'a>,
) -> Annualization<'a> {
    let Some(months) = window.months() else {
        return Annualization::Unavailable(AnnualizationUnavailable::InvalidWindow);
    };
    if trend.series().is_empty() {
        return Annualization::Unavailable(AnnualizationUnavailable::EmptyTrend);
    }
    if trend.series().len() > MAX_ANNUALIZED_SERIES
        || matches!(fx, FxRate::Declared(rates) if rates.len() > MAX_FX_RATES)
    {
        return Annualization::Unavailable(AnnualizationUnavailable::InputTooLarge);
    }
    let mut results = Vec::new();
    if results.try_reserve_exact(trend.series().len()).is_err() {
        return Annualization::Unavailable(AnnualizationUnavailable::AllocationFailure);
    }
    for series in trend.series() {
        results.push(annualize_series(series, *window, *fx, months));
    }
    Annualization::Series(results)
}

fn annualize_series<'a>(
    series: &TrendSeries<'a>,
    window: ObservationWindow<'a>,
    fx: FxRate<'a>,
    months: u8,
) -> SeriesAnnualization<'a> {
    let scope = series.scope();
    let data = match collect_window(series.points(), scope, window, fx, months) {
        Ok(data) => data,
        Err(reason) => return classify_unavailability(scope, reason),
    };
    let Some(candidate) = annualized_units(&data.period_rates, months) else {
        return SeriesAnnualization::Unavailable {
            scope,
            reason: SeriesUnavailable::Overflow,
        };
    };
    let Some(units) =
        decision::publication_candidate(data.period_rates.len(), months, Some(candidate))
    else {
        return SeriesAnnualization::Unavailable {
            scope,
            reason: SeriesUnavailable::IncompleteWindow,
        };
    };
    SeriesAnnualization::Estimate(AnnualizedEstimate {
        scope,
        window,
        source_total: data.source_total,
        annualized: Money::new(units, data.destination),
        months,
        fx_provenance: data.provenance,
    })
}

struct WindowData<'a> {
    source_total: Money,
    destination: Currency,
    period_rates: Vec<(i128, i128)>,
    provenance: Vec<&'a str>,
}

fn collect_window<'a>(
    points: &[TrendPoint<'a>],
    scope: TrendScope<'a>,
    window: ObservationWindow<'a>,
    fx: FxRate<'a>,
    months: u8,
) -> Result<WindowData<'a>, SeriesUnavailable> {
    let mut source_total = Money::new(0, scope.currency());
    let mut period_rates = Vec::new();
    period_rates
        .try_reserve_exact(usize::from(months))
        .map_err(|_| SeriesUnavailable::AllocationFailure)?;
    let mut provenance = Vec::new();
    provenance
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
        period_rates.push((amount.scaled_units(), rate.factor));
        if let Some(source) = rate.provenance
            && !provenance.contains(&source)
        {
            provenance.push(source);
        }
        cursor = cursor
            .checked_add(1)
            .ok_or(SeriesUnavailable::IncompleteWindow)?;
    }
    Ok(WindowData {
        source_total,
        destination: destination.unwrap_or(scope.currency()),
        period_rates,
        provenance,
    })
}

fn annualized_units(periods: &[(i128, i128)], months: u8) -> Option<i128> {
    if !decision::period_count_matches(periods.len(), months)
        || periods.iter().any(|(_, rate)| *rate <= 0)
    {
        return None;
    }
    let mut converted_total = num_bigint::BigInt::from(0u8);
    for (amount, rate) in periods {
        let product = Mul::mul(
            num_bigint::BigInt::from(*amount),
            num_bigint::BigInt::from(*rate),
        );
        AddAssign::add_assign(&mut converted_total, product);
    }
    let numerator = Mul::mul(converted_total, num_bigint::BigInt::from(12u8));
    let denominator = Mul::mul(
        num_bigint::BigInt::from(decision::FX_SCALE),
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
    decision::round_rational(quotient, remainder, denominator, negative)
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

struct PeriodRate<'a> {
    destination: Currency,
    factor: i128,
    provenance: Option<&'a str>,
}

fn period_rate<'a>(
    scope: TrendScope<'a>,
    period: (u16, u8),
    fx: FxRate<'a>,
) -> Result<PeriodRate<'a>, SeriesUnavailable> {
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
        FxRate::Declared(rates) => {
            let rate = declared_period_rate(scope, period, rates)?;
            if !supported_currency(rate.destination) {
                return Err(SeriesUnavailable::UnsupportedCurrency);
            }
            if scope.currency() == rate.destination && rate.factor != decision::FX_SCALE {
                return Err(SeriesUnavailable::InvalidFxRate);
            }
            Ok(rate)
        }
    }
}

fn supported_currency(currency: Currency) -> bool {
    matches!(currency, Currency::USD | Currency::EUR)
}

fn identity_rate(currency: Currency) -> PeriodRate<'static> {
    PeriodRate {
        destination: currency,
        factor: decision::FX_SCALE,
        provenance: None,
    }
}

fn declared_period_rate<'a>(
    scope: TrendScope<'a>,
    period: (u16, u8),
    rates: &'a [RegionalFxRate<'a>],
) -> Result<PeriodRate<'a>, SeriesUnavailable> {
    let mut selected: Option<&RegionalFxRate<'a>> = None;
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
            if previous.destination != rate.destination
                || previous.rate != rate.rate
                || previous.provenance != rate.provenance
            {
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
    if factor <= 0 || (rate.source == rate.destination && factor != decision::FX_SCALE) {
        return Err(SeriesUnavailable::InvalidFxRate);
    }
    Ok(PeriodRate {
        destination: rate.destination,
        factor,
        provenance: Some(rate.provenance),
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
