#[path = "crates/assessment/src/iac/cloudformation_matching/decision.rs"]
mod matching_decision;

use matching_decision::Decision;
#[cfg(inventory_verus)]
use matching_decision::Decision::*;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub fn declaration_with_one_exact_candidate_links(candidate_count: usize) -> (decision: matching_decision::Decision)
        requires candidate_count == 1,
        ensures decision is Linked,
    {
        matching_decision::classify_declaration(true, true, false, true, candidate_count)
    }

    pub fn partial_inventory_exact_candidate_stays_linked(candidate_count: usize) -> (decision: matching_decision::Decision)
        requires candidate_count == 1,
        ensures decision is Linked,
    {
        matching_decision::classify_declaration(true, true, false, false, candidate_count)
    }

    pub fn zero_exact_candidates_are_unresolved(candidate_count: usize) -> (decision: matching_decision::Decision)
        requires candidate_count == 0,
        ensures decision is NoMatch,
    {
        matching_decision::classify_declaration(true, true, false, true, candidate_count)
    }

    pub fn partial_absence_remains_incomplete(candidate_count: usize) -> (decision: matching_decision::Decision)
        requires candidate_count == 0,
        ensures decision is Incomplete,
    {
        matching_decision::classify_declaration(true, true, false, false, candidate_count)
    }

    pub fn ambiguous_exact_candidates_stay_unresolved(candidate_count: usize) -> (decision: matching_decision::Decision)
        requires candidate_count > 1,
        ensures decision is Ambiguous,
    {
        matching_decision::classify_declaration(true, true, false, true, candidate_count)
    }

    pub fn ambiguous_type_mapping_stays_unresolved(candidate_count: usize) -> (decision: matching_decision::Decision)
        ensures decision is AmbiguousMapping,
    {
        matching_decision::classify_declaration(true, true, true, true, candidate_count)
    }

    pub fn missing_physical_id_is_not_linked(candidate_count: usize) -> (decision: matching_decision::Decision)
        ensures decision is Missing,
    {
        matching_decision::classify_declaration(false, true, false, true, candidate_count)
    }

    pub fn unsupported_type_is_not_linked(candidate_count: usize) -> (decision: matching_decision::Decision)
        ensures decision is Unsupported,
    {
        matching_decision::classify_declaration(true, false, false, true, candidate_count)
    }
}

#[cfg(kani)]
mod kani_proofs {
    use super::matching_decision::{self, Decision};

    #[kani::proof]
    fn linked_decision_requires_one_exact_candidate() {
        let candidate_count: usize = kani::any();
        let decision = matching_decision::classify_declaration(true, true, false, true, candidate_count);
        assert!(decision != Decision::Linked || candidate_count == 1);
        kani::cover!(candidate_count == 0, "no candidate is rejected");
        kani::cover!(candidate_count == 1, "single candidate links");
        kani::cover!(candidate_count == 2, "multiple candidates are ambiguous");
    }

    #[kani::proof]
    fn missing_physical_id_never_links() {
        let candidate_count: usize = kani::any();
        let decision = matching_decision::classify_declaration(false, true, false, true, candidate_count);
        assert!(decision == Decision::Missing);
    }
}
