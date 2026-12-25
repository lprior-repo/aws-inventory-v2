#[cfg(inventory_verus)]
use super::identity_core::identity_view;
use super::identity_core::{ResourceIdentity, compare_node_identity, node_identity_comparator};
#[cfg(inventory_verus)]
use super::identity_proofs::{
    functional_projection, identity_less, identity_less_total, identity_less_unequal,
    identity_order_deterministic, identity_order_matches, identity_order_matches_relation,
    identity_orders_opposite, identity_orders_transitive, node_identities, node_identities_view,
    nondecreasing, nondecreasing_from_pairwise, order_matches_relation, projected_identity,
    projection_matches, projection_requires,
};
use std::cmp::Ordering;
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::std_specs::slice::{cmp_fn_total_on, compare_le, sorted_by_le};

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn adjacent_duplicate_count(
        keys: Seq<Seq<Seq<u8>>>,
        end: int,
    ) -> nat
        recommends 0 <= end <= keys.len()
        decreases end
    {
        if end <= 1 {
            0
        } else {
            adjacent_duplicate_count(keys, end - 1)
                + if keys[end - 2] == keys[end - 1] { 1nat } else { 0nat }
        }
    }

    proof fn ordering_equality_iff(
        ordering: std::cmp::Ordering,
        left: Seq<Seq<u8>>,
        right: Seq<Seq<u8>>,
    )
        requires match ordering {
            std::cmp::Ordering::Less => identity_less(left, right),
            std::cmp::Ordering::Equal => left == right,
            std::cmp::Ordering::Greater => identity_less(right, left),
        }
        ensures (ordering == std::cmp::Ordering::Equal) == (left == right),
    {
        match ordering {
            std::cmp::Ordering::Less => {
                identity_less_unequal(left, right);
                assert(left != right);
            }
            std::cmp::Ordering::Equal => assert(left == right),
            std::cmp::Ordering::Greater => {
                identity_less_unequal(right, left);
                assert(left != right);
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupingError {
    DuplicateCountOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (ordering == Ordering::Equal)))]
fn ordering_is_equal(ordering: Ordering) -> bool {
    matches!(ordering, Ordering::Equal)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires functional_projection(project),
    ensures result == (projected_identity(project, left) == projected_identity(project, right)),
))]
pub(crate) fn same_resource<'a, T, F>(left: &'a T, right: &'a T, project: F) -> bool
where
    F: Fn(&'a T) -> ResourceIdentity<'a> + Copy,
{
    #[cfg(inventory_verus)]
    proof! {
        projection_requires(project, left);
        projection_requires(project, right);
    }
    let left_key = project(left);
    let right_key = project(right);
    let ordering = compare_node_identity(left_key, right_key);
    let equal = ordering_is_equal(ordering);
    #[cfg(inventory_verus)]
    proof! {
        projection_matches(project, left, left_key);
        projection_matches(project, right, right_key);
        assert(projected_identity(project, left) == identity_view(left_key));
        assert(projected_identity(project, right) == identity_view(right_key));
        ordering_equality_iff(ordering, identity_view(left_key), identity_view(right_key));
        assert(equal == (identity_view(left_key) == identity_view(right_key)));
        assert(equal == (projected_identity(project, left) == projected_identity(project, right)));
    }
    equal
}

#[cfg(inventory_verus)]
macro_rules! prove_comparator_total {
    ($rows:ident, $compare:ident, $project:ident) => {
        proof! {
        let refs = $rows@;
        assert forall|i: int, j: int| #![trigger refs[i], refs[j]]
            0 <= i < refs.len() && 0 <= j < refs.len()
                implies $compare.requires((&refs[i], &refs[j])) by {
            projection_requires($project, refs[i]);
            projection_requires($project, refs[j]);
        }
        assert(cmp_fn_total_on($compare, refs)) by {
            assert forall|i: int, j: int, o1: std::cmp::Ordering, o2: std::cmp::Ordering|
                #![trigger
                    call_ensures($compare, (&refs[i], &refs[j]), o1),
                    call_ensures($compare, (&refs[j], &refs[i]), o2)]
                0 <= i < refs.len() && 0 <= j < refs.len()
                    && call_ensures($compare, (&refs[i], &refs[j]), o1)
                    && call_ensures($compare, (&refs[j], &refs[i]), o2)
                implies o2 == match o1 {
                    Ordering::Less => Ordering::Greater,
                    Ordering::Equal => Ordering::Equal,
                    Ordering::Greater => Ordering::Less,
                } by {
                let left_key = projected_identity($project, refs[i]);
                let right_key = projected_identity($project, refs[j]);
                assert(identity_order_matches(o1, left_key, right_key));
                assert(identity_order_matches(o2, right_key, left_key));
                identity_orders_opposite(left_key, right_key, o1, o2);
            }
            assert forall|i: int, j: int, o1: std::cmp::Ordering, o2: std::cmp::Ordering|
                #![trigger
                    call_ensures($compare, (&refs[i], &refs[j]), o1),
                    call_ensures($compare, (&refs[i], &refs[j]), o2)]
                0 <= i < refs.len() && 0 <= j < refs.len()
                    && call_ensures($compare, (&refs[i], &refs[j]), o1)
                    && call_ensures($compare, (&refs[i], &refs[j]), o2)
                implies o1 == o2 by {
                let left_key = projected_identity($project, refs[i]);
                let right_key = projected_identity($project, refs[j]);
                assert(identity_order_matches(o1, left_key, right_key));
                assert(identity_order_matches(o2, left_key, right_key));
                identity_order_deterministic(left_key, right_key, o1, o2);
            }
            assert forall|i: int, j: int, k: int,
                o1: std::cmp::Ordering, o2: std::cmp::Ordering, o3: std::cmp::Ordering|
                #![trigger
                    call_ensures($compare, (&refs[i], &refs[j]), o1),
                    call_ensures($compare, (&refs[j], &refs[k]), o2),
                    call_ensures($compare, (&refs[i], &refs[k]), o3)]
                0 <= i < refs.len() && 0 <= j < refs.len() && 0 <= k < refs.len()
                    && call_ensures($compare, (&refs[i], &refs[j]), o1)
                    && call_ensures($compare, (&refs[j], &refs[k]), o2)
                    && call_ensures($compare, (&refs[i], &refs[k]), o3)
                    && o1 != Ordering::Greater && o2 != Ordering::Greater
                implies o3 != Ordering::Greater
                    && (o1 == Ordering::Less || o2 == Ordering::Less
                        ==> o3 == Ordering::Less) by {
                let first_key = projected_identity($project, refs[i]);
                let middle_key = projected_identity($project, refs[j]);
                let last_key = projected_identity($project, refs[k]);
                assert(identity_order_matches(o1, first_key, middle_key));
                assert(identity_order_matches(o2, middle_key, last_key));
                assert(identity_order_matches(o3, first_key, last_key));
                identity_orders_transitive(first_key, middle_key, last_key, o1, o2, o3);
            }
        }
        }
    };
}

