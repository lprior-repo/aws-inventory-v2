use super::super::{lowering, path, service};
use crate::classes::DenyReason;
use crate::overlay::{
    Binding, ContextSource, FixedValue, Identity, MemberPath, NameError, OperationName,
    OperationOverlay, RequestRouting, RowOperand, RowPredicate, RowValueType, Scope,
    ServiceOverlay,
};
use inventory_core::record::Time;

pub(super) enum ResourceIdentity {
    Arn(&'static str),
    Key(&'static [&'static str]),
    CorrelatedRequest(&'static [&'static str], &'static [&'static str]),
    Correlated(&'static str, &'static [&'static str]),
    Template(&'static str, &'static [&'static str]),
}

pub(super) enum Input {
    Account(&'static str),
    AccountList(&'static str),
    Parent(&'static str, &'static str, &'static str),
    Context(&'static str, &'static str, &'static str),
    String(&'static str, &'static str),
    Timestamp(&'static str, i64, u32),
    Boolean(&'static str, bool),
    Strings(&'static str, &'static [&'static str]),
    Structure(&'static str, &'static [(&'static str, &'static str)]),
    Filter(
        &'static str,
        &'static str,
        &'static str,
        &'static [&'static str],
    ),
}

pub(super) struct Inventory {
    pub operation: &'static str,
    pub items: &'static str,
    pub identity: ResourceIdentity,
    pub token: Option<(&'static str, &'static str)>,
    pub scope: Scope,
    pub input: &'static [Input],
    pub tags: Option<&'static str>,
    pub queryable: &'static [&'static str],
}

impl Inventory {
    pub(super) const NEXT_REGION: Self = Self {
        operation: "",
        items: "",
        identity: ResourceIdentity::Arn(""),
        token: Some(("NextToken", "NextToken")),
        scope: Scope::Region,
        input: &[],
        tags: None,
        queryable: &[],
    };
    pub(super) const fn arn(
        operation: &'static str,
        items: &'static str,
        member: &'static str,
        base: Self,
    ) -> Self {
        Self {
            operation,
            items,
            identity: ResourceIdentity::Arn(member),
            ..base
        }
    }

    pub(super) const fn key(
        operation: &'static str,
        items: &'static str,
        members: &'static [&'static str],
        base: Self,
    ) -> Self {
        Self {
            operation,
            items,
            identity: ResourceIdentity::Key(members),
            ..base
        }
    }

    pub(super) const fn correlated(
        operation: &'static str,
        items: &'static str,
        request: &'static str,
        selected: &'static [&'static str],
        base: Self,
    ) -> Self {
        Self {
            operation,
            items,
            identity: ResourceIdentity::Correlated(request, selected),
            ..base
        }
    }

    pub(super) const fn correlated_request(
        operation: &'static str,
        items: &'static str,
        requests: &'static [&'static str],
        selected: &'static [&'static str],
        base: Self,
    ) -> Self {
        Self {
            operation,
            items,
            identity: ResourceIdentity::CorrelatedRequest(requests, selected),
            ..base
        }
    }

    pub(super) const fn template(
        operation: &'static str,
        items: &'static str,
        template: &'static str,
        members: &'static [&'static str],
        base: Self,
    ) -> Self {
        Self {
            operation,
            items,
            identity: ResourceIdentity::Template(template, members),
            ..base
        }
    }

    pub(super) const fn input(mut self, input: &'static [Input]) -> Self {
        self.input = input;
        self
    }

    pub(super) const fn lower(mut self) -> Self {
        self.token = Some(("nextToken", "nextToken"));
        self
    }

    pub(super) const fn marker(mut self) -> Self {
        self.token = Some(("Marker", "Marker"));
        self
    }

    pub(super) const fn none(mut self) -> Self {
        self.token = None;
        self
    }

    pub(super) const fn page_next(mut self) -> Self {
        self.token = Some(("PageToken", "NextPageToken"));
        self
    }

    pub(super) const fn continuation(mut self) -> Self {
        self.token = Some(("continuationToken", "continuationToken"));
        self
    }

    pub(super) const fn marker_next(mut self) -> Self {
        self.token = Some(("Marker", "NextMarker"));
        self
    }

    pub(super) const fn page(mut self) -> Self {
        self.token = Some(("PageToken", "PageToken"));
        self
    }

    pub(super) const fn tags(mut self, tags: &'static str) -> Self {
        self.tags = Some(tags);
        self
    }

    pub(super) const fn query(mut self, queryable: &'static [&'static str]) -> Self {
        self.queryable = queryable;
        self
    }

    pub(super) const fn scope(mut self, scope: Scope) -> Self {
        self.scope = scope;
        self
    }
}

pub(super) const fn arn(
    operation: &'static str,
    items: &'static str,
    member: &'static str,
) -> Inventory {
    Inventory::arn(operation, items, member, Inventory::NEXT_REGION)
}

pub(super) const fn key(
    operation: &'static str,
    items: &'static str,
    members: &'static [&'static str],
) -> Inventory {
    Inventory::key(operation, items, members, Inventory::NEXT_REGION)
}

pub(super) const fn correlated(
    operation: &'static str,
    items: &'static str,
    request: &'static str,
    selected: &'static [&'static str],
) -> Inventory {
    Inventory::correlated(operation, items, request, selected, Inventory::NEXT_REGION)
}

pub(super) const fn correlated_request(
    operation: &'static str,
    items: &'static str,
    requests: &'static [&'static str],
    selected: &'static [&'static str],
) -> Inventory {
    Inventory::correlated_request(operation, items, requests, selected, Inventory::NEXT_REGION)
}

