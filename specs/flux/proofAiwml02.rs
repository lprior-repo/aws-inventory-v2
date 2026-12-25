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
    allocation_evidence_complete: bool,
    provisioned_unit_hours: i128,
    not_reserved_or_dr: bool,
) -> bool[
    identity_present && !retention_guard && spend_known && spend > 0 && usage_known
        && usage == 0 && usage_binding_matches && hours_known && hours == 720
        && allocation_evidence_complete && provisioned_unit_hours > 0 && not_reserved_or_dr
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
    allocation_evidence_complete: bool,
    provisioned_unit_hours: i128,
    not_reserved_or_dr: bool,
) -> bool {
    wml02_flux_core::eligible_for_savings(wml02_flux_core::SavingsInput {
        check: 1,
        kind: 1,
        identity_present,
        retention_guard,
        spend_known,
        spend,
        usage_known,
        usage,
        usage_binding_matches,
        hours_known,
        hours,
        allocation_evidence_complete,
        bedrock_unit_hours: provisioned_unit_hours,
        bedrock_not_reserved_or_dr: not_reserved_or_dr,
        notebook_stopped: true,
        storage_binding_matches: false,
        storage_owner_matches: true,
        storage_byte_hours: 1,
    })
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
    storage_evidence_complete: bool,
    notebook_stopped: bool,
    storage_resource_matches: bool,
    storage_owner_matches: bool,
    storage_byte_hours: i128,
) -> bool[
    identity_present && !retention_guard && spend_known && spend > 0 && usage_known
        && usage == 0 && usage_binding_matches && hours_known && hours == 720
        && storage_evidence_complete && notebook_stopped && storage_resource_matches
        && storage_owner_matches
        && storage_byte_hours > 0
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
    storage_evidence_complete: bool,
    notebook_stopped: bool,
    storage_resource_matches: bool,
    storage_owner_matches: bool,
    storage_byte_hours: i128,
) -> bool {
    wml02_flux_core::eligible_for_savings(wml02_flux_core::SavingsInput {
        check: 2,
        kind: 2,
        identity_present,
        retention_guard,
        spend_known,
        spend,
        usage_known,
        usage,
        usage_binding_matches,
        hours_known,
        hours,
        allocation_evidence_complete: true,
        bedrock_unit_hours: 1,
        bedrock_not_reserved_or_dr: true,
        notebook_stopped,
        storage_binding_matches: storage_evidence_complete && storage_resource_matches,
        storage_owner_matches,
        storage_byte_hours,
    })
}

#[flux::sig(fn() -> bool[true])]
pub fn bedrock_accepts_positive_spend_and_exact_lookback() -> bool {
    bedrock_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, 1, true,
    ) && bedrock_priced_gate(
        true,
        false,
        true,
        i128::MAX,
        true,
        0,
        true,
        true,
        720,
        true,
        1,
        true,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn bedrock_rejects_zero_spend() -> bool {
    bedrock_priced_gate(
        true, false, true, 0, true, 0, true, true, 720, true, 1, true,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn notebook_accepts_positive_spend_and_exact_lookback() -> bool {
    notebook_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, true, true, true, 1,
    ) && notebook_priced_gate(
        true,
        false,
        true,
        i128::MAX,
        true,
        0,
        true,
        true,
        720,
        true,
        true,
        true,
        true,
        1,
    )
}

#[flux::sig(fn() -> bool[false])]
pub fn notebook_rejects_zero_spend() -> bool {
    notebook_priced_gate(
        true, false, true, 0, true, 0, true, true, 720, true, true, true, true, 1,
    )
}

#[flux::sig(fn() -> bool[true])]
pub fn bedrock_rejects_every_inadmissible_evidence_boundary() -> bool {
    !bedrock_priced_gate(
        false, false, true, 100, true, 0, true, true, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, true, true, 100, true, 0, true, true, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, false, 100, true, 0, true, true, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, 100, false, 0, true, false, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, 100, true, 1, true, true, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, 100, true, 0, false, true, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, 100, true, 0, true, true, 719, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, 0, true, 0, true, true, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, -1, true, 0, true, true, 720, true, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, false, 1, true,
    ) && !bedrock_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, 0, true,
    ) && !bedrock_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, 1, false,
    ) && !wml02_flux_core::eligible_for_savings(wml02_flux_core::SavingsInput {
        check: 1,
        kind: 2,
        identity_present: true,
        retention_guard: false,
        spend_known: true,
        spend: 100,
        usage_known: true,
        usage: 0,
        usage_binding_matches: false,
        hours_known: true,
        hours: 720,
        allocation_evidence_complete: true,
        bedrock_unit_hours: 1,
        bedrock_not_reserved_or_dr: true,
        notebook_stopped: true,
        storage_binding_matches: false,
        storage_owner_matches: true,
        storage_byte_hours: 1,
    })
}

