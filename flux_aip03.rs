#[path = "/home/lewis/src/isoloated/ship.Tde3c6v7/land-tiers2529/crates/assessment/src/prices/p03/decision/numeric.rs"]
mod production_tier_numeric;

#[cfg_attr(flux, flux::sig(fn(begin: i128, end: i128) -> bool[begin >= 0 && end > begin]))]
fn production_admits_finite_tier_boundaries(begin: i128, end: i128) -> bool {
    production_tier_numeric::tier_bounds_valid(begin, true, end)
}

#[cfg_attr(flux, flux::sig(fn(begin: i128) -> bool[begin >= 0]))]
fn production_admits_open_tier_boundaries(begin: i128) -> bool {
    production_tier_numeric::tier_bounds_valid(begin, false, 0)
}

#[cfg_attr(flux, flux::sig(fn(begin: i128, end: i128) -> bool[begin >= 0 && end <= begin]))]
fn production_rejects_nonincreasing_tier_boundaries(begin: i128, end: i128) -> bool {
    !production_tier_numeric::tier_bounds_valid(begin, true, end)
}

fn main() -> std::process::ExitCode {
    let production_quantity = 1_500_000_000_000;
    let production_boundary = 1_000_000_000_000;
    let lower = production_tier_numeric::tier_quantity(
        production_quantity, 0, true, production_boundary,
    );
    let upper = production_tier_numeric::tier_quantity(
        production_quantity, production_boundary, false, 0,
    );
    let (lower, upper) = match (lower, upper) {
        (Some(lower), Some(upper)) => (lower, upper),
        _ => return std::process::ExitCode::FAILURE,
    };
    let first = production_tier_numeric::weighted_amount(10_000_000, lower);
    let second = production_tier_numeric::weighted_amount(5_000_000, upper);
    let boundary_valid = production_admits_finite_tier_boundaries(0, 1)
        && production_admits_open_tier_boundaries(1);
    let invalid_boundary_rejected = production_rejects_nonincreasing_tier_boundaries(1, 1);
    match (first, second) {
        (Some(first), Some(second))
            if boundary_valid
                && invalid_boundary_rejected
                && !production_tier_numeric::tier_bounds_valid(1, true, 1)
                && production_tier_numeric::checked_total(first.0, second.0) == Some(1_250_000_000) =>
        {
            std::process::ExitCode::SUCCESS
        }
        _ => std::process::ExitCode::FAILURE,
    }
}
