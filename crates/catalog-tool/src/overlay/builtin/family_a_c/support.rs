use super::super::lowering;
pub(super) use super::super::lowering::{deferred, denied};
pub(super) use super::super::{name, path, service};
pub(super) use crate::classes::DenyReason;
pub(super) use crate::overlay::{
    Binding, FixedValue, Identity, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
    ServiceOverlay,
};

pub(super) fn read(
    items: &str,
    identity: Identity,
    scope: Scope,
    paginator: Paginator,
) -> Result<OperationOverlay, NameError> {
    lowering::operation(OverlayClass::Enumerate, scope, items, identity, paginator)
}

pub(super) fn token(input: &str, output: &str) -> Result<Paginator, NameError> {
    lowering::token(path, input, output)
}

pub(super) fn same_token(name: &str) -> Result<Paginator, NameError> {
    token(name, name)
}

pub(super) const NEXT_TOKEN: Option<(&str, &str)> = Some(("nextToken", "nextToken"));
pub(super) const NEXT_TOKEN_UPPER: Option<(&str, &str)> = Some(("NextToken", "NextToken"));

pub(super) type Member = &'static str;
pub(super) type BindingSpec = (Member, Member, Member);

pub(super) fn arn_query(
    items: &str,
    member: &str,
    tokens: Option<(&str, &str)>,
    query: &[&str],
) -> Result<OperationOverlay, NameError> {
    let mut plan = super::regional_arn(items, member, tokens)?;
    plan.queryable = lowering::members(path, query)?;
    Ok(plan)
}

pub(super) fn arn_expanded(
    items: &str,
    member: &str,
    tokens: Option<(&str, &str)>,
    query: &[&str],
    (input, operation, bound): BindingSpec,
) -> Result<OperationOverlay, NameError> {
    let mut plan = arn_query(items, member, tokens, query)?;
    plan.class = Some(OverlayClass::Expand);
    plan.bind = lowering::from_binding(input, operation, bound)?;
    Ok(plan)
}

pub(super) fn arn_tagged(
    items: &str,
    member: &str,
    tokens: Option<(&str, &str)>,
    query: &[&str],
    tag_member: &str,
) -> Result<OperationOverlay, NameError> {
    let mut plan = arn_query(items, member, tokens, query)?;
    plan.tags = Some(path(tag_member)?);
    Ok(plan)
}

pub(super) fn arn_expanded_tagged(
    items: &str,
    member: &str,
    tokens: Option<(&str, &str)>,
    query: &[&str],
    binding: BindingSpec,
    tag_member: &str,
) -> Result<OperationOverlay, NameError> {
    let mut plan = arn_expanded(items, member, tokens, query, binding)?;
    plan.tags = Some(path(tag_member)?);
    Ok(plan)
}

pub(super) fn key_query_cursor(
    items: &str,
    keys: &[&str],
    paginator: Paginator,
    query: &[&str],
    tag_member: Option<&str>,
    binding: Option<BindingSpec>,
) -> Result<OperationOverlay, NameError> {
    let mut plan = read(items, lowering::keys(keys)?, Scope::Region, paginator)?;
    plan.queryable = lowering::members(path, query)?;
    if let Some(binding) = binding {
        plan.class = Some(OverlayClass::Expand);
        plan.bind = lowering::from_binding(binding.0, binding.1, binding.2)?;
    }
    if let Some(tag) = tag_member {
        plan.tags = Some(path(tag)?);
    }
    Ok(plan)
}

pub(super) fn arn_listing(
    operation: &'static str,
    items: &str,
    arn: &str,
    cursor: &str,
) -> Result<Operation, NameError> {
    Ok((
        operation,
        OperationOverlay {
            queryable: vec![path(arn)?],
            ..super::regional_arn(items, arn, Some((cursor, cursor)))?
        },
    ))
}

pub(super) fn key_listing(
    operation: &'static str,
    items: &str,
    key: &str,
    cursor: &str,
) -> Result<Operation, NameError> {
    Ok((
        operation,
        OperationOverlay {
            queryable: vec![path(key)?],
            ..read(
                items,
                Identity::Key(vec![path(key)?]),
                Scope::Region,
                token(cursor, cursor)?,
            )?
        },
    ))
}

pub(super) use super::super::lowering::{arn, from_binding, keys};

macro_rules! plans {
    ($part:ident { $($entry:expr,)+ }) => {
        pub(super) fn $part() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
            Ok(vec![$($entry),+])
        }
    };
}

macro_rules! project {
    ($base:expr, [$($query:literal),*] $(, expand: $bindings:expr)? $(, tags: $tags:expr)?) => {
        OperationOverlay {
            $(class: Some(OverlayClass::Expand), bind: $bindings,)?
            $(tags: $tags,)?
            queryable: vec![$(path($query)?),*],
            ..$base
        }
    };
}

pub(super) use super::super::lowering::model_deferrals;
pub(super) use {plans, project};

pub(super) enum Review {
    Requires(&'static [&'static str], &'static str),
    Output(&'static str, &'static str),
}

macro_rules! reviewed_deferrals {
    ($($operation:literal => $kind:ident($fields:expr, $excerpt:literal),)+) => {
        pub(super) const REVIEWS: &[(&str, Review)] = &[
            $(($operation, Review::$kind($fields, $excerpt)),)+
        ];
    };
}

pub(super) use reviewed_deferrals;

use super::super::lowering::{Operation, Plans};

pub(super) fn reviewed_service(
    name: &str,
    plans: &[Plans],
    reviews: &[&[(&'static str, Review)]],
    model_deferrals: &[&'static str],
) -> Result<ServiceOverlay, NameError> {
    let mut operations = lowering::collect_plans(plans)?;
    for group in reviews {
        operations.extend(group.iter().map(|&(operation, ref review)| {
            let policy = match review {
                Review::Requires(fields, excerpt) => deferred_missing_binding(fields, excerpt),
                Review::Output(fields, excerpt) => OperationOverlay {
                    defer_reason: Some(format!(
                        "No safe resource collection plan is approved for this modeled operation. Its output is {fields}; settings, reference data, histories, content, and state-changing calls are not promoted by a read-like name. Model: {excerpt}"
                    )),
                    class: Some(OverlayClass::Defer),
                    ..OperationOverlay::default()
                },
            };
            (operation, policy)
        }));
    }
    operations.extend(
        model_deferrals
            .iter()
            .map(|&operation| (operation, crate::overlay::model_defer::deferred())),
    );
    service(name, operations)
}

pub(super) fn deferred_missing_binding(requires: &[&str], model: &str) -> OperationOverlay {
    let requires = requires.join(", ");
    OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some(format!(
            "Model requires {requires}. {} Model: {model}",
            crate::overlay::model_defer::REASON
        )),
        ..OperationOverlay::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_binding_renders_the_reviewed_explanation_verbatim() {
        let overlay =
            deferred_missing_binding(&["analyzerArn", "ruleName"], "Creates an \"archive\" rule.");
        assert!(matches!(overlay.class, Some(OverlayClass::Defer)));
        assert_eq!(
            overlay.defer_reason.as_deref(),
            Some(
                "Model requires analyzerArn, ruleName. No complete safe request/identity binding is approved for this operation; arbitrary identifiers, credentials, payloads, or a single fixed namespace are not supplied. Model: Creates an \"archive\" rule."
            )
        );
    }
}
