#[path = "../../src/command_bounds.rs"]
mod command_bounds;

#[cfg_attr(flux, flux::sig(fn(limit: u64) -> bool{v: v == true}))]
fn exact_input_limit_is_accepted(limit: u64) -> bool {
    command_bounds::input_size_allowed(limit, limit)
}

#[cfg_attr(flux, flux::sig(fn(limit: u64{limit < 18446744073709551615}) -> bool{v: v == false}))]
fn one_byte_over_input_limit_is_rejected(limit: u64) -> bool {
    command_bounds::input_size_allowed(limit + 1, limit)
}

#[cfg_attr(flux, flux::sig(fn(current: usize, additional: usize, limit: usize) -> bool{v: v == (current <= limit && additional <= limit - current)}))]
fn additional_budget_matches_available_capacity(current: usize, additional: usize, limit: usize) -> bool {
    command_bounds::additional_count_allowed(current, additional, limit)
}

#[cfg_attr(flux, flux::sig(fn(limit: u64) -> bool{v: v == true}))]
fn rejected_input_can_recover(limit: u64) -> bool {
    !command_bounds::input_size_allowed(1, 0) && command_bounds::input_size_allowed(0, limit)
}
