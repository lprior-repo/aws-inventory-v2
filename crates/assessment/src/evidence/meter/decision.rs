#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const CODE_DELAYED: u32 = 0;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CODE_MISSING: u32 = 1;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CODE_PARTIAL: u32 = 2;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CODE_IDLE_ZERO: u32 = 3;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CODE_ACTIVE: u32 = 4;
#[cfg_attr(inventory_verus, verus_verify)]
pub const CODE_UNVERIFIED: u32 = 5;

#[derive(Default)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Summary {
    pub present: u32,
    pub duplicates: u32,
    pub conflicts: u32,
    pub latest: Option<i64>,
    pub nonzero: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
enum BucketUpdate {
    New,
    Duplicate,
    Conflict,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
struct BucketTransition {
    bucket: Bucket,
    update: BucketUpdate,
}

#[derive(Clone, Copy, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Bucket {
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

    spec fn bucket_transition(bucket: Bucket, value_bits: u64) -> BucketTransition {
        match bucket {
            Bucket::Empty => BucketTransition {
                bucket: Bucket::Value(value_bits),
                update: BucketUpdate::New,
            },
            Bucket::Value(first) if equal_value(first, value_bits) => BucketTransition {
                bucket: Bucket::Value(first),
                update: BucketUpdate::Duplicate,
            },
            Bucket::Value(_) => BucketTransition {
                bucket: Bucket::Conflict,
                update: BucketUpdate::Conflict,
            },
            Bucket::Conflict => BucketTransition {
                bucket: Bucket::Conflict,
                update: BucketUpdate::Duplicate,
            },
        }
    }

    pub(crate) closed spec fn bucket_after_sample(bucket: Bucket, bits: u64) -> Bucket {
        bucket_transition(bucket, bits).bucket
    }

    pub open spec fn occupied(buckets: Seq<Bucket>) -> int
        decreases buckets.len(),
    {
        if buckets.len() == 0 { 0 }
        else { occupied(buckets.drop_last()) + if buckets.last() == Bucket::Empty { 0int } else { 1int } }
    }

    pub open spec fn all_empty(buckets: Seq<Bucket>) -> bool {
        forall |idx: int| 0 <= idx < buckets.len() ==> buckets[idx] == Bucket::Empty
    }

    pub open spec fn zero_or_empty(bucket: Bucket) -> bool {
        match bucket {
            Bucket::Empty => true,
            Bucket::Value(bits) => bits & 0x7fff_ffff_ffff_ffff == 0,
            Bucket::Conflict => false,
        }
    }

    proof fn zero_is_not_nan(bits: u64)
        requires bits & 0x7fff_ffff_ffff_ffff == 0,
        ensures !nan_bits(bits),
    {
        assert(bits & 0x7ff0_0000_0000_0000u64 == 0) by(bit_vector)
            requires bits & 0x7fff_ffff_ffff_ffffu64 == 0;
    }

    pub open spec fn all_zero_or_empty(buckets: Seq<Bucket>) -> bool {
        forall |idx: int| 0 <= idx < buckets.len() ==> zero_or_empty(buckets[idx])
    }

    pub open spec fn prefix_summary_state(buckets: Seq<Bucket>, summary: Summary) -> bool {
        summary.present as int == occupied(buckets)
            && summary.conflicts <= summary.duplicates
            && (summary.present == 0 ==> summary.latest == None)
            && (summary.present > 0 ==> summary.latest.is_some())
            && (summary.nonzero || all_zero_or_empty(buckets))
    }

    proof fn empty_buckets_have_no_occupancy(buckets: Seq<Bucket>)
        requires all_empty(buckets),
        ensures occupied(buckets) == 0,
        decreases buckets.len(),
    {
        if buckets.len() > 0 {
            let last = buckets.len() - 1;
            assert(buckets.last() == buckets[last]);
            assert(buckets[last] == Bucket::Empty);
            assert(all_empty(buckets.drop_last()));
            empty_buckets_have_no_occupancy(buckets.drop_last());
        }
    }

