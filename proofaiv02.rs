use vstd::prelude::*;

verus! {

mod maps { pub mod graph { pub const MAX_GRAPH_EDGES: usize = 4_000;  }  }

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/maps/organization/decision.rs"]
mod organization_decision;

#[cfg(inventory_verus)]
#[path = "crates/assessment/src/maps/aggregation/decision.rs"]
mod aggregation_decision;

fn assignment(evidence_resolves_to_organization: bool, conflict: bool) -> (assigned: bool)
    ensures
        assigned == organization_decision::owner_assignment_admitted_spec(
            evidence_resolves_to_organization,
            conflict,
        ),
{
    organization_decision::owner_assignment_admitted(evidence_resolves_to_organization, conflict)
}

pub open spec fn two_accounts_once_spec(first_owner: bool, second_owner: bool) -> bool {
    organization_decision::owner_assignment_admitted_spec(first_owner, false)
        && organization_decision::owner_assignment_admitted_spec(second_owner, false)
}

pub open spec fn unresolved_owner_visible_spec(resolved: bool) -> bool {
    !organization_decision::owner_assignment_admitted_spec(resolved, false)
}

fn two_accounts_two_organizations(first_owner: bool, second_owner: bool) -> (once_each: bool)
    ensures
        once_each == two_accounts_once_spec(first_owner, second_owner),
{
    let first = assignment(first_owner, false);
    let second = assignment(second_owner, false);
    first && second
}

fn unresolved_owner_remains_visible(resolved: bool) -> (visible_unassigned: bool)
    ensures
        visible_unassigned == unresolved_owner_visible_spec(resolved),
{
    !assignment(resolved, false)
}

pub open spec fn grouped_projection_conserves_members_spec(
    scope_start: usize,
    scope_end: usize,
    threshold: usize,
) -> bool
    recommends
        scope_start < scope_end && threshold > 0,
{
    aggregate_partition_conserves_members_spec(
        scope_start,
        scope_end,
        threshold,
        aggregation_decision::projection_step_spec_witness(scope_start, scope_end, threshold),
    )
}

pub open spec fn aggregate_partition_conserves_members_spec(
    scope_start: usize,
    scope_end: usize,
    threshold: usize,
    step: aggregation_decision::ProjectionStep,
) -> bool {
    &&& aggregation_decision::production_projection_step_spec(
        scope_start,
        scope_end,
        threshold,
        0,
        false,
    ) == Some(step)
    &&& aggregation_decision::production_partition_from_step_spec(step, threshold)
    &&& step.source_start == scope_start
    &&& if step.aggregate {
        step.source_end == scope_end
    } else {
        (step.source_end as int) - (step.source_start as int) == 1
    }
}

fn grouped_projection_conserves_members(
    scope_start: usize,
    scope_end: usize,
    threshold: usize,
) -> (conserved: bool)
    requires
        scope_start < scope_end && threshold > 0,
    ensures
        conserved,
{
    let step = aggregation_decision::production_projection_step(
        scope_start,
        scope_end,
        threshold,
        0,
        false,
    );
    let Some(step) = step else {
        assert(false);
        return false;
    };
    let conserved = aggregation_decision::production_partition_conserves_members(step, threshold);
    assert(conserved);
    assert(step == aggregation_decision::projection_step_spec_witness(
        scope_start,
        scope_end,
        threshold,
    ));
    assert(aggregation_decision::production_projection_step_spec(
        scope_start,
        scope_end,
        threshold,
        0,
        false,
    ) == Some(step));
    assert(aggregation_decision::production_partition_from_step_spec(step, threshold));
    if step.aggregate {
        assert(step.source_end == scope_end);
    } else {
        assert(step.source_end == scope_start + 1);
    }
    assert(aggregate_partition_conserves_members_spec(scope_start, scope_end, threshold, step));
    assert(grouped_projection_conserves_members_spec(scope_start, scope_end, threshold));
    conserved
}

proof fn two_resolved_accounts_are_assigned_once()
    ensures
        two_accounts_once_spec(true, true),
{
    assert(organization_decision::owner_assignment_admitted_spec(true, false));
    assert(two_accounts_once_spec(true, true));
}

proof fn unresolved_owner_is_unassigned_not_omitted()
    ensures
        unresolved_owner_visible_spec(false),
{
    assert(!organization_decision::owner_assignment_admitted_spec(false, false));
    assert(unresolved_owner_visible_spec(false));
}

proof fn grouped_projection_conserves_members_at_threshold_boundary()
    ensures
        grouped_projection_conserves_members_spec(0, 320, 320),
{
    assert(grouped_projection_conserves_members_spec(0, 320, 320));
}

fn main() {
    let conserved = grouped_projection_conserves_members(0, 320, 320);
    assert(conserved == grouped_projection_conserves_members_spec(0, 320, 320));
}

} // verus!
