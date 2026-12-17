#[cfg(inventory_verus)]
use vstd::prelude::*;

pub const CODE_DELAYED: u32 = 0;
pub const CODE_MISSING: u32 = 1;
pub const CODE_PARTIAL: u32 = 2;
pub const CODE_IDLE_ZERO: u32 = 3;
pub const CODE_ACTIVE: u32 = 4;

#[derive(Default)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct Summary {
    pub(crate) present: u32,
    pub(crate) duplicates: u32,
    pub(crate) conflicts: u32,
    latest: Option<i64>,
    nonzero: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum BucketUpdate {
    New,
    Duplicate,
    Conflict,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum Bucket {
    Empty,
    Value(u64),
    Conflict,
}

#[cfg(inventory_verus)]
verus! {
    spec fn nan_bits(bits: u64) -> bool {
        bits & 0x7ff0_0000_0000_0000 == 0x7ff0_0000_0000_0000
            && bits & 0x000f_ffff_ffff_ffff != 0
    }

    spec fn equal_value(left: u64, right: u64) -> bool {
        !nan_bits(left) && !nan_bits(right)
            && (left == right
                || (left & 0x7fff_ffff_ffff_ffff == 0
                    && right & 0x7fff_ffff_ffff_ffff == 0))
    }

    spec fn has_conflicting_value(bucket: Bucket, value_bits: u64) -> bool {
        match bucket {
            Bucket::Value(first) => !equal_value(first, value_bits),
            Bucket::Empty | Bucket::Conflict => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(is_nan => ensures is_nan == nan_bits(bits),))]
fn is_nan_bits(bits: u64) -> bool {
    bits & 0x7ff0_0000_0000_0000 == 0x7ff0_0000_0000_0000 && bits & 0x000f_ffff_ffff_ffff != 0
}

#[cfg_attr(inventory_verus, verus_spec(same => ensures same == equal_value(left, right),))]
fn same_value_bits(left: u64, right: u64) -> bool {
    !is_nan_bits(left)
        && !is_nan_bits(right)
        && (left == right
            || (left & 0x7fff_ffff_ffff_ffff == 0 && right & 0x7fff_ffff_ffff_ffff == 0))
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (summary.present == present
        && summary.duplicates == duplicates
        && summary.conflicts == conflicts
        && summary.latest == latest
        && summary.nonzero == nonzero),
))]
pub(crate) fn matches_fold(
    summary: &Summary,
    present: u32,
    duplicates: u32,
    conflicts: u32,
    latest: Option<i64>,
    nonzero: bool,
) -> bool {
    summary.present == present
        && summary.duplicates == duplicates
        && summary.conflicts == conflicts
        && summary.latest == latest
        && summary.nonzero == nonzero
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == match prior_bucket {
        Bucket::Empty => Bucket::Value(value_bits),
        Bucket::Value(first) if equal_value(first, value_bits) => Bucket::Value(first),
        Bucket::Value(_) => Bucket::Conflict,
        Bucket::Conflict => Bucket::Conflict,
    },
    result.1.nonzero == (prior_summary.nonzero || (value_bits & 0x7fff_ffff_ffff_ffff != 0)),
    result.1.latest == Some(match prior_summary.latest {
        Some(last) if last > ts => last,
        _ => ts,
    }),
    result.1.present as int == prior_summary.present as int + (if prior_bucket == Bucket::Empty && prior_summary.present < u32::MAX { 1int } else { 0int }),
    result.1.duplicates as int == prior_summary.duplicates as int + (if prior_bucket != Bucket::Empty && prior_summary.duplicates < u32::MAX { 1int } else { 0int }),
    result.1.conflicts as int == prior_summary.conflicts as int + (if has_conflicting_value(prior_bucket, value_bits) && prior_summary.conflicts < u32::MAX { 1int } else { 0int }),
))]
pub(crate) fn observe(
    prior_summary: Summary,
    prior_bucket: Bucket,
    ts: i64,
    value_bits: u64,
) -> (Bucket, Summary) {
    let (next_bucket, update) = match prior_bucket {
        Bucket::Empty => (Bucket::Value(value_bits), BucketUpdate::New),
        Bucket::Value(first) if same_value_bits(first, value_bits) => {
            (Bucket::Value(first), BucketUpdate::Duplicate)
        }
        Bucket::Value(_) => (Bucket::Conflict, BucketUpdate::Conflict),
        Bucket::Conflict => (Bucket::Conflict, BucketUpdate::Duplicate),
    };
    let mut next_summary = prior_summary;
    next_summary.latest = Some(match next_summary.latest {
        Some(last) if last > ts => last,
        _ => ts,
    });
    next_summary.nonzero = next_summary.nonzero || (value_bits & 0x7fff_ffff_ffff_ffff != 0);
    match update {
        BucketUpdate::New => next_summary.present = next_summary.present.saturating_add(1),
        BucketUpdate::Duplicate => {
            next_summary.duplicates = next_summary.duplicates.saturating_add(1)
        }
        BucketUpdate::Conflict => {
            next_summary.duplicates = next_summary.duplicates.saturating_add(1);
            next_summary.conflicts = next_summary.conflicts.saturating_add(1);
        }
    }
    (next_bucket, next_summary)
}

