use super::super::{
    IndexedRate, PriceInstant,
    decision::{TierRange, close_rate_successor, date_key},
};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct DatedTier {
    pub(super) tier: TierRange,
    pub(super) starts_on: PriceInstant,
    pub(super) index: Option<usize>,
    pub(super) rank: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
pub(super) struct TierSlot {
    pub(super) row: Option<usize>,
    pub(super) extent: u128,
}

#[derive(Clone, Copy)]
struct RankSpan {
    low: usize,
    high: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) enum Cutover {
    Done,
    Duplicate,
    Conflict,
    InvalidDate,
    Malformed,
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn range_valid(range: TierRange) -> bool {
        range.begin >= 0 && range.end.is_none_or(|end| end >= 0 && end > range.begin)
    }

    spec fn ends_by(range: TierRange, begin: i128) -> bool {
        range.end.is_some() && range.end.unwrap() <= begin
    }

    spec fn range_overlaps(left: TierRange, right: TierRange) -> bool {
        !ends_by(left, right.begin) && !ends_by(right, left.begin)
    }

    spec fn tier_extent(tier: TierRange) -> int {
        match tier.end {
        Some(end) => end as int,
        None => i128::MAX as int + 1,
        }
    }

    proof fn extent_excludes(tier: TierRange, begin: i128)
        ensures ends_by(tier, begin) == (tier_extent(tier) <= begin),
    {
        assert((begin as int) <= i128::MAX as int);
    }

    spec fn row_extent(group: Seq<DatedTier>, row: Option<usize>) -> int {
        match row {
            Some(row) => tier_extent(group[row as int].tier),
            None => 0,
        }
    }

    pub(super) closed spec fn pivot(low: int, high: int) -> int {
        low + (high - low) / 2
    }

    spec fn max_of(a: int, b: int) -> int {
        if a >= b { a } else { b }
    }

    spec fn extent(slots: Seq<TierSlot>, low: int, high: int) -> int {
        if low < high { slots[pivot(low, high)].extent as int } else { 0 }
    }

    spec fn summary(group: Seq<DatedTier>, slots: Seq<TierSlot>, low: int, high: int) -> bool
        decreases high - low,
    {
        if low < high {
            let m = pivot(low, high);
            &&& (slots[m].row.is_none() || slots[m].row.unwrap() < group.len())
            &&& slots[m].extent == max_of(row_extent(group, slots[m].row),
                max_of(extent(slots, low, m), extent(slots, m + 1, high)))
            &&& summary(group, slots, low, m)
            &&& summary(group, slots, m + 1, high)
        } else {
            true
        }
    }

    proof fn summary_unchanged(group: Seq<DatedTier>, before: Seq<TierSlot>, after: Seq<TierSlot>, low: int, high: int)
        requires
            0 <= low <= high <= before.len() == after.len(),
            summary(group, before, low, high),
            forall|i: int| low <= i < high ==> (#[trigger] after[i]) == before[i],
        ensures summary(group, after, low, high),
        decreases high - low,
    {
        if low < high {
            let m = pivot(low, high);
            assert(after[m] == before[m]);
            if low < m { assert(after[pivot(low, m)] == before[pivot(low, m)]); }
            if m + 1 < high { assert(after[pivot(m + 1, high)] == before[pivot(m + 1, high)]); }
            summary_unchanged(group, before, after, low, m);
            summary_unchanged(group, before, after, m + 1, high);
        }
    }

    proof fn empty_summary(group: Seq<DatedTier>, slots: Seq<TierSlot>, low: int, high: int)
        requires
            0 <= low <= high <= slots.len(),
            forall|i: int| low <= i < high ==> (#[trigger] slots[i]).row.is_none() && slots[i].extent == 0,
        ensures summary(group, slots, low, high),
        decreases high - low,
    {
        if low < high {
            let m = pivot(low, high);
            assert(slots[m].row.is_none() && slots[m].extent == 0);
            if low < m { assert(slots[pivot(low, m)].extent == 0); }
            if m + 1 < high { assert(slots[pivot(m + 1, high)].extent == 0); }
            empty_summary(group, slots, low, m);
            empty_summary(group, slots, m + 1, high);
        }
    }

    proof fn extent_bounds(group: Seq<DatedTier>, slots: Seq<TierSlot>, low: int, high: int, rank: int)
        requires
            0 <= low <= rank < high <= slots.len(),
            summary(group, slots, low, high),
        ensures row_extent(group, slots[rank].row) <= extent(slots, low, high),
        decreases high - low,
    {
        let m = pivot(low, high);
        if rank < m {
            extent_bounds(group, slots, low, m, rank);
        } else if rank > m {
            extent_bounds(group, slots, m + 1, high, rank);
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(m =>
    requires low < high,
    ensures low <= m < high, m == pivot(low as int, high as int),
))]
pub(super) fn middle(low: usize, high: usize) -> usize {
    low.saturating_add(high.saturating_sub(low) / 2)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(end =>
    requires range_valid(*tier),
    ensures end as int == tier_extent(*tier),
))]
fn end_bound(tier: &TierRange) -> u128 {
    match tier.end {
        Some(end) => end.unsigned_abs(),
        None => i128::MIN.unsigned_abs(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires low <= high <= slots.len(),
    ensures result == extent(slots@, low as int, high as int),
))]
fn subtree_extent(slots: &[TierSlot], low: usize, high: usize) -> u128 {
    if low < high {
        match slots.get(middle(low, high)) {
            Some(slot) => slot.extent,
            None => 0,
        }
    } else {
        0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        row.is_none() || row.unwrap() < group.len(),
        row.is_none() || range_valid(group@[row.unwrap() as int].tier),
    ensures result as int == row_extent(group@, row),
))]
fn own_extent(group: &[DatedTier], row: Option<usize>) -> u128 {
    match row {
        Some(index) => match group.get(index) {
            Some(rate) => end_bound(&rate.tier),
            None => 0,
        },
        None => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        span.low <= span.high <= slots.len(),
        summary(group@, slots@, span.low as int, span.high as int),
        ordered_rows(group@, slots@.len() as int),
    ensures
        result.is_some() ==> {
            let r = result.unwrap() as int;
            span.low <= r < span.high && start <= r && row_extent(group@, slots@[r].row) > threshold
                && forall|i: int| span.low <= i < r && start <= i
                    ==> row_extent(group@, (#[trigger] slots@[i]).row) <= threshold
        },
        result.is_none() ==> forall|i: int| span.low <= i < span.high && start <= i
            ==> row_extent(group@, (#[trigger] slots@[i]).row) <= threshold,
    decreases span.high - span.low,
))]
fn first_above(
    group: &[DatedTier],
    slots: &[TierSlot],
    span: &RankSpan,
    start: usize,
    threshold: u128,
) -> Option<usize> {
    let low = span.low;
    let high = span.high;
    if low >= high || start >= high {
        return None;
    }
    if subtree_extent(slots, low, high) <= threshold {
        #[cfg(inventory_verus)]
        proof! {
            assert forall|i: int| low <= i < high implies row_extent(group@, (#[trigger] slots@[i]).row) <= threshold by {
                extent_bounds(group@, slots@, low as int, high as int, i);
            }
        }
        return None;
    }
    let m = middle(low, high);
    let left = if start < m {
        first_above(group, slots, &RankSpan { low, high: m }, start, threshold)
    } else {
        None
    };
    if let Some(rank) = left {
        return Some(rank);
    }
    let row = slot_row(slots, m);
    if start <= m && own_extent(group, row) > threshold {
        return Some(m);
    }
    let result = first_above(
        group,
        slots,
        &RankSpan {
            low: m.saturating_add(1),
            high,
        },
        start,
        threshold,
    );
    #[cfg(inventory_verus)]
    proof! {
        let stop = if result.is_some() { result.unwrap() as int } else { high as int };
        assert forall|i: int| low <= i < stop && start <= i
            implies row_extent(group@, (#[trigger] slots@[i]).row) <= threshold by {
            if i < m { assert(left.is_none() && start < m); }
            if i == m { assert(row_extent(group@, row) <= threshold); }
            if i > m { assert(m as int + 1 <= i); }
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(row =>
    requires rank < slots.len(),
    ensures row == slots@[rank as int].row,
))]
fn slot_row(slots: &[TierSlot], rank: usize) -> Option<usize> {
    match slots.get(rank) {
        Some(slot) => slot.row,
        None => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ =>
    requires rank < old(slots)@.len(),
    ensures final(slots)@ == old(slots)@.update(rank as int, *slot),
))]
fn write_slot(slots: &mut [TierSlot], rank: usize, slot: &TierSlot) {
    if let Some(target) = slots.get_mut(rank) {
        *target = *slot;
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(_ =>
    requires
        span.low <= rank < span.high <= old(slots)@.len(),
        row.is_none() || row.unwrap() < group.len(),
        summary(group@, old(slots)@, span.low as int, span.high as int),
        ordered_rows(group@, old(slots)@.len() as int),
    ensures
        final(slots)@.len() == old(slots)@.len(),
        summary(group@, final(slots)@, span.low as int, span.high as int),
        final(slots)@[rank as int].row == row,
        forall|i: int| 0 <= i < old(slots)@.len() && i != rank
            ==> (#[trigger] final(slots)@[i]).row == old(slots)@[i].row,
        forall|i: int| 0 <= i < old(slots)@.len() && (i < span.low || span.high <= i)
            ==> (#[trigger] final(slots)@[i]) == old(slots)@[i],
    decreases span.high - span.low,
))]
fn set_row(
    group: &[DatedTier],
    slots: &mut [TierSlot],
    span: &RankSpan,
    rank: usize,
    row: Option<usize>,
) {
    let low = span.low;
    let high = span.high;
    #[cfg(inventory_verus)]
    let before: Ghost<Seq<TierSlot>> = verus_exec_expr!(Ghost(slots@));
    let m = middle(low, high);
    let right = m.saturating_add(1);
    let root = if rank < m {
        set_row(group, slots, &RankSpan { low, high: m }, rank, row);
        #[cfg(inventory_verus)]
        proof! { summary_unchanged(group@, before@, slots@, right as int, high as int); }
        slot_row(slots, m)
    } else if rank > m {
        set_row(group, slots, &RankSpan { low: right, high }, rank, row);
        #[cfg(inventory_verus)]
        proof! { summary_unchanged(group@, before@, slots@, low as int, m as int); }
        slot_row(slots, m)
    } else {
        row
    };
    let left_extent = subtree_extent(slots, low, m);
    let right_extent = subtree_extent(slots, right, high);
    let own = own_extent(group, root);
    let children = if left_extent >= right_extent {
        left_extent
    } else {
        right_extent
    };
    let maximum = if own >= children { own } else { children };
    #[cfg(inventory_verus)]
    let before_root: Ghost<Seq<TierSlot>> = verus_exec_expr!(Ghost(slots@));
    write_slot(
        slots,
        m,
        &TierSlot {
            row: root,
            extent: maximum,
        },
    );
    #[cfg(inventory_verus)]
    proof! {
        summary_unchanged(group@, before_root@, slots@, low as int, m as int);
        summary_unchanged(group@, before_root@, slots@, right as int, high as int);
        assert(extent(slots@, low as int, m as int) == left_extent) by {
            if low < m { assert(slots@[pivot(low as int, m as int)] == before_root@[pivot(low as int, m as int)]); }
        }
        assert(extent(slots@, right as int, high as int) == right_extent) by {
            if right < high { assert(slots@[pivot(right as int, high as int)] == before_root@[pivot(right as int, high as int)]); }
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn date(row: DatedTier) -> int {
        row.starts_on.ordered_key()
    }

    pub(super) closed spec fn start_at(rates: Seq<IndexedRate>, index: usize) -> PriceInstant {
        rates[index as int].effective.dates.bounds().0
    }

    pub(super) closed spec fn end_at(rates: Seq<IndexedRate>, index: usize) -> Option<PriceInstant> {
        rates[index as int].effective.dates.bounds().1
    }

    spec fn overlap(group: Seq<DatedTier>, prior: int, next: int) -> bool {
        range_overlaps(group[prior].tier, group[next].tier)
    }

    #[verifier::opaque]
    spec fn clear_through(group: Seq<DatedTier>, prior: int, stop: int) -> bool {
        forall|next: int| prior < next < stop ==> !(#[trigger] overlap(group, prior, next))
    }

    proof fn extend_clear(group: Seq<DatedTier>, prior: int, next: int)
        requires 0 <= prior < next < group.len(),
        ensures clear_through(group, prior, next + 1)
            == (clear_through(group, prior, next) && !overlap(group, prior, next)),
    {
        reveal(clear_through);
        if clear_through(group, prior, next + 1) {
            assert(!overlap(group, prior, next));
            assert forall|k: int| prior < k < next implies !(#[trigger] overlap(group, prior, k)) by {};
        } else if clear_through(group, prior, next) && !overlap(group, prior, next) {
            assert forall|k: int| prior < k < next + 1 implies !(#[trigger] overlap(group, prior, k)) by {
                if k < next { assert(!overlap(group, prior, k)); }
            }
        }
    }

    spec fn first_cutover(group: Seq<DatedTier>, prior: int, next: int, stop: int) -> bool {
        prior < next < stop && date(group[prior]) < date(group[next])
            && overlap(group, prior, next) && clear_through(group, prior, next)
    }

    pub(super) closed spec fn disjoint_on_same_date(group: Seq<DatedTier>, stop: int) -> bool {
        forall|i: int, j: int| 0 <= i < j < stop && date(group[i]) == date(group[j])
            ==> !(#[trigger] overlap(group, i, j))
    }

    spec fn exact_end(group: Seq<DatedTier>, prior: int, stop: int, end: Option<PriceInstant>) -> bool {
        match end {
            None => clear_through(group, prior, stop),
            Some(date) => exists|next: int| #[trigger] first_cutover(group, prior, next, stop)
                && group[next].starts_on == date,
        }
    }

    proof fn advance_end(group: Seq<DatedTier>, prior: int, next: int, end: Option<PriceInstant>)
        requires
            0 <= prior < next < group.len(),
            exact_end(group, prior, next, end),
            end.is_some() || !overlap(group, prior, next),
        ensures exact_end(group, prior, next + 1, end),
    {
        if end.is_some() {
            let hit = choose|hit: int| #[trigger] first_cutover(group, prior, hit, next)
                && group[hit].starts_on == end.unwrap();
            assert(first_cutover(group, prior, hit, next + 1));
        } else {
            extend_clear(group, prior, next);
        }
    }

    pub(super) closed spec fn ordered_rows(group: Seq<DatedTier>, slots: int) -> bool {
        &&& forall|i: int| 0 <= i < group.len() ==> (#[trigger] group[i]).rank < slots
            && range_valid(group[i].tier)
        &&& forall|i: int, j: int| 0 <= i < j < group.len()
            ==> date(#[trigger] group[i]) <= date(#[trigger] group[j])
        &&& forall|i: int, j: int| 0 <= i < group.len() && 0 <= j < group.len()
            && (#[trigger] group[i]).rank <= (#[trigger] group[j]).rank
            ==> group[i].tier.begin <= group[j].tier.begin
    }

    pub(super) closed spec fn index_layout(group: Seq<DatedTier>, rates: Seq<IndexedRate>, indexed: bool) -> bool {
        !indexed || (
            (forall|i: int| 0 <= i < group.len() ==> (#[trigger] group[i]).index.is_some()
                && group[i].index.unwrap() < rates.len()
                && start_at(rates, group[i].index.unwrap()) == group[i].starts_on)
            && (forall|i: int, j: int| 0 <= i < j < group.len()
                ==> (#[trigger] group[i]).index != (#[trigger] group[j]).index)
        )
    }

    pub(super) closed spec fn frame(before: Seq<IndexedRate>, after: Seq<IndexedRate>, group: Seq<DatedTier>, indexed: bool) -> bool {
        before.len() == after.len()
            && (forall|k: int| 0 <= k < before.len() && (!indexed || !(exists|i: int|
                0 <= i < group.len() && (#[trigger] group[i]).index == Some(k as usize)))
                ==> (#[trigger] after[k]) == before[k])
    }

    proof fn compose_frame(before: Seq<IndexedRate>, middle: Seq<IndexedRate>, after: Seq<IndexedRate>, group: Seq<DatedTier>, indexed: bool)
        requires frame(before, middle, group, indexed), frame(middle, after, group, indexed),
        ensures frame(before, after, group, indexed),
    {
        assert forall|k: int| 0 <= k < before.len() && (!indexed || !(exists|i: int|
            0 <= i < group.len() && (#[trigger] group[i]).index == Some(k as usize)))
            implies (#[trigger] after[k]) == before[k] by {
            assert(after[k] == middle[k]);
        }
    }

    proof fn preserve_cutover_rows(
        group: Seq<DatedTier>, before: Seq<IndexedRate>, after: Seq<IndexedRate>, prior: int, next: int, indexed: bool,
    )
        requires
            0 <= prior < next < group.len(), index_layout(group, before, indexed),
            before.len() == after.len(),
            indexed ==> after[group[prior].index.unwrap() as int].effective.dates.bounds()
                == (group[prior].starts_on, Some(group[next].starts_on)),
            forall|k: int| 0 <= k < before.len() && (!indexed || k != group[prior].index.unwrap())
                ==> (#[trigger] after[k]) == before[k],
        ensures
            index_layout(group, after, indexed), frame(before, after, group, indexed),
            indexed ==> forall|i: int| 0 <= i < group.len() ==> {
                let k = (#[trigger] group[i]).index.unwrap();
                end_at(after, k) == if i == prior { Some(group[next].starts_on) } else { end_at(before, k) }
            },
    {
        assert forall|k: int| 0 <= k < before.len() && (!indexed || !(exists|i: int|
            0 <= i < group.len() && (#[trigger] group[i]).index == Some(k as usize)))
            implies (#[trigger] after[k]) == before[k] by {
            if indexed && k == group[prior].index.unwrap() {
                assert(exists|i: int| 0 <= i < group.len() && (#[trigger] group[i]).index == Some(k as usize));
            }
        }
        if indexed {
            assert forall|i: int| 0 <= i < group.len() implies {
                let row = #[trigger] group[i];
                let k = row.index.unwrap();
                &&& row.index.is_some() && k < after.len()
                &&& start_at(after, k) == row.starts_on
                &&& end_at(after, k) == if i == prior { Some(group[next].starts_on) } else { end_at(before, k) }
            } by {
                if i != prior { assert(group[i].index != group[prior].index); }
            }
        }
    }

    spec fn frontier(group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, cursor: int) -> bool {
        &&& (forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some() ==> {
            let i = slots[r].row.unwrap() as int;
            0 <= i < next && group[i].rank == r
        })
        &&& (forall|i: int| 0 <= i < next ==> {
            let r = group[i].rank as int;
            let stop = if r < cursor { next + 1 } else { next };
            &&& (slots[r].row == Some(i as usize)) == clear_through(group, i, stop)
            &&& (r < cursor && #[trigger] clear_through(group, i, next) && overlap(group, i, next)
                ==> date(group[i]) < date(group[next]))
        })
    }

    pub(super) closed spec fn dates_exact(group: Seq<DatedTier>, rates: Seq<IndexedRate>, next: int, cursor: int) -> bool {
        forall|i: int| 0 <= i < group.len() ==> {
            let row = #[trigger] group[i];
            let end = end_at(rates, row.index.unwrap());
            if i < next {
                exact_end(group, i, if row.rank < cursor { next + 1 } else { next }, end)
            } else {
                end.is_none()
            }
        }
    }

    proof fn advance_date_row(
        group: Seq<DatedTier>, slots: Seq<TierSlot>, before: Seq<IndexedRate>, after: Seq<IndexedRate>,
        next: int, cursor: int, stop: int, removed: Option<usize>, indexed: bool, i: int,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= stop <= slots.len(), 0 <= i < group.len(),
            frontier(group, slots, next, cursor),
            indexed ==> dates_exact(group, before, next, cursor),
            forall|r: int| cursor <= r < stop && (#[trigger] slots[r]).row.is_some()
                && slots[r].row != removed ==> !overlap(group, slots[r].row.unwrap() as int, next),
            removed.is_some() ==> {
                let prior = removed.unwrap() as int;
                0 <= prior < next && cursor <= group[prior].rank < stop
                    && slots[group[prior].rank as int].row == removed && overlap(group, prior, next)
                    && date(group[prior]) < date(group[next])
            },
            indexed ==> forall|j: int| 0 <= j < group.len() ==> {
                let r = (#[trigger] group[j]).index.unwrap();
                end_at(after, r) == if removed == Some(j as usize) {
                    Some(group[next].starts_on)
                } else { end_at(before, r) }
            },
        ensures indexed ==> if i < next {
            exact_end(group, i, if group[i].rank < stop { next + 1 } else { next },
                end_at(after, group[i].index.unwrap()))
        } else { end_at(after, group[i].index.unwrap()).is_none() },
    {
        if indexed {
            let row = group[i];
            let r = row.rank as int;
            let end = end_at(after, row.index.unwrap());
            if i < next {
                extend_clear(group, i, next);
                if r < cursor {
                    assert(r < stop);
                    assert(end == end_at(before, row.index.unwrap()));
                    assert(exact_end(group, i, next + 1, end));
                } else if stop <= r {
                    assert(end == end_at(before, row.index.unwrap()));
                    assert(exact_end(group, i, next, end));
                } else if removed == Some(i as usize) {
                    assert(slots[r].row == Some(i as usize));
                    assert(clear_through(group, i, next));
                    assert(first_cutover(group, i, next, next + 1));
                    assert(!clear_through(group, i, next + 1));
                    assert(end == Some(group[next].starts_on));
                } else {
                    let active = slots[r].row == Some(i as usize);
                    if active {
                        assert(!overlap(group, i, next));
                    } else {
                        assert(!clear_through(group, i, next));
                        assert(!clear_through(group, i, next + 1));
                    }
                    let prior_end = end_at(before, row.index.unwrap());
                    if !active { assert(prior_end.is_some()); }
                    advance_end(group, i, next, prior_end);
                }
            } else {
                assert(end == end_at(before, row.index.unwrap()));
                assert(end.is_none());
            }
        }
    }

    proof fn advance_dates(
        group: Seq<DatedTier>, slots: Seq<TierSlot>, before: Seq<IndexedRate>, after: Seq<IndexedRate>,
        next: int, cursor: int, stop: int, removed: Option<usize>, indexed: bool,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= stop <= slots.len(),
            frontier(group, slots, next, cursor),
            indexed ==> dates_exact(group, before, next, cursor),
            forall|r: int| cursor <= r < stop && (#[trigger] slots[r]).row.is_some()
                && slots[r].row != removed ==> !overlap(group, slots[r].row.unwrap() as int, next),
            removed.is_some() ==> {
                let i = removed.unwrap() as int;
                0 <= i < next && cursor <= group[i].rank < stop
                    && slots[group[i].rank as int].row == removed && overlap(group, i, next)
                    && date(group[i]) < date(group[next])
            },
            indexed ==> forall|i: int| 0 <= i < group.len() ==> {
                let r = (#[trigger] group[i]).index.unwrap();
                end_at(after, r) == if removed == Some(i as usize) {
                    Some(group[next].starts_on)
                } else { end_at(before, r) }
            },
        ensures indexed ==> dates_exact(group, after, next, stop),
    {
        if indexed {
            assert forall|i: int| 0 <= i < next implies {
                let row = #[trigger] group[i];
                exact_end(group, i, if row.rank < stop { next + 1 } else { next },
                    end_at(after, row.index.unwrap()))
            } by {
                advance_date_row(group, slots, before, after, next, cursor, stop, removed, indexed, i);
            }
            assert forall|i: int| next <= i < group.len()
                implies end_at(after, (#[trigger] group[i]).index.unwrap()).is_none() by {
                advance_date_row(group, slots, before, after, next, cursor, stop, removed, indexed, i);
            }
            assert(dates_exact(group, after, next, stop));
        }
    }

    proof fn same_date_clear_through(
        group: Seq<DatedTier>, slot_count: int, prior: int, next: int,
    )
        requires
            0 <= prior < next < group.len(),
            ordered_rows(group, slot_count),
            disjoint_on_same_date(group, next),
            date(group[prior]) == date(group[next]),
        ensures clear_through(group, prior, next),
    {
        reveal(clear_through);
        assert forall|k: int| prior < k < next implies !(#[trigger] overlap(group, prior, k)) by {
            assert(date(group[prior]) <= date(group[k]) <= date(group[next]));
            assert(date(group[prior]) == date(group[k]));
            assert(!overlap(group, prior, k));
        }
    }

    proof fn accept_date_row(
        group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, cursor: int, i: int,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= i < next, 0 <= cursor <= slots.len(),
            ordered_rows(group, slots.len() as int),
            frontier(group, slots, next, cursor),
            disjoint_on_same_date(group, next),
            forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
                ==> !overlap(group, slots[r].row.unwrap() as int, next),
        ensures date(group[i]) == date(group[next]) ==> !overlap(group, i, next),
    {
        if date(group[i]) == date(group[next]) {
            same_date_clear_through(group, slots.len() as int, i, next);
            extend_clear(group, i, next);
            let r = group[i].rank as int;
            if r < cursor {
                assert(overlap(group, i, next) ==> date(group[i]) < date(group[next]));
            } else {
                assert(slots[r].row == Some(i as usize));
                assert(!overlap(group, i, next));
            }
        }
    }

    proof fn advance_frontier_row(
        group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, cursor: int, stop: int,
        removed: Option<usize>, i: int,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= stop <= slots.len(),
            ordered_rows(group, slots.len() as int),
            frontier(group, slots, next, cursor),
            forall|r: int| cursor <= r < stop && (#[trigger] slots[r]).row.is_some()
                && slots[r].row != removed ==> !overlap(group, slots[r].row.unwrap() as int, next),
            removed.is_some() ==> {
                let prior = removed.unwrap() as int;
                0 <= prior < next && cursor <= group[prior].rank < stop
                    && slots[group[prior].rank as int].row == removed && overlap(group, prior, next)
                    && date(group[prior]) < date(group[next])
            },
            0 <= i < next,
        ensures
            {
                let rank = group[i].rank as int;
                ((slots[rank].row == Some(i as usize)) && removed != Some(i as usize))
                    == clear_through(group, i, if rank < stop { next + 1 } else { next })
            },
            (group[i].rank < stop && clear_through(group, i, next) && overlap(group, i, next))
                ==> date(group[i]) < date(group[next]),
    {
        extend_clear(group, i, next);
        let rank = group[i].rank as int;
        let active = slots[rank].row == Some(i as usize);
        if rank < cursor {
            assert((active && removed != Some(i as usize)) == clear_through(group, i, next + 1));
            if clear_through(group, i, next) && overlap(group, i, next) {
                assert(date(group[i]) < date(group[next]));
            }
        } else if stop <= rank {
            assert((active && removed != Some(i as usize)) == clear_through(group, i, next));
        } else if removed == Some(i as usize) {
            assert(active && clear_through(group, i, next));
            assert(!clear_through(group, i, next + 1));
            assert(date(group[i]) < date(group[next]));
        } else if active {
            assert(!overlap(group, i, next));
            assert(clear_through(group, i, next + 1));
        } else {
            assert(!clear_through(group, i, next));
            assert(!clear_through(group, i, next + 1));
        }
    }

    proof fn remove_from_frontier(
        group: Seq<DatedTier>, before: Seq<TierSlot>, after: Seq<TierSlot>,
        next: int, cursor: int, rank: int, prior: usize,
    )
        requires
            0 <= prior < next < group.len() <= usize::MAX,
            0 <= cursor <= rank < before.len() == after.len(),
            ordered_rows(group, before.len() as int),
            frontier(group, before, next, cursor),
            group[prior as int].rank == rank, before[rank].row == Some(prior),
            overlap(group, prior as int, next), date(group[prior as int]) < date(group[next]),
            forall|r: int| cursor <= r <= rank && (#[trigger] before[r]).row.is_some()
                && before[r].row != Some(prior) ==> !overlap(group, before[r].row.unwrap() as int, next),
            after[rank].row.is_none(),
            forall|r: int| 0 <= r < before.len() && r != rank
                ==> (#[trigger] after[r]).row == before[r].row,
        ensures frontier(group, after, next, rank + 1),
    {
        assert forall|r: int| 0 <= r < after.len() && (#[trigger] after[r]).row.is_some() implies {
            let i = after[r].row.unwrap() as int;
            0 <= i < next && group[i].rank == r
        } by {
            assert(r != rank && after[r].row == before[r].row);
        }
        assert forall|i: int| 0 <= i < next implies {
            let r = (#[trigger] group[i]).rank as int;
            &&& (after[r].row == Some(i as usize))
                == clear_through(group, i, if r <= rank { next + 1 } else { next })
            &&& (r <= rank && clear_through(group, i, next) && overlap(group, i, next)
                ==> date(group[i]) < date(group[next]))
        } by {
            advance_frontier_row(group, before, next, cursor, rank + 1, Some(prior), i);
            let r = group[i].rank as int;
            if r != rank {
                assert(i != prior && after[r].row == before[r].row);
            } else {
                assert(before[r].row == Some(prior) && after[r].row.is_none());
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(row =>
    requires i < group.len(),
    ensures row.is_some(), row.is_some() ==> *row.unwrap() == group@[i as int],
))]
fn read_row(group: &[DatedTier], i: usize) -> Option<&DatedTier> {
    group.get(i)
}

#[cfg(inventory_verus)]
verus! {
    spec fn skips(group: Seq<DatedTier>, slots: Seq<TierSlot>, cursor: int, threshold: int) -> bool {
        forall|r: int| 0 <= r < cursor ==> row_extent(group, (#[trigger] slots[r]).row) <= threshold
    }

    #[verifier::opaque]
    spec fn live_before(group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int) -> bool {
        frontier(group, slots, next, 0)
    }

    pub(super) closed spec fn same_date_conflict(group: Seq<DatedTier>, next: int, duplicate: bool) -> bool {
        exists|i: int| 0 <= i < next && #[trigger] overlap(group, i, next)
            && date(group[i]) == date(group[next]) && duplicate == (group[i].tier == group[next].tier)
    }

    proof fn accept_date_after_scan(
        group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, cursor: int,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= slots.len(),
            ordered_rows(group, slots.len() as int),
            frontier(group, slots, next, cursor),
            disjoint_on_same_date(group, next),
            forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
                ==> !overlap(group, slots[r].row.unwrap() as int, next),
        ensures disjoint_on_same_date(group, next + 1),
    {
        accept_date(group, slots, next, cursor);
    }

    proof fn accept_date_pair(
        group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, cursor: int, i: int, j: int,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= slots.len(),
            0 <= i < j < next + 1,
            ordered_rows(group, slots.len() as int),
            frontier(group, slots, next, cursor),
            disjoint_on_same_date(group, next),
            forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
                ==> !overlap(group, slots[r].row.unwrap() as int, next),
            date(group[i]) == date(group[j]),
        ensures !overlap(group, i, j),
    {
        if j < next {
            assert(!overlap(group, i, j));
        } else {
            accept_date_row(group, slots, next, cursor, i);
        }
    }

    proof fn accept_date(group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, cursor: int)
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= slots.len(),
            ordered_rows(group, slots.len() as int),
            frontier(group, slots, next, cursor),
            disjoint_on_same_date(group, next),
            forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
                ==> !overlap(group, slots[r].row.unwrap() as int, next),
        ensures disjoint_on_same_date(group, next + 1),
    {
        assert forall|i: int, j: int| 0 <= i < j < next + 1
            && date(group[i]) == date(group[j]) implies !(#[trigger] overlap(group, i, j)) by {
            accept_date_pair(group, slots, next, cursor, i, j);
        }
    }

    proof fn scan_miss_excludes(
        group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, cursor: int, threshold: int,
    )
        requires
            0 <= next < group.len(), 0 <= cursor <= slots.len(),
            threshold == group[next].tier.begin,
            frontier(group, slots, next, cursor),
            skips(group, slots, cursor, threshold),
            forall|r: int| cursor <= r < slots.len()
                ==> row_extent(group, (#[trigger] slots[r]).row) <= threshold,
        ensures forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
            ==> !overlap(group, slots[r].row.unwrap() as int, next),
    {
        assert forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
            implies !overlap(group, slots[r].row.unwrap() as int, next) by {
            let i = slots[r].row.unwrap() as int;
            assert(0 <= i < next);
            assert(row_extent(group, slots[r].row) <= threshold) by {
                assert(r < cursor || cursor <= r);
            }
            extent_excludes(group[i].tier, group[next].tier.begin);
            assert(ends_by(group[i].tier, group[next].tier.begin));
        }
    }

    proof fn no_hit_from(group: Seq<DatedTier>, slots: Seq<TierSlot>, next: int, rank: int, cursor: int)
        requires
            0 <= next < group.len(), 0 <= cursor <= rank < slots.len(),
            ordered_rows(group, slots.len() as int), frontier(group, slots, next, cursor),
            skips(group, slots, rank, group[next].tier.begin as int),
            slots[rank].row.is_some(),
            !overlap(group, slots[rank].row.unwrap() as int, next),
            row_extent(group, slots[rank].row) > group[next].tier.begin,
        ensures forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
            ==> !overlap(group, slots[r].row.unwrap() as int, next),
    {
        let i = slots[rank].row.unwrap() as int;
        extent_excludes(group[i].tier, group[next].tier.begin);
        assert(ends_by(group[next].tier, group[i].tier.begin));
        assert forall|r: int| 0 <= r < slots.len() && (#[trigger] slots[r]).row.is_some()
            implies !overlap(group, slots[r].row.unwrap() as int, next) by {
            let j = slots[r].row.unwrap() as int;
            if r < rank {
                extent_excludes(group[j].tier, group[next].tier.begin);
                assert(ends_by(group[j].tier, group[next].tier.begin));
            } else {
                assert(group[i].tier.begin <= group[j].tier.begin);
                assert(ends_by(group[next].tier, group[j].tier.begin));
            }
        }
    }

    proof fn advance_skips(
        group: Seq<DatedTier>, before: Seq<TierSlot>, after: Seq<TierSlot>,
        cursor: int, rank: int, threshold: int,
    )
        requires
            0 <= cursor <= rank < before.len() == after.len(),
            0 <= threshold,
            skips(group, before, cursor, threshold),
            forall|r: int| cursor <= r < rank
                ==> row_extent(group, (#[trigger] before[r]).row) <= threshold,
            after[rank].row.is_none(),
            forall|r: int| 0 <= r < rank ==> (#[trigger] after[r]).row == before[r].row,
        ensures skips(group, after, rank + 1, threshold),
    {
        assert forall|r: int| 0 <= r < rank + 1
            implies row_extent(group, (#[trigger] after[r]).row) <= threshold by {
            if r < cursor {
                assert(after[r].row == before[r].row);
            } else if r == rank {
                assert(after[r].row.is_none());
            } else {
                assert(cursor <= r < rank);
                assert(after[r].row == before[r].row);
            }
        }
    }

    proof fn insert_frontier_row(
        group: Seq<DatedTier>, before: Seq<TierSlot>, after: Seq<TierSlot>,
        next: int, cursor: int, i: int,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= before.len() == after.len(),
            0 <= i <= next,
            ordered_rows(group, before.len() as int),
            frontier(group, before, next, cursor),
            forall|r: int| 0 <= r < before.len() && (#[trigger] before[r]).row.is_some()
                ==> !overlap(group, before[r].row.unwrap() as int, next),
            after[group[next].rank as int].row == Some(next as usize),
            forall|r: int| 0 <= r < before.len() && r != group[next].rank
                ==> (#[trigger] after[r]).row == before[r].row,
        ensures
            (after[group[i].rank as int].row == Some(i as usize))
                == clear_through(group, i, next + 1),
    {
        let rank = group[i].rank as int;
        if i == next {
            assert(clear_through(group, i, next + 1)) by { reveal(clear_through); }
        } else {
            extend_clear(group, i, next);
            if before[rank].row == Some(i as usize) {
                assert(!overlap(group, i, next));
                if rank == group[next].rank {
                    assert(group[i].tier.begin == group[next].tier.begin);
                    assert(overlap(group, i, next));
                }
            }
            if rank != group[next].rank {
                assert(after[rank].row == before[rank].row);
            }
        }
    }

    proof fn insert_frontier(
        group: Seq<DatedTier>, before: Seq<TierSlot>, after: Seq<TierSlot>, next: int, cursor: int,
    )
        requires
            0 <= next < group.len() <= usize::MAX, 0 <= cursor <= before.len() == after.len(),
            ordered_rows(group, before.len() as int),
            frontier(group, before, next, cursor),
            forall|r: int| 0 <= r < before.len() && (#[trigger] before[r]).row.is_some()
                ==> !overlap(group, before[r].row.unwrap() as int, next),
            after[group[next].rank as int].row == Some(next as usize),
            forall|r: int| 0 <= r < before.len() && r != group[next].rank
                ==> (#[trigger] after[r]).row == before[r].row,
        ensures live_before(group, after, next + 1),
    {
        let rank = group[next].rank as int;
        assert(before[rank].row.is_none()) by {
            if before[rank].row.is_some() {
                let i = before[rank].row.unwrap() as int;
                assert(group[i].tier.begin == group[next].tier.begin);
                assert(overlap(group, i, next));
            }
        }
        assert forall|r: int| 0 <= r < after.len() && (#[trigger] after[r]).row.is_some()
            implies 0 <= after[r].row.unwrap() < next + 1 by {
            if r != rank { assert(after[r].row == before[r].row); }
        }
        assert forall|r: int| 0 <= r < after.len() && (#[trigger] after[r]).row.is_some()
            implies group[after[r].row.unwrap() as int].rank == r by {
            if r != rank { assert(after[r].row == before[r].row); }
        }
        assert forall|i: int| 0 <= i <= next
            implies (after[(#[trigger] group[i]).rank as int].row == Some(i as usize))
                == clear_through(group, i, next + 1) by {
            insert_frontier_row(group, before, after, next, cursor, i);
        }
        reveal(live_before);
        assert(live_before(group, after, next + 1));
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        next < group.len(), old(slots)@.len() <= group.len(),
        ordered_rows(group@, old(slots)@.len() as int),
        summary(group@, old(slots)@, 0, old(slots)@.len() as int),
        live_before(group@, old(slots)@, next as int),
        index_layout(group@, old(rates)@, indexed),
        disjoint_on_same_date(group@, next as int),
        indexed ==> dates_exact(group@, old(rates)@, next as int, 0),
    ensures
        result != Cutover::Malformed && result != Cutover::InvalidDate,
        result == Cutover::Duplicate ==> same_date_conflict(group@, next as int, true),
        result == Cutover::Conflict ==> same_date_conflict(group@, next as int, false),
        frame(old(rates)@, final(rates)@, group@, indexed),
        index_layout(group@, final(rates)@, indexed),
        final(slots)@.len() == old(slots)@.len(),
        result == Cutover::Done ==> summary(group@, final(slots)@, 0, final(slots)@.len() as int)
            && live_before(group@, final(slots)@, next as int + 1)
            && disjoint_on_same_date(group@, next as int + 1)
            && (indexed ==> dates_exact(group@, final(rates)@, next as int + 1, 0)),
))]
fn insert_rate(
    group: &[DatedTier],
    slots: &mut [TierSlot],
    rates: &mut [IndexedRate],
    indexed: bool,
    next: usize,
) -> Cutover {
    let Some(incoming) = read_row(group, next) else {
        return Cutover::Malformed;
    };
    let high = slots.len();
    let threshold = match u128::try_from(incoming.tier.begin) {
        Ok(threshold) => threshold,
        Err(_) => return Cutover::Malformed,
    };
    #[cfg(inventory_verus)]
    let initial_rates: Ghost<Seq<IndexedRate>> = verus_exec_expr!(Ghost(rates@));
    let mut cursor = 0usize;
    #[cfg(inventory_verus)]
    proof! { reveal(live_before); }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            initial_rates@ == old(rates)@,
            next < group.len(), *incoming == group@[next as int],
            threshold as int == incoming.tier.begin as int,
            high == old(slots)@.len(), high == slots.len() <= group.len(),
            ordered_rows(group@, high as int), summary(group@, slots@, 0, high as int),
            cursor <= high, skips(group@, slots@, cursor as int, threshold as int),
            frontier(group@, slots@, next as int, cursor as int),
            disjoint_on_same_date(group@, next as int),
            index_layout(group@, rates@, indexed), frame(initial_rates@, rates@, group@, indexed),
            indexed ==> dates_exact(group@, rates@, next as int, cursor as int),
        decreases high - cursor,
    ))]
    loop {
        let hit = first_above(group, slots, &RankSpan { low: 0, high }, cursor, threshold);
        let Some(rank) = hit else {
            #[cfg(inventory_verus)]
            proof! {
                scan_miss_excludes(group@, slots@, next as int, cursor as int, threshold as int);
                accept_date_after_scan(group@, slots@, next as int, cursor as int);
            }
            finish_insert(group, slots, rates, indexed, next, incoming, cursor);
            return Cutover::Done;
        };
        let Some(prior_row) = slot_row(slots, rank) else {
            return Cutover::Malformed;
        };
        let Some(prior) = read_row(group, prior_row) else {
            return Cutover::Malformed;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(prior_row < next);
            assert(prior.rank == rank);
        }
        if !prior.tier.overlaps(&incoming.tier) {
            #[cfg(inventory_verus)]
            proof! {
                assert forall|r: int| 0 <= r < rank
                    implies row_extent(group@, (#[trigger] slots@[r]).row) <= threshold by {
                    assert(r < cursor || cursor <= r < rank);
                }
                no_hit_from(group@, slots@, next as int, rank as int, cursor as int);
                accept_date_after_scan(group@, slots@, next as int, cursor as int);
            }
            finish_insert(group, slots, rates, indexed, next, incoming, cursor);
            return Cutover::Done;
        }
        let earlier = date_key(prior.starts_on);
        let later = date_key(incoming.starts_on);
        #[cfg(inventory_verus)]
        proof! { assert(date(group@[prior_row as int]) <= date(group@[next as int])); }
        if earlier > later {
            return Cutover::InvalidDate;
        }
        if earlier == later {
            let duplicate = equal_tiers(&prior.tier, &incoming.tier);
            #[cfg(inventory_verus)]
            proof! {
                assert(overlap(group@, prior_row as int, next as int));
                assert(same_date_conflict(group@, next as int, duplicate));
            }
            return if duplicate {
                Cutover::Duplicate
            } else {
                Cutover::Conflict
            };
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(overlap(group@, prior_row as int, next as int));
            assert(date(*prior) < date(*incoming));
        }
        #[cfg(inventory_verus)]
        let before_rates: Ghost<Seq<IndexedRate>> = verus_exec_expr!(Ghost(rates@));
        #[cfg(inventory_verus)]
        let before_slots: Ghost<Seq<TierSlot>> = verus_exec_expr!(Ghost(slots@));
        if indexed {
            let Some(index) = prior.index else {
                return Cutover::Malformed;
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(index < rates.len());
                assert(start_at(rates@, index) == prior.starts_on);
            }
            match close_rate_successor(
                rates,
                index,
                &prior.tier,
                &incoming.tier,
                incoming.starts_on,
            ) {
                Some(true) => {}
                Some(false) => return Cutover::InvalidDate,
                None => return Cutover::Malformed,
            }
        }
        set_row(group, slots, &RankSpan { low: 0, high }, rank, None);
        #[cfg(inventory_verus)]
        proof! {
            let stop = rank as int + 1;
            preserve_cutover_rows(group@, before_rates@, rates@, prior_row as int, next as int, indexed);
            compose_frame(initial_rates@, before_rates@, rates@, group@, indexed);
            assert forall|r: int| cursor <= r < stop && (#[trigger] before_slots@[r]).row.is_some()
                && before_slots@[r].row != Some(prior_row)
                implies !overlap(group@, before_slots@[r].row.unwrap() as int, next as int) by {
                assert(r < rank);
                let i = before_slots@[r].row.unwrap() as int;
                extent_excludes(group@[i].tier, incoming.tier.begin);
                assert(row_extent(group@, before_slots@[r].row) <= threshold);
            }
            advance_dates(group@, before_slots@, before_rates@, rates@,
                next as int, cursor as int, stop, Some(prior_row), indexed);
            remove_from_frontier(group@, before_slots@, slots@,
                next as int, cursor as int, rank as int, prior_row);
            advance_skips(group@, before_slots@, slots@, cursor as int, rank as int, threshold as int);
        }
        cursor = rank.saturating_add(1);
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (*left == *right)))]
fn equal_tiers(left: &TierRange, right: &TierRange) -> bool {
    left.begin == right.begin
        && match (left.end, right.end) {
            (None, None) => true,
            (Some(present_left), Some(present_right)) => present_left == present_right,
            _ => false,
        }
}

#[cfg(inventory_verus)]
verus! {
    proof fn finish_insert_dates(
        group: Seq<DatedTier>, rates: Seq<IndexedRate>, next: int, high: int,
    )
        requires
            0 <= next < group.len(),
            ordered_rows(group, high),
            dates_exact(group, rates, next, high),
        ensures dates_exact(group, rates, next + 1, 0),
    {
        assert forall|i: int| 0 <= i < group.len() implies {
            let row = #[trigger] group[i];
            if i < next + 1 { exact_end(group, i, next + 1, end_at(rates, row.index.unwrap())) }
            else { end_at(rates, row.index.unwrap()).is_none() }
        } by {
            if i == next {
                assert(clear_through(group, i, next + 1)) by { reveal(clear_through); }
            }
        }
        assert(dates_exact(group, rates, next + 1, 0));
    }
}

#[cfg_attr(inventory_verus, verus_spec(_ =>
    requires
        next < group.len(), *incoming == group@[next as int],
        _cursor <= old(slots)@.len(),
        ordered_rows(group@, old(slots)@.len() as int),
        summary(group@, old(slots)@, 0, old(slots)@.len() as int),
        frontier(group@, old(slots)@, next as int, _cursor as int),
        _indexed ==> dates_exact(group@, _rates@, next as int, _cursor as int),
        forall|r: int| 0 <= r < old(slots)@.len() && (#[trigger] old(slots)@[r]).row.is_some()
            ==> !overlap(group@, old(slots)@[r].row.unwrap() as int, next as int),
    ensures
        final(slots)@.len() == old(slots)@.len(),
        summary(group@, final(slots)@, 0, final(slots)@.len() as int),
        live_before(group@, final(slots)@, next as int + 1),
        _indexed ==> dates_exact(group@, _rates@, next as int + 1, 0),
))]
fn finish_insert(
    group: &[DatedTier],
    slots: &mut [TierSlot],
    _rates: &[IndexedRate],
    _indexed: bool,
    next: usize,
    incoming: &DatedTier,
    _cursor: usize,
) {
    let high = slots.len();
    #[cfg(inventory_verus)]
    let before: Ghost<Seq<TierSlot>> = verus_exec_expr!(Ghost(slots@));
    set_row(
        group,
        slots,
        &RankSpan { low: 0, high },
        incoming.rank,
        Some(next),
    );
    #[cfg(inventory_verus)]
    proof! {
        insert_frontier(group@, before@, slots@, next as int, _cursor as int);
        advance_dates(group@, before@, _rates@, _rates@, next as int, _cursor as int, high as int, None, _indexed);
        if _indexed {
            finish_insert_dates(group@, _rates@, next as int, high as int);
        }
    }
}

#[cfg(inventory_verus)]
verus! {
    proof fn last_date_unended(group: Seq<DatedTier>, rates: Seq<IndexedRate>, slots: int)
        requires
            group.len() > 0,
            ordered_rows(group, slots),
            index_layout(group, rates, true),
            dates_exact(group, rates, group.len() as int, 0),
        ensures
            forall|i: int| 0 <= i < group.len() ==> {
                let row = #[trigger] group[i];
                date(row) <= date(group[group.len() - 1])
                    && (date(row) == date(group[group.len() - 1])
                        ==> end_at(rates, row.index.unwrap()).is_none())
            },
    {
        let last = group.len() - 1;
        let max_date = date(group[last]);
        assert forall|i: int| 0 <= i < group.len() implies date(#[trigger] group[i]) <= max_date by {
            assert(date(group[i]) <= max_date);
        }
        assert forall|i: int| 0 <= i < group.len() && date(#[trigger] group[i]) == max_date
            implies end_at(rates, group[i].index.unwrap()).is_none() by {
            let end = end_at(rates, group[i].index.unwrap());
            if end.is_some() {
                assert(exact_end(group, i, group.len() as int, end));
                let next = choose|next: int| #[trigger] first_cutover(group, i, next, group.len() as int)
                    && group[next].starts_on == end.unwrap();
                assert(date(group[i]) < date(group[next]) <= max_date);
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        old(slots)@.len() <= group.len(),
        ordered_rows(group@, old(slots)@.len() as int),
        forall|r: int| 0 <= r < old(slots)@.len() ==> (#[trigger] old(slots)@[r]).row.is_none()
            && old(slots)@[r].extent == 0,
        index_layout(group@, old(rates)@, indexed),
        indexed ==> dates_exact(group@, old(rates)@, 0, 0),
    ensures
        result != Cutover::Malformed && result != Cutover::InvalidDate,
        result == Cutover::Duplicate ==> exists|j: int| 0 <= j < group.len() && #[trigger] same_date_conflict(group@, j, true),
        result == Cutover::Conflict ==> exists|j: int| 0 <= j < group.len() && #[trigger] same_date_conflict(group@, j, false),
        frame(old(rates)@, final(rates)@, group@, indexed),
        index_layout(group@, final(rates)@, indexed),
        result == Cutover::Done ==> disjoint_on_same_date(group@, group.len() as int),
        result == Cutover::Done && indexed ==> dates_exact(group@, final(rates)@, group.len() as int, 0),
        result == Cutover::Done && indexed && group.len() > 0 ==> {
            let last = group@.len() - 1;
            let row = group@[last];
            forall|i: int| 0 <= i < group.len() ==> {
                let r = #[trigger] group@[i];
                date(r) <= date(row) && (date(r) == date(row)
                    ==> end_at(final(rates)@, r.index.unwrap()).is_none())
            }
        },
))]
fn sweep(
    group: &[DatedTier],
    slots: &mut [TierSlot],
    rates: &mut [IndexedRate],
    indexed: bool,
) -> Cutover {
    #[cfg(inventory_verus)]
    let initial_rates: Ghost<Seq<IndexedRate>> = verus_exec_expr!(Ghost(rates@));
    #[cfg(inventory_verus)]
    proof! {
        empty_summary(group@, slots@, 0, slots.len() as int);
        assert(live_before(group@, slots@, 0)) by { reveal(live_before); }
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            initial_rates@ == old(rates)@,
            next <= group.len(), slots.len() <= group.len(),
            ordered_rows(group@, slots.len() as int), summary(group@, slots@, 0, slots.len() as int),
            live_before(group@, slots@, next as int), disjoint_on_same_date(group@, next as int),
            frame(initial_rates@, rates@, group@, indexed), index_layout(group@, rates@, indexed),
            indexed ==> dates_exact(group@, rates@, next as int, 0),
        decreases group.len() - next,
    ))]
    for next in 0..group.len() {
        #[cfg(inventory_verus)]
        let before: Ghost<Seq<IndexedRate>> = verus_exec_expr!(Ghost(rates@));
        let result = insert_rate(group, slots, rates, indexed, next);
        #[cfg(inventory_verus)]
        proof! {
            compose_frame(initial_rates@, before@, rates@, group@, indexed);
            if result == Cutover::Duplicate {
                assert(exists|j: int| 0 <= j < group.len()
                    && #[trigger] same_date_conflict(group@, j, true));
            }
            if result == Cutover::Conflict {
                assert(exists|j: int| 0 <= j < group.len()
                    && #[trigger] same_date_conflict(group@, j, false));
            }
        }
        let Cutover::Done = result else {
            return result;
        };
    }
    #[cfg(inventory_verus)]
    proof! {
        if indexed && group.len() > 0 {
            last_date_unended(group@, rates@, slots.len() as int);
        }
    }
    Cutover::Done
}
