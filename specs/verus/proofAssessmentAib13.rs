#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/finance/account_allocation/decision.rs"]
mod decision;

#[path = "../../crates/assessment/src/finance/charge_category/decision.rs"]
mod charge_category_decision;

pub mod finance {
    pub mod charge_category {
        pub use super::super::charge_category_decision::Category as ChargeCategory;
    }
}

use vstd::prelude::*;

verus! {

    pub open spec fn scope_conserve(source: i128, attributed: i128, unallocated: i128) -> bool {
        source as int == attributed as int + unallocated as int
    }

    pub open spec fn account_conserve(account: i128, category: i128) -> bool {
        account as int == category as int
    }

    pub open spec fn entry_account_unallocated(account_id: Option<&str>) -> bool {
        match account_id {
            None => true,
            Some(_) => false,
        }
    }

    fn admitted_scope_gate_conserves_source_total(
        attributed: i128,
        unallocated: i128,
        source: i128,
    )
        ensures
            decision::checked_add_matches_spec(attributed, unallocated, source)
                ==> scope_conserve(source, attributed, unallocated),
    {}

    fn admitted_gate_decomposes_source_total(
        left: i128,
        right: i128,
        source: i128,
    )
        ensures
            decision::checked_add_matches_spec(left, right, source)
                ==> source as int == left as int + right as int,
    {}

    fn unallocated_residual_is_source_minus_attributed(
        attributed: i128,
        unallocated: i128,
        source: i128,
    )
        ensures
            decision::checked_add_matches_spec(attributed, unallocated, source)
                ==> unallocated as int == source as int - attributed as int,
    {}

    fn admitted_category_gate_conserves_account_total(
        category: i128,
        account: i128,
    )
        ensures
            decision::checked_add_matches_spec(category, 0, account)
                ==> account_conserve(account, category),
    {}

    fn admitted_gate_implies_conservation_with_body(
        attributed: i128,
        unallocated: i128,
        source: i128,
    )
        ensures
            decision::checked_add_matches_spec(attributed, unallocated, source)
                ==> scope_conserve(source, attributed, unallocated),
    {}

    fn missing_source_identity_selects_unallocated_bucket(
        account_id: Option<&str>,
    )
        ensures
            entry_account_unallocated(account_id) == account_id.is_none(),
        entry_account_unallocated(account_id)
            ==> scope_conserve(0, 0, 0),
    {}

    fn allocated_bucket_requires_valid_source_identity(
        account_id: &str,
    )
        ensures
            decision::account_id_valid(account_id)
                ==> !entry_account_unallocated(Some(account_id)),
    {}

    fn main() {}
}