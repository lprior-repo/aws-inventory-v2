use super::{Binding, ExecutionBranch, OperationOverlay};

pub(crate) fn branches(plan: &OperationOverlay) -> impl Iterator<Item = Option<&ExecutionBranch>> {
    plan.branches
        .iter()
        .map(Some)
        .chain(std::iter::once(None).filter(|_| plan.branches.is_empty()))
}

pub(crate) fn stage_bindings<'a>(
    plan: &'a OperationOverlay,
    branch: Option<&'a ExecutionBranch>,
) -> impl Iterator<Item = &'a Binding> {
    plan.bind
        .iter()
        .filter(move |(path, _)| {
            !branch.is_some_and(|item_branch| {
                item_branch.fixed.contains_key(*path) || item_branch.bind.contains_key(*path)
            })
        })
        .map(|(_, binding)| binding)
        .chain(
            branch
                .into_iter()
                .flat_map(|item_branch| item_branch.bind.values()),
        )
}