#[flux::sig(fn() -> bool[true])]
pub fn notebook_rejects_every_inadmissible_evidence_boundary() -> bool {
    !notebook_priced_gate(
        false, false, true, 100, true, 0, true, true, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, true, true, 100, true, 0, true, true, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, false, 100, true, 0, true, true, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, false, 0, true, false, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 1, true, true, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 0, false, true, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 0, true, true, 721, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 0, true, 0, true, true, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, -1, true, 0, true, true, 720, true, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, false, true, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, false, true, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, true, false, true, 1,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, true, true, true, 0,
    ) && !notebook_priced_gate(
        true, false, true, 100, true, 0, true, true, 720, true, true, false, true, 1,
    ) && !wml02_flux_core::eligible_for_savings(wml02_flux_core::SavingsInput {
        check: 2,
        kind: 1,
        identity_present: true,
        retention_guard: false,
        spend_known: true,
        spend: 100,
        usage_known: true,
        usage: 0,
        usage_binding_matches: false,
        hours_known: true,
        hours: 720,
        allocation_evidence_complete: true,
        bedrock_unit_hours: 1,
        bedrock_not_reserved_or_dr: true,
        notebook_stopped: true,
        storage_binding_matches: true,
        storage_owner_matches: true,
        storage_byte_hours: 1,
    })
}

#[flux::sig(fn(check: u8, kind: u8) -> bool[(check == 1 && kind == 1) || (check == 2 && kind == 2)])]
pub fn production_kind_eligible(check: u8, kind: u8) -> bool {
    wml02_flux_core::kind_eligible(check, kind)
}

#[flux::sig(fn(delta: i128) -> bool[delta > 0])]
pub fn production_positive_spend_gate(delta: i128) -> bool {
    wml02_flux_core::eligible_for_savings(wml02_flux_core::SavingsInput {
        check: 1,
        kind: 1,
        identity_present: true,
        retention_guard: false,
        spend_known: true,
        spend: delta,
        usage_known: true,
        usage: 0,
        usage_binding_matches: true,
        hours_known: true,
        hours: 720,
        allocation_evidence_complete: true,
        bedrock_unit_hours: 1,
        bedrock_not_reserved_or_dr: true,
        notebook_stopped: true,
        storage_binding_matches: false,
        storage_owner_matches: true,
        storage_byte_hours: 1,
    })
}
#[flux::sig(fn() -> bool[true])]
pub fn production_positive_spend_boundary() -> bool {
    production_positive_spend_gate(1) && !production_positive_spend_gate(0)
}

#[flux::sig(fn(scaled_amount: i128) -> Option<i128[scaled_amount / 10_000]>[scaled_amount >= 0])]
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
pub fn production_notebook_billing_row_contracts() -> bool {
    wml02_flux_core::notebook_billing_row_matches(true, true, true, true, true, true, true)
        && !wml02_flux_core::notebook_billing_row_matches(false, true, true, true, true, true, true)
        && !wml02_flux_core::notebook_billing_row_matches(true, false, true, true, true, true, true)
        && !wml02_flux_core::notebook_billing_row_matches(true, true, false, true, true, true, true)
        && !wml02_flux_core::notebook_billing_row_matches(true, true, true, false, true, true, true)
        && !wml02_flux_core::notebook_billing_row_matches(true, true, true, true, false, true, true)
        && !wml02_flux_core::notebook_billing_row_matches(true, true, true, true, true, false, true)
        && !wml02_flux_core::notebook_billing_row_matches(true, true, true, true, true, true, false)
        && wml02_flux_core::notebook_usage_matches(true, true, true)
        && wml02_flux_core::notebook_usage_matches(true, false, false)
        && !wml02_flux_core::notebook_usage_matches(false, false, false)
        && !wml02_flux_core::notebook_usage_matches(true, true, false)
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

#[flux::sig(fn() -> bool[true])]
pub fn production_rate_floors_nonintegral_scale() -> bool {
    match wml02_flux_core::usage_rate_usd_micros(1, 3) {
        Some(rate) => rate == 333_333,
        None => false,
    }
}

#[flux::sig(fn() -> bool[true])]
pub fn production_monthly_spend_floors_sub_micro() -> bool {
    match wml02_flux_core::monthly_spend_usd_micros(9_999) {
        Some(amount) => amount == 0,
        None => false,
    }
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
    match wml02_flux_core::usage_rate_usd_micros(i128::MAX, 1) {
        None => true,
        Some(_) => false,
    }
}
