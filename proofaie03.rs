#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/evidence/e03/decision.rs"]
mod e03_decision;

#[cfg(inventory_verus)]
verus! {
    use e03_decision::{
        PageDecision, admitted_cost_total, cost_admitted, page_decision,
        page_response_valid, published_after_page, remaining_bytes,
    };

    fn page_decision_matches_input(complete: bool) -> (result: PageDecision)
        ensures (result == PageDecision::Complete) == complete,
    {
        page_decision(complete)
    }

    fn cost_admission_matches_bounded_sum(spent: u64, next: u64, limit: u64) -> (result: bool)
        ensures result == (spent as int + next as int <= limit as int),
    {
        cost_admitted(spent, next, limit)
    }

    fn publication_requires_all_complete_pages(
        complete: bool,
        prior: bool,
        current: bool,
        has_next: bool,
    ) -> (result: bool)
        ensures result == (complete && prior && current && !has_next),
    {
        published_after_page(complete, prior, current, has_next)
    }

    fn page_metadata_matches_bounds(
        bytes: usize,
        limit: usize,
        has_token: bool,
        token_bytes: usize,
        provenance: bool,
    ) -> (result: bool)
        ensures result == (
            bytes as int <= limit as int
                && token_bytes as int <= 4096
                && has_token == (token_bytes > 0)
                && provenance
        ),
    {
        page_response_valid(bytes, limit, has_token, token_bytes, provenance)
    }

    fn remaining_response_budget_is_saturating(
        limit: usize,
        spent: usize,
        next: usize,
    ) -> (result: usize)
        ensures
            spent <= limit && next <= limit - spent
                ==> result as int == limit as int - spent as int - next as int,
    {
        remaining_bytes(limit, spent, next)
    }

    fn admitted_total_matches_checked_sum(
        limit: u64,
        spent: u64,
        next: u64,
    ) -> (result: u64)
        ensures
            spent <= limit && next <= limit - spent
                ==> result as int == spent as int + next as int,
    {
        admitted_cost_total(limit, spent, next)
    }
}
