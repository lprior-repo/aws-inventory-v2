use super::{
    DecimalScaled, MONEY_SCALE, Money, PriceDate, PriceError, Rate, Unit, UsageQuantity,
    price_quantity,
};
use std::num::{NonZeroI128, NonZeroU64};

const SCALE: i128 = 10_i128.pow(MONEY_SCALE);
const MAX_TIERS: usize = 250_000;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RateTier {
    rate: Rate,
    start: DecimalScaled,
    end: Option<NonZeroI128>,
    per: NonZeroU64,
}

impl RateTier {
    pub fn new(
        rate: Rate,
        start: u64,
        end: Option<u64>,
        per: NonZeroU64,
    ) -> Result<Self, PriceError> {
        let whole = |value: u64| {
            i128::from(value)
                .checked_mul(SCALE)
                .map(DecimalScaled::from_scaled)
                .ok_or(PriceError::Overflow)
        };
        Self::from_scaled(rate, whole(start)?, end.map(whole).transpose()?, per)
    }

    pub fn from_scaled(
        rate: Rate,
        start: DecimalScaled,
        end: Option<DecimalScaled>,
        per: NonZeroU64,
    ) -> Result<Self, PriceError> {
        if start.scaled_units() < 0
            || end.is_some_and(|limit| limit.scaled_units() <= start.scaled_units())
        {
            return Err(PriceError::InvalidTiers);
        }
        Ok(Self {
            rate,
            start,
            end: end.and_then(|limit| NonZeroI128::new(limit.scaled_units())),
            per,
        })
    }

    pub const fn unit(&self) -> Unit {
        self.rate.unit()
    }
    pub const fn rate_date(&self) -> PriceDate {
        self.rate.rate_date()
    }
    pub const fn quote(&self) -> (Money, NonZeroU64) {
        (self.rate.amount(), self.per)
    }
    pub const fn start(&self) -> DecimalScaled {
        self.start
    }
    pub const fn end(&self) -> Option<DecimalScaled> {
        match self.end {
            Some(limit) => Some(DecimalScaled::from_scaled(limit.get())),
            None => None,
        }
    }

    fn charge(&self, units: i128) -> Result<Money, PriceError> {
        let denominator = i128::from(self.per.get());
        let shared = common_factor(denominator, units)?;
        let divisor = denominator
            .checked_div(shared)
            .ok_or(PriceError::Overflow)?;
        let numerator = self.rate.amount().scaled_units();
        if numerator.checked_rem(divisor) != Some(0) {
            return Err(PriceError::InexactAmount);
        }
        let amount = numerator.checked_div(divisor).ok_or(PriceError::Overflow)?;
        let reduced = units.checked_div(shared).ok_or(PriceError::Overflow)?;
        let rate = Rate::new(
            Money::new(amount, self.rate.amount().currency()),
            self.rate.unit(),
            self.rate.rate_date(),
        );
        let quantity = UsageQuantity::new(rate.unit(), DecimalScaled::from_scaled(reduced))?;
        price_quantity(rate, quantity).map(|price| price.amount())
    }
}

fn common_factor(mut a: i128, mut b: i128) -> Result<i128, PriceError> {
    while b > 0 {
        (a, b) = (b, a.checked_rem(b).ok_or(PriceError::Overflow)?);
    }
    Ok(a)
}

#[derive(Debug, Eq, PartialEq)]
pub struct TierCharge<'a> {
    amount: Money,
    unit: Unit,
    rate_date: PriceDate,
    tiers: &'a [RateTier],
}

impl<'a> TierCharge<'a> {
    pub const fn unit(&self) -> Unit {
        self.unit
    }
    pub const fn amount(&self) -> Money {
        self.amount
    }
    pub const fn rate_date(&self) -> PriceDate {
        self.rate_date
    }
    pub const fn tiers(&self) -> &'a [RateTier] {
        self.tiers
    }
}

