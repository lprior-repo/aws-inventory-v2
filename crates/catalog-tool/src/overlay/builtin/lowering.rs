use super::{empty, name, path};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, ContextSource, FixedValue, Identity, IdentityField, ItemSelector, MemberPath,
    NameError, OperationOverlay, OverlayClass, Paginator, Scope, TokenPair,
};
use std::collections::BTreeMap;

pub(super) type Resolve = fn(&str) -> Result<MemberPath, NameError>;

pub(super) fn members(resolve: Resolve, values: &[&str]) -> Result<Vec<MemberPath>, NameError> {
    values.iter().map(|value| resolve(value)).collect()
}

pub(super) fn token(resolve: Resolve, input: &str, output: &str) -> Result<Paginator, NameError> {
    Ok(Paginator::Token(TokenPair::new(
        resolve(input)?,
        resolve(output)?,
    )))
}

pub(super) fn paginator(
    resolve: Resolve,
    tokens: &Option<(&str, &str)>,
) -> Result<Paginator, NameError> {
    match tokens {
        Some((input, output)) => token(resolve, input, output),
        None => Ok(Paginator::None),
    }
}

pub(super) fn truncated(
    resolve: Resolve,
    input: &str,
    output: &str,
    more: &str,
) -> Result<Paginator, NameError> {
    Ok(Paginator::Tokens {
        pairs: vec![TokenPair::new(resolve(input)?, resolve(output)?)],
        truncated: Some(resolve(more)?),
    })
}

pub(super) fn identity_arn(resolve: Resolve, member: &str) -> Result<Identity, NameError> {
    Ok(Identity::Arn(resolve(member)?))
}

pub(super) fn identity_key(resolve: Resolve, values: &[&str]) -> Result<Identity, NameError> {
    members(resolve, values).map(Identity::Key)
}

pub(super) fn identity_correlated(
    request_resolve: Resolve,
    requests: &[&str],
    selected: &[&str],
) -> Result<Identity, NameError> {
    let fields = members(request_resolve, requests)?
        .into_iter()
        .map(IdentityField::Request)
        .chain(
            members(path, selected)?
                .into_iter()
                .map(IdentityField::Selected),
        )
        .collect();
    Ok(Identity::CorrelatedKey(fields))
}

pub(super) fn from_entry(
    input_resolve: Resolve,
    member_resolve: Resolve,
    input: &str,
    operation: &str,
    member: &str,
) -> Result<(MemberPath, Binding), NameError> {
    Ok((
        input_resolve(input)?,
        Binding::From {
            operation: name(operation)?,
            path: member_resolve(member)?,
        },
    ))
}

pub(super) fn from_entries(
    input_resolve: Resolve,
    member_resolve: Resolve,
    values: &[(&str, &str, &str)],
) -> Result<BTreeMap<MemberPath, Binding>, NameError> {
    values
        .iter()
        .map(|(input, operation, member)| {
            from_entry(input_resolve, member_resolve, input, operation, member)
        })
        .collect()
}

pub(super) fn context_entry(
    resolve: Resolve,
    input: &str,
    operation: &str,
    member: &str,
) -> Result<(MemberPath, Binding), NameError> {
    Ok((
        resolve(input)?,
        Binding::Context {
            operation: name(operation)?,
            source: ContextSource::Request,
            path: resolve(member)?,
        },
    ))
}

pub(super) fn strings(values: &[&str]) -> FixedValue {
    FixedValue::Strings(values.iter().map(|value| (*value).to_owned()).collect())
}

pub(super) fn filter(key: &str, value: &str, values: &[&str]) -> Result<FixedValue, NameError> {
    Ok(FixedValue::list([FixedValue::structure([
        (key, FixedValue::String(value.to_owned())),
        ("Values", strings(values)),
    ])?]))
}

pub(super) const fn class(expand: bool) -> OverlayClass {
    if expand {
        OverlayClass::Expand
    } else {
        OverlayClass::Enumerate
    }
}

pub(super) fn operation(
    class: OverlayClass,
    scope: Scope,
    items: &str,
    identity: Identity,
    paginator: Paginator,
) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        class: Some(class),
        scope: Some(scope),
        items: Some(ItemSelector::parse(items)?),
        identity: Some(identity),
        paginator: Some(paginator),
        ..empty()
    })
}