#[cfg_attr(inventory_verus, verus_spec(result => requires
    lag >= 0 && lag <= 604_800_000,
    -254_000_000_000_000 <= watermark <= 254_000_000_000_000,
    expected > 0,
    ensures
    result.is_some() == (summary.present <= expected),
    match result {
        None => summary.present > expected,
        Some((code, missing)) => {
            let late = match summary.latest {
                Some(last) => last < watermark - lag,
                None => false,
            };
            &&& missing as int + summary.present as int == expected as int
            &&& (code == 0 <==> late)
            &&& (code == 1 <==> !late && summary.present == 0)
            &&& (code == 2 <==> !late && 0 < summary.present < expected)
            &&& (code == 3 <==> !late && summary.present == expected && !summary.nonzero)
            &&& (code == 4 <==> !late && summary.present == expected && summary.nonzero)
            &&& (summary.present < expected ==> code != 3)
        },
    },
))]
pub(crate) fn classify_summary(
    summary: &Summary,
    expected: u32,
    watermark: i64,
    lag: i64,
) -> Option<(u32, u32)> {
    let missing = expected.checked_sub(summary.present)?;
    let cutoff = watermark.checked_sub(lag)?;
    let late = match summary.latest {
        Some(last) => last < cutoff,
        None => false,
    };
    Some((
        classify_code(late, missing, summary.present, !summary.nonzero),
        missing,
    ))
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(lagging: bool, missing: u32, present: u32, all_zero: bool) -> u32
            [if lagging { 0 } else if present == 0 { 1 } else if missing > 0 { 2 } else if all_zero { 3 } else { 4 }]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(
        status_code =>
        ensures
            status_code == 0 <==> lagging,
            status_code == 1 <==> !lagging && present == 0,
            status_code == 2 <==> !lagging && missing > 0 && present > 0,
            status_code == 3 <==> !lagging && missing == 0 && present > 0 && all_zero,
            status_code == 4 <==> !lagging && missing == 0 && present > 0 && !all_zero,
            missing > 0 ==> status_code != 3,
            present == 0 ==> status_code != 3
    )
)]
pub(crate) fn classify_code(lagging: bool, missing: u32, present: u32, all_zero: bool) -> u32 {
    if lagging {
        return 0;
    }
    if present == 0 {
        return 1;
    }
    if missing > 0 {
        return 2;
    }
    if all_zero { 3 } else { 4 }
}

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
    bounded_bucket(ts, start, bucket_ms, i64::from(count))
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(ts: i64, start: i64, bucket_ms: i64, count: i64)
            -> i64{idx: idx == -1 || (0 <= idx && idx < count)}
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
fn bounded_bucket(ts: i64, start: i64, bucket_ms: i64, count: i64) -> i64 {
    let offset = match ts.checked_sub(start) {
        Some(offset) => offset,
        None => return -1,
    };
    #[cfg(inventory_verus)]
    proof! {
        use vstd::arithmetic::div_mod::{lemma_fundamental_div_mod, lemma_mod_bound};
        lemma_fundamental_div_mod(offset as int, bucket_ms as int);
        lemma_mod_bound(offset as int, bucket_ms as int);
        let quotient = (offset as int) / (bucket_ms as int);
        let remainder = (offset as int) % (bucket_ms as int);
        assert(quotient * bucket_ms <= offset < (quotient + 1) * bucket_ms) by (nonlinear_arith)
            requires 0 <= remainder < bucket_ms, offset == bucket_ms * quotient + remainder;
        assert((quotient < count) == (offset < count * bucket_ms)) by (nonlinear_arith)
            requires bucket_ms > 0, quotient * bucket_ms <= offset < (quotient + 1) * bucket_ms;
    }
    if offset < 0 {
        return -1;
    }
    match offset.checked_div(bucket_ms) {
        Some(index) if index >= 0 && index < count => index,
        _ => -1,
    }
}
