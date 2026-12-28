#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![crate_type = "lib"]

#[path = "../../crates/assessment/src/finance/charge_category/decision.rs"]
mod charge_category_decision;
pub mod finance {
    pub mod charge_category {
        pub use super::super::charge_category_decision::Category as ChargeCategory;
    }
}
#[path = "../../crates/assessment/src/finance/account_allocation/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/finance/account_allocation/group.rs"]
mod group;
#[path = "../../crates/assessment/src/finance/account_allocation/period_order.rs"]
mod period_order;
#[path = "../../crates/assessment/src/finance/account_allocation/verus_proofs.rs"]
mod verus_proofs;

use vstd::prelude::*;

verus! {
    pub open spec fn scope_conserve(source: i128, attributed: i128, unallocated: i128) -> bool {
        source as int == attributed as int + unallocated as int
    }

    pub open spec fn account_conserve(account: i128, category: i128) -> bool {
        account as int == category as int
    }


    proof fn admitted_scope_gate_conserves_source_total(
        attributed: i128,
        unallocated: i128,
        source: i128,
    )
        ensures
            decision::checked_add_matches_spec(attributed, unallocated, source)
                ==> scope_conserve(source, attributed, unallocated),
    {}

    proof fn admitted_gate_decomposes_source_total(
        left: i128,
        right: i128,
        source: i128,
    )
        ensures
            decision::checked_add_matches_spec(left, right, source)
                ==> source as int == left as int + right as int,
    {}

    proof fn unallocated_residual_is_source_minus_attributed(
        attributed: i128,
        unallocated: i128,
        source: i128,
    )
        ensures
            decision::checked_add_matches_spec(attributed, unallocated, source)
                ==> unallocated as int == source as int - attributed as int,
    {}

    proof fn admitted_category_gate_conserves_account_total(
        category: i128,
        account: i128,
    )
        ensures
            decision::checked_add_matches_spec(category, 0, account)
                ==> account_conserve(account, category),
    {}

    proof fn missing_source_identity_selects_unallocated_bucket(account_id: Option<&str>)
        ensures
            decision::is_unallocated(decision::identity_for_account_id(account_id))
                == account_id.is_none(),
    {}

    #[cfg(aib13_negative_control)]
    proof fn deliberately_accept_unbalanced_total() {
        assert(decision::checked_add_matches_spec(2, 3, 6));
    }
}
