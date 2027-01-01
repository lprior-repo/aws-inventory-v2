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

struct Groups<R, C, F, M> {
    results: Vec<R>,
    create: C,
    is_final: F,
    merge: M,
}

impl<R, C, F, M> Groups<R, C, F, M> {
    fn update<'a, I, S>(&mut self, index: usize, state: &mut S, input: &'a I)
    where
        F: Fn(&S) -> bool,
        M: FnMut(&mut C, &mut R, &mut S, &'a I),
    {
        if !(self.is_final)(state)
            && let Some(existing) = self.results.get_mut(index)
        {
            (self.merge)(&mut self.create, existing, state, input);
        }
    }
}

fn spill<'a, I: 'a, S, K: Ord + Hash, R, C, F, M>(
    mut groups: Groups<R, C, F, M>,
    mut tree: std::collections::BTreeMap<K, (usize, S)>,
    mut rest: impl Iterator<Item = &'a I>,
    identity: impl Fn(&'a I) -> K,
    capacity: usize,
) -> Vec<R>
where
    C: FnMut(&'a I) -> (R, S),
    F: Fn(&S) -> bool,
    M: FnMut(&mut C, &mut R, &mut S, &'a I),
{
    const TREE_LIMIT: usize = 128;
    for row in rest.by_ref() {
        match tree.entry(identity(row)) {
            std::collections::btree_map::Entry::Vacant(slot) => {
                let (result, state) = (groups.create)(row);
                slot.insert((groups.results.len(), state));
                groups.results.push(result);
            }
            std::collections::btree_map::Entry::Occupied(slot) => {
                let (i, state) = slot.into_mut();
                groups.update(*i, state, row);
            }
        }
        if tree.len() >= TREE_LIMIT {
            break;
        }
    }
    if tree.len() < TREE_LIMIT {
        return groups.results;
    }
    let mut indexed = HashMap::with_capacity(capacity.min(4096));
    indexed.extend(tree);
    for current_input in rest {
        match indexed.entry(identity(current_input)) {
            Entry::Vacant(entry) => {
                let (result, state) = (groups.create)(current_input);
                entry.insert((groups.results.len(), state));
                groups.results.push(result);
            }
            Entry::Occupied(entry) => {
                let (i, state) = entry.into_mut();
                groups.update(*i, state, current_input);
            }
        }
    }
    groups.results
}

fn grouped<'a, I, R, S, K: Ord + Hash, C: FnMut(&'a I) -> (R, S)>(
    inputs: &'a [I],
    identity: impl Fn(&'a I) -> K,
    create: C,
    is_final: impl Fn(&S) -> bool,
    merge: impl FnMut(&mut C, &mut R, &mut S, &'a I),
) -> Vec<R> {
    const INLINE: usize = 16;
    let mut groups = Groups {
        results: Vec::with_capacity(inputs.len().min(INLINE)),
        create,
        is_final,
        merge,
    };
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
        let Some((i, slot)) = index.and_then(|i| slots.get_mut(i).map(|slot| (i, slot))) else {
            let mut tree = std::collections::BTreeMap::new();
            for (current_index, (prior, state)) in slots.into_iter().flatten().enumerate() {
                tree.insert(identity(prior), (current_index, state));
            }
            let rest = std::iter::once(input).chain(remaining);
            return spill(groups, tree, rest, identity, inputs.len());
        };
        let following = i.saturating_add(1);
        next = if following < groups.results.len() {
            following
        } else {
            0
        };
        if let Some((_, state)) = slot {
            groups.update(i, state, input);
        } else {
            let (result, state) = (groups.create)(input);
            *slot = Some((input, state));
            groups.results.push(result);
        }
    }
    groups.results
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
