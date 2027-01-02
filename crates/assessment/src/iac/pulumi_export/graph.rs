use super::{MAX_JSON_NODES, ParsedResource, PulumiError};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Copy, Default)]
#[cfg_attr(inventory_verus, verus_verify)]
struct ReferenceNode {
    parent: Option<usize>,
    provider: Option<usize>,
    dependency_start: usize,
    dependency_end: usize,
    incoming_or_rank: usize,
}

impl ReferenceNode {
    fn fixed_targets(self) -> impl Iterator<Item = usize> {
        self.parent.into_iter().chain(self.provider)
    }

    fn targets(
        self,
        dependencies: Option<&[usize]>,
    ) -> Result<impl Iterator<Item = usize> + '_, PulumiError> {
        let inner_dependencies = match dependencies {
            Some(targets) => targets
                .get(self.dependency_start..self.dependency_end)
                .ok_or(PulumiError::InvalidResource)?,
            None => &[],
        };
        Ok(self
            .fixed_targets()
            .chain(inner_dependencies.iter().copied()))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
pub(super) struct ReferenceGraph {
    nodes: Vec<ReferenceNode>,
    dependencies: Vec<usize>,
    has_bound_provider: bool,
    fixed_cycle: bool,
}

pub(super) struct RecordedTargets {
    pub(super) parent: Option<usize>,
    pub(super) provider: Option<usize>,
    pub(super) dependency_start: usize,
}

impl ReferenceGraph {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(graph => ensures graph.empty_model(),))]
    pub(super) fn new() -> Self {
        Self {
            nodes: Vec::new(),
            dependencies: Vec::new(),
            has_bound_provider: false,
            fixed_cycle: false,
        }
    }

    pub(super) fn dependency_count(&self) -> usize {
        self.dependencies.len()
    }

    pub(super) fn record_dependency(&mut self, target: usize) -> Result<(), PulumiError> {
        if self.dependencies.len() >= MAX_JSON_NODES {
            return Err(PulumiError::ExportTooComplex);
        }
        self.dependencies
            .try_reserve(1)
            .map_err(|_| PulumiError::ExportTooComplex)?;
        self.dependencies.push(target);
        Ok(())
    }

    pub(super) fn record(
        &mut self,
        row_count: usize,
        source: usize,
        targets: &RecordedTargets,
    ) -> Result<(), PulumiError> {
        let dependency_end = self.dependencies.len();
        if targets.parent.is_none()
            && targets.provider.is_none()
            && targets.dependency_start == dependency_end
        {
            return Ok(());
        }
        if self.nodes.is_empty() {
            self.nodes
                .try_reserve_exact(row_count)
                .map_err(|_| PulumiError::ExportTooComplex)?;
            self.nodes.resize(row_count, ReferenceNode::default());
        }
        let node = self
            .nodes
            .get_mut(source)
            .ok_or(PulumiError::InvalidResource)?;
        node.parent = targets.parent;
        node.provider = targets.provider;
        node.dependency_start = targets.dependency_start;
        node.dependency_end = dependency_end;
        for target in node.targets(Some(&self.dependencies))? {
            Self::increment_incoming(&mut self.nodes, target)?;
        }
        self.has_bound_provider |= targets.provider.is_some();
        Ok(())
    }

    fn increment_incoming(nodes: &mut [ReferenceNode], target: usize) -> Result<(), PulumiError> {
        let node = nodes.get_mut(target).ok_or(PulumiError::InvalidResource)?;
        node.incoming_or_rank = node
            .incoming_or_rank
            .checked_add(1)
            .ok_or(PulumiError::ExportTooComplex)?;
        Ok(())
    }

    pub(super) fn prepare(mut self, mut ready: Vec<usize>) -> Result<Self, PulumiError> {
        if self.nodes.is_empty() {
            return Ok(self);
        }
        ready
            .try_reserve_exact(self.nodes.len())
            .map_err(|_| PulumiError::ExportTooComplex)?;
        let has_dependencies = !self.dependencies.is_empty();
        let ranked = self.assign_ranks(&mut ready, has_dependencies)?;
        if !ranked && self.has_bound_provider {
            if has_dependencies {
                self.reset_fixed_incoming()?;
                let fixed_acyclic = self.assign_ranks(&mut ready, false)?;
                self.fixed_cycle = !fixed_acyclic;
            } else {
                self.fixed_cycle = true;
            }
        }
        Ok(self)
    }

    fn assign_ranks(
        &mut self,
        ready: &mut Vec<usize>,
        include_dependencies: bool,
    ) -> Result<bool, PulumiError> {
        let dependencies = include_dependencies.then_some(self.dependencies.as_slice());
        ready.extend(
            self.nodes
                .iter()
                .enumerate()
                .filter_map(|(index, node)| (node.incoming_or_rank == 0).then_some(index)),
        );
        let mut rank = 0_usize;
        let row_count = self.nodes.len();
        while rank < row_count {
            let Some(source) = ready.pop() else {
                return Ok(false);
            };
            let node = self
                .nodes
                .get_mut(source)
                .ok_or(PulumiError::InvalidResource)?;
            let targets = node.targets(dependencies)?;
            node.incoming_or_rank = rank;
            rank = rank.saturating_add(1);
            for target in targets {
                Self::decrement_incoming(&mut self.nodes, ready, target)?;
            }
        }
        Ok(true)
    }

    fn decrement_incoming(
        nodes: &mut [ReferenceNode],
        ready: &mut Vec<usize>,
        target: usize,
    ) -> Result<(), PulumiError> {
        let next_node = nodes.get_mut(target).ok_or(PulumiError::InvalidResource)?;
        next_node.incoming_or_rank = next_node
            .incoming_or_rank
            .checked_sub(1)
            .ok_or(PulumiError::InvalidResource)?;
        if next_node.incoming_or_rank == 0 {
            ready.push(target);
        }
        Ok(())
    }

    fn reset_fixed_incoming(&mut self) -> Result<(), PulumiError> {
        for node in &mut self.nodes {
            node.incoming_or_rank = 0;
        }
        for source in 0..self.nodes.len() {
            let node = self.nodes.get(source).ok_or(PulumiError::InvalidResource)?;
            for target in node.fixed_targets() {
                Self::increment_incoming(&mut self.nodes, target)?;
            }
        }
        Ok(())
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == if self.admitted(rows@) { Ok(()) } else { Err(self.rejection()) },
        (!self.local_edges_resolve(rows@) || !self.acyclic())
            ==> result == Err(self.rejection()),
        result is Ok ==> self.acyclic() && self.local_edges_resolve(rows@),
    ))]
    pub(super) fn certify(&self, rows: &[ParsedResource<'_>]) -> Result<(), PulumiError> {
        if self.nodes.is_empty() {
            if self.dependencies.is_empty() {
                #[cfg(inventory_verus)]
                proof! {
                    self.empty_model_is_admitted(rows@);
                    self.admitted_edges_resolve(rows@);
                    self.admitted_is_acyclic(rows@);
                }
                return Ok(());
            }
            return Err(self.rejection_error());
        }
        if self.nodes.len() != rows.len() {
            return Err(self.rejection_error());
        }
        let mut source = 0_usize;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant source <= self.nodes@.len() == rows@.len(),
                forall |i:int| 0 <= i < source ==> #[trigger] source_admitted(
                    self.nodes@, self.dependencies@, rows@, i),
            decreases self.nodes@.len() - source as int,
        ))]
        while source < self.nodes.len() {
            if self.certify_source(rows, source).is_err() {
                #[cfg(inventory_verus)]
                proof! {
                    assert(!source_admitted(self.nodes@, self.dependencies@, rows@, source as int));
                    assert(!self.admitted(rows@));
                }
                return Err(self.rejection_error());
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(source_admitted(self.nodes@, self.dependencies@, rows@, source as int));
            }
            source = source.saturating_add(1);
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(self.admitted(rows@));
            self.admitted_edges_resolve(rows@);
            self.admitted_is_acyclic(rows@);
        }
        Ok(())
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(error => ensures error == self.rejection(),))]
    fn rejection_error(&self) -> PulumiError {
        if self.fixed_cycle {
            PulumiError::InvalidProvider
        } else {
            PulumiError::InvalidResource
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires source < self.nodes@.len() == rows@.len(),
        ensures result == if source_admitted(self.nodes@, self.dependencies@, rows@, source as int) {
            Ok(())
        } else {
            Err(PulumiError::InvalidResource)
        },
    ))]
    fn certify_source(
        &self,
        rows: &[ParsedResource<'_>],
        source: usize,
    ) -> Result<(), PulumiError> {
        let node = self.nodes.get(source).ok_or(PulumiError::InvalidResource)?;
        let row = rows.get(source).ok_or(PulumiError::InvalidResource)?;
        let mut offset = node.dependency_start;
        let end = node.dependency_end;
        if offset > end || end > self.dependencies.len() {
            return Err(PulumiError::InvalidResource);
        }
        if row.deleting && (node.parent.is_some() || node.provider.is_some() || offset != end) {
            return Err(PulumiError::InvalidResource);
        }
        if let Some(target) = node.parent {
            self.certify_target(rows, node.incoming_or_rank, target)?;
        }
        if let Some(target) = node.provider {
            self.certify_target(rows, node.incoming_or_rank, target)?;
        }
        #[cfg_attr(inventory_verus, verus_spec(
            invariant *node == self.nodes@[source as int], source < rows@.len(),
                source < self.nodes@.len(), *row == rows@[source as int],
                node.dependency_start <= offset <= end <= self.dependencies@.len(),
                end == node.dependency_end,
                row.deleting ==> node.parent is None && node.provider is None
                    && node.dependency_start == end,
                optional_target_admitted(self.nodes@, rows@, node.incoming_or_rank, node.parent),
                optional_target_admitted(self.nodes@, rows@, node.incoming_or_rank, node.provider),
                forall |i:int| node.dependency_start <= i < offset
                    ==> target_admitted(self.nodes@, rows@, node.incoming_or_rank,
                        #[trigger] self.dependencies@[i]),
            decreases end - offset as int,
        ))]
        while offset < end {
            let target = *self
                .dependencies
                .get(offset)
                .ok_or(PulumiError::InvalidResource)?;
            if self
                .certify_target(rows, node.incoming_or_rank, target)
                .is_err()
            {
                #[cfg(inventory_verus)]
                proof! {
                    assert(self.dependencies@[offset as int] == target);
                    assert(!source_admitted(self.nodes@, self.dependencies@, rows@, source as int));
                }
                return Err(PulumiError::InvalidResource);
            }
            #[cfg(inventory_verus)]
            proof! {
                assert(target_admitted(
                    self.nodes@, rows@, node.incoming_or_rank, self.dependencies@[offset as int],
                ));
            }
            offset = offset.saturating_add(1);
        }
        Ok(())
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == if target_admitted(self.nodes@, rows@, rank, target) { Ok(()) }
            else { Err(PulumiError::InvalidResource) },
    ))]
    fn certify_target(
        &self,
        rows: &[ParsedResource<'_>],
        rank: usize,
        target: usize,
    ) -> Result<(), PulumiError> {
        let row = rows.get(target).ok_or(PulumiError::InvalidResource)?;
        let node = self.nodes.get(target).ok_or(PulumiError::InvalidResource)?;
        if row.deleting || node.incoming_or_rank <= rank {
            return Err(PulumiError::InvalidResource);
        }
        Ok(())
    }
}

