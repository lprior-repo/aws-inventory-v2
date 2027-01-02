use super::super::{
    PlanParts, RuntimeCatalogError, tags,
    validation::{scalar, text},
};
use crate::catalog::runtime::{
    IdentityBranchPlan, IdentityChoicePlan, IdentityFieldPlan, IdentityLeafPlan, IdentityPart,
    IdentityPlan, IdentityPredicatePlan, ItemPlan, SelectionKind,
};
use crate::catalog::{Operation, Service, Target};
use crate::record::FieldId;

pub(in crate::catalog::runtime::decode::plans) fn validate_item(
    service: &Service<'_>,
    operation: &Operation<'_>,
    items: &ItemPlan,
) -> Result<Target, RuntimeCatalogError> {
    let (path, kind) = match items {
        ItemPlan::Nested {
            parents,
            items: inner_items,
            owner,
        } => {
            return nested_item(service, operation, parents, *inner_items, *owner);
        }
        ItemPlan::Root => return Ok(operation.output()?),
        ItemPlan::Path(path) => {
            let target = tags::resolve(service, operation.output()?, path)?;
            return match tags::target_kind(service, target)? {
                "structure" => Ok(target),
                "list" => tags::shape(service, target)?
                    .element()?
                    .ok_or(RuntimeCatalogError::Capability),
        ItemPlan::Path(_) | ItemPlan::Root(_) => Err(RuntimeCatalogError::Capability),
            };
        }
        ItemPlan::Select { path, kind } => (path, kind),
    };
    let target = tags::resolve(service, operation.output()?, path)?;
    let shape_kind = tags::target_kind(service, target)?;
    match kind {
        SelectionKind::Structure if shape_kind == "structure" => Ok(target),
        SelectionKind::Scalar => {
            scalar(service, target)?;
            Ok(target)
        }
        SelectionKind::List if shape_kind == "list" => tags::shape(service, target)?
            .element()?
            .ok_or(RuntimeCatalogError::Capability),
        SelectionKind::MapKeys if shape_kind == "map" => tags::shape(service, target)?
            .map_key()?
            .ok_or(RuntimeCatalogError::Capability),
        SelectionKind::MapEntries | SelectionKind::MapValues if shape_kind == "map" => {
            tags::shape(service, target)?
                .map_value()?
                .ok_or(RuntimeCatalogError::Capability)
        }
        SelectionKind::Structure
        | SelectionKind::MapKeys
        | SelectionKind::MapValues
        | SelectionKind::MapEntries
        | SelectionKind::List => Err(RuntimeCatalogError::Capability),
    }
}
fn nested_item(
    service: &Service<'_>,
    operation: &Operation<'_>,
    parents: &[FieldId],
    items: FieldId,
    owner: FieldId,
) -> Result<Target, RuntimeCatalogError> {
    let parent_list = tags::resolve(service, operation.output()?, parents)?;
    if tags::target_kind(service, parent_list)? != "list" {
        return Err(RuntimeCatalogError::Capability);
    }
    let parent = tags::shape(service, parent_list)?
        .element()?
        .ok_or(RuntimeCatalogError::Capability)?;
    let parent_shape = tags::shape(service, parent)?;
    if parent_shape.kind()? != "structure" {
        return Err(RuntimeCatalogError::Capability);
    }
    let nested_list = tags::member(&parent_shape, items)?.target;
    if tags::target_kind(service, nested_list)? != "list" {
        return Err(RuntimeCatalogError::Capability);
    }
    let owner_target = tags::member(&parent_shape, owner)?.target;
    if tags::target_kind(service, owner_target)? != "string" {
        return Err(RuntimeCatalogError::Capability);
    }
    let child = tags::shape(service, nested_list)?
        .element()?
        .ok_or(RuntimeCatalogError::Capability)?;
    if tags::target_kind(service, child)? != "structure" {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(child)
}

pub(in crate::catalog::runtime::decode::plans) fn validate_identity(
    parts: &PlanParts<'_>,
) -> Result<(), RuntimeCatalogError> {
    let item = validate_item(&parts.service, &parts.operation, &parts.items)?;
    match &parts.identity {
        IdentityPlan::Choice(IdentityChoicePlan::PreferArn { path, fallback, .. }) => {
            text(&parts.service, tags::resolve(&parts.service, item, path)?)?;
            leaf(parts, item, fallback)
        }
        IdentityPlan::Choice(IdentityChoicePlan::Discriminated(branches)) => branches
            .iter()
            .try_for_each(|branch| validate_branch(parts, item, branch)),
        IdentityPlan::CorrelatedKey(fields) => fields
            .iter()
            .try_for_each(|field| identity_field(parts, item, field)),
        IdentityPlan::MapArn {
            path,
            resource_kind,
            request_url,
            ..
        } => {
            map_text(&parts.service, item, path)?;
            if matches!(
                resource_kind,
                crate::catalog::runtime::ArnResourceKind::SqsQueue
            ) != request_url.is_some()
            {
                return Err(RuntimeCatalogError::Capability);
            }
            request_url.as_ref().map_or(Ok(()), |item_path| {
                text(
                    &parts.service,
                    tags::resolve(&parts.service, parts.operation.input()?, item_path)?,
                )
            })
        }
        IdentityPlan::Arn(_) | IdentityPlan::Template(_) | IdentityPlan::Key(_) => {
            Err(RuntimeCatalogError::Capability)
        }
    }
}

fn validate_branch(
    parts: &PlanParts<'_>,
    item: Target,
    branch: &IdentityBranchPlan,
) -> Result<(), RuntimeCatalogError> {
    match &branch.predicate {
        IdentityPredicatePlan::Present(path) => {
            let member = tags::resolve(&parts.service, item, path)?;
            let digest = matches!(&branch.identity, IdentityLeafPlan::Fields(fields)
                if matches!(fields.as_ref(), [IdentityFieldPlan::SelectedDigest(selected)] if selected == path));
            if !digest || tags::target_kind(parts.service, member)? != "structure" {
                scalar(&parts.service, member)?;
            }
        }
        IdentityPredicatePlan::TextEquals { path, .. } => {
            text(&parts.service, tags::resolve(&parts.service, item, path)?)?;
        }
        IdentityPredicatePlan::RequestTextEquals { path, .. } => text(
            &parts.service,
            tags::resolve(&parts.service, parts.operation.input()?, path)?,
        )?,
    }
    leaf(parts, item, &branch.identity)
}

fn leaf(
    parts: &PlanParts<'_>,
    item: Target,
    leaf: &IdentityLeafPlan,
) -> Result<(), RuntimeCatalogError> {
    match leaf {
        IdentityLeafPlan::Arn(path) => {
            text(&parts.service, tags::resolve(&parts.service, item, path)?)
        }
        IdentityLeafPlan::OwnedArn { path, owner, .. } => {
            text(&parts.service, tags::resolve(&parts.service, item, path)?)?;
            text(&parts.service, tags::resolve(&parts.service, item, owner)?)
        }
        IdentityLeafPlan::Key(paths) => paths.iter().try_for_each(|path| {
            scalar(&parts.service, tags::resolve(&parts.service, item, path)?)
        }),
        IdentityLeafPlan::Template(segments) => segments.iter().try_for_each(|part| match part {
            IdentityPart::Field(path) => {
                scalar(&parts.service, tags::resolve(&parts.service, item, path)?)
            }
            IdentityPart::Literal(_)
            | IdentityPart::Partition
            | IdentityPart::Account
            | IdentityPart::Region => Ok(()),
        }),
        IdentityLeafPlan::Fields(fields) => fields
            .iter()
            .try_for_each(|field| identity_field(parts, item, field)),
    }
}

fn identity_field(
    parts: &PlanParts<'_>,
    item: Target,
    field: &IdentityFieldPlan,
) -> Result<(), RuntimeCatalogError> {
    match field {
        IdentityFieldPlan::Selected(path) => {
            scalar(&parts.service, tags::resolve(&parts.service, item, path)?)
        }
        IdentityFieldPlan::SelectedDigest(path) => {
            digest_target(&parts.service, tags::resolve(&parts.service, item, path)?)
        }
        IdentityFieldPlan::Request(path) => scalar(
            &parts.service,
            tags::resolve(&parts.service, parts.operation.input()?, path)?,
        ),
        IdentityFieldPlan::SelectedArn(path) => {
            text(&parts.service, tags::resolve(&parts.service, item, path)?)
        }
        IdentityFieldPlan::RequestArn(path) => text(
            &parts.service,
            tags::resolve(&parts.service, parts.operation.input()?, path)?,
        ),
        IdentityFieldPlan::SelectedInteger {
            path,
            minimum,
            maximum,
        } => integral(
            &parts.service,
            tags::resolve(&parts.service, item, path)?,
            *minimum,
            *maximum,
        ),
        IdentityFieldPlan::RequestInteger {
            path,
            minimum,
            maximum,
        } => integral(
            &parts.service,
            tags::resolve(&parts.service, parts.operation.input()?, path)?,
            *minimum,
            *maximum,
        ),
        IdentityFieldPlan::SelectedStringList {
            path,
            max_items,
            max_item_bytes,
        } => {
            if !(1..=64).contains(max_items) || !(1..=4096).contains(max_item_bytes) {
                return Err(RuntimeCatalogError::Bounds);
            }
            let shape = tags::shape(parts.service, tags::resolve(&parts.service, item, path)?)?;
            if shape.kind()? != "list" {
                return Err(RuntimeCatalogError::Capability);
            }
            text(
                &parts.service,
                shape.element()?.ok_or(RuntimeCatalogError::Capability)?,
            )
        }
        IdentityFieldPlan::MapValue { path, .. } => map_text(&parts.service, item, path),
        IdentityFieldPlan::Context { .. } => Ok(()),
    }
}

fn map_text(
    service: &Service<'_>,
    item: Target,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    let shape = tags::shape(service, tags::resolve(service, item, path)?)?;
    if shape.kind()? != "map" {
        return Err(RuntimeCatalogError::Capability);
    }
    text(
        service,
        shape.map_key()?.ok_or(RuntimeCatalogError::Capability)?,
    )?;
    text(
        service,
        shape.map_value()?.ok_or(RuntimeCatalogError::Capability)?,
    )
}
fn integral(
    service: &Service<'_>,
    target: Target,
    minimum: i64,
    maximum: i64,
) -> Result<(), RuntimeCatalogError> {
    let (low, high) = match tags::target_kind(service, target)? {
        "byte" => (i64::from(i8::MIN), i64::from(i8::MAX)),
        "short" => (i64::from(i16::MIN), i64::from(i16::MAX)),
        "integer" => (i64::from(i32::MIN), i64::from(i32::MAX)),
        "long" => (i64::MIN, i64::MAX),
        _ => return Err(RuntimeCatalogError::Capability),
    };
    if minimum <= maximum && minimum >= low && maximum <= high {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Bounds)
    }
}

