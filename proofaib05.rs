#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/finance/bill/decision.rs"]
mod bill_decision;
#[path = "crates/assessment/src/finance/cur_attribution/decision.rs"]
mod cur_attribution_decision;

#[path = "crates/assessment/src/finance/charge_category/decision.rs"]
mod charge_category_decision;
#[path = "crates/assessment/src/finance/discount_allocation/target_decision.rs"]
mod target_decision;

mod finance {
    pub(crate) mod charge_category {
        pub(crate) mod decision {
            pub(crate) use crate::charge_category_decision::Category;
        }
    }
    pub(crate) mod discount_allocation {
        pub(crate) use crate::target_decision;
    }
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
fn missing_usage_accounts_do_not_link() -> bool {
    let source = target_decision::LinkageIdentity {
        payer_account: "payer",
        usage_account: None,
        region: "region",
        service: "service",
        usage: "usage",
        period: "period",
        usage_start: "start",
        usage_end: "end",
        resource_id: Some("resource"),
    };
    let target = target_decision::LinkageIdentity {
        usage_account: None,
        ..source
    };
    target_decision::linkage_matches(&source, &target)
}

#[cfg(inventory_verus)]
verus! {
    fn missing_usage_accounts_cannot_link_through_production_discount_decision() -> (linked: bool)
        ensures !linked,
    {
        let source = target_decision::LinkageIdentity {
            payer_account: "payer",
            usage_account: None,
            region: "region",
            service: "service",
            usage: "usage",
            period: "period",
            usage_start: "start",
            usage_end: "end",
            resource_id: Some("resource"),
        };
        let target = target_decision::LinkageIdentity {
            usage_account: None,
            ..source
        };
        target_decision::linkage_matches(&source, &target)
    }

    fn attribution_requires_exact_identity_dimensions(
        account_matches: bool,
        region_matches: bool,
        id_matches: bool,
        emitted_kind_matches: bool,
    ) -> (accepted: bool)
        ensures
            accepted == (account_matches && region_matches && id_matches && emitted_kind_matches),
            accepted ==> account_matches && region_matches && id_matches && emitted_kind_matches,
            !account_matches || !region_matches || !id_matches || !emitted_kind_matches
                ==> !accepted,
    {
        cur_attribution_decision::candidate_identity_matches(
            account_matches,
            region_matches,
            id_matches,
            emitted_kind_matches,
        )
    }

    fn inventory_absence_requires_current_bounded_evidence(
        inventory_finished_at: i64,
        usage_end: i64,
        report_as_of: i64,
        max_age_ms: i64,
    ) -> (current: bool)
        ensures
            current == (inventory_finished_at as int >= 0
                && usage_end as int >= 0
                && report_as_of as int >= 0
                && inventory_finished_at as int >= usage_end as int
                && inventory_finished_at as int <= report_as_of as int
                && max_age_ms as int >= 0
                && report_as_of as int - inventory_finished_at as int <= max_age_ms as int),
            current ==> inventory_finished_at as int >= usage_end as int
                && inventory_finished_at as int <= report_as_of as int
                && max_age_ms as int >= 0
                && report_as_of as int - inventory_finished_at as int <= max_age_ms as int,
    {
        cur_attribution_decision::inventory_is_current_for_usage(
            inventory_finished_at,
            usage_end,
            report_as_of,
            max_age_ms,
        )
    }

    fn attribution_candidate_scan_obeys_prechecked_limit(
        candidate_count: usize,
        limit: usize,
    ) -> (allowed: bool)
        ensures
            allowed == (candidate_count <= limit),
            allowed ==> candidate_count <= limit,
            candidate_count > limit ==> !allowed,
    {
        cur_attribution_decision::candidate_scan_is_bounded(candidate_count, limit)
    }

    fn second_candidate_never_becomes_an_arbitrary_winner(
        already_matched: bool,
    ) -> (ambiguous: bool)
        ensures ambiguous == already_matched,
    {
        cur_attribution_decision::candidate_match_is_ambiguous(already_matched)
    }

    fn relationship_ambiguity_precedes_incomplete_scope(
        ambiguous: bool,
    ) -> (classified_ambiguous: bool)
        ensures
            classified_ambiguous == ambiguous,
            ambiguous ==> classified_ambiguous,
            !ambiguous ==> !classified_ambiguous,
    {
        cur_attribution_decision::ambiguous_relationship_takes_precedence(ambiguous)
    }

    fn a_resource_match_requires_unique_identity_and_complete_evidence(
        valid_identity: bool,
        relationship_ambiguous: bool,
        candidate_count: usize,
        scope_complete: bool,
        references_complete: bool,
    ) -> (matched: bool)
        ensures
            matched == (valid_identity && !relationship_ambiguous && candidate_count == 1
                && scope_complete && references_complete),
            matched ==> valid_identity && !relationship_ambiguous && candidate_count == 1
                && scope_complete && references_complete,
    {
        cur_attribution_decision::unique_candidate_has_complete_evidence(
            valid_identity,
            relationship_ambiguous,
            candidate_count,
            scope_complete,
            references_complete,
        )
    }

    fn signed_contribution_total_retains_credits_without_cross_currency_netting(
        usd_total: i128,
        eur_total: i128,
        usd_contribution: i128,
        eur_contribution: i128,
    ) -> (totals: Option<(i128, i128)>)
        ensures
            totals.is_some() == (
                i128::MIN as int <= usd_total as int + usd_contribution as int <= i128::MAX as int
                && i128::MIN as int <= eur_total as int + eur_contribution as int <= i128::MAX as int
            ),
            totals.is_some() ==> totals->Some_0.0 as int
                == usd_total as int + usd_contribution as int,
            totals.is_some() ==> totals->Some_0.1 as int
                == eur_total as int + eur_contribution as int,
    {
        let usd = bill_decision::checked_add(usd_total, usd_contribution)?;
        let eur = bill_decision::checked_add(eur_total, eur_contribution)?;
        Some((usd, eur))
    }
}