#[cfg(inventory_verus)]
macro_rules! prove_sorted {
    ($rows:ident, $compare:ident, $project:ident) => {
        proof! {
        let refs = $rows@;
        node_identities_view(refs, $project);
        let keys = node_identities(refs, $project);
        let ordered = |left: &'a T, right: &'a T|
            compare_le($compare, left, right);
        assert(sorted_by_le(refs, ordered));
        assert forall|i: int, j: int| #![trigger refs[i], refs[j]]
            0 <= i < j < refs.len()
                implies keys[i] == keys[j] || identity_less(keys[i], keys[j]) by {
            let left_ref: &'a T = refs[i];
            let right_ref: &'a T = refs[j];
            projection_requires($project, left_ref);
            projection_requires($project, right_ref);
            assert($compare.requires((&left_ref, &right_ref)));
            assert(ordered(left_ref, right_ref));
            assert(forall|ordering: Ordering|
                #[trigger] call_ensures($compare, (&left_ref, &right_ref), ordering)
                    ==> ordering != Ordering::Greater) by {
                reveal(compare_le);
            }
            let ordering = if identity_less(keys[i], keys[j]) {
                Ordering::Less
            } else if identity_less(keys[j], keys[i]) {
                Ordering::Greater
            } else {
                Ordering::Equal
            };
            identity_less_total(keys[i], keys[j]);
            match ordering {
                Ordering::Less | Ordering::Equal | Ordering::Greater => {
                    order_matches_relation(ordering, keys[i], keys[j]);
                }
            }
            assert(call_ensures($compare, (&left_ref, &right_ref), ordering)) by {
                assert(identity_order_matches(
                    ordering,
                    projected_identity($project, left_ref),
                    projected_identity($project, right_ref),
                ));
                assert(projected_identity($project, left_ref) == keys[i]);
                assert(projected_identity($project, right_ref) == keys[j]);
            }
            assert(identity_order_matches(ordering, keys[i], keys[j]));
            identity_order_matches_relation(ordering, keys[i], keys[j]);
            assert(ordering != Ordering::Greater);
            match ordering {
                Ordering::Less => assert(identity_less(keys[i], keys[j])),
                Ordering::Equal => assert(keys[i] == keys[j]),
                Ordering::Greater => assert(false),
            }
        }
        nondecreasing_from_pairwise(keys);
        assert(nondecreasing(keys));
        }
    };
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(
    requires functional_projection(project),
    ensures
        final(rows)@.len() == old(rows)@.len(),
        final(rows)@.to_multiset() == old(rows)@.to_multiset(),
        nondecreasing(node_identities(final(rows)@, project)),
))]
fn sort_rows<'a, T, F>(rows: &mut Vec<&'a T>, project: F)
where
    F: Fn(&'a T) -> ResourceIdentity<'a> + Copy,
{
    let compare = node_identity_comparator!(project);
    #[cfg(inventory_verus)]
    prove_comparator_total!(rows, compare, project);
    rows.as_mut_slice().sort_unstable_by(compare);
    #[cfg(inventory_verus)]
    proof! {
        rows@.to_multiset_ensures();
    }
    #[cfg(inventory_verus)]
    prove_sorted!(rows, compare, project);
    #[cfg(inventory_verus)]
    proof! {
        assert(nondecreasing(node_identities(rows@, project)));
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires functional_projection(project),
    ensures match result {
        Ok(count) => count as nat == adjacent_duplicate_count(
            node_identities(rows@, project), rows@.len() as int),
        Err(GroupingError::DuplicateCountOverflow) => false,
    },
))]
pub(crate) fn count_duplicates<'a, T, F>(rows: &[&'a T], project: F) -> Result<usize, GroupingError>
where
    F: Fn(&'a T) -> ResourceIdentity<'a> + Copy,
{
    if rows.is_empty() {
        #[cfg(inventory_verus)]
        proof! {
            node_identities_view(rows@, project);
            reveal(adjacent_duplicate_count);
        }
        return Ok(0);
    }
    let mut index = 1usize;
    let mut duplicates = 0usize;
    #[cfg(inventory_verus)]
    proof! {
        node_identities_view(rows@, project);
        reveal(adjacent_duplicate_count);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            1 <= index <= rows@.len(),
            functional_projection(project),
            duplicates < index,
            duplicates as nat == adjacent_duplicate_count(
                node_identities(rows@, project), index as int),
        decreases rows@.len() - index,
    ))]
    while index < rows.len() {
        let previous_index = index
            .checked_sub(1)
            .ok_or(GroupingError::DuplicateCountOverflow)?;
        let previous = *rows
            .get(previous_index)
            .ok_or(GroupingError::DuplicateCountOverflow)?;
        let current = *rows
            .get(index)
            .ok_or(GroupingError::DuplicateCountOverflow)?;
        #[cfg(inventory_verus)]
        proof! {
            projection_requires(project, previous);
            projection_requires(project, current);
        }
        let previous_key = project(previous);
        let current_key = project(current);
        let ordering = compare_node_identity(previous_key, current_key);
        let equal = ordering_is_equal(ordering);
        if equal {
            duplicates = duplicates
                .checked_add(1)
                .ok_or(GroupingError::DuplicateCountOverflow)?;
        }
        #[cfg(inventory_verus)]
        proof! {
            node_identities_view(rows@, project);
            let keys = node_identities(rows@, project);
            assert(previous == rows@[index as int - 1]);
            assert(current == rows@[index as int]);
            projection_matches(project, previous, previous_key);
            projection_matches(project, current, current_key);
            assert(keys[index as int - 1] == projected_identity(project, previous));
            assert(keys[index as int] == projected_identity(project, current));
            assert(keys[index as int - 1] == identity_view(previous_key));
            assert(keys[index as int] == identity_view(current_key));
            ordering_equality_iff(ordering, identity_view(previous_key), identity_view(current_key));
            assert((keys[index as int - 1] == keys[index as int]) == equal);
            reveal(adjacent_duplicate_count);
        }
        index = index
            .checked_add(1)
            .ok_or(GroupingError::DuplicateCountOverflow)?;
        #[cfg(inventory_verus)]
        proof! { reveal(adjacent_duplicate_count); }
    }
    Ok(duplicates)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires functional_projection(project),
    ensures match result {
        Ok(count) =>
            final(rows)@.len() == old(rows)@.len()
            && final(rows)@.to_multiset() == old(rows)@.to_multiset()
            && nondecreasing(node_identities(final(rows)@, project))
            && count as nat == adjacent_duplicate_count(
                node_identities(final(rows)@, project), final(rows)@.len() as int),
        Err(GroupingError::DuplicateCountOverflow) => false,
    },
))]
pub(crate) fn sort_and_count_duplicates<'a, T, F>(
    rows: &mut Vec<&'a T>,
    project: F,
) -> Result<usize, GroupingError>
where
    F: Fn(&'a T) -> ResourceIdentity<'a> + Copy,
{
    sort_rows(rows, project);
    count_duplicates(rows, project)
}
