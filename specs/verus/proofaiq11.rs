#[path = "../../crates/assessment/src/query/q11/decision.rs"]
mod production_decision;

#[cfg(inventory_verus)]
mod bridge {
    use super::production_decision::{authorize, may_publish_citations, Authorization};
    use vstd::prelude::*;

    verus! {
    fn approved_matching_query_without_provider() -> (out: Authorization)
        ensures out == Authorization::LocalOnly,
    {
        authorize(true, true, true, false, false)
    }

    fn declined_query_has_no_authority() -> (out: Authorization)
        ensures out == Authorization::Reject,
    {
        authorize(false, true, true, false, false)
    }

    fn mismatched_plan_has_no_authority() -> (out: Authorization)
        ensures out == Authorization::Reject,
    {
        authorize(true, false, true, false, false)
    }

    fn mismatched_revision_has_no_authority() -> (out: Authorization)
        ensures out == Authorization::Reject,
    {
        authorize(true, true, false, false, false)
    }

    fn complete_pinned_query_may_produce_cited_ids() -> (trusted: bool)
        ensures trusted,
    {
        production_decision::citations_are_trusted(true, true)
    }

    fn incomplete_or_mismatched_query_cannot_produce_cited_ids() -> (trusted: bool)
        ensures !trusted,
    {
        production_decision::citations_are_trusted(false, true)
    }

    fn unapproved_query_cannot_publish_citations() -> (publishable: bool)
        ensures !publishable,
    {
        may_publish_citations(Authorization::Reject, true, true)
    }

    fn incomplete_local_query_cannot_publish_citations() -> (publishable: bool)
        ensures !publishable,
    {
        may_publish_citations(Authorization::LocalOnly, false, true)
    }

    fn mismatched_revision_cannot_publish_citations() -> (publishable: bool)
        ensures !publishable,
    {
        may_publish_citations(Authorization::LocalOnly, true, false)
    }

    fn approved_complete_pinned_query_may_publish_citations() -> (publishable: bool)
        ensures publishable,
    {
        may_publish_citations(Authorization::LocalOnly, true, true)
    }

    fn provider_request_with_consent_is_opted_in() -> (out: Authorization)
        ensures out == Authorization::LocalAndProvider,
    {
        authorize(true, true, true, true, true)
    }

    fn provider_request_without_consent_stays_local_only() -> (out: Authorization)
        ensures out == Authorization::LocalOnly,
    {
        authorize(true, true, true, true, false)
    }
    }
}
