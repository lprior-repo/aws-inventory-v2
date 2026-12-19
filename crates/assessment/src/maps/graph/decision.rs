#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[macro_use]
#[path = "decision/identity_macros.rs"]
mod identity_macros;

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn candidate_project_view<'a, N, F>(nodes: NodeCandidates<'a, N, F>) -> F {
        nodes.project
    }

    pub(crate) closed spec fn candidate_refs_view<'a, N, F>(nodes: NodeCandidates<'a, N, F>) -> Seq<&'a N> {
        borrowed_rows_refs(nodes.rows)
    }

    pub(crate) closed spec fn candidate_source_view<'a, N, F>(nodes: NodeCandidates<'a, N, F>) -> Seq<N> {
        borrowed_rows_source(nodes.rows)
    }

    pub(crate) closed spec fn admitted_project_view<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> F {
        nodes.0.project
    }

    pub(crate) closed spec fn admitted_refs_view<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> Seq<&'a N> {
        borrowed_rows_refs(nodes.0.rows)
    }

    pub(crate) closed spec fn admitted_source_view<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> Seq<N> {
        borrowed_rows_source(nodes.0.rows)
    }

    pub(crate) closed spec fn borrowed_rows_refs<'a, T>(rows: BorrowedRows<'a, T>) -> Seq<&'a T> {
        rows.refs@
    }

    pub(crate) closed spec fn borrowed_rows_source<'a, T>(rows: BorrowedRows<'a, T>) -> Seq<T> {
        rows._source@
    }

}

#[cfg(inventory_verus)]
#[path = "decision/identity_proofs.rs"]
pub(crate) mod identity_proofs;
#[cfg(inventory_verus)]
use self::identity_proofs::{
    admitted_keys, admitted_project, admitted_refs, admitted_source,
    borrowed_refs, borrowed_source,
    byte_less, duplicate_is_first, first_duplicate,
        functional_projection, identity_irreflexive, identity_less, identity_less_total, identity_order_at,
        identity_order_deterministic, identity_order_matches, identity_order_matches_is_greater,
        order_matches_relation, identity_orders_opposite,
        identity_orders_transitive, identity_transitive, identity_less_unequal, identity_view,
        identity_order_matches_relation,
    identity_absent, identity_absent_implies_forall,
        lex_less, lex_witness, lex_witness_implies_less,
    node_identities, node_identities_view, nondecreasing, nondecreasing_from_pairwise,
    identity_nondecreasing_transitive, ordered_prefix, ordered_prefix_empty, ordered_prefix_pairs,
    ordered_prefix_from_pairs, ordered_prefix_restrict, ordered_prefix_complete,
    admitted_nodes_views, preserves_rows_by_index, nondecreasing_pair, payloads_ref_permutation,
    payloads, preserves_rows,
    projected_identity, projection_matches, projection_requires, search_left_partition,
    search_partition_excludes, search_right_partition, ordered_rows_admitted,
};

graph_limits! {
    pub const MAX_GRAPH_NODES: usize = 2_000;
    pub const MAX_GRAPH_EDGES: usize = 4_000;
    pub const MAX_GRAPH_EVIDENCE: usize = 16_384;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum SnapshotCoverage {
    Complete,
    Partial,
    Failed,
    Unobserved,
}

#[cfg_attr(
    flux,
    flux::sig(fn(nodes: usize, edges: usize, evidence: usize) -> bool[nodes <= 2000 && edges <= 4000 && evidence <= 16384])
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (nodes <= 2000 && edges <= 4000 && evidence <= 16384),
    )
)]
pub(crate) fn bounds_admitted(nodes: usize, edges: usize, evidence: usize) -> bool {
    nodes <= MAX_GRAPH_NODES && edges <= MAX_GRAPH_EDGES && evidence <= MAX_GRAPH_EVIDENCE
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn coverage_admitted_spec(coverage: SnapshotCoverage) -> bool {
        match coverage {
            SnapshotCoverage::Complete | SnapshotCoverage::Partial => true,
            SnapshotCoverage::Failed | SnapshotCoverage::Unobserved => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == coverage_admitted_spec(coverage),
    )
)]
pub(crate) fn coverage_admitted(coverage: SnapshotCoverage) -> bool {
    matches!(
        coverage,
        SnapshotCoverage::Complete | SnapshotCoverage::Partial
    )
}

