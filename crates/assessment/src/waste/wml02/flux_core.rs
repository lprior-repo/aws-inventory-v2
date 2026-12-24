#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::refined_by(
    check: int, kind: int, identity_present: bool, retention_guard: bool, spend_known: bool,
    spend: int, usage_known: bool, usage: int, usage_binding_matches: bool, hours_known: bool,
    hours: int, allocation_evidence_complete: bool, bedrock_unit_hours: int,
    bedrock_not_reserved_or_dr: bool, notebook_stopped: bool, storage_binding_matches: bool,
    storage_owner_matches: bool, storage_byte_hours: int
))]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct SavingsInput {
    #[cfg_attr(flux, flux::field(u8[check]))]
    pub(crate) check: u8,
    #[cfg_attr(flux, flux::field(u8[kind]))]
    pub(crate) kind: u8,
    #[cfg_attr(flux, flux::field(bool[identity_present]))]
    pub(crate) identity_present: bool,
    #[cfg_attr(flux, flux::field(bool[retention_guard]))]
    pub(crate) retention_guard: bool,
    #[cfg_attr(flux, flux::field(bool[spend_known]))]
    pub(crate) spend_known: bool,
    #[cfg_attr(flux, flux::field(i128[spend]))]
    pub(crate) spend: i128,
    #[cfg_attr(flux, flux::field(bool[usage_known]))]
    pub(crate) usage_known: bool,
    #[cfg_attr(flux, flux::field(i128[usage]))]
    pub(crate) usage: i128,
    #[cfg_attr(flux, flux::field(bool[usage_binding_matches]))]
    pub(crate) usage_binding_matches: bool,
    #[cfg_attr(flux, flux::field(bool[hours_known]))]
    pub(crate) hours_known: bool,
    #[cfg_attr(flux, flux::field(i128[hours]))]
    pub(crate) hours: i128,
    #[cfg_attr(flux, flux::field(bool[allocation_evidence_complete]))]
    pub(crate) allocation_evidence_complete: bool,
    #[cfg_attr(flux, flux::field(i128[bedrock_unit_hours]))]
    pub(crate) bedrock_unit_hours: i128,
    #[cfg_attr(flux, flux::field(bool[bedrock_not_reserved_or_dr]))]
    pub(crate) bedrock_not_reserved_or_dr: bool,
    #[cfg_attr(flux, flux::field(bool[notebook_stopped]))]
    pub(crate) notebook_stopped: bool,
    #[cfg_attr(flux, flux::field(bool[storage_binding_matches]))]
    pub(crate) storage_binding_matches: bool,
    #[cfg_attr(flux, flux::field(bool[storage_owner_matches]))]
    pub(crate) storage_owner_matches: bool,
    #[cfg_attr(flux, flux::field(i128[storage_byte_hours]))]
    pub(crate) storage_byte_hours: i128,
}

#[cfg_attr(flux, flux::sig(fn(input: SavingsInput[@check, @kind, @identity_present, @retention_guard,
    @spend_known, @spend, @usage_known, @usage, @usage_binding_matches, @hours_known, @hours,
    @allocation_evidence_complete, @bedrock_unit_hours, @bedrock_not_reserved_or_dr,
    @notebook_stopped, @storage_binding_matches, @storage_owner_matches, @storage_byte_hours]) -> bool[
    ((check == 1 && kind == 1) || (check == 2 && kind == 2))
        && identity_present && !retention_guard && spend_known && spend > 0
        && usage_known && usage == 0 && usage_binding_matches
        && hours_known && hours == 720 && allocation_evidence_complete
        && ((check == 1 && bedrock_unit_hours > 0 && bedrock_not_reserved_or_dr)
            || (check == 2 && notebook_stopped && storage_binding_matches
                && storage_owner_matches && storage_byte_hours > 0))
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (((input.check == 1 && input.kind == 1) || (input.check == 2 && input.kind == 2))
        && input.identity_present && !input.retention_guard && input.spend_known && input.spend > 0
        && input.usage_known && input.usage == 0 && input.usage_binding_matches
        && input.hours_known && input.hours == 720 && input.allocation_evidence_complete
        && ((input.check == 1 && input.bedrock_unit_hours > 0 && input.bedrock_not_reserved_or_dr)
            || (input.check == 2 && input.notebook_stopped && input.storage_binding_matches
                && input.storage_owner_matches && input.storage_byte_hours > 0))),
))]
pub(crate) fn eligible_for_savings(input: SavingsInput) -> bool {
    (input.check == 1 && input.kind == 1 || input.check == 2 && input.kind == 2)
        && input.identity_present
        && !input.retention_guard
        && input.spend_known
        && input.spend > 0
        && input.usage_known
        && input.usage == 0
        && input.usage_binding_matches
        && input.hours_known
        && input.hours == 720
        && input.allocation_evidence_complete
        && ((input.check == 1 && input.bedrock_unit_hours > 0 && input.bedrock_not_reserved_or_dr)
            || (input.check == 2
                && input.notebook_stopped
                && input.storage_binding_matches
                && input.storage_owner_matches
                && input.storage_byte_hours > 0))
}

