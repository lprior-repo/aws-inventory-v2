#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
macro_rules! vb_assert {
    ($cond:expr, $lemma:path $(, $arg:expr)*) => {
        assert!($cond) by ($lemma $($arg),*);
    };
}

#[cfg(not(inventory_verus))]
macro_rules! vb_assert {
    ($cond:expr, $lemma:path $(, $arg:expr)*) => {
        let _ = ($cond);
        let _ = stringify!($lemma);
        let _ = ($($arg),*);
    };
}

pub const CODE_DELAYED: u32 = 0;
pub const CODE_MISSING: u32 = 1;
pub const CODE_PARTIAL: u32 = 2;
pub const CODE_IDLE_ZERO: u32 = 3;
pub const CODE_ACTIVE: u32 = 4;

#[cfg_attr(
    flux,
    flux::sig(
        fn(lagging: bool, missing: u32, present: u32, all_zero: bool) -> u32
            [if lagging { 0 } else if missing > 0 { if present == 0 { 1 } else { 2 } } else if all_zero { 3 } else { 4 }]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(
        status_code =>
        ensures
            status_code == 0 <==> lagging,
            status_code == 1 <==> !lagging && missing > 0 && present == 0,
            status_code == 2 <==> !lagging && missing > 0 && present > 0,
            status_code == 3 <==> !lagging && missing == 0 && all_zero,
            status_code == 4 <==> !lagging && missing == 0 && !all_zero,
            missing > 0 ==> status_code != 3
    )
)]
pub fn classify_code(lagging: bool, missing: u32, present: u32, all_zero: bool) -> u32 {
    if lagging {
        return 0;
    }
    if missing > 0 {
        return if present == 0 { 1 } else { 2 };
    }
    if all_zero {
        3
    } else {
        4
    }
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(
            ts: i64{ts >= -254_000_000_000_000 && ts <= 254_000_000_000_000},
            start: i64{start >= -254_000_000_000_000 && start <= 254_000_000_000_000},
            bucket_ms: i64{bucket_ms >= 1 && bucket_ms <= 86_400_000},
            count: u32{count >= 1 && count <= 4096},
        ) -> i64
    )
)]
#[cfg_attr(inventory_verus, verus_spec(idx => requires
    bucket_ms >= 1 && bucket_ms <= 86_400_000 && count >= 1 && count <= 4096
    && ts >= -254_000_000_000_000 && ts <= 254_000_000_000_000
    && start >= -254_000_000_000_000 && start <= 254_000_000_000_000,
    ensures
    idx >= -1 && idx < count as i64,
    idx == -1 <==> (ts < start || ts - start >= (count as i64) * bucket_ms),
    idx >= 0 <==> (ts >= start && ts - start < (count as i64) * bucket_ms),
    idx >= 0 ==> idx * bucket_ms <= ts - start && ts - start < (idx + 1) * bucket_ms,
))]
pub fn bucket_index(ts: i64, start: i64, bucket_ms: i64, count: u32) -> i64 {
    let offset = ts - start;
    if offset < 0 {
        return -1;
    }
    let count_i = count as i64;
    let limit = match count_i.checked_mul(bucket_ms) {
        Some(l) => l,
        None => return -1,
    };
    if offset >= limit {
        return -1;
    }
    let q = offset / bucket_ms;
    vb_assert!(q * bucket_ms <= offset, div_le, offset, bucket_ms);
    vb_assert!(offset < count_i * bucket_ms, nlin);
    vb_assert!(q * bucket_ms < count_i * bucket_ms, nlin);
    vb_assert!(q < count_i, nlin);
    q
}