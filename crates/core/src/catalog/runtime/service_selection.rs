use super::{CallablePlan, PlanPurpose, RuntimeCatalog, RuntimeCatalogError};
use std::collections::{BTreeMap, VecDeque};

impl RuntimeCatalog<'_> {
    pub fn select_services(mut self, selectors: &[String]) -> Result<Self, RuntimeCatalogError> {
        if selectors.is_empty() {
            return Ok(self);
        }
        let selected = selected_mask(&self.plans, selectors)?;
        self.plans = self
            .plans
            .into_vec()
            .into_iter()
            .enumerate()
            .filter(|(index, plan)| {
                selected.get(*index).copied().unwrap_or(false) || bootstrap(plan)
            })
            .map(|(_, plan)| plan)
            .collect();
        self.index = self.index.with_plans(&self.plans)?;
        Ok(self)
    }

    /// Returns a service-selected view while retaining the complete source catalog.
    pub fn selected_services(&self, selectors: &[String]) -> Result<Self, RuntimeCatalogError> {
        let selected = selected_mask(&self.plans, selectors)?;
        let retained = self
            .plans
            .iter()
            .enumerate()
            .filter(|(index, plan)| {
                selected.get(*index).copied().unwrap_or(false) || bootstrap(plan)
            })
            .count();
        let mut plans = Vec::new();
        plans
            .try_reserve_exact(retained)
            .map_err(|_| RuntimeCatalogError::Bounds)?;
        plans.extend(
            self.plans
                .iter()
                .enumerate()
                .filter(|(index, plan)| {
                    selected.get(*index).copied().unwrap_or(false) || bootstrap(plan)
                })
                .map(|(_, plan)| plan.clone()),
        );
        let plans = plans.into_boxed_slice();
        let index = self.index.clone().with_plans(&plans)?;
        let source_digest = std::sync::OnceLock::new();
        if let Some(digest) = self.source_digest.get() {
            let _ = source_digest.set(*digest);
        }
        Ok(Self {
            bytes: self.bytes,
            source_digest,
            catalog: self.catalog,
            plans,
            schemas: self.schemas.clone(),
            name_paths: self.name_paths.clone(),
            relations: self.relations.clone(),
            coverage: self.coverage.clone(),
            decisions: self.decisions.clone(),
            provenance: self.provenance.clone(),
            index,
        })
    }
}

type Name<'a> = (&'a str, &'a str);
fn name<'a>(plan: &'a CallablePlan<'_>) -> Name<'a> {
    (plan.service_name(), plan.operation_name())
}

fn bootstrap(plan: &CallablePlan<'_>) -> bool {
    matches!(
        plan.purpose(),
        PlanPurpose::AccountIdentity { .. }
            | PlanPurpose::RegionDiscovery { .. }
            | PlanPurpose::EndpointDiscovery
    )
}

