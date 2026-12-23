#[path = "../../crates/assessment/src/waste/wcontainers08/flux_core.rs"]
mod production_core;
#[cfg_attr(flux, flux::sig(fn(now_ms: i64, expires_at_ms: i64) -> bool{result: result == (now_ms >= 0 && expires_at_ms >= 0)}))]
pub fn valid_timestamps(now_ms: i64, expires_at_ms: i64) -> bool {
    production_core::valid_timestamps(now_ms, expires_at_ms)
}

#[cfg_attr(flux, flux::sig(fn(now_ms: i64, expires_at_ms: i64) -> bool{result: result == (now_ms >= 0 && expires_at_ms >= 0 && now_ms >= expires_at_ms && now_ms - expires_at_ms >= 86400000)}))]
pub fn is_past_expiry(now_ms: i64, expires_at_ms: i64) -> bool {
    production_core::is_past_expiry(now_ms, expires_at_ms)
}

#[cfg_attr(flux, flux::sig(fn(complete: bool, refs: bool) -> bool{result: result == (complete && refs)}))]
pub fn closed_inventory(complete: bool, refs: bool) -> bool {
    production_core::closed_inventory(complete, refs)
}

#[cfg_attr(flux, flux::sig(fn() -> bool[true]))]
pub fn expiry_boundary_controls() -> bool {
    production_core::is_past_expiry(86_401_000, 1_000)
        && !production_core::is_past_expiry(86_400_999, 1_000)
        && !production_core::is_past_expiry(1_000, 1_000)
}
