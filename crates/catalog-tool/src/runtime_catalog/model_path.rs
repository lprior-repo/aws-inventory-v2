mod emission;
mod validation;
mod validation_context;
use super::RuntimeCatalogCompileError;
pub(super) use emission::active_kind;
use inventory_core::{
    catalog::{Service, Shape, Target},
    record::FieldId,
};
use std::borrow::Borrow;
pub(super) use validation::validate_reviewed_paths;
pub(super) use validation_context::ValidationContext;

pub(super) fn map_path_error<T>(
    path: &str,
    result: Result<T, RuntimeCatalogCompileError>,
) -> Result<T, RuntimeCatalogCompileError> {
    result.map_err(|error| error.with_path_context(|_| RuntimeCatalogCompileError::path(path)))
}

pub(super) fn resolve<'a>(
    service: impl Borrow<Service<'a>>,
    target: Target,
    path: &str,
) -> Result<(Vec<FieldId>, Target), RuntimeCatalogCompileError> {
    let segments = path.split('.').take(9).collect::<Vec<_>>();
    if segments.iter().any(|part| part.is_empty()) {
        return Err(RuntimeCatalogCompileError::path(path));
    }
    resolve_segments(service.borrow(), target, path, &segments)
        .map(|(fields, terminal)| (fields, terminal.target))
}

pub(super) fn terminal_member<'a>(
    service: Service<'a>,
    target: Target,
    path: &str,
) -> Result<(Vec<FieldId>, inventory_core::catalog::Member<'a>), RuntimeCatalogCompileError> {
    let segments = path.split('.').take(9).collect::<Vec<_>>();
    resolve_segments(&service, target, path, &segments)
}

fn resolve_segments<'a>(
    service: &Service<'a>,
    mut target: Target,
    path: &str,
    segments: &[&str],
) -> Result<(Vec<FieldId>, inventory_core::catalog::Member<'a>), RuntimeCatalogCompileError> {
    if segments.len() > 8 {
        return Err(RuntimeCatalogCompileError::path(path));
    }
    let (last, prefix) = segments
        .split_last()
        .ok_or_else(|| RuntimeCatalogCompileError::path(path))?;
    let lookup = |root, segment: &str| {
        let result = shape_for(service, root).and_then(|shape| member(&shape, segment));
        match result {
            Err(RuntimeCatalogCompileError::Path { .. }) => {
                Err(RuntimeCatalogCompileError::path(path))
            }
            Ok(found) => Ok(found),
            Err(error) => Err(error),
        }
    };
    let mut fields = Vec::with_capacity(segments.len());
    for segment in prefix {
        let current = lookup(target, segment)?;
        fields.push(current.id);
        target = current.target;
    }
    let terminal = lookup(target, last)?;
    fields.push(terminal.id);
    Ok((fields, terminal))
}

pub(super) fn optional_resolve(
    service: Service<'_>,
    mut target: Target,
    path: &str,
) -> Result<Option<Target>, RuntimeCatalogCompileError> {
    let mut count = 0usize;
    for segment in path.split('.') {
        count = count
            .checked_add(1)
            .ok_or_else(|| RuntimeCatalogCompileError::path(path))?;
        if count > 8 || segment.is_empty() {
            return Err(RuntimeCatalogCompileError::path(path));
        }
        let Some(next) = optional_member(&service, target, segment)? else {
            return Ok(None);
        };
        target = next;
    }
    Ok(Some(target))
}

fn optional_member(
    service: &Service<'_>,
    mut target: Target,
    segment: &str,
) -> Result<Option<Target>, RuntimeCatalogCompileError> {
    if kind(service, target)? == "list" {
        let element = list_element(service, target)?;
        if kind(service, element)? != "structure" {
            return Err(RuntimeCatalogCompileError::path(
                "optional_resolve list element is not a structure",
            ));
        }
        target = element;
    }
    match kind(service, target)? {
        "string" | "enum" | "intEnum" | "boolean" | "byte" | "short" | "integer" | "long"
        | "float" | "double" | "bigInteger" | "bigDecimal" | "timestamp" | "blob" => {
            return Ok(None);
        }
        "structure" | "union" => {}
        kind => {
            return Err(RuntimeCatalogCompileError::path(format!(
                "optional_resolve kind {kind}"
            )));
        }
    }
    shape_for(service, target)?
        .members()?
        .try_fold(None, |found, candidate| {
            let resolved_candidate = candidate?;
            if resolved_candidate.name()? == segment {
                Ok(Some(resolved_candidate.target))
            } else {
                Ok(found)
            }
        })
        .map_err(RuntimeCatalogCompileError::Catalog)
}

pub(super) fn list_element<'a>(
    service: impl Borrow<Service<'a>>,
    target: Target,
) -> Result<Target, RuntimeCatalogCompileError> {
    let list = shape_for(service.borrow(), target)?;
    if list.kind()? != "list" {
        return Err(RuntimeCatalogCompileError::path("list_element kind"));
    }
    list.element()?
        .ok_or_else(|| RuntimeCatalogCompileError::path("list_element element"))
}

pub(super) fn kind<'a>(
    service: impl Borrow<Service<'a>>,
    target: Target,
) -> Result<&'static str, RuntimeCatalogCompileError> {
    match target {
        Target::Prelude(kind) => Ok(kind),
        Target::Shape(_) => Ok(shape_for(service.borrow(), target)?.kind()?),
        _ => Err(RuntimeCatalogCompileError::path("kind target")),
    }
}

pub(super) fn string_target<'a>(
    service: impl Borrow<Service<'a>>,
    target: Target,
) -> Result<(), RuntimeCatalogCompileError> {
    let kind = match target {
        Target::Prelude(kind) => kind,
        Target::Shape(_) => kind(service, target)?,
        _ => {
            return Err(RuntimeCatalogCompileError::path("string_target target"));
        }
    };
    if matches!(kind, "string" | "enum") {
        Ok(())
    } else {
        Err(RuntimeCatalogCompileError::path(format!(
            "string_target kind {kind}"
        )))
    }
}

fn shape_for<'a>(
    service: &Service<'a>,
    target: Target,
) -> Result<Shape<'a>, RuntimeCatalogCompileError> {
    let Target::Shape(index) = target else {
        return Err(RuntimeCatalogCompileError::path("shape_for target"));
    };
    service
        .shape(index)?
        .ok_or_else(|| RuntimeCatalogCompileError::path("shape_for index"))
}

pub(super) fn resolve_shape<'a>(
    service: impl Borrow<Service<'a>>,
    target: Target,
    path: &str,
) -> Result<Shape<'a>, RuntimeCatalogCompileError> {
    map_path_error(path, shape_for(service.borrow(), target))
}

fn member<'a>(
    shape: &Shape<'a>,
    name: &str,
) -> Result<inventory_core::catalog::Member<'a>, RuntimeCatalogCompileError> {
    shape
        .members()?
        .try_fold(None, |found, candidate| {
            let resolved_candidate = candidate?;
            if resolved_candidate.name()? != name {
                return Ok(found);
            }
            if found.is_some() {
                return Err(inventory_core::catalog::CatalogError::Reference);
            }
            Ok(Some(resolved_candidate))
        })?
        .ok_or_else(|| RuntimeCatalogCompileError::path("member name"))
}
