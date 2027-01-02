use super::{Binding, CallableOperation, ServiceOverlay, Violation, ViolationRule};
use crate::overlay::OperationOverlay;
use crate::overlay::stage::{branches, stage_bindings};
use std::collections::{BTreeMap, BTreeSet};

type Stage<'a> = (&'a str, Option<&'a str>);

fn plans<'a>(
    overlay: &'a ServiceOverlay,
    callable: &'a [CallableOperation],
) -> BTreeMap<&'a str, &'a OperationOverlay> {
    overlay
        .operations()
        .iter()
        .map(|(name, plan)| (name.as_str(), plan))
        .chain(
            callable
                .iter()
                .map(|handle| (handle.operation(), &handle.plan)),
        )
        .collect()
}
fn source(binding: &Binding) -> &Binding {
    match binding {
        Binding::Transformed {
            binding: matched_binding,
            ..
        } => matched_binding,
        Binding::Context { .. }
        | Binding::FromBranch { .. }
        | Binding::ContextFromBranch { .. }
        | Binding::From { .. }
        | Binding::FromArn { .. }
        | Binding::FromUrl { .. }
        | Binding::FromService { .. }
        | Binding::FromAny(_)
        | Binding::Account
        | Binding::AccountList
        | Binding::Region
        | Binding::RegionList => binding,
    }
}

fn invalid_branch<'a>(
    plans: &BTreeMap<&str, &OperationOverlay>,
    binding: &'a Binding,
) -> Option<&'a str> {
    if let Binding::FromBranch {
        operation: producer,
        branch: next_branch,
        ..
    }
    | Binding::ContextFromBranch {
        operation: producer,
        branch: next_branch,
        ..
    } = source(binding)
        && !plans.get(producer.as_str()).is_some_and(|item_plan| {
            item_plan
                .branches
                .iter()
                .any(|stage| stage.discriminator == *next_branch)
        })
    {
        Some(next_branch)
    } else {
        None
    }
}

pub(super) fn references(
    overlay: &ServiceOverlay,
    callable: &[CallableOperation],
    errors: &mut Vec<Violation>,
) {
    let plans = plans(overlay, callable);
    for (operation, plan) in &plans {
        check_operation_references(overlay, &plans, operation, plan, errors);
    }
}

fn check_operation_references(
    overlay: &ServiceOverlay,
    plans: &BTreeMap<&str, &OperationOverlay>,
    operation: &str,
    plan: &OperationOverlay,
    errors: &mut Vec<Violation>,
) {
    for binding in branches(plan).flat_map(|branch| stage_bindings(plan, branch)) {
        if let Some(next_branch) = invalid_branch(plans, binding) {
            errors.push(super::violation(
                overlay.service(),
                operation,
                "bind.from_branch",
                next_branch,
                ViolationRule::InvalidValue,
            ));
        }
    }
}

pub(super) fn cycles(overlay: &ServiceOverlay, callable: &[CallableOperation]) -> BTreeSet<String> {
    let plans = plans(overlay, callable);
    let mut edges = BTreeMap::<Stage<'_>, Vec<Stage<'_>>>::new();
    for (operation, plan) in &plans {
        collect_edges(&plans, operation, plan, &mut edges);
    }
    let mut cycles = BTreeSet::new();
    for (start, parents) in &edges {
        for parent in parents {
            mark_cycle(&edges, start, parent, &mut cycles);
        }
    }
    cycles
}

fn mark_cycle<'a>(
    edges: &BTreeMap<Stage<'a>, Vec<Stage<'a>>>,
    start: &Stage<'a>,
    parent: &Stage<'a>,
    cycles: &mut BTreeSet<String>,
) {
    if reaches(edges, parent, start) {
        cycles.insert(start.0.to_owned());
        cycles.insert(parent.0.to_owned());
    }
}

fn collect_edges<'a>(
    plans: &BTreeMap<&'a str, &'a OperationOverlay>,
    operation: &'a str,
    plan: &'a OperationOverlay,
    edges: &mut BTreeMap<Stage<'a>, Vec<Stage<'a>>>,
) {
    for branch in branches(plan) {
        let node = (
            operation,
            branch.map(|item_branch| item_branch.discriminator.as_str()),
        );
        let mut parents = Vec::new();
        for binding in stage_bindings(plan, branch) {
            add_parents(plans, binding, &mut parents);
        }
        edges.insert(node, parents);
    }
}
fn add_parents<'a>(
    plans: &BTreeMap<&'a str, &'a OperationOverlay>,
    binding: &'a Binding,
    parents: &mut Vec<Stage<'a>>,
) {
    match source(binding) {
        Binding::FromBranch {
            operation: next_operation,
            branch: next_branch,
            ..
        }
        | Binding::ContextFromBranch {
            operation: next_operation,
            branch: next_branch,
            ..
        } => {
            parents.push((next_operation.as_str(), Some(next_branch.as_str())));
        }
        Binding::FromAny(alternatives) => {
            for alternative in alternatives {
                add(plans, alternative.operation.as_str(), parents);
            }
        }
        Binding::From {
            operation: next_operation,
            ..
        }
        | Binding::FromArn {
            operation: next_operation,
            ..
        }
        | Binding::FromUrl {
            operation: next_operation,
            ..
        }
        | Binding::Context {
            operation: next_operation,
            ..
        } => add(plans, next_operation.as_str(), parents),
        Binding::FromService { .. }
        | Binding::Transformed { .. }
        | Binding::Account
        | Binding::AccountList
        | Binding::Region
        | Binding::RegionList => {}
    }
}

fn add<'a>(
    plans: &BTreeMap<&'a str, &'a OperationOverlay>,
    operation: &'a str,
    parents: &mut Vec<Stage<'a>>,
) {
    if let Some(plan) = plans.get(operation) {
        parents.extend(
            branches(plan)
                .map(|branch| (operation, branch.map(|stage| stage.discriminator.as_str()))),
        );
    }
}
fn reaches<'a>(
    edges: &BTreeMap<Stage<'a>, Vec<Stage<'a>>>,
    start: &Stage<'a>,
    goal: &Stage<'a>,
) -> bool {
    let mut pending = vec![*start];
    let mut seen = BTreeSet::new();
    while let Some(current) = pending.pop() {
        if current == *goal {
            return true;
        }
        if seen.insert(current) {
            pending.extend(edges.get(&current).into_iter().flatten().copied());
        }
    }
    false
}