#[cfg(inventory_verus)]
verus! {
    closed spec fn target_admitted(
        nodes: Seq<ReferenceNode>, rows: Seq<ParsedResource>, rank: usize, target: usize,
    ) -> bool {
        target < nodes.len() && target < rows.len() && !rows[target as int].deleting
            && rank < nodes[target as int].incoming_or_rank
    }

    closed spec fn optional_target_admitted(
        nodes: Seq<ReferenceNode>, rows: Seq<ParsedResource>, rank: usize, target: Option<usize>,
    ) -> bool {
        match target {
            Some(index) => target_admitted(nodes, rows, rank, index),
            None => true,
        }
    }

    closed spec fn source_admitted(
        nodes: Seq<ReferenceNode>, deps: Seq<usize>, rows: Seq<ParsedResource>, source: int,
    ) -> bool {
        let node = nodes[source];
        node.dependency_start <= node.dependency_end <= deps.len()
            && (rows[source].deleting ==> node.parent is None && node.provider is None
                && node.dependency_start == node.dependency_end)
            && optional_target_admitted(nodes, rows, node.incoming_or_rank, node.parent)
            && optional_target_admitted(nodes, rows, node.incoming_or_rank, node.provider)
            && (forall |i:int| node.dependency_start <= i < node.dependency_end
                ==> target_admitted(nodes, rows, node.incoming_or_rank, #[trigger] deps[i]))
    }

    closed spec fn edge_to(node: ReferenceNode, deps: Seq<usize>, target: usize) -> bool {
        node.parent == Some(target) || node.provider == Some(target)
            || exists |i:int| node.dependency_start <= i < node.dependency_end
                && (#[trigger] deps[i]) == target
    }

    closed spec fn reference_step(
        nodes: Seq<ReferenceNode>, deps: Seq<usize>, walk: Seq<usize>, position: int,
    ) -> bool {
        edge_to(nodes[walk[position] as int], deps, walk[position + 1])
    }

    closed spec fn reference_walk(nodes: Seq<ReferenceNode>, deps: Seq<usize>, walk: Seq<usize>) -> bool {
        (forall |i:int| 0 <= i < walk.len() ==> (#[trigger] walk[i]) < nodes.len())
            && (forall |i:int| 0 <= i && i + 1 < walk.len()
                ==> #[trigger] reference_step(nodes, deps, walk, i))
    }

    proof fn admitted_target(
        nodes: Seq<ReferenceNode>, deps: Seq<usize>, rows: Seq<ParsedResource>, source: int, target: usize,
    )
        requires source_admitted(nodes, deps, rows, source), edge_to(nodes[source], deps, target),
        ensures target_admitted(nodes, rows, nodes[source].incoming_or_rank, target),
    {
        let node = nodes[source];
        if node.parent != Some(target) && node.provider != Some(target) {
            let i = choose |i:int| node.dependency_start <= i < node.dependency_end
                && (#[trigger] deps[i]) == target;
            assert(target_admitted(nodes, rows, node.incoming_or_rank, deps[i]));
        }
    }

    impl ReferenceGraph {
        pub(super) closed spec fn rejection(&self) -> PulumiError {
            if self.fixed_cycle { PulumiError::InvalidProvider } else { PulumiError::InvalidResource }
        }

        pub(super) closed spec fn empty_model(&self) -> bool {
            self.nodes@.len() == 0 && self.dependencies@.len() == 0
        }

        pub(super) closed spec fn admitted(&self, rows: Seq<ParsedResource>) -> bool {
            if self.nodes@.len() == 0 {
                self.empty_model()
            } else {
                self.nodes@.len() == rows.len()
                    && forall |source:int| 0 <= source < self.nodes@.len()
                        ==> #[trigger] source_admitted(self.nodes@, self.dependencies@, rows, source)
            }
        }

        pub(super) closed spec fn local_edges_resolve(&self, rows: Seq<ParsedResource>) -> bool {
            forall |source:int, target:usize| 0 <= source < self.nodes@.len()
                && #[trigger] edge_to(self.nodes@[source], self.dependencies@, target)
                ==> 0 <= source < rows.len() && target < rows.len()
                    && !rows[source].deleting && !rows[target as int].deleting
        }

        pub(super) proof fn empty_model_is_admitted(&self, rows: Seq<ParsedResource>)
            requires self.empty_model(),
            ensures self.admitted(rows),
        {
            assert(self.nodes@.len() == 0);
        }

        proof fn admitted_edges_resolve(&self, rows: Seq<ParsedResource>)
            requires self.admitted(rows),
            ensures self.local_edges_resolve(rows),
        {
            let nodes = self.nodes@;
            let deps = self.dependencies@;
            assert forall |source:int, target:usize| 0 <= source < nodes.len()
                && #[trigger] edge_to(nodes[source], deps, target)
                implies 0 <= source < rows.len() && target < rows.len()
                    && !rows[source].deleting && !rows[target as int].deleting by {
                assert(nodes.len() == rows.len());
                assert(source_admitted(nodes, deps, rows, source));
                let node = nodes[source];
                admitted_target(nodes, deps, rows, source, target);
                if rows[source].deleting {
                    assert(node.parent is None && node.provider is None);
                    assert(node.dependency_start == node.dependency_end);
                    assert(!edge_to(node, deps, target));
                }
            }
        }

        pub(super) closed spec fn acyclic(&self) -> bool {
            forall |walk: Seq<usize>| walk.len() >= 2
                && #[trigger] reference_walk(self.nodes@, self.dependencies@, walk)
                ==> walk[0] != walk[walk.len() as int - 1]
        }

        proof fn admitted_is_acyclic(&self, rows: Seq<ParsedResource>)
            requires self.admitted(rows),
            ensures self.acyclic(),
        {
            assert forall |walk: Seq<usize>| walk.len() >= 2
                && #[trigger] reference_walk(self.nodes@, self.dependencies@, walk)
                implies walk[0] != walk[walk.len() as int - 1] by {
                assert(walk[0] < self.nodes@.len());
                let end = walk.len() as int - 1;
                walk_increases(self.nodes@, self.dependencies@, rows, walk, end);
                assert(self.nodes@[walk[0] as int].incoming_or_rank
                    < self.nodes@[walk[end] as int].incoming_or_rank);
            }
        }
    }

    proof fn walk_increases(
        nodes: Seq<ReferenceNode>, deps: Seq<usize>, rows: Seq<ParsedResource>, walk: Seq<usize>, end: int,
    )
        requires
            0 < end < walk.len(),
            reference_walk(nodes, deps, walk),
            forall |source:int| 0 <= source < nodes.len()
                ==> #[trigger] source_admitted(nodes, deps, rows, source),
        ensures nodes[walk[0] as int].incoming_or_rank < nodes[walk[end] as int].incoming_or_rank,
        decreases end,
    {
        let source = walk[end - 1] as int;
        let target = walk[end];
        assert(0 <= source < nodes.len());
        assert(reference_step(nodes, deps, walk, end - 1));
        assert(edge_to(nodes[source], deps, target));
        assert(source_admitted(nodes, deps, rows, source));
        admitted_target(nodes, deps, rows, source, target);
        if end > 1 {
            walk_increases(nodes, deps, rows, walk, end - 1);
        } else {
            assert(source == walk[0] as int);
        }
    }
}
