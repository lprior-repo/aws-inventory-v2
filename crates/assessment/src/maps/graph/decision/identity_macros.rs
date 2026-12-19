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
                let left_identity = projected_identity($project, *left);
                let right_identity = projected_identity($project, *right);
                $crate::maps::graph::decision::identity_proofs::order_matches_relation(
                    order,
                    left_identity,
                    right_identity,
                );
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

#[cfg(inventory_verus)]
macro_rules! identity_search_loop {
    (($lower:ident < $upper:ident), $rows:ident, $target:ident, $project:ident, {$($body:tt)*}) => {
        verus_exec_expr! {
            while $lower < $upper
                invariant $lower <= $upper, $upper <= $rows@.len(),
                    functional_projection($project),
                    ordered_rows_admitted($rows@, $project),
                    forall|i: int| #![trigger $rows[i]]
                        0 <= i < $lower ==> identity_less(projected_identity($project, $rows[i]), identity_view($target)),
                    forall|i: int| #![trigger $rows[i]]
                        $upper <= i < $rows@.len() ==> identity_less(identity_view($target), projected_identity($project, $rows[i])),
                decreases $upper - $lower,
            { $($body)* }
        }
    };
}

#[cfg(not(inventory_verus))]
macro_rules! identity_search_loop {
    (($lower:ident < $upper:ident), $rows:ident, $target:ident, $project:ident, {$($body:tt)*}) => {
        while $lower < $upper { $($body)* }
    };
}

#[cfg(inventory_verus)]
macro_rules! identity_search_exclusion {
    ($rows:ident, $target:ident, $project:ident, $lower:ident) => {
        proof! {
            search_partition_excludes($rows@, identity_view($target), $project, $lower as int);
        }
    };
}

#[cfg(not(inventory_verus))]
macro_rules! identity_search_exclusion {
    ($rows:ident, $target:ident, $project:ident, $lower:ident) => {};
}
#[cfg(not(inventory_verus))]
macro_rules! rust_items {
    ($($item:item)*) => { $($item)* };
}

macro_rules! identity_search_body {
    (
        $lower:ident, $upper:ident, $middle:ident, $rows:ident,
        $target:ident, $project:ident, $row:ident, $row_key:ident, $order:ident $(,)?
    ) => {{
        let mut $lower = 0usize;
        let mut $upper = $rows.len();
        identity_search_loop!(($lower < $upper), $rows, $target, $project, {
            let Some(distance) = $upper.checked_sub($lower) else {
                #[cfg(inventory_verus)]
                proof! { assert($lower <= $upper); assert(false); }
                return Err($lower);
            };
            let Some($middle) = $lower.checked_add(distance / 2) else {
                #[cfg(inventory_verus)]
                proof! {
                    assert($lower < $upper);
                    assert(distance > 0);
                    assert(distance / 2 < distance);
                    assert(($lower as int) + ((distance / 2) as int) < ($upper as int));
                    assert(false);
                }
                return Err($lower);
            };
            #[cfg(inventory_verus)]
            proof! {
                assert(($middle as int) == ($lower as int) + (distance / 2) as int);
                assert($middle < $upper);
                assert($upper <= $rows@.len());
                assert($lower <= $middle);
            }
            let Some($row) = $rows.get($middle) else {
                #[cfg(inventory_verus)]
                proof! { assert($middle < $rows@.len()); assert(false); }
                return Err($lower);
            };
            #[cfg(inventory_verus)]
            proof! { projection_requires($project, *$row); }
            let $row_key = $project(*$row);
            let $order = compare_node_identity($row_key, $target);
            match $order {
                std::cmp::Ordering::Less => {
                    #[cfg(inventory_verus)]
                    proof! {
                        projection_matches($project, *$row, $row_key);
                        assert(identity_less(projected_identity($project, $rows[$middle as int]), identity_view($target)));
                        search_left_partition($rows@, identity_view($target), $project, $middle as int);
                    }
                    let Some(next_lower) = $middle.checked_add(1) else {
                        #[cfg(inventory_verus)]
                        proof! {
                            assert($middle < $upper);
                            assert($upper <= $rows@.len());
                            assert(($middle as int) + 1 < $rows@.len());
                            assert(false);
                        }
                        return Err($lower);
                    };
                    $lower = next_lower;
                }
                std::cmp::Ordering::Equal => {
                    #[cfg(inventory_verus)]
                    proof! {
                        projection_matches($project, *$row, $row_key);
                        assert(projected_identity($project, $rows[$middle as int]) == identity_view($target));
                    }
                    return Ok($middle);
                }
                std::cmp::Ordering::Greater => {
                    #[cfg(inventory_verus)]
                    proof! {
                        projection_matches($project, *$row, $row_key);
                        assert(identity_less(identity_view($target), projected_identity($project, $rows[$middle as int])));
                        search_right_partition($rows@, identity_view($target), $project, $middle as int);
                    }
                    $upper = $middle;
                }
            }
        });
        identity_search_exclusion!($rows, $target, $project, $lower);
        Err($lower)
    }};
}

