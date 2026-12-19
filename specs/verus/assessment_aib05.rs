#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/finance/cur_attribution/decision.rs"]
mod decision;

use vstd::prelude::*;

verus! {
    /// Mirrors `AssessmentAib05.Classify` outcomes.
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Resolution {
        Matched,
        Unresolved(ResolutionReason),
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ResolutionReason {
        InvalidIdentity,
        IncompleteNeighborhood,
        ServiceMapping,
        AmbiguousResourceMatch,
        AmbiguousRelationship,
        IncompleteScopeEvidence,
        IncompleteReferenceEvidence,
        NoResourceMatch,
    }

    /// One CUR line reduced to the fields the production resolution core consumes;
    /// mirrors `AssessmentAib05.Events` rows.
    #[derive(Clone, Copy, Debug)]
    pub struct AttributionInput {
        pub identity_valid: bool,
        pub usage_account_present: bool,
        pub coverage_complete: bool,
        pub service_mapped: bool,
        pub candidates: usize,
        pub relationship_ambiguous: bool,
        pub scope_complete: bool,
        pub references_complete: bool,
        pub absence_proven: bool,
        pub usage_end: i64,
        pub inventory_finished_at: i64,
        pub report_as_of: i64,
        pub max_age_ms: i64,
        pub amount: int,
    }

    /// Mirrors `MAX_CANDIDATE_RESOURCE_KINDS` in `finance/cur_attribution.rs`.
    pub open spec fn kind_scan_limit() -> usize {
        256
    }

    pub open spec fn inventory_current(input: AttributionInput) -> bool {
        decision::inventory_is_current_for_usage(input.inventory_finished_at, input.usage_end, input.report_as_of, input.max_age_ms)
    }

    /// Mirrors the production order attribute_one -> resolve_unique_node ->
    /// validate_neighborhood over the verified decision primitives.
    pub open spec fn classify_attribution(input: AttributionInput) -> Resolution {
        if !input.identity_valid || !input.usage_account_present {
            Resolution::Unresolved(ResolutionReason::InvalidIdentity)
        } else if !input.coverage_complete {
            Resolution::Unresolved(ResolutionReason::IncompleteNeighborhood)
        } else if !input.service_mapped {
            Resolution::Unresolved(ResolutionReason::ServiceMapping)
        } else if input.candidates > 1 && decision::candidate_match_is_ambiguous(true) {
            Resolution::Unresolved(ResolutionReason::AmbiguousResourceMatch)
        } else if input.candidates == 1 {
            if decision::ambiguous_relationship_takes_precedence(input.relationship_ambiguous) {
                Resolution::Unresolved(ResolutionReason::AmbiguousRelationship)
            } else if !input.scope_complete {
                Resolution::Unresolved(ResolutionReason::IncompleteScopeEvidence)
            } else if !decision::unique_candidate_has_complete_evidence(true, false, input.candidates, input.scope_complete, input.references_complete) {
                Resolution::Unresolved(ResolutionReason::IncompleteReferenceEvidence)
            } else {
                Resolution::Matched
            }
        } else if input.absence_proven && input.scope_complete && inventory_current(input) {
            Resolution::Unresolved(ResolutionReason::NoResourceMatch)
        } else {
            Resolution::Unresolved(ResolutionReason::IncompleteNeighborhood)
        }
    }

    pub open spec fn matched_total(input: AttributionInput) -> int {
        if classify_attribution(input) == Resolution::Matched { input.amount } else { 0 }
    }

    pub open spec fn unresolved_total(input: AttributionInput) -> int {
        if classify_attribution(input) == Resolution::Matched { 0 } else { input.amount }
    }

    pub open spec fn identity_conjunction(account_matches: bool, region_matches: bool, id_matches: bool, kind_matches: bool) -> bool {
        account_matches && region_matches && id_matches && kind_matches
    }

    /// Resolvable resource => the attributed line references the unique indexed
    /// candidate backed by complete evidence and a bounded scan.
    fn matched_line_references_unique_indexed_candidate(input: AttributionInput)
        ensures
            classify_attribution(input) == Resolution::Matched ==> input.candidates == 1 && !input.relationship_ambiguous && input.scope_complete && input.references_complete && decision::unique_candidate_has_complete_evidence(true, false, input.candidates, input.scope_complete, input.references_complete) && decision::candidate_scan_is_bounded(1, kind_scan_limit()),
    {}

    /// Candidate equality is the full account/region/id/kind conjunction; any
    /// mismatched field cannot match.
    fn identity_match_requires_all_fields(account_matches: bool, region_matches: bool, id_matches: bool, kind_matches: bool)
        ensures
            decision::candidate_identity_matches(account_matches, region_matches, id_matches, kind_matches) == identity_conjunction(account_matches, region_matches, id_matches, kind_matches),
            decision::candidate_identity_matches(account_matches, region_matches, id_matches, kind_matches) ==> identity_conjunction(account_matches, region_matches, id_matches, kind_matches),
            !identity_conjunction(account_matches, region_matches, id_matches, kind_matches) ==> !decision::candidate_identity_matches(account_matches, region_matches, id_matches, kind_matches),
    {}

    /// No match => the unresolved line remains in the total: matched and
    /// unresolved totals always reconstitute the source amount.
    fn unresolved_line_remains_in_total(input: AttributionInput)
        ensures
            matched_total(input) + unresolved_total(input) == input.amount,
            classify_attribution(input) != Resolution::Matched ==> unresolved_total(input) == input.amount,
            classify_attribution(input) == Resolution::Matched ==> matched_total(input) == input.amount && unresolved_total(input) == 0,
    {}

    /// Boundary: ambiguous relationship => unresolved-ambiguous, never an
    /// arbitrary winner.
    fn ambiguous_relationship_never_matches(input: AttributionInput)
        ensures
            input.identity_valid && input.usage_account_present && input.coverage_complete && input.service_mapped && input.candidates == 1 && input.relationship_ambiguous ==> classify_attribution(input) == Resolution::Unresolved(ResolutionReason::AmbiguousRelationship),
    {}

    fn multiple_candidates_never_arbitrarily_match(input: AttributionInput)
        ensures
            input.identity_valid && input.usage_account_present && input.coverage_complete && input.service_mapped && input.candidates > 1 ==> classify_attribution(input) == Resolution::Unresolved(ResolutionReason::AmbiguousResourceMatch),
    {}

    /// A no-resource-match claim requires proven absence under current complete
    /// authority; stale or incomplete inventory never proves absence.
    fn absence_requires_current_complete_authority(input: AttributionInput)
        ensures
            classify_attribution(input) == Resolution::Unresolved(ResolutionReason::NoResourceMatch) ==> input.absence_proven && input.scope_complete && inventory_current(input) && decision::inventory_is_current_for_usage(input.inventory_finished_at, input.usage_end, input.report_as_of, input.max_age_ms),
    {}

    fn stale_inventory_never_proves_absence(input: AttributionInput)
        ensures
            !inventory_current(input) ==> classify_attribution(input) != Resolution::Unresolved(ResolutionReason::NoResourceMatch),
    {}

    /// TLA row 11: valid identity, one fully evidenced candidate => Matched.
    pub open spec fn row_happy() -> AttributionInput {
        AttributionInput {
            identity_valid: true,
            usage_account_present: true,
            coverage_complete: true,
            service_mapped: true,
            candidates: 1,
            relationship_ambiguous: false,
            scope_complete: true,
            references_complete: true,
            absence_proven: false,
            usage_end: 10,
            inventory_finished_at: 12,
            report_as_of: 12,
            max_age_ms: 3,
            amount: 11,
        }
    }

    /// TLA row 12: zero candidates, absence proven under current inventory =>
    /// unresolved NoResourceMatch with the negative amount retained.
    pub open spec fn row_no_match() -> AttributionInput {
        AttributionInput {
            identity_valid: true,
            usage_account_present: true,
            coverage_complete: true,
            service_mapped: true,
            candidates: 0,
            relationship_ambiguous: false,
            scope_complete: true,
            references_complete: true,
            absence_proven: true,
            usage_end: 10,
            inventory_finished_at: 12,
            report_as_of: 14,
            max_age_ms: 3,
            amount: -3,
        }
    }

    /// TLA row 14: ambiguous relationship with one candidate => unresolved
    /// ambiguous; incomplete scope evidence is not consulted for a winner.
    pub open spec fn row_ambiguous() -> AttributionInput {
        AttributionInput {
            identity_valid: true,
            usage_account_present: true,
            coverage_complete: true,
            service_mapped: true,
            candidates: 1,
            relationship_ambiguous: true,
            scope_complete: false,
            references_complete: false,
            absence_proven: false,
            usage_end: 10,
            inventory_finished_at: 12,
            report_as_of: 14,
            max_age_ms: 3,
            amount: 7,
        }
    }

    fn happy_line_matches_and_conserves()
        ensures
            classify_attribution(row_happy()) == Resolution::Matched,
            matched_total(row_happy()) == 11,
            unresolved_total(row_happy()) == 0,
    {}

    fn adverse_line_stays_unresolved_in_total()
        ensures
            classify_attribution(row_no_match()) == Resolution::Unresolved(ResolutionReason::NoResourceMatch),
            matched_total(row_no_match()) + unresolved_total(row_no_match()) == -3,
            unresolved_total(row_no_match()) == -3,
    {}

    fn boundary_line_is_ambiguous_without_winner()
        ensures
            classify_attribution(row_ambiguous()) == Resolution::Unresolved(ResolutionReason::AmbiguousRelationship),
            unresolved_total(row_ambiguous()) == 7,
    {}

    fn main() {}
}