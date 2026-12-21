#![forbid(unsafe_code)]

#[path = "../../crates/assessment/src/waste/wml02/flux_core.rs"]
mod wml02_flux_core;

#[flux::sig(fn(
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool[
    identity_present && !retention_guard && spend_known && spend > 0 && usage_known
        && usage == 0 && hours_known && hours > 0 && spend >= threshold
])]
pub fn bedrock_priced_gate(
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool {
    wml02_flux_core::eligible_for_savings(
        1,
        1,
        identity_present,
        retention_guard,
        spend_known,
        spend,
        usage_known,
        usage,
        hours_known,
        hours,
        threshold,
    )
}

#[flux::sig(fn(
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool[
    identity_present && !retention_guard && spend_known && spend > 0 && usage_known
        && usage == 0 && hours_known && hours > 0 && spend >= threshold
])]
pub fn notebook_priced_gate(
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    hours_known: bool,
    hours: i128,
    threshold: i128,
) -> bool {
    wml02_flux_core::eligible_for_savings(
        2,
        2,
        identity_present,
        retention_guard,
        spend_known,
        spend,
        usage_known,
        usage,
        hours_known,
        hours,
        threshold,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn bedrock_accepts_exact_threshold_and_maximum() -> bool {
    bedrock_priced_gate(true, false, true, 100, true, 0, true, 1, 100)
        && bedrock_priced_gate(true, false, true, i128::MAX, true, 0, true, 1, i128::MAX)
}

#[flux::sig(fn() -> bool[false])]
pub fn bedrock_rejects_adjacent_below_threshold() -> bool {
    bedrock_priced_gate(true, false, true, 99, true, 0, true, 1, 100)
}

#[flux::sig(fn() -> bool[true])]
pub fn notebook_accepts_exact_threshold_and_maximum() -> bool {
    notebook_priced_gate(true, false, true, 100, true, 0, true, 1, 100)
        && notebook_priced_gate(true, false, true, i128::MAX, true, 0, true, 1, i128::MAX)
}

#[flux::sig(fn() -> bool[false])]
pub fn notebook_rejects_adjacent_below_threshold() -> bool {
    notebook_priced_gate(true, false, true, 99, true, 0, true, 1, 100)
}

#[flux::sig(fn() -> bool[true])]
pub fn bedrock_rejects_every_inadmissible_evidence_boundary() -> bool {
    !bedrock_priced_gate(false, false, true, 100, true, 0, true, 1, 100)
        && !bedrock_priced_gate(true, true, true, 100, true, 0, true, 1, 100)
        && !bedrock_priced_gate(true, false, false, 100, true, 0, true, 1, 100)
        && !bedrock_priced_gate(true, false, true, 100, false, 0, true, 1, 100)
        && !bedrock_priced_gate(true, false, true, 100, true, 1, true, 1, 100)
        && !bedrock_priced_gate(true, false, true, 100, true, 0, false, 1, 100)
        && !bedrock_priced_gate(true, false, true, 100, true, 0, true, 0, 100)
        && !bedrock_priced_gate(true, false, true, 0, true, 0, true, 1, 0)
        && !bedrock_priced_gate(true, false, true, -1, true, 0, true, 1, -1)
        && !wml02_flux_core::eligible_for_savings(
            1, 2, true, false, true, 100, true, 0, true, 1, 100,
        )
}

#[flux::sig(fn() -> bool[true])]
pub fn notebook_rejects_every_inadmissible_evidence_boundary() -> bool {
    !notebook_priced_gate(false, false, true, 100, true, 0, true, 1, 100)
        && !notebook_priced_gate(true, true, true, 100, true, 0, true, 1, 100)
        && !notebook_priced_gate(true, false, false, 100, true, 0, true, 1, 100)
        && !notebook_priced_gate(true, false, true, 100, false, 0, true, 1, 100)
        && !notebook_priced_gate(true, false, true, 100, true, 1, true, 1, 100)
        && !notebook_priced_gate(true, false, true, 100, true, 0, false, 1, 100)
        && !notebook_priced_gate(true, false, true, 100, true, 0, true, 0, 100)
        && !notebook_priced_gate(true, false, true, 0, true, 0, true, 1, 0)
        && !notebook_priced_gate(true, false, true, -1, true, 0, true, 1, -1)
        && !wml02_flux_core::eligible_for_savings(
            2, 1, true, false, true, 100, true, 0, true, 1, 100,
        )
}

#[flux::sig(fn(delta: i128, threshold: i128) -> bool[delta > 0 && delta >= threshold])]
pub fn production_threshold_gate(delta: i128, threshold: i128) -> bool {
    wml02_flux_core::threshold_eligible(delta, threshold)
}

#[flux::sig(fn(scaled_amount: i128) -> i128[v == scaled_amount / 10000])]
pub fn production_monthly_spend_scale(scaled_amount: i128) -> i128 {
    wml02_flux_core::monthly_spend_usd_micros(scaled_amount)
}

#[flux::sig(fn() -> bool[true])]
pub fn production_monthly_spend_exact_usd_micro() -> bool {
    production_monthly_spend_scale(10_000) == 1
}

#[flux::sig(fn() -> bool[true])]
pub fn production_rate_exact_micro_per_unit() -> bool {
    wml02_flux_core::usage_rate_usd_micros(1, 1) == Some(1_000_000)
}

#[flux::sig(fn() -> bool[false])]
pub fn production_rate_rejects_nonintegral_scale() -> bool {
    wml02_flux_core::usage_rate_usd_micros(1, 3).is_some()
}

#[flux::sig(fn() -> bool[true])]
pub fn production_rate_accepts_integral_scale() -> bool {
    wml02_flux_core::usage_rate_usd_micros(3, 1) == Some(3_000_000)
}

#[flux::sig(fn() -> bool[true])]
pub fn production_rate_rejects_overflowing_scale() -> bool {
    wml02_flux_core::usage_rate_usd_micros(i128::MAX, 1).is_none()
}
