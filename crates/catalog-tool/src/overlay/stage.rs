use super::{Binding, ExecutionBranch, OperationOverlay};

pub(super) fn branches(plan: &OperationOverlay) -> impl Iterator<Item = Option<&ExecutionBranch>> {
    plan.branches
        .iter()
        .map(Some)
        .chain(std::iter::once(None).filter(|_| plan.branches.is_empty()))
}

pub(super) fn stage_bindings<'a>(
    plan: &'a OperationOverlay,
    branch: Option<&'a ExecutionBranch>,
) -> impl Iterator<Item = &'a Binding> {
    plan.bind
        .iter()
        .filter(move |(path, _)| {
            !branch.is_some_and(|branch| {
                branch.fixed.contains_key(*path) || branch.bind.contains_key(*path)
            })
        })
        .map(|(_, binding)| binding)
        .chain(branch.into_iter().flat_map(|branch| branch.bind.values()))
}
