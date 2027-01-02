use super::super::{encode, selected_path};
use crate::{
    overlay::{
        Binding, CheckedOverlays, ContextSource, Identity, IdentityChoice, IdentityField,
        IdentityLeaf, OperationOverlay, RowPredicate, TagEndpointRequest,
    },
    runtime_catalog::{RuntimeCatalogCompileError, ServiceIndex},
};
use inventory_core::record::Value;
use std::collections::BTreeSet;

#[derive(Default)]
struct Paths {
    selected: BTreeSet<String>,
    response: BTreeSet<String>,
    request: BTreeSet<String>,
}

pub(in crate::runtime_catalog::plans) fn compile(
    service: &str,
    operation: &str,
    checked: &CheckedOverlays,
    services: &ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    let mut paths = Paths::default();
    for review in checked.services() {
        for callable in review.callable() {
            overlay_paths(&mut paths, service, operation, review, callable.plan())?;
        }
    }
    encode_paths_map(paths, services)
}

fn overlay_paths(
    paths: &mut Paths,
    service: &str,
    operation: &str,
    review: &crate::overlay::ReviewedService,
    overlay: &crate::overlay::OperationOverlay,
) -> Result<(), RuntimeCatalogCompileError> {
    for binding in overlay.bind.values().chain(
        overlay
            .branches
            .iter()
            .flat_map(|branch| branch.bind.values()),
    ) {
        binding_paths(paths, service, operation, review.service(), binding)?;
    }
    if let Some(identity) = &overlay.identity {
        identity_paths(paths, service, operation, review.service(), identity);
    }
    if review.service() == service {
        eligibility_paths(paths, operation, overlay);
        tag_endpoint_paths(paths, operation, overlay);
    }
    Ok(())
}

fn eligibility_paths(
    paths: &mut Paths,
    operation: &str,
    overlay: &crate::overlay::OperationOverlay,
) {
    for eligibility in std::iter::once(&overlay.row_policy)
        .chain(
            overlay
                .branches
                .iter()
                .filter_map(|branch| branch.row_policy.as_ref()),
        )
        .filter_map(|policy| policy.child.as_ref())
        .filter(|child| child.operation.as_str() == operation)
    {
        match &eligibility.predicate {
            RowPredicate::Absent(operand)
            | RowPredicate::BooleanEquals { operand, .. }
            | RowPredicate::StringNotIn { operand, .. }
            | RowPredicate::StringIn { operand, .. } => {
                insert(paths, operand.source, operand.path.as_str())
            }
            RowPredicate::SelectedRequestEquals {
                selected, request, ..
            } => {
                insert(paths, ContextSource::SelectedItem, selected.as_str());
                insert(paths, ContextSource::Request, request.as_str());
            }
        }
    }
}

fn tag_endpoint_paths(
    paths: &mut Paths,
    operation: &str,
    overlay: &crate::overlay::OperationOverlay,
) {
    let Some(endpoint) = &overlay.tag_endpoint else {
        return;
    };
    for parent in &endpoint.parents {
        record_endpoint_parent(paths, operation, parent);
    }
}

fn record_endpoint_parent(
    paths: &mut Paths,
    operation: &str,
    parent: &crate::overlay::TagEndpointParent,
) {
    if parent.operation.as_str() != operation {
        return;
    }
    match &parent.request {
        TagEndpointRequest::Member {
            parent: matched_parent,
            ..
        } => {
            paths.selected.insert(matched_parent.to_string());
        }
        TagEndpointRequest::Context {
            parent: matched_parent,
            ..
        } => {
            paths.request.insert(matched_parent.to_string());
        }
        TagEndpointRequest::None | TagEndpointRequest::Owner { .. } => {}
    }
}

fn encode_paths_map(
    paths: Paths,
    services: &ServiceIndex<'_>,
) -> Result<Value, RuntimeCatalogCompileError> {
    let encode_paths = |next_paths: BTreeSet<String>| -> Result<Value, RuntimeCatalogCompileError> {
        if next_paths.len() > 64 {
            return Err(RuntimeCatalogCompileError::path(
                "selection projection path count",
            ));
        }
        Ok(Value::List(
            next_paths
                .iter()
                .map(|path| selected_path(services, path))
                .collect::<Result<_, _>>()?,
        ))
    };
    encode::map([
        (1, encode_paths(paths.selected)?),
        (2, encode_paths(paths.response)?),
        (3, encode_paths(paths.request)?),
    ])
}