fn digest_target(service: &Service<'_>, target: Target) -> Result<(), RuntimeCatalogError> {
    if matches!(
        tags::target_kind(service, target)?,
        "string"
            | "enum"
            | "intEnum"
            | "boolean"
            | "byte"
            | "short"
            | "integer"
            | "long"
            | "float"
            | "double"
            | "bigInteger"
            | "bigDecimal"
            | "blob"
            | "timestamp"
            | "structure"
            | "union"
            | "list"
            | "map"
    ) {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

pub(in crate::catalog::runtime::decode::plans) fn validate_projection(
    parts: &PlanParts<'_>,
) -> Result<(), RuntimeCatalogError> {
    let item = validate_item(&parts.service, &parts.operation, &parts.items)?;
    let groups = [
        (&parts.context_projection.selected, item, true),
        (
            &parts.context_projection.response,
            parts.operation.output()?,
            false,
        ),
        (
            &parts.context_projection.request,
            parts.operation.input()?,
            false,
        ),
    ];
    groups
        .into_iter()
        .try_for_each(|(paths, root, selected_namespace)| {
            paths.iter().enumerate().try_for_each(|(index, path)| {
                validate_unique_path(paths, index, path)?;
                validate_projection_path(parts, path, root, selected_namespace)
            })
        })
}

fn validate_unique_path(
    paths: &[Box<[FieldId]>],
    index: usize,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    if paths.iter().take(index).any(|prior| prior.as_ref() == path) {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}

fn validate_projection_path(
    parts: &PlanParts<'_>,
    path: &[FieldId],
    root: Target,
    selected_namespace: bool,
) -> Result<(), RuntimeCatalogError> {
    let target = tags::resolve(&parts.service, root, path)?;
    scalar(&parts.service, target)?;
    validate_protected_path(parts, path, selected_namespace)
}

fn validate_protected_path(
    parts: &PlanParts<'_>,
    path: &[FieldId],
    selected_namespace: bool,
) -> Result<(), RuntimeCatalogError> {
    let Some(projection) = &parts.projection else {
        return Ok(());
    };
    let protected = projection.protected_path();
    let normalized = if selected_namespace {
        Some(path)
    } else {
        match &parts.items {
            ItemPlan::Root | ItemPlan::Nested { .. } => Some(path),
            ItemPlan::Path(prefix) | ItemPlan::Select { path: prefix, .. } => {
                path.strip_prefix(prefix.as_ref())
            }
        }
    };
    if normalized.is_some_and(|item_path| {
        item_path.starts_with(protected) || protected.starts_with(item_path)
    }) {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}