fn selected_mask(
    plans: &[CallablePlan<'_>],
    selectors: &[String],
) -> Result<Vec<bool>, RuntimeCatalogError> {
    if selectors.is_empty() {
        return Ok(vec![true; plans.len()]);
    }
    let names: Vec<_> = plans.iter().map(name).collect();
    let roots = roots(&names, selectors)?;
    let links = links(plans)?;
    closure(&links, roots)
}

fn roots(names: &[Name<'_>], selectors: &[String]) -> Result<Vec<bool>, RuntimeCatalogError> {
    let mut by_service: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut by_operation = BTreeMap::new();
    for (index, (service, operation)) in names.iter().copied().enumerate() {
        by_service.entry(service).or_default().push(index);
        by_operation.insert((service, operation), index);
    }
    let mut selected = vec![false; names.len()];
    for selector in selectors {
        let (service, operation) = selector
            .split_once(':')
            .map_or((selector.as_str(), None), |(service, operation)| {
                (service, Some(operation))
            });
        let mut found = false;
        if let Some(operation) = operation {
            if let Some(index) = by_operation.get(&(service, operation)) {
                *selected
                    .get_mut(*index)
                    .ok_or(RuntimeCatalogError::Capability)? = true;
                found = true;
            }
        } else if let Some(indices) = by_service.get(service) {
            for index in indices {
                *selected
                    .get_mut(*index)
                    .ok_or(RuntimeCatalogError::Capability)? = true;
                found = true;
            }
        }
        if !found {
            return Err(RuntimeCatalogError::Selection(selector.clone()));
        }
    }
    Ok(selected)
}

struct PlanLinks {
    offsets: Box<[usize]>,
    parents: Box<[usize]>,
}

impl PlanLinks {
    #[cfg(test)]
    fn from_rows(rows: &[Vec<usize>]) -> Result<Self, RuntimeCatalogError> {
        let mut offsets = Vec::new();
        let mut parents = Vec::new();
        offsets
            .try_reserve_exact(rows.len().saturating_add(1))
            .map_err(|_| RuntimeCatalogError::Bounds)?;
        offsets.push(0);
        for row in rows {
            parents
                .try_reserve(row.len())
                .map_err(|_| RuntimeCatalogError::Bounds)?;
            parents.extend(row);
            offsets.push(parents.len());
        }
        Ok(Self {
            offsets: offsets.into_boxed_slice(),
            parents: parents.into_boxed_slice(),
        })
    }

    fn row(&self, index: usize) -> Option<&[usize]> {
        let start = *self.offsets.get(index)?;
        let end = *self.offsets.get(index.checked_add(1)?)?;
        self.parents.get(start..end)
    }
}

fn links(plans: &[CallablePlan<'_>]) -> Result<PlanLinks, RuntimeCatalogError> {
    let names: BTreeMap<_, _> = plans
        .iter()
        .enumerate()
        .map(|(index, plan)| (name(plan), index))
        .collect();
    let mut offsets = Vec::new();
    let mut edges = Vec::new();
    offsets
        .try_reserve_exact(plans.len().saturating_add(1))
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    offsets.push(0);
    for plan in plans {
        for parent in parents(plan) {
            let parent_index = *names.get(&parent).ok_or(RuntimeCatalogError::Capability)?;
            edges
                .try_reserve(1)
                .map_err(|_| RuntimeCatalogError::Bounds)?;
            edges.push(parent_index);
        }
        offsets.push(edges.len());
    }
    Ok(PlanLinks {
        offsets: offsets.into_boxed_slice(),
        parents: edges.into_boxed_slice(),
    })
}

fn parents<'a>(plan: &'a CallablePlan<'_>) -> impl Iterator<Item = Name<'a>> {
    plan.bindings()
        .iter()
        .chain(
            plan.branches()
                .iter()
                .flat_map(|branch| branch.bindings.iter()),
        )
        .flat_map(|binding| super::decode::producers(&binding.source))
        .chain(tag_parents(plan))
}

fn tag_parents<'a>(plan: &'a CallablePlan<'_>) -> impl Iterator<Item = Name<'a>> {
    let parents = match plan.purpose() {
        PlanPurpose::TagEndpoint(endpoint) => endpoint.parents.as_ref(),
        _ => &[],
    };
    parents
        .iter()
        .map(|parent| (plan.service_name(), parent.operation.as_ref()))
}

fn closure(links: &PlanLinks, mut selected: Vec<bool>) -> Result<Vec<bool>, RuntimeCatalogError> {
    let mut queue = VecDeque::new();
    queue
        .try_reserve(selected.iter().filter(|selected| **selected).count())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for (index, selected) in selected.iter().enumerate() {
        if *selected {
            queue.push_back(index);
        }
    }
    while let Some(index) = queue.pop_front() {
        for next in links.row(index).ok_or(RuntimeCatalogError::Capability)? {
            let selected = selected
                .get_mut(*next)
                .ok_or(RuntimeCatalogError::Capability)?;
            if !*selected {
                *selected = true;
                queue.push_back(*next);
            }
        }
    }
    Ok(selected)
}

#[cfg(test)]
mod tests;
