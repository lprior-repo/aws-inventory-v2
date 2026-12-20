use super::*;
use super::identity_proofs::*;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn borrowed_refs<'a, T>(rows: BorrowedRows<'a, T>) -> Seq<&'a T> {
        super::borrowed_rows_refs(rows)
    }

    pub(crate) open spec fn borrowed_source<'a, T>(rows: BorrowedRows<'a, T>) -> Seq<T> {
        super::borrowed_rows_source(rows)
    }

    pub(crate) open spec fn candidate_project<'a, N, F>(nodes: NodeCandidates<'a, N, F>) -> F {
        super::candidate_project_view(nodes)
    }

    pub(crate) closed spec fn admitted_project<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> F {
        super::admitted_project_view(nodes)
    }

    pub(crate) closed spec fn admitted_refs<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> Seq<&'a N> {
        super::admitted_refs_view(nodes)
    }

    pub(crate) closed spec fn admitted_source<'a, N, F>(nodes: AdmittedNodes<'a, N, F>) -> Seq<N> {
        super::admitted_source_view(nodes)
    }

    #[verifier::prophetic]
    pub(crate) closed spec fn admitted_keys<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        nodes: AdmittedNodes<'a, N, F>,
    ) -> Seq<Seq<Seq<u8>>> {
        node_identities(admitted_refs(nodes), admitted_project(nodes))
    }

    pub(crate) proof fn admitted_nodes_views<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        nodes: &AdmittedNodes<'a, N, F>,
    )
        ensures
            admitted_refs(*nodes) == super::admitted_refs_view(*nodes),
            admitted_project(*nodes) == super::admitted_project_view(*nodes),
            admitted_source(*nodes) == super::admitted_source_view(*nodes),
            admitted_keys(*nodes) == node_identities(
                super::admitted_refs_view(*nodes),
                super::admitted_project_view(*nodes),
            ),
    {
        reveal(admitted_refs);
        reveal(admitted_project);
        reveal(admitted_source);
        reveal(admitted_keys);
    }

    pub(crate) proof fn search_left_partition<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        rows: Seq<&'a N>,
        target: Seq<Seq<u8>>,
        project: F,
        middle: int,
    )
        requires
            functional_projection(project),
            0 <= middle < rows.len(),
            identity_less(projected_identity(project, rows[middle]), target),
            ordered_rows_admitted(rows, project),
        ensures forall|i: int| #![trigger rows[i]]
            0 <= i <= middle ==> identity_less(projected_identity(project, rows[i]), target),
    {
        ordered_rows_strict(rows, project);
        assert forall|i: int| #![trigger rows[i]]
            0 <= i <= middle implies identity_less(projected_identity(project, rows[i]), target) by {
            if i < middle {
                identity_transitive(projected_identity(project, rows[i]), projected_identity(project, rows[middle]), target);
            }
        }
    }

    pub(crate) proof fn search_right_partition<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        rows: Seq<&'a N>,
        target: Seq<Seq<u8>>,
        project: F,
        middle: int,
    )
        requires
            functional_projection(project),
            0 <= middle < rows.len(),
            identity_less(target, projected_identity(project, rows[middle])),
            ordered_rows_admitted(rows, project),
        ensures forall|i: int| #![trigger rows[i]]
            middle <= i < rows.len() ==> identity_less(target, projected_identity(project, rows[i])),
    {
        ordered_rows_strict(rows, project);
        assert forall|i: int| #![trigger rows[i]]
            middle <= i < rows.len() implies identity_less(target, projected_identity(project, rows[i])) by {
            if middle < i {
                identity_transitive(target, projected_identity(project, rows[middle]), projected_identity(project, rows[i]));
            }
        }
    }

    pub(crate) proof fn search_partition_excludes<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        rows: Seq<&'a N>,
        target: Seq<Seq<u8>>,
        project: F,
        boundary: int,
    )
        requires
            functional_projection(project),
            0 <= boundary <= rows.len(),
            forall|i: int| #![trigger rows[i]]
                0 <= i < boundary ==> identity_less(projected_identity(project, rows[i]), target),
            forall|i: int| #![trigger rows[i]]
                boundary <= i < rows.len() ==> identity_less(target, projected_identity(project, rows[i])),
        ensures
            forall|i: int| #![trigger rows[i]]
                0 <= i < rows.len() ==> projected_identity(project, rows[i]) != target,
            identity_absent(rows, target, project),
    {
        assert forall|i: int| #![trigger rows[i]]
            0 <= i < rows.len() implies projected_identity(project, rows[i]) != target by {
            if i < boundary {
                if projected_identity(project, rows[i]) == target {
                    identity_irreflexive(target);
                    identity_transitive(projected_identity(project, rows[i]), target, projected_identity(project, rows[i]));
                }
            } else if projected_identity(project, rows[i]) == target {
                identity_irreflexive(target);
                identity_transitive(target, projected_identity(project, rows[i]), target);
            }
        }
        assert(identity_absent(rows, target, project)) by {
            reveal(identity_absent);
        }
    }
}
