#[cfg_attr(flux, feature(register_tool))]
#[cfg_attr(flux, register_tool(flux))]
#[cfg_attr(flux, flux::sig(fn(now_ms: i64, expires_at_ms: i64) -> bool{now_ms >= 0 && expires_at_ms >= 0}))]
pub fn valid_timestamps(now_ms: i64, expires_at_ms: i64) -> bool {
    now_ms >= 0 && expires_at_ms >= 0
}

#[cfg_attr(flux, flux::sig(fn(now_ms: i64, expires_at_ms: i64) -> bool{now_ms >= 0 && expires_at_ms >= 0 && (now_ms as int) >= (expires_at_ms as int) + 86400000}))]
pub fn is_past_expiry(now_ms: i64, expires_at_ms: i64) -> bool {
    now_ms >= 0 && expires_at_ms >= 0
        && now_ms >= expires_at_ms
        && i128::from(now_ms) >= i128::from(expires_at_ms) + 86_400_000
}

#[cfg_attr(flux, flux::sig(fn(complete: Option<bool>, refs: Option<bool>) -> bool{complete == Some(true) && refs == Some(true)}))]
pub fn closed_inventory(complete: Option<bool>, refs: Option<bool>) -> bool {
    complete == Some(true) && refs == Some(true)
}
