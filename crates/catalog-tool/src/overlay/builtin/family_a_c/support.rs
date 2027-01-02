use super::super::lowering;

pub(super) use super::super::lowering::{deferred, denied};
pub(super) use super::super::{name, path, service};
pub(super) use crate::classes::DenyReason;
pub(super) use crate::overlay::{
    Binding, ContextSource, ExecutionBranch, FixedValue, Identity, MemberPath, NameError,
    OperationName, OperationOverlay, OverlayClass, Paginator, Scope, ServiceOverlay,
};
pub(super) use std::collections::BTreeMap;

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

pub(super) fn bindings(
    values: &[(&str, &str, &str)],
) -> Result<BTreeMap<MemberPath, Binding>, NameError> {
    lowering::from_entries(path, path, values)
}

pub(super) fn bindings_with_context(
    values: &[(&str, &str, &str)],
    contexts: &[(&str, &str, &str)],
) -> Result<BTreeMap<MemberPath, Binding>, NameError> {
    let mut result = bindings(values)?;
    for (member, operation, source_path) in contexts {
        result.insert(
            path(member)?,
            Binding::Context {
                operation: OperationName::new(operation)?,
                source: ContextSource::Request,
                path: path(source_path)?,
            },
        );
    }
    Ok(result)
}

pub(super) fn paths(values: &[&str]) -> Result<Vec<MemberPath>, NameError> {
    lowering::members(path, values)
}

pub(super) fn correlated(requests: &[&str], selected: &[&str]) -> Result<Identity, NameError> {
    lowering::identity_correlated(path, requests, selected)
}

pub(super) fn fixed<const N: usize>(
    values: [(&str, FixedValue); N],
) -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    values
        .into_iter()
        .map(|(member, value)| Ok((path(member)?, value)))
        .collect()
}

pub(super) fn fixed_string(
    member: &str,
    value: &str,
) -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    fixed([(member, FixedValue::String(value.to_owned()))])
}

pub(super) fn fixed_flag(
    member: &str,
    value: bool,
) -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    fixed([(member, FixedValue::Boolean(value))])
}

pub(super) fn fixed_integer(
    member: &str,
    value: i64,
) -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    fixed([(member, FixedValue::Integer(value))])
}

pub(super) fn owned_strings(values: &[&str]) -> Vec<String> {
    values.iter().map(|value| (*value).to_owned()).collect()
}

pub(super) fn fixed_strings(
    member: &str,
    values: &[&str],
) -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    fixed([(member, FixedValue::Strings(owned_strings(values)))])
}

pub(super) fn fixed_list(
    member: &str,
    values: &[&str],
) -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    fixed([(
        member,
        FixedValue::list(values.iter().map(|v| FixedValue::String((*v).to_owned()))),
    )])
}

pub(super) fn branches(
    discriminators: &[&str],
    fixed: impl Fn(&str) -> Result<BTreeMap<MemberPath, FixedValue>, NameError>,
) -> Result<Vec<ExecutionBranch>, NameError> {
    discriminators
        .iter()
        .map(|discriminator| {
            Ok(ExecutionBranch {
                discriminator: (*discriminator).to_owned(),
                fixed: fixed(discriminator)?,
                scope: Scope::Region,
                request_region: None,
                bind: Default::default(),
                emission: None,
                row_policy: None,
            })
        })
        .collect()
}

pub(super) fn arn_query(
    items: &str,
    member: &str,
    tokens: &Option<(&str, &str)>,
    query: &[&str],
) -> Result<OperationOverlay, NameError> {
    let mut plan = super::regional_arn(items, member, tokens)?;
    plan.queryable = lowering::members(path, query)?;
    Ok(plan)
}

pub(super) fn arn_expanded(
    items: &str,
    member: &str,
    tokens: &Option<(&str, &str)>,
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
    tokens: &Option<(&str, &str)>,
    query: &[&str],
    tag_member: &str,
) -> Result<OperationOverlay, NameError> {
    let mut plan = arn_query(items, member, tokens, query)?;
    plan.tags = Some(path(tag_member)?);
    Ok(plan)
}

pub(super) struct ExpandedTagged<'a> {
    binding: &'a BindingSpec,
    tag_member: &'a str,
}

pub(super) const fn expanded_tagged<'a>(
    binding: &'a BindingSpec,
    tag_member: &'a str,
) -> ExpandedTagged<'a> {
    ExpandedTagged {
        binding,
        tag_member,
    }
}