pub(super) fn deferred(reason: &str) -> OperationOverlay {
    OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some(reason.to_owned()),
        ..empty()
    }
}

pub(super) fn denied(reason: DenyReason) -> OperationOverlay {
    OperationOverlay {
        class: Some(OverlayClass::Deny(reason)),
        ..empty()
    }
}

pub(super) type Operation = (&'static str, OperationOverlay);
type Plan = (&'static str, fn() -> Result<OperationOverlay, NameError>);

pub(super) fn build_operations(plans: &[Plan]) -> Result<Vec<Operation>, NameError> {
    let mut operations = Vec::with_capacity(plans.len());
    for &(name, build) in plans {
        operations.push((name, build()?));
    }
    Ok(operations)
}

pub(super) fn keys(fields: &[&str]) -> Result<Identity, NameError> {
    identity_key(path, fields)
}

pub(super) fn arn(field: &str) -> Result<Identity, NameError> {
    identity_arn(path, field)
}

pub(super) fn cursor(input: &str, output: &str) -> Result<Paginator, NameError> {
    token(path, input, output)
}

pub(super) fn from_binding(
    input: &str,
    operation: &str,
    member: &str,
) -> Result<BTreeMap<MemberPath, Binding>, NameError> {
    from_entries(path, path, &[(input, operation, member)])
}

macro_rules! operations {
    ($($name:literal => $policy:expr,)+) => {
        $crate::overlay::builtin::lowering::build_operations(&[$(($name, || Ok($policy))),+])
    };
}

macro_rules! plan {
    ($class:ident $scope:ident $items:literal, $identity:expr, $paginator:expr $(, $field:ident: $value:expr)* $(,)?) => {
        $crate::overlay::OperationOverlay {
            $($field: $value,)*
            ..$crate::overlay::builtin::lowering::operation(
                $crate::overlay::OverlayClass::$class,
                $crate::overlay::Scope::$scope,
                $items,
                $identity,
                $paginator,
            )?
        }
    };
}

macro_rules! model_sources {
    ($($entry:tt $(=> $source:ident)?),+ $(,)?) => {
        pub(in crate::overlay) const MODEL_DEFERRALS: &[(&str, &[&str])] = &[
            $(super::lowering::model_sources!(@row $entry $(=> $source)?)),+
        ];
    };
    (@row $module:ident) => { ($module::NAME, $module::MODEL_DEFERRALS) };
    (@row $alias:literal => $module:ident) => { ($alias, $module::MODEL_DEFERRALS) };
}

pub(super) use {model_sources, operations, plan};

macro_rules! reviewed_service {
    ($name:literal, $date:literal, $reviewer:literal;
        plans $plans:expr;
        deny { $($reason:ident => [$($denied:ident),+ $(,)?],)* }
        defer { $($deferred:literal => $detail:literal,)* }
    ) => {
        pub(super) fn overlay() -> Result<$crate::overlay::ServiceOverlay, $crate::overlay::NameError> {
            $crate::overlay::builtin::lowering::reviewed(
                $name, $date, $reviewer,
                $plans,
                &[$(($crate::classes::DenyReason::$reason, &[$(stringify!($denied)),+])),*],
                &[$(($deferred, $detail)),*],
            )
        }
    };
}

pub(super) use reviewed_service;

pub(super) fn reviewed(
    name: &str,
    date: &str,
    reviewer: &str,
    mut operations: Vec<Operation>,
    denials: &[(DenyReason, &[&'static str])],
    deferrals: &[(&'static str, &str)],
) -> Result<crate::overlay::ServiceOverlay, NameError> {
    for &(reason, names) in denials {
        operations.extend(names.iter().map(|&operation| (operation, denied(reason))));
    }
    operations.extend(
        deferrals
            .iter()
            .map(|&(operation, reason)| (operation, deferred(reason))),
    );
    let mut policy = super::service(name, operations)?;
    policy.reviewed = date.to_owned();
    policy.reviewer = reviewer.to_owned();
    Ok(policy)
}
