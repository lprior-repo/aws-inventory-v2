mod adjacency;
mod consumers;
mod dependency;
mod graph;
mod stages;
mod types;

pub use types::{
    BootstrapPlans, ExecutionIndexError, ExecutionIndexLimits, ExecutionIndexStats, ExecutionStage,
    PlanId, StageId,
};

use super::{BindingSource, CallablePlan, ExecutionBranch, PlanPurpose, PlanScope, RuntimeCatalog};

pub struct ExecutionIndex<'a, 'catalog> {
    catalog: &'a RuntimeCatalog<'catalog>,
    stages: stages::Stages<'a>,
    graph: graph::Graph,
    consumers: consumers::Consumers,
    listed_details: Vec<bool>,
}

impl<'a, 'catalog> ExecutionIndex<'a, 'catalog> {
    pub fn build(catalog: &'a RuntimeCatalog<'catalog>) -> Result<Self, ExecutionIndexError> {
        Self::with_limits(catalog, ExecutionIndexLimits::default())
    }

    pub fn with_limits(
        catalog: &'a RuntimeCatalog<'catalog>,
        limits: ExecutionIndexLimits,
    ) -> Result<Self, ExecutionIndexError> {
        let resolved_limits = limits.validate()?;
        let mut stages = stages::Stages::build(catalog.plans(), resolved_limits)?;
        let graph = graph::Graph::build(catalog, &stages, resolved_limits)?;
        for (stage, depth) in stages.items.iter_mut().zip(&graph.depths) {
            stage.depth = *depth;
        }
        let consumers = consumers::Consumers::build(catalog, &stages, resolved_limits)?;
        Ok(Self {
            catalog,
            stages,
            graph,
            consumers,
            listed_details: Vec::new(),
        })
    }

    #[must_use]
    pub const fn catalog(&self) -> &'a RuntimeCatalog<'catalog> {
        self.catalog
    }

    pub fn matches_catalog(&self, catalog: &RuntimeCatalog<'_>) -> bool {
        std::ptr::eq(self.catalog, catalog)
    }

    #[must_use]
    pub fn plan(&self, id: PlanId) -> Option<&'a CallablePlan<'catalog>> {
        id.index().and_then(|index| self.catalog.plans().get(index))
    }

    #[must_use]
    pub fn plan_id(&self, service: &str, operation: &str) -> Option<PlanId> {
        let index = self.catalog.plan_index(service, operation)?;
        let Ok(id) = PlanId::new(index) else {
            return None;
        };
        Some(id)
    }

