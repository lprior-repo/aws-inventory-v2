use super::super::lowering;
use super::{bind, inventory, name, path, paths, token};
use crate::overlay::{
    Binding, ChildEligibility, ContextSource, Identity, NameError, OperationOverlay, Paginator,
    RowOperand, RowPredicate, RowValueType, Scope, ServiceOverlay,
};

mod lattice;
mod mail;
mod metadata;
mod waf;
mod workspaces;

pub(super) fn apply(services: Vec<ServiceOverlay>) -> Result<Vec<ServiceOverlay>, NameError> {
    services
        .into_iter()
        .map(|mut service| {
            match service.service.as_str() {
                "vpc-lattice" => lattice::apply(&mut service)?,
                "workmail" => mail::apply(&mut service)?,
                "workspaces" => workspaces::apply(&mut service)?,
                "waf" | "waf-regional" => waf::apply(&mut service)?,
                "wellarchitected" | "wisdom" | "wickr" | "voice-id" => {
                    metadata::apply(&mut service)?
                }
                _ => {}
            }
            Ok(service)
        })
        .collect()
}

fn insert(
    service: &mut ServiceOverlay,
    operation: &str,
    plan: OperationOverlay,
) -> Result<(), NameError> {
    let resolved_operation = name(operation)?;
    if service
        .operations
        .get(&resolved_operation)
        .is_some_and(|existing| {
            matches!(
                existing.class.as_ref(),
                Some(crate::overlay::OverlayClass::Deny(_))
            )
        })
    {
        return Ok(());
    }
    service.operations.insert(resolved_operation, plan);
    Ok(())
}

fn correlated(request: &[&str], selected: &[&str]) -> Result<Identity, NameError> {
    lowering::identity_correlated(path, request, selected)
}

fn child(
    items: &str,
    identity: Identity,
    parent: &str,
    input: &str,
    field: &str,
    paginated: bool,
) -> Result<OperationOverlay, NameError> {
    let paginator = if paginated {
        token("NextToken", "NextToken")?
    } else {
        Paginator::None
    };
    let mut plan = inventory(items, identity, paginator, Scope::Region)?;
    bind(&mut plan, input, parent, field)?;
    Ok(plan)
}

fn request_context(
    plan: &mut OperationOverlay,
    input: &str,
    parent: &str,
    field: &str,
) -> Result<(), NameError> {
    plan.bind.insert(
        path(input)?,
        Binding::Context {
            operation: name(parent)?,
            source: ContextSource::Request,
            path: path(field)?,
        },
    );
    Ok(())
}
