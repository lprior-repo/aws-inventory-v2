use super::RuntimeCatalog;
use crate::inventory::Kind;
use std::collections::BTreeSet;

pub fn kinds_without_tag_source(catalog: &RuntimeCatalog<'_>) -> Vec<Kind> {
    let mut sourced = BTreeSet::new();
    for plan in catalog.plans() {
        let own = plan
            .resource_emissions()
            .iter()
            .filter(|emission| emission.tags().is_some());
        let parents = plan.purpose().tag_parents();
        let inherited = parents
            .iter()
            .filter_map(|parent| catalog.lookup(plan.service_name(), &parent.operation))
            .flat_map(|parent| parent.resource_emissions().iter());
        for emission in own.chain(inherited) {
            source_emission(&mut sourced, emission);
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

fn source_emission<'a>(
    sourced: &mut BTreeSet<&'a Kind>,
    emission: &'a crate::catalog::runtime::ResourceEmissionPlan,
) {
    sourced.insert(emission.kind());
    if let Some(classification) = emission.classification() {
        sourced.extend(classification.variants.iter().map(|(_, kind)| kind));
    }
}