pub(super) const fn template(
    operation: &'static str,
    items: &'static str,
    template: &'static str,
    members: &'static [&'static str],
) -> Inventory {
    Inventory::template(operation, items, template, members, Inventory::NEXT_REGION)
}

pub(super) struct Decisions {
    pub(super) deferred: &'static [(&'static str, &'static str)],
    pub(super) denied: &'static [(DenyReason, &'static [&'static str])],
}

pub(super) fn denied_only(
    key: &str,
    denied: &'static [(DenyReason, &'static [&'static str])],
) -> Result<ServiceOverlay, NameError> {
    reviewed(
        key,
        &[],
        &[Decisions {
            deferred: &[],
            denied,
        }],
    )
}

pub(super) fn reviewed(
    key: &str,
    inventory: &[&[Inventory]],
    decisions: &[Decisions],
) -> Result<ServiceOverlay, NameError> {
    let calls = inventory.iter().flat_map(|rows| rows.iter()).map(operation);
    let blocked = decisions.iter().flat_map(|group| {
        let deferred = group
            .deferred
            .iter()
            .map(|(name, reason)| Ok((*name, lowering::deferred(reason))));
        let denied = group.denied.iter().flat_map(|(reason, names)| {
            names
                .iter()
                .map(|name| Ok((*name, lowering::denied(*reason))))
        });
        deferred.chain(denied)
    });
    let modeled = super::model_diagnostics::for_service(key)
        .map(|name| Ok((name, crate::overlay::model_defer::deferred())));
    service(
        key,
        calls
            .chain(blocked)
            .chain(modeled)
            .collect::<Result<Vec<_>, NameError>>()?,
    )
}

fn operation(spec: &Inventory) -> Result<(&'static str, OperationOverlay), NameError> {
    let mut overlay = lowering::operation(
        lowering::class(
            spec.input
                .iter()
                .any(|input| matches!(input, Input::Parent(..))),
        ),
        spec.scope,
        spec.items,
        identity(&spec.identity)?,
        lowering::paginator(path, spec.token)?,
    )?;
    overlay.queryable = queryable(spec)?;
    overlay.tags = spec.tags.map(path).transpose()?;
    Ok((
        spec.operation,
        spec.input.iter().try_fold(overlay, bind_input)?,
    ))
}

fn identity(spec: &ResourceIdentity) -> Result<Identity, NameError> {
    Ok(match spec {
        ResourceIdentity::Arn(member) => lowering::identity_arn(path, member)?,
        ResourceIdentity::Key(members) => lowering::identity_key(path, members)?,
        ResourceIdentity::Correlated(request, selected) => {
            lowering::identity_correlated(path, &[*request], selected)?
        }
        ResourceIdentity::CorrelatedRequest(requests, selected) => {
            lowering::identity_correlated(path, requests, selected)?
        }
        ResourceIdentity::Template(template, _) => Identity::Template((*template).to_owned()),
    })
}

fn queryable(spec: &Inventory) -> Result<Vec<MemberPath>, NameError> {
    let members = match &spec.identity {
        ResourceIdentity::Arn(member) => std::slice::from_ref(member),
        ResourceIdentity::Correlated(_, members)
        | ResourceIdentity::CorrelatedRequest(_, members)
        | ResourceIdentity::Key(members)
        | ResourceIdentity::Template(_, members) => *members,
    };
    members
        .iter()
        .chain(spec.queryable)
        .map(|member| path(member))
        .collect()
}

fn bind_input(mut overlay: OperationOverlay, input: &Input) -> Result<OperationOverlay, NameError> {
    match input {
        Input::Account(member) => {
            overlay.bind.insert(path(member)?, Binding::Account);
        }
        Input::AccountList(member) => {
            overlay.bind.insert(path(member)?, Binding::AccountList);
        }
        Input::Parent(member, operation, source) => {
            let (member, binding) = lowering::from_entry(path, path, member, operation, source)?;
            overlay.bind.insert(member, binding);
        }
        Input::Context(member, operation, source) => {
            overlay.bind.insert(
                path(member)?,
                Binding::Context {
                    operation: OperationName::new(operation)?,
                    source: ContextSource::Request,
                    path: path(source)?,
                },
            );
        }
        _ => {
            if let Some((member, value)) = fixed_input(input)? {
                overlay.fixed.insert(path(member)?, value);
            }
        }
    }
    Ok(overlay)
}

fn fixed_input(input: &Input) -> Result<Option<(&str, FixedValue)>, NameError> {
    let value = match input {
        Input::String(member, value) => (*member, FixedValue::String((*value).to_owned())),
        Input::Boolean(member, value) => (*member, FixedValue::Boolean(*value)),
        Input::Strings(member, values) => (*member, lowering::strings(values)),
        Input::Timestamp(member, seconds, nanos) => (
            *member,
            FixedValue::Timestamp(Time::new(*seconds, *nanos).map_err(|_| NameError {
                value: "timestamp nanoseconds out of range".to_owned(),
            })?),
        ),
        Input::Structure(member, values) => (
            *member,
            FixedValue::structure(
                values
                    .iter()
                    .map(|(name, value)| (*name, FixedValue::String((*value).to_owned()))),
            )?,
        ),
        Input::Filter(member, key, value, values) => {
            (*member, lowering::filter(key, value, values)?)
        }
        Input::Account(_) | Input::AccountList(_) | Input::Parent(..) | Input::Context(..) => {
            return Ok(None);
        }
    };
    Ok(Some(value))
}

pub(super) enum Adjustment {
    Routing,
    PageSize(&'static str, i64),
    ExcludeMembers(&'static str, &'static [&'static str]),
    RowPolicy {
        operation: &'static str,
        field: &'static str,
    },
}

pub(super) fn adjust(
    service: &mut ServiceOverlay,
    adjustments: &[Adjustment],
) -> Result<(), NameError> {
    for adjustment in adjustments {
        match adjustment {
            Adjustment::Routing => {
                service
                    .operations
                    .values_mut()
                    .for_each(|operation| operation.routing = RequestRouting::S3Control);
            }
            Adjustment::PageSize(operation, size) => page_size(service, operation, *size)?,
            Adjustment::ExcludeMembers(operation, members) => {
                super::super::exclude_members(service, operation, members)?;
            }
            Adjustment::RowPolicy { operation, field } => {
                operation_mut(service, operation)?.row_policy.owned =
                    Some(RowPredicate::Absent(RowOperand {
                        source: ContextSource::SelectedItem,
                        path: MemberPath::selected(field)?,
                        value_type: RowValueType::String,
                    }));
            }
        }
    }
    Ok(())
}

fn operation_mut<'a>(
    service: &'a mut ServiceOverlay,
    operation: &str,
) -> Result<&'a mut OperationOverlay, NameError> {
    service
        .operations
        .get_mut(&OperationName::new(operation)?)
        .ok_or_else(|| NameError {
            value: format!("{}/{operation}: operation absent", service.service),
        })
}

pub(super) fn page_size(
    service: &mut ServiceOverlay,
    operation: &str,
    size: i64,
) -> Result<(), NameError> {
    operation_mut(service, operation)?.page_size = Some(size);
    Ok(())
}
