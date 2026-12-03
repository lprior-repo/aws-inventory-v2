use super::super::{lowering, path, service};
use crate::{
    classes::DenyReason,
    overlay::{
        FixedValue, Identity, MemberPath, NameError, OperationOverlay, OverlayClass, Paginator,
        Scope, ServiceOverlay,
    },
};

pub(super) type Entry = (&'static str, OperationOverlay);

pub(super) fn inventory(
    operation: &'static str,
    items: &str,
    identity: Identity,
    paginator: Paginator,
) -> Result<Entry, NameError> {
    Ok((
        operation,
        lowering::operation(
            OverlayClass::Enumerate,
            Scope::Region,
            items,
            identity,
            paginator,
        )?,
    ))
}

pub(super) fn arn_paged(
    operation: &'static str,
    items: &str,
    member: &str,
    cursor: &str,
) -> Result<Entry, NameError> {
    inventory(operation, items, arn(member)?, token(cursor, cursor)?)
}

pub(super) fn key_paged(
    operation: &'static str,
    items: &str,
    members: &[&str],
    cursor: &str,
) -> Result<Entry, NameError> {
    inventory(operation, items, key(members)?, token(cursor, cursor)?)
}

pub(super) fn describe(
    operation: &'static str,
    items: &str,
    identity: Identity,
) -> Result<Entry, NameError> {
    inventory(operation, items, identity, Paginator::None)
}

pub(super) fn arn(member: &str) -> Result<Identity, NameError> {
    lowering::identity_arn(path, member)
}

pub(super) fn key(members: &[&str]) -> Result<Identity, NameError> {
    lowering::identity_key(path, members)
}

pub(super) fn correlated(request: &[&str], selected: &[&str]) -> Result<Identity, NameError> {
    lowering::identity_correlated(MemberPath::new, request, selected)
}

pub(super) fn token(input: &str, output: &str) -> Result<Paginator, NameError> {
    lowering::token(MemberPath::new, input, output)
}

pub(super) fn truncated(input: &str, output: &str, more: &str) -> Result<Paginator, NameError> {
    lowering::truncated(MemberPath::new, input, output, more)
}

pub(super) fn bound(mut entry: Entry, bindings: &[(&str, &str, &str)]) -> Result<Entry, NameError> {
    entry.1.class = Some(OverlayClass::Expand);
    entry.1.bind = lowering::from_entries(MemberPath::new, path, bindings)?;
    Ok(entry)
}

pub(super) fn inherited(
    mut entry: Entry,
    input: &str,
    operation: &str,
    member: &str,
) -> Result<Entry, NameError> {
    let (input, binding) = lowering::context_entry(MemberPath::new, input, operation, member)?;
    entry.1.bind.insert(input, binding);
    Ok(entry)
}

pub(super) fn fixed_value(
    mut entry: Entry,
    input: &str,
    value: FixedValue,
) -> Result<Entry, NameError> {
    entry.1.fixed.insert(MemberPath::new(input)?, value);
    Ok(entry)
}

pub(super) fn fixed_integer(entry: Entry, input: &str, value: i64) -> Result<Entry, NameError> {
    fixed_value(entry, input, FixedValue::Integer(value))
}

pub(super) fn fixed_boolean(entry: Entry, input: &str, value: bool) -> Result<Entry, NameError> {
    fixed_value(entry, input, FixedValue::Boolean(value))
}

pub(super) fn without_settings(entry: Entry) -> Result<Entry, NameError> {
    fixed_boolean(entry, "WithoutSettings", true)
}

pub(super) fn tagged(mut entry: Entry, member: &str) -> Result<Entry, NameError> {
    entry.1.tags = Some(MemberPath::selected(member)?);
    Ok(entry)
}

pub(super) fn queried(mut entry: Entry, members: &[&str]) -> Result<Entry, NameError> {
    entry.1.queryable = lowering::members(path, members)?;
    Ok(entry)
}

pub(super) fn excluded(mut entry: Entry, members: &[&str]) -> Result<Entry, NameError> {
    entry.1.exclude_response_members = lowering::members(path, members)?;
    Ok(entry)
}

pub(super) fn scoped(mut entry: Entry, scope: Scope) -> Entry {
    entry.1.scope = Some(scope);
    entry
}

pub(super) fn deferred(operation: &'static str, reason: &str) -> Entry {
    (operation, lowering::deferred(reason))
}

pub(super) fn denied(operation: &'static str, reason: DenyReason) -> Entry {
    (operation, lowering::denied(reason))
}

pub(super) fn reviewed(
    service_name: &str,
    callable: Vec<Entry>,
    dispositions: &[&[(&'static str, &'static str)]],
    denials: &[(&'static str, DenyReason)],
) -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(service_name, callable, dispositions, denials, &[])
}

pub(super) fn reviewed_with_model_deferrals(
    service_name: &str,
    callable: Vec<Entry>,
    dispositions: &[&[(&'static str, &'static str)]],
    denials: &[(&'static str, DenyReason)],
    model_deferrals: &[&'static str],
) -> Result<ServiceOverlay, NameError> {
    use crate::overlay::model_defer::PARENT_BINDING_REASON;
    service(
        service_name,
        callable
            .into_iter()
            .chain(
                dispositions
                    .iter()
                    .flat_map(|chunk| chunk.iter())
                    .map(|(operation, reason)| deferred(operation, reason)),
            )
            .chain(
                denials
                    .iter()
                    .map(|(operation, reason)| denied(operation, *reason)),
            )
            .chain(
                model_deferrals
                    .iter()
                    .map(|operation| deferred(operation, PARENT_BINDING_REASON)),
            )
            .collect(),
    )
}