    proof fn occupied_lower_bound(buckets: Seq<Bucket>, idx: int)
        requires 0 <= idx,
        ensures occupied(buckets) >= 0,
            idx < buckets.len() && buckets[idx] != Bucket::Empty ==> occupied(buckets) > 0,
        decreases buckets.len(),
    {
        if buckets.len() > 0 {
            occupied_lower_bound(buckets.drop_last(), idx);
            if idx == buckets.len() - 1 {
                assert(buckets.last() == buckets[idx]);
            } else if idx < buckets.len() {
                assert(buckets.drop_last()[idx] == buckets[idx]);
            }
        }
    }

    proof fn update_occupied(buckets: Seq<Bucket>, idx: int, value: Bucket)
        requires 0 <= idx < buckets.len(), value != Bucket::Empty,
        ensures occupied(buckets.update(idx, value)) == occupied(buckets)
            + if buckets[idx] == Bucket::Empty { 1int } else { 0int },
        decreases buckets.len(),
    {
        let updated = buckets.update(idx, value);
        if idx == buckets.len() - 1 {
            assert(updated.drop_last() =~= buckets.drop_last());
        } else {
            assert(updated.drop_last() =~= buckets.drop_last().update(idx, value));
            update_occupied(buckets.drop_last(), idx, value);
        }
    }

    proof fn extend_zero_observations(before: Seq<Bucket>, target: int, bits: u64)
        requires 0 <= target < before.len(),
        ensures
            bucket_transition(before[target], bits).bucket != Bucket::Empty,
            all_zero_or_empty(before.update(target, bucket_transition(before[target], bits).bucket))
                <==> all_zero_or_empty(before) && bits & 0x7fff_ffff_ffff_ffff == 0,
    {
        let old = before[target];
        let updated = bucket_transition(old, bits).bucket;
        if let Bucket::Value(first) = old {
            if first & 0x7fff_ffff_ffff_ffff == 0 && bits & 0x7fff_ffff_ffff_ffff == 0 {
                zero_is_not_nan(first);
                zero_is_not_nan(bits);
            }
        }
        assert(zero_or_empty(updated) <==> zero_or_empty(old) && bits & 0x7fff_ffff_ffff_ffff == 0);
        let after = before.update(target, updated);
        assert(after[target] == updated);
        if all_zero_or_empty(before) && bits & 0x7fff_ffff_ffff_ffff == 0 {
            assert forall |i: int| 0 <= i < after.len() implies zero_or_empty(after[i]) by {
                if i != target { assert(after[i] == before[i]); }
            }
        }
        if all_zero_or_empty(after) {
            assert(zero_or_empty(after[target]));
            assert forall |i: int| 0 <= i < before.len() implies zero_or_empty(before[i]) by {
                if i != target { assert(after[i] == before[i]); }
            }
        }
    }

