use std::collections::{HashMap, hash_map::Entry};
use std::hash::Hash;

pub(super) fn collect_bindings<'a, I, R, S, K: Ord + Hash>(
    inputs: &'a [I],
    identity: impl Fn(&'a I) -> K,
    classify: impl FnMut(&'a I) -> (R, S),
    is_final: impl Fn(&S) -> bool,
    mut merge: impl FnMut(&mut R, &mut S, R, S),
) -> Vec<R> {
    reduce(
        inputs,
        identity,
        classify,
        is_final,
        |item_classify, existing, state, input| {
            let (next, next_state) = item_classify(input);
            merge(existing, state, next, next_state);
        },
    )
}

pub(super) fn fold_bindings<'a, I, R, S, K: Ord + Hash>(
    inputs: &'a [I],
    identity: impl Fn(&'a I) -> K,
    create: impl FnMut(&'a I) -> (R, S),
    mut merge: impl FnMut(&mut R, &mut S, &'a I),
) -> Vec<R> {
    reduce(
        inputs,
        identity,
        create,
        |_| false,
        |_, result, state, input| merge(result, state, input),
    )
}

#[inline]
fn reduce<'a, I, R, S, K: Ord + Hash, C: FnMut(&'a I) -> (R, S)>(
    inputs: &'a [I],
    identity: impl Fn(&'a I) -> K,
    mut create: C,
    is_final: impl Fn(&S) -> bool,
    merge: impl FnMut(&mut C, &mut R, &mut S, &'a I),
) -> Vec<R> {
    if short_distinct(inputs, &identity) {
        return inputs.iter().map(|input| create(input).0).collect();
    }
    grouped(inputs, identity, create, is_final, merge)
}

fn grouped<'a, I, R, S, K: Ord + Hash, C: FnMut(&'a I) -> (R, S)>(
    inputs: &'a [I],
    identity: impl Fn(&'a I) -> K,
    mut create: C,
    is_final: impl Fn(&S) -> bool,
    mut merge: impl FnMut(&mut C, &mut R, &mut S, &'a I),
) -> Vec<R> {
    const INLINE: usize = 16;
    let mut results = Vec::with_capacity(inputs.len().min(INLINE));
    let mut remaining = inputs.iter();
    let mut slots: [Option<(&I, S)>; INLINE] = [const { None }; INLINE];
    let mut next = 0;
    while let Some(input) = remaining.next() {
        let key = identity(input);
        let predicted = slots
            .get(next)
            .and_then(Option::as_ref)
            .is_some_and(|(prior, _)| identity(prior) == key);
        let index = if predicted {
            Some(next)
        } else {
            slots.iter().position(|slot| {
                slot.as_ref()
                    .is_none_or(|(prior, _)| identity(prior) == key)
            })
        };
        if let Some(i) = index
            && let Some(slot) = slots.get_mut(i)
        {
            let following = i.saturating_add(1);
            next = if following < results.len() {
                following
            } else {
                0
            };
            if let Some((_, state)) = slot {
                if !is_final(state)
                    && let Some(existing) = results.get_mut(i)
                {
                    merge(&mut create, existing, state, input);
                }
            } else {
                let (result, state) = create(input);
                *slot = Some((input, state));
                results.push(result);
            }
        } else {
            let mut tree = std::collections::BTreeMap::new();
            for (current_index, (prior, state)) in slots.into_iter().flatten().enumerate() {
                tree.insert(identity(prior), (current_index, state));
            }
            let mut rest = std::iter::once(input).chain(remaining);
            const TREE_LIMIT: usize = 128;
            while tree.len() < TREE_LIMIT {
                let Some(row) = rest.next() else {
                    return results;
                };
                match tree.entry(identity(row)) {
                    std::collections::btree_map::Entry::Vacant(slot) => {
                        let (result, state) = create(row);
                        slot.insert((results.len(), state));
                        results.push(result);
                    }
                    std::collections::btree_map::Entry::Occupied(slot) => {
                        let (i, state) = slot.into_mut();
                        if !is_final(state)
                            && let Some(existing) = results.get_mut(*i)
                        {
                            merge(&mut create, existing, state, row);
                        }
                    }
                }
            }
            let mut indexed = HashMap::with_capacity(inputs.len().min(4096));
            indexed.extend(tree);
            for current_input in rest {
                match indexed.entry(identity(current_input)) {
                    Entry::Vacant(entry) => {
                        let (result, state) = create(current_input);
                        entry.insert((results.len(), state));
                        results.push(result);
                    }
                    Entry::Occupied(entry) => {
                        let (i, state) = entry.into_mut();
                        if !is_final(state)
                            && let Some(existing) = results.get_mut(*i)
                        {
                            merge(&mut create, existing, state, current_input);
                        }
                    }
                }
            }
            return results;
        }
    }
    results
}

#[inline]
pub(super) fn short_distinct<'a, I, K: Ord>(rows: &'a [I], identity: &impl Fn(&'a I) -> K) -> bool {
    const LIMIT: usize = 64;
    if rows.len() > LIMIT {
        return false;
    }
    if rows.len() > 16
        && let Some(first) = rows.first()
    {
        if let Some(prefix) = rows.get(..12)
            && !linear_distinct(prefix, identity)
        {
            return false;
        }
        let mut scratch = [first; LIMIT];
        let Some(active) = scratch.get_mut(..rows.len()) else {
            return false;
        };
        for (slot, row) in active.iter_mut().zip(rows) {
            *slot = row;
        }
        active.sort_unstable_by_key(|row| identity(row));
        return active
            .array_windows()
            .all(|[left, right]| identity(left) != identity(right));
    }
    linear_distinct(rows, identity)
}

#[inline]
fn linear_distinct<'a, I, K: Eq>(mut rows: &'a [I], identity: &impl Fn(&'a I) -> K) -> bool {
    while let [first, rest @ ..] = rows {
        if rest.is_empty() {
            break;
        }
        let key = identity(first);
        if rest.iter().any(|row| identity(row) == key) {
            return false;
        }
        rows = rest;
    }
    true
}
