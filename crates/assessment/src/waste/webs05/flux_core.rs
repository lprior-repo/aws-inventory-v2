#[cfg_attr(flux, flux::sig(fn() -> i128[30]))]
pub const fn stopped_threshold_days() -> i128 {
    30
}

#[cfg_attr(flux, flux::sig(fn() -> i128[14]))]
pub const fn unclaimed_threshold_days() -> i128 {
    14
}

#[cfg_attr(flux, flux::sig(fn() -> i128[90]))]
pub const fn stopped_lookback_days() -> i128 {
    90
}

#[cfg_attr(flux, flux::sig(fn() -> i128[30]))]
pub const fn unclaimed_lookback_days() -> i128 {
    30
}

/// Signal decision codes are consumed directly by the production adapter:
/// 0 admitted, 1 missing instance, 2 missing claim, 3 active counterexample.
#[cfg_attr(flux, flux::sig(fn(
    check: i32{check == 0 || check == 1},
    instance: i32{instance == -1 || instance == 0 || instance == 1},
    claim: i32{claim == -1 || claim == 0 || claim == 1}
) -> i32[
    if check == 0 {
        if instance == -1 { 1 } else if instance == 0 { 3 } else { 0 }
    } else {
        if claim == -1 { 2 } else if claim == 0 { 3 } else { 0 }
    }
]))]
pub fn signal_decision(check: i32, instance: i32, claim: i32) -> i32 {
    if check == 0 {
        if instance == -1 {
            1
        } else if instance == 0 {
            3
        } else {
            0
        }
    } else if claim == -1 {
        2
    } else if claim == 0 {
        3
    } else {
        0
    }
}

/// Interval validation and lookback decision shared by the production gates.
/// Codes: 0 admitted; 1 missing window; 2 missing observations; 3 invalid;
/// 4 inconsistent; 5 short lookback.
#[cfg_attr(flux, flux::sig(fn(
    window_present: bool,
    window: i128,
    observed_present: bool,
    observed: i128,
    lookback: i128
) -> i32[
    if !window_present { 1 }
    else if !observed_present { 2 }
    else if window < 0 || observed < 0 { 3 }
    else if observed > window { 4 }
    else if window < lookback { 5 }
    else { 0 }
]))]
pub fn interval_decision(
    window_present: bool,
    window: i128,
    observed_present: bool,
    observed: i128,
    lookback: i128,
) -> i32 {
    if !window_present {
        1
    } else if !observed_present {
        2
    } else if window < 0 || observed < 0 {
        3
    } else if observed > window {
        4
    } else if window < lookback {
        5
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(present: bool, complete: bool) -> i32[if !present { 1 } else if !complete { 2 } else { 0 }]))]
pub fn scope_decision(present: bool, complete: bool) -> i32 {
    if !present {
        1
    } else if !complete {
        2
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(present: bool, observed: i128, threshold: i128) -> i32[if !present { 1 } else if observed < threshold { 2 } else { 0 }]))]
pub fn threshold_decision(present: bool, observed: i128, threshold: i128) -> i32 {
    if !present {
        1
    } else if observed < threshold {
        2
    } else {
        0
    }
}

/// Converts the exact fixed-point USD rate into whole micros per GiB-month.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(scaled: i128, is_gib_month: bool) -> Option<i128[scaled / 10000]>[is_gib_month && scaled % 10000 == 0]))]
pub const fn scaled_rate_micros(scaled: i128, is_gib_month: bool) -> Option<i128> {
    if !is_gib_month || scaled % 10_000 != 0 {
        None
    } else {
        Some(scaled / 10_000)
    }
}

/// A resolved rate must be strictly positive before it is used for pricing.
#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate > 0]))]
pub fn positive_rate(rate: i128) -> bool {
    rate > 0
}

/// The deployed checked multiply. `None` is the ArithmeticOverflow boundary.
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    quantity: i128,
    rate: i128
) -> Option<i128[quantity * rate]>[
    i128::MIN <= quantity * rate && quantity * rate <= i128::MAX
]))]
pub fn checked_monthly_micros(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}
