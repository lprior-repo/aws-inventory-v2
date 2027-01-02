use super::{CallablePlan, RuntimeCatalogError, tags};
use crate::{
    catalog::{
        Service, Target,
        runtime::{
            Emission, KindCoverage, KindNamePath, PlanPurpose, RelationshipPlan,
            ResourceEmissionPlan, ResourceProjectionPlan,
        },
    },
    inventory::{Kind, KindSchema, ScalarType},
    record::FieldId,
};
mod index;
use index::{Index, Links, Source};
use std::sync::Arc;

impl CallablePlan<'_> {
    pub fn supports_relationship(
        &self,
        relation: &RelationshipPlan,
    ) -> Result<bool, RuntimeCatalogError> {
        if !emits_resource(self) {
            return Ok(false);
        }
        self.resource_emissions()
            .iter()
            .try_fold(false, |found, emission| {
                supports_emission(self, emission, relation).map(|supported| found || supported)
            })
    }
}

fn supports_emission(
    plan: &CallablePlan<'_>,
    emission: &ResourceEmissionPlan,
    relation: &RelationshipPlan,
) -> Result<bool, RuntimeCatalogError> {
    if !emission.emits_kind(&relation.source_kind) {
        return Ok(false);
    }
    if relation.source == crate::catalog::runtime::RelationSource::Parent {
        return Ok(true);
    }
    if !supports_source(
        plan,
        emission,
        relation.source,
        &relation.source_path,
        relation.components.is_empty(),
    )? {
        return Ok(false);
    }
    if let Some(guard) = &relation.guard
        && !supports_source(plan, emission, guard.source, &guard.path, false)?
    {
        return Ok(false);
    }
    relation
        .components
        .iter()
        .try_fold(true, |supported, component| {
            supports_source(
                plan,
                emission,
                component.source,
                &component.source_path,
                false,
            )
            .map(|present| supported && present)
        })
}

fn supports_source(
    plan: &CallablePlan<'_>,
    emission: &ResourceEmissionPlan,
    source: crate::catalog::runtime::RelationSource,
    path: &[FieldId],
    allow_list: bool,
) -> Result<bool, RuntimeCatalogError> {
    use crate::catalog::runtime::RelationSource;
    let target = match source {
        RelationSource::SelectedOutput => {
            if matches!(emission.projection(), Some(ResourceProjectionPlan::IamTrustSummary { path: protected }) if protected.as_ref() == path)
            {
                return Err(RuntimeCatalogError::Capability);
            }
            tags::selected_item(plan.service(), plan.operation(), emission.items())?
        }
        RelationSource::Request => plan.operation().input()?,
        RelationSource::Parent => return Ok(true),
    };
    match optional_target(plan.service(), target, path)? {
        None => Ok(false),
        Some(present_target)
            if scalar_matches(
                tags::target_kind(plan.service(), present_target)?,
                ScalarType::Text,
            ) || (allow_list && relationship_text(plan.service(), present_target)?) =>
        {
            Ok(true)
        }
        Some(_) => Err(RuntimeCatalogError::Capability),
    }
}

