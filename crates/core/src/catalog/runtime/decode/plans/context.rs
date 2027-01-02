use super::{BindingSource, CallablePlan, RuntimeCatalogError, tags, validation};
use crate::{
    catalog::{
        Target,
        runtime::{
            ContextSource, IdentityChoicePlan, IdentityFieldPlan, IdentityLeafPlan, IdentityPlan,
        },
    },
    record::FieldId,
};

pub(super) fn validate(
    plans: &[CallablePlan<'_>],
    indices: &super::dependencies::PlanIndex<'_>,
) -> Result<(), RuntimeCatalogError> {
    let parent_index = |service: &str, operation: &str| {
        indices
            .get(service, operation)
            .ok_or(RuntimeCatalogError::Capability)
    };
    let mut visited = vec![usize::MAX; plans.len()];
    let mut pending = Vec::new();
    for (child_index, child) in plans.iter().enumerate() {
        validate_alternative_sets(child)?;
        validate_bindings(plans, child_index, child, &parent_index)?;
        identity_fields(child.identity(), &mut |field| {
            let IdentityFieldPlan::Context {
                service,
                operation,
                source,
                path,
            } = field
            else {
                return Ok(());
            };
            let index = parent_index(service, operation)?;
            if index == child_index
                && !matches!(*source, ContextSource::Response | ContextSource::Request)
            {
                return Err(RuntimeCatalogError::Capability);
            }
            if index != child_index && visited.get(child_index) != Some(&child_index) {
                mark_ancestors(
                    plans,
                    child_index,
                    &parent_index,
                    &mut visited,
                    &mut pending,
                )?;
            }
            if index != child_index && visited.get(index) != Some(&child_index) {
                return Err(RuntimeCatalogError::Capability);
            }
            let parent = plans.get(index).ok_or(RuntimeCatalogError::Capability)?;
            require_projection(parent, *source, path)?;
            if !validation::scalar_kind(tags::target_kind(
                parent.service(),
                target(parent, *source, path)?,
            )?) {
                return Err(RuntimeCatalogError::Capability);
            }
            Ok(())
        })?;
    }
    Ok(())
}

fn validate_bindings(
    plans: &[CallablePlan<'_>],
    child_index: usize,
    child: &CallablePlan<'_>,
    parent_index: &impl Fn(&str, &str) -> Result<usize, RuntimeCatalogError>,
) -> Result<(), RuntimeCatalogError> {
    for binding in child.all_bindings() {
        if let BindingSource::Alternatives(alternatives) = base(&binding.source) {
            validate_alternatives(
                plans,
                (child_index, child),
                binding,
                alternatives,
                parent_index,
            )?;
            continue;
        }
        let Some(input) = binding_input(plans, base(&binding.source), parent_index)? else {
            continue;
        };
        let index = parent_index(input.service, input.operation)?;
        if index == child_index
            && !matches!(
                base(&binding.source),
                BindingSource::ContextFromBranch { .. }
            )
        {
            return Err(RuntimeCatalogError::Capability);
        }
        let parent = plans.get(index).ok_or(RuntimeCatalogError::Capability)?;
        validate_projection(parent, child, binding, input.source, input.path)?;
    }
    Ok(())
}

struct BindingInput<'a> {
    service: &'a str,
    operation: &'a str,
    source: ContextSource,
    path: &'a [FieldId],
}

fn binding_input<'a>(
    plans: &[CallablePlan<'_>],
    origin: &'a BindingSource,
    parent_index: &impl Fn(&str, &str) -> Result<usize, RuntimeCatalogError>,
) -> Result<Option<BindingInput<'a>>, RuntimeCatalogError> {
    let (service, operation, source, path) = match origin {
        BindingSource::Operation {
            service,
            operation,
            path,
        }
        | BindingSource::OperationArn {
            service,
            operation,
            path,
            ..
        }
        | BindingSource::OperationUrl {
            service,
            operation,
            path,
            ..
        } => (service, operation, ContextSource::SelectedItem, path),
        BindingSource::Context {
            service,
            operation,
            source,
            path,
        } => (service, operation, *source, path),
        BindingSource::ContextFromBranch {
            service,
            operation,
            source,
            path,
            branch,
        } => {
            let parent = plans
                .get(parent_index(service, operation)?)
                .ok_or(RuntimeCatalogError::Capability)?;
            if !parent
                .branches()
                .iter()
                .any(|stage| stage.discriminator.as_str() == branch.as_ref())
            {
                return Err(RuntimeCatalogError::Capability);
            }
            (service, operation, *source, path)
        }
        BindingSource::ParentIdentity { .. } => {
            return Err(RuntimeCatalogError::Capability);
        }
        BindingSource::Account
        | BindingSource::AccountList
        | BindingSource::Region
        | BindingSource::RegionList
        | BindingSource::Alternatives(_)
        | BindingSource::Fixed(_)
        | BindingSource::Transformed { .. } => return Ok(None),
    };
    Ok(Some(BindingInput {
        service,
        operation,
        source,
        path,
    }))
}

