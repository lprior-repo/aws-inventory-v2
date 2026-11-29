use super::adjacency::{Adjacency, push};
use super::dependency::{Dependency, Producer, dependency, producers};
use super::stages::Stages;
use super::{
    CallablePlan, ExecutionIndexError, ExecutionIndexLimits, PlanId, PlanPurpose, RuntimeCatalog,
    StageId,
};

pub(super) struct Consumers {
    pub plans: Adjacency<PlanId>,
    pub stages: Adjacency<PlanId>,
    pub wildcards: Vec<PlanId>,
}

struct Builder<'a, 'catalog, 's> {
    catalog: &'a RuntimeCatalog<'catalog>,
    stages: &'s Stages<'a>,
    plans: Vec<(usize, PlanId)>,
    branches: Vec<(usize, PlanId)>,
    wildcards: Vec<PlanId>,
    links: usize,
    limit: usize,
}

impl Consumers {
    pub(super) fn build<'a>(
        catalog: &'a RuntimeCatalog<'_>,
        stages: &Stages<'a>,
        limits: ExecutionIndexLimits,
    ) -> Result<Self, ExecutionIndexError> {
        let mut builder = Builder {
            catalog,
            stages,
            plans: Vec::new(),
            branches: Vec::new(),
            wildcards: Vec::new(),
            links: 0,
            limit: limits.max_consumer_links,
        };
        for (ordinal, plan) in catalog.plans().iter().enumerate() {
            builder.add_plan(PlanId::new(ordinal)?, plan)?;
        }
        builder.wildcards.sort_unstable();
        builder.wildcards.dedup();
        Ok(Self {
            plans: Adjacency::from_rows(catalog.plans().len(), builder.plans)?,
            stages: Adjacency::from_rows(stages.items.len(), builder.branches)?,
            wildcards: builder.wildcards,
        })
    }

    pub(super) fn candidates(
        &self,
        plan: Option<PlanId>,
        stage: Option<StageId>,
    ) -> Candidates<'_> {
        Candidates {
            exact: self.plans.get(plan.and_then(PlanId::index)),
            staged: self.stages.get(stage.and_then(StageId::index)),
            wildcards: &self.wildcards,
        }
    }
}

impl Builder<'_, '_, '_> {
    fn add_plan(&mut self, id: PlanId, plan: &CallablePlan<'_>) -> Result<(), ExecutionIndexError> {
        match plan.purpose() {
            PlanPurpose::Enumeration => self.add_enumeration(id, plan),
            PlanPurpose::TagEndpoint(endpoint) => endpoint.parents.iter().try_for_each(|parent| {
                self.add(
                    id,
                    Producer {
                        service: plan.service_name(),
                        operation: &parent.operation,
                        branch: None,
                    },
                )
            }),
            _ => Ok(()),
        }
    }

    fn add_enumeration(
        &mut self,
        id: PlanId,
        plan: &CallablePlan<'_>,
    ) -> Result<(), ExecutionIndexError> {
        let bindings = || {
            plan.bindings().iter().chain(
                plan.branches()
                    .iter()
                    .flat_map(|branch| branch.bindings.iter()),
            )
        };
        let wildcard = bindings().try_fold(false, |found, binding| {
            dependency(&binding.source)
                .map(|source| matches!(source, Dependency::AnyProducer) || found)
        })?;
        if wildcard {
            self.reserve_link()?;
            return push(&mut self.wildcards, id, self.limit, "consumer links");
        }
        for binding in bindings() {
            for producer in producers(dependency(&binding.source)?) {
                self.add(id, producer)?;
            }
        }
        Ok(())
    }

    fn add(&mut self, consumer: PlanId, producer: Producer<'_>) -> Result<(), ExecutionIndexError> {
        let plan = self.stages.resolve(self.catalog, producer)?;
        self.reserve_link()?;
        match producer.branch {
            Some(branch) => {
                let stage = self
                    .stages
                    .find(plan, Some(branch))
                    .and_then(StageId::index)
                    .ok_or(ExecutionIndexError::MissingProducer)?;
                push(
                    &mut self.branches,
                    (stage, consumer),
                    self.limit,
                    "consumer links",
                )
            }
            None => {
                let index = plan.index().ok_or(ExecutionIndexError::Inconsistent)?;
                push(
                    &mut self.plans,
                    (index, consumer),
                    self.limit,
                    "consumer links",
                )
            }
        }
    }

    fn reserve_link(&mut self) -> Result<(), ExecutionIndexError> {
        self.links = self
            .links
            .checked_add(1)
            .filter(|links| *links <= self.limit)
            .ok_or(ExecutionIndexError::Bounds("consumer links"))?;
        Ok(())
    }
}

pub(super) struct Candidates<'a> {
    exact: &'a [PlanId],
    staged: &'a [PlanId],
    wildcards: &'a [PlanId],
}

impl Iterator for Candidates<'_> {
    type Item = PlanId;

    fn next(&mut self) -> Option<Self::Item> {
        let next = [
            self.exact.first(),
            self.staged.first(),
            self.wildcards.first(),
        ]
        .into_iter()
        .flatten()
        .copied()
        .min()?;
        advance(&mut self.exact, next);
        advance(&mut self.staged, next);
        advance(&mut self.wildcards, next);
        Some(next)
    }
}

fn advance(values: &mut &[PlanId], value: PlanId) {
    if values.first() == Some(&value) {
        *values = values.get(1..).unwrap_or(&[]);
    }
}
