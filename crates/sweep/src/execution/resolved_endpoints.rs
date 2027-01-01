use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use crossbeam_skiplist::SkipMap;

use inventory_core::{
    catalog::runtime::{CallablePlan, ResolvedEndpoint, RuntimeCatalog},
    inventory::RegionId,
};

use crate::SweepError;

const MAX_ENDPOINTS: usize = 65_536;

#[derive(Default)]
pub(crate) struct ResolvedEndpoints {
    entries: SkipMap<(usize, RegionId), Arc<ResolvedEndpoint>>,
    slots: AtomicUsize,
}

impl ResolvedEndpoints {
    #[cfg(test)]
    pub(super) fn keys(&self) -> Vec<(usize, RegionId)> {
        self.entries
            .iter()
            .map(|entry| entry.key().clone())
            .collect()
    }

    pub(super) fn resolve(
        &self,
        catalog: &RuntimeCatalog<'_>,
        plan: &CallablePlan<'_>,
        region: &RegionId,
    ) -> Result<Arc<ResolvedEndpoint>, SweepError> {
        let index = catalog
            .plan_index(plan.service_name(), plan.operation_name())
            .ok_or(SweepError::Operation(
                "endpoint plan is absent from run catalog",
            ))?;
        let key = (index, region.clone());
        if let Some(entry) = self.entries.get(&key) {
            return Ok(Arc::clone(entry.value()));
        }
        let endpoint = match plan.purpose() {
            inventory_core::catalog::runtime::PlanPurpose::AccountIdentity { .. }
            | inventory_core::catalog::runtime::PlanPurpose::RegionDiscovery { .. }
            | inventory_core::catalog::runtime::PlanPurpose::EndpointDiscovery => plan.endpoint(
                region,
                &inventory_core::inventory::Region::Regional(region.clone()),
            )?,
            inventory_core::catalog::runtime::PlanPurpose::Enumeration
            | inventory_core::catalog::runtime::PlanPurpose::TagEndpoint(_) => {
                super::routing::resolve(plan, region)?
            }
        };
        let inner_endpoint = Arc::new(endpoint);
        if self
            .slots
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |used| {
                used.checked_add(1).filter(|next| *next <= MAX_ENDPOINTS)
            })
            .is_err()
        {
            return Ok(self
                .entries
                .get(&key)
                .map_or(inner_endpoint, |entry| Arc::clone(entry.value())));
        }
        let winner = self.entries.get_or_insert(key, Arc::clone(&inner_endpoint));
        if !Arc::ptr_eq(winner.value(), &inner_endpoint) {
            self.slots.fetch_sub(1, Ordering::Relaxed);
        }
        Ok(Arc::clone(winner.value()))
    }
}

#[cfg(test)]
mod tests;
