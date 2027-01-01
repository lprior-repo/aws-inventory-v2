mod emission;
mod validation;
mod validation_context;
use super::RuntimeCatalogCompileError;
pub(super) use emission::active_kind;
use inventory_core::{
    catalog::{Service, Shape, Target},
    record::FieldId,
};
pub(super) use validation::validate_reviewed_paths;
pub(super) use validation_context::ValidationContext;

pub(super) fn map_path_error<T>(
    path: &str,
    result: Result<T, RuntimeCatalogCompileError>,
) -> Result<T, RuntimeCatalogCompileError> {
    result.map_err(|error| error.with_path_context(|_| RuntimeCatalogCompileError::path(path)))
}

pub(super) fn resolve(
    service: Service<'_>,
    mut target: Target,
    path: &str,
) -> Result<(Vec<FieldId>, Target), RuntimeCatalogCompileError> {
    let segments = path.split('.').collect::<Vec<_>>();
    if segments.is_empty() || segments.len() > 8 || segments.iter().any(|part| part.is_empty()) {
        return Err(RuntimeCatalogCompileError::path(path));
    }
    let mut fields = Vec::with_capacity(segments.len());
    let result = segments.iter().try_for_each(|segment| {
        let shape = shape_for(service, target)?;
        let member = member(shape, segment)?;
        fields.push(member.id);
        target = member.target;
        Ok::<_, RuntimeCatalogCompileError>(())
    });
    match result {
        Ok(()) => Ok((fields, target)),
        Err(RuntimeCatalogCompileError::Path { path: _ }) => {
            Err(RuntimeCatalogCompileError::path(path))
        }
        Err(error) => Err(error),
    }
}

pub(super) fn terminal_member<'a>(
    service: Service<'a>,
    target: Target,
    path: &str,
) -> Result<(Vec<FieldId>, inventory_core::catalog::Member<'a>), RuntimeCatalogCompileError> {
    let segments = path.split('.').collect::<Vec<_>>();
    if segments.is_empty() || segments.len() > 8 {
        return Err(RuntimeCatalogCompileError::path(path));
    }
    let result = terminal_member_segments(service, target, &segments);
    match result {
        Ok(value) => Ok(value),
        Err(RuntimeCatalogCompileError::Path { path: _ }) => {
            Err(RuntimeCatalogCompileError::path(path))
        }
        Err(error) => Err(error),
    }
}

fn terminal_member_segments<'a>(
    service: Service<'a>,
    target: Target,
    segments: &[&str],
) -> Result<(Vec<FieldId>, inventory_core::catalog::Member<'a>), RuntimeCatalogCompileError> {
    let (head, tail) = segments
        .split_first()
        .ok_or_else(|| RuntimeCatalogCompileError::path("terminal_member_segments"))?;
    let current = member(shape_for(service, target)?, head)?;
    if tail.is_empty() {
        return Ok((vec![current.id], current));
    }
    let (path, terminal) = terminal_member_segments(service, current.target, tail)?;
    Ok((std::iter::once(current.id).chain(path).collect(), terminal))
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
        let Some(next) = optional_member(service, target, segment)? else {
            return Ok(None);
        };
        target = next;
    }
    Ok(Some(target))
}

fn optional_member(
    service: Service<'_>,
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

pub(super) fn list_element(
    service: Service<'_>,
    target: Target,
) -> Result<Target, RuntimeCatalogCompileError> {
    let list = shape_for(service, target)?;
    if list.kind()? != "list" {
        return Err(RuntimeCatalogCompileError::path("list_element kind"));
    }
    list.element()?
        .ok_or_else(|| RuntimeCatalogCompileError::path("list_element element"))
}

pub(super) fn kind(
    service: Service<'_>,
    target: Target,
) -> Result<&'static str, RuntimeCatalogCompileError> {
    match target {
        Target::Prelude(kind) => Ok(kind),
        Target::Shape(_) => Ok(shape_for(service, target)?.kind()?),
        _ => Err(RuntimeCatalogCompileError::path("kind target")),
    }
}

pub(super) fn string_target(
    service: Service<'_>,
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
    service: Service<'a>,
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
    service: Service<'a>,
    target: Target,
    path: &str,
) -> Result<Shape<'a>, RuntimeCatalogCompileError> {
    map_path_error(path, shape_for(service, target))
}

fn member<'a>(
    shape: Shape<'a>,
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
