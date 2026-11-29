#[path = "consumer_index/candidates.rs"]
mod candidates;
#[path = "consumer_index/dependency.rs"]
mod dependency;
#[cfg(test)]
#[path = "consumer_index/tests.rs"]
mod tests;
use candidates::Candidates;
use dependency::dependency;

use inventory_core::catalog::runtime::{
    BindingPlan, BindingSource, CallablePlan, ExecutionBranch, PlanPurpose, RuntimeCatalog,
};
use std::collections::TryReserveError;

const MAX_PLANS: usize = 65_536;
const MAX_ENTRIES: usize = MAX_PLANS * 4096 * 17 * 8;
const MAX_SOURCE_DEPTH: usize = 16;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ConsumerIndexError {
    #[error("consumer fanout index exceeds the catalog schema bound")]
    Bounds,
    #[error("consumer binding source exceeds the transform depth bound")]
    SourceDepth,
    #[error("consumer fanout index allocation failed")]
    Allocation(#[from] TryReserveError),
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Producer<'a> {
    service: &'a str,
    operation: &'a str,
    branch: Option<&'a str>,
}

enum Dependency<'a> {
    Producer(Producer<'a>),
    Alternatives(&'a [inventory_core::catalog::runtime::BindingAlternativePlan]),
    AnyProducer,
    Independent,
}

#[derive(Clone, Copy)]
struct Consumer<'a, 'catalog> {
    ordinal: usize,
    plan: &'a CallablePlan<'catalog>,
}

struct Entry<'a, 'catalog> {
    producer: Producer<'a>,
    consumer: Consumer<'a, 'catalog>,
}

pub(crate) struct ConsumerIndex<'a, 'catalog> {
    skipped_parents: Vec<&'a CallablePlan<'catalog>>,
    entries: Vec<Entry<'a, 'catalog>>,
    wildcards: Vec<Consumer<'a, 'catalog>>,
}

impl<'a, 'catalog> ConsumerIndex<'a, 'catalog> {
    pub(crate) fn build(catalog: &'a RuntimeCatalog<'catalog>) -> Result<Self, ConsumerIndexError> {
        Self::from_plans(catalog.plans())
    }

    fn from_plans(plans: &'a [CallablePlan<'catalog>]) -> Result<Self, ConsumerIndexError> {
        if plans.len() > MAX_PLANS {
            return Err(ConsumerIndexError::Bounds);
        }
        let mut index = Self {
            skipped_parents: Vec::new(),
            entries: Vec::new(),
            wildcards: Vec::new(),
        };
        plans
            .iter()
            .enumerate()
            .try_for_each(|(ordinal, plan)| index.add_plan(Consumer { ordinal, plan }))?;
        Ok(index.freeze())
    }

    fn freeze(mut self) -> Self {
        self.entries.sort_unstable_by(|left, right| {
            left.producer
                .cmp(&right.producer)
                .then(left.consumer.ordinal.cmp(&right.consumer.ordinal))
        });
        self.entries.dedup_by(|left, right| {
            left.producer == right.producer && left.consumer.ordinal == right.consumer.ordinal
        });
        self.wildcards
            .sort_unstable_by_key(|consumer| consumer.ordinal);
        self.wildcards.dedup_by_key(|consumer| consumer.ordinal);
        self.skipped_parents
            .sort_unstable_by_key(|plan| (plan.service_name(), plan.operation_name()));
        self
    }

    #[cfg(test)]
    fn candidates(
        &self,
        service: &str,
        operation: &str,
    ) -> impl Iterator<Item = &'a CallablePlan<'catalog>> + '_ {
        self.candidates_for_branch(service, operation, None)
    }

    pub(crate) fn candidates_for_branch(
        &self,
        service: &str,
        operation: &str,
        branch: Option<&str>,
    ) -> impl Iterator<Item = &'a CallablePlan<'catalog>> + '_ {
        let parent = self
            .skipped_parents
            .binary_search_by_key(&(service, operation), |plan| {
                (plan.service_name(), plan.operation_name())
            })
            .ok()
            .and_then(|index| self.skipped_parents.get(index))
            .copied();
        self.binding_candidates_for_branch(service, operation, branch)
            .filter(move |child| {
                !parent.is_some_and(|parent| {
                    child.service_name() == parent.service_name()
                        && parent
                            .skips()
                            .iter()
                            .any(|name| name.as_ref() == child.operation_name())
                })
            })
    }

    pub(crate) fn binding_candidates_for_branch(
        &self,
        service: &str,
        operation: &str,
        branch: Option<&str>,
    ) -> impl Iterator<Item = &'a CallablePlan<'catalog>> + '_ {
        let exact = self.entries_for(service, operation, None);
        let staged = branch.map_or(&[][..], |branch| {
            self.entries_for(service, operation, Some(branch))
        });
        Candidates {
            exact: exact.iter(),
            staged: staged.iter(),
            wildcards: self.wildcards.iter(),
        }
    }

    fn entries_for(
        &self,
        service: &str,
        operation: &str,
        branch: Option<&str>,
    ) -> &[Entry<'a, 'catalog>] {
        let producer = Producer {
            service,
            operation,
            branch,
        };
        let start = self
            .entries
            .partition_point(|entry| entry.producer < producer);
        let entries = self.entries.get(start..).map_or(&[][..], |entries| entries);
        let end = entries.partition_point(|entry| entry.producer == producer);
        entries.get(..end).map_or(&[][..], |entries| entries)
    }

    fn add_plan(&mut self, consumer: Consumer<'a, 'catalog>) -> Result<(), ConsumerIndexError> {
        if !consumer.plan.skips().is_empty() {
            bounded_push(&mut self.skipped_parents, consumer.plan, MAX_PLANS)?;
        }
        match consumer.plan.purpose() {
            PlanPurpose::Enumeration => self.add_enumeration(consumer),
            PlanPurpose::TagEndpoint(endpoint) => endpoint.parents.iter().try_for_each(|parent| {
                let producer = Producer {
                    service: consumer.plan.service_name(),
                    operation: &parent.operation,
                    branch: None,
                };
                bounded_push(&mut self.entries, Entry { producer, consumer }, MAX_ENTRIES)
            }),
            _ => Ok(()),
        }
    }

    fn add_enumeration(
        &mut self,
        consumer: Consumer<'a, 'catalog>,
    ) -> Result<(), ConsumerIndexError> {
        let plan = consumer.plan;
        let wildcard =
            bindings(plan.bindings(), plan.branches()).try_fold(false, |found, binding| {
                Ok::<_, ConsumerIndexError>(
                    matches!(dependency(&binding.source)?, Dependency::AnyProducer) || found,
                )
            })?;
        if wildcard {
            return bounded_push(&mut self.wildcards, consumer, MAX_PLANS);
        }
        bindings(plan.bindings(), plan.branches())
            .try_for_each(|binding| self.add_dependency(consumer, dependency(&binding.source)?))
    }

    fn add_dependency(
        &mut self,
        consumer: Consumer<'a, 'catalog>,
        dependency: Dependency<'a>,
    ) -> Result<(), ConsumerIndexError> {
        match dependency {
            Dependency::Producer(producer) => {
                bounded_push(&mut self.entries, Entry { producer, consumer }, MAX_ENTRIES)
            }
            Dependency::Alternatives(alternatives) => {
                alternatives.iter().try_for_each(|alternative| {
                    let producer = Producer {
                        service: &alternative.service,
                        operation: &alternative.operation,
                        branch: None,
                    };
                    bounded_push(&mut self.entries, Entry { producer, consumer }, MAX_ENTRIES)
                })
            }
            Dependency::AnyProducer => bounded_push(&mut self.wildcards, consumer, MAX_PLANS),
            Dependency::Independent => Ok(()),
        }
    }
}

fn bindings<'a>(
    base: &'a [BindingPlan],
    branches: &'a [ExecutionBranch],
) -> impl Iterator<Item = &'a BindingPlan> {
    base.iter()
        .chain(branches.iter().flat_map(|branch| branch.bindings.iter()))
}

fn bounded_push<T>(
    values: &mut Vec<T>,
    value: T,
    maximum: usize,
) -> Result<(), ConsumerIndexError> {
    if values.len() >= maximum {
        return Err(ConsumerIndexError::Bounds);
    }
    values.try_reserve(1)?;
    values.push(value);
    Ok(())
}
