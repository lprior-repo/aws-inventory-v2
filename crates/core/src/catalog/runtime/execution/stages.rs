use super::adjacency::push;
use super::dependency::{Producer, is_dependent};
use super::{
    BootstrapPlans, CallablePlan, ExecutionIndexError, ExecutionIndexLimits, ExecutionStage,
    PlanId, PlanPurpose, RuntimeCatalog, StageId,
};
use std::ops::Range;

pub(super) struct Stages<'a> {
    pub items: Vec<ExecutionStage<'a>>,
    pub roots: Vec<StageId>,
    pub bootstrap: BootstrapPlans,
    ranges: Vec<Range<usize>>,
}

impl<'a> Stages<'a> {
    pub(super) fn build(
        plans: &'a [CallablePlan<'_>],
        limits: ExecutionIndexLimits,
    ) -> Result<Self, ExecutionIndexError> {
        if plans.len() > limits.max_plans {
            return Err(ExecutionIndexError::Bounds("plans"));
        }
        let count = stage_count(plans, limits.max_stages)?;
        let mut result = Self {
            items: Vec::new(),
            roots: Vec::new(),
            ranges: Vec::new(),
            bootstrap: BootstrapPlans::default(),
        };
        result.items.try_reserve_exact(count)?;
        result.roots.try_reserve_exact(count)?;
        result.ranges.try_reserve_exact(plans.len())?;
        for (ordinal, plan) in plans.iter().enumerate() {
            result.add_plan(PlanId::new(ordinal)?, plan, &limits)?;
        }
        Ok(result)
    }

    fn add_plan(
        &mut self,
        id: PlanId,
        plan: &'a CallablePlan<'_>,
        limits: &ExecutionIndexLimits,
    ) -> Result<(), ExecutionIndexError> {
        self.add_bootstrap(id, plan.purpose(), limits.max_plans)?;
        let start = self.items.len();
        for branch in plan.execution_scopes() {
            let dependent = plan
                .effective_bindings(branch)
                .try_fold(false, |found, binding| {
                    is_dependent(&binding.source).map(|dependent| dependent || found)
                })?;
            let stage = ExecutionStage {
                id: StageId::new(self.items.len())?,
                plan: id,
                branch,
                scope: branch.map_or_else(|| plan.scope(), |item_branch| item_branch.scope),
                depth: 0,
                dependent,
            };
            if !dependent && matches!(plan.purpose(), PlanPurpose::Enumeration) {
                self.roots.push(stage.id);
            }
            self.items.push(stage);
        }
        self.ranges.push(start..self.items.len());
        Ok(())
    }

    fn add_bootstrap(
        &mut self,
        id: PlanId,
        purpose: &PlanPurpose,
        limit: usize,
    ) -> Result<(), ExecutionIndexError> {
        match purpose {
            PlanPurpose::AccountIdentity { .. } => {
                unique(&mut self.bootstrap.account_identity, id, "account identity")
            }
            PlanPurpose::RegionDiscovery { .. } => {
                unique(&mut self.bootstrap.region_discovery, id, "region discovery")
            }
            PlanPurpose::EndpointDiscovery => push(
                &mut self.bootstrap.endpoint_discovery,
                id,
                limit,
                "endpoint discovery plans",
            ),
            PlanPurpose::Enumeration | PlanPurpose::TagEndpoint(_) => Ok(()),
        }
    }

    pub(super) fn for_plan(&self, id: PlanId) -> &[ExecutionStage<'a>] {
        let Some(stages) = id
            .index()
            .and_then(|index| self.ranges.get(index))
            .and_then(|range| self.items.get(range.start..range.end))
        else {
            return &[];
        };
        stages
    }

    pub(super) fn find(&self, plan: PlanId, branch: Option<&str>) -> Option<StageId> {
        self.for_plan(plan)
            .iter()
            .find(|stage| {
                stage
                    .branch
                    .map(|item_branch| item_branch.discriminator.as_str())
                    == branch
            })
            .map(|stage| stage.id)
    }

    pub(super) fn resolve(
        catalog: &RuntimeCatalog<'_>,
        producer: Producer<'_>,
    ) -> Result<PlanId, ExecutionIndexError> {
        catalog
            .plan_index(producer.service, producer.operation)
            .ok_or(ExecutionIndexError::MissingProducer)
            .and_then(PlanId::new)
    }
}

fn stage_count(plans: &[CallablePlan<'_>], limit: usize) -> Result<usize, ExecutionIndexError> {
    plans.iter().try_fold(0_usize, |total, plan| {
        total
            .checked_add(plan.branches().len().max(1))
            .filter(|count| *count <= limit)
            .ok_or(ExecutionIndexError::Bounds("stages"))
    })
}

const fn unique(
    target: &mut Option<PlanId>,
    id: PlanId,
    name: &'static str,
) -> Result<(), ExecutionIndexError> {
    if target.is_some() {
        return Err(ExecutionIndexError::DuplicateBootstrap(name));
    }
    *target = Some(id);
    Ok(())
}
