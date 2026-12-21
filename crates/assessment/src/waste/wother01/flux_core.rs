//! Pure window arithmetic shared by both idle resource classifiers.

use super::decision::{DAY_MS, NotAssessedReason};

#[cfg(inventory_verus)]
use super::spec;

pub const LOOKBACK_DAYS: u16 = 30;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures result == spec::window_end_spec(start, days))
)]
#[cfg_attr(
    flux,
    flux::sig(fn(start: i64[@start], days: u16[@days]) -> Result<
        i64[
            if days == 30 && start >= 0 && start % 86400000 == 0
                && start <= 9223372036854775807 - 2592000000
            {
                start + 2592000000
            } else {
                0
            }
        ],
        NotAssessedReason{code:
            if days != 30 {
                code == 0
            } else if !(start >= 0 && start % 86400000 == 0
                && start <= 9223372036854775807 - 2592000000)
            {
                code == 1
            } else {
                code == -1
            }
        }
    >[
        days == 30 && start >= 0 && start % 86400000 == 0
            && start <= 9223372036854775807 - 2592000000
    ]
))]
pub(super) fn window_end(start: i64, days: u16) -> Result<i64, NotAssessedReason> {
    if days != LOOKBACK_DAYS {
        return Err(NotAssessedReason::InvalidLookback);
    }
    if start < 0 || start % DAY_MS != 0 {
        return Err(NotAssessedReason::InvalidWindow);
    }
    let span = (days as i64)
        .checked_mul(DAY_MS)
        .ok_or(NotAssessedReason::InvalidWindow)?;
    start
        .checked_add(span)
        .ok_or(NotAssessedReason::InvalidWindow)
}
