use std::num::NonZeroU64;

use inventory_assessment::prices::p01::tiers::{RateTier, price_tiers};
use inventory_assessment::prices::p01::{
    Currency, DecimalScaled, Money, PriceDate, PriceError, Rate, Unit, UsageQuantity,
};

pub fn progressive_101_gb() -> Result<([RateTier; 2], UsageQuantity, PriceDate), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let first = RateTier::new(
        Rate::new(
            Money::new(10_000_000_000, Currency::USD),
            Unit::GBMonth,
            date,
        ),
        0,
        Some(100),
        NonZeroU64::MIN,
    )?;
    let second = RateTier::new(
        Rate::new(
            Money::new(20_000_000_000, Currency::USD),
            Unit::GBMonth,
            date,
        ),
        100,
        None,
        NonZeroU64::MIN,
    )?;
    let quantity =
        UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(1_010_000_000_000))?;
    Ok(([first, second], quantity, date))
}

pub fn million_requests_for_small_exact_rate()
-> Result<(RateTier, UsageQuantity, PriceDate), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let per_million = NonZeroU64::new(1_000_000).ok_or(PriceError::Overflow)?;
    let tier = RateTier::new(
        Rate::new(Money::new(100_000, Currency::USD), Unit::Requests, date),
        0,
        None,
        per_million,
    )?;
    let quantity = UsageQuantity::new(
        Unit::Requests,
        DecimalScaled::from_scaled(10_000_000_000_000_000),
    )?;
    Ok((tier, quantity, date))
}

fn quantity(unit: Unit, whole_units: i128) -> Result<UsageQuantity, PriceError> {
    let scaled = whole_units
        .checked_mul(10_000_000_000)
        .ok_or(PriceError::Overflow)?;
    UsageQuantity::new(unit, DecimalScaled::from_scaled(scaled))
}

fn tier(
    amount: i128,
    currency: Currency,
    unit: Unit,
    date: PriceDate,
    start: u64,
    end: Option<u64>,
) -> Result<RateTier, PriceError> {
    RateTier::new(
        Rate::new(Money::new(amount, currency), unit, date),
        start,
        end,
        NonZeroU64::MIN,
    )
}

#[test]
fn progressive_tiers_price_101_gb_across_the_100_gb_boundary() -> Result<(), PriceError> {
    let (tiers, usage, date) = progressive_101_gb()?;
    let charge = price_tiers(&tiers, usage)?;

    assert_eq!(
        charge.amount(),
        Money::new(1_020_000_000_000, Currency::USD)
    );
    assert_eq!(charge.unit(), Unit::GBMonth);
    assert_eq!(charge.rate_date(), date);
    assert_eq!(charge.tiers(), tiers.as_slice());
    Ok(())
}

#[test]
fn a_million_requests_keeps_a_small_exact_rate_denominator() -> Result<(), PriceError> {
    let (tier, usage, date) = million_requests_for_small_exact_rate()?;
    let tiers = [tier];
    let charge = price_tiers(&tiers, usage)?;

    assert_eq!(
        tier.quote(),
        (
            Money::new(100_000, Currency::USD),
            NonZeroU64::new(1_000_000).ok_or(PriceError::InvalidTiers)?
        )
    );
    assert_eq!(
        price_tiers(charge.tiers(), quantity(Unit::Requests, 1)?),
        Err(PriceError::InexactAmount),
    );
    assert_eq!(charge.amount(), Money::new(100_000, Currency::USD));
    assert_eq!(charge.rate_date(), date);
    assert_eq!(charge.tiers(), tiers.as_slice());
    Ok(())
}

#[test]
fn inexact_subminor_tier_charge_is_rejected_and_zero_usage_is_exact() -> Result<(), PriceError> {
    let (tier, _, date) = million_requests_for_small_exact_rate()?;
    let tiers = [tier];
    let one_request = quantity(Unit::Requests, 1)?;
    assert_eq!(
        price_tiers(&tiers, one_request).map(|charge| charge.amount()),
        Err(PriceError::InexactAmount),
    );

    let zero = UsageQuantity::new(Unit::Requests, DecimalScaled::from_scaled(0))?;
    let charge = price_tiers(&tiers, zero)?;
    assert_eq!(charge.amount(), Money::new(0, Currency::USD));
    assert_eq!(charge.rate_date(), date);
    Ok(())
}