pub(crate) type ResourceIdentity<'a> = (&'a [u8], &'a [u8], &'a [u8], &'a [u8]);

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(identity => ensures
    identity.0@ == account.spec_bytes()
        && identity.1@ == region.spec_bytes()
        && identity.2@ == kind.spec_bytes()
        && identity.3@ == id.spec_bytes(),
))]
pub(crate) fn identity_from_parts<'a>(
    account: &'a str,
    region: &'a str,
    kind: &'a str,
    id: &'a str,
) -> ResourceIdentity<'a> {
    (
        account.as_bytes(),
        region.as_bytes(),
        kind.as_bytes(),
        id.as_bytes(),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum IdentityOrder {
    Less,
    Equal,
    Greater,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum NodeAdmissionError<'a, N> {
    DuplicateNode(&'a N),
    OutOfOrder,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct BorrowedRows<'a, T> {
    refs: Vec<&'a T>,
    _source: &'a [T],
}

impl<'a, T> BorrowedRows<'a, T> {
    #[cfg_attr(inventory_verus, verus_spec(
        requires
            forall|i: int, j: int| #![trigger borrowed_refs(*old(self))[i], borrowed_refs(*old(self))[j]]
                0 <= i < borrowed_refs(*old(self)).len() && 0 <= j < borrowed_refs(*old(self)).len()
                    ==> compare.requires((&borrowed_refs(*old(self))[i], &borrowed_refs(*old(self))[j])),
            vstd::std_specs::slice::cmp_fn_total_on(compare, borrowed_refs(*old(self))),
        ensures
            borrowed_refs(*final(self)).len() == borrowed_refs(*old(self)).len(),
            borrowed_refs(*final(self)).to_multiset() == borrowed_refs(*old(self)).to_multiset(),
            borrowed_source(*final(self)) == borrowed_source(*old(self)),
            vstd::std_specs::slice::sorted_by_le(
                borrowed_refs(*final(self)),
                |left: &'a T, right: &'a T|
                    vstd::std_specs::slice::compare_le(compare, left, right),
            ),
    ))]
    pub(crate) fn sort_unstable_by<C>(&mut self, compare: C)
    where
        C: Fn(&&'a T, &&'a T) -> std::cmp::Ordering,
    {
        self.refs.sort_unstable_by(compare);
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result@ == borrowed_refs(*self)))]
    pub(crate) fn as_slice(&self) -> &[&'a T] {
        self.refs.as_slice()
    }

    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires functional_projection(project),
        ensures
            functional_projection(candidate_project_view(result)),
            candidate_refs_view(result).len() == borrowed_refs(self).len(),
            candidate_refs_view(result).to_multiset() =~= borrowed_refs(self).to_multiset(),
            candidate_source_view(result) == borrowed_source(self),
            candidate_project_view(result) == project,
            nondecreasing(node_identities(candidate_refs_view(result), project)),
    ))]
    pub(crate) fn sort_nodes<F>(mut self, project: F) -> NodeCandidates<'a, T, F>
    where
        F: Fn(&'a T) -> ResourceIdentity<'a> + Copy,
    {
        let compare = node_identity_comparator!(project);
        #[cfg(inventory_verus)]
        proof! {
            let refs = borrowed_refs(self);
            assert forall|i: int, j: int| #![trigger refs[i], refs[j]]
                0 <= i < refs.len() && 0 <= j < refs.len()
                    implies compare.requires((&refs[i], &refs[j])) by {
                projection_requires(project, refs[i]);
                projection_requires(project, refs[j]);
            }
            assert(vstd::std_specs::slice::cmp_fn_total_on(compare, refs)) by {
                assert forall|i: int, j: int, o1: std::cmp::Ordering, o2: std::cmp::Ordering|
                    #![trigger
                        call_ensures(compare, (&refs[i], &refs[j]), o1),
                        call_ensures(compare, (&refs[j], &refs[i]), o2)]
                    0 <= i < refs.len() && 0 <= j < refs.len()
                        && call_ensures(compare, (&refs[i], &refs[j]), o1)
                        && call_ensures(compare, (&refs[j], &refs[i]), o2)
                    implies o2 == match o1 {
                        std::cmp::Ordering::Less => std::cmp::Ordering::Greater,
                        std::cmp::Ordering::Equal => std::cmp::Ordering::Equal,
                        std::cmp::Ordering::Greater => std::cmp::Ordering::Less,
                    } by {
                    let left_key = projected_identity(project, refs[i]);
                    let right_key = projected_identity(project, refs[j]);
                    assert(identity_order_matches(o1, left_key, right_key));
                    assert(identity_order_matches(o2, right_key, left_key));
                    identity_orders_opposite(left_key, right_key, o1, o2);
                }
                assert forall|i: int, j: int, o1: std::cmp::Ordering, o2: std::cmp::Ordering|
                    #![trigger
                        call_ensures(compare, (&refs[i], &refs[j]), o1),
                        call_ensures(compare, (&refs[i], &refs[j]), o2)]
                    0 <= i < refs.len() && 0 <= j < refs.len()
                        && call_ensures(compare, (&refs[i], &refs[j]), o1)
                        && call_ensures(compare, (&refs[i], &refs[j]), o2)
                    implies o1 == o2 by {
                    let left_key = projected_identity(project, refs[i]);
                    let right_key = projected_identity(project, refs[j]);
                    assert(identity_order_matches(o1, left_key, right_key));
                    assert(identity_order_matches(o2, left_key, right_key));
                    identity_order_deterministic(left_key, right_key, o1, o2);
                }
                assert forall|i: int, j: int, k: int,
                    o1: std::cmp::Ordering, o2: std::cmp::Ordering, o3: std::cmp::Ordering|
                    #![trigger
                        call_ensures(compare, (&refs[i], &refs[j]), o1),
                        call_ensures(compare, (&refs[j], &refs[k]), o2),
                        call_ensures(compare, (&refs[i], &refs[k]), o3)]
                    0 <= i < refs.len() && 0 <= j < refs.len()
                        && 0 <= k < refs.len()
                        && call_ensures(compare, (&refs[i], &refs[j]), o1)
                        && call_ensures(compare, (&refs[j], &refs[k]), o2)
                        && call_ensures(compare, (&refs[i], &refs[k]), o3)
                        && o1 != std::cmp::Ordering::Greater
                        && o2 != std::cmp::Ordering::Greater
                    implies o3 != std::cmp::Ordering::Greater
                        && (o1 == std::cmp::Ordering::Less || o2 == std::cmp::Ordering::Less
                            ==> o3 == std::cmp::Ordering::Less) by {
                    let first_key = projected_identity(project, refs[i]);
                    let middle_key = projected_identity(project, refs[j]);
                    let last_key = projected_identity(project, refs[k]);
                    assert(identity_order_matches(o1, first_key, middle_key));
                    assert(identity_order_matches(o2, middle_key, last_key));
                    assert(identity_order_matches(o3, first_key, last_key));
                    identity_orders_transitive(first_key, middle_key, last_key, o1, o2, o3);
                }
            }
        }
        self.sort_unstable_by(compare);
        #[cfg(inventory_verus)]
        proof! { borrowed_refs(self).to_multiset_ensures(); }
        let result = NodeCandidates {
            rows: self,
            project,
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(candidate_refs_view);
            reveal(candidate_project_view);
            reveal(candidate_source_view);
            let refs = candidate_refs_view(result);
            node_identities_view(refs, result.project);
            let keys = node_identities(refs, result.project);
            let ordered = |left: &'a T, right: &'a T|
                vstd::std_specs::slice::compare_le(compare, left, right);
            assert(vstd::std_specs::slice::sorted_by_le(refs, ordered));
            assert forall|i: int, j: int| #![trigger refs[i], refs[j]]
                0 <= i < j < refs.len()
                    implies keys[i] == keys[j] || identity_less(keys[i], keys[j]) by {
                let left = refs[i];
                let right = refs[j];
                let left_ref: &'a T = left;
                let right_ref: &'a T = right;
                projection_requires(project, left_ref);
                projection_requires(project, right_ref);
                assert(compare.requires((&left_ref, &right_ref)));
                assert(ordered(left_ref, right_ref));
                assert(forall|ordering: std::cmp::Ordering|
                    #[trigger] call_ensures(compare, (&left_ref, &right_ref), ordering)
                        ==> ordering != std::cmp::Ordering::Greater) by {
                    reveal(vstd::std_specs::slice::compare_le);
                }
                assert(keys[i] == projected_identity(result.project, refs[i]));
                assert(keys[j] == projected_identity(result.project, refs[j]));
                let ordering = if identity_less(keys[i], keys[j]) {
                    std::cmp::Ordering::Less
                } else if identity_less(keys[j], keys[i]) {
                    std::cmp::Ordering::Greater
                } else {
                    std::cmp::Ordering::Equal
                };
                identity_less_total(keys[i], keys[j]);
                match ordering {
                    std::cmp::Ordering::Less => {
                        order_matches_relation(ordering, keys[i], keys[j]);
                    }
                    std::cmp::Ordering::Equal => {
                        assert(keys[i] == keys[j]);
                        order_matches_relation(ordering, keys[i], keys[j]);
                    }
                    std::cmp::Ordering::Greater => {
                        order_matches_relation(ordering, keys[i], keys[j]);
                    }
                }
                assert(call_ensures(compare, (&left_ref, &right_ref), ordering)) by {
                    assert(identity_order_matches(
                        ordering,
                        projected_identity(project, left_ref),
                        projected_identity(project, right_ref),
                    ));
                    assert(projected_identity(project, left_ref) == keys[i]);
                    assert(projected_identity(project, right_ref) == keys[j]);
                }
                assert(identity_order_matches(ordering, keys[i], keys[j]));
                identity_order_matches_relation(ordering, keys[i], keys[j]);
                assert(ordering != std::cmp::Ordering::Greater);
                match ordering {
                    std::cmp::Ordering::Less => assert(identity_less(keys[i], keys[j])),
                    std::cmp::Ordering::Equal => assert(keys[i] == keys[j]),
                    std::cmp::Ordering::Greater => assert(false),
                }
            }
            assert forall|i: int, j: int| #![trigger refs[i], refs[j]]
                0 <= i < j < refs.len()
                    implies keys[i] == keys[j] || identity_less(keys[i], keys[j]) by {
                assert(keys[i] == keys[j] || identity_less(keys[i], keys[j]));
            }
            nondecreasing_from_pairwise(keys);
            assert(nondecreasing(keys));
            assert(nondecreasing(node_identities(refs, result.project)));
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct NodeCandidates<'a, N, F> {
    rows: BorrowedRows<'a, N>,
    project: F,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) struct AdmittedNodes<'a, N, F>(NodeCandidates<'a, N, F>);

