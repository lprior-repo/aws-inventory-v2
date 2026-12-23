#[cfg(inventory_verus)]
use vstd::prelude::{
    OptionAdditionalFns, SpecEq, SpecMul, SpecNeg, SpecOrd, int, verus_spec, verus_verify,
};

#[cfg_attr(flux, flux::sig(fn() -> i128[31]))]
pub const fn stopped_threshold_days() -> i128 {
    31
}

#[cfg_attr(flux, flux::sig(fn() -> i128[31]))]
pub const fn unclaimed_threshold_days() -> i128 {
    31
}

#[cfg_attr(flux, flux::sig(fn() -> i128[90]))]
pub const fn stopped_lookback_days() -> i128 {
    90
}

#[cfg_attr(flux, flux::sig(fn() -> i128[90]))]
pub const fn unclaimed_lookback_days() -> i128 {
    90
}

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
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if check == 0 {
        if instance == -1 { 1_i32 } else if instance == 0 { 3_i32 } else { 0_i32 }
    } else if claim == -1 { 2_i32 } else if claim == 0 { 3_i32 } else { 0_i32 }
))]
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
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !window_present { 1_i32 }
        else if !observed_present { 2_i32 }
        else if window < 0 || observed < 0 { 3_i32 }
        else if observed > window { 4_i32 }
        else if window < lookback { 5_i32 }
        else { 0_i32 }
))]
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
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !present { 1_i32 } else if !complete { 2_i32 } else { 0_i32 }
))]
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
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if !present { 1_i32 } else if observed < threshold { 2_i32 } else { 0_i32 }
))]
pub fn threshold_decision(present: bool, observed: i128, threshold: i128) -> i32 {
    if !present {
        1
    } else if observed < threshold {
        2
    } else {
        0
    }
}

#[cfg_attr(flux, flux::sig(fn(scaled: i128) -> Option<i128{v: v == scaled / 10000}>))]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
pub const fn scaled_rate_micros(scaled: i128) -> Option<i128> {
    if scaled < 0 || scaled % 10_000 != 0 {
        None
    } else {
        Some(scaled / 10_000)
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        (result is Some) == (i128::MIN as int <= quantity as int * rate as int <= i128::MAX as int),
        (result is Some) ==> result->Some_0 as int == quantity as int * rate as int,
    )
)]
pub fn checked_monthly_micros(quantity: i128, rate: i128) -> Option<i128> {
    quantity.checked_mul(rate)
}

#[cfg_attr(flux, flux::sig(fn(rate: i128) -> bool[rate > 0]))]
pub fn positive_rate(rate: i128) -> bool {
    rate > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (resource_matches
        && assessment_subject == finding_subject
        && registered_rule_id == finding_rule_id
        && expected_rule_version == finding_rule_version
        && expected_period == finding_period
        && finding_reference == relation_reference
        && finding_observed_at_ms == relation_observed_at_ms
        && relation_binds_resource_and_check),
    result ==> (resource_matches
        && assessment_subject == finding_subject
        && registered_rule_id == finding_rule_id
        && expected_rule_version == finding_rule_version
        && expected_period == finding_period
        && finding_reference == relation_reference
        && finding_observed_at_ms == relation_observed_at_ms
        && relation_binds_resource_and_check),
    !result ==> (!resource_matches
        || assessment_subject != finding_subject
        || registered_rule_id != finding_rule_id
        || expected_rule_version != finding_rule_version
        || expected_period != finding_period
        || finding_reference != relation_reference
        || finding_observed_at_ms != relation_observed_at_ms
        || !relation_binds_resource_and_check)
))]
pub fn publication_gate_allows_exact_identity(
    resource_matches: bool,
    assessment_subject: &[u8],
    finding_subject: &[u8],
    registered_rule_id: &[u8],
    finding_rule_id: &[u8],
    expected_rule_version: &[u8],
    finding_rule_version: &[u8],
    expected_period: u64,
    finding_period: u64,
    finding_reference: &[u8],
    relation_reference: &[u8],
    finding_observed_at_ms: u64,
    relation_observed_at_ms: u64,
    relation_binds_resource_and_check: bool,
) -> bool {
    resource_matches
        && assessment_subject == finding_subject
        && registered_rule_id == finding_rule_id
        && expected_rule_version == finding_rule_version
        && expected_period == finding_period
        && finding_reference == relation_reference
        && finding_observed_at_ms == relation_observed_at_ms
        && relation_binds_resource_and_check
}
