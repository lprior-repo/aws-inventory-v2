#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(inventory_verus)]
use super::identity_proofs::{
    byte_less, identity_less, identity_order_at, lex_less, lex_witness, lex_witness_implies_less,
};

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
                order_matches_relation(order, left_identity, right_identity);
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

pub(crate) use node_identity_comparator;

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

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn identity_view(key: ResourceIdentity<'_>) -> Seq<Seq<u8>> {
        Seq::new(4, |i: int| {
            if i == 0 { key.0@ }
            else if i == 1 { key.1@ }
            else if i == 2 { key.2@ }
            else { key.3@ }
        })
    }
}

#[cfg(inventory_verus)]
checked_bytes! {
    verus, left, right, index, order, left_byte, right_byte, next_index,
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
    ]
}

#[cfg(not(inventory_verus))]
checked_bytes!(
    rust_items, left, right, index, order, left_byte, right_byte, next_index,
    [-> IdentityOrder], [], [], [], []
);

#[cfg_attr(inventory_verus, verus_spec(order => ensures
    match order {
        IdentityOrder::Less => identity_less(identity_view(*left), identity_view(*right)),
        IdentityOrder::Greater => identity_less(identity_view(*right), identity_view(*left)),
        IdentityOrder::Equal => identity_view(*left) == identity_view(*right),
    },
))]
pub(crate) fn compare_identity(
    left: &ResourceIdentity<'_>,
    right: &ResourceIdentity<'_>,
) -> IdentityOrder {
    #[cfg(inventory_verus)]
    proof! {}
    let order = compare_bytes(left.0, right.0);
    if !matches!(order, IdentityOrder::Equal) {
        #[cfg(inventory_verus)]
        proof! { identity_order_at(*left, *right, 0, order); }
        return order;
    }
    let next_order = compare_bytes(left.1, right.1);
    if !matches!(next_order, IdentityOrder::Equal) {
        #[cfg(inventory_verus)]
        proof! { identity_order_at(*left, *right, 1, order); }
        return next_order;
    }
    let match_order = compare_bytes(left.2, right.2);
    if !matches!(match_order, IdentityOrder::Equal) {
        #[cfg(inventory_verus)]
        proof! { identity_order_at(*left, *right, 2, order); }
        return match_order;
    }
    let comparison_order = compare_bytes(left.3, right.3);
    #[cfg(inventory_verus)]
    proof! { identity_order_at(*left, *right, 3, order); }
    comparison_order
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
    match compare_identity(&left, &right) {
        IdentityOrder::Less => std::cmp::Ordering::Less,
        IdentityOrder::Equal => std::cmp::Ordering::Equal,
        IdentityOrder::Greater => std::cmp::Ordering::Greater,
    }
}