pub(in crate::catalog::runtime::decode) fn validate(
    plans: &[CallablePlan<'_>],
    schemas: &[Arc<KindSchema>],
    names: &[KindNamePath],
    relations: &[RelationshipPlan],
    coverage: &[KindCoverage],
) -> Result<(), RuntimeCatalogError> {
    let mut index = Index::new(schemas, coverage)?;
    index.add_plans(plans)?;
    for name in names {
        index.lookup(&name.kind)?;
    }
    for relation in relations {
        index.lookup(&relation.source_kind)?;
        for kind in &relation.target_kinds {
            index.lookup(kind)?;
        }
    }
    let check_schemas = |slice: &[Arc<KindSchema>]| -> Result<(), RuntimeCatalogError> {
        for schema in slice {
            let link = index.lookup(schema.kind())?;
            for column in schema.columns() {
                validate_path_indexed(&link.sources, column.path(), column.scalar())?;
            }
        }
        Ok(())
    };
    let check_names = || -> Result<(), RuntimeCatalogError> {
        for name in names {
            let link = index.lookup(&name.kind)?;
            column_link(link.schema, &name.path)?;
            validate_path_indexed(&link.sources, &name.path, ScalarType::Text)?;
        }
        Ok(())
    };
    let check_relations = || {
        relations
            .iter()
            .try_for_each(|relation| validate_relation(&index, relation))
    };
    let parallel = schemas.len() >= 64
        && std::thread::available_parallelism().is_ok_and(|count| count.get() > 1);
    if parallel {
        let (left, right) = schemas.split_at(usize::midpoint(0, schemas.len()));
        let (r_left, r_right, r_names, r_rels) = std::thread::scope(|scope| {
            let right_schemas = super::super::schedule(scope, true, || check_schemas(right));
            let names_job = super::super::schedule(scope, true, check_names);
            let relations_job = super::super::schedule(scope, true, check_relations);
            (
                check_schemas(left),
                right_schemas(),
                names_job(),
                relations_job(),
            )
        });
        r_left?;
        r_right?;
        r_names?;
        r_rels?;
    } else {
        check_schemas(schemas)?;
        check_names()?;
        check_relations()?;
    }
    Ok(())
}

fn validate_relation(
    index: &Index<'_, '_>,
    relation: &RelationshipPlan,
) -> Result<(), RuntimeCatalogError> {
    let supported = index
        .lookup(&relation.source_kind)?
        .sources
        .iter()
        .filter(|source| source.emits)
        .try_fold(false, |found, source| {
            supports_emission(source.plan, source.emission, relation)
                .map(|supported| found || supported)
        })?;
    if !supported {
        return Err(RuntimeCatalogError::Capability);
    }
    for kind in &relation.target_kinds {
        let target = index.lookup(kind)?;
        validate_target(target, relation.target_mode, &relation.target_path)?;
        for component in &relation.components {
            validate_target(target, component.target_mode, &component.target_path)?;
        }
    }
    Ok(())
}

fn validate_target(
    link: &Links<'_, '_>,
    mode: crate::catalog::runtime::RelationTargetMode,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    use crate::catalog::runtime::RelationTargetMode;
    match mode {
        RelationTargetMode::SelectedFields | RelationTargetMode::SelectedRootText => {
            column_link(link.schema, path)?;
            validate_path_indexed(&link.sources, path, ScalarType::Text)
        }
        RelationTargetMode::CanonicalId => Ok(()),
        RelationTargetMode::BoundContextFields | RelationTargetMode::BoundContextRootText => {
            validate_request_path(&link.sources, path)
        }
    }
}

fn column_link(schema: &KindSchema, path: &[FieldId]) -> Result<(), RuntimeCatalogError> {
    if schema
        .columns()
        .iter()
        .any(|column| column.path() == path && column.scalar() == ScalarType::Text)
    {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn emits_resource(plan: &CallablePlan<'_>) -> bool {
    has_model_emission(plan, |emission| emission == Emission::EmitMetadata)
}

fn validates_model_paths(plan: &CallablePlan<'_>) -> bool {
    has_model_emission(plan, |emission| emission != Emission::DiscoveryOnly)
}

fn has_model_emission(plan: &CallablePlan<'_>, predicate: impl Fn(Emission) -> bool) -> bool {
    !matches!(
        plan.purpose(),
        PlanPurpose::TagEndpoint(_) | PlanPurpose::EndpointDiscovery
    ) && plan
        .execution_scopes()
        .any(|branch| predicate(plan.effective_emission(branch)))
}

#[cfg(test)]
fn validate_path(
    plans: &[CallablePlan<'_>],
    kind: &Kind,
    path: &[FieldId],
    scalar: ScalarType,
) -> Result<(), RuntimeCatalogError> {
    let sources = plans
        .iter()
        .filter(|plan| validates_model_paths(plan))
        .flat_map(|plan| {
            plan.resource_emissions()
                .iter()
                .filter(|emission| emission.emits_kind(kind))
                .map(move |emission| Source {
                    plan,
                    emission,
                    emits: emits_resource(plan),
                })
        })
        .collect::<Vec<_>>();
    validate_path_indexed(&sources, path, scalar)
}

fn validate_path_indexed(
    sources: &[Source<'_, '_>],
    path: &[FieldId],
    scalar: ScalarType,
) -> Result<(), RuntimeCatalogError> {
    let found = sources
        .iter()
        .try_fold(false, |found, &Source { plan, emission, .. }| {
            check_source(emission, path)?;
            Ok::<_, RuntimeCatalogError>(check_target(plan, emission, path, scalar)? || found)
        })?;
    if found {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn check_source(
    emission: &ResourceEmissionPlan,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    if matches!(emission.projection(), Some(ResourceProjectionPlan::IamTrustSummary { path: protected }) if protected.as_ref() == path)
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}

fn check_target(
    plan: &CallablePlan<'_>,
    emission: &ResourceEmissionPlan,
    path: &[FieldId],
    scalar: ScalarType,
) -> Result<bool, RuntimeCatalogError> {
    let item = tags::selected_item(plan.service(), plan.operation(), emission.items())?;
    if path.is_empty() && tags::target_kind(plan.service(), item)? == "structure" {
        return Ok(false);
    }
    let Some(target) = optional_target(plan.service(), item, path)? else {
        return Ok(false);
    };
    if !scalar_matches(tags::target_kind(plan.service(), target)?, scalar) {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(true)
}

fn validate_request_path(
    sources: &[Source<'_, '_>],
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    let found = sources.iter().try_fold(false, |found, source| {
        let plan = source.plan;
        match optional_target(plan.service(), plan.operation().input()?, path)? {
            None => Ok(found),
            Some(target) if request_text_target(plan, target)? => Ok(true),
            Some(_) => Err(RuntimeCatalogError::Capability),
        }
    })?;
    if found {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn request_text_target(
    plan: &CallablePlan<'_>,
    target: Target,
) -> Result<bool, RuntimeCatalogError> {
    Ok(scalar_matches(
        tags::target_kind(plan.service(), target)?,
        ScalarType::Text,
    ))
}

fn relationship_text<'a>(
    service_input: impl std::borrow::Borrow<Service<'a>>,
    target: Target,
) -> Result<bool, RuntimeCatalogError> {
    let service = service_input.borrow();
    if scalar_matches(tags::target_kind(service, target)?, ScalarType::Text) {
        return Ok(true);
    }
    let shape = tags::shape(service, target)?;
    if shape.kind()? != "list" {
        return Ok(false);
    }
    let element = shape.element()?.ok_or(RuntimeCatalogError::Capability)?;
    Ok(scalar_matches(
        tags::target_kind(service, element)?,
        ScalarType::Text,
    ))
}

fn optional_target<'a>(
    service_input: impl std::borrow::Borrow<Service<'a>>,
    mut target: Target,
    path: &[FieldId],
) -> Result<Option<Target>, RuntimeCatalogError> {
    let service = service_input.borrow();
    if path.len() > 8 {
        return Err(RuntimeCatalogError::Bounds);
    }
    for id in path {
        let Some(next) = optional_step(service, target, *id)? else {
            return Ok(None);
        };
        target = next;
    }
    Ok(Some(target))
}

fn optional_step(
    service: &Service<'_>,
    mut target: Target,
    id: FieldId,
) -> Result<Option<Target>, RuntimeCatalogError> {
    match tags::target_kind(service, target)? {
        "string" | "enum" | "intEnum" | "boolean" | "byte" | "short" | "integer" | "long"
        | "float" | "double" | "bigInteger" | "bigDecimal" | "timestamp" | "blob" | "map" => {
            return Ok(None);
        }
        "structure" | "union" => {}
        "list" => {
            let element = tags::shape(service, target)?
                .element()?
                .ok_or(RuntimeCatalogError::Capability)?;
            if tags::target_kind(service, element)? != "structure" {
                return Err(RuntimeCatalogError::Capability);
            }
            target = element;
        }
        _ => return Err(RuntimeCatalogError::Capability),
    }
    let shape = tags::shape(service, target)?;
    let Some(member) = tags::optional_member(&shape, id)? else {
        return Ok(None);
    };
    Ok(Some(member.target))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::runtime::test_support as base_catalog;
    use crate::{
        catalog::{
            Target,
            runtime::{RelationSource, RuntimeCatalog},
        },
        inventory::Kind,
        record::FieldId,
    };
    use std::error::Error;

    fn named_path(
        service: Service<'_>,
        mut target: Target,
        names: &[&str],
    ) -> Result<Vec<FieldId>, Box<dyn Error>> {
        let mut path = Vec::with_capacity(names.len());
        for name in names {
            if path.len() >= 8 {
                return Err(RuntimeCatalogError::Bounds.into());
            }
            let (id, next) = named_step(service, target, name)?;
            path.push(id);
            target = next;
        }
        Ok(path)
    }

    fn named_step(
        service: Service<'_>,
        mut target: Target,
        name: &str,
    ) -> Result<(FieldId, Target), Box<dyn Error>> {
        if tags::target_kind(service, target)? == "list" {
            let element = tags::shape(service, target)?
                .element()?
                .ok_or(RuntimeCatalogError::Capability)?;
            if tags::target_kind(service, element)? != "structure" {
                return Err(RuntimeCatalogError::Capability.into());
            }
            target = element;
        }
        let shape = tags::shape(service, target)?;
        let member = shape
            .members()?
            .try_fold(None, |found, candidate| {
                let resolved_candidate = candidate?;
                if resolved_candidate.name()? != name {
                    return Ok::<_, crate::catalog::CatalogError>(found);
                }
                if found.is_some() {
                    return Err(crate::catalog::CatalogError::Reference);
                }
                Ok(Some(resolved_candidate))
            })?
            .ok_or(RuntimeCatalogError::Capability)?;
        Ok((member.id, member.target))
    }

    fn describe_instances() -> Result<(RuntimeCatalog<'static>, Kind, Vec<FieldId>), Box<dyn Error>>
    {
        let catalog = RuntimeCatalog::from_bytes(base_catalog::base()?)?;
        let plan = catalog
            .lookup("ec2", "DescribeInstances")
            .ok_or("missing EC2 DescribeInstances plan")?;
        let kind = Kind::parse("AWS::EC2::Instance")?;
        let emission = plan
            .resource_emissions()
            .iter()
            .find(|emission| emission.kind() == &kind)
            .ok_or("missing EC2 instance emission")?;
        let item = tags::selected_item(plan.service(), plan.operation(), emission.items())?;
        let path = named_path(
            plan.service(),
            item,
            &["BlockDeviceMappings", "Ebs", "VolumeId"],
        )?;
        assert_eq!(path.len(), 3);
        Ok((catalog, kind, path))
    }

    fn emitted_item(plan: &CallablePlan<'_>, kind: &Kind) -> Result<Target, Box<dyn Error>> {
        let emission = plan
            .resource_emissions()
            .iter()
            .find(|emission| emission.kind() == kind)
            .ok_or("missing EC2 instance emission")?;
        Ok(tags::selected_item(
            plan.service(),
            plan.operation(),
            emission.items(),
        )?)
    }

    fn field_named(
        service: &Service<'_>,
        target: Target,
        name: &str,
    ) -> Result<FieldId, Box<dyn Error>> {
        named_path(*service, target, &[name])?
            .into_iter()
            .next()
            .ok_or_else(|| RuntimeCatalogError::Capability.into())
    }

    fn relation_for(
        catalog: &RuntimeCatalog<'_>,
        kind: &Kind,
        source: RelationSource,
        path: Vec<FieldId>,
    ) -> Result<crate::catalog::runtime::RelationshipPlan, Box<dyn Error>> {
        let mut relation = catalog
            .relationships()
            .first()
            .cloned()
            .ok_or("catalog has no relationships")?;
        relation.source_kind = kind.clone();
        relation.source = source;
        relation.source_path = path.into_boxed_slice();
        relation.guard = None;
        relation.components = Box::new([]);
        Ok(relation)
    }

    #[test]
    fn describe_instances_accepts_nested_structure_list_relation_source()
    -> Result<(), Box<dyn Error>> {
        let (catalog, kind, path) = describe_instances()?;
        let plan = catalog
            .lookup("ec2", "DescribeInstances")
            .ok_or("missing EC2 DescribeInstances plan")?;
        assert!(validate_path(catalog.plans(), &kind, &path, ScalarType::Text).is_ok());
        assert!(matches!(
            validate_path(catalog.plans(), &kind, &path, ScalarType::Integer),
            Err(RuntimeCatalogError::Capability)
        ));
        assert!(plan.supports_relationship(&relation_for(
            &catalog,
            &kind,
            RelationSource::SelectedOutput,
            path,
        )?)?);
        Ok(())
    }

    #[test]
    fn describe_instances_rejects_invalid_nested_scalar_and_unsupported_intermediates()
    -> Result<(), Box<dyn Error>> {
        let (catalog, kind, mut valid_path) = describe_instances()?;
        let plan = catalog
            .lookup("ec2", "DescribeInstances")
            .ok_or("missing EC2 DescribeInstances plan")?;
        let missing = FieldId::new(u32::MAX)?;
        let mut missing_path = named_path(
            plan.service(),
            emitted_item(plan, &kind)?,
            &["BlockDeviceMappings"],
        )?;
        missing_path.push(missing);
        assert!(!plan.supports_relationship(&relation_for(
            &catalog,
            &kind,
            RelationSource::SelectedOutput,
            missing_path,
        )?)?);
        valid_path.push(missing);
        assert!(!plan.supports_relationship(&relation_for(
            &catalog,
            &kind,
            RelationSource::SelectedOutput,
            valid_path,
        )?)?);

        let item = emitted_item(plan, &kind)?;
        let scalar = field_named(&plan.service(), item, "InstanceId")?;
        assert!(!plan.supports_relationship(&relation_for(
            &catalog,
            &kind,
            RelationSource::SelectedOutput,
            vec![scalar, missing],
        )?)?);

        let request = plan.operation().input()?;
        let scalar_list = field_named(&plan.service(), request, "InstanceIds")?;
        assert!(matches!(
            plan.supports_relationship(&relation_for(
                &catalog,
                &kind,
                RelationSource::Request,
                vec![scalar_list, missing],
            )?),
            Err(RuntimeCatalogError::Capability)
        ));
        Ok(())
    }

    #[test]
    fn relationship_text_keeps_scalar_and_text_list_terminals() -> Result<(), Box<dyn Error>> {
        let (catalog, kind, _) = describe_instances()?;
        let plan = catalog
            .lookup("ec2", "DescribeInstances")
            .ok_or("missing EC2 DescribeInstances plan")?;
        let request = plan.operation().input()?;
        let ids = field_named(&plan.service(), request, "InstanceIds")?;
        let target = optional_target(plan.service(), request, &[ids])?
            .ok_or(RuntimeCatalogError::Capability)?;
        assert!(relationship_text(plan.service(), target)?);
        assert!(plan.supports_relationship(&relation_for(
            &catalog,
            &kind,
            RelationSource::Request,
            vec![ids],
        )?)?);
        let item = emitted_item(plan, &kind)?;
        let volume_id = field_named(&plan.service(), item, "InstanceId")?;
        let resolved_target = optional_target(plan.service(), item, &[volume_id])?
            .ok_or(RuntimeCatalogError::Capability)?;
        assert!(relationship_text(plan.service(), resolved_target)?);
        assert!(plan.supports_relationship(&relation_for(
            &catalog,
            &kind,
            RelationSource::SelectedOutput,
            vec![volume_id],
        )?)?);
        Ok(())
    }
}

fn scalar_matches(kind: &str, scalar: ScalarType) -> bool {
    match scalar {
        ScalarType::Text => matches!(kind, "string" | "enum"),
        ScalarType::Bool => kind == "boolean",
        ScalarType::Integer => matches!(kind, "byte" | "short" | "integer" | "long" | "intEnum"),
        ScalarType::Real => matches!(kind, "float" | "double" | "bigDecimal"),
        ScalarType::Blob => kind == "blob",
        ScalarType::Timestamp => kind == "timestamp",
    }
}
