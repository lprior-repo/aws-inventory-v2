#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(flux, flux::sig(fn(items: &[T][@n], start: usize, same_group: F) -> Option<usize{v: start < v && v <= n}>[start < n]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires
        forall|i: int| start < i < items@.len() ==>
            call_requires(same_group, (&items[start as int], &items[i])),
    ensures
        result.is_some() == (start < items@.len()),
        result.is_some() ==> start < result->Some_0 <= items@.len(),
        result.is_some() ==> forall|i: int| start < i < result->Some_0 ==>
            call_ensures(same_group, (&items[start as int], &items[i]), true),
        result.is_some() && result->Some_0 < items@.len() ==>
            call_ensures(same_group, (&items[start as int], &items[result->Some_0 as int]), false),
))]
pub(super) fn group_end<T, F: Fn(&T, &T) -> bool>(
    items: &[T],
    start: usize,
    same_group: F,
) -> Option<usize> {
    if start >= items.len() {
        return None;
    }
    let first = items.get(start);
    let mut end = start;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            start <= end < items@.len(),
            first == Some(&items[start as int]),
            forall|i: int| start < i < items@.len() ==>
                call_requires(same_group, (&items[start as int], &items[i])),
            forall|i: int| start < i <= end ==>
                call_ensures(same_group, (&items[start as int], &items[i]), true),
        decreases items@.len() - end,
    ))]
    loop {
        let Some(next) = end.checked_add(1) else {
            return Some(items.len());
        };
        if next >= items.len() {
            return Some(items.len());
        }
        match (first, items.get(next)) {
            (Some(head), Some(item)) if same_group(head, item) => end = next,
            _ => return Some(next),
        }
    }
}

#[cfg(all(test, not(any(inventory_verus, flux))))]
mod tests {
    use super::group_end;

    #[test]
    fn rejects_invalid_start_and_stops_at_first_mismatch() {
        assert_eq!(group_end(&[] as &[u8], 0, |a, b| a == b), None);
        let items = [1u8, 1, 2, 2, 1];
        assert_eq!(group_end(&items, items.len(), |a, b| a == b), None);
        assert_eq!(group_end(&items, usize::MAX, |a, b| a == b), None);
        assert_eq!(group_end(&items, 0, |a, b| a == b), Some(2));
        assert_eq!(group_end(&items, 1, |a, b| a == b), Some(2));
        assert_eq!(group_end(&items, 2, |a, b| a == b), Some(4));
        assert_eq!(group_end(&items, 4, |a, b| a == b), Some(5));
        assert_eq!(group_end(&items, 0, |_, _| true), Some(5));
        assert_eq!(group_end(&items, 0, |_, _| false), Some(1));
    }

    #[test]
    fn contiguous_runs_partition_every_binary_sequence() -> Result<(), &'static str> {
        for len in 0..=8 {
            for bits in 0..(1usize << len) {
                let items: Vec<bool> = (0..len).map(|i| bits & (1 << i) != 0).collect();
                let mut start = 0;
                let mut covered = 0;
                while start < items.len() {
                    let end = group_end(&items, start, |a, b| a == b)
                        .ok_or("group missing for valid starting index")?;
                    assert!(start < end && end <= items.len());
                    assert!(items[start..end].iter().all(|item| *item == items[start]));
                    assert!(end == items.len() || items[end] != items[start]);
                    covered += end - start;
                    start = end;
                }
                assert_eq!(covered, items.len());
            }
        }
        Ok(())
    }
}
