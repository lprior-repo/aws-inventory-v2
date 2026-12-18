use super::*;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub(crate) open spec fn byte_less() -> spec_fn(u8, u8) -> bool {
        |a: u8, b: u8| a < b
    }

    pub(crate) open spec fn lex_witness<T>(a: Seq<T>, b: Seq<T>, lt: spec_fn(T, T) -> bool, k: int) -> bool {
        0 <= k <= a.len() && k < b.len()
            && (forall|i: int| #![trigger a[i], b[i]] 0 <= i < k ==> a[i] == b[i])
            && (k == a.len() || lt(a[k], b[k]))
    }

    pub(crate) closed spec fn lex_less<T>(a: Seq<T>, b: Seq<T>, lt: spec_fn(T, T) -> bool) -> bool {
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

    pub(crate) open spec fn bytes_less() -> spec_fn(Seq<u8>, Seq<u8>) -> bool {
        |a: Seq<u8>, b: Seq<u8>| lex_less(a, b, byte_less())
    }

    pub(crate) open spec fn identity_view(key: ResourceIdentity<'_>) -> Seq<Seq<u8>> {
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

    pub(crate) proof fn identity_transitive(a: Seq<Seq<u8>>, b: Seq<Seq<u8>>, c: Seq<Seq<u8>>)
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

    pub(super) proof fn identity_irreflexive(a: Seq<Seq<u8>>)
        ensures !identity_less(a, a),
    {
        assert forall|b: Seq<u8>| #[trigger] bytes_less()(b, b) == false by {
            assert forall|x: u8| #[trigger] byte_less()(x, x) == false by {};
            lex_irreflexive(b, byte_less());
        }
        lex_irreflexive(a, bytes_less());
    }

    pub(crate) proof fn identity_less_unequal(a: Seq<Seq<u8>>, b: Seq<Seq<u8>>)
        requires identity_less(a, b),
        ensures a != b,
    {
        if a == b {
            assert(identity_less(b, b));
            identity_irreflexive(b);
            assert(false);
        }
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

    pub(crate) proof fn identity_less_total(a: Seq<Seq<u8>>, b: Seq<Seq<u8>>)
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

    pub(crate) proof fn identity_order_matches_is_greater(
        left: Seq<Seq<u8>>,
        right: Seq<Seq<u8>>,
    )
        requires identity_less(right, left),
        ensures identity_order_matches(std::cmp::Ordering::Greater, left, right),
    {
        reveal(identity_order_matches);
    }

    pub(crate) closed spec fn identity_order_matches(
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

    pub(crate) proof fn order_matches_relation(
        order: std::cmp::Ordering,
        left: Seq<Seq<u8>>,
        right: Seq<Seq<u8>>,
    )
        requires match order {
            std::cmp::Ordering::Less => identity_less(left, right),
            std::cmp::Ordering::Equal => left == right,
            std::cmp::Ordering::Greater => identity_less(right, left),
        },
        ensures identity_order_matches(order, left, right),
    {
        reveal(identity_order_matches);
    }

    pub(crate) proof fn identity_order_matches_relation(
        order: std::cmp::Ordering,
        left: Seq<Seq<u8>>,
        right: Seq<Seq<u8>>,
    )
        requires identity_order_matches(order, left, right),
        ensures match order {
            std::cmp::Ordering::Less => identity_less(left, right),
            std::cmp::Ordering::Equal => left == right,
            std::cmp::Ordering::Greater => identity_less(right, left),
        },
    {
        reveal(identity_order_matches);
    }

    pub(crate) proof fn identity_orders_opposite(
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

    pub(crate) proof fn identity_order_deterministic(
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

    pub(crate) proof fn identity_orders_transitive(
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

    pub(crate) proof fn lex_witness_implies_less<T>(
        a: Seq<T>,
        b: Seq<T>,
        lt: spec_fn(T, T) -> bool,
        k: int,
    )
        requires lex_witness(a, b, lt, k),
        ensures lex_less(a, b, lt),
    {
        reveal(lex_less);
        assert(exists|index: int| #![trigger lex_witness(a, b, lt, index)] lex_witness(a, b, lt, index)) by {
            assert(lex_witness(a, b, lt, k));
        }
    }

    pub(crate) proof fn identity_order_at(left: ResourceIdentity<'_>, right: ResourceIdentity<'_>, k: int, order: IdentityOrder)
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
    pub(crate) closed spec fn projected_identity<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        project: F, node: &'a N,
    ) -> Seq<Seq<u8>> {
        identity_view(choose|key: ResourceIdentity<'a>| #[trigger] project.ensures((node,), key))
    }
    pub(crate) proof fn projection_requires<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        project: F,
        node: &'a N,
    )
        requires functional_projection(project),
        ensures project.requires((node,)),
    {
        reveal(functional_projection);
        assert(project.requires((node,)));
    }

    pub(crate) proof fn projection_matches<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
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

    #[cfg(inventory_verus)]
    #[verifier::prophetic]
    pub(crate) open spec fn ordered_rows_admitted<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        rows: Seq<&'a N>,
        project: F,
    ) -> bool {
        ordered_prefix(node_identities(rows, project), rows.len() - 1)
    }

    pub(crate) proof fn nondecreasing_from_pairwise(keys: Seq<Seq<Seq<u8>>>)
        requires forall|i: int, j: int| #![trigger keys[i], keys[j]]
            0 <= i < j < keys.len() ==> keys[i] == keys[j] || identity_less(keys[i], keys[j]),
        ensures nondecreasing(keys),
    {
        reveal(nondecreasing);
    }

    pub(crate) proof fn identity_nondecreasing_transitive(
        first: Seq<Seq<u8>>,
        middle: Seq<Seq<u8>>,
        last: Seq<Seq<u8>>,
    )
        requires
            first == middle || identity_less(first, middle),
            middle == last || identity_less(middle, last),
        ensures first == last || identity_less(first, last),
    {
        if identity_less(first, middle) && identity_less(middle, last) {
            identity_transitive(first, middle, last);
        } else if first == middle {
            if middle == last {
                assert(first == last);
            } else {
                assert(identity_less(middle, last));
                assert(identity_less(first, last));
            }
        } else {
            assert(middle == last);
            if first == middle {
                assert(first == last);
            } else {
                assert(identity_less(first, middle));
                assert(identity_less(first, last));
            }
        }
    }

    pub(crate) proof fn ordered_prefix_empty(keys: Seq<Seq<Seq<u8>>>)
        ensures ordered_prefix(keys, 0),
    {
        reveal(ordered_prefix);
    }

    pub(crate) proof fn ordered_prefix_pairs(
        keys: Seq<Seq<Seq<u8>>>,
        last: int,
    )
        requires ordered_prefix(keys, last),
        ensures forall|i: int, j: int| #![trigger keys[i], keys[j]]
            0 <= i < j < keys.len() && j <= last
                ==> identity_less(keys[i], keys[j]) && keys[i] != keys[j],
    {
        reveal(ordered_prefix);
    }

    pub(crate) proof fn ordered_prefix_from_pairs(
        keys: Seq<Seq<Seq<u8>>>,
        last: int,
    )
        requires
            forall|i: int, j: int| #![trigger keys[i], keys[j]]
                0 <= i < j < keys.len() && j <= last
                    ==> identity_less(keys[i], keys[j]) && keys[i] != keys[j],
        ensures ordered_prefix(keys, last),
    {
        reveal(ordered_prefix);
    }

    pub(crate) proof fn ordered_prefix_restrict(
        keys: Seq<Seq<Seq<u8>>>,
        last: int,
        restricted_last: int,
    )
        requires
            ordered_prefix(keys, last),
            restricted_last <= last,
            restricted_last < keys.len(),
        ensures ordered_prefix(keys, restricted_last),
    {
        reveal(ordered_prefix);
    }

    pub(crate) proof fn ordered_prefix_complete(
        keys: Seq<Seq<Seq<u8>>>,
        last: int,
    )
        requires ordered_prefix(keys, last), last >= keys.len() - 1,
        ensures ordered_prefix(keys, keys.len() - 1),
    {
        reveal(ordered_prefix);
    }


    pub(crate) proof fn ordered_rows_strict<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        rows: Seq<&'a N>,
        project: F,
    )
        requires ordered_rows_admitted(rows, project),
        ensures forall|i: int, j: int| #![trigger rows[i], rows[j]]
            0 <= i < j < rows.len()
                ==> identity_less(projected_identity(project, rows[i]), projected_identity(project, rows[j])),
    {
        reveal(ordered_rows_admitted);
        reveal(ordered_prefix);
        node_identities_view(rows, project);
        let keys = node_identities(rows, project);
        assert forall|i: int, j: int| #![trigger rows[i], rows[j]]
            0 <= i < j < rows.len()
                implies identity_less(projected_identity(project, rows[i]), projected_identity(project, rows[j])) by {
            assert(keys[i] == projected_identity(project, rows[i]));
            assert(keys[j] == projected_identity(project, rows[j]));
        }
    }

    pub(crate) proof fn identity_less_not_equal(a: Seq<Seq<u8>>, b: Seq<Seq<u8>>)
        requires identity_less(a, b),
        ensures a != b,
    {
        if a == b {
            identity_irreflexive(a);
            assert(false);
        }
    }

    #[verifier::prophetic]
    pub(crate) closed spec fn identity_absent<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        rows: Seq<&'a N>,
        target: Seq<Seq<u8>>,
        project: F,
    ) -> bool {
        forall|i: int| #![trigger rows[i]]
            0 <= i < rows.len() ==> projected_identity(project, rows[i]) != target
    }

    pub(crate) proof fn identity_absent_implies_forall<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
        rows: Seq<&'a N>,
        target: Seq<Seq<u8>>,
        project: F,
    )
        requires identity_absent(rows, target, project),
        ensures forall|i: int| #![trigger rows[i]]
            0 <= i < rows.len() ==> projected_identity(project, rows[i]) != target,
    {
        reveal(identity_absent);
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

    pub(crate) proof fn node_identities_view<'a, N: 'a, F: Fn(&'a N) -> ResourceIdentity<'a>>(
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

    pub(crate) proof fn nondecreasing_pair(
        keys: Seq<Seq<Seq<u8>>>,
        i: int,
        j: int,
    )
        requires nondecreasing(keys), 0 <= i < j < keys.len(),
        ensures keys[i] == keys[j] || identity_less(keys[i], keys[j]),
    {
        reveal(nondecreasing);
    }

    pub(crate) closed spec fn first_duplicate(keys: Seq<Seq<Seq<u8>>>, index: int) -> bool {
        ordered_prefix(keys, index)
            && forall|i: int, j: int| #![trigger keys[i], keys[j]]
                0 <= i < index && i < j < keys.len() ==> keys[i] != keys[j]
    }

    pub(crate) proof fn duplicate_is_first(keys: Seq<Seq<Seq<u8>>>, index: int)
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

    pub(crate) open spec fn payloads<T>(rows: Seq<&T>) -> Seq<T> {
        Seq::new(rows.len(), |i: int| *rows[i])
    }

    pub(crate) open spec fn preserves_rows<T>(rows: Seq<&T>, source: Seq<T>) -> bool {
        payloads(rows).to_multiset() == source.to_multiset()
    }

    proof fn multiset_remove_cancel<T: Eq>(
        left: vstd::multiset::Multiset<T>,
        right: vstd::multiset::Multiset<T>,
        value: T,
    )
        requires
            left.contains(value),
            right.contains(value),
            left.remove(value) =~= right.remove(value),
        ensures left =~= right,
    {
        broadcast use vstd::multiset::group_multiset_axioms;
        assert forall|item: T| left.count(item) == right.count(item) by {
            if item == value {
                assert(left.remove(value).count(value) == left.count(value) - 1);
                assert(right.remove(value).count(value) == right.count(value) - 1);
            } else {
                assert(left.remove(value).count(item) == left.count(item));
                assert(right.remove(value).count(item) == right.count(item));
            }
        }
        assert(left =~= right);
    }

    proof fn payloads_remove_index<T: Eq>(rows: Seq<&T>, index: int)
        requires 0 <= index < rows.len(),
        ensures payloads(rows.remove(index)) =~= payloads(rows).remove(index),
    {
        rows.remove_ensures(index);
        assert forall|i: int| 0 <= i < rows.len() - 1
            implies payloads(rows.remove(index))[i] == payloads(rows).remove(index)[i] by {
            assert(payloads(rows.remove(index))[i] == *rows.remove(index)[i]);
            if i < index {
                assert(rows.remove(index)[i] == rows[i]);
                assert(payloads(rows).remove(index)[i] == payloads(rows)[i]);
            } else {
                assert(rows.remove(index)[i] == rows[i + 1]);
                assert(payloads(rows).remove(index)[i] == payloads(rows)[i + 1]);
            }
        }
    }

    pub(crate) proof fn payloads_ref_permutation<T: Eq>(
        left: Seq<&T>,
        right: Seq<&T>,
    )
        requires left.len() == right.len(), left.to_multiset() =~= right.to_multiset(),
        ensures payloads(left).to_multiset() =~= payloads(right).to_multiset(),
        decreases left.len(),
    {
        if left.len() > 0 {
            left.to_multiset_ensures();
            right.to_multiset_ensures();
            assert(left.to_multiset().contains(left[0]));
            assert(right.to_multiset().contains(left[0]));
            let index = choose|i: int| 0 <= i < right.len() && right[i] == left[0];
            assert(right[index] == left[0]);
            assert(left.remove(0).to_multiset()
                =~= left.to_multiset().remove(left[0]));
            assert(right.remove(index).to_multiset()
                =~= right.to_multiset().remove(right[index]));
            assert(left.remove(0).to_multiset() =~= right.remove(index).to_multiset());
            left.remove_ensures(0);
            right.remove_ensures(index);
            assert(left.remove(0).len() == right.remove(index).len());
            payloads_ref_permutation(left.remove(0), right.remove(index));
            payloads_remove_index(left, 0);
            payloads_remove_index(right, index);

            let left_payloads = payloads(left);
            let right_payloads = payloads(right);
            assert(left_payloads[0] == *left[0]);
            assert(right_payloads[index] == *right[index]);
            assert(left_payloads[0] == right_payloads[index]);
            left_payloads.to_multiset_ensures();
            right_payloads.to_multiset_ensures();
            assert(left_payloads.to_multiset().contains(left_payloads[0]));
            assert(right_payloads.to_multiset().contains(right_payloads[index]));
            assert(right_payloads[index] == left_payloads[0]);
            assert(right_payloads.to_multiset().contains(left_payloads[0]));
            assert(payloads(left.remove(0)) =~= left_payloads.remove(0));
            assert(payloads(right.remove(index)) =~= right_payloads.remove(index));
            assert(left_payloads.remove(0).to_multiset()
                =~= right_payloads.remove(index).to_multiset()) by {
                assert(payloads(left.remove(0)) =~= left_payloads.remove(0));
                assert(payloads(right.remove(index)) =~= right_payloads.remove(index));
                assert(payloads(left.remove(0)).to_multiset()
                    =~= payloads(right.remove(index)).to_multiset());
            }
            assert(left_payloads.remove(0).to_multiset()
                =~= left_payloads.to_multiset().remove(left_payloads[0]));
            assert(right_payloads.remove(index).to_multiset()
                =~= right_payloads.to_multiset().remove(right_payloads[index]));
            assert(left_payloads.to_multiset().remove(left_payloads[0])
                =~= right_payloads.to_multiset().remove(left_payloads[0]));
            assert(left_payloads.to_multiset() =~= right_payloads.to_multiset()) by {
                multiset_remove_cancel(
                    left_payloads.to_multiset(),
                    right_payloads.to_multiset(),
                    left_payloads[0],
                );
            }
        } else {
            assert(left.len() == 0);
            assert(right.len() == 0);
            assert(payloads(left).len() == 0);
            assert(payloads(right).len() == 0);
            assert(payloads(left) =~= payloads(right));
            assert(payloads(left).to_multiset() =~= payloads(right).to_multiset());
        }
    }
    pub(crate) proof fn preserves_rows_by_index<T>(rows: Seq<&T>, source: Seq<T>)
        requires
            rows.len() == source.len(),
            forall|i: int| #![trigger rows[i]]
                0 <= i < rows.len() ==> *rows[i] == source[i],
        ensures preserves_rows(rows, source),
    {
        reveal(preserves_rows);
        assert forall|i: int| 0 <= i < rows.len()
            implies payloads(rows)[i] == source[i] by {
            assert(payloads(rows)[i] == *rows[i]);
        }
        assert(payloads(rows) =~= source);
        assert(payloads(rows).to_multiset() =~= source.to_multiset());
    }
}