impl<'a, N, F> AdmittedNodes<'a, N, F> {
    pub(crate) fn as_slice(&self) -> &[&'a N] {
        self.0.rows.as_slice()
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires rows@.len() == 0 && functional_projection(project),
    ensures match result {
        Ok(nodes) => admitted_source(nodes) == source@
            && preserves_rows(admitted_refs(nodes), source@)
            && ordered_prefix(admitted_keys(nodes), admitted_refs(nodes).len() - 1)
            && admitted_refs(nodes).len() == source@.len(),
        Err(NodeAdmissionError::DuplicateNode(_))
        | Err(NodeAdmissionError::OutOfOrder) => true,
    },
))]
pub(crate) fn canonicalize_nodes<'a, N: Eq, F>(
    source: &'a [N],
    rows: Vec<&'a N>,
    project: F,
) -> Result<AdmittedNodes<'a, N, F>, NodeAdmissionError<'a, N>>
where
    F: Copy + Fn(&'a N) -> ResourceIdentity<'a>,
{
    let collected = collect_borrowed(source, rows);
    #[cfg(inventory_verus)]
    proof_decl! { let ghost collected_refs = borrowed_refs(collected); }
    let candidates = collected.sort_nodes(project);
    #[cfg(inventory_verus)]
    proof_decl! { let ghost candidate_refs = candidate_refs_view(candidates); }
    let result = admit_nodes(candidates);
    #[cfg(inventory_verus)]
    proof! {
        if let Ok(nodes) = &result {
            assert(result@ matches Ok(_));
            reveal(candidate_refs_view);
            reveal(borrowed_refs);
            reveal(borrowed_rows_refs);
            reveal(admitted_refs_view);
            reveal(preserves_rows);
            let sorted_refs = candidate_refs;
            assert(sorted_refs.len() == collected_refs.len());
            assert(sorted_refs.to_multiset() =~= collected_refs.to_multiset());
            assert(admitted_refs(*nodes) == sorted_refs);
            assert(admitted_refs(*nodes).len() == collected_refs.len());
            payloads_ref_permutation(admitted_refs(*nodes), collected_refs);
            assert(preserves_rows(collected_refs, source@));
            assert(payloads(admitted_refs(*nodes)).to_multiset()
                =~= payloads(collected_refs).to_multiset());
            assert(preserves_rows(admitted_refs(*nodes), source@));
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_spec(order => ensures
    match order {
        IdentityOrder::Less => identity_less(identity_view(left), identity_view(right)),
        IdentityOrder::Greater => identity_less(identity_view(right), identity_view(left)),
        IdentityOrder::Equal => identity_view(left) == identity_view(right),
    },
))]
fn compare_identity(left: ResourceIdentity<'_>, right: ResourceIdentity<'_>) -> IdentityOrder {
    #[cfg(inventory_verus)]
    proof! {}
    let order = compare_bytes(left.0, right.0);
    if !matches!(order, IdentityOrder::Equal) {
        #[cfg(inventory_verus)]
        proof! { identity_order_at(left, right, 0, order); }
        return order;
    }
    let order = compare_bytes(left.1, right.1);
    if !matches!(order, IdentityOrder::Equal) {
        #[cfg(inventory_verus)]
        proof! { identity_order_at(left, right, 1, order); }
        return order;
    }
    let order = compare_bytes(left.2, right.2);
    if !matches!(order, IdentityOrder::Equal) {
        #[cfg(inventory_verus)]
        proof! { identity_order_at(left, right, 2, order); }
        return order;
    }
    let order = compare_bytes(left.3, right.3);
    #[cfg(inventory_verus)]
    proof! { identity_order_at(left, right, 3, order); }
    order
}

#[cfg_attr(inventory_verus, verus_spec(order => ensures
    match order {
        std::cmp::Ordering::Less => identity_less(identity_view(left), identity_view(right)),
        std::cmp::Ordering::Equal => identity_view(left) == identity_view(right),
        std::cmp::Ordering::Greater => identity_less(identity_view(right), identity_view(left)),
    },
))]
pub(crate) fn compare_node_identity(
    left: ResourceIdentity<'_>,
    right: ResourceIdentity<'_>,
) -> std::cmp::Ordering {
    match compare_identity(left, right) {
        IdentityOrder::Less => std::cmp::Ordering::Less,
        IdentityOrder::Equal => std::cmp::Ordering::Equal,
        IdentityOrder::Greater => std::cmp::Ordering::Greater,
    }
}

