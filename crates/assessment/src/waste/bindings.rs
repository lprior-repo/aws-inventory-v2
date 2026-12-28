pub(super) fn collect_bindings<'a, I, R, S, K: Ord>(
    inputs: &'a [I],
    identity: impl Fn(&'a I) -> K,
    classify: impl FnMut(&'a I) -> (R, S),
    is_final: impl Fn(&S) -> bool,
    mut merge: impl FnMut(&mut R, &mut S, R, S),
) -> Vec<R> {
    collect_indexed_bindings(
        inputs,
        identity,
        classify,
        is_final,
        |_, existing, state, result, next| merge(existing, state, result, next),
    )
}

pub(super) fn collect_indexed_bindings<'a, I, R, S, K: Ord>(
    inputs: &'a [I],
    identity: impl Fn(&'a I) -> K,
    mut classify: impl FnMut(&'a I) -> (R, S),
    is_final: impl Fn(&S) -> bool,
    mut merge: impl FnMut(usize, &mut R, &mut S, R, S),
) -> Vec<R> {
    if inputs.len() <= 1 {
        return inputs.iter().map(|input| classify(input).0).collect();
    }
    const LINEAR_LIMIT: usize = 16;
    let mut results = Vec::with_capacity(inputs.len().min(8));
    let mut linear: [Option<(&'a I, S)>; LINEAR_LIMIT] = [const { None }; LINEAR_LIMIT];
    let mut indexed = std::collections::BTreeMap::new();
    for input in inputs {
        let key = identity(input);
        let (index, state) = if indexed.is_empty()
            && let Some((index, slot)) = linear.iter_mut().enumerate().find(|(_, slot)| {
                slot.as_ref()
                    .is_none_or(|(other, _)| identity(other) == key)
            }) {
            match slot {
                Some((_, state)) => (index, state),
                None => {
                    let (result, state) = classify(input);
                    *slot = Some((input, state));
                    results.push(result);
                    continue;
                }
            }
        } else {
            use std::collections::btree_map::Entry;
            if indexed.is_empty() {
                for (index, slot) in linear.iter_mut().enumerate() {
                    if let Some((prior, state)) = slot.take() {
                        indexed.insert(identity(prior), (index, state));
                    }
                }
            }
            match indexed.entry(key) {
                Entry::Vacant(entry) => {
                    let (result, state) = classify(input);
                    entry.insert((results.len(), state));
                    results.push(result);
                    continue;
                }
                Entry::Occupied(entry) => {
                    let (index, state) = entry.into_mut();
                    (*index, state)
                }
            }
        };
        if !is_final(state)
            && let Some(existing) = results.get_mut(index)
        {
            let (next, next_state) = classify(input);
            merge(index, existing, state, next, next_state);
        }
    }
    results
}
