#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! graph_limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

#[cfg(inventory_verus)]
macro_rules! node_identity_comparator {
    ($project:ident) => {
        verus_exec_expr! {
        |left: &&'a T, right: &&'a T| -> (order: std::cmp::Ordering)
            requires
                $project.requires((*left,)),
                $project.requires((*right,)),
            ensures
                identity_order_matches(
                    order,
                    projected_identity($project, *left),
                    projected_identity($project, *right),
                ),
        {
            let left_key = $project(*left);
            let right_key = $project(*right);
            let order = compare_node_identity(left_key, right_key);
            proof! {
                projection_matches($project, *left, left_key);
                projection_matches($project, *right, right_key);
            }
            order
        }
        }
    };
}

#[cfg(not(inventory_verus))]
macro_rules! node_identity_comparator {
    ($project:ident) => {
        |left: &&'a T, right: &&'a T| {
            let left_key = $project(*left);
            let right_key = $project(*right);
            compare_node_identity(left_key, right_key)
        }
    };
}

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
enum IdentityOrder {
    Less,
    Equal,
    Greater,
}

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
    pub(crate) fn as_slice(&self) -> &[&'a T] {
        self.refs.as_slice()
    }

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

    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires functional_projection(project),
        ensures
            borrowed_refs(candidate_rows(result)).len() == borrowed_refs(self).len(),
            borrowed_refs(candidate_rows(result)).to_multiset() == borrowed_refs(self).to_multiset(),
            borrowed_source(candidate_rows(result)) == borrowed_source(self),
            candidate_project(result) == project,
            nondecreasing(node_identities(borrowed_refs(candidate_rows(result)), project)),
    ))]
    pub(crate) fn sort_nodes<F>(
        mut self,
        project: F,
    ) -> NodeCandidates<'a, T, F>
    where
        F: Fn(&'a T) -> ResourceIdentity<'a> + Copy,
    {
        let compare = node_identity_comparator!(project);
        #[cfg(inventory_verus)]
        proof! {
            reveal(functional_projection);
            assert forall|i: int, j: int| #![trigger self.refs@[i], self.refs@[j]]
                0 <= i < self.refs@.len() && 0 <= j < self.refs@.len()
                    implies compare.requires((&self.refs@[i], &self.refs@[j])) by {
                assert(project.requires((self.refs@[i],)));
                assert(project.requires((self.refs@[j],)));
            }
            assert(vstd::std_specs::slice::cmp_fn_total_on(compare, self.refs@)) by {
                assert forall|i: int, j: int, o1: std::cmp::Ordering, o2: std::cmp::Ordering|
                    #![trigger
                        call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o1),
                        call_ensures(compare, (&self.refs@[j], &self.refs@[i]), o2)]
                    0 <= i < self.refs@.len() && 0 <= j < self.refs@.len()
                        && call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o1)
                        && call_ensures(compare, (&self.refs@[j], &self.refs@[i]), o2)
                    implies o2 == match o1 {
                        std::cmp::Ordering::Less => std::cmp::Ordering::Greater,
                        std::cmp::Ordering::Equal => std::cmp::Ordering::Equal,
                        std::cmp::Ordering::Greater => std::cmp::Ordering::Less,
                    } by {
                    let left_key = projected_identity(project, self.refs@[i]);
                    let right_key = projected_identity(project, self.refs@[j]);
                    assert(identity_order_matches(o1, left_key, right_key));
                    assert(identity_order_matches(o2, right_key, left_key));
                    identity_orders_opposite(left_key, right_key, o1, o2);
                }
                assert forall|i: int, j: int, o1: std::cmp::Ordering, o2: std::cmp::Ordering|
                    #![trigger
                        call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o1),
                        call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o2)]
                    0 <= i < self.refs@.len() && 0 <= j < self.refs@.len()
                        && call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o1)
                        && call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o2)
                    implies o1 == o2 by {
                    let left_key = projected_identity(project, self.refs@[i]);
                    let right_key = projected_identity(project, self.refs@[j]);
                    assert(identity_order_matches(o1, left_key, right_key));
                    assert(identity_order_matches(o2, left_key, right_key));
                    identity_order_deterministic(left_key, right_key, o1, o2);
                }
                assert forall|i: int, j: int, k: int,
                    o1: std::cmp::Ordering, o2: std::cmp::Ordering, o3: std::cmp::Ordering|
                    #![trigger
                        call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o1),
                        call_ensures(compare, (&self.refs@[j], &self.refs@[k]), o2),
                        call_ensures(compare, (&self.refs@[i], &self.refs@[k]), o3)]
                    0 <= i < self.refs@.len() && 0 <= j < self.refs@.len()
                        && 0 <= k < self.refs@.len()
                        && call_ensures(compare, (&self.refs@[i], &self.refs@[j]), o1)
                        && call_ensures(compare, (&self.refs@[j], &self.refs@[k]), o2)
                        && call_ensures(compare, (&self.refs@[i], &self.refs@[k]), o3)
                        && o1 != std::cmp::Ordering::Greater
                        && o2 != std::cmp::Ordering::Greater
                    implies o3 != std::cmp::Ordering::Greater
                        && (o1 == std::cmp::Ordering::Less || o2 == std::cmp::Ordering::Less
                            ==> o3 == std::cmp::Ordering::Less) by {
                    let first_key = projected_identity(project, self.refs@[i]);
                    let middle_key = projected_identity(project, self.refs@[j]);
                    let last_key = projected_identity(project, self.refs@[k]);
                    assert(identity_order_matches(o1, first_key, middle_key));
                    assert(identity_order_matches(o2, middle_key, last_key));
                    assert(identity_order_matches(o3, first_key, last_key));
                    identity_orders_transitive(first_key, middle_key, last_key, o1, o2, o3);
                }
            }
        }
        self.sort_unstable_by(compare);
        let result = NodeCandidates {
            rows: self,
            project,
        };
        #[cfg(inventory_verus)]
        proof! {
            node_identities_view(borrowed_refs(result.rows), result.project);
            let refs = borrowed_refs(result.rows);
            let keys = node_identities(refs, result.project);
            assert forall|i: int, j: int| #![trigger refs[i], refs[j]]
                0 <= i < j < refs.len()
                    implies keys[i] == keys[j] || identity_less(keys[i], keys[j]) by {
                assert(vstd::std_specs::slice::sorted_by_le(
                    refs,
                    |left: &'a T, right: &'a T|
                        vstd::std_specs::slice::compare_le(compare, left, right),
                ));
                assert(vstd::std_specs::slice::compare_le(compare, refs[i], refs[j]));
                assert(keys[i] == projected_identity(result.project, refs[i]));
                assert(keys[j] == projected_identity(result.project, refs[j]));
                identity_less_total(keys[i], keys[j]);
                if identity_less(keys[j], keys[i]) {
                    assert(identity_order_matches(std::cmp::Ordering::Greater, keys[i], keys[j]));
                    assert(call_ensures(compare, (&refs[i], &refs[j]), std::cmp::Ordering::Greater));
                    assert(false);
                }
            }
            assert(nondecreasing(keys));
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

#[cfg(not(inventory_verus))]
macro_rules! rust_items {
    ($($item:item)*) => { $($item)* };
}

macro_rules! checked_rows {
    ($items:ident, $a:lifetime, $N:ident, $F:ident, $T:ident,
        $left:ident, $right:ident, $index:ident, $order:ident,
        $candidates:ident, $nodes:ident, $project:ident, $previous:ident, $next:ident,
        $previous_key:ident, $next_key:ident, $source:ident, $rows:ident,
        [$($byte_contract:tt)*], [$($byte_loop:tt)*], [$($byte_advance:tt)*], [$($byte_witness:tt)*],
        [$($node_contract:tt)*], [$($node_loop:tt)*], [$($node_end:tt)*], [$($node_step:tt)*],
        [$($node_finish:tt)*], [$($collect_contract:tt)*], [$($collect_loop:tt)*], [$($collect_end:tt)*]) => {
        $items! {
            fn compare_bytes($left: &[u8], $right: &[u8]) $($byte_contract)* {
                let mut $index = 0usize;
                while $index < $left.len() && $index < $right.len()
                    $($byte_loop)*
                {
                    let (Some(&l), Some(&r)) = ($left.get($index), $right.get($index)) else {
                        return IdentityOrder::Equal;
                    };
                    if l != r {
                        let $order = if l < r {
                            IdentityOrder::Less
                        } else {
                            IdentityOrder::Greater
                        };
                        $($byte_witness)*
                        return $order;
                    }
                    let Some(next_index) = $index.checked_add(1) else {
                        return IdentityOrder::Equal;
                    };
                    $($byte_advance)*
                    $index = next_index;
                }
                let $order = if $index < $right.len() {
                    IdentityOrder::Less
                } else if $index < $left.len() {
                    IdentityOrder::Greater
                } else {
                    IdentityOrder::Equal
                };
                $($byte_witness)*
                $order
            }

            pub(crate) fn admit_nodes<$a, $N, $F: Copy + Fn(&$a $N) -> ResourceIdentity<$a>>(
                $candidates: NodeCandidates<$a, $N, $F>,
            ) $($node_contract)* {
                let $project = $candidates.project;
                let $nodes = $candidates.rows.refs.as_slice();
                let mut $left = 0usize;
                while $left < $nodes.len()
                    $($node_loop)*
                {
                    let Some($right) = $left.checked_add(1) else {
                        return Err(NodeAdmissionError::OutOfOrder);
                    };
                    let (Some(&$previous), Some(&$next)) = ($nodes.get($left), $nodes.get($right))
                    else {
                        $($node_end)*
                        return Ok(AdmittedNodes($candidates));
                    };
                    let $previous_key = $project($previous);
                    let $next_key = $project($next);
                    let $order = compare_identity($previous_key, $next_key);
                    $($node_step)*
                    match $order {
                        IdentityOrder::Equal => {
                            return Err(NodeAdmissionError::DuplicateNode($previous));
                        }
                        IdentityOrder::Greater => return Err(NodeAdmissionError::OutOfOrder),
                        IdentityOrder::Less => $left = $right,
                    }
                }
                $($node_finish)*
                Ok(AdmittedNodes($candidates))
            }

            pub(crate) fn collect_borrowed<$a, $T>(
                $source: &$a [$T],
                mut $rows: Vec<&$a $T>,
            ) $($collect_contract)* {
                let mut $index = 0usize;
                while $index < $source.len()
                    $($collect_loop)*
                {
                    let Some(row) = $source.get($index) else {
                        return BorrowedRows { refs: $rows, _source: $source };
                    };
                    let Some(next_index) = $index.checked_add(1) else {
                        return BorrowedRows { refs: $rows, _source: $source };
                    };
                    $rows.push(row);
                    $index = next_index;
                }
                $($collect_end)*
                BorrowedRows { refs: $rows, _source: $source }
            }
        }
    };
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn byte_less() -> spec_fn(u8, u8) -> bool {
        |a: u8, b: u8| a < b
    }

    closed spec fn lex_witness<T>(a: Seq<T>, b: Seq<T>, lt: spec_fn(T, T) -> bool, k: int) -> bool {
        0 <= k <= a.len() && k < b.len()
            && (forall|i: int| #![trigger a[i], b[i]] 0 <= i < k ==> a[i] == b[i])
            && (k == a.len() || lt(a[k], b[k]))
    }

    closed spec fn lex_less<T>(a: Seq<T>, b: Seq<T>, lt: spec_fn(T, T) -> bool) -> bool {
        exists|k: int| #![trigger lex_witness(a, b, lt, k)] lex_witness(a, b, lt, k)
    }

    proof fn lex_transitive<T>(a: Seq<T>, b: Seq<T>, c: Seq<T>, lt: spec_fn(T, T) -> bool)
        requires
            lex_less(a, b, lt), lex_less(b, c, lt),
            forall|x: T, y: T, z: T| #![trigger lt(x, y), lt(y, z)]
                lt(x, y) && lt(y, z) ==> lt(x, z),
        ensures lex_less(a, c, lt),
    {
        let i = choose|i: int| #![trigger lex_witness(a, b, lt, i)] lex_witness(a, b, lt, i);
        let j = choose|j: int| #![trigger lex_witness(b, c, lt, j)] lex_witness(b, c, lt, j);
        let k = if i < j { i } else { j };
        assert forall|p: int| #![trigger a[p], c[p]] 0 <= p < k implies a[p] == c[p] by {
            assert(a[p] == b[p]);
            assert(b[p] == c[p]);
        }
        if i < j {
            assert(b[i] == c[i]);
        } else if j < i {
            assert(a[j] == b[j]);
        } else if k < a.len() {
            assert(lt(a[k], b[k]) && lt(b[k], c[k]));
            assert(lt(a[k], c[k]));
        }
        assert(lex_witness(a, c, lt, k));
    }

    proof fn lex_irreflexive<T>(a: Seq<T>, lt: spec_fn(T, T) -> bool)
        requires forall|x: T| #[trigger] lt(x, x) == false,
        ensures !lex_less(a, a, lt),
    {
        if lex_less(a, a, lt) {
            let k = choose|k: int| #![trigger lex_witness(a, a, lt, k)] lex_witness(a, a, lt, k);
            assert(!lt(a[k], a[k]));
        }
    }

    closed spec fn bytes_less() -> spec_fn(Seq<u8>, Seq<u8>) -> bool {
        |a: Seq<u8>, b: Seq<u8>| lex_less(a, b, byte_less())
    }

    pub(crate) closed spec fn identity_view(key: ResourceIdentity<'_>) -> Seq<Seq<u8>> {
        Seq::new(4, |i: int| {
            if i == 0 { key.0@ }
            else if i == 1 { key.1@ }
            else if i == 2 { key.2@ }
            else { key.3@ }
        })
    }

    pub(crate) closed spec fn identity_less(a: Seq<Seq<u8>>, b: Seq<Seq<u8>>) -> bool {
        lex_less(a, b, bytes_less())
    }

    proof fn identity_transitive(a: Seq<Seq<u8>>, b: Seq<Seq<u8>>, c: Seq<Seq<u8>>)
        requires identity_less(a, b), identity_less(b, c),
        ensures identity_less(a, c),
    {
        assert forall|a: Seq<u8>, b: Seq<u8>, c: Seq<u8>|
            #![trigger bytes_less()(a, b), bytes_less()(b, c)]
            bytes_less()(a, b) && bytes_less()(b, c) implies bytes_less()(a, c) by {
            assert forall|x: u8, y: u8, z: u8| #![trigger byte_less()(x, y), byte_less()(y, z)]
                byte_less()(x, y) && byte_less()(y, z) implies byte_less()(x, z) by {};
            lex_transitive(a, b, c, byte_less());
        }
        lex_transitive(a, b, c, bytes_less());
    }

    proof fn identity_irreflexive(a: Seq<Seq<u8>>)
        ensures !identity_less(a, a),
    {
        assert forall|b: Seq<u8>| #[trigger] bytes_less()(b, b) == false by {
            assert forall|x: u8| #[trigger] byte_less()(x, x) == false by {};
            lex_irreflexive(b, byte_less());
        }
        lex_irreflexive(a, bytes_less());
    }

    proof fn lex_trichotomy<T>(a: Seq<T>, b: Seq<T>, lt: spec_fn(T, T) -> bool)
        requires
            forall|x: T, y: T| x == y || #[trigger] lt(x, y) || lt(y, x),
        ensures a =~= b || lex_less(a, b, lt) || lex_less(b, a, lt),
        decreases a.len() + b.len(),
    {
        if a.len() == 0 {
            if b.len() == 0 {
                assert(a =~= b);
            } else {
                assert(lex_witness(a, b, lt, 0));
                assert(lex_less(a, b, lt));
            }
        } else if b.len() == 0 {
            assert(lex_witness(b, a, lt, 0));
            assert(lex_less(b, a, lt));
        } else {
            let a_tail = a.subrange(1, a.len() as int);
            let b_tail = b.subrange(1, b.len() as int);
            assert(a_tail.len() + b_tail.len() < a.len() + b.len());
            if a[0] == b[0] {
                lex_trichotomy(a_tail, b_tail, lt);
                if a_tail =~= b_tail {
                    assert(a.len() == b.len());
                    assert(a =~= b) by {
                        assert forall|i: int| 0 <= i < a.len() implies a[i] == b[i] by {
                            if i == 0 {
                                assert(a[i] == b[i]);
                            } else {
                                assert(a_tail[i - 1] == b_tail[i - 1]);
                            }
                        }
                    }
                } else if lex_less(a_tail, b_tail, lt) {
                    let index = choose|index: int|
                        #[trigger] lex_witness(a_tail, b_tail, lt, index);
                    assert(lex_witness(a_tail, b_tail, lt, index));
                    assert(lex_witness(a, b, lt, index + 1)) by {
                        assert(0 <= index + 1 <= a.len());
                        assert(index + 1 < b.len());
                        assert forall|i: int| #![trigger a[i], b[i]]
                            0 <= i < index + 1 implies a[i] == b[i] by {
                            if i == 0 {
                                assert(a[i] == b[i]);
                            } else {
                                assert(a_tail[i - 1] == b_tail[i - 1]);
                            }
                        }
                        if index == a_tail.len() {
                            assert(index + 1 == a.len());
                        } else {
                            assert(lt(a[index + 1], b[index + 1]));
                        }
                    }
                    assert(lex_less(a, b, lt));
                } else {
                    let index = choose|index: int|
                        #[trigger] lex_witness(b_tail, a_tail, lt, index);
                    assert(lex_witness(b_tail, a_tail, lt, index));
                    assert(lex_witness(b, a, lt, index + 1)) by {
                        assert(0 <= index + 1 <= b.len());
                        assert(index + 1 < a.len());
                        assert forall|i: int| #![trigger b[i], a[i]]
                            0 <= i < index + 1 implies b[i] == a[i] by {
                            if i == 0 {
                                assert(b[i] == a[i]);
                            } else {
                                assert(b_tail[i - 1] == a_tail[i - 1]);
                            }
                        }
                        if index == b_tail.len() {
                            assert(index + 1 == b.len());
                        } else {
                            assert(lt(b[index + 1], a[index + 1]));
                        }
                    }
                    assert(lex_less(b, a, lt));
                }
            } else if lt(a[0], b[0]) {
                assert(lex_witness(a, b, lt, 0));
                assert(lex_less(a, b, lt));
            } else {
                assert(lt(b[0], a[0]));
                assert(lex_witness(b, a, lt, 0));
                assert(lex_less(b, a, lt));
            }
        }
    }

    proof fn bytes_less_total(a: Seq<u8>, b: Seq<u8>)
        ensures a =~= b || bytes_less()(a, b) || bytes_less()(b, a),
    {
        assert forall|x: u8, y: u8| x == y || #[trigger] byte_less()(x, y) || byte_less()(y, x) by {};
        lex_trichotomy(a, b, byte_less());
    }

    proof fn identity_less_total(a: Seq<Seq<u8>>, b: Seq<Seq<u8>>)
        ensures a == b || identity_less(a, b) || identity_less(b, a),
    {
        assert forall|x: Seq<u8>, y: Seq<u8>|
            x == y || #[trigger] bytes_less()(x, y) || bytes_less()(y, x) by {
            bytes_less_total(x, y);
            if x =~= y {
                assert(x == y);
            }
        }
        lex_trichotomy(a, b, bytes_less());
        if a =~= b {
            assert(a == b);
        }
    }

    closed spec fn identity_order_matches(
        order: std::cmp::Ordering,
        left: Seq<Seq<u8>>,
        right: Seq<Seq<u8>>,
    ) -> bool {
        match order {
            std::cmp::Ordering::Less => identity_less(left, right),
            std::cmp::Ordering::Equal => left == right,
            std::cmp::Ordering::Greater => identity_less(right, left),
        }
    }

    proof fn identity_orders_opposite(
        left: Seq<Seq<u8>>,
        right: Seq<Seq<u8>>,
        forward: std::cmp::Ordering,
        reverse: std::cmp::Ordering,
    )
        requires
            identity_order_matches(forward, left, right),
            identity_order_matches(reverse, right, left),
        ensures
            reverse == match forward {
                std::cmp::Ordering::Less => std::cmp::Ordering::Greater,
                std::cmp::Ordering::Equal => std::cmp::Ordering::Equal,
                std::cmp::Ordering::Greater => std::cmp::Ordering::Less,
            },
    {
        match forward {
            std::cmp::Ordering::Less => {
                assert(reverse == std::cmp::Ordering::Greater) by {
                    match reverse {
                        std::cmp::Ordering::Less => {
                            identity_transitive(right, left, right);
                            identity_irreflexive(right);
                            assert(false);
                        }
                        std::cmp::Ordering::Equal => {
                            assert(left == right);
                            identity_irreflexive(left);
                            assert(false);
                        }
                        std::cmp::Ordering::Greater => {}
                    }
                }
            }
            std::cmp::Ordering::Equal => {
                assert(reverse == std::cmp::Ordering::Equal) by {
                    match reverse {
                        std::cmp::Ordering::Less => {
                            assert(left == right);
                            identity_irreflexive(left);
                            assert(false);
                        }
                        std::cmp::Ordering::Equal => {}
                        std::cmp::Ordering::Greater => {
                            assert(left == right);
                            identity_irreflexive(left);
                            assert(false);
                        }
                    }
                }
            }
            std::cmp::Ordering::Greater => {
                assert(reverse == std::cmp::Ordering::Less) by {
                    match reverse {
                        std::cmp::Ordering::Less => {}
                        std::cmp::Ordering::Equal => {
                            assert(left == right);
                            identity_irreflexive(left);
                            assert(false);
                        }
                        std::cmp::Ordering::Greater => {
                            identity_transitive(left, right, left);
                            identity_irreflexive(left);
                            assert(false);
                        }
                    }
                }
            }
        }
    }

    proof fn identity_order_deterministic(
        left: Seq<Seq<u8>>,
        right: Seq<Seq<u8>>,
        first: std::cmp::Ordering,
        second: std::cmp::Ordering,
    )
        requires
            identity_order_matches(first, left, right),
            identity_order_matches(second, left, right),
        ensures first == second,
    {
        if first != second {
            match (first, second) {
                (std::cmp::Ordering::Less, std::cmp::Ordering::Equal) => {
                    assert(left == right);
                    identity_irreflexive(left);
                    assert(false);
                }
                (std::cmp::Ordering::Less, std::cmp::Ordering::Greater) => {
                    identity_transitive(left, right, left);
                    identity_irreflexive(left);
                    assert(false);
                }
                (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => {
                    assert(left == right);
                    identity_irreflexive(left);
                    assert(false);
                }
                (std::cmp::Ordering::Equal, std::cmp::Ordering::Greater) => {
                    assert(left == right);
                    identity_irreflexive(left);
                    assert(false);
                }
                (std::cmp::Ordering::Greater, std::cmp::Ordering::Less) => {
                    identity_transitive(right, left, right);
                    identity_irreflexive(right);
                    assert(false);
                }
                (std::cmp::Ordering::Greater, std::cmp::Ordering::Equal) => {
                    assert(left == right);
                    identity_irreflexive(left);
                    assert(false);
                }
                _ => {}
            }
        }
    }

    proof fn identity_orders_transitive(
        first_key: Seq<Seq<u8>>,
        middle_key: Seq<Seq<u8>>,
        last_key: Seq<Seq<u8>>,
        first: std::cmp::Ordering,
        second: std::cmp::Ordering,
        result: std::cmp::Ordering,
    )
        requires
            identity_order_matches(first, first_key, middle_key),
            identity_order_matches(second, middle_key, last_key),
            identity_order_matches(result, first_key, last_key),
            first != std::cmp::Ordering::Greater,
            second != std::cmp::Ordering::Greater,
        ensures
            result != std::cmp::Ordering::Greater,
            (first == std::cmp::Ordering::Less || second == std::cmp::Ordering::Less)
                ==> result == std::cmp::Ordering::Less,
    {
        match (first, second) {
            (std::cmp::Ordering::Less, std::cmp::Ordering::Less) => {
                identity_transitive(first_key, middle_key, last_key);
                assert(result == std::cmp::Ordering::Less) by {
                    match result {
                        std::cmp::Ordering::Less => {}
                        std::cmp::Ordering::Equal => {
                            assert(first_key == last_key);
                            identity_irreflexive(first_key);
                            assert(false);
                        }
                        std::cmp::Ordering::Greater => {
                            identity_transitive(last_key, first_key, last_key);
                            identity_irreflexive(last_key);
                            assert(false);
                        }
                    }
                }
            }
            (std::cmp::Ordering::Less, std::cmp::Ordering::Equal) => {
                assert(middle_key == last_key);
                assert(identity_order_matches(std::cmp::Ordering::Less, first_key, last_key));
                identity_order_deterministic(first_key, last_key, std::cmp::Ordering::Less, result);
            }
            (std::cmp::Ordering::Equal, std::cmp::Ordering::Less) => {
                assert(first_key == middle_key);
                assert(identity_order_matches(std::cmp::Ordering::Less, first_key, last_key));
                identity_order_deterministic(first_key, last_key, std::cmp::Ordering::Less, result);
            }
            (std::cmp::Ordering::Equal, std::cmp::Ordering::Equal) => {
                assert(first_key == last_key);
                assert(identity_order_matches(std::cmp::Ordering::Equal, first_key, last_key));
                identity_order_deterministic(first_key, last_key, std::cmp::Ordering::Equal, result);
            }
            (std::cmp::Ordering::Greater, _) => assert(false),
            (_, std::cmp::Ordering::Greater) => assert(false),
        }
    }

    proof fn identity_order_at(left: ResourceIdentity<'_>, right: ResourceIdentity<'_>, k: int, order: IdentityOrder)
        requires
            0 <= k < 4,
            forall|i: int| #![trigger identity_view(left)[i], identity_view(right)[i]]
                0 <= i < k ==> identity_view(left)[i] == identity_view(right)[i],
            match order {
                IdentityOrder::Less => lex_less(identity_view(left)[k], identity_view(right)[k], byte_less()),
                IdentityOrder::Greater => lex_less(identity_view(right)[k], identity_view(left)[k], byte_less()),
                IdentityOrder::Equal => k == 3 && identity_view(left)[k] == identity_view(right)[k],
            },
        ensures
            match order {
                IdentityOrder::Less => identity_less(identity_view(left), identity_view(right)),
                IdentityOrder::Greater => identity_less(identity_view(right), identity_view(left)),
                IdentityOrder::Equal => identity_view(left) == identity_view(right),
            },
    {
        let a = identity_view(left);
        let b = identity_view(right);
        match order {
            IdentityOrder::Less => assert(lex_witness(a, b, bytes_less(), k)),
            IdentityOrder::Greater => {
                assert forall|i: int| #![trigger b[i], a[i]] 0 <= i < k implies b[i] == a[i] by {
                    assert(a[i] == b[i]);
                }
                assert(lex_witness(b, a, bytes_less(), k));
            }
            IdentityOrder::Equal => assert(a =~= b),
        }
    }

    #[verifier::prophetic]
    pub(crate) closed spec fn functional_projection<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        project: F,
    ) -> bool {
        (forall|node: &'a N| #[trigger] project.requires((node,)))
            && (forall|node: &'a N, a: ResourceIdentity<'a>, b: ResourceIdentity<'a>|
                #![trigger project.ensures((node,), a), project.ensures((node,), b)]
                project.ensures((node,), a) && project.ensures((node,), b)
                    ==> identity_view(a) == identity_view(b))
    }

    #[verifier::prophetic]
    closed spec fn projected_identity<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        project: F, node: &'a N,
    ) -> Seq<Seq<u8>> {
        identity_view(choose|key: ResourceIdentity<'a>| #[trigger] project.ensures((node,), key))
    }
    proof fn projection_matches<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        project: F, node: &'a N, key: ResourceIdentity<'a>,
    )
        requires functional_projection(project), project.ensures((node,), key),
        ensures projected_identity(project, node) == identity_view(key),
    {
        let representative = choose|candidate: ResourceIdentity<'a>|
            #[trigger] project.ensures((node,), candidate);
        assert(project.ensures((node,), representative));
        assert(identity_view(representative) == identity_view(key));
    }

    pub(crate) closed spec fn ordered_prefix(keys: Seq<Seq<Seq<u8>>>, last: int) -> bool {
        forall|i: int, j: int| #![trigger keys[i], keys[j]]
            0 <= i < j <= last && j < keys.len()
                ==> identity_less(keys[i], keys[j]) && keys[i] != keys[j]
    }

    #[verifier::prophetic]
    pub(crate) closed spec fn node_identities<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        nodes: Seq<&'a N>, project: F,
    ) -> Seq<Seq<Seq<u8>>>
        decreases nodes.len(),
    {
        if nodes.len() == 0 {
            Seq::empty()
        } else {
            let last = nodes.len() as int - 1;
            node_identities(nodes.subrange(0, last), project)
                .push(projected_identity(project, nodes[last]))
        }
    }

    proof fn node_identities_view<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        nodes: Seq<&'a N>, project: F,
    )
        ensures
            node_identities(nodes, project).len() == nodes.len(),
            forall|i: int| 0 <= i < nodes.len()
                ==> #[trigger] node_identities(nodes, project)[i] == projected_identity(project, nodes[i]),
        decreases nodes.len(),
    {
        let keys = node_identities(nodes, project);
        if nodes.len() == 0 {
            assert(keys == Seq::<Seq<Seq<u8>>>::empty());
        } else {
            let last = nodes.len() as int - 1;
            let prefix = nodes.subrange(0, last);
            assert(prefix.len() == last);
            node_identities_view(prefix, project);
            let prefix_keys = node_identities(prefix, project);
            let last_key = projected_identity(project, nodes[last]);
            assert(keys == prefix_keys.push(last_key));
            assert(keys.len() == nodes.len());
            assert(keys[last] == last_key);
            assert forall|i: int| 0 <= i < nodes.len() implies
                #[trigger] keys[i] == projected_identity(project, nodes[i]) by {
                if i < last {
                    assert(prefix[i] == nodes[i]);
                    assert(keys[i] == prefix_keys[i]);
                    assert(prefix_keys[i] == projected_identity(project, prefix[i]));
                } else {
                    assert(i == last);
                }
            }
        }
    }

    pub(crate) closed spec fn nondecreasing(keys: Seq<Seq<Seq<u8>>>) -> bool {
        forall|i: int, j: int| #![trigger keys[i], keys[j]]
            0 <= i < j < keys.len() ==> keys[i] == keys[j] || identity_less(keys[i], keys[j])
    }

    pub(crate) closed spec fn first_duplicate(keys: Seq<Seq<Seq<u8>>>, index: int) -> bool {
        ordered_prefix(keys, index)
            && forall|i: int, j: int| #![trigger keys[i], keys[j]]
                0 <= i < index && i < j < keys.len() ==> keys[i] != keys[j]
    }

    proof fn duplicate_is_first(keys: Seq<Seq<Seq<u8>>>, index: int)
        requires 0 <= index < keys.len(), ordered_prefix(keys, index), nondecreasing(keys),
        ensures first_duplicate(keys, index),
    {
        assert forall|i: int, j: int| #![trigger keys[i], keys[j]]
            0 <= i < index && i < j < keys.len() implies keys[i] != keys[j] by {
            if j <= index {
                assert(keys[i] != keys[j]);
            } else {
                assert(identity_less(keys[i], keys[index]));
                assert(keys[index] == keys[j] || identity_less(keys[index], keys[j]));
                if keys[index] != keys[j] {
                    identity_transitive(keys[i], keys[index], keys[j]);
                }
                identity_irreflexive(keys[i]);
            }
        }
    }

    pub(crate) closed spec fn candidate_rows<'a, N, F>(nodes: NodeCandidates<'a, N, F>) -> BorrowedRows<'a, N> {
        nodes.rows
    }

    pub(crate) closed spec fn candidate_project<'a, N, F>(nodes: NodeCandidates<'a, N, F>) -> F {
        nodes.project
    }

    pub(crate) closed spec fn admitted_project<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> F {
        nodes.0.project
    }

    pub(crate) closed spec fn borrowed_refs<'a, T>(rows: BorrowedRows<'a, T>) -> Seq<&'a T> {
        rows.refs@
    }

    pub(crate) closed spec fn borrowed_source<'a, T>(rows: BorrowedRows<'a, T>) -> Seq<T> {
        rows._source@
    }

    pub(crate) closed spec fn admitted_refs<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> Seq<&'a N> {
        borrowed_refs(nodes.0.rows)
    }

    pub(crate) closed spec fn admitted_source<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> Seq<N> {
        borrowed_source(nodes.0.rows)
    }

    #[verifier::prophetic]
    pub(crate) closed spec fn admitted_keys<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        nodes: AdmittedNodes<'a, N, F>,
    ) -> Seq<Seq<Seq<u8>>> {
        node_identities(admitted_refs(nodes), nodes.0.project)
    }

    pub(crate) closed spec fn payloads<T>(rows: Seq<&T>) -> Seq<T> {
        Seq::new(rows.len(), |i: int| *rows[i])
    }

    pub(crate) closed spec fn preserves_rows<T>(rows: Seq<&T>, source: Seq<T>) -> bool {
        payloads(rows).to_multiset() == source.to_multiset()
    }
}

