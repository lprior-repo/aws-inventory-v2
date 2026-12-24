use super::adjacency::{Adjacency, push};
use super::dependency::{dependency, producers};
use super::stages::Stages;
use super::{ExecutionIndexError, ExecutionIndexLimits, RuntimeCatalog, StageId};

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
            for binding in plan.effective_bindings(stage.branch) {
                for producer in producers(dependency(&binding.source)?) {
                    let plan = stages.resolve(catalog, producer)?;
                    for parent in stages.for_plan(plan).iter().filter(|parent| {
                        producer.branch.is_none_or(|branch| {
                            parent
                                .branch
                                .is_some_and(|stage| stage.discriminator == branch)
                        })
                    }) {
                        push(
                            &mut edges,
                            (position, parent.id),
                            limits.max_dependency_edges,
                            "dependency edges",
                        )?;
                    }
                    if producer.branch.is_some() && stages.find(plan, producer.branch).is_none() {
                        return Err(ExecutionIndexError::MissingProducer);
                    }
                }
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

    /// Distinct reachable descendants of `stage`, counted once per node even
    /// when several parents share a descendant (diamond dependencies).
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
            for child in self.children.get(Some(current)) {
                let Some(index) = child.index().filter(|index| *index < count) else {
                    continue;
                };
                let Some(flag) = visited.get_mut(index) else {
                    continue;
                };
                if *flag {
                    continue;
                }
                *flag = true;
                found = found.saturating_add(1);
                stack.push(index);
            }
        }
        found
    }
}

fn reverse(
    count: usize,
    parents: &Adjacency<StageId>,
) -> Result<Adjacency<StageId>, ExecutionIndexError> {
    let mut edges = Vec::new();
    edges.try_reserve_exact(parents.len())?;
    for child in 0..count {
        for parent in parents.get(Some(child)) {
            let parent = parent
                .index()
                .filter(|parent| *parent < count)
                .ok_or(ExecutionIndexError::Inconsistent)?;
            edges.push((parent, StageId::new(child)?));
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
