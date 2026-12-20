#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/iac/adoption/decision.rs"]
pub mod adoption;

#[cfg(inventory_verus)]
verus! {
    fn exact_match_under_complete_coverage_is_adopted()
        ensures adoption::classify_source_spec(
            adoption::SourceCoverage::Complete,
            adoption::DeclarationMatch::Exact,
        ) == adoption::Adoption::Adopted
    {
        let result = adoption::classify_source(
            adoption::SourceCoverage::Complete,
            adoption::DeclarationMatch::Exact,
        );
        assert(result == adoption::Adoption::Adopted);
    }

    fn no_match_under_failed_coverage_is_unknown()
        ensures adoption::classify_source_spec(
            adoption::SourceCoverage::Failed,
            adoption::DeclarationMatch::None,
        ) == adoption::Adoption::Unknown
    {
        let result = adoption::classify_source(
            adoption::SourceCoverage::Failed,
            adoption::DeclarationMatch::None,
        );
        assert(result == adoption::Adoption::Unknown);
    }

    fn no_match_under_unobserved_coverage_is_unknown()
        ensures adoption::classify_source_spec(
            adoption::SourceCoverage::Unobserved,
            adoption::DeclarationMatch::None,
        ) == adoption::Adoption::Unknown
    {
        let result = adoption::classify_source(
            adoption::SourceCoverage::Unobserved,
            adoption::DeclarationMatch::None,
        );
        assert(result == adoption::Adoption::Unknown);
    }

    fn unverified_match_under_complete_coverage_is_unknown()
        ensures adoption::classify_source_spec(
            adoption::SourceCoverage::Complete,
            adoption::DeclarationMatch::Unverified,
        ) == adoption::Adoption::Unknown
    {
        let result = adoption::classify_source(
            adoption::SourceCoverage::Complete,
            adoption::DeclarationMatch::Unverified,
        );
        assert(result == adoption::Adoption::Unknown);
    }

    fn unmanaged_requires_complete_coverage_and_no_match(
        coverage: adoption::SourceCoverage,
        declaration_match: adoption::DeclarationMatch,
    )
        ensures (adoption::classify_source_spec(coverage, declaration_match)
                == adoption::Adoption::Unmanaged)
            == (coverage == adoption::SourceCoverage::Complete
                && declaration_match == adoption::DeclarationMatch::None)
    {
        let result = adoption::classify_source(coverage, declaration_match);
        assert((result == adoption::Adoption::Unmanaged)
            == (coverage == adoption::SourceCoverage::Complete
                && declaration_match == adoption::DeclarationMatch::None));
    }

    fn adopted_requires_exact_match_and_complete_coverage(
        coverage: adoption::SourceCoverage,
        declaration_match: adoption::DeclarationMatch,
    )
        ensures (adoption::classify_source_spec(coverage, declaration_match)
                == adoption::Adoption::Adopted)
            == (coverage == adoption::SourceCoverage::Complete
                && declaration_match == adoption::DeclarationMatch::Exact)
    {
        let result = adoption::classify_source(coverage, declaration_match);
        assert((result == adoption::Adoption::Adopted)
            == (coverage == adoption::SourceCoverage::Complete
                && declaration_match == adoption::DeclarationMatch::Exact));
    }

    fn reducer_core_has_order_independent_priority(
        exact: bool,
        ambiguous: bool,
        unverified: bool,
    )
        ensures adoption::reduce_declaration_flags_spec(exact, ambiguous, unverified)
            == if ambiguous {
                adoption::DeclarationMatch::Ambiguous
            } else if unverified {
                adoption::DeclarationMatch::Unverified
            } else if exact {
                adoption::DeclarationMatch::Exact
            } else {
                adoption::DeclarationMatch::None
            }
    {
        let result = adoption::reduce_declaration_flags(exact, ambiguous, unverified);
        assert(result == adoption::reduce_declaration_flags_spec(exact, ambiguous, unverified));
        assert((result == adoption::DeclarationMatch::Exact)
            == (exact && !ambiguous && !unverified));
    }

    fn reducer_core_blocks_exact_with_unverified()
        ensures adoption::reduce_declaration_flags_spec(true, false, true)
            == adoption::DeclarationMatch::Unverified
    {
        let result = adoption::reduce_declaration_flags(true, false, true);
        assert(result == adoption::DeclarationMatch::Unverified);
    }

    fn reducer_core_blocks_exact_with_ambiguous()
        ensures adoption::reduce_declaration_flags_spec(true, true, false)
            == adoption::DeclarationMatch::Ambiguous
    {
        let result = adoption::reduce_declaration_flags(true, true, false);
        assert(result == adoption::DeclarationMatch::Ambiguous);
    }
}