identity_search!(lower, upper, middle, rows, target, project, row, row_key, order,);

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(index =>
    requires
        functional_projection(project),
        ordered_rows_admitted(rows@, project),
    ensures match (claimed, verified, index) {
                (Some(target), true, Some(found)) =>
                    0 <= found < rows@.len()
                        && projected_identity(project, rows[found as int]) == identity_view(target),
                (Some(target), true, None) => identity_absent(
                    rows@, identity_view(target), project,
                ),
                (_, false, None) | (None, true, None) => true,
        _ => false,
    },
))]
pub(crate) fn verified_target_index<'a, N, F: Copy + Fn(&'a N) -> ResourceIdentity<'a>>(
    rows: &[&'a N],
    claimed: Option<ResourceIdentity<'a>>,
    verified: bool,
    project: F,
) -> Option<usize> {
    if verified {
        match claimed {
            Some(target) => find_identity(rows, target, project).ok(),
            None => None,
        }
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    functional_projection(project),
    ordered_rows_admitted(rows@, project),
    ensures match result {
        Some((source_index, target_index)) =>
            source_index < rows@.len()
                && projected_identity(project, rows[source_index as int]) == identity_view(source)
                && match (claimed_target, verified, target_index) {
                    (Some(target), true, Some(index)) =>
                        index < rows@.len()
                            && projected_identity(project, rows[index as int]) == identity_view(target),
                    (_, false, None) => true,
                    _ => false,
                },
        None =>
            (forall|index: int| #![trigger rows[index]]
                0 <= index < rows@.len()
                    ==> projected_identity(project, rows[index]) != identity_view(source))
            || (verified && match claimed_target {
                Some(target) => forall|index: int| #![trigger rows[index]]
                    0 <= index < rows@.len()
                        ==> projected_identity(project, rows[index]) != identity_view(target),
                None => true,
            }),
    },
))]
pub(crate) fn route_indices<'a, N, F: Copy + Fn(&'a N) -> ResourceIdentity<'a>>(
    rows: &[&'a N],
    source: ResourceIdentity<'a>,
    claimed_target: Option<ResourceIdentity<'a>>,
    verified: bool,
    project: F,
) -> Option<(usize, Option<usize>)> {
    let source_index = match find_identity(rows, source, project) {
        Ok(index) => index,
        Err(_) => {
            #[cfg(inventory_verus)]
            proof! {
                identity_absent_implies_forall(rows@, identity_view(source), project);
            }
            return None;
        }
    };
    let target_index = verified_target_index(rows, claimed_target, verified, project);
    if verified && target_index.is_none() {
        #[cfg(inventory_verus)]
        if let Some(target) = claimed_target {
            proof! {
                identity_absent_implies_forall(rows@, identity_view(target), project);
            }
        }
        return None;
    }
    Some((source_index, target_index))
}