pub fn price_tiers(
    tiers: &[RateTier],
    quantity: UsageQuantity,
) -> Result<TierCharge<'_>, PriceError> {
    if tiers.len() > MAX_TIERS {
        return Err(PriceError::InvalidTiers);
    }
    let first = tiers.first().ok_or(PriceError::InvalidTiers)?.rate;
    let usage = quantity.amount().scaled_units();
    let mut amount = Money::new(0, first.amount().currency());
    let mut next = Some(DecimalScaled::from_scaled(0));
    let mut consumed = 0;
    for tier in tiers {
        if next != Some(tier.start) {
            return Err(PriceError::InvalidTiers);
        }
        if tier.rate.unit() != quantity.unit() {
            return Err(PriceError::UnitMismatch);
        }
        if tier.rate.rate_date() != first.rate_date() {
            return Err(PriceError::RateDateMismatch);
        }
        if tier.rate.amount().currency() != amount.currency() {
            return Err(PriceError::CurrencyMismatch);
        }
        next = tier.end();
        if consumed < usage {
            let upper = next.map_or(usage, |end| end.scaled_units().min(usage));
            let units = upper
                .checked_sub(consumed)
                .ok_or(PriceError::InvalidTiers)?;
            amount = amount.checked_add(tier.charge(units)?)?;
            consumed = upper;
        }
    }
    if consumed != usage {
        return Err(PriceError::InvalidTiers);
    }
    Ok(TierCharge {
        amount,
        unit: quantity.unit(),
        rate_date: first.rate_date(),
        tiers,
    })
}

#[cfg(kani)]
mod proofs {
    use super::*;
    use crate::prices::p01::Currency;

    fn probe(case: u8) -> Result<(Money, Unit, PriceDate), PriceError> {
        let date = PriceDate::new(2026, 1, 31)?;
        let unit = if case == 4 {
            Unit::Hours
        } else {
            Unit::Requests
        };
        let scaled = DecimalScaled::from_scaled;
        let tier = |ticks, start, end: Option<i128>, per| {
            RateTier::from_scaled(
                Rate::new(Money::new(ticks, Currency::EUR), unit, date),
                scaled(start),
                end.map(scaled),
                NonZeroU64::new(per).ok_or(PriceError::InvalidTiers)?,
            )
        };
        let price = |tiers: &[RateTier], usage| {
            let quantity = UsageQuantity::new(unit, scaled(usage))?;
            price_tiers(tiers, quantity)
                .map(|charge| (charge.amount(), charge.unit(), charge.rate_date()))
        };
        if case == 7 || case == 8 {
            let (limit, tick) = if case == 7 {
                (i128::MAX, 1)
            } else {
                (i128::MIN, -1)
            };
            return price(
                &[
                    tier(limit, 0, Some(SCALE), 1)?,
                    tier(tick, SCALE, Some(2 * SCALE), 1)?,
                    tier(-tick, 2 * SCALE, None, 1)?,
                ],
                3 * SCALE,
            );
        }
        let half = SCALE / 2;
        let start = match case {
            5 => -1,
            6 => half,
            _ => 0,
        };
        let usage = match case {
            0 => SCALE / 4,
            1 => half,
            2 => 3 * SCALE / 4,
            4 => 5 * SCALE / 4,
            _ => SCALE,
        };
        let first = tier(12, start, Some(half), 3);
        if matches!(case, 5 | 6) {
            assert_eq!(first, Err(PriceError::InvalidTiers));
            kani::cover!(case == 5 && first == Err(PriceError::InvalidTiers));
            kani::cover!(case == 6 && first == Err(PriceError::InvalidTiers));
        }
        price(&[first?, tier(-8, half, None, 2)?], usage)
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn scaled_cutoff_and_accumulated_overflow_reach_public_charge() {
        let case: u8 = kani::any();
        let result = probe(case);
        match case {
            5 | 6 => assert_eq!(result, Err(PriceError::InvalidTiers)),
            7 | 8 => assert_eq!(result, Err(PriceError::Overflow)),
            _ => {
                let ticks = match case {
                    0 | 2 => 1,
                    1 => 2,
                    4 => -1,
                    _ => 0,
                };
                let unit = if case == 4 {
                    Unit::Hours
                } else {
                    Unit::Requests
                };
                assert!(result.is_ok());
                assert_eq!(
                    result,
                    PriceDate::new(2026, 1, 31).map(|date| (
                        Money::new(ticks, Currency::EUR),
                        unit,
                        date
                    ))
                );
            }
        }
        kani::cover!(case == 0 && result.is_ok());
        kani::cover!(case == 1 && result.is_ok());
        kani::cover!(case == 2 && result.is_ok());
        kani::cover!(case == 3 && result.is_ok());
        kani::cover!(case == 4 && result.is_ok());
        kani::cover!(case == 5 && result == Err(PriceError::InvalidTiers));
        kani::cover!(case == 6 && result == Err(PriceError::InvalidTiers));
        kani::cover!(case == 7 && result == Err(PriceError::Overflow));
        kani::cover!(case == 8 && result == Err(PriceError::Overflow));
    }
}