    #[must_use]
    pub fn stage(&self, id: StageId) -> Option<&ExecutionStage<'a>> {
        id.index().and_then(|index| self.stages.items.get(index))
    }

    #[must_use]
    pub fn stage_id(
        &self,
        service: &str,
        operation: &str,
        branch: Option<&str>,
    ) -> Option<StageId> {
        self.stages.find(self.plan_id(service, operation)?, branch)
    }

    #[must_use]
    pub fn stages(&self) -> &[ExecutionStage<'a>] {
        &self.stages.items
    }

    #[must_use]
    pub fn stages_for_plan(&self, plan: PlanId) -> &[ExecutionStage<'a>] {
        self.stages.for_plan(plan)
    }

    #[must_use]
    pub fn roots(&self) -> &[StageId] {
        &self.stages.roots
    }

    #[must_use]
    pub fn requires_region_discovery(&self) -> bool {
        self.roots()
            .iter()
            .filter_map(|id| self.stage(*id))
            .any(|stage| stage.scope() == PlanScope::Region)
    }

    #[must_use]
    pub fn topology(&self) -> &[StageId] {
        &self.graph.topology
    }

    #[must_use]
    pub fn parents(&self, id: StageId) -> &[StageId] {
        self.graph.parents.get(id.index())
    }

    #[must_use]
    pub fn dependents(&self, id: StageId) -> &[StageId] {
        self.graph.children.get(id.index())
    }

    #[must_use]
    pub fn downstream_count(&self, stage: StageId) -> usize {
        self.graph.descendant_count(stage)
    }

    #[must_use]
    pub const fn bootstrap(&self) -> &BootstrapPlans {
        &self.stages.bootstrap
    }

    #[must_use]
    pub fn stats(&self) -> ExecutionIndexStats {
        ExecutionIndexStats {
            plans: self.catalog.plans().len(),
            stages: self.stages.items.len(),
            roots: self.stages.roots.len(),
            dependency_edges: self.graph.parents.len(),
            consumer_links: self
                .consumers
                .plans
                .len()
                .saturating_add(self.consumers.stages.len()),
            wildcard_consumers: self.consumers.wildcards.len(),
        }
    }

    pub fn consumers(&self, producer: StageId) -> impl Iterator<Item = PlanId> + '_ {
        self.stage(producer).into_iter().flat_map(move |stage| {
            self.consumers
                .candidates(Some(stage.plan), Some(producer))
                .filter(move |consumer| !self.skipped(Some(stage.plan), *consumer))
        })
    }

    pub fn candidates_for_branch(
        &self,
        service: &str,
        operation: &str,
        branch: Option<&str>,
    ) -> impl Iterator<Item = &'a CallablePlan<'catalog>> + '_ {
        let parent = self.plan_id(service, operation);
        let stage = parent.and_then(|inner_parent| self.stages.find(inner_parent, branch));
        self.consumers
            .candidates(parent, stage)
            .filter(move |consumer| !self.skipped(parent, *consumer))
            .filter_map(|id| self.plan(id))
    }

    pub fn binding_candidates_for_branch(
        &self,
        service: &str,
        operation: &str,
        branch: Option<&str>,
    ) -> impl Iterator<Item = &'a CallablePlan<'catalog>> + '_ {
        let parent = self.plan_id(service, operation);
        let stage = parent.and_then(|inner_parent| self.stages.find(inner_parent, branch));
        self.consumers
            .candidates(parent, stage)
            .filter_map(|id| self.plan(id))
    }

    pub fn prefer_listed_identities(
        &mut self,
        selectors: &[String],
    ) -> Result<(), ExecutionIndexError> {
        let count = self.catalog.plans().len();
        let mut selected = Vec::new();
        if !selectors.is_empty() {
            selected.try_reserve_exact(count)?;
            selected.resize(count, false);
            self.mark_selected(selectors, &mut selected);
        }
        let mut pending = Vec::new();
        for (ordinal, plan) in self.catalog.plans().iter().enumerate() {
            if selected.get(ordinal) == Some(&true) {
                continue;
            }
            let id = PlanId::new(ordinal)?;
            let [stage] = self.stages_for_plan(id) else {
                continue;
            };
            let [parent] = self.parents(stage.id()) else {
                continue;
            };
            let Some(present_parent) = self.stage(*parent).and_then(|s| self.plan(s.plan_id()))
            else {
                return Err(ExecutionIndexError::Inconsistent);
            };
            if plan.is_detail_of(
                present_parent,
                self.catalog.name_path(present_parent.kind()),
            ) {
                pending.try_reserve(1)?;
                pending.push((std::cmp::Reverse(stage.depth()), ordinal, id, stage.id()));
            }
        }
        pending.sort_unstable();
        self.listed_details.clear();
        self.listed_details.try_reserve_exact(count)?;
        self.listed_details.resize(count, false);
        for _ in 0..pending.len() {
            let before = pending.len();
            pending
                .retain(|&(_, ordinal, id, stage)| self.retain_pending_detail(ordinal, id, stage));
            if pending.is_empty() || pending.len() == before {
                break;
            }
        }
        Ok(())
    }

    fn mark_selected(&self, selectors: &[String], selected: &mut [bool]) {
        for selector in selectors {
            if let Some((service, operation)) = selector.split_once(':')
                && let Some(ordinal) = self.catalog.plan_index(service, operation)
                && let Some(flag) = selected.get_mut(ordinal)
            {
                *flag = true;
            }
        }
    }

    fn retain_pending_detail(&mut self, ordinal: usize, id: PlanId, stage: StageId) -> bool {
        if self.has_live_consumers(id, stage) {
            return true;
        }
        if let Some(flag) = self.listed_details.get_mut(ordinal) {
            *flag = true;
        }
        false
    }

    pub fn listed_detail_skipped(&self, service: &str, operation: &str) -> bool {
        self.plan_id(service, operation)
            .and_then(PlanId::index)
            .and_then(|index| self.listed_details.get(index))
            == Some(&true)
    }

    fn has_live_consumers(&self, id: PlanId, stage: StageId) -> bool {
        self.dependents(stage).iter().any(|dependent| {
            self.stage(*dependent)
                .is_none_or(|item_dependent| !self.skipped(Some(id), item_dependent.plan_id()))
        }) || self.consumers(stage).next().is_some()
    }

    fn skipped(&self, parent: Option<PlanId>, child: PlanId) -> bool {
        if child
            .index()
            .and_then(|index| self.listed_details.get(index))
            == Some(&true)
        {
            return true;
        }
        parent
            .and_then(|id| self.plan(id))
            .zip(self.plan(child))
            .is_some_and(|(item_parent, item_child)| {
                item_parent.service_name() == item_child.service_name()
                    && item_parent
                        .skips()
                        .iter()
                        .any(|skip| skip.as_ref() == item_child.operation_name())
            })
    }
}

#[cfg(test)]
mod tests;
