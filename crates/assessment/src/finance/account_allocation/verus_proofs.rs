#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn missing_account_selects_unallocated_bucket(account_id: Option<&str>)
        ensures
            super::decision::is_unallocated(
                super::decision::identity_for_account_id(account_id),
            ) == account_id.is_none(),
    {}

    proof fn accepted_scope_reconciliation_gate_is_exact(
        attributed_total: i128,
        unallocated_total: i128,
        source_total: i128,
    )
        ensures
            super::decision::scope_totals_conserve(
                attributed_total,
                unallocated_total,
                source_total,
            ) == (source_total as int
                == attributed_total as int + unallocated_total as int),
    {}

    proof fn rejected_unbalanced_scope_fails_reconciliation_gate(
        attributed_total: i128,
        unallocated_total: i128,
        source_total: i128,
    )
        requires
            source_total as int != attributed_total as int + unallocated_total as int,
        ensures
            !super::decision::scope_totals_conserve(
                attributed_total,
                unallocated_total,
                source_total,
            ),
    {}
}