#[cfg_attr(flux, flux::sig(fn(scaled_amount: i128) -> Option<i128[scaled_amount / 10_000]>[scaled_amount >= 0 && scaled_amount % 10_000 == 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (scaled_amount >= 0 && scaled_amount % 10_000 == 0),
    result.is_some() ==> result.unwrap() == scaled_amount / 10000,
))]
pub(crate) fn monthly_spend_usd_micros(scaled_amount: i128) -> Option<i128> {
    if scaled_amount < 0 || scaled_amount % 10_000 != 0 {
        None
    } else {
        Some(scaled_amount / 10_000)
    }
}

#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(
    scaled_amount: i128,
    scaled_usage: i128,
) -> Option<i128[scaled_amount * 1_000_000 / scaled_usage]>[
    scaled_amount > 0 && scaled_usage > 0
        && scaled_amount <= i128::MAX / 1_000_000
        && scaled_usage <= scaled_amount * 1_000_000
        && (scaled_amount * 1_000_000) % scaled_usage == 0
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() ==> result.unwrap() * scaled_usage == scaled_amount * 1000000,
    result.is_some() ==> result.unwrap() > 0,
))]
#[expect(
    clippy::arithmetic_side_effects,
    reason = "Flux proves scaled_amount * 1_000_000 fits, scaled_usage > 0 and the remainder is zero before the division"
)]
pub(crate) fn usage_rate_usd_micros(scaled_amount: i128, scaled_usage: i128) -> Option<i128> {
    if scaled_amount <= 0 || scaled_usage <= 0 || scaled_amount > i128::MAX / 1_000_000 {
        return None;
    }
    let numerator = scaled_amount * 1_000_000;
    if scaled_usage > numerator || numerator % scaled_usage != 0 {
        return None;
    }
    let rate = numerator / scaled_usage;
    if rate <= 0 {
        return None;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(scaled_usage > 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod(
            numerator as int,
            scaled_usage as int,
        );
        assert(numerator % scaled_usage == 0);
        vstd::arithmetic::div_mod::lemma_fundamental_div_mod_converse(
            numerator as int,
            scaled_usage as int,
            rate as int,
            (numerator % scaled_usage) as int,
        );
        assert(numerator as int == rate as int * scaled_usage as int) by (nonlinear_arith)
            requires
                numerator == scaled_usage * rate + numerator % scaled_usage,
                numerator % scaled_usage == 0;
    }
    Some(rate)
}

#[cfg_attr(flux, flux::sig(fn(
    usage_is_timed_storage: bool,
    has_region_prefix: bool,
    prefix_matches_region: bool,
) -> bool[
    usage_is_timed_storage && (!has_region_prefix || prefix_matches_region)
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (usage_is_timed_storage && (!has_region_prefix || prefix_matches_region)),
))]
pub(crate) fn notebook_usage_matches(
    usage_is_timed_storage: bool,
    has_region_prefix: bool,
    prefix_matches_region: bool,
) -> bool {
    usage_is_timed_storage && (!has_region_prefix || prefix_matches_region)
}

#[cfg_attr(flux, flux::sig(fn(
    usage_line: bool,
    quantity_matches: bool,
    resource_matches: bool,
    service_matches: bool,
    region_matches: bool,
    account_matches: bool,
    usage_matches: bool,
) -> bool[
    usage_line && quantity_matches && resource_matches && service_matches
        && region_matches && account_matches && usage_matches
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (usage_line && quantity_matches && resource_matches && service_matches
        && region_matches && account_matches && usage_matches),
))]
pub(crate) fn notebook_billing_row_matches(
    usage_line: bool,
    quantity_matches: bool,
    resource_matches: bool,
    service_matches: bool,
    region_matches: bool,
    account_matches: bool,
    usage_matches: bool,
) -> bool {
    usage_line
        && quantity_matches
        && resource_matches
        && service_matches
        && region_matches
        && account_matches
        && usage_matches
}

#[cfg_attr(flux, flux::sig(fn(check: u8, kind: u8) -> bool[(check == 1 && kind == 1) || (check == 2 && kind == 2)]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((check == 1 && kind == 1) || (check == 2 && kind == 2)),
))]
pub(crate) fn kind_eligible(check: u8, kind: u8) -> bool {
    (check == 1 && kind == 1) || (check == 2 && kind == 2)
}
