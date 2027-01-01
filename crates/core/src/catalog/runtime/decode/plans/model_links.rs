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
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

type Sources<'p, 'a> = HashMap<&'p Kind, Vec<(&'p CallablePlan<'a>, &'p ResourceEmissionPlan)>>;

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
        Some(target)
            if scalar_matches(tags::target_kind(plan.service(), target)?, ScalarType::Text)
                || (allow_list && relationship_text(plan.service(), target)?) =>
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
    let mut schema_map: HashMap<&Kind, &KindSchema> = HashMap::new();
    schema_map
        .try_reserve(schemas.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for schema in schemas {
        schema_map.insert(schema.kind(), schema.as_ref());
    }
    let mut mapped_coverage: HashSet<&Kind> = HashSet::new();
    mapped_coverage
        .try_reserve(coverage.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for entry in coverage {
        if entry.mapped
            && let Some(kind) = entry.kind.as_ref()
        {
            mapped_coverage.insert(kind);
        }
    }
    let mut sources = Sources::new();
    sources
        .try_reserve(schemas.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    let mut model_emitters = Sources::new();
    model_emitters
        .try_reserve(schemas.len())
        .map_err(|_| RuntimeCatalogError::Bounds)?;
    for plan in plans {
        let emits = emits_resource(plan);
        let validates = validates_model_paths(plan);
        if !emits && !validates {
            continue;
        }
        for emission in plan.resource_emissions().iter() {
            if emits {
                linked(emission.kind(), &schema_map, &mapped_coverage)?;
                push_unique_emission(&mut sources, emission.kind(), plan, emission);
            }
            if validates {
                push_unique_emission(&mut model_emitters, emission.kind(), plan, emission);
            }
            if let Some(classification) = emission.classification() {
                for (_, kind) in classification.variants.iter() {
                    if emits {
                        linked(kind, &schema_map, &mapped_coverage)?;
                        push_unique_emission(&mut sources, kind, plan, emission);
                    }
                    if validates {
                        push_unique_emission(&mut model_emitters, kind, plan, emission);
                    }
                }
            }
        }
    }
    let check_schemas = |slice: &[Arc<KindSchema>]| -> Result<(), RuntimeCatalogError> {
        for schema in slice {
            for column in schema.columns() {
                validate_path_indexed(
                    &model_emitters,
                    schema.kind(),
                    column.path(),
                    column.scalar(),
                )?;
            }
        }
        Ok(())
    };
    let check_names = || -> Result<(), RuntimeCatalogError> {
        for name in names {
            column_link(&schema_map, &name.kind, &name.path)?;
            validate_path_indexed(&model_emitters, &name.kind, &name.path, ScalarType::Text)?;
        }
        Ok(())
    };
    let check_relations = || -> Result<(), RuntimeCatalogError> {
        for relation in relations {
            let supported = sources
                .get(&relation.source_kind)
                .into_iter()
                .flatten()
                .try_fold(false, |found, (plan, emission)| {
                    supports_emission(plan, emission, relation).map(|supported| found || supported)
                })?;
            if !supported {
                return Err(RuntimeCatalogError::Capability);
            }
            for kind in relation.target_kinds.iter() {
                linked(kind, &schema_map, &mapped_coverage)?;
                validate_target(
                    &model_emitters,
                    &schema_map,
                    kind,
                    relation.target_mode,
                    &relation.target_path,
                )?;
                for component in relation.components.iter() {
                    validate_target(
                        &model_emitters,
                        &schema_map,
                        kind,
                        component.target_mode,
                        &component.target_path,
                    )?;
                }
            }
        }
        Ok(())
    };
    let workers = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    if workers >= 2 && schemas.len() >= 64 {
        let mid = schemas.len() / 2;
        let (left, right) = schemas.split_at(mid);
        let (r_left, r_right, r_names, r_rels) = std::thread::scope(|scope| {
            let h_right = scope.spawn(|| check_schemas(right));
            let h_names = scope.spawn(check_names);
            let h_rels = scope.spawn(check_relations);
            let r_left = check_schemas(left);
            (
                r_left,
                h_right
                    .join()
                    .unwrap_or(Err(RuntimeCatalogError::Capability)),
                h_names
                    .join()
                    .unwrap_or(Err(RuntimeCatalogError::Capability)),
                h_rels
                    .join()
                    .unwrap_or(Err(RuntimeCatalogError::Capability)),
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

fn push_unique_emission<'p, 'a>(
    map: &mut Sources<'p, 'a>,
    kind: &'p Kind,
    plan: &'p CallablePlan<'a>,
    emission: &'p ResourceEmissionPlan,
) {
    let matches = map.entry(kind).or_default();
    if !matches
        .last()
        .is_some_and(|(_, previous)| std::ptr::eq(*previous, emission))
    {
        matches.push((plan, emission));
    }
}

fn validate_target(
    model_emitters: &Sources<'_, '_>,
    schemas: &HashMap<&Kind, &KindSchema>,
    kind: &Kind,
    mode: crate::catalog::runtime::RelationTargetMode,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    use crate::catalog::runtime::RelationTargetMode;
    match mode {
        RelationTargetMode::SelectedFields | RelationTargetMode::SelectedRootText => {
            column_link(schemas, kind, path)?;
            validate_path_indexed(model_emitters, kind, path, ScalarType::Text)
        }
        RelationTargetMode::CanonicalId => Ok(()),
        RelationTargetMode::BoundContextFields | RelationTargetMode::BoundContextRootText => {
            validate_request_path(model_emitters, kind, path)
        }
    }
}

fn linked(
    kind: &Kind,
    schemas: &HashMap<&Kind, &KindSchema>,
    coverage: &HashSet<&Kind>,
) -> Result<(), RuntimeCatalogError> {
    if schemas.contains_key(kind) && coverage.contains(kind) {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn column_link(
    schemas: &HashMap<&Kind, &KindSchema>,
    kind: &Kind,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    if schemas.get(kind).is_some_and(|schema| {
        schema
            .columns()
            .iter()
            .any(|column| column.path() == path && column.scalar() == ScalarType::Text)
    }) {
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
    let mut model_emitters = Sources::new();
    for plan in plans.iter().filter(|plan| validates_model_paths(plan)) {
        for emission in plan.resource_emissions().iter() {
            push_unique_emission(&mut model_emitters, emission.kind(), plan, emission);
            if let Some(classification) = emission.classification() {
                for (_, variant_kind) in classification.variants.iter() {
                    push_unique_emission(&mut model_emitters, variant_kind, plan, emission);
                }
            }
        }
    }
    validate_path_indexed(&model_emitters, kind, path, scalar)
}

fn validate_path_indexed(
    model_emitters: &Sources<'_, '_>,
    kind: &Kind,
    path: &[FieldId],
    scalar: ScalarType,
) -> Result<(), RuntimeCatalogError> {
    let mut found = false;
    for &(plan, emission) in model_emitters.get(kind).into_iter().flatten() {
        if matches!(emission.projection(), Some(ResourceProjectionPlan::IamTrustSummary { path: protected }) if protected.as_ref() == path)
        {
            return Err(RuntimeCatalogError::Capability);
        }
        let item = tags::selected_item(plan.service(), plan.operation(), emission.items())?;
        if path.is_empty() && tags::target_kind(plan.service(), item)? == "structure" {
            continue;
        }
        if let Some(target) = optional_target(plan.service(), item, path)? {
            found = true;
            if !scalar_matches(tags::target_kind(plan.service(), target)?, scalar) {
                return Err(RuntimeCatalogError::Capability);
            }
        }
    }
    if found {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn validate_request_path(
    model_emitters: &Sources<'_, '_>,
    kind: &Kind,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    let found =
        model_emitters
            .get(kind)
            .into_iter()
            .flatten()
            .try_fold(false, |found, &(plan, _)| {
                match optional_target(plan.service(), plan.operation().input()?, path)? {
                    None => Ok(found),
                    Some(target)
                        if scalar_matches(
                            tags::target_kind(plan.service(), target)?,
                            ScalarType::Text,
                        ) =>
                    {
                        Ok(true)
                    }
                    Some(_) => Err(RuntimeCatalogError::Capability),
                }
            })?;
    if found {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn relationship_text(service: Service<'_>, target: Target) -> Result<bool, RuntimeCatalogError> {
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

fn optional_target(
    service: Service<'_>,
    mut target: Target,
    path: &[FieldId],
) -> Result<Option<Target>, RuntimeCatalogError> {
    if path.len() > 8 {
        return Err(RuntimeCatalogError::Bounds);
    }
    let mut remaining = path.iter().peekable();
    while remaining.peek().is_some() {
        match tags::target_kind(service, target)? {
            "string" | "enum" | "intEnum" | "boolean" | "byte" | "short" | "integer" | "long"
            | "float" | "double" | "bigInteger" | "bigDecimal" | "timestamp" | "blob" => {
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
                continue;
            }
            _ => return Err(RuntimeCatalogError::Capability),
        }
        let shape = tags::shape(service, target)?;
        let id = remaining.next().ok_or(RuntimeCatalogError::Bounds)?;
        let Some(next) = tags::optional_member(shape, *id)?.map(|member| member.target) else {
            return Ok(None);
        };
        target = next;
    }
    Ok(Some(target))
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
                    let candidate = candidate?;
                    if candidate.name()? != *name {
                        return Ok::<_, crate::catalog::CatalogError>(found);
                    }
                    if found.is_some() {
                        return Err(crate::catalog::CatalogError::Reference);
                    }
                    Ok(Some(candidate))
                })?
                .ok_or(RuntimeCatalogError::Capability)?;
            path.push(member.id);
            target = member.target;
        }
        Ok(path)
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
        service: Service<'_>,
        target: Target,
        name: &str,
    ) -> Result<FieldId, Box<dyn Error>> {
        named_path(service, target, &[name])?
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
        let scalar = field_named(plan.service(), item, "InstanceId")?;
        assert!(!plan.supports_relationship(&relation_for(
            &catalog,
            &kind,
            RelationSource::SelectedOutput,
            vec![scalar, missing],
        )?)?);

        let request = plan.operation().input()?;
        let scalar_list = field_named(plan.service(), request, "InstanceIds")?;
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
        let ids = field_named(plan.service(), request, "InstanceIds")?;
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
        let volume_id = field_named(plan.service(), item, "InstanceId")?;
        let target = optional_target(plan.service(), item, &[volume_id])?
            .ok_or(RuntimeCatalogError::Capability)?;
        assert!(relationship_text(plan.service(), target)?);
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
