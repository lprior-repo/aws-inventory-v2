#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn unresolved_reference_match_is_conservative(
        wildcard_match: bool,
        canonical_match: bool,
    ) ensures
        super::decision::unresolved_reference_matches_spec(wildcard_match, canonical_match)
            == (wildcard_match || canonical_match),
    {
    }

    proof fn source_scope_requires_complete_applicable_evidence(
        edge_complete: bool,
        applicable: bool,
        scopes_complete: bool,
    ) ensures
        super::decision::source_scope_complete_spec(
            edge_complete,
            applicable,
            scopes_complete,
        ) == (edge_complete && applicable && scopes_complete),
    {
    }

    proof fn edge_revision_action_matches_directional_evidence(
        base_present: bool,
        head_present: bool,
        base_complete: bool,
        head_complete: bool,
        base_unresolved: bool,
        head_unresolved: bool,
    ) ensures
        (super::decision::edge_revision_action_spec(
            base_present, head_present, base_complete, head_complete,
            base_unresolved, head_unresolved,
        ) == super::decision::ADDED)
            == (!base_present && head_present && base_complete && !base_unresolved),
        (super::decision::edge_revision_action_spec(
            base_present, head_present, base_complete, head_complete,
            base_unresolved, head_unresolved,
        ) == super::decision::REMOVED)
            == (base_present && !head_present && head_complete && !head_unresolved),
        (super::decision::edge_revision_action_spec(
            base_present, head_present, base_complete, head_complete,
            base_unresolved, head_unresolved,
        ) == super::decision::UNCERTAIN_REMOVAL)
            == (base_present && !head_present && (head_unresolved || !head_complete)),
    {
    }

    proof fn confirmed_removal_has_complete_resolved_revision(
        base_present: bool,
        head_present: bool,
        base_complete: bool,
        head_complete: bool,
        base_unresolved: bool,
        head_unresolved: bool,
    ) ensures
        super::decision::edge_revision_action_spec(
            base_present, head_present, base_complete, head_complete,
            base_unresolved, head_unresolved,
        ) == super::decision::REMOVED
        ==> base_present && !head_present && head_complete && !head_unresolved,
    {
    }

    proof fn unresolved_or_partial_cannot_confirm_removal(
        base_present: bool,
        head_present: bool,
        base_complete: bool,
        head_complete: bool,
        base_unresolved: bool,
        head_unresolved: bool,
    ) ensures
        (head_unresolved || !head_complete)
        ==> super::decision::edge_revision_action_spec(
            base_present, head_present, base_complete, head_complete,
            base_unresolved, head_unresolved,
        ) != super::decision::REMOVED,
    {
    }
}