#[cfg(inventory_verus)]
checked_rows! {
    verus, 'a, N, F, T, left, right, index, order, candidates, admitted, nodes, project, previous, next,
    previous_key, next_key, source, rows, left_byte, right_byte, next_index,
    [
        -> (result: IdentityOrder)
        ensures
            match result {
                IdentityOrder::Less => lex_less(left@, right@, byte_less()),
                IdentityOrder::Greater => lex_less(right@, left@, byte_less()),
                IdentityOrder::Equal => left@ == right@,
            },
    ],
    [
        invariant index <= left@.len(), index <= right@.len(),
            forall|i: int| #![trigger left@[i], right@[i]] 0 <= i < index ==> left@[i] == right@[i],
        decreases left@.len() - index,
    ],
    [
        proof {
            assert(next_index as int == index as int + 1);
            assert(left@[index as int] == left_byte);
            assert(right@[index as int] == right_byte);
            assert(left_byte == right_byte);
            assert forall|i: int| #![trigger left@[i], right@[i]]
                0 <= i < next_index as int implies left@[i] == right@[i] by {
                if i < index as int {
                    assert(left@[i] == right@[i]);
                } else {
                    assert(i == index as int);
                    assert(left@[i] == left_byte);
                    assert(right@[i] == right_byte);
                }
            }
        }
    ],
    [
        proof {
            assert forall|i: int| #![trigger left@[i], right@[i]]
                0 <= i < index implies left@[i] == right@[i] by {
                assert(left@[i] == right@[i]);
            }
            assert(left@[index as int] == left_byte);
            assert(right@[index as int] == right_byte);
            match order {
                IdentityOrder::Less => {
                    assert(left_byte < right_byte);
                    assert(lex_witness(left@, right@, byte_less(), index as int));
                    lex_witness_implies_less(left@, right@, byte_less(), index as int);
                }
                IdentityOrder::Greater => {
                    assert(right_byte < left_byte);
                    assert(lex_witness(right@, left@, byte_less(), index as int));
                    lex_witness_implies_less(right@, left@, byte_less(), index as int);
                }
                IdentityOrder::Equal => assert(false),
            }
        }
    ],
    [
        proof {
            assert forall|i: int| #![trigger left@[i], right@[i]]
                0 <= i < index implies left@[i] == right@[i] by {
                assert(left@[i] == right@[i]);
            }
            match order {
                IdentityOrder::Less => {
                    assert(index as int == left@.len());
                    assert((index as int) < right@.len());
                    assert(lex_witness(left@, right@, byte_less(), index as int));
                    lex_witness_implies_less(left@, right@, byte_less(), index as int);
                }
                IdentityOrder::Greater => {
                    assert(index as int == right@.len());
                    assert((index as int) < left@.len());
                    assert(lex_witness(right@, left@, byte_less(), index as int));
                    lex_witness_implies_less(right@, left@, byte_less(), index as int);
                }
                IdentityOrder::Equal => {
                    assert(index as int == left@.len());
                    assert(index as int == right@.len());
                    assert(left@ =~= right@);
                    assert(left@ == right@);
                }
            }
        }
    ],
    [
        -> (result: Result<AdmittedNodes<'a, N, F>, NodeAdmissionError<'a, N>>)
        requires
            functional_projection(candidate_project_view(candidates)),
            nondecreasing(node_identities(candidate_refs_view(candidates), candidate_project_view(candidates))),
        ensures {
                    let input = candidate_refs_view(candidates);
                    let keys = node_identities(input, candidate_project_view(candidates));
                    match result {
                        Ok(admitted) => admitted_refs(admitted) == candidate_refs_view(candidates)
                            && admitted_keys(admitted) == keys
                            && ordered_prefix(
                                admitted_keys(admitted),
                                admitted_refs(admitted).len() - 1,
                            )
            && admitted_refs(admitted) == input
            && admitted_source(admitted) == candidate_source_view(candidates)
            && admitted_refs(admitted).len() == input.len()
            && ordered_prefix(admitted_keys(admitted), keys.len() - 1),
                Err(NodeAdmissionError::DuplicateNode(node)) => exists|i: int|
                    0 <= i && i + 1 < input.len() && i + 1 < keys.len()
                        && node == input[i] && #[trigger] keys[i] == keys[i + 1]
                        && ordered_prefix(keys, i)
                        && (nondecreasing(keys) ==> first_duplicate(keys, i)),
                Err(NodeAdmissionError::OutOfOrder) => !nondecreasing(keys) && (exists|i: int|
                    0 <= i && i + 1 < input.len() && i + 1 < keys.len()
                        && identity_less(keys[i + 1], #[trigger] keys[i])
                                && keys[i] != keys[i + 1] && !identity_less(keys[i], keys[i + 1])),
                    }
                },
    ],
    [
        invariant left <= nodes@.len(),
            nodes@ =~= borrowed_refs(candidates.rows),
            project == candidates.project,
            ordered_prefix(node_identities(nodes@, project), left as int),
            nondecreasing(node_identities(nodes@, project)),
            functional_projection(project),
        decreases nodes@.len() - left,
    ],
    [
        assert(nodes@.len() <= right);
        proof {
            node_identities_view(nodes@, project);
            let keys = node_identities(nodes@, project);
            assert(keys.len() == nodes@.len());
            assert(right as int == left as int + 1);
            assert(left < nodes@.len());
            assert(nodes@.len() <= right);
            assert(nodes@.len() == right);
            assert(keys.len() == left as int + 1);
            ordered_prefix_complete(keys, left as int);
            let input = candidate_refs_view(candidates);
            assert(input == nodes@);
            assert(candidate_project_view(candidates) == project);
            assert(keys == node_identities(input, candidate_project_view(candidates)));
            reveal(candidate_refs_view);
            reveal(candidate_project_view);
            reveal(candidate_source_view);
            reveal(admitted_refs_view);
            reveal(admitted_project_view);
            reveal(admitted_source_view);
            reveal(borrowed_rows_refs);
            reveal(borrowed_rows_source);
            admitted_nodes_views(&admitted);
            assert(admitted_refs(admitted) == input);
            assert(admitted_keys(admitted) == keys);
            assert(admitted_source(admitted) == candidate_source_view(candidates));
            assert(admitted_refs(admitted).to_multiset() == input.to_multiset());
        }
    ],
    [
        proof {
            node_identities_view(nodes@, project);
            let keys = node_identities(nodes@, project);
            assert(right < nodes@.len());
            assert(previous == nodes@[left as int]);
            assert(next == nodes@[right as int]);
            projection_matches(project, previous, previous_key);
            projection_matches(project, next, next_key);
            assert(keys[left as int] == identity_view(previous_key));
            assert(keys[right as int] == identity_view(next_key));
                match order {
                IdentityOrder::Less => {
                    assert(identity_less(identity_view(previous_key), identity_view(next_key)));
                    assert(identity_less(keys[left as int], keys[right as int]));
                    ordered_prefix_pairs(keys, left as int);
                    assert forall|i: int, j: int| #![trigger keys[i], keys[j]]
                        0 <= i < j <= right && j < keys.len()
                            implies identity_less(keys[i], keys[j]) && keys[i] != keys[j] by {
                        if j == right {
                            if i < left {
                                nondecreasing_pair(keys, i, left as int);
                                identity_less_total(keys[i], keys[left as int]);
                                if keys[i] != keys[left as int] {
                                    assert(identity_less(keys[i], keys[left as int]));
                                    identity_transitive(keys[i], keys[left as int], keys[j]);
                                } else {
                                    assert(identity_less(keys[left as int], keys[j]));
                                    assert(identity_less(keys[i], keys[j]));
                                }
                                identity_less_unequal(keys[i], keys[j]);
                            } else {
                                assert(i == left);
                                assert(identity_less(keys[i], keys[j]));
                                identity_less_unequal(keys[i], keys[j]);
                            }
                        }
                    }
                    ordered_prefix_from_pairs(keys, right as int);
                }
                IdentityOrder::Equal => {
                    assert(left < right);
                    duplicate_is_first(keys, left as int);
                    let input = candidate_refs_view(candidates);
                    assert(input == nodes@);
                    assert(keys == node_identities(input, candidate_project_view(candidates)));
                    assert(right == left + 1);
                    assert(right < input.len());
                    assert(right < keys.len());
                    assert(previous == input[left as int]);
                    assert(keys[left as int] == keys[right as int]);
                    assert(ordered_prefix(keys, left as int));
                    assert(exists|i: int| 0 <= i && i + 1 < input.len() && i + 1 < keys.len()
                        && previous == input[i] && #[trigger] keys[i] == keys[i + 1]
                        && ordered_prefix(keys, i)
                        && (nondecreasing(keys) ==> first_duplicate(keys, i))) by {
                        let i = left as int;
                        assert(0 <= i && i + 1 < input.len() && i + 1 < keys.len());
                        assert(previous == input[i]);
                        assert(keys[i] == keys[i + 1]);
                        assert(ordered_prefix(keys, i));
                        assert(nondecreasing(keys) ==> first_duplicate(keys, i)) by {
                            if nondecreasing(keys) {
                                duplicate_is_first(keys, i);
                            }
                        }
                    }
                }
                IdentityOrder::Greater => {
                    identity_irreflexive(keys[left as int]);
                    assert(keys[left as int] != keys[right as int]);
                    assert(!identity_less(keys[left as int], keys[right as int])) by {
                        if identity_less(keys[left as int], keys[right as int]) {
                            identity_transitive(keys[left as int], keys[right as int], keys[left as int]);
                        }
                    }
                    nondecreasing_pair(keys, left as int, right as int);
                    assert(keys[left as int] == keys[right as int]
                        || identity_less(keys[left as int], keys[right as int]));
                    assert(false);
                }
            }
        }
    ],
    [
        proof {
            assert(nodes@.len() <= left);
            assert(left <= nodes@.len());
            assert(left == nodes@.len());
            node_identities_view(nodes@, project);
            let keys = node_identities(nodes@, project);
            assert(keys.len() == nodes@.len());
            assert(keys.len() == left);
            ordered_prefix_complete(keys, left as int);
            let input = candidate_refs_view(candidates);
            assert(input == nodes@);
            assert(candidate_project_view(candidates) == project);
            assert(keys == node_identities(input, candidate_project_view(candidates)));
            reveal(candidate_refs_view);
            reveal(candidate_project_view);
            reveal(candidate_source_view);
            reveal(admitted_refs_view);
            reveal(admitted_project_view);
            reveal(admitted_source_view);
            reveal(borrowed_rows_refs);
            reveal(borrowed_rows_source);
            admitted_nodes_views(&admitted);
            assert(admitted_refs(admitted) == input);
            assert(admitted_keys(admitted) == keys);
            assert(admitted_source(admitted) == candidate_source_view(candidates));
            assert(admitted_refs(admitted).to_multiset() == input.to_multiset());
        }
    ],
    [
        -> (result: BorrowedRows<'a, T>)
        requires rows@.len() == 0,
        ensures
            borrowed_source(result) == source@,
            payloads(borrowed_refs(result)) == source@,
            preserves_rows(borrowed_refs(result), source@),
    ],
    [
        invariant index <= source@.len(), rows@.len() == index,
            forall|i: int| #![trigger rows@[i]] 0 <= i < index ==> *rows@[i] == source@[i],
        decreases source@.len() - index,
    ],
    [
        proof {
            assert(rows@.len() == source@.len());
            assert(payloads(rows@).len() == source@.len());
            assert forall|i: int| #![trigger rows@[i]]
                0 <= i < source@.len() implies payloads(rows@)[i] == source@[i] by {
                assert(payloads(rows@)[i] == *rows@[i]);
                assert(*rows@[i] == source@[i]);
            }
            preserves_rows_by_index(rows@, source@);
        }
    ]
}

#[cfg(not(inventory_verus))]
checked_rows!(
    rust_items, 'a, N, F, T, left, right, index, order, candidates, admitted, nodes, project, previous, next,
    previous_key, next_key, source, rows, left_byte, right_byte, next_index,
    [-> IdentityOrder], [], [], [], [],
    [-> Result<AdmittedNodes<'a, N, F>, NodeAdmissionError<'a, N>>], [], [], [], [],
    [-> BorrowedRows<'a, T>], [], []
);

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(duplicate => ensures
    duplicate == (identity_equal && left_period == right_period),
))]
pub(crate) fn observation_identity_duplicate(
    identity_equal: bool,
    left_period: u64,
    right_period: u64,
) -> bool {
    identity_equal && left_period == right_period
}

pub(crate) fn first_adjacent_duplicate_by<T>(
    rows: &[T],
    mut is_duplicate: impl FnMut(&T, &T) -> bool,
) -> Option<usize> {
    rows.windows(2)
        .enumerate()
        .find_map(|(index, pair)| match pair {
            [left, right] if is_duplicate(left, right) => Some(index),
            _ => None,
        })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq)]