    pub closed spec fn exact_bucket_index(ts: i64, start: i64, bucket_ms: i64, count: int) -> int {
        let offset = ts as int - start as int;
        if bucket_ms <= 0
            || count <= 0
            || offset < 0
            || offset > 9_223_372_036_854_775_807
            || offset >= count * bucket_ms as int
        {
            -1
        } else {
            offset / bucket_ms as int
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.present == 0,
    result.duplicates == 0,
    result.conflicts == 0,
    result.latest == None,
    !result.nonzero,
))]
pub(crate) fn empty_summary() -> Summary {
    Summary {
        present: 0,
        duplicates: 0,
        conflicts: 0,
        latest: None,
        nonzero: false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    final(buckets)@.len() == old(buckets)@.len(),
    all_empty(final(buckets)@),
    occupied(final(buckets)@) == 0,
))]
pub(crate) fn reset_buckets(buckets: &mut [Bucket]) {
    #[cfg(inventory_verus)]
    let length: Ghost<nat> = verus_exec_expr!(Ghost(buckets@.len()));
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= buckets@.len(),
            buckets@.len() == length@,
            forall |idx: int| 0 <= idx < index as int ==> buckets@[idx] == Bucket::Empty,
        decreases buckets@.len() - index,
    ))]
    while index < buckets.len() {
        if let Some(bucket) = buckets.get_mut(index) {
            *bucket = Bucket::Empty;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(all_empty(buckets@));
        empty_buckets_have_no_occupancy(buckets@);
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

#[cfg_attr(inventory_verus, verus_spec(result => requires
    old(buckets)@.len() == window.3 as int,
    prefix_summary_state(old(buckets)@, prior),
    prior.present < u32::MAX,
    prior.duplicates < u32::MAX,
    ensures
    result.is_some() <==> ts <= window.1 && exact_bucket_index(ts, window.0, window.2, window.3 as int) >= 0,
    match result {
        None => ts > window.1 || exact_bucket_index(ts, window.0, window.2, window.3 as int) < 0,
        Some(next) => {
            let index = exact_bucket_index(ts, window.0, window.2, window.3 as int);
            &&& ts <= window.1
            &&& 0 <= index < window.3
            &&& final(buckets)@.len() == old(buckets)@.len()
            &&& final(buckets)@ == old(buckets)@.update(index, final(buckets)@[index])
            &&& final(buckets)@[index] == bucket_after_sample(old(buckets)@[index], bits)
            &&& final(buckets)@[index] != Bucket::Empty
            &&& (all_zero_or_empty(final(buckets)@) <==>
                all_zero_or_empty(old(buckets)@) && bits & 0x7fff_ffff_ffff_ffff == 0)
            &&& next.present as int + next.duplicates == prior.present as int + prior.duplicates + 1
            &&& next.duplicates as int == prior.duplicates as int
                + if old(buckets)@[index] != Bucket::Empty { 1int } else { 0int }
            &&& next.conflicts as int == prior.conflicts as int
                + if old(buckets)@[index] != Bucket::Conflict && final(buckets)@[index] == Bucket::Conflict { 1int } else { 0int }
            &&& next.nonzero == (prior.nonzero || (bits & 0x7fff_ffff_ffff_ffff != 0))
            &&& next.latest == Some(match prior.latest {
                Some(last) if last > ts => last,
                _ => ts,
            })
            &&& prefix_summary_state(final(buckets)@, next)
        }
    },
))]
pub(crate) fn record_sample(
    buckets: &mut [Bucket],
    prior: Summary,
    window: (i64, i64, i64, u32),
    ts: i64,
    bits: u64,
) -> Option<Summary> {
    let (start, end, width, count) = window;
    if ts > end {
        return None;
    }
    let index = bucket_index(ts, start, width, count);
    if index < 0 {
        return None;
    }
    let Ok(converted_index) = usize::try_from(index) else {
        return None;
    };
    #[cfg(inventory_verus)]
    let previous: Ghost<Seq<Bucket>> = verus_exec_expr!(Ghost(buckets@));
    let bucket = buckets.get_mut(converted_index)?;
    let (updated, next) = observe(prior, *bucket, ts, bits);
    *bucket = updated;
    #[cfg(inventory_verus)]
    proof! {
        let before = previous@;
        let after = before.update(index as int, updated);
        assert(updated == bucket_after_sample(before[index as int], bits));
        assert(buckets@ == after);
        extend_zero_observations(before, index as int, bits);
        update_occupied(before, index as int, updated);
        occupied_lower_bound(after, index as int);
        assert(after[index as int] == updated);
        assert(next.present as int == occupied(after));
        assert(next.present > 0);
        assert(prefix_summary_state(after, next));
    }
    Some(next)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == bucket_transition(prior_bucket, value_bits).bucket,
    result.1.nonzero == (prior_summary.nonzero || (value_bits & 0x7fff_ffff_ffff_ffff != 0)),
    result.1.latest == Some(match prior_summary.latest {
        Some(last) if last > ts => last,
        _ => ts,
    }),
    result.1.present as int == prior_summary.present as int + (if bucket_transition(prior_bucket, value_bits).update == BucketUpdate::New && prior_summary.present < u32::MAX { 1int } else { 0int }),
    result.1.duplicates as int == prior_summary.duplicates as int + (if bucket_transition(prior_bucket, value_bits).update != BucketUpdate::New && prior_summary.duplicates < u32::MAX { 1int } else { 0int }),
    result.1.conflicts as int == prior_summary.conflicts as int + (if bucket_transition(prior_bucket, value_bits).update == BucketUpdate::Conflict && prior_summary.conflicts < u32::MAX { 1int } else { 0int }),
))]
fn observe(
    prior_summary: Summary,
    prior_bucket: Bucket,
    ts: i64,
    value_bits: u64,
) -> (Bucket, Summary) {
    let transition = transition_bucket(prior_bucket, value_bits);
    let mut next_summary = prior_summary;
    next_summary.latest = Some(match next_summary.latest {
        Some(last) if last > ts => last,
        _ => ts,
    });
    next_summary.nonzero = next_summary.nonzero || (value_bits & 0x7fff_ffff_ffff_ffff != 0);
    match transition.update {
        BucketUpdate::New => next_summary.present = next_summary.present.saturating_add(1),
        BucketUpdate::Duplicate => {
            next_summary.duplicates = next_summary.duplicates.saturating_add(1)
        }
        BucketUpdate::Conflict => {
            next_summary.duplicates = next_summary.duplicates.saturating_add(1);
            next_summary.conflicts = next_summary.conflicts.saturating_add(1);
        }
    }
    (transition.bucket, next_summary)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.bucket == bucket_transition(prior_bucket, value_bits).bucket,
    result.update == bucket_transition(prior_bucket, value_bits).update,
))]
fn transition_bucket(prior_bucket: Bucket, value_bits: u64) -> BucketTransition {
    match prior_bucket {
        Bucket::Empty => BucketTransition {
            bucket: Bucket::Value(value_bits),
            update: BucketUpdate::New,
        },
        Bucket::Value(first) if same_value_bits(first, value_bits) => BucketTransition {
            bucket: Bucket::Value(first),
            update: BucketUpdate::Duplicate,
        },
        Bucket::Value(_) => BucketTransition {
            bucket: Bucket::Conflict,
            update: BucketUpdate::Conflict,
        },
        Bucket::Conflict => BucketTransition {
            bucket: Bucket::Conflict,
            update: BucketUpdate::Duplicate,
        },
    }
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
            let late = if summary.present == expected {
                last_included as int + 1 < watermark as int - lag as int
            } else {
                match summary.latest {
                    Some(last) => (last as int) < watermark as int - lag as int,
                    None => false,
                }
            };
            &&& missing as int + summary.present as int == expected as int
            &&& code <= CODE_UNVERIFIED
            &&& (code == CODE_UNVERIFIED <==> !trusted)
            &&& (code == CODE_DELAYED <==> trusted && late)
            &&& (code == CODE_MISSING <==> trusted && !late && summary.present == 0)
            &&& (code == CODE_PARTIAL <==> trusted && !late && 0 < summary.present
                && (summary.present < expected || (watermark <= last_included && !summary.nonzero)))
            &&& (code == CODE_IDLE_ZERO <==> trusted && !late && watermark > last_included
                && summary.present == expected && !summary.nonzero)
            &&& (summary.present < expected || watermark <= last_included ==> code != CODE_IDLE_ZERO)
            &&& (code == CODE_ACTIVE <==> trusted && !late && summary.present == expected && summary.nonzero)
        },
    },
))]
pub(crate) fn classify_summary(
    summary: &Summary,
    expected: u32,
    watermark: i64,
    lag: i64,
    last_included: i64,
    trusted: bool,
) -> Option<(u32, u32)> {
    let missing = expected.checked_sub(summary.present)?;
    if !trusted {
        let code = classify_code(&CodeInputs {
            trusted,
            lagging: false,
            missing,
            present: summary.present,
            all_zero: !summary.nonzero,
            watermark,
            last_included,
        });
        return Some((code, missing));
    }
    let late = if missing == 0 {
        last_included < watermark.checked_sub(lag)?.checked_sub(1)?
    } else if let Some(last) = summary.latest {
        last < watermark.checked_sub(lag)?
    } else {
        false
    };
    Some((
        classify_code(&CodeInputs {
            trusted,
            lagging: late,
            missing,
            present: summary.present,
            all_zero: !summary.nonzero,
            watermark,
            last_included,
        }),
        missing,
    ))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(trusted: bool, lagging: bool, missing: int, present: int, all_zero: bool, watermark: int, last_included: int))]
