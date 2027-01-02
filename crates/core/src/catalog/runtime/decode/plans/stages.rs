use super::{BindingSource, CallablePlan, RuntimeCatalogError};
use crate::catalog::runtime::ExecutionBranch;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

type StageKey<'a> = (&'a str, &'a str, Option<&'a str>);
struct Node<'p, 'catalog> {
    plan: &'p CallablePlan<'catalog>,
    branch: Option<&'p ExecutionBranch>,
}

pub(super) fn depths(plans: &[CallablePlan<'_>]) -> Result<Vec<u16>, RuntimeCatalogError> {
    let mut nodes = Vec::new();
    let mut keys = BTreeMap::new();
    for plan in plans {
        add_nodes(&mut nodes, &mut keys, plan)?;
    }
    let mut parents_by_node = Vec::new();
    parents_by_node
        .try_reserve_exact(nodes.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for node in &nodes {
        let mut parents = BTreeSet::new();
        for binding in node.plan.effective_bindings(node.branch) {
            add_parents(&keys, &binding.source, &mut parents)?;
        }
        parents_by_node.push(parents.into_iter().collect());
    }
    let node_depths = longest_path_depths(&parents_by_node)?;
    let mut result = Vec::new();
    result
        .try_reserve(plans.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for plan in plans {
        let mut maximum = 0;
        for branch in plan.execution_scopes() {
            maximum = maximum.max(node_depth(
                &keys,
                &node_depths,
                plan.service_name(),
                plan.operation_name(),
                branch.map(|stage| stage.discriminator.as_str()),
            )?);
        }
        result.push(maximum);
    }
    Ok(result)
}

fn node_depth(
    keys: &BTreeMap<StageKey<'_>, usize>,
    node_depths: &[u16],
    service: &str,
    operation: &str,
    discriminator: Option<&str>,
) -> Result<u16, RuntimeCatalogError> {
    let key = (service, operation, discriminator);
    let index = keys.get(&key).ok_or(RuntimeCatalogError::Capability)?;
    let depth = node_depths
        .get(*index)
        .ok_or(RuntimeCatalogError::Capability)?;
    Ok(*depth)
}

fn add_nodes<'a>(
    nodes: &mut Vec<Node<'_, 'a>>,
    keys: &mut BTreeMap<StageKey<'a>, usize>,
    plan: &'a CallablePlan<'a>,
) -> Result<(), RuntimeCatalogError> {
    for branch in plan.execution_scopes() {
        let key = (
            plan.service_name(),
            plan.operation_name(),
            branch.map(|stage| stage.discriminator.as_str()),
        );
        if keys.insert(key, nodes.len()).is_some() {
            return Err(RuntimeCatalogError::Capability);
        }
        nodes.push(Node { plan, branch });
    }
    Ok(())
}

fn longest_path_depths(parents: &[Vec<usize>]) -> Result<Vec<u16>, RuntimeCatalogError> {
    let count = parents.len();
    let StageGraph {
        mut indegrees,
        offsets,
        children,
    } = stage_graph(parents)?;
    let mut depths = vec![None; count];
    let mut queue = VecDeque::new();
    queue
        .try_reserve(count)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for (index, indegree) in indegrees.iter().enumerate() {
        if *indegree == 0 {
            *depths.get_mut(index).ok_or(RuntimeCatalogError::Bounds)? = Some(0_u16);
            queue.push_back(index);
        }
    }
    let mut processed = 0_usize;
    while let Some(parent) = queue.pop_front() {
        processed = processed
            .checked_add(1)
            .ok_or(RuntimeCatalogError::Bounds)?;
        let parent_depth = depths
            .get(parent)
            .and_then(|depth| *depth)
            .ok_or(RuntimeCatalogError::Bounds)?;
        let start = *offsets.get(parent).ok_or(RuntimeCatalogError::Bounds)?;
        let end = *offsets
            .get(parent.checked_add(1).ok_or(RuntimeCatalogError::Bounds)?)
            .ok_or(RuntimeCatalogError::Bounds)?;
        for child in children
            .get(start..end)
            .ok_or(RuntimeCatalogError::Bounds)?
        {
            let candidate = parent_depth
                .checked_add(1)
                .ok_or(RuntimeCatalogError::Bounds)?;
            let depth = depths.get_mut(*child).ok_or(RuntimeCatalogError::Bounds)?;
            *depth = Some(depth.map_or(candidate, |current| current.max(candidate)));
            let indegree = indegrees
                .get_mut(*child)
                .ok_or(RuntimeCatalogError::Bounds)?;
            *indegree = indegree.checked_sub(1).ok_or(RuntimeCatalogError::Bounds)?;
            if *indegree == 0 {
                queue.push_back(*child);
            }
        }
    }
    if processed != count {
        return Err(RuntimeCatalogError::Capability);
    }
    depths
        .into_iter()
        .map(|depth| depth.ok_or(RuntimeCatalogError::Capability))
        .collect()
}

struct StageGraph {
    indegrees: Vec<usize>,
    offsets: Vec<usize>,
    children: Vec<usize>,
}

fn stage_graph(parents: &[Vec<usize>]) -> Result<StageGraph, RuntimeCatalogError> {
    let count = parents.len();
    let offsets_len = count.checked_add(1).ok_or(RuntimeCatalogError::Bounds)?;
    let mut child_counts = zeroed(count)?;
    let mut indegrees = Vec::new();
    indegrees
        .try_reserve_exact(count)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    let mut edge_count = 0_usize;
    for row in parents {
        indegrees.push(row.len());
        edge_count = edge_count
            .checked_add(row.len())
            .ok_or(RuntimeCatalogError::Bounds)?;
        for parent in row {
            let total = child_counts
                .get_mut(*parent)
                .ok_or(RuntimeCatalogError::Bounds)?;
            *total = total.checked_add(1).ok_or(RuntimeCatalogError::Bounds)?;
        }
    }

    let mut offsets = Vec::new();
    offsets
        .try_reserve_exact(offsets_len)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    offsets.push(0_usize);
    for child_count in child_counts {
        let next = offsets
            .last()
            .copied()
            .ok_or(RuntimeCatalogError::Bounds)?
            .checked_add(child_count)
            .ok_or(RuntimeCatalogError::Bounds)?;
        offsets.push(next);
    }
    if offsets.last().copied() != Some(edge_count) {
        return Err(RuntimeCatalogError::Bounds);
    }

    let children = index_children(parents, &offsets, edge_count)?;
    Ok(StageGraph {
        indegrees,
        offsets,
        children,
    })
}

fn index_children(
    parents: &[Vec<usize>],
    offsets: &[usize],
    edge_count: usize,
) -> Result<Vec<usize>, RuntimeCatalogError> {
    let count = parents.len();
    let mut children = zeroed(edge_count)?;
    let mut cursors = Vec::new();
    cursors
        .try_reserve_exact(count)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    cursors.extend_from_slice(offsets.get(..count).ok_or(RuntimeCatalogError::Bounds)?);
    for (child, row) in parents.iter().enumerate() {
        for parent in row {
            let cursor = cursors
                .get_mut(*parent)
                .ok_or(RuntimeCatalogError::Bounds)?;
            *children
                .get_mut(*cursor)
                .ok_or(RuntimeCatalogError::Bounds)? = child;
            *cursor = (*cursor)
                .checked_add(1)
                .ok_or(RuntimeCatalogError::Bounds)?;
        }
    }
    Ok(children)
}

fn zeroed(count: usize) -> Result<Vec<usize>, RuntimeCatalogError> {
    let mut values = Vec::new();
    values
        .try_reserve_exact(count)
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    values.resize(count, 0);
    Ok(values)
}

fn add_parents(
    keys: &BTreeMap<StageKey<'_>, usize>,
    source: &BindingSource,
    parents: &mut BTreeSet<usize>,
) -> Result<(), RuntimeCatalogError> {
    let inner_source = super::context::base(source);
    if let BindingSource::ContextFromBranch {
        service,
        operation,
        branch,
        ..
    } = inner_source
    {
        let index = keys
            .get(&(service.as_ref(), operation.as_ref(), Some(branch.as_ref())))
            .ok_or(RuntimeCatalogError::Capability)?;
        parents.insert(*index);
        return Ok(());
    }
    for (service, operation) in super::context::producers(inner_source) {
        add_producers(keys, parents, service, operation)?;
    }
    Ok(())
}

fn add_producers(
    keys: &BTreeMap<StageKey<'_>, usize>,
    parents: &mut BTreeSet<usize>,
    service: &str,
    operation: &str,
) -> Result<(), RuntimeCatalogError> {
    let mut found = false;
    for ((candidate_service, candidate_operation, _), index) in
        keys.range((service, operation, None)..)
    {
        if *candidate_service != service || *candidate_operation != operation {
            break;
        }
        found = true;
        parents.insert(*index);
    }
    if found {
        return Ok(());
    }
    Err(RuntimeCatalogError::Capability)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longest_path_depths_handles_chains_joins_duplicates_and_unknown_parents() {
        let parents = vec![vec![], vec![0], vec![0], vec![1, 2], vec![3, 3]];
        assert_eq!(longest_path_depths(&parents).unwrap(), [0, 1, 1, 2, 3]);
        assert!(matches!(
            longest_path_depths(&[vec![1], vec![0]]),
            Err(RuntimeCatalogError::Capability)
        ));
        assert!(matches!(
            longest_path_depths(&[vec![2]]),
            Err(RuntimeCatalogError::Bounds)
        ));
    }
}
