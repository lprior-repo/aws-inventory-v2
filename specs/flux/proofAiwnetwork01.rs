#[path = "../../crates/assessment/src/waste/wnetwork01/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;

#[cfg_attr(flux, flux::sig(fn(amount: i128{0 < amount && amount < decision::EIP_THRESHOLD}) -> bool[false]))]
fn eip_positive_amount_below_threshold_is_rejected(amount: i128) -> bool {
    decision::threshold_met(amount, decision::EIP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn eip_adjacent_amount_below_threshold_is_rejected() -> bool {
    decision::threshold_met(decision::EIP_THRESHOLD - 1, decision::EIP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount == decision::EIP_THRESHOLD }) -> bool[true]))]
fn eip_exact_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::EIP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount > decision::EIP_THRESHOLD }) -> bool[true]))]
fn eip_amount_above_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::EIP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn eip_adjacent_amount_above_threshold_is_included() -> bool {
    decision::threshold_met(decision::EIP_THRESHOLD + 1, decision::EIP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn eip_zero_amount_is_not_priced() -> bool {
    decision::threshold_met(0, decision::EIP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn eip_negative_amount_is_not_priced() -> bool {
    decision::threshold_met(-1, decision::EIP_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{0 < amount && amount < decision::NAT_THRESHOLD}) -> bool[false]))]
fn nat_positive_amount_below_threshold_is_rejected(amount: i128) -> bool {
    decision::threshold_met(amount, decision::NAT_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount == decision::NAT_THRESHOLD }) -> bool[true]))]
fn nat_exact_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::NAT_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn(amount: i128{amount > decision::NAT_THRESHOLD }) -> bool[true]))]
fn nat_amount_above_threshold_is_included(amount: i128) -> bool {
    decision::threshold_met(amount, decision::NAT_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nat_adjacent_amount_below_threshold_is_rejected() -> bool {
    decision::threshold_met(decision::NAT_THRESHOLD - 1, decision::NAT_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn nat_adjacent_amount_above_threshold_is_included() -> bool {
    decision::threshold_met(decision::NAT_THRESHOLD + 1, decision::NAT_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nat_zero_amount_is_not_priced() -> bool {
    decision::threshold_met(0, decision::NAT_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[false]))]
fn nat_negative_amount_is_not_priced() -> bool {
    decision::threshold_met(-1, decision::NAT_THRESHOLD)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
fn policy_thresholds_match_scaled_usd_contract() -> bool {
    decision::EIP_THRESHOLD == 50_000_000
        && decision::NAT_THRESHOLD == 450_000_000
        && decision::EIP_THRESHOLD * 200 == 10_000_000_000
        && decision::NAT_THRESHOLD * 100 == 45_000_000_000
}