pub(super) fn arn_expanded_tagged(
    items: &str,
    member: &str,
    tokens: &Option<(&str, &str)>,
    query: &[&str],
    options: &ExpandedTagged<'_>,
) -> Result<OperationOverlay, NameError> {
    let mut plan = arn_expanded(items, member, tokens, query, *options.binding)?;
    plan.tags = Some(path(options.tag_member)?);
    Ok(plan)
}

pub(super) struct KeyQueryOptions<'a> {
    tag_member: Option<&'a str>,
    binding: &'a Option<BindingSpec>,
}

pub(super) const fn key_query_options<'a>(
    tag_member: Option<&'a str>,
    binding: &'a Option<BindingSpec>,
) -> KeyQueryOptions<'a> {
    KeyQueryOptions {
        tag_member,
        binding,
    }
}

pub(super) fn key_query_cursor(
    items: &str,
    keys: &[&str],
    paginator: Paginator,
    query: &[&str],
    options: &KeyQueryOptions<'_>,
) -> Result<OperationOverlay, NameError> {
    let mut plan = read(items, lowering::keys(keys)?, Scope::Region, paginator)?;
    plan.queryable = lowering::members(path, query)?;
    if let Some(present_binding) = options.binding {
        plan.class = Some(OverlayClass::Expand);
        plan.bind =
            lowering::from_binding(present_binding.0, present_binding.1, present_binding.2)?;
    }
    if let Some(tag) = options.tag_member {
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
            ..super::regional_arn(items, arn, &Some((cursor, cursor)))?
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

pub(super) fn expanded_correlated(
    items: &str,
    (input, operation, bound): BindingSpec,
    selected: &str,
    query: &[&str],
    paginator: Paginator,
) -> Result<OperationOverlay, NameError> {
    Ok(OperationOverlay {
        class: Some(OverlayClass::Expand),
        bind: from_binding(input, operation, bound)?,
        queryable: lowering::members(path, query)?,
        ..read(
            items,
            correlated(&[input], &[selected])?,
            Scope::Region,
            paginator,
        )?
    })
}

macro_rules! project {
    ($base:expr, [$($query:expr),*]
        $(, fixed: $fixed:expr)?
        $(, exclude: $exclude:expr)?
        $(, page_size: $page_size:expr)?
        $(, branches: $branches:expr)?
        $(, expand: $bindings:expr)?
        $(, tags: $tags:expr)?
    ) => {
        OperationOverlay {
            $(class: Some(OverlayClass::Expand), bind: $bindings,)?
            $(fixed: $fixed,)?
            $(page_size: $page_size,)?
            $(branches: $branches,)?
            $(tags: $tags,)?
            $(exclude_response_members: $exclude,)?
            queryable: vec![$(path($query)?),*],
            ..$base
        }
    };
}

macro_rules! service_policy {
    ($name:literal; $(calls $part:ident [$($entry:expr,)+])?
        $(review { $($operation:literal => $kind:ident($fields:expr, $excerpt:literal),)+ })?
        $(model [$($model:ident,)+])?
    ) => {
        use super::support::*;
        pub(super) const NAME: &str = $name;
        pub(super) const MODEL_DEFERRALS: &[&str] = &[$($(stringify!($model)),+)?];
        $(fn $part() -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
            Ok(vec![$($entry),+])
        })?
        pub(super) fn overlay(service_name: &str) -> Result<ServiceOverlay, NameError> {
            const REVIEWS: &[(&str, Review)] = &[
                $($(($operation, Review::$kind($fields, $excerpt))),+)?
            ];
            reviewed_service(service_name, service_policy!(@plans $($part)?), REVIEWS, MODEL_DEFERRALS)
        }
    };
    (@plans $part:ident) => { $part()? };
    (@plans) => { Vec::new() };
}

pub(super) enum Review {
    Requires(&'static [&'static str], &'static str),
    Output(&'static str, &'static str),
}

use super::super::lowering::Operation;

pub(super) fn reviewed_service(
    name: &str,
    mut operations: Vec<Operation>,
    reviews: &[(&'static str, Review)],
    model_deferrals: &[&'static str],
) -> Result<ServiceOverlay, NameError> {
    operations.extend(reviews.iter().map(|&(operation, ref review)| {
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
    operations.extend(
        model_deferrals
            .iter()
            .map(|&operation| (operation, crate::overlay::model_defer::deferred())),
    );
    service(name, operations)
}

pub(super) fn deferred_missing_binding(requires: &[&str], model: &str) -> OperationOverlay {
    let inner_requires = requires.join(", ");
    OperationOverlay {
        class: Some(OverlayClass::Defer),
        defer_reason: Some(format!(
            "Model requires {inner_requires}. {} Model: {model}",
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
