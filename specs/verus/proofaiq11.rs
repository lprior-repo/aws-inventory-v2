#[path = "../../crates/assessment/src/query/q11/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
mod bridge {
    use super::production_decision::{authorization_code, may_publish_citations};
    use vstd::prelude::*;

    verus! {
    fn approved_matching_query_without_provider() -> (out: u8)
        ensures out == 1u8,
    {
        authorization_code(true, true, true, false, false)
    }

    fn declined_query_has_no_authority() -> (out: u8)
        ensures out == 0u8,
    {
        authorization_code(false, true, true, false, false)
    }

    fn mismatched_plan_has_no_authority() -> (out: u8)
        ensures out == 0u8,
    {
        authorization_code(true, false, true, false, false)
    }

    fn mismatched_revision_has_no_authority() -> (out: u8)
        ensures out == 0u8,
    {
        authorization_code(true, true, false, false, false)
    }

    fn unapproved_query_cannot_publish_citations() -> (publishable: bool)
        ensures !publishable,
    {
        may_publish_citations(0u8, true, true)
    }

    fn incomplete_local_query_cannot_publish_citations() -> (publishable: bool)
        ensures !publishable,
    {
        may_publish_citations(1u8, false, true)
    }

    fn mismatched_revision_cannot_publish_citations() -> (publishable: bool)
        ensures !publishable,
    {
        may_publish_citations(1u8, true, false)
    }

    fn approved_complete_pinned_query_may_publish_citations() -> (publishable: bool)
        ensures publishable,
    {
        may_publish_citations(1u8, true, true)
    }

    fn provider_request_with_consent_is_opted_in() -> (out: u8)
        ensures out == 2u8,
    {
        authorization_code(true, true, true, true, true)
    }

    fn provider_request_without_consent_stays_local_only() -> (out: u8)
        ensures out == 1u8,
    {
        authorization_code(true, true, true, true, false)
    }

    fn provider_consent_without_request_stays_local_only() -> (out: u8)
        ensures out == 1u8,
    {
        authorization_code(true, true, true, false, true)
    }
    }
}
