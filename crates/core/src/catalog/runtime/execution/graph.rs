use super::adjacency::{Adjacency, push};
use super::dependency::{dependency, producers};
use super::stages::Stages;
use super::{BindingSource, ExecutionIndexError, ExecutionIndexLimits, RuntimeCatalog, StageId};

pub(super) struct Graph {
    pub parents: Adjacency<StageId>,
    pub children: Adjacency<StageId>,
    pub topology: Vec<StageId>,
    pub depths: Vec<u16>,
}

impl Graph {
    pub(super) fn build(
        catalog: &RuntimeCatalog<'_>,
        stages: &Stages<'_>,
        limits: ExecutionIndexLimits,
    ) -> Result<Self, ExecutionIndexError> {
        let mut edges = Vec::new();
        for (position, stage) in stages.items.iter().enumerate() {
            let plan = stage
                .plan
                .index()
                .and_then(|index| catalog.plans().get(index))
                .ok_or(ExecutionIndexError::Inconsistent)?;
            let mut add = |parent| {
                push(
                    &mut edges,
                    (position, parent),
                    limits.max_dependency_edges,
                    "dependency edges",
                )
            };
            for binding in plan.effective_bindings(stage.branch) {
                for_each_parent(catalog, stages, &binding.source, &mut add)?;
            }
        }
        Self::from_edges(stages.items.len(), edges)
    }

    pub(super) fn from_edges(
        count: usize,
        edges: Vec<(usize, StageId)>,
    ) -> Result<Self, ExecutionIndexError> {
        let parents = Adjacency::from_rows(count, edges)?;
        let children = reverse(count, &parents)?;
        let (topology, depths) = ordered(count, &parents, &children)?;
        Ok(Self {
            parents,
            children,
            topology,
            depths,
        })
    }

    pub(super) fn descendant_count(&self, stage: StageId) -> usize {
        let count = self.depths.len();
        let Some(start) = stage.index().filter(|index| *index < count) else {
            return 0;
        };
        let mut visited = vec![false; count];
        let Some(flag) = visited.get_mut(start) else {
            return 0;
        };
        *flag = true;
        let mut stack = vec![start];
        let mut found = 0usize;
        while let Some(current) = stack.pop() {
            for index in self
                .children
                .get(Some(current))
                .iter()
                .filter_map(|child| visit(child.index()?, &mut visited))
            {
                found = found.saturating_add(1);
                stack.push(index);
            }
        }
        found
    }
}

fn visit(index: usize, visited: &mut [bool]) -> Option<usize> {
    let flag = visited.get_mut(index)?;
    if *flag {
        return None;
    }
    *flag = true;
    Some(index)
}

fn for_each_parent(
    catalog: &RuntimeCatalog<'_>,
    stages: &Stages<'_>,
    source: &BindingSource,
    mut add: impl FnMut(StageId) -> Result<(), ExecutionIndexError>,
) -> Result<(), ExecutionIndexError> {
    for producer in producers(&dependency(source)?) {
        let resolved_plan = Stages::resolve(catalog, producer)?;
        for parent in stages.for_plan(resolved_plan).iter().filter(|parent| {
            producer.branch.is_none_or(|branch| {
                parent
                    .branch
                    .is_some_and(|item_stage| item_stage.discriminator == branch)
            })
        }) {
            add(parent.id)?;
        }
        if producer.branch.is_some() && stages.find(resolved_plan, producer.branch).is_none() {
            return Err(ExecutionIndexError::MissingProducer);
        }
    }
    Ok(())
}

fn reverse(
    count: usize,
    parents: &Adjacency<StageId>,
) -> Result<Adjacency<StageId>, ExecutionIndexError> {
    let mut edges = Vec::new();
    edges.try_reserve_exact(parents.len())?;
    for child in 0..count {
        for parent in parents.get(Some(child)) {
            let inner_parent = parent
                .index()
                .filter(|item_parent| *item_parent < count)
                .ok_or(ExecutionIndexError::Inconsistent)?;
            edges.push((inner_parent, StageId::new(child)?));
        }
    }
    Adjacency::from_rows(count, edges)
}

fn ordered(
    count: usize,
    parents: &Adjacency<StageId>,
    children: &Adjacency<StageId>,
) -> Result<(Vec<StageId>, Vec<u16>), ExecutionIndexError> {
    let mut remaining = Vec::new();
    remaining.try_reserve_exact(count)?;
    let mut depths = Vec::new();
    depths.try_reserve_exact(count)?;
    depths.resize(count, 0);
    let mut ready = Vec::new();
    ready.try_reserve_exact(count)?;
    for index in 0..count {
        let dependencies = parents.get(Some(index)).len();
        remaining.push(dependencies);
        if dependencies == 0 {
            ready.push(StageId::new(index)?);
        }
    }
    for position in 0..count {
        let id = ready
            .get(position)
            .copied()
            .ok_or(ExecutionIndexError::Cycle)?;
        let parent = id.index().ok_or(ExecutionIndexError::Inconsistent)?;
        let depth = *depths
            .get(parent)
            .ok_or(ExecutionIndexError::Inconsistent)?;
        for child in children.get(Some(parent)) {
            advance(*child, depth, &mut remaining, &mut depths, &mut ready)?;
        }
    }
    Ok((ready, depths))
}

fn advance(
    child: StageId,
    parent_depth: u16,
    remaining: &mut [usize],
    depths: &mut [u16],
    ready: &mut Vec<StageId>,
) -> Result<(), ExecutionIndexError> {
    let index = child.index().ok_or(ExecutionIndexError::Inconsistent)?;
    let pending = remaining
        .get_mut(index)
        .ok_or(ExecutionIndexError::Inconsistent)?;
    *pending = pending
        .checked_sub(1)
        .ok_or(ExecutionIndexError::Inconsistent)?;
    let depth = depths
        .get_mut(index)
        .ok_or(ExecutionIndexError::Inconsistent)?;
    *depth = (*depth).max(
        parent_depth
            .checked_add(1)
            .ok_or(ExecutionIndexError::Depth)?,
    );
    if *pending == 0 {
        ready.push(child);
    }
    Ok(())
}
