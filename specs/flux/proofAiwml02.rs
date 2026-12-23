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
    usage_binding_matches: bool,
    hours_known: bool,
    hours: i128,
) -> bool[
    identity_present && !retention_guard && spend_known && spend > 0 && usage_known
        && usage == 0 && usage_binding_matches && hours_known && hours == 720
])]
pub fn bedrock_priced_gate(
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    usage_binding_matches: bool,
    hours_known: bool,
    hours: i128,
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
        usage_binding_matches,
        hours_known,
        hours,
    )
}

#[flux::sig(fn(
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    usage_binding_matches: bool,
    hours_known: bool,
    hours: i128,
) -> bool[
    identity_present && !retention_guard && spend_known && spend > 0 && usage_known
        && usage == 0 && usage_binding_matches && hours_known && hours == 720
])]
pub fn notebook_priced_gate(
    identity_present: bool,
    retention_guard: bool,
    spend_known: bool,
    spend: i128,
    usage_known: bool,
    usage: i128,
    usage_binding_matches: bool,
    hours_known: bool,
    hours: i128,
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
        usage_binding_matches,
        hours_known,
        hours,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn bedrock_accepts_positive_spend_and_exact_lookback() -> bool {
    bedrock_priced_gate(true, false, true, 100, true, 0, true, true, 720)
        && bedrock_priced_gate(true, false, true, i128::MAX, true, 0, true, true, 720)
}

#[flux::sig(fn() -> bool[false])]
pub fn bedrock_rejects_zero_spend() -> bool {
    bedrock_priced_gate(true, false, true, 0, true, 0, true, true, 720)
}

#[flux::sig(fn() -> bool[true])]
pub fn notebook_accepts_positive_spend_and_exact_lookback() -> bool {
    notebook_priced_gate(true, false, true, 100, true, 0, true, true, 720)
        && notebook_priced_gate(true, false, true, i128::MAX, true, 0, true, true, 720)
}

#[flux::sig(fn() -> bool[false])]
pub fn notebook_rejects_zero_spend() -> bool {
    notebook_priced_gate(true, false, true, 0, true, 0, true, true, 720)
}

#[flux::sig(fn() -> bool[true])]
pub fn bedrock_rejects_every_inadmissible_evidence_boundary() -> bool {
    !bedrock_priced_gate(false, false, true, 100, true, 0, true, true, 720)
        && !bedrock_priced_gate(true, true, true, 100, true, 0, true, true, 720)
        && !bedrock_priced_gate(true, false, false, 100, true, 0, true, true, 720)
        && !bedrock_priced_gate(true, false, true, 100, false, 0, true, false, 720)
        && !bedrock_priced_gate(true, false, true, 100, true, 1, true, true, 720)
        && !bedrock_priced_gate(true, false, true, 100, true, 0, false, true, 720)
        && !bedrock_priced_gate(true, false, true, 100, true, 0, true, true, 719)
        && !bedrock_priced_gate(true, false, true, 0, true, 0, true, true, 720)
        && !bedrock_priced_gate(true, false, true, -1, true, 0, true, true, 720)
        && !wml02_flux_core::eligible_for_savings(
            1, 2, true, false, true, 100, true, 0, false, true, 720,
        )
}

#[flux::sig(fn() -> bool[true])]
pub fn notebook_rejects_every_inadmissible_evidence_boundary() -> bool {
    !notebook_priced_gate(false, false, true, 100, true, 0, true, true, 720)
        && !notebook_priced_gate(true, true, true, 100, true, 0, true, true, 720)
        && !notebook_priced_gate(true, false, false, 100, true, 0, true, true, 720)
        && !notebook_priced_gate(true, false, true, 100, false, 0, true, false, 720)
        && !notebook_priced_gate(true, false, true, 100, true, 1, true, true, 720)
        && !notebook_priced_gate(true, false, true, 100, true, 0, false, true, 720)
        && !notebook_priced_gate(true, false, true, 100, true, 0, true, true, 721)
        && !notebook_priced_gate(true, false, true, 0, true, 0, true, true, 720)
        && !notebook_priced_gate(true, false, true, -1, true, 0, true, true, 720)
        && !wml02_flux_core::eligible_for_savings(
            2, 1, true, false, true, 100, true, 0, false, true, 720,
        )
}

#[flux::sig(fn(check: u8, kind: u8) -> bool[(check == 1 && kind == 1) || (check == 2 && kind == 2)])]
pub fn production_kind_eligible(check: u8, kind: u8) -> bool {
    wml02_flux_core::kind_eligible(check, kind)
}

#[flux::sig(fn(delta: i128) -> bool[delta > 0])]
pub fn production_positive_spend_gate(delta: i128) -> bool {
    wml02_flux_core::eligible_for_savings(1, 1, true, false, true, delta, true, 0, true, true, 720)
}
#[flux::sig(fn() -> bool[true])]
pub fn production_positive_spend_boundary() -> bool {
    production_positive_spend_gate(1) && !production_positive_spend_gate(0)
}

#[flux::sig(fn(scaled_amount: i128) -> Option<i128[scaled_amount / 10_000]>[scaled_amount >= 0 && scaled_amount % 10_000 == 0])]
pub fn production_monthly_spend_scale(scaled_amount: i128) -> Option<i128> {
    wml02_flux_core::monthly_spend_usd_micros(scaled_amount)
}

#[flux::sig(fn() -> bool[true])]
pub fn production_monthly_spend_exact_usd_micro() -> bool {
    match production_monthly_spend_scale(10_000) {
        Some(amount) => amount == 1,
        None => false,
    }
}

#[flux::sig(fn() -> bool[true])]
pub fn production_kind_eligibility_contracts() -> bool {
    production_kind_eligible(1, 1)
        && production_kind_eligible(2, 2)
        && !production_kind_eligible(1, 2)
        && !production_kind_eligible(2, 1)
        && !production_kind_eligible(3, 3)
}

#[flux::sig(fn() -> bool[true])]
pub fn production_monthly_scale_accepts_integral_amount() -> bool {
    match wml02_flux_core::monthly_spend_usd_micros(10_000) {
        Some(amount) => amount == 1,
        None => false,
    }
}
#[flux::sig(fn() -> bool[true])]
pub fn production_rate_exact_micro_per_unit() -> bool {
    match wml02_flux_core::usage_rate_usd_micros(1, 1) {
        Some(rate) => rate == 1_000_000,
        None => false,
    }
}

#[flux::sig(fn() -> bool[false])]
pub fn production_rate_rejects_nonintegral_scale() -> bool {
    wml02_flux_core::usage_rate_usd_micros(1, 3).is_some()
}

#[flux::sig(fn() -> bool[true])]
pub fn production_rate_accepts_integral_scale() -> bool {
    match wml02_flux_core::usage_rate_usd_micros(3, 1) {
        Some(rate) => rate == 3_000_000,
        None => false,
    }
}

#[flux::sig(fn() -> bool[true])]
pub fn production_rate_rejects_overflowing_scale() -> bool {
    wml02_flux_core::usage_rate_usd_micros(i128::MAX, 1).is_none()
}
