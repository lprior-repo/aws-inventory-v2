#![cfg(not(inventory_verus))]

use super::{
    BoundPrice, CheckId, Interval, PriceEvidence, PriceRejection, Subject, policy,
    valid_absolute_interval,
};
use crate::finance::usage_estimate::Cur2UsageEstimate;
use crate::ops::instant::parse_utc;
use crate::prices::p01::{Currency, Unit, UsageQuantity, price_quantity};
use crate::prices::p02::PriceInstant;

fn price_service_for(check_id: CheckId) -> &'static str {
    match check_id {
        CheckId::FirewallEndpoint => "AmazonNetworkFirewall",
        CheckId::Accelerator => "AWSGlobalAccelerator",
    }
}

fn price_instant_ms(instant: PriceInstant) -> Option<i64> {
    let date = instant.date();
    let month = time::Month::try_from(date.month()).ok()?;
    let day = time::Date::from_calendar_date(i32::from(date.year()), month, date.day()).ok()?;
    let nanos = day
        .midnight()
        .assume_utc()
        .unix_timestamp_nanos()
        .checked_add(i128::from(instant.second_of_day()).checked_mul(1_000_000_000)?)?;
    i64::try_from(nanos / 1_000_000).ok()
}

fn rejection(error: crate::prices::p01::PriceError) -> PriceRejection {
    match error {
        crate::prices::p01::PriceError::UnitMismatch => PriceRejection::InvalidUnit,
        crate::prices::p01::PriceError::InvalidDecimal
        | crate::prices::p01::PriceError::TooPrecise
        | crate::prices::p01::PriceError::DecimalTooLong
        | crate::prices::p01::PriceError::Overflow
        | crate::prices::p01::PriceError::InvalidCurrency
        | crate::prices::p01::PriceError::CurrencyMismatch
        | crate::prices::p01::PriceError::NegativeQuantity
        | crate::prices::p01::PriceError::InexactAmount
        | crate::prices::p01::PriceError::InvalidDate
        | crate::prices::p01::PriceError::InvalidTiers
        | crate::prices::p01::PriceError::RateDateMismatch => PriceRejection::InvalidPrice,
    }
}

fn production_identity(
    check_id: CheckId,
    subject: &Subject<'_>,
    interval: Interval,
    estimate: &Cur2UsageEstimate<'_, '_, '_, '_>,
) -> Result<(), PriceRejection> {
    if policy(check_id).kind != subject.kind || !valid_absolute_interval(policy(check_id), interval)
    {
        return Err(PriceRejection::InvalidPrice);
    }
    let observed = estimate.observed_actual();
    let normalized = observed.normalized();
    if normalized.usage_account() != Some(subject.account)
        || normalized.region() != subject.region
        || normalized.service() != price_service_for(check_id)
        || observed.resource_id() != Some(subject.resource_id)
    {
        return Err(PriceRejection::InvalidPrice);
    }
    let start = parse_utc(observed.usage_interval().start())
        .map_err(|_| PriceRejection::InvalidPrice)?
        .value();
    let end = parse_utc(observed.usage_interval().end())
        .map_err(|_| PriceRejection::InvalidPrice)?
        .value();
    if start != interval.start_ms || end != interval.end_ms {
        return Err(PriceRejection::InvalidPrice);
    }
    Ok(())
}

fn production_offer(
    check_id: CheckId,
    subject: &Subject<'_>,
    estimate: &Cur2UsageEstimate<'_, '_, '_, '_>,
) -> Result<(), PriceRejection> {
    let offer = estimate.offer_estimate();
    if offer.source().region().as_str() != subject.region {
        return Err(PriceRejection::InvalidPrice);
    }
    let mut service_dimensions = offer
        .selected()
        .offer()
        .dimensions()
        .iter()
        .filter(|(key, _)| key == "servicecode");
    if !matches!(
        service_dimensions.next(),
        Some((_, value)) if value.as_str() == price_service_for(check_id)
    ) || service_dimensions.next().is_some()
    {
        return Err(PriceRejection::InvalidPrice);
    }
    let indexed = offer.selected().rate();
    let Some(rate) = indexed.as_rate() else {
        return Err(PriceRejection::InvalidPrice);
    };
    if rate.amount().currency() != Currency::USD
        || offer.priced().amount().currency() != Currency::USD
        || rate.amount().scaled_units() < 0
        || offer.priced().amount().scaled_units() < 0
    {
        return Err(PriceRejection::InvalidPrice);
    }
    Ok(())
}

