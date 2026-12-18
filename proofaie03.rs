#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "crates/assessment/src/evidence/e03/decision.rs"]
mod e03_decision;

#[cfg(inventory_verus)]
mod proofs {
    use super::e03_decision::{
        PageDecision, admitted_cost_total, cost_admitted, page_decision,
        page_response_valid, published_after_page, remaining_bytes,
    };

    verus! {
        fn complete_page_remains_complete() -> (result: bool)
        ensures result,
    {
        page_decision(true) == PageDecision::Complete
    }

    fn denied_page_is_unavailable() -> (result: bool)
        ensures result,
    {
        page_decision(false) == PageDecision::Unavailable
    }

    fn within_cost_limit_is_admitted() -> (result: bool)
        ensures result,
    {
        cost_admitted(2, 3, 5)
    }

    fn over_cost_limit_is_rejected() -> (result: bool)
        ensures !result,
    {
        !cost_admitted(3, 3, 5)
    }

    fn admissible_page_sequence_is_published() -> (result: bool)
        ensures result,
    {
        published_after_page(true, true, true, false)
    }

    fn denial_never_publishes() -> (result: bool)
        ensures !result,
    {
        !published_after_page(false, true, true, false)
    }

    fn cursor_never_publishes_completion() -> (result: bool)
        ensures !result,
    {
        !published_after_page(true, true, true, true)
    }

    fn exact_response_limit_is_valid() -> (result: bool)
        ensures result,
    {
        page_response_valid(10, 10, true, 4096, true)
    }

    fn exceeded_response_limit_is_invalid() -> (result: bool)
        ensures !result,
    {
        !page_response_valid(11, 10, false, 0, true)
    }

    fn exact_page_token_limit_is_valid() -> (result: bool)
        ensures result,
    {
        page_response_valid(10, 10, true, 4096, true)
    }

    fn oversize_page_token_is_invalid() -> (result: bool)
        ensures !result,
    {
        !page_response_valid(10, 10, true, 4097, true)
    }

    fn exact_budget_subtraction_is_safe() -> (result: usize)
        ensures result == 0,
    {
        remaining_bytes(10, 4, 6)
    }

        fn admissible_total_is_exact() -> (result: u64)
            ensures result == 5,
        {
            admitted_cost_total(5, 2, 3)
        }
    }
}
