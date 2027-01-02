#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::NotAssessedReason;

pub const LOOKBACK_DAYS: u16 = 30;
const DAY_MS: i64 = 86_400_000;

pub(crate) fn window_end(start_ms: i64, lookback_days: u16) -> Result<i64, NotAssessedReason> {
    if lookback_days != LOOKBACK_DAYS {
        return Err(NotAssessedReason::InvalidLookback);
    }
    if start_ms < 0 || start_ms % DAY_MS != 0 {
        return Err(NotAssessedReason::InvalidWindow);
    }
    let duration = i64::from(lookback_days)
        .checked_mul(DAY_MS)
        .ok_or(NotAssessedReason::InvalidWindow)?;
    start_ms
        .checked_add(duration)
        .ok_or(NotAssessedReason::InvalidWindow)
}
