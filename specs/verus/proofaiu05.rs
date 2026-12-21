#[path = "../../crates/assessment/src/ownership/u05/decision.rs"]
mod production_u05_decision;

use vstd::prelude::*;

verus! {
    fn shared_direct_owner_is_counted_as_known() -> (out: u8)
        ensures out == 0u8,
    {
        production_u05_decision::coverage_class_code(0, true)
    }

    fn service_owner_directory_is_grouped_as_inferred() -> (out: u8)
        ensures out == 1u8,
    {
        production_u05_decision::coverage_class_code(0, false)
    }

    fn tag_read_failed_is_unavailable_not_unmapped() -> (out: u8)
        ensures out == 4u8,
    {
        production_u05_decision::coverage_class_code(2, false)
    }

    fn conflicting_owner_evidence_is_not_success() -> (out: u8)
        ensures out == 2u8,
    {
        production_u05_decision::coverage_class_code(3, false)
    }

    fn shared_account_without_opt_in_is_not_assigned() -> (out: u8)
        ensures out == 5u8,
    {
        production_u05_decision::coverage_class_code(4, false)
    }

    fn only_unowned_complete_evidence_is_unmapped() -> (out: u8)
        ensures out == 3u8,
    {
        production_u05_decision::coverage_class_code(1, false)
    }

    fn non_deployed_or_ineligible_asset_is_excluded(eligible: bool, deployed: bool) -> (admitted: bool)
        ensures admitted == (eligible && deployed),
    {
        production_u05_decision::coverage_denominator_admitted(eligible, deployed)
    }

    fn main() {}
}
