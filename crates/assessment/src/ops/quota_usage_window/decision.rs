use std::cmp::Ordering;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(timestamp_ns: int, source_index: int))]
pub(crate) struct SelectionKey {
    #[cfg_attr(flux, flux::field(i128[timestamp_ns]))]
    pub timestamp_ns: i128,
    #[cfg_attr(flux, flux::field(usize[source_index]))]
    pub source_index: usize,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::refined_by(timestamp_ns: int, source_index: int))]
pub(crate) struct IndexedRow<'a, T> {
    #[cfg_attr(flux, flux::field(SelectionKey[timestamp_ns, source_index]))]
    pub key: SelectionKey,
    pub point: &'a T,
}

#[cfg_attr(
    flux,
    flux::sig(fn(timestamp_ns: i128, start_ns: i128, end_ns: i128) -> bool[
        start_ns <= timestamp_ns && timestamp_ns <= end_ns
    ])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(inside => ensures
        inside == (start_ns <= timestamp_ns && timestamp_ns <= end_ns),
    )
)]
pub(crate) fn timestamp_in_window(timestamp_ns: i128, start_ns: i128, end_ns: i128) -> bool {
    timestamp_ns >= start_ns && timestamp_ns <= end_ns
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(selected => ensures
        (selected is Some) == (start_ns <= timestamp_ns && timestamp_ns <= end_ns),
        match selected {
            Some(key) => key.timestamp_ns == timestamp_ns && key.source_index == source_index,
            None => true,
        },
    )
)]
#[cfg_attr(
    flux,
    flux::sig(fn(timestamp_ns: i128, start_ns: i128, end_ns: i128, source_index: usize)
        -> Option<SelectionKey{v: v.timestamp_ns == timestamp_ns && v.source_index == source_index
            && start_ns <= timestamp_ns && timestamp_ns <= end_ns}>)
)]
pub(crate) fn select_key(
    timestamp_ns: i128,
    start_ns: i128,
    end_ns: i128,
    source_index: usize,
) -> Option<SelectionKey> {
    if timestamp_in_window(timestamp_ns, start_ns, end_ns) {
        Some(SelectionKey {
            timestamp_ns,
            source_index,
        })
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(selected => ensures
        selected == if start_ns <= timestamp_ns && timestamp_ns <= end_ns {
            Some(IndexedRow { key: SelectionKey { timestamp_ns, source_index }, point })
        } else {
            None
        },
    )
)]
fn select_row<'a, T>(
    timestamp_ns: i128,
    start_ns: i128,
    end_ns: i128,
    source_index: usize,
    point: &'a T,
) -> Option<IndexedRow<'a, T>> {
    let key = select_key(timestamp_ns, start_ns, end_ns, source_index)?;
    Some(IndexedRow { key, point })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(order => ensures
        order == if left.timestamp_ns < right.timestamp_ns {
            Ordering::Less
        } else if left.timestamp_ns > right.timestamp_ns {
            Ordering::Greater
        } else if left.source_index < right.source_index {
            Ordering::Less
        } else if left.source_index > right.source_index {
            Ordering::Greater
        } else {
            Ordering::Equal
        },
    )
)]
pub(crate) fn key_order(left: SelectionKey, right: SelectionKey) -> Ordering {
    if left.timestamp_ns < right.timestamp_ns {
        Ordering::Less
    } else if left.timestamp_ns > right.timestamp_ns {
        Ordering::Greater
    } else if left.source_index < right.source_index {
        Ordering::Less
    } else if left.source_index > right.source_index {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(super) closed spec fn in_window(timestamp: i128, start: i128, end: i128) -> bool {
        start <= timestamp <= end
    }

    #[verifier::prophetic]
    pub(super) closed spec fn timestamp_at<'a, T, F: Fn(&'a T) -> i128>(
        stamp: F, points: Seq<&'a T>, i: int,
    ) -> i128 {
        choose|ns: i128| #[trigger] call_ensures(stamp, (points[i],), ns)
    }

    pub(super) closed spec fn timestamp_ordered<T>(rows: Seq<IndexedRow<'_, T>>) -> bool {
        forall|i: int| 0 <= i && i + 1 < rows.len() ==>
            (#[trigger] rows[i]).key.timestamp_ns <= rows[i + 1].key.timestamp_ns
    }

    proof fn sorted_timestamps<T>(rows: Seq<IndexedRow<'_, T>>)
        requires sorted_suffix(rows, 0),
        ensures timestamp_ordered(rows),
    {
        reveal(sorted_suffix);
        reveal(key_le);
        assert forall|i: int| 0 <= i && i + 1 < rows.len() implies
            (#[trigger] rows[i]).key.timestamp_ns <= rows[i + 1].key.timestamp_ns by {
            assert(key_le(rows[i].key, rows[i + 1].key));
        }
    }

    #[verifier::prophetic]
    pub(super) closed spec fn no_matches<'a, T, F: Fn(&'a T) -> i128>(
        stamp: F, points: Seq<&'a T>, start: i128, end: i128,
    ) -> bool {
        forall|i: int| 0 <= i < points.len() ==>
            !in_window(#[trigger] timestamp_at(stamp, points, i), start, end)
    }

    #[verifier::prophetic]
    pub(super) closed spec fn projection<'a, T, F: Fn(&'a T) -> i128>(
        stamp: F, points: Seq<&'a T>, start: i128, end: i128, prefix: nat,
    ) -> Seq<IndexedRow<'a, T>>
        recommends prefix <= points.len(),
        decreases prefix,
    {
        if prefix == 0 {
            Seq::empty()
        } else {
            let i = prefix - 1;
            let ns = timestamp_at(stamp, points, i);
            let prior = projection(stamp, points, start, end, i as nat);
            if in_window(ns, start, end) {
                prior.push(IndexedRow {
                    key: SelectionKey { timestamp_ns: ns, source_index: i as usize },
                    point: points[i],
                })
            } else {
                prior
            }
        }
    }

    proof fn empty_projection<'a, T, F: Fn(&'a T) -> i128>(
        stamp: F, points: Seq<&'a T>, start: i128, end: i128, prefix: nat,
    )
        requires prefix <= points.len(), no_matches(stamp, points, start, end),
        ensures projection(stamp, points, start, end, prefix).len() == 0,
        decreases prefix,
    {
        if prefix > 0 {
            assert(!in_window(timestamp_at(stamp, points, prefix - 1), start, end));
            empty_projection(stamp, points, start, end, (prefix - 1) as nat);
        }
    }

    spec fn key_le(a: SelectionKey, b: SelectionKey) -> bool {
        a.timestamp_ns < b.timestamp_ns || (a.timestamp_ns == b.timestamp_ns
            && a.source_index <= b.source_index)
    }

    #[verifier::prophetic]
    spec fn projection_entry<'a, T, F: Fn(&'a T) -> i128>(
        stamp: F, points: Seq<&'a T>, start: i128, end: i128, row: IndexedRow<'a, T>,
    ) -> bool {
        let source = row.key.source_index as int;
        &&& source < points.len()
        &&& row.point == points[source]
        &&& row.key.timestamp_ns == timestamp_at(stamp, points, source)
        &&& in_window(row.key.timestamp_ns, start, end)
    }

    proof fn projection_entries<'a, T, F: Fn(&'a T) -> i128>(
        stamp: F, points: Seq<&'a T>, start: i128, end: i128, prefix: nat,
    )
        requires
            prefix <= points.len(),
            prefix <= usize::MAX as nat,
        ensures forall|i: int|
            0 <= i < projection(stamp, points, start, end, prefix).len()
                ==> projection_entry(
                    stamp, points, start, end,
                    #[trigger] projection(stamp, points, start, end, prefix)[i],
                ),
        decreases prefix,
    {
        if prefix > 0 {
            let last = prefix - 1;
            let prior = projection(stamp, points, start, end, last as nat);
            let timestamp = timestamp_at(stamp, points, last);
            projection_entries(stamp, points, start, end, last as nat);
            if in_window(timestamp, start, end) {
                let row = IndexedRow {
                    key: SelectionKey { timestamp_ns: timestamp, source_index: last as usize },
                    point: points[last],
                };
                assert(projection(stamp, points, start, end, prefix) == prior.push(row));
                vstd::seq::lemma_seq_push_len(prior, row);
                assert forall|i: int|
                    0 <= i < projection(stamp, points, start, end, prefix).len()
                        implies projection_entry(
                            stamp, points, start, end,
                            #[trigger] projection(stamp, points, start, end, prefix)[i],
                        ) by {
                    if i == prior.len() as int {
                        vstd::seq::lemma_seq_push_index_same(prior, row, i);
                        assert(last as usize as int == last);
                        assert(row.key.source_index as int == last);
                        assert(projection(stamp, points, start, end, prefix)[i] == row);
                        assert(row.point == points[last]);
                        assert(row.key.timestamp_ns == timestamp);
                        assert(timestamp_at(stamp, points, row.key.source_index as int) == timestamp);
                    } else {
                        assert(i < prior.len());
                        vstd::seq::lemma_seq_push_index_different(prior, row, i);
                        assert(projection(stamp, points, start, end, prefix)[i] == prior[i]);
                    }
                }
            } else {
                assert(projection(stamp, points, start, end, prefix) == prior);
                assert forall|i: int|
                    0 <= i < projection(stamp, points, start, end, prefix).len()
                        implies projection_entry(
                            stamp, points, start, end,
                            #[trigger] projection(stamp, points, start, end, prefix)[i],
                        ) by {
                    assert(projection(stamp, points, start, end, prefix)[i] == prior[i]);
                }
            }
        }
    }

    proof fn rows_projection_entries<'a, T, F: Fn(&'a T) -> i128>(
        stamp: F, points: Seq<&'a T>, start: i128, end: i128,
        rows: Seq<IndexedRow<'a, T>>, prefix: nat,
    )
        requires
            prefix <= points.len(),
            prefix <= usize::MAX as nat,
            rows.to_multiset() == projection(stamp, points, start, end, prefix).to_multiset(),
            sorted_suffix(rows, 0),
        ensures forall|i: int|
            0 <= i < rows.len() ==> projection_entry(
                stamp, points, start, end, #[trigger] rows[i],
            ),
    {
        let expected = projection(stamp, points, start, end, prefix);
        projection_entries(stamp, points, start, end, prefix);
        assert forall|i: int| 0 <= i < rows.len() implies
            projection_entry(stamp, points, start, end, #[trigger] rows[i]) by {
            let row = rows[i];
            vstd::seq_lib::to_multiset_contains(rows, row);
            assert(rows.contains(row));
            assert(rows.to_multiset().count(row) > 0);
            assert(expected.to_multiset().count(row) > 0);
            vstd::seq_lib::to_multiset_contains(expected, row);
            assert(expected.contains(row));
            let source_index = expected.lemma_contains_to_index(row);
            assert(expected[source_index] == row);
            assert(projection_entry(
                stamp, points, start, end, expected[source_index],
            ));
        }
    }

    pub(super) closed spec fn sorted_suffix<T>(s: Seq<IndexedRow<'_, T>>, end: int) -> bool {
        forall|i: int| end <= i && i + 1 < s.len() ==> key_le(#[trigger] s[i].key, s[i + 1].key)
    }

    spec fn bounded_prefix<T>(s: Seq<IndexedRow<'_, T>>, end: int) -> bool {
        forall|i: int| 0 <= i < end < s.len() ==> key_le(#[trigger] s[i].key, s[end].key)
    }

    spec fn parent(i: int) -> int { (i - 1) / 2 }

    spec fn heap_except<T>(
        s: Seq<IndexedRow<'_, T>>, first: int, end: int, hole: int,
    ) -> bool {
        forall|i: int| 0 < i < end && first <= parent(i) && parent(i) != hole ==>
            key_le(#[trigger] s[i].key, s[parent(i)].key)
    }

    spec fn headroom<T>(s: Seq<IndexedRow<'_, T>>, first: int, end: int, root: int) -> bool {
        forall|i: int| 0 < i < end && parent(i) == root && root > 0 && first <= parent(root) ==>
            key_le(#[trigger] s[i].key, s[parent(root)].key)
    }

    spec fn swapped<A>(s: Seq<A>, a: int, b: int) -> Seq<A> {
        s.update(a, s[b]).update(b, s[a])
    }

    proof fn swap_permutation<A>(s: Seq<A>, a: int, b: int)
        requires 0 <= a < s.len(), 0 <= b < s.len(),
        ensures swapped(s, a, b).to_multiset() == s.to_multiset(),
    {
        broadcast use vstd::multiset::group_multiset_axioms;
        let after = swapped(s, a, b);
        if a == b {
            assert(after =~= s);
        } else {
            let mid = s.update(a, s[b]);
            assert(mid[b] == s[b]);
            vstd::seq_lib::to_multiset_update(s, a, s[b]);
            vstd::seq_lib::to_multiset_update(mid, b, s[a]);
            let m = s.to_multiset();
            let n = mid.to_multiset();
            vstd::seq_lib::to_multiset_contains(s, s[a]);
            vstd::seq_lib::to_multiset_contains(mid, s[b]);
            assert(s.contains(s[a]) && mid.contains(s[b]));
            assert(n == m.insert(s[b]).remove(s[a]));
            assert(after.to_multiset() == n.insert(s[a]).remove(s[b]));
            assert forall|x: A| #[trigger] after.to_multiset().count(x) == m.count(x) by {
                let add_a = if x == s[a] { 1int } else { 0 };
                let add_b = if x == s[b] { 1int } else { 0 };
                assert(n.count(x) == m.count(x) + add_b - add_a);
                assert(after.to_multiset().count(x) == n.count(x) + add_a - add_b);
            }
            assert(after.to_multiset() =~= s.to_multiset());
        }
    }

    proof fn root_dominates<T>(s: Seq<IndexedRow<'_, T>>, end: int, i: int)
        requires 0 <= i < end <= s.len(), heap_except(s, 0, end, -1),
        ensures key_le(s[i].key, s[0].key),
        decreases i,
    {
        if i > 0 {
            assert(0 <= parent(i) < i);
            assert(key_le(s[i].key, s[parent(i)].key));
            root_dominates(s, end, parent(i));
        }
    }

    proof fn retire_root<T>(s: Seq<IndexedRow<'_, T>>, end: int)
        requires
            1 < end <= s.len(), heap_except(s, 0, end, -1),
            sorted_suffix(s, end), bounded_prefix(s, end),
        ensures
            heap_except(swapped(s, 0, end - 1), 0, end - 1, 0),
            sorted_suffix(swapped(s, 0, end - 1), end - 1),
            bounded_prefix(swapped(s, 0, end - 1), end - 1),
    {
        let last = end - 1;
        let after = swapped(s, 0, last);
        assert(after[last] == s[0]);
        assert forall|i: int| 0 <= i < last implies key_le(#[trigger] after[i].key, after[last].key) by {
            let original = if i == 0 { last } else { i };
            assert(after[i] == s[original]);
            root_dominates(s, end, original);
        }
        assert forall|i: int| last <= i && i + 1 < after.len() implies
            key_le(#[trigger] after[i].key, after[i + 1].key) by {
            if i == last {
                assert(key_le(s[0].key, s[end].key));
            } else {
                assert(key_le(s[i].key, s[i + 1].key));
            }
        }
        assert forall|i: int| 0 < i < last && parent(i) != 0 implies
            key_le(#[trigger] after[i].key, after[parent(i)].key) by {
            assert(0 < parent(i) < last);
            assert(key_le(s[i].key, s[parent(i)].key));
        }
    }

    proof fn move_hole<T>(s: Seq<IndexedRow<'_, T>>, first: int, end: int, root: int, child: int)
        requires
            0 <= first <= root < child < end <= s.len(), parent(child) == root,
            heap_except(s, first, end, root), headroom(s, first, end, root),
            key_le(s[root].key, s[child].key),
            forall|i: int| 0 < i < end && parent(i) == root ==>
                key_le(#[trigger] s[i].key, s[child].key),
        ensures
            heap_except(swapped(s, root, child), first, end, child),
            headroom(swapped(s, root, child), first, end, child),
    {
        let after = swapped(s, root, child);
        assert forall|i: int| 0 < i < end && first <= parent(i) && parent(i) != child implies
            key_le(#[trigger] after[i].key, after[parent(i)].key) by {
            let p = parent(i);
            assert(0 <= p < i);
            if p == root {
                if i == child {
                    assert(after[i] == s[root]);
                } else {
                    assert(key_le(s[i].key, s[child].key));
                }
            } else if i == root {
                assert(key_le(s[child].key, s[p].key));
            } else {
                assert(key_le(s[i].key, s[p].key));
            }
        }
        assert forall|i: int| 0 < i < end && parent(i) == child implies
            key_le(#[trigger] after[i].key, after[root].key) by {
            assert(child < i);
            assert(key_le(s[i].key, s[child].key));
        }
    }

    proof fn preserve_suffix_order<T>(s: Seq<IndexedRow<'_, T>>, a: int, b: int, end: int)
        requires
            0 <= a < end <= s.len(), 0 <= b < end,
            sorted_suffix(s, end), bounded_prefix(s, end),
        ensures
            sorted_suffix(swapped(s, a, b), end),
            bounded_prefix(swapped(s, a, b), end),
    {
        let after = swapped(s, a, b);
        assert forall|i: int| end <= i && i + 1 < after.len() implies
            key_le(#[trigger] after[i].key, after[i + 1].key) by {
            assert(after[i] == s[i] && after[i + 1] == s[i + 1]);
            assert(key_le(s[i].key, s[i + 1].key));
        }
        assert(after.len() == s.len());
        if end < s.len() {
            assert(after[end] == s[end]);
            assert forall|i: int| 0 <= i < end implies
                key_le(#[trigger] after[i].key, after[end].key) by {
                if i == b {
                    assert(after[i] == s[a]);
                    assert(key_le(s[a].key, s[end].key));
                } else if i == a {
                    assert(after[i] == s[b]);
                    assert(key_le(s[b].key, s[end].key));
                } else {
                    assert(after[i] == s[i]);
                    assert(key_le(s[i].key, s[end].key));
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        forall|i: int| 0 <= i < points@.len() ==>
            #[trigger] call_requires(stamp, (points@.as_ref()[i],)),
        forall|p: &'a T, ns: i128, other: i128|
            #![trigger call_ensures(stamp, (p,), ns), call_ensures(stamp, (p,), other)]
            call_ensures(stamp, (p,), ns) && call_ensures(stamp, (p,), other) ==> ns == other,
    ensures
        match result {
            Ok(rows) => sorted_suffix(rows@, 0)
                && timestamp_ordered(rows@)
                && rows@.to_multiset() == projection(stamp, points@.as_ref(), start, end,
                    points@.len()).to_multiset()
                && (no_matches(stamp, points@.as_ref(), start, end) ==> rows@.len() == 0)
                && forall|i: int| #![trigger rows@[i]] 0 <= i < rows@.len() ==> {
                    let row = rows@[i];
                    let source = row.key.source_index as int;
                    &&& source < points@.as_ref().len()
                    &&& row.point == points@.as_ref()[source]
                    &&& row.key.timestamp_ns == timestamp_at(stamp, points@.as_ref(), source)
                    &&& in_window(row.key.timestamp_ns, start, end)
                },
            Err(()) => !no_matches(stamp, points@.as_ref(), start, end),
        },
))]
pub(super) fn project_rows<'a, T, F: Fn(&'a T) -> i128>(
    points: &'a [T],
    start: i128,
    end: i128,
    stamp: F,
) -> Result<Vec<IndexedRow<'a, T>>, ()> {
    let mut rows = Vec::new();
    let mut index = 0_usize;
    let len = points.len();
    #[cfg(inventory_verus)]
    proof_decl! { let ghost input = points@.as_ref(); }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= len,
            len == input.len() && len == points@.len(),
            input == points@.as_ref(),
            rows@ == projection(stamp, input, start, end, index as nat),
            forall|i: int| 0 <= i < input.len() ==> #[trigger] call_requires(stamp, (input[i],)),
            forall|p: &'a T, ns: i128, other: i128|
                #![trigger call_ensures(stamp, (p,), ns), call_ensures(stamp, (p,), other)]
                call_ensures(stamp, (p,), ns) && call_ensures(stamp, (p,), other) ==> ns == other,
        decreases len - index,
    ))]
    while index < len {
        let Some(point) = points.get(index) else {
            return Err(());
        };
        #[cfg(inventory_verus)]
        proof! { points@.lemma_as_ref_index(index as int); assert(input[index as int] == point); }
        let timestamp = stamp(point);
        #[cfg(inventory_verus)]
        proof! {
            assert(call_ensures(stamp, (point,), timestamp));
            let ns = timestamp_at(stamp, input, index as int);
            assert(call_ensures(stamp, (point,), ns));
            assert(ns == timestamp);
        }
        if let Some(row) = select_row(timestamp, start, end, index, point) {
            if rows.try_reserve(1).is_err() {
                #[cfg(inventory_verus)]
                proof! {
                    assert(in_window(timestamp_at(stamp, input, index as int), start, end));
                    assert(!no_matches(stamp, input, start, end));
                }
                return Err(());
            }
            rows.push(row);
        }
        #[cfg(inventory_verus)]
        proof! { assert(rows@ == projection(stamp, input, start, end, (index + 1) as nat)); }
        let Some(next) = index.checked_add(1) else {
            return Err(());
        };
        index = next;
    }

    #[cfg(inventory_verus)]
    proof_decl! { let ghost collected = rows@; }
    sort_rows(rows.as_mut_slice());
    #[cfg(inventory_verus)]
    proof! {
        if no_matches(stamp, input, start, end) {
            empty_projection(stamp, input, start, end, input.len());
            vstd::seq_lib::to_multiset_len(collected);
            vstd::seq_lib::to_multiset_len(rows@);
        }
        assert(rows@.to_multiset() == projection(stamp, input, start, end, input.len()).to_multiset());
        sorted_timestamps(rows@);
        assert(input.len() <= usize::MAX as nat);
        rows_projection_entries(stamp, input, start, end, rows@, input.len());
        assert forall|i: int| #![trigger rows@[i]] 0 <= i < rows@.len() implies {
            let row = rows@[i];
            let source = row.key.source_index as int;
            &&& source < input.len()
            &&& row.point == input[source]
            &&& row.key.timestamp_ns == timestamp_at(stamp, input, source)
            &&& in_window(row.key.timestamp_ns, start, end)
        } by {
            assert(projection_entry(stamp, input, start, end, rows@[i]));
        }
    }
    Ok(rows)
}

#[cfg_attr(inventory_verus, verus_spec(
    requires a < old(rows)@.len(), b < old(rows)@.len(),
    ensures
        final(rows)@ == swapped(old(rows)@, a as int, b as int),
        final(rows)@.to_multiset() == old(rows)@.to_multiset(),
))]
fn swap_rows<T>(rows: &mut [IndexedRow<'_, T>], a: usize, b: usize) {
    #[cfg(inventory_verus)]
    proof! { swap_permutation(rows@, a as int, b as int); }
    rows.swap(a, b);
}

#[cfg_attr(inventory_verus, verus_spec(
    ensures
        old(rows)@.to_multiset() == final(rows)@.to_multiset(),
        sorted_suffix(final(rows)@, 0),
))]
fn sort_rows<T>(rows: &mut [IndexedRow<'_, T>]) {
    let len = rows.len();
    if len < 2 {
        return;
    }
    #[cfg(inventory_verus)]
    proof_decl! { let ghost original = rows@; }

    let mut first = len / 2;
    #[cfg(inventory_verus)]
    proof! {
        assert forall|i: int| 0 < i < len implies parent(i) < first as int by {};
        assert(heap_except(rows@, first as int, len as int, -1));
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            first <= len && len == rows@.len(),
            rows@.to_multiset() == original.to_multiset(),
            heap_except(rows@, first as int, len as int, -1),
        decreases first,
    ))]
    while first > 0 {
        let Some(root) = first.checked_sub(1) else {
            return;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert forall|i: int| 0 < i < len && root as int <= parent(i) && parent(i) != root as int
                implies key_le(#[trigger] rows@[i].key, rows@[parent(i)].key) by {
                assert(first as int <= parent(i));
            }
        }
        sift_down(rows, root, len);
        first = root;
    }

    let mut end = len;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            1 <= end <= len && len == rows@.len(),
            rows@.to_multiset() == original.to_multiset(),
            heap_except(rows@, 0, end as int, -1),
            sorted_suffix(rows@, end as int),
            bounded_prefix(rows@, end as int),
        decreases end,
    ))]
    while end > 1 {
        let Some(last) = end.checked_sub(1) else {
            return;
        };
        #[cfg(inventory_verus)]
        proof! { retire_root(rows@, end as int); }
        swap_rows(rows, 0, last);
        end = last;
        sift_down(rows, 0, end);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert forall|i: int| 0 <= i && i + 1 < rows@.len() implies
            key_le(#[trigger] rows@[i].key, rows@[i + 1].key) by {
            if i == 0 { assert(key_le(rows@[0].key, rows@[1].key)); }
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(
    requires
        first < end <= old(rows)@.len(),
        heap_except(old(rows)@, first as int, end as int, first as int),
        sorted_suffix(old(rows)@, end as int), bounded_prefix(old(rows)@, end as int),
    ensures
        heap_except(final(rows)@, first as int, end as int, -1),
        final(rows)@.len() == old(rows)@.len(),
        final(rows)@.to_multiset() == old(rows)@.to_multiset(),
        sorted_suffix(final(rows)@, end as int), bounded_prefix(final(rows)@, end as int),
))]
fn sift_down<T>(rows: &mut [IndexedRow<'_, T>], first: usize, end: usize) {
    let mut root = first;
    #[cfg(inventory_verus)]
    proof_decl! { let ghost before = rows@; }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            first <= root < end <= rows@.len(),
            before == old(rows)@,
            rows@.len() == before.len(),
            heap_except(rows@, first as int, end as int, root as int),
            headroom(rows@, first as int, end as int, root as int),
            rows@.to_multiset() == before.to_multiset(),
            sorted_suffix(rows@, end as int), bounded_prefix(rows@, end as int),
        decreases end - root,
    ))]
    while root < end / 2 {
        #[cfg(inventory_verus)]
        proof! { assert(2 * (root as int) + 2 <= end); }
        let Some(twice) = root.checked_mul(2) else {
            return;
        };
        let Some(left) = twice.checked_add(1) else {
            return;
        };
        let Some(left_row) = rows.get(left) else {
            return;
        };
        let Some(right) = left.checked_add(1) else {
            return;
        };
        let (child, child_key) = if right < end {
            let Some(right_row) = rows.get(right) else {
                return;
            };
            if matches!(key_order(left_row.key, right_row.key), Ordering::Less) {
                (right, right_row.key)
            } else {
                (left, left_row.key)
            }
        } else {
            (left, left_row.key)
        };
        let Some(root_row) = rows.get(root) else {
            return;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(root < child < end && parent(child as int) == root);
            assert forall|i: int| 0 < i < end && parent(i) == root implies
                key_le(#[trigger] rows@[i].key, child_key) by {
                assert(i == left || i == right);
            }
        }
        if !matches!(key_order(root_row.key, child_key), Ordering::Less) {
            #[cfg(inventory_verus)]
            proof! {
                assert forall|i: int| 0 < i < end && first <= parent(i) implies
                    key_le(#[trigger] rows@[i].key, rows@[parent(i)].key) by {
                    if parent(i) == root { assert(key_le(rows@[i].key, child_key)); }
                }
            }
            return;
        }
        #[cfg(inventory_verus)]
        proof! {
            move_hole(rows@, first as int, end as int, root as int, child as int);
            preserve_suffix_order(rows@, root as int, child as int, end as int);
        }
        swap_rows(rows, root, child);
        root = child;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert forall|i: int| 0 < i < end && first <= parent(i) implies
            key_le(#[trigger] rows@[i].key, rows@[parent(i)].key) by {
            assert(parent(i) < end as int / 2);
        }
    }
}


