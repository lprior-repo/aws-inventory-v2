use super::super::{lowering, path, service};
pub(super) use crate::classes::DenyReason;
use crate::overlay::{
    FixedValue, Identity, MemberPath, NameError, OperationOverlay, OverlayClass, Scope,
    ServiceOverlay,
};

pub(super) type Denied = &'static [&'static str];
pub(super) type Denial = (DenyReason, Denied);
type NamedOperation = (&'static str, OperationOverlay);

pub(super) const NEXT: Option<(&str, &str)> = Some(("NextToken", "NextToken"));
pub(super) const NEXT_LOWER: Option<(&str, &str)> = Some(("nextToken", "nextToken"));
pub(super) const MARKER: Option<(&str, &str)> = Some(("marker", "nextMarker"));

pub(super) fn finish(
    service_name: &str,
    approved: Vec<NamedOperation>,
    deferred: &[&'static str],
    reason: &str,
    denied: &[Denial],
) -> Result<ServiceOverlay, NameError> {
    let decisions = approved
        .into_iter()
        .chain(
            deferred
                .iter()
                .map(|&operation| (operation, lowering::deferred(reason))),
        )
        .chain(denied.iter().flat_map(|(reason, operations)| {
            operations
                .iter()
                .map(|&operation| (operation, lowering::denied(*reason)))
        }))
        .collect();
    service(service_name, decisions)
}

pub(super) fn arn(member: &str) -> Result<Identity, NameError> {
    lowering::identity_arn(path, member)
}

pub(super) fn key(member: &str) -> Result<Identity, NameError> {
    lowering::identity_key(path, &[member])
}

pub(super) fn template(arn_template: &str) -> Result<Identity, NameError> {
    Ok(Identity::Template(arn_template.to_owned()))
}

pub(super) fn enumerate(
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
) -> Result<OperationOverlay, NameError> {
    lowering::operation(
        OverlayClass::Enumerate,
        Scope::Region,
        items,
        identity,
        lowering::paginator(MemberPath::new, token)?,
    )
}

pub(super) fn regional_query(
    operation: &'static str,
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
    members: &[&str],
) -> Result<NamedOperation, NameError> {
    Ok((
        operation,
        query(enumerate(items, identity, token)?, members)?,
    ))
}

pub(super) fn listing(
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    query(enumerate(items, identity, token)?, members)
}

pub(super) fn bound_listing(
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
    input: &str,
    parent: &str,
    member: &str,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    query(
        bind(enumerate(items, identity, token)?, input, parent, member)?,
        members,
    )
}

pub(super) fn tagged_listing(
    items: &str,
    token: Option<(&str, &str)>,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    query(
        tags(enumerate(items, arn("arn")?, token)?, "tags")?,
        members,
    )
}

pub(super) fn tagged_listing_for(
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
    tag_member: &str,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    query(
        tags(enumerate(items, identity, token)?, tag_member)?,
        members,
    )
}
pub(super) fn tagged_bound_listing(
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
    (input, parent, member): (&str, &str, &str),
    tag_member: &str,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    query(
        tags(
            bind(enumerate(items, identity, token)?, input, parent, member)?,
            tag_member,
        )?,
        members,
    )
}

pub(super) fn fixed_listing(
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
    input: &str,
    fixed_value: &str,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    query(
        fixed(enumerate(items, identity, token)?, input, fixed_value)?,
        members,
    )
}

pub(super) fn scoped_listing(
    items: &str,
    identity: Identity,
    token: Option<(&str, &str)>,
    target_scope: Scope,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    query(
        scope(enumerate(items, identity, token)?, target_scope),
        members,
    )
}

pub(super) fn finish_empty(
    service_name: &str,
    deferred: &[&'static str],
    reason: &str,
    denied: &[Denial],
) -> Result<ServiceOverlay, NameError> {
    finish(service_name, Vec::new(), deferred, reason, denied)
}

pub(super) fn regional_arn_query(
    operation: &'static str,
    items: &str,
    arn_member: &str,
    token: Option<(&str, &str)>,
) -> Result<NamedOperation, NameError> {
    regional_query(operation, items, arn(arn_member)?, token, &[arn_member])
}

pub(super) fn bind(
    mut value: OperationOverlay,
    input: &str,
    parent: &str,
    member: &str,
) -> Result<OperationOverlay, NameError> {
    value.class = Some(OverlayClass::Expand);
    let (input, binding) = lowering::from_entry(MemberPath::new, path, input, parent, member)?;
    value.bind.insert(input, binding);
    Ok(value)
}

pub(super) fn fixed(
    mut value: OperationOverlay,
    input: &str,
    fixed_value: &str,
) -> Result<OperationOverlay, NameError> {
    value.fixed.insert(
        MemberPath::new(input)?,
        FixedValue::String(fixed_value.to_owned()),
    );
    Ok(value)
}

pub(super) fn scope(mut value: OperationOverlay, scope: Scope) -> OperationOverlay {
    value.scope = Some(scope);
    value
}

pub(super) fn query(
    mut value: OperationOverlay,
    members: &[&str],
) -> Result<OperationOverlay, NameError> {
    value.queryable = lowering::members(path, members)?;
    Ok(value)
}

pub(super) fn tags(
    mut value: OperationOverlay,
    member: &str,
) -> Result<OperationOverlay, NameError> {
    value.tags = Some(MemberPath::selected(member)?);
    Ok(value)
}