pub(crate) struct Projection<N, E, F> {
    pub(crate) coverage: SnapshotCoverage,
    pub(crate) nodes: N,
    pub(crate) edges: E,
    pub(crate) evidence: F,
}

pub(crate) type BorrowedProjection<'a, N, E, F> = Projection<Vec<&'a N>, Vec<&'a E>, Vec<&'a F>>;

#[cfg_attr(inventory_verus, verus_spec(result => requires
    coverage_admitted_spec(coverage),
    ensures
    match (duplicate, result) {
        (Some(key), Err(error)) => error == key,
        (None, Ok(graph)) => graph.coverage == coverage
            && coverage_admitted_spec(graph.coverage)
            && graph.nodes@ == admitted_refs(nodes)
            && graph.edges@ == borrowed_refs(edges)
            && graph.evidence@ == borrowed_refs(evidence)
            && node_identities(graph.nodes@, admitted_project(nodes)) == admitted_keys(nodes)
            && (ordered_prefix(admitted_keys(nodes), admitted_refs(nodes).len() - 1)
                ==> ordered_prefix(node_identities(graph.nodes@, admitted_project(nodes)), graph.nodes@.len() - 1))
            && (preserves_rows(admitted_refs(nodes), admitted_source(nodes))
                ==> preserves_rows(graph.nodes@, admitted_source(nodes)))
            && (preserves_rows(borrowed_refs(edges), borrowed_source(edges))
                ==> preserves_rows(graph.edges@, borrowed_source(edges)))
            && (preserves_rows(borrowed_refs(evidence), borrowed_source(evidence))
                ==> preserves_rows(graph.evidence@, borrowed_source(evidence))),
        _ => false,
    },
))]
pub(crate) fn publish<'a, N, E, F, P, K>(
    coverage: SnapshotCoverage,
    nodes: AdmittedNodes<'a, N, P>,
    edges: BorrowedRows<'a, E>,
    evidence: BorrowedRows<'a, F>,
    duplicate: Option<K>,
) -> Result<BorrowedProjection<'a, N, E, F>, K>
where
    P: Fn(&'a N) -> ResourceIdentity<'a>,
{
    match duplicate {
        Some(key) => Err(key),
        None => {
                let graph = Projection {
                    coverage,
                    nodes: nodes.0.rows.refs,
                    edges: edges.refs,
                    evidence: evidence.refs,
                };
                #[cfg(inventory_verus)]
                proof! {
                    admitted_nodes_views(&nodes);
                    assert(graph.nodes@ == admitted_refs(nodes));
                assert(graph.edges@ == borrowed_refs(edges));
                assert(graph.evidence@ == borrowed_refs(evidence));
                assert(node_identities(graph.nodes@, admitted_project(nodes)) == admitted_keys(nodes));
                assert((ordered_prefix(admitted_keys(nodes), admitted_refs(nodes).len() - 1))
                    ==> ordered_prefix(node_identities(graph.nodes@, admitted_project(nodes)), graph.nodes@.len() - 1));
                assert((preserves_rows(admitted_refs(nodes), admitted_source(nodes)))
                    ==> preserves_rows(graph.nodes@, admitted_source(nodes)));
                assert((preserves_rows(borrowed_refs(edges), borrowed_source(edges)))
                    ==> preserves_rows(graph.edges@, borrowed_source(edges)));
                assert((preserves_rows(borrowed_refs(evidence), borrowed_source(evidence)))
                    ==> preserves_rows(graph.evidence@, borrowed_source(evidence)));
            }
            Ok(graph)
        }
    }
}

#[cfg(kani)]
#[path = "decision_retention.rs"]
mod retention_proof;

#[cfg(kani)]
mod proofs {
    use super::super::{CanonicalGraph, GraphError, SnapshotEvidence};
    use super::SnapshotCoverage;

    fn resource_key(identity: u8) -> Option<inventory_core::inventory::ResourceKey> {
        use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};

        Some(ResourceKey {
            account: AccountId::parse(if identity & 8 == 0 {
                "123456789012"
            } else {
                "123456789013"
            })
            .ok()?,
            region: Region::parse(if identity & 4 == 0 {
                "global"
            } else {
                "us-east-1"
            })
            .ok()?,
            kind: Kind::parse(if identity & 2 == 0 {
                "aws::ec2::instance"
            } else {
                "aws::s3::bucket"
            })
            .ok()?,
            id: ResourceId::parse(if identity & 1 == 0 { "r" } else { "r1" }).ok()?,
        })
    }

    fn resource_key_duplicate(
        left: &inventory_core::inventory::ResourceKey,
        right: &inventory_core::inventory::ResourceKey,
    ) -> bool {
        left == right
    }

    #[kani::proof]
    #[kani::unwind(32)]
    fn production_projection_matches_resource_key_equality_for_four_rows() {
        let identities: [u8; 4] = kani::any();
        let Some(first) = resource_key(identities[0] & 0x0f) else {
            assert!(false);
            return;
        };
        let Some(second) = resource_key(identities[1] & 0x0f) else {
            assert!(false);
            return;
        };
        let Some(third) = resource_key(identities[2] & 0x0f) else {
            assert!(false);
            return;
        };
        let Some(fourth) = resource_key(identities[3] & 0x0f) else {
            assert!(false);
            return;
        };
        let rows = [first, second, third, fourth];
        let mut expected_rows = rows.each_ref();
        expected_rows.sort_unstable();
        let mut expected_duplicate = None;
        let mut expected_duplicate_index = None;
        for left in 0..expected_rows.len() {
            for right in left + 1..expected_rows.len() {
                if resource_key_duplicate(expected_rows[left], expected_rows[right])
                    && expected_duplicate.is_none()
                {
                    expected_duplicate = expected_rows.get(left).copied();
                    expected_duplicate_index = Some(left);
                }
            }
        }

        let input = SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: &rows,
            edges: &[],
            evidence: &[],
        };
        let projection = CanonicalGraph::from_snapshot(&input);
        match expected_duplicate {
            Some(duplicate) => {
                assert_eq!(
                    projection,
                    Err(GraphError::DuplicateNodeId((*duplicate).clone()))
                );
                kani::cover!(matches!(projection, Err(GraphError::DuplicateNodeId(_))));
            }
            None => match projection {
                Ok(graph) => {
                    assert_eq!(graph.nodes().len(), rows.len());
                    for (actual, expected) in graph.nodes().iter().zip(expected_rows.iter()) {
                        assert!(std::ptr::eq(*actual, *expected));
                    }
                    kani::cover!(graph.nodes().len() == 4);
                }
                Err(_) => assert!(false),
            },
        }
        kani::cover!(
            expected_duplicate_index == Some(0),
            "first sorted adjacent duplicate"
        );
        kani::cover!(
            expected_duplicate_index == Some(2),
            "last sorted adjacent duplicate"
        );
        kani::cover!(expected_duplicate.is_none(), "unique identities projected");
    }

    #[kani::proof]
    #[kani::unwind(20)]
    fn one_symbolic_resource_projects_through_the_production_core() {
        let identity: u8 = kani::any();
        let Some(node) = resource_key(identity & 0x0f) else {
            assert!(false);
            return;
        };
        let input = SnapshotEvidence {
            coverage: SnapshotCoverage::Complete,
            nodes: std::slice::from_ref(&node),
            edges: &[],
            evidence: &[],
        };
        match CanonicalGraph::from_snapshot(&input) {
            Ok(graph) => {
                assert_eq!(graph.coverage(), SnapshotCoverage::Complete);
                let [actual] = graph.nodes() else {
                    assert!(false);
                    return;
                };
                assert!(std::ptr::eq(*actual, &node));
                assert!(graph.edges().is_empty());
                assert!(graph.evidence().is_empty());
                kani::cover!(identity & 0x0f == 0, "one-node low identity projected");
                kani::cover!(identity & 0x0f == 15, "one-node high identity projected");
            }
            Err(_) => assert!(false),
        }
    }
}
