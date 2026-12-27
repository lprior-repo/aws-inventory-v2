use super::super::{empty, lowering, path, service};
use crate::classes::DenyReason;
use crate::overlay::{
    FixedValue, Identity, IdentityChoice, IdentityLeaf, MemberPath, NameError, OperationOverlay,
    OverlayClass, Scope, ServiceOverlay,
};
use std::collections::BTreeMap;

pub(super) enum Id {
    Arn(&'static str),
    Key(&'static [&'static str]),
    PreferArn(&'static str, &'static str, &'static str),
    Correlated(&'static [&'static str], &'static [&'static str]),
}

pub(super) enum Input {
    String(&'static str, &'static str),
    Boolean(&'static str, bool),
    Filter(&'static str, &'static str, &'static [&'static str]),
}

pub(super) enum DeferReason {
    Context(&'static str),
    Summary,
    Detail(&'static str),
}

pub(super) struct Group {
    pub operations: &'static [&'static str],
    pub class: OverlayClass,
    pub reason: Option<DeferReason>,
}

impl Group {
    pub(super) const fn deny(operations: &'static [&'static str], reason: DenyReason) -> Self {
        Self {
            operations,
            class: OverlayClass::Deny(reason),
            reason: None,
        }
    }

    pub(super) const fn defer(operations: &'static [&'static str], reason: &'static str) -> Self {
        Self {
            operations,
            class: OverlayClass::Defer,
            reason: Some(DeferReason::Detail(reason)),
        }
    }

    pub(super) const fn context(operations: &'static [&'static str], fields: &'static str) -> Self {
        Self {
            operations,
            class: OverlayClass::Defer,
            reason: Some(DeferReason::Context(fields)),
        }
    }

    pub(super) const fn summary(operations: &'static [&'static str]) -> Self {
        Self {
            operations,
            class: OverlayClass::Defer,
            reason: Some(DeferReason::Summary),
        }
    }
}

impl DeferReason {
    fn render(&self) -> String {
        match self {
            DeferReason::Context(fields) => format!(
                "Expansion requires request context ({fields}); this operation has no complete metadata-only dependency/output contract in the embedded planner.",
            ),
            DeferReason::Summary => {
                "The authorized metadata summaries are collected separately; this operation has no complete resource identity, safety and discovery contract."
                    .to_owned()
            }
            DeferReason::Detail(reason) => (*reason).to_owned(),
        }
    }
}

pub(super) struct Resource {
    pub operation: &'static str,
    pub items: &'static str,
    pub id: Id,
    pub scope: Scope,
    pub tokens: Option<(&'static str, &'static str)>,
    pub query: &'static [&'static str],
    pub tags: Option<&'static str>,
    pub bindings: &'static [(&'static str, &'static str, &'static str)],
    pub fixed: &'static [Input],
}

impl Resource {
    pub(super) const fn regional_inventory(
        operation: &'static str,
        items: &'static str,
        id: Id,
        tokens: Option<(&'static str, &'static str)>,
        query: &'static [&'static str],
        tags: Option<&'static str>,
    ) -> Self {
        Self::scoped_inventory(operation, items, id, Scope::Region, tokens, query, tags)
    }

    pub(super) const fn account_inventory(
        operation: &'static str,
        items: &'static str,
        id: Id,
        tokens: Option<(&'static str, &'static str)>,
        query: &'static [&'static str],
        tags: Option<&'static str>,
    ) -> Self {
        Self::scoped_inventory(operation, items, id, Scope::Account, tokens, query, tags)
    }

    pub(super) const fn home_region_inventory(
        operation: &'static str,
        items: &'static str,
        id: Id,
        tokens: Option<(&'static str, &'static str)>,
        query: &'static [&'static str],
        tags: Option<&'static str>,
    ) -> Self {
        Self::scoped_inventory(operation, items, id, Scope::HomeRegion, tokens, query, tags)
    }

    const fn scoped_inventory(
        operation: &'static str,
        items: &'static str,
        id: Id,
        scope: Scope,
        tokens: Option<(&'static str, &'static str)>,
        query: &'static [&'static str],
        tags: Option<&'static str>,
    ) -> Self {
        Self {
            operation,
            items,
            id,
            scope,
            tokens,
            query,
            tags,
            bindings: &[],
            fixed: &[],
        }
    }
}

pub(super) fn compile(
    service_name: &str,
    groups: &[Group],
    resources: &[Resource],
) -> Result<ServiceOverlay, NameError> {
    let blocked = groups.iter().flat_map(|group| {
        group.operations.iter().map(|operation| {
            let policy = OperationOverlay {
                class: Some(group.class),
                defer_reason: group.reason.as_ref().map(DeferReason::render),
                ..empty()
            };
            Ok((*operation, policy))
        })
    });
    let allowed = resources
        .iter()
        .map(|resource| inventory(resource).map(|policy| (resource.operation, policy)));
    service(
        service_name,
        blocked
            .chain(allowed)
            .collect::<Result<Vec<_>, NameError>>()?,
    )
}

fn inventory(resource: &Resource) -> Result<OperationOverlay, NameError> {
    let identity = match resource.id {
        Id::Arn(member) => lowering::identity_arn(path, member)?,
        Id::PreferArn(member, template, review) => Identity::Choice(IdentityChoice::PreferArn {
            path: path(member)?,
            fallback: IdentityLeaf::Template(template.to_owned()),
            review: review.to_owned(),
        }),
        Id::Key(members) => lowering::identity_key(path, members)?,
        Id::Correlated(request, selected) => {
            lowering::identity_correlated(path, request, selected)?
        }
    };
    let mut overlay = lowering::operation(
        lowering::class(!resource.bindings.is_empty()),
        resource.scope,
        resource.items,
        identity,
        lowering::paginator(path, resource.tokens)?,
    )?;
    overlay.queryable = lowering::members(path, resource.query)?;
    overlay.tags = resource.tags.map(path).transpose()?;
    overlay.bind = lowering::from_entries(path, path, resource.bindings)?;
    overlay.fixed = fixed(resource.fixed)?;
    Ok(overlay)
}

fn fixed(values: &[Input]) -> Result<BTreeMap<MemberPath, FixedValue>, NameError> {
    values
        .iter()
        .map(|value| match value {
            Input::String(member, value) => {
                Ok((path(member)?, FixedValue::String((*value).to_owned())))
            }
            Input::Boolean(member, value) => Ok((path(member)?, FixedValue::Boolean(*value))),
            Input::Filter(member, key, values) => {
                Ok((path(member)?, lowering::filter("Name", key, values)?))
            }
        })
        .collect()
}
