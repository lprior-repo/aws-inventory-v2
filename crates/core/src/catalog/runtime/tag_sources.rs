use super::{PlanPurpose, RuntimeCatalog};
use crate::inventory::Kind;
use std::collections::BTreeSet;

pub fn kinds_without_tag_source(catalog: &RuntimeCatalog<'_>) -> Vec<Kind> {
    let mut sourced = BTreeSet::new();
    for plan in catalog.plans() {
        let own = plan
            .resource_emissions()
            .iter()
            .filter(|emission| emission.tags().is_some());
        let parents = match plan.purpose() {
            PlanPurpose::TagEndpoint(endpoint) => endpoint.parents.as_ref(),
            _ => &[],
        };
        let inherited = parents
            .iter()
            .filter_map(|parent| catalog.lookup(plan.service_name(), &parent.operation))
            .flat_map(|parent| parent.resource_emissions().iter());
        for emission in own.chain(inherited) {
            sourced.insert(emission.kind());
            if let Some(classification) = emission.classification() {
                sourced.extend(classification.variants.iter().map(|(_, kind)| kind));
            }
        }
    }
    catalog
        .schemas()
        .iter()
        .map(|schema| schema.kind())
        .filter(|kind| !sourced.contains(*kind))
        .cloned()
        .collect()
}