fn production_recomputed(
    estimate: &Cur2UsageEstimate<'_, '_, '_, '_>,
) -> Result<(UsageQuantity, i128), PriceRejection> {
    let observed = estimate.observed_actual();
    let offer = estimate.offer_estimate();
    let rate = offer
        .selected()
        .rate()
        .as_rate()
        .ok_or(PriceRejection::InvalidPrice)?;
    let quantity = UsageQuantity::new(Unit::Hours, observed.usage_amount()).map_err(rejection)?;
    let recomputed = price_quantity(rate, quantity).map_err(rejection)?;
    if recomputed != offer.priced() {
        return Err(PriceRejection::InvalidPrice);
    }
    Ok((quantity, recomputed.amount().scaled_units()))
}

fn production_effective(
    estimate: &Cur2UsageEstimate<'_, '_, '_, '_>,
) -> Result<(i64, Option<i64>), PriceRejection> {
    let effective = estimate
        .offer_estimate()
        .selected()
        .rate()
        .effective_interval();
    let start = price_instant_ms(effective.starts_at()).ok_or(PriceRejection::InvalidPrice)?;
    let end = match effective.ends_at() {
        Some(value) => Some(price_instant_ms(value).ok_or(PriceRejection::InvalidPrice)?),
        None => None,
    };
    Ok((start, end))
}

impl<'a> PriceEvidence<'a> {
    #[must_use]
    pub fn from_production(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        estimate: Cur2UsageEstimate<'_, '_, '_, '_>,
    ) -> Self {
        match Self::try_from_production(check_id, &subject, interval, &estimate) {
            Ok(bound) => Self::Bound(bound),
            Err(reason) => Self::Rejected(reason),
        }
    }

    fn try_from_production(
        check_id: CheckId,
        subject: &Subject<'a>,
        interval: Interval,
        estimate: &Cur2UsageEstimate<'_, '_, '_, '_>,
    ) -> Result<BoundPrice<'a>, PriceRejection> {
        production_identity(check_id, subject, interval, estimate)?;
        production_offer(check_id, subject, estimate)?;
        let (quantity, recomputed) = production_recomputed(estimate)?;
        let (effective_start_ms, effective_end_ms) = production_effective(estimate)?;
        let observed = estimate.observed_actual();
        let offer = estimate.offer_estimate();
        let rate = offer
            .selected()
            .rate()
            .as_rate()
            .ok_or(PriceRejection::InvalidPrice)?;
        let date = rate.rate_date();
        let bound = BoundPrice {
            check_id,
            kind: subject.kind,
            account: subject.account,
            region: subject.region,
            resource_id: subject.resource_id,
            interval,
            amount: recomputed,
            quantity_scaled: quantity.amount().scaled_units(),
            rate_scaled: rate.amount().scaled_units(),
            rate_date_key: i32::from(date.year())
                .saturating_mul(10_000)
                .saturating_add(i32::from(date.month()).saturating_mul(100))
                .saturating_add(i32::from(date.day())),
            effective_start_ms,
            effective_end_ms,
            source_sha256: *offer.source().source_sha256(),
            source_row: observed.row_number(),
            unit_valid: rate.unit() == Unit::Hours && quantity.unit() == Unit::Hours,
            amount_valid: true,
        };
        if !bound.unit_valid {
            return Err(PriceRejection::InvalidUnit);
        }
        if !bound.rate_covers(interval) {
            return Err(PriceRejection::InvalidPrice);
        }
        Ok(bound)
    }
}
