#[cfg_attr(flux, flux::sig(fn(now_ms: i64, expires_at_ms: i64) -> bool{result: result == (now_ms >= 0 && expires_at_ms >= 0)}))]
pub fn valid_timestamps(now_ms: i64, expires_at_ms: i64) -> bool {
    now_ms >= 0 && expires_at_ms >= 0
}

#[cfg_attr(flux, flux::sig(fn(now_ms: i64, expires_at_ms: i64) -> bool{result: result == (now_ms >= 0 && expires_at_ms >= 0 && now_ms >= expires_at_ms && now_ms - expires_at_ms >= 86400000)}))]
pub fn is_past_expiry(now_ms: i64, expires_at_ms: i64) -> bool {
    now_ms >= 0
        && expires_at_ms >= 0
        && now_ms >= expires_at_ms
        && now_ms - expires_at_ms >= 86_400_000
}

#[cfg_attr(flux, flux::sig(fn(complete: bool, refs: bool) -> bool{result: result == (complete && refs)}))]
pub fn closed_inventory(complete: bool, refs: bool) -> bool {
    complete && refs
}
