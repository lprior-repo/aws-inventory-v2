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

impl<'a> PriceEvidence<'a> {
    #[must_use]
    pub fn from_production(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        estimate: Cur2UsageEstimate<'_, '_, '_, '_>,
    ) -> Self {
        let rejected = |reason| Self::Rejected(reason);
        if policy(check_id).kind != subject.kind
            || !valid_absolute_interval(policy(check_id), interval)
        {
            return rejected(PriceRejection::InvalidPrice);
        }
        let observed = estimate.observed_actual();
        let normalized = observed.normalized();
        if normalized.usage_account() != Some(subject.account)
            || normalized.region() != subject.region
            || normalized.service() != price_service_for(check_id)
            || observed.resource_id() != Some(subject.resource_id)
        {
            return rejected(PriceRejection::InvalidPrice);
        }
        let start = match parse_utc(observed.usage_interval().start()) {
            Ok(value) => value.value(),
            Err(_) => return rejected(PriceRejection::InvalidPrice),
        };
        let end = match parse_utc(observed.usage_interval().end()) {
            Ok(value) => value.value(),
            Err(_) => return rejected(PriceRejection::InvalidPrice),
        };
        if start != interval.start_ms || end != interval.end_ms {
            return rejected(PriceRejection::InvalidPrice);
        }
        let offer = estimate.offer_estimate();
        if offer.source().region().as_str() != subject.region {
            return rejected(PriceRejection::InvalidPrice);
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
            return rejected(PriceRejection::InvalidPrice);
        }
        let indexed = offer.selected().rate();
        let Some(rate) = indexed.as_rate() else {
            return rejected(PriceRejection::InvalidPrice);
        };
        if rate.amount().currency() != Currency::USD
            || offer.priced().amount().currency() != Currency::USD
            || rate.amount().scaled_units() < 0
            || offer.priced().amount().scaled_units() < 0
        {
            return rejected(PriceRejection::InvalidPrice);
        }
        let quantity = match UsageQuantity::new(Unit::Hours, observed.usage_amount()) {
            Ok(value) => value,
            Err(error) => return rejected(rejection(error)),
        };
        let recomputed = match price_quantity(rate, quantity) {
            Ok(value) => value,
            Err(error) => return rejected(rejection(error)),
        };
        if recomputed != offer.priced() {
            return rejected(PriceRejection::InvalidPrice);
        }
        let effective = indexed.effective_interval();
        let Some(effective_start_ms) = price_instant_ms(effective.starts_at()) else {
            return rejected(PriceRejection::InvalidPrice);
        };
        let effective_end_ms = match effective.ends_at() {
            Some(value) => match price_instant_ms(value) {
                Some(present_value) => Some(present_value),
                None => return rejected(PriceRejection::InvalidPrice),
            },
            None => None,
        };
        let date = rate.rate_date();
        let bound = BoundPrice {
            check_id,
            kind: subject.kind,
            account: subject.account,
            region: subject.region,
            resource_id: subject.resource_id,
            interval,
            amount: recomputed.amount().scaled_units(),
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
            return rejected(PriceRejection::InvalidUnit);
        }
        if !bound.rate_covers(interval) {
            return rejected(PriceRejection::InvalidPrice);
        }
        Self::Bound(bound)
    }
}