fn binding_paths(
    paths: &mut Paths,
    producer_service: &str,
    operation: &str,
    consumer_service: &str,
    binding: &Binding,
) -> Result<(), RuntimeCatalogCompileError> {
    let inner = if let Binding::Transformed {
        binding: wrapped, ..
    } = binding
    {
        wrapped.as_ref()
    } else {
        binding
    };
    let source_service = if let Binding::FromService { service, .. } = inner {
        service.as_str()
    } else {
        consumer_service
    };
    if matches!(inner, Binding::Transformed { .. }) {
        return Err(RuntimeCatalogCompileError::path(
            "binding transform nesting",
        ));
    }
    if source_service == producer_service {
        operation_paths(paths, operation, inner);
    }
    Ok(())
}

fn operation_paths(paths: &mut Paths, producer_operation: &str, binding: &Binding) {
    let (source, namespace, path) = match binding {
        Binding::FromAny(alternatives) => {
            from_any_paths(paths, producer_operation, alternatives);
            return;
        }
        Binding::From { operation, path }
        | Binding::FromBranch {
            operation, path, ..
        }
        | Binding::FromArn {
            operation, path, ..
        }
        | Binding::FromUrl {
            operation, path, ..
        }
        | Binding::FromService {
            operation, path, ..
        } => (operation, ContextSource::SelectedItem, path),
        Binding::Context {
            operation,
            source,
            path,
        }
        | Binding::ContextFromBranch {
            operation,
            source,
            path,
            ..
        } => (operation, *source, path),
        Binding::Account
        | Binding::AccountList
        | Binding::Region
        | Binding::RegionList
        | Binding::Transformed { .. } => return,
    };
    if source.as_str() == producer_operation {
        insert(paths, namespace, path.as_str());
    }
}

fn from_any_paths(
    paths: &mut Paths,
    operation: &str,
    alternatives: &[crate::overlay::BindingAlternative],
) {
    alternatives
        .iter()
        .filter(|alternative| alternative.operation.as_str() == operation)
        .for_each(|alternative| insert(paths, alternative.source, alternative.path.as_str()));
}

fn identity_paths(
    paths: &mut Paths,
    service: &str,
    operation: &str,
    consumer_service: &str,
    identity: &Identity,
) {
    if consumer_service != service {
        return;
    }
    match identity {
        Identity::CorrelatedKey(fields) => fields_paths(paths, operation, fields),
        Identity::Choice(IdentityChoice::PreferArn { fallback, .. }) => {
            leaf_paths(paths, operation, fallback)
        }
        Identity::Choice(IdentityChoice::Discriminated(branches)) => {
            for branch in branches {
                leaf_paths(paths, operation, &branch.identity);
            }
        }
        Identity::Arn(_) | Identity::Template(_) | Identity::Key(_) | Identity::MapArn { .. } => {}
    }
}
fn leaf_paths(paths: &mut Paths, operation: &str, leaf: &IdentityLeaf) {
    if let IdentityLeaf::Fields(fields) = leaf {
        fields_paths(paths, operation, fields)
    }
}
fn fields_paths(paths: &mut Paths, operation: &str, fields: &[IdentityField]) {
    for field in fields {
        if let IdentityField::Context {
            operation: source,
            source: namespace,
            path,
        } = field
            && source.as_str() == operation
        {
            insert(paths, *namespace, path.as_str())
        }
    }
}
fn insert(paths: &mut Paths, source: ContextSource, path: &str) {
    match source {
        ContextSource::SelectedItem => &mut paths.selected,
        ContextSource::Response => &mut paths.response,
        ContextSource::Request => &mut paths.request,
    }
    .insert(path.to_owned());
}

pub(in crate::runtime_catalog::plans) fn emission(overlay: &OperationOverlay) -> Value {
    Value::Int(match overlay.emission {
        crate::overlay::Emission::EmitMetadata => 0,
        crate::overlay::Emission::DiscoveryOnly => 1,
        crate::overlay::Emission::WorkOnly => 2,
    })
}