#[test]
fn fractional_usage_crosses_a_breakpoint_without_losing_the_credit() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let per_three = NonZeroU64::new(3).ok_or(PriceError::InvalidTiers)?;
    let per_two = NonZeroU64::new(2).ok_or(PriceError::InvalidTiers)?;
    let rate = |ticks| Rate::new(Money::new(ticks, Currency::EUR), Unit::Requests, date);
    let tiers = [
        RateTier::new(rate(9), 0, Some(1), per_three)?,
        RateTier::new(rate(-8), 1, None, per_two)?,
    ];
    let price = |scaled| {
        let usage = UsageQuantity::new(Unit::Requests, DecimalScaled::from_scaled(scaled))?;
        price_tiers(&tiers, usage).map(|charge| charge.amount())
    };
    for (scaled, ticks) in [
        (10_000_000_000, 3),
        (12_500_000_000, 2),
        (15_000_000_000, 1),
        (17_500_000_000, 0),
        (20_000_000_000, -1),
    ] {
        assert_eq!(price(scaled), Ok(Money::new(ticks, Currency::EUR)));
    }
    assert_eq!(price(10_000_000_001), Err(PriceError::InexactAmount));
    assert_eq!(price(15_000_000_000), Ok(Money::new(1, Currency::EUR)));
    Ok(())
}

#[test]
fn fractional_cutoff_keeps_the_billed_range_and_denominator() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let rate = |ticks| Rate::new(Money::new(ticks, Currency::EUR), Unit::Requests, date);
    let half = DecimalScaled::parse("0.5")?;
    let zero = DecimalScaled::from_scaled(0);
    let three = NonZeroU64::new(3).ok_or(PriceError::InvalidTiers)?;
    let two = NonZeroU64::new(2).ok_or(PriceError::InvalidTiers)?;
    let tiers = [
        RateTier::from_scaled(rate(12), zero, Some(half), three)?,
        RateTier::from_scaled(rate(-8), half, None, two)?,
    ];
    for (usage, expected) in [("0.25", 1), ("0.5", 2), ("0.75", 1), ("1", 0), ("1.25", -1)] {
        let parsed_usage = UsageQuantity::new(Unit::Requests, DecimalScaled::parse(usage)?)?;
        let charge = price_tiers(&tiers, parsed_usage)?;
        assert_eq!(charge.amount(), Money::new(expected, Currency::EUR));
        assert_eq!(charge.unit(), Unit::Requests);
        assert_eq!(charge.rate_date(), date);
        assert_eq!(
            charge.tiers().first().map(RateTier::quote),
            Some((Money::new(12, Currency::EUR), three))
        );
        assert_eq!(
            charge.tiers().last().map(RateTier::quote),
            Some((Money::new(-8, Currency::EUR), two))
        );
        assert_eq!(charge.tiers().first().and_then(RateTier::end), Some(half));
        assert_eq!(charge.tiers().last().map(RateTier::start), Some(half));
    }
    assert_eq!(
        RateTier::from_scaled(rate(12), DecimalScaled::from_scaled(-1), Some(half), three),
        Err(PriceError::InvalidTiers),
    );
    assert_eq!(
        RateTier::from_scaled(rate(12), half, Some(half), three),
        Err(PriceError::InvalidTiers)
    );
    Ok(())
}

#[test]
fn single_tick_offset_survives_both_sides_of_a_fractional_cutoff() -> Result<(), PriceError> {
    let date = PriceDate::new(2024, 2, 29)?;
    let split = DecimalScaled::parse("0.5000000001")?;
    let zero = DecimalScaled::from_scaled(0);
    for unit in [Unit::Hours, Unit::Requests] {
        let rate = |ticks| Rate::new(Money::new(ticks, Currency::EUR), unit, date);
        let three = NonZeroU64::new(3).ok_or(PriceError::InvalidTiers)?;
        let two = NonZeroU64::new(2).ok_or(PriceError::InvalidTiers)?;
        let first = RateTier::from_scaled(rate(30_000_000_000), zero, Some(split), three)?;
        let last = RateTier::from_scaled(rate(-20_000_000_000), split, None, two)?;
        let usage = quantity(unit, 1)?;
        let tiers = [first, last];
        let charge = price_tiers(&tiers, usage)?;
        assert_eq!(charge.amount(), Money::new(2, Currency::EUR));
        assert_eq!((charge.unit(), charge.rate_date()), (unit, date));
        let [billed_first, billed_last] = charge.tiers() else {
            return Err(PriceError::InvalidTiers);
        };
        assert_eq!(
            (billed_first.start(), billed_first.end()),
            (zero, Some(split))
        );
        assert_eq!((billed_last.start(), billed_last.end()), (split, None));
        assert_eq!(
            billed_first.quote(),
            (Money::new(30_000_000_000, Currency::EUR), three)
        );
        assert_eq!(
            billed_last.quote(),
            (Money::new(-20_000_000_000, Currency::EUR), two)
        );
        assert_eq!(
            (billed_first.unit(), billed_first.rate_date()),
            (unit, date)
        );
        assert_eq!((billed_last.unit(), billed_last.rate_date()), (unit, date));
        assert_eq!(
            price_tiers(&[last, first], usage),
            Err(PriceError::InvalidTiers)
        );
    }
    Ok(())
}

