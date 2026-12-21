//! Pure decision kernels shared by WS301 production and Flux contracts.

pub const BYTES_PER_GIB: i128 = 1_073_741_824;
const BYTES_PER_GIB_INT: i128 = 1_073_741_824;

#[cfg_attr(flux, flux::sig(fn(bytes: i128{bytes >= 0}) -> i128{v: v == bytes / 1073741824 && v >= 0 && bytes - v * 1073741824 < 1073741824}))]
pub fn size_gib(bytes: i128) -> i128 {
    bytes / BYTES_PER_GIB_INT
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(bytes: i128{bytes >= 0}, rate: i128{rate >= 0}) -> Option<i128{v: v == (bytes / 1073741824) * rate}>[
    i128::MIN <= (bytes / 1073741824) * rate
        && (bytes / 1073741824) * rate <= i128::MAX
]))]
pub fn monthly_delta(bytes: i128, rate: i128) -> Option<i128> {
    size_gib(bytes).checked_mul(rate)
}

#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold]))]
pub fn threshold_met(delta: i128, threshold: i128) -> bool {
    delta > 0 && delta >= threshold
}

/// Encode the first failing evidence gate in the same order as WS301 assessment:
/// 0 ready; 1 invalid quantities; 2 zero bytes; 3 missing storage class;
/// 4 non-standard storage; 5 invalid rate; 6 missing age;
/// 7 age below lookback; 8 missing rate.
#[cfg_attr(flux, flux::sig(fn(bytes: i128, storage: i128{0 <= storage && storage <= 2}, age_present: bool, age: i128, lookback: i128, rate_present: bool, rate: i128) -> u8{v: ((bytes < 0 || (age_present && age < 0)) && v == 1) || (bytes >= 0 && !(age_present && age < 0) && bytes == 0 && v == 2) || (bytes > 0 && !(age_present && age < 0) && storage == 0 && v == 3) || (bytes > 0 && !(age_present && age < 0) && storage == 1 && v == 4) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate < 0 && v == 5) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && !age_present && v == 6) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && age_present && age < lookback && v == 7) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && age_present && age >= lookback && !rate_present && v == 8) || (bytes > 0 && !(age_present && age < 0) && storage == 2 && rate >= 0 && age_present && age >= lookback && rate_present && v == 0)}))]
pub fn abandoned_gate(
    bytes: i128,
    storage: i128,
    age_present: bool,
    age: i128,
    lookback: i128,
    rate_present: bool,
    rate: i128,
) -> u8 {
    if bytes < 0 || (age_present && age < 0) {
        1
    } else if bytes == 0 {
        2
    } else if storage == 0 {
        3
    } else if storage == 1 {
        4
    } else if rate < 0 {
        5
    } else if !age_present {
        6
    } else if age < lookback {
        7
    } else if !rate_present {
        8
    } else {
        0
    }
}

/// Observed abort-rule code: 0 unknown, 1 present, 2 absent.
#[cfg_attr(flux, flux::sig(fn(observation: i128{0 <= observation && observation <= 2}) -> u8[v: (observation == 0 && v == 1) || (observation == 1 && v == 0) || (observation == 2 && v == 2)]))]
pub fn policy_gap_outcome(observation: i128) -> u8 {
    match observation {
        0 => 1,
        1 => 0,
        2 => 2,
        _ => 3,
    }
}