#[derive(Clone, Copy)]
struct CodeInputs {
    #[cfg_attr(flux, flux::field(bool[trusted]))]
    trusted: bool,
    #[cfg_attr(flux, flux::field(bool[lagging]))]
    lagging: bool,
    #[cfg_attr(flux, flux::field(u32[missing]))]
    missing: u32,
    #[cfg_attr(flux, flux::field(u32[present]))]
    present: u32,
    #[cfg_attr(flux, flux::field(bool[all_zero]))]
    all_zero: bool,
    #[cfg_attr(flux, flux::field(i64[watermark]))]
    watermark: i64,
    #[cfg_attr(flux, flux::field(i64[last_included]))]
    last_included: i64,
}

#[cfg_attr(flux, flux::sig(
    fn(input: &CodeInputs[@t, @l, @m, @p, @z, @w, @i])
        -> u32[if !t { 5 }
            else if l { 0 }
            else if p == 0 { 1 }
            else if m > 0 || (z && w <= i) { 2 }
            else if z { 3 }
            else { 4 }]
))]
#[cfg_attr(inventory_verus, verus_spec(code => ensures
    code <= CODE_UNVERIFIED,
    (code == CODE_UNVERIFIED <==> !input.trusted),
    (code == CODE_DELAYED <==> input.trusted && input.lagging),
    (code == CODE_MISSING <==> input.trusted && !input.lagging && input.present == 0),
    (code == CODE_PARTIAL <==> input.trusted && !input.lagging && input.present > 0
        && (input.missing > 0 || (input.all_zero && input.watermark <= input.last_included))),
    (code == CODE_IDLE_ZERO <==> input.trusted && !input.lagging && input.present > 0
        && input.missing == 0 && input.all_zero && input.watermark > input.last_included),
    (code == CODE_ACTIVE <==> input.trusted && !input.lagging && input.present > 0
        && input.missing == 0 && !input.all_zero),
))]
fn classify_code(input: &CodeInputs) -> u32 {
    if !input.trusted {
        return CODE_UNVERIFIED;
    }
    if input.lagging {
        return CODE_DELAYED;
    }
    if input.present == 0 {
        return CODE_MISSING;
    }
    if input.missing > 0
        || (input.all_zero && !watermark_closes_window(input.watermark, input.last_included))
    {
        return CODE_PARTIAL;
    }
    if input.all_zero {
        return CODE_IDLE_ZERO;
    }
    CODE_ACTIVE
}