#[test]
fn two_half_tick_tiers_cannot_mask_individually_inexact_charges() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let rate = Rate::new(Money::new(1, Currency::USD), Unit::Requests, date);
    let per = NonZeroU64::new(2).ok_or(PriceError::InvalidTiers)?;
    let two = quantity(Unit::Requests, 2)?;
    let whole = [RateTier::new(rate, 0, None, per)?];
    let split = [
        RateTier::new(rate, 0, Some(1), per)?,
        RateTier::new(rate, 1, None, per)?,
    ];
    assert_eq!(price_tiers(&whole, two)?.amount(), rate.amount());
    assert_eq!(price_tiers(&split, two), Err(PriceError::InexactAmount));
    Ok(())
}

#[test]
fn a_finite_schedule_can_end_at_the_requested_quantity() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let tiers = [tier(
        10_000_000_000,
        Currency::USD,
        Unit::GBMonth,
        date,
        0,
        Some(100),
    )?];
    let usage = quantity(Unit::GBMonth, 100)?;
    let charge = price_tiers(&tiers, usage)?;

    assert_eq!(
        charge.amount(),
        Money::new(1_000_000_000_000, Currency::USD)
    );
    assert_eq!(charge.rate_date(), date);
    Ok(())
}

#[test]
fn last_admitted_tier_is_billed_and_one_more_rejects_the_whole_schedule() -> Result<(), PriceError>
{
    let date = PriceDate::new(2026, 1, 31)?;
    let unit = Unit::Requests;
    let mut tiers = Vec::with_capacity(250_001);
    for start in 0..250_000 {
        tiers.push(tier(1, Currency::USD, unit, date, start, Some(start + 1))?);
    }
    let usage = quantity(unit, 250_000)?;
    let amount = price_tiers(&tiers, usage)?.amount();
    assert_eq!(amount, Money::new(250_000, Currency::USD));
    tiers.push(tier(1, Currency::USD, unit, date, 250_000, None)?);
    assert_eq!(price_tiers(&tiers, usage), Err(PriceError::InvalidTiers));
    Ok(())
}

#[test]
fn invalid_tier_ranges_are_rejected() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let rate = Rate::new(
        Money::new(10_000_000_000, Currency::USD),
        Unit::GBMonth,
        date,
    );

    assert!(RateTier::new(rate, 0, Some(0), NonZeroU64::MIN).is_err());
    assert!(RateTier::new(rate, 10, Some(10), NonZeroU64::MIN).is_err());
    assert!(RateTier::new(rate, 10, Some(9), NonZeroU64::MIN).is_err());
    Ok(())
}

#[test]
fn gaps_overlaps_uncovered_tails_and_nonzero_starts_are_rejected() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let first_half = tier(
        10_000_000_000,
        Currency::USD,
        Unit::GBMonth,
        date,
        0,
        Some(50),
    )?;
    let gap_tail = tier(20_000_000_000, Currency::USD, Unit::GBMonth, date, 51, None)?;
    let gap = [first_half, gap_tail];
    assert!(price_tiers(&gap, quantity(Unit::GBMonth, 60)?).is_err());

    let overlap_first = tier(
        10_000_000_000,
        Currency::USD,
        Unit::GBMonth,
        date,
        0,
        Some(60),
    )?;
    let overlap_second = tier(20_000_000_000, Currency::USD, Unit::GBMonth, date, 50, None)?;
    let overlap = [overlap_first, overlap_second];
    assert!(price_tiers(&overlap, quantity(Unit::GBMonth, 60)?).is_err());

    let finite = [first_half];
    assert!(price_tiers(&finite, quantity(Unit::GBMonth, 51)?).is_err());

    let nonzero_start = [tier(
        10_000_000_000,
        Currency::USD,
        Unit::GBMonth,
        date,
        1,
        None,
    )?];
    assert!(price_tiers(&nonzero_start, quantity(Unit::GBMonth, 1)?).is_err());
    assert!(price_tiers(&[], quantity(Unit::GBMonth, 1)?).is_err());
    Ok(())
}