fn validate_projection(
    parent: &CallablePlan<'_>,
    child: &CallablePlan<'_>,
    binding: &crate::catalog::runtime::BindingPlan,
    source: ContextSource,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    require_projection(parent, source, path)?;
    let source_kind = tags::target_kind(parent.service(), target(parent, source, path)?)?;
    let destination = tags::resolve(&child.service(), child.operation().input()?, &binding.path)?;
    let destination_kind = tags::target_kind(child.service(), destination)?;
    let transformed_filter = matches!(
        binding.source,
        BindingSource::Transformed {
            transform: crate::catalog::runtime::BindingTransform::FilterList { .. },
            ..
        }
    );
    if !compatible(source_kind, destination_kind) && !transformed_filter {
        return Err(RuntimeCatalogError::Capability);
    }
    let transformed_text = matches!(
        binding.source,
        BindingSource::Transformed {
            transform: crate::catalog::runtime::BindingTransform::StripPrefix(_),
            ..
        }
    );
    if (matches!(
        base(&binding.source),
        BindingSource::OperationArn { .. } | BindingSource::OperationUrl { .. }
    ) || transformed_text)
        && (!validation::text_kind(source_kind) || !validation::text_kind(destination_kind))
    {
        return Err(RuntimeCatalogError::Capability);
    }
    if transformed_filter && !validation::text_kind(source_kind) {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(())
}

fn mark_ancestors(
    plans: &[CallablePlan<'_>],
    child: usize,
    lookup: &impl Fn(&str, &str) -> Result<usize, RuntimeCatalogError>,
    visited: &mut [usize],
    pending: &mut Vec<usize>,
) -> Result<(), RuntimeCatalogError> {
    *visited.get_mut(child).ok_or(RuntimeCatalogError::Bounds)? = child;
    pending.push(child);
    while let Some(next) = pending.pop() {
        let plan = plans.get(next).ok_or(RuntimeCatalogError::Bounds)?;
        for (service, operation) in plan
            .all_bindings()
            .flat_map(|binding| producers(&binding.source))
        {
            let parent = lookup(service, operation)?;
            mark_parent(visited, pending, child, parent)?;
        }
    }
    Ok(())
}

fn mark_parent(
    visited: &mut [usize],
    pending: &mut Vec<usize>,
    child: usize,
    parent: usize,
) -> Result<(), RuntimeCatalogError> {
    let seen = visited.get_mut(parent).ok_or(RuntimeCatalogError::Bounds)?;
    if *seen == child {
        return Ok(());
    }
    *seen = child;
    pending.push(parent);
    Ok(())
}

pub(in crate::catalog::runtime) fn producers(
    source: &BindingSource,
) -> impl Iterator<Item = (&str, &str)> {
    let inner_source = base(source);
    let single = match inner_source {
        BindingSource::Operation {
            service, operation, ..
        }
        | BindingSource::OperationArn {
            service, operation, ..
        }
        | BindingSource::OperationUrl {
            service, operation, ..
        }
        | BindingSource::Context {
            service, operation, ..
        }
        | BindingSource::ContextFromBranch {
            service, operation, ..
        } => Some((service.as_ref(), operation.as_ref())),
        BindingSource::Account
        | BindingSource::AccountList
        | BindingSource::Region
        | BindingSource::RegionList
        | BindingSource::Alternatives(_)
        | BindingSource::Fixed(_)
        | BindingSource::ParentIdentity { .. }
        | BindingSource::Transformed { .. } => None,
    };
    single.into_iter().chain(
        alternatives(inner_source)
            .into_iter()
            .flatten()
            .map(|alternative| (alternative.service.as_ref(), alternative.operation.as_ref())),
    )
}

pub(super) fn base(source: &BindingSource) -> &BindingSource {
    if let BindingSource::Transformed { source: inner, .. } = source {
        inner
    } else {
        source
    }
}

fn alternatives(
    source: &BindingSource,
) -> Option<&[crate::catalog::runtime::BindingAlternativePlan]> {
    let BindingSource::Alternatives(values) = source else {
        return None;
    };
    Some(values)
}

fn target(
    parent: &CallablePlan<'_>,
    source: ContextSource,
    path: &[FieldId],
) -> Result<Target, RuntimeCatalogError> {
    let root = match source {
        ContextSource::SelectedItem => {
            tags::selected_item(parent.service(), parent.operation(), parent.items())?
        }
        ContextSource::Response => parent.operation().output()?,
        ContextSource::Request => parent.operation().input()?,
    };
    tags::resolve(&parent.service(), root, path)
}

fn require_projection(
    parent: &CallablePlan<'_>,
    source: ContextSource,
    path: &[FieldId],
) -> Result<(), RuntimeCatalogError> {
    let projection = parent.context_projection();
    let paths = match source {
        ContextSource::SelectedItem => &projection.selected,
        ContextSource::Response => &projection.response,
        ContextSource::Request => &projection.request,
    };
    if paths.iter().any(|candidate| candidate.as_ref() == path) {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn validate_alternative_sets(child: &CallablePlan<'_>) -> Result<(), RuntimeCatalogError> {
    child.execution_scopes().try_for_each(|branch| {
        let mut sets = child
            .effective_bindings(branch)
            .filter_map(|binding| alternatives(base(&binding.source)));
        let Some(first) = sets.next() else {
            return Ok(());
        };
        if sets.all(|set| same_producers(first, set)) {
            Ok(())
        } else {
            Err(RuntimeCatalogError::Capability)
        }
    })
}

fn same_producers(
    first: &[crate::catalog::runtime::BindingAlternativePlan],
    set: &[crate::catalog::runtime::BindingAlternativePlan],
) -> bool {
    set.len() == first.len()
        && first.iter().all(|producer| {
            set.iter().any(|other| {
                other.service == producer.service && other.operation == producer.operation
            })
        })
}

fn validate_alternatives(
    plans: &[CallablePlan<'_>],
    (child_index, child): (usize, &CallablePlan<'_>),
    binding: &crate::catalog::runtime::BindingPlan,
    alternatives: &[crate::catalog::runtime::BindingAlternativePlan],
    lookup: &impl Fn(&str, &str) -> Result<usize, RuntimeCatalogError>,
) -> Result<(), RuntimeCatalogError> {
    if alternatives.is_empty() || alternatives.len() > 8 {
        return Err(RuntimeCatalogError::Capability);
    }
    let destination = tags::resolve(&child.service(), child.operation().input()?, &binding.path)?;
    let destination_kind = tags::target_kind(child.service(), destination)?;
    alternatives
        .iter()
        .enumerate()
        .try_for_each(|(index, alternative)| {
            if alternative.service.as_ref() != child.service_name()
                || alternatives
                    .iter()
                    .take(index)
                    .any(|prior| prior.operation == alternative.operation)
            {
                return Err(RuntimeCatalogError::Capability);
            }
            let parent_index = lookup(&alternative.service, &alternative.operation)?;
            if parent_index == child_index {
                return Err(RuntimeCatalogError::Capability);
            }
            let parent = plans
                .get(parent_index)
                .ok_or(RuntimeCatalogError::Capability)?;
            require_projection(parent, alternative.source, &alternative.path)?;
            let source = target(parent, alternative.source, &alternative.path)?;
            if compatible(
                tags::target_kind(parent.service(), source)?,
                destination_kind,
            ) {
                Ok(())
            } else {
                Err(RuntimeCatalogError::Capability)
            }
        })
}

fn compatible(left: &str, right: &str) -> bool {
    left == right || (validation::text_kind(left) && validation::text_kind(right))
}

fn identity_fields(
    identity: &IdentityPlan,
    check: &mut impl FnMut(&IdentityFieldPlan) -> Result<(), RuntimeCatalogError>,
) -> Result<(), RuntimeCatalogError> {
    match identity {
        IdentityPlan::CorrelatedKey(fields) => fields.iter().try_for_each(check),
        IdentityPlan::Choice(IdentityChoicePlan::PreferArn { fallback, .. }) => {
            leaf_fields(fallback, check)
        }
        IdentityPlan::Choice(IdentityChoicePlan::Discriminated(branches)) => branches
            .iter()
            .try_for_each(|branch| leaf_fields(&branch.identity, check)),
        IdentityPlan::Arn(_)
        | IdentityPlan::Template(_)
        | IdentityPlan::Key(_)
        | IdentityPlan::MapArn { .. } => Ok(()),
    }
}

fn leaf_fields(
    identity: &IdentityLeafPlan,
    check: &mut impl FnMut(&IdentityFieldPlan) -> Result<(), RuntimeCatalogError>,
) -> Result<(), RuntimeCatalogError> {
    match identity {
        IdentityLeafPlan::Fields(fields) => fields.iter().try_for_each(check),
        IdentityLeafPlan::Arn(_)
        | IdentityLeafPlan::OwnedArn { .. }
        | IdentityLeafPlan::Template(_)
        | IdentityLeafPlan::Key(_) => Ok(()),
    }
}