macro_rules! identity_search {
    (
        $lower:ident, $upper:ident, $middle:ident, $rows:ident,
        $target:ident, $project:ident, $row:ident, $row_key:ident, $order:ident $(,)?
    ) => {
        #[cfg_attr(inventory_verus, verus_verify)]
        #[cfg_attr(inventory_verus, verus_spec(index =>
            requires
                functional_projection($project),
                ordered_rows_admitted($rows@, $project),
            ensures match index {
                Ok(found) => 0 <= found < $rows@.len()
                    && projected_identity($project, $rows[found as int]) == identity_view($target),
                Err(_) => identity_proofs::identity_absent(
                    $rows@, identity_view($target), $project,
                ),
            },
        ))]
        pub(crate) fn find_identity<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a> + Copy>(
            $rows: &[&'a N],
            $target: ResourceIdentity<'a>,
            $project: F,
        ) -> Result<usize, usize> {
            identity_search_body!($lower, $upper, $middle, $rows, $target, $project, $row, $row_key, $order)
        }
    };
}

macro_rules! checked_rows {
    ($items:ident, $a:lifetime, $N:ident, $F:ident, $T:ident,
        $left:ident, $right:ident, $index:ident, $order:ident,
        $candidates:ident, $admitted:ident, $nodes:ident, $project:ident, $previous:ident, $next:ident,
        $previous_key:ident, $next_key:ident, $source:ident, $rows:ident,
        $left_byte:ident, $right_byte:ident, $next_index_var:ident,
        [$($byte_contract:tt)*], [$($byte_loop:tt)*], [$($byte_advance:tt)*],
        [$($byte_mismatch:tt)*], [$($byte_end:tt)*],
        [$($node_contract:tt)*], [$($node_loop:tt)*], [$($node_end:tt)*], [$($node_step:tt)*],
        [$($node_finish:tt)*], [$($collect_contract:tt)*], [$($collect_loop:tt)*], [$($collect_end:tt)*]) => {
        $items! {
            fn compare_bytes($left: &[u8], $right: &[u8]) $($byte_contract)* {
                let mut $index = 0usize;
                while $index < $left.len() && $index < $right.len()
                    $($byte_loop)*
                {
                    let (Some(&$left_byte), Some(&$right_byte)) = ($left.get($index), $right.get($index)) else {
                        return IdentityOrder::Equal;
                    };
                    #[cfg(inventory_verus)]
                    proof! {
                        assert($left@[$index as int] == $left_byte);
                        assert($right@[$index as int] == $right_byte);
                    }
                    if $left_byte != $right_byte {
                        let $order = if $left_byte < $right_byte {
                            IdentityOrder::Less
                        } else {
                            IdentityOrder::Greater
                        };
                        $($byte_mismatch)*
                        return $order;
                    }
                    let Some($next_index_var) = $index.checked_add(1) else {
                        return IdentityOrder::Equal;
                    };
                    $($byte_advance)*
                    $index = $next_index_var;
                }
                let $order = if $index < $right.len() {
                    IdentityOrder::Less
                } else if $index < $left.len() {
                    IdentityOrder::Greater
                } else {
                    IdentityOrder::Equal
                };
                $($byte_end)*
                $order
            }

            pub(crate) fn admit_nodes<$a, $N, $F: Copy + Fn(&$a $N) -> ResourceIdentity<$a>>(
                $candidates: NodeCandidates<$a, $N, $F>,
            ) $($node_contract)* {
                let $project = $candidates.project;
                let $nodes = $candidates.rows.refs.as_slice();
                let mut $left = 0usize;
                #[cfg(inventory_verus)]
                proof! {
                    reveal(candidate_project_view);
                    assert(functional_projection($project));
                    let input = candidate_refs_view($candidates);
                    assert($nodes@ == input);
                    assert($project == candidate_project_view($candidates));
                    node_identities_view($nodes@, $project);
                    let keys = node_identities($nodes@, $project);
                    assert(keys == node_identities(input, candidate_project_view($candidates)));
                    assert(nondecreasing(keys));
                    assert($left == 0);
                    ordered_prefix_empty(keys);
                    assert(ordered_prefix(keys, $left as int));
                }
                while $left < $nodes.len()
                    $($node_loop)*
                {
                    let Some($right) = $left.checked_add(1) else {
                        return Err(NodeAdmissionError::OutOfOrder);
                    };
                    let (Some(&$previous), Some(&$next)) = ($nodes.get($left), $nodes.get($right))
                    else {
                        let $admitted = AdmittedNodes($candidates);
                        $($node_end)*
                        return Ok($admitted);
                    };
                    #[cfg(inventory_verus)]
                    proof! {
                        projection_requires($project, $previous);
                        projection_requires($project, $next);
                    }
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
                let $admitted = AdmittedNodes($candidates);
                $($node_finish)*
                Ok($admitted)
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
