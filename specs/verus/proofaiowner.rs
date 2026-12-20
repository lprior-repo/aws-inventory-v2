#[path = "../../crates/assessment/src/ownership/owner/decision.rs"]
mod production_owner_decision;

use vstd::prelude::*;

verus! {

fn proof_higher_precedence_override_wins(
    override_rank: u8,
    tag_rank: u8,
    complete: bool,
    conflict: bool,
) -> (out: u8)
    requires
        override_rank < tag_rank,
    ensures
        out == 0,
{
    production_owner_decision::candidate_selection_code(
        true,
        override_rank,
        true,
        tag_rank,
        complete,
        conflict,
    )
}

fn proof_candidate_relation_preserves_precedence_and_conflicts(
    selected_rank: u8,
    candidate_rank: u8,
    same_owner: bool,
) -> (out: u8)
    ensures
        out == if candidate_rank > selected_rank {
            0u8
        } else if same_owner {
            1u8
        } else {
            2u8
        },
{
    production_owner_decision::candidate_relation_code(selected_rank, candidate_rank, same_owner)
}

fn proof_failed_tag_read_blocks_tag_selection(
    override_rank: u8,
    tag_rank: u8,
    conflict: bool,
) -> (out: u8)
    requires
        !conflict,
    ensures
        out == 4,
{
    production_owner_decision::candidate_selection_code(
        false,
        override_rank,
        true,
        tag_rank,
        false,
        conflict,
    )
}

fn proof_failed_read_without_owner_is_neither_assigned_nor_negative(
    has_conflict: bool,
    assignment_permitted: bool,
) -> (out: u8)
    ensures
        out != 0 && out != 1,
{
    production_owner_decision::operational_owner_status_code(
        false,
        false,
        has_conflict,
        assignment_permitted,
    )
}

fn proof_early_adverse_vs_complete_no_match_routing(complete: bool) -> (out: u8)
    ensures
        out == if complete {
            1u8
        } else {
            2u8
        },
{
    production_owner_decision::owner_resolution_code(false, complete, false)
}

fn proof_failed_vs_complete_no_match_routing(complete: bool, assignment_permitted: bool) -> (out:
    u8)
    ensures
        out == if !assignment_permitted {
            4u8
        } else if complete {
            1u8
        } else {
            2u8
        },
{
    production_owner_decision::operational_owner_status_code(
        false,
        complete,
        false,
        assignment_permitted,
    )
}

fn proof_only_assigned_status_exposes_owner(status: u8) -> (admitted: bool)
    ensures
        admitted == (status == 0u8),
{
    production_owner_decision::owner_exposure_admitted(status)
}

fn main() {
}

} // verus!