#[cfg_attr(
    flux,
    flux::sig(fn(watermark: i64, last_included: i64) -> bool[watermark > last_included])
)]
#[cfg_attr(inventory_verus, verus_spec(closed => ensures closed == (watermark > last_included),))]
pub(crate) fn watermark_closes_window(watermark: i64, last_included: i64) -> bool {
    watermark > last_included
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(expected: usize, actual: usize) -> bool[expected == actual]
    )
)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == (expected == actual),))]
pub(crate) fn scratch_matches(expected: usize, actual: usize) -> bool {
    expected == actual
}

#[cfg_attr(inventory_verus, verus_spec(idx => ensures
    idx == exact_bucket_index(ts, start, bucket_ms, count as int),
    idx == -1 || 0 <= idx < count,
))]
#[must_use]
pub fn bucket_index(ts: i64, start: i64, bucket_ms: i64, count: u32) -> i64 {
    bounded_bucket(ts, start, bucket_ms, i64::from(count))
}

#[cfg_attr(
    flux,
    flux::sig(
        fn(ts: i64, start: i64, bucket_ms: i64, count: i64)
            -> i64{idx: idx == -1 || (bucket_ms > 0 && count > 0 && 0 <= idx && idx < count)}
    )
)]
#[cfg_attr(inventory_verus, verus_spec(idx => ensures
    idx == exact_bucket_index(ts, start, bucket_ms, count as int),
    idx == -1 || 0 <= idx < count,
))]
fn bounded_bucket(ts: i64, start: i64, bucket_ms: i64, count: i64) -> i64 {
    if bucket_ms <= 0 || count <= 0 {
        return -1;
    }
    let offset = match ts.checked_sub(start) {
        Some(offset) => offset,
        None => return -1,
    };
    if offset < 0 {
        return -1;
    }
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
    match offset.checked_div(bucket_ms) {
        Some(index) if index >= 0 && index < count => index,
        _ => -1,
    }
}
