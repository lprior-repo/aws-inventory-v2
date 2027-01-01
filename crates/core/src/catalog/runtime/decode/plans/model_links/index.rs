use super::{
    CallablePlan, Kind, KindCoverage, KindSchema, ResourceEmissionPlan, RuntimeCatalogError,
    emits_resource, validates_model_paths,
};
use std::sync::Arc;

pub(super) struct Source<'p, 'a> {
    pub(super) plan: &'p CallablePlan<'a>,
    pub(super) emission: &'p ResourceEmissionPlan,
    pub(super) emits: bool,
}

pub(super) struct Links<'p, 'a> {
    pub(super) schema: &'p KindSchema,
    pub(super) sources: Vec<Source<'p, 'a>>,
    mapped: bool,
}

pub(super) struct Index<'p, 'a>(Vec<Links<'p, 'a>>);

impl<'p, 'a> Index<'p, 'a> {
    pub(super) fn new(
        schemas: &'p [Arc<KindSchema>],
        coverage: &[KindCoverage],
    ) -> Result<Self, RuntimeCatalogError> {
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(schemas.len())
            .map_err(|_| RuntimeCatalogError::Bounds)?;
        entries.extend(schemas.iter().map(|schema| Links {
            schema: schema.as_ref(),
            sources: Vec::new(),
            mapped: false,
        }));
        entries.sort_unstable_by_key(|link| link.schema.kind());
        let mut index = Self(entries);
        for entry in coverage {
            if entry.mapped
                && let Some(kind) = entry.kind.as_ref()
            {
                index
                    .lookup_mut(kind)
                    .ok_or(RuntimeCatalogError::Capability)?
                    .mapped = true;
            }
        }
        if index.0.iter().any(|link| !link.mapped) {
            return Err(RuntimeCatalogError::Capability);
        }
        Ok(index)
    }

    fn position(&self, kind: &Kind) -> Result<usize, RuntimeCatalogError> {
        self.0
            .binary_search_by(|link| link.schema.kind().cmp(kind))
            .map_err(|_| RuntimeCatalogError::Capability)
    }

    fn lookup_mut(&mut self, kind: &Kind) -> Option<&mut Links<'p, 'a>> {
        let Ok(position) = self.position(kind) else {
            return None;
        };
        self.0.get_mut(position)
    }

    pub(super) fn lookup(&self, kind: &Kind) -> Result<&Links<'p, 'a>, RuntimeCatalogError> {
        self.0
            .get(self.position(kind)?)
            .ok_or(RuntimeCatalogError::Capability)
    }

    pub(super) fn add_plans(
        &mut self,
        plans: &'p [CallablePlan<'a>],
    ) -> Result<(), RuntimeCatalogError> {
        for plan in plans {
            self.lookup(plan.kind())?;
            let emits = emits_resource(plan);
            if !emits && !validates_model_paths(plan) {
                continue;
            }
            for emission in plan.resource_emissions().iter() {
                self.add_emission(plan, emission, emits)?;
            }
        }
        Ok(())
    }

    fn add_emission(
        &mut self,
        plan: &'p CallablePlan<'a>,
        emission: &'p ResourceEmissionPlan,
        emits: bool,
    ) -> Result<(), RuntimeCatalogError> {
        self.add_source(emission.kind(), plan, emission, emits)?;
        let Some(classification) = emission.classification() else {
            return Ok(());
        };
        for (_, kind) in &classification.variants {
            self.add_source(kind, plan, emission, emits)?;
        }
        Ok(())
    }

    fn add_source(
        &mut self,
        kind: &Kind,
        plan: &'p CallablePlan<'a>,
        emission: &'p ResourceEmissionPlan,
        emits: bool,
    ) -> Result<(), RuntimeCatalogError> {
        let Some(link) = self.lookup_mut(kind) else {
            return if emits {
                Err(RuntimeCatalogError::Capability)
            } else {
                Ok(())
            };
        };
        if link
            .sources
            .last()
            .is_some_and(|prior| std::ptr::eq(prior.emission, emission))
        {
            return Ok(());
        }
        link.sources
            .try_reserve(1)
            .map_err(|_| RuntimeCatalogError::Bounds)?;
        link.sources.push(Source {
            plan,
            emission,
            emits,
        });
        Ok(())
    }
}

#[test]
fn coverage_is_an_exact_set_not_a_count() -> Result<(), Box<dyn std::error::Error>> {
    use crate::inventory::SqlName;

    let kind = Kind::parse("AWS::Test::Resource")?;
    let schema = KindSchema::new(kind.clone(), SqlName::parse("resources")?, Vec::new())?;
    let schemas = [Arc::new(schema)];
    let mapped = KindCoverage {
        cfn_type: None,
        kind: Some(kind),
        mapped: true,
        reason: None,
        api_only: false,
    };
    let other = KindCoverage {
        kind: Some(Kind::parse("AWS::Test::Other")?),
        ..mapped.clone()
    };
    let skipped = KindCoverage {
        mapped: false,
        ..mapped.clone()
    };
    assert!(Index::new(&schemas, &[mapped.clone(), mapped.clone()]).is_ok());
    for invalid in [
        vec![],
        vec![skipped],
        vec![other.clone()],
        vec![mapped, other],
    ] {
        assert!(matches!(
            Index::new(&schemas, &invalid),
            Err(RuntimeCatalogError::Capability)
        ));
    }
    Ok(())
}
