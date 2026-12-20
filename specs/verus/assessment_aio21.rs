#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/ops/capacity_inventory/decision.rs"]
mod capacity_decision;
#[macro_use]
#[path = "../../crates/assessment/src/maps/graph/decision/identity_macros.rs"]
mod identity_macros;
#[path = "../../crates/assessment/src/ops/capacity_inventory/grouping.rs"]
mod capacity_grouping;
#[path = "../../crates/assessment/src/maps/graph/decision/identity_core.rs"]
mod identity_core;
#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/maps/graph/decision/identity_proofs.rs"]
mod identity_proofs;

#[cfg_attr(inventory_verus, verus_verify)]
struct GroupRow {
    key: identity_core::ResourceIdentity<'static>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == row.key,
))]
fn group_identity(row: &GroupRow) -> identity_core::ResourceIdentity<'_> {
    row.key
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

proof fn group_projection()
    ensures
        functional_projection(group_identity),
{
    reveal(functional_projection);
    assert forall|node: &GroupRow| #[trigger] call_requires(group_identity, (node,)) by {}
    assert forall|
        node: &GroupRow,
        a: identity_core::ResourceIdentity<'_>,
        b: identity_core::ResourceIdentity<'_>,
    |
        #![trigger call_ensures(group_identity, (node,), a), call_ensures(group_identity, (node,), b)]
        call_ensures(group_identity, (node,), a) && call_ensures(
            group_identity,
            (node,),
            b,
        ) implies identity_core::identity_view(a) == identity_core::identity_view(b) by {
        assert(a == node.key);
        assert(b == node.key);
        assert(identity_core::identity_view(a) == identity_core::identity_view(b));
    }
}

use capacity_grouping::{adjacent_duplicate_count, count_duplicates, sort_and_count_duplicates};
use identity_core::identity_from_parts;
use identity_proofs::functional_projection;
use identity_proofs::{node_identities, node_identities_view, nondecreasing, projection_matches};
use capacity_decision::{
    complete_scope_projection,
    complete_scope_projection_spec,
    total_is_complete,
    total_is_complete_spec,
    unresolved_relationship_retained,
    unresolved_relationship_retained_spec,
};

fn complete_scoped_snapshot_projects_each_evidenced_resource_once()
    ensures
        complete_scope_projection_spec(true, 2, 2, 0),
{
    let projected = complete_scope_projection(true, 2, 2, 0);
    assert(projected);
    assert(complete_scope_projection_spec(true, 2, 2, 0));
}

fn duplicate_or_missing_projection_is_rejected()
    ensures
        !complete_scope_projection_spec(true, 2, 1, 0),
        !complete_scope_projection_spec(true, 2, 2, 1),
        complete_scope_projection_spec(false, 2, 1, 0),
{
    let missing_member = complete_scope_projection(true, 2, 1, 0);
    assert(!missing_member);
    assert(!complete_scope_projection_spec(true, 2, 1, 0));
    let duplicated_member = complete_scope_projection(true, 2, 2, 1);
    assert(!duplicated_member);
    assert(!complete_scope_projection_spec(true, 2, 2, 1));
    let incomplete_scope = complete_scope_projection(false, 2, 1, 0);
    assert(incomplete_scope);
    assert(complete_scope_projection_spec(false, 2, 1, 0));
}

fn unresolved_relationship_must_be_retained()
    ensures
        unresolved_relationship_retained_spec(true, true),
        !unresolved_relationship_retained_spec(true, false),
        unresolved_relationship_retained_spec(false, false),
{
    let retained = unresolved_relationship_retained(true, true);
    assert(retained);
    assert(unresolved_relationship_retained_spec(true, true));
    let dropped = unresolved_relationship_retained(true, false);
    assert(!dropped);
    assert(!unresolved_relationship_retained_spec(true, false));
    let unrelated = unresolved_relationship_retained(false, false);
    assert(unrelated);
    assert(unresolved_relationship_retained_spec(false, false));
}

fn incomplete_scope_never_produces_complete_total()
    ensures
        !total_is_complete_spec(false, false, false),
        !total_is_complete_spec(true, true, false),
        !total_is_complete_spec(true, false, true),
        total_is_complete_spec(true, false, false),
{
    let incomplete_scope = total_is_complete(false, false, false);
    assert(!incomplete_scope);
    assert(!total_is_complete_spec(false, false, false));
    let issued = total_is_complete(true, true, false);
    assert(!issued);
    assert(!total_is_complete_spec(true, true, false));
    let overflowed = total_is_complete(true, false, true);
    assert(!overflowed);
    assert(!total_is_complete_spec(true, false, true));
    let complete_total = total_is_complete(true, false, false);
    assert(complete_total);
    assert(total_is_complete_spec(true, false, false));
}

fn sorted_duplicate_count_is_the_number_of_extra_rows() {
    proof {
        group_projection();
    }
    let first_key = identity_from_parts("account", "region", "kind", "a");
    let second_key = first_key;
    let first = GroupRow { key: first_key };
    let duplicate = GroupRow { key: first_key };
    let second = GroupRow { key: second_key };
    let mut rows = Vec::new();
    rows.push(&first);
    rows.push(&duplicate);
    rows.push(&second);
    let result = count_duplicates(&rows, group_identity);
    match result {
        Ok(count) => {
            proof {
                let keys = node_identities(rows@, group_identity);
                node_identities_view(rows@, group_identity);
                projection_matches(group_identity, rows@[0], first_key);
                projection_matches(group_identity, rows@[1], first_key);
                projection_matches(group_identity, rows@[2], second_key);
                assert(keys[0] == identity_core::identity_view(first_key));
                assert(keys[1] == identity_core::identity_view(first_key));
                assert(keys[2] == identity_core::identity_view(second_key));
                assert(keys[0] == keys[1]);
                assert(keys[1] == keys[2]);
                reveal_with_fuel(adjacent_duplicate_count, 4);
                assert(adjacent_duplicate_count(keys, 3) == 2);
            }
            assert(count == 2);
        },
        Err(_) => assert(false),
    }
}

fn canonical_grouping_preserves_rows_and_orders_identities() {
    proof {
        group_projection();
    }
    let first_key = identity_from_parts("account", "region", "kind", "a");
    let second_key = identity_from_parts("account", "region", "kind", "b");
    let first = GroupRow { key: first_key };
    let duplicate = GroupRow { key: first_key };
    let second = GroupRow { key: second_key };
    let mut rows = Vec::new();
    rows.push(&second);
    rows.push(&first);
    rows.push(&duplicate);
    let result = sort_and_count_duplicates(&mut rows, group_identity);
    match result {
        Ok(count) => {
            proof {
                node_identities_view(rows@, group_identity);
                assert(rows@.len() == 3);
                assert(nondecreasing(node_identities(rows@, group_identity)));
                assert(count as nat == adjacent_duplicate_count(
                    node_identities(rows@, group_identity),
                    3,
                ));
            }
        },
        Err(_) => assert(false),
    }
}

fn main() {
}

} // verus!