#[test]
fn mixed_currency_unit_or_rate_date_tiers_are_rejected() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let other_date = PriceDate::new(2026, 2, 1)?;
    let first = tier(
        10_000_000_000,
        Currency::USD,
        Unit::GBMonth,
        date,
        0,
        Some(50),
    )?;
    let within_first = quantity(Unit::GBMonth, 1)?;
    let quantity = quantity(Unit::GBMonth, 60)?;

    let currency_mismatch = [
        first,
        tier(20_000_000_000, Currency::EUR, Unit::GBMonth, date, 50, None)?,
    ];
    assert_eq!(
        price_tiers(&currency_mismatch, quantity),
        Err(PriceError::CurrencyMismatch)
    );
    assert_eq!(
        price_tiers(&currency_mismatch, within_first),
        Err(PriceError::CurrencyMismatch)
    );

    let unit_mismatch = [
        first,
        tier(
            20_000_000_000,
            Currency::USD,
            Unit::Requests,
            date,
            50,
            None,
        )?,
    ];
    assert_eq!(
        price_tiers(&unit_mismatch, quantity),
        Err(PriceError::UnitMismatch)
    );

    let date_mismatch = [
        first,
        tier(
            20_000_000_000,
            Currency::USD,
            Unit::GBMonth,
            other_date,
            50,
            None,
        )?,
    ];
    assert_eq!(
        price_tiers(&date_mismatch, quantity),
        Err(PriceError::RateDateMismatch)
    );
    Ok(())
}

#[test]
fn tier_accumulation_checks_both_signed_limits_and_recovers() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let two = quantity(Unit::Hours, 2)?;
    let price = |first, second| {
        let tiers = [
            tier(first, Currency::USD, Unit::Hours, date, 0, Some(1))?,
            tier(second, Currency::USD, Unit::Hours, date, 1, None)?,
        ];
        price_tiers(&tiers, two).map(|charge| charge.amount())
    };
    for (boundary, extra) in [(i128::MAX, 1), (i128::MIN, -1)] {
        let offset = Ok(Money::new(-1, Currency::USD));
        assert_eq!(price(i128::MAX, i128::MIN), offset);
        assert_eq!(price(boundary, extra), Err(PriceError::Overflow));
        let compensating = [
            tier(boundary, Currency::USD, Unit::Hours, date, 0, Some(1))?,
            tier(extra, Currency::USD, Unit::Hours, date, 1, Some(2))?,
            tier(-extra, Currency::USD, Unit::Hours, date, 2, None)?,
        ];
        assert_eq!(
            price_tiers(&compensating, quantity(Unit::Hours, 3)?),
            Err(PriceError::Overflow)
        );
        assert_eq!(price(i128::MAX, i128::MIN), offset);
    }
    Ok(())
}

#[test]
fn signed_i128_boundaries_overflow_without_poisoning_repeated_pricing() -> Result<(), PriceError> {
    let date = PriceDate::new(2026, 1, 31)?;
    let one = quantity(Unit::Hours, 1)?;
    let two = quantity(Unit::Hours, 2)?;

    for (amount, expected) in [(i128::MAX, i128::MAX), (i128::MIN, i128::MIN)] {
        let tiers = [tier(amount, Currency::USD, Unit::Hours, date, 0, None)?];
        let first = price_tiers(&tiers, one)?;
        assert_eq!(first.amount(), Money::new(expected, Currency::USD));
        let repeated = price_tiers(&tiers, one)?;
        assert_eq!(repeated.amount(), Money::new(expected, Currency::USD));
        assert_eq!(
            price_tiers(&tiers, two).map(|charge| charge.amount()),
            Err(PriceError::Overflow),
        );
        let recovered = price_tiers(&tiers, one)?;
        assert_eq!(recovered.amount(), Money::new(expected, Currency::USD));
        assert_eq!(recovered.rate_date(), date);
    }
    Ok(())
}