#[cfg_attr(inventory_verus, verus_spec(order => ensures
    match order {
        IdentityOrder::Less => identity_less(identity_view(left), identity_view(right)),
        IdentityOrder::Greater => identity_less(identity_view(right), identity_view(left)),
        IdentityOrder::Equal => identity_view(left) == identity_view(right),
    },
))]
fn compare_identity(left: ResourceIdentity<'_>, right: ResourceIdentity<'_>) -> IdentityOrder {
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

#[cfg(inventory_verus)]
checked_rows! {
    verus, 'a, N, F, T, left, right, index, order, candidates, nodes, project, previous, next,
    previous_key, next_key, source, rows,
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
        assert forall|i: int| #![trigger left@[i], right@[i]]
            0 <= i <= index implies left@[i] == right@[i] by {
            if i < index {
                assert(left@[i] == right@[i]);
            }
        }
    ],
    [
        proof {
            match order {
                IdentityOrder::Less => assert(lex_witness(left@, right@, byte_less(), index as int)),
                IdentityOrder::Greater => assert(lex_witness(right@, left@, byte_less(), index as int)),
                IdentityOrder::Equal => assert(left@ =~= right@),
            }
        }
    ],
    [
                -> (result: Result<AdmittedNodes<'a, N, F>, NodeAdmissionError<'a, N>>)
                requires
                    functional_projection(candidate_project(candidates)),
                    nondecreasing(node_identities(borrowed_refs(candidate_rows(candidates)), candidate_project(candidates))),
                ensures
            {
                let input = borrowed_refs(candidate_rows(candidates));
                let keys = node_identities(input, candidate_project(candidates));
                match result {
                    Ok(admitted) => admitted_refs(admitted) == input
                        && admitted_source(admitted) == borrowed_source(candidate_rows(candidates))
                        && admitted_keys(admitted) == keys
                        && ordered_prefix(admitted_keys(admitted), keys.len() - 1),
                    Err(NodeAdmissionError::DuplicateNode(node)) => exists|i: int|
                        0 <= i && i + 1 < input.len() && i + 1 < keys.len() && node == input[i]
                            && #[trigger] keys[i] == keys[i + 1] && ordered_prefix(keys, i)
                            && (nondecreasing(keys) ==> first_duplicate(keys, i)),
                    Err(NodeAdmissionError::OutOfOrder) => !nondecreasing(keys) && (exists|i: int|
                        0 <= i && i + 1 < input.len() && i + 1 < keys.len()
                            && identity_less(keys[i + 1], #[trigger] keys[i])
                            && keys[i] != keys[i + 1] && !identity_less(keys[i], keys[i + 1])),
                }
            },
    ],
    [
        invariant left == 0 || left < nodes@.len(),
            nodes@ == borrowed_refs(candidates.rows),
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
            assert forall|i: int, j: int| #![trigger keys[i], keys[j]]
                0 <= i < j < keys.len() implies identity_less(keys[i], keys[j]) && keys[i] != keys[j] by {
                assert(j <= left);
            }
            assert(ordered_prefix(keys, keys.len() - 1));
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
                    assert forall|i: int, j: int| #![trigger keys[i], keys[j]]
                        0 <= i < j <= right && j < keys.len()
                            implies identity_less(keys[i], keys[j]) && keys[i] != keys[j] by {
                        if j == right {
                            if i < left {
                                assert(identity_less(keys[i], keys[left as int]));
                                identity_transitive(keys[i], keys[left as int], keys[j]);
                            }
                            identity_irreflexive(keys[i]);
                        }
                    }
                    assert(ordered_prefix(keys, right as int));
                }
                IdentityOrder::Equal => {
                    duplicate_is_first(keys, left as int);
                    let input = borrowed_refs(candidate_rows(candidates));
                    assert(input == nodes@);
                    assert(keys == node_identities(input, candidate_project(candidates)));
                    assert(exists|i: int| 0 <= i && i + 1 < input.len() && i + 1 < keys.len()
                        && previous == input[i] && #[trigger] keys[i] == keys[i + 1]
                        && ordered_prefix(keys, i)
                        && (nondecreasing(keys) ==> first_duplicate(keys, i)));
                }
                IdentityOrder::Greater => {
                    identity_irreflexive(keys[left as int]);
                    assert(keys[left as int] != keys[right as int]);
                    assert(!identity_less(keys[left as int], keys[right as int])) by {
                        if identity_less(keys[left as int], keys[right as int]) {
                            identity_transitive(keys[left as int], keys[right as int], keys[left as int]);
                        }
                    }
                    assert(keys[left as int] == keys[right as int]
                        || identity_less(keys[left as int], keys[right as int]));
                    assert(false);
                }
            }
        }
    ],
    [
        proof {
            assert(nodes@.len() == 0);
            node_identities_view(nodes@, project);
            let keys = node_identities(nodes@, project);
            assert(ordered_prefix(keys, keys.len() - 1));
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
        proof { assert(payloads(rows@) =~= source@); }
    ]
}

#[cfg(not(inventory_verus))]
checked_rows!(
    rust_items, 'a, N, F, T, left, right, index, order, candidates, nodes, project, previous, next,
    previous_key, next_key, source, rows,
    [-> IdentityOrder], [], [], [],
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
        None => Ok(Projection {
            coverage,
            nodes: nodes.0.rows.refs,
            edges: edges.refs,
            evidence: evidence.refs,
        }),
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
