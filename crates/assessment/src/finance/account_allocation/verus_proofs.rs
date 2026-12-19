#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn missing_source_identity_selects_unallocated_bucket(
        account_id: Option<&str>,
    )
        ensures
            super::identity_is_missing(account_id)
                == super::missing_identity_unallocated_spec(account_id),
            super::identity_is_missing(account_id)
                ==> match account_id {
                    None => true,
                    Some(_) => false,
                },
    {
        let observed = super::identity_is_missing(account_id);
        assert(observed == super::missing_identity_unallocated_spec(account_id));
    }

    proof fn unallocated_identity_spec_is_exact(
        account: super::AccountIdentity<'static>,
    )
        ensures
            super::identity_is_unallocated(account)
                == super::unallocated_identity_spec(account),
            super::unallocated_identity_spec(account)
                ==> match account {
                    super::AccountIdentity::UnallocatedAccount => true,
                    super::AccountIdentity::Account(_) => false,
                },
    {
        let observed = super::identity_is_unallocated(account);
        assert(observed == super::unallocated_identity_spec(account));
    }

    proof fn admitted_scope_gate_conserves_source_total(
        attributed_total: i128,
        unallocated_total: i128,
        source_total: i128,
    )
        ensures
            super::decision::checked_add_matches_spec(
                attributed_total,
                unallocated_total,
                source_total,
            ) ==> super::scope_totals_conserve_spec(
                source_total,
                attributed_total,
                unallocated_total,
            ),
    {
    }

    proof fn per_account_totals_sum_to_source_total(
        left_total: i128,
        right_total: i128,
        source_total: i128,
    )
        ensures
            super::decision::checked_add_matches_spec(left_total, right_total, source_total)
                ==> source_total as int == left_total as int + right_total as int,
    {
    }

    proof fn category_totals_sum_to_account_total(
        category_total: i128,
        account_total: i128,
    )
        ensures
            super::decision::checked_add_matches_spec(category_total, 0, account_total)
                ==> super::account_category_conserve_spec(account_total, category_total),
    {
    }
}
