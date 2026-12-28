#[cfg(inventory_verus)]
use super::micros::truncated_micros_spec;
use super::micros::{meets_threshold, truncated_micros};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub struct HourlyRate(i128);

#[cfg_attr(inventory_verus, verus_verify)]
pub struct SavingsThreshold(pub i128);

#[cfg_attr(inventory_verus, verus_verify)]
pub struct SavingsDelta(pub i128);

#[cfg_attr(inventory_verus, verus_verify)]
pub struct MoneyMicros(i128);

#[cfg(inventory_verus)]
verus! {
impl HourlyRate {
    pub closed spec fn scaled(self) -> i128 { self.0 }
}

impl MoneyMicros {
    pub closed spec fn amount(self) -> i128 { self.0 }
}
}

#[cfg_attr(inventory_verus, verus_verify)]
impl HourlyRate {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match result {
            Some(rate) => raw == Some(rate.scaled()) && rate.scaled() >= 0,
            None => match raw { Some(r) => r < 0, None => true },
        },
    ))]
    pub fn resolve(raw: Option<i128>) -> Option<Self> {
        match raw {
            Some(rate) if rate >= 0 => Some(Self(rate)),
            _ => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == match hours_delta.checked_mul(self.scaled()) {
            Some(raw) => Some(SavingsDelta(truncated_micros_spec(raw as int) as i128)),
            None => None,
        },
    ))]
    pub fn savings(self, hours_delta: i128) -> Option<SavingsDelta> {
        let raw = hours_delta.checked_mul(self.0)?;
        Some(SavingsDelta(truncated_micros(raw)))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl SavingsDelta {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match result {
            Some(money) => money.amount() == self.0 && self.0 > 0 && self.0 >= threshold.0,
            None => self.0 <= 0 || self.0 < threshold.0,
        },
    ))]
    pub fn priced(self, threshold: SavingsThreshold) -> Option<MoneyMicros> {
        if meets_threshold(self.0, threshold.0) {
            Some(MoneyMicros(self.0))
        } else {
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl MoneyMicros {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.amount()))]
    pub fn get(self) -> i128 {
        self.0
    }
}

#[cfg(not(inventory_verus))]
pub(super) struct UsageHours(i128);

#[cfg(not(inventory_verus))]
impl UsageHours {
    pub(super) fn new(hours: i128) -> Option<Self> {
        (hours >= 0).then_some(Self(hours))
    }

    pub(super) fn scaled(self) -> Option<i128> {
        self.0.checked_mul(10_000_000_000)
    }
}
