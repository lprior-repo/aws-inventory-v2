#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "/home/lewis/src/isoloated/ship.Tde3c6v7/land-aib131850/crates/assessment/src/finance/account_allocation/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};
#[cfg(inventory_verus)]
use production_decision::Category;

#[cfg(inventory_verus)]
verus! {
    proof fn checked_add_matches_mathematical_sum(left: i128, right: i128)
        ensures production_decision::checked_add_fits(left, right)
            == (i128::MIN as int <= left as int + right as int <= i128::MAX as int),
    {
        assert(production_decision::checked_add_fits(left, right)
            == (i128::MIN as int <= left as int + right as int <= i128::MAX as int));
    }

    proof fn account_identity_decision_is_bounded(account: &str)
        ensures production_decision::account_id_valid(account)
            ==> account.spec_bytes().len() == 12,
    {
        if production_decision::account_id_valid(account) {
            assert(account.spec_bytes().len() == 12);
        }
    }

    proof fn category_decision_is_bounded(category: Category)
        ensures production_decision::category_rank_spec(category) <= 7,
    {
        assert(production_decision::category_rank_spec(category) <= 7);
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == production_decision::checked_add_matches_spec(
            attributed, unallocated, source,
        ),
    ))]
    fn scope_conservation_handoff_matches_checked_add(
        source: i128,
        attributed: i128,
        unallocated: i128,
    ) -> bool {
        production_decision::checked_add_matches(attributed, unallocated, source)
    }
}
