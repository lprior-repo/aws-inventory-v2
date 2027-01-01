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
    AnyParent(&'static str, &'static [(&'static str, &'static str)]),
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
    const fn new(operation: &'static str, items: &'static str, identity: ResourceIdentity) -> Self {
        Self {
            operation,
            items,
            identity,
            token: Some(("NextToken", "NextToken")),
            scope: Scope::Region,
            input: &[],
            tags: None,
            queryable: &[],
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
    Inventory::new(operation, items, ResourceIdentity::Arn(member))
}

pub(super) const fn key(
    operation: &'static str,
    items: &'static str,
    members: &'static [&'static str],
) -> Inventory {
    Inventory::new(operation, items, ResourceIdentity::Key(members))
}

pub(super) const fn correlated(
    operation: &'static str,
    items: &'static str,
    request: &'static str,
    selected: &'static [&'static str],
) -> Inventory {
    Inventory::new(
        operation,
        items,
        ResourceIdentity::Correlated(request, selected),
    )
}

pub(super) const fn correlated_request(
    operation: &'static str,
    items: &'static str,
    requests: &'static [&'static str],
    selected: &'static [&'static str],
) -> Inventory {
    Inventory::new(
        operation,
        items,
        ResourceIdentity::CorrelatedRequest(requests, selected),
    )
}

pub(super) const fn template(
    operation: &'static str,
    items: &'static str,
    template: &'static str,
    members: &'static [&'static str],
) -> Inventory {
    Inventory::new(
        operation,
        items,
        ResourceIdentity::Template(template, members),
    )
}

pub(super) enum Rule {
    Defer(&'static str, &'static str),
    Deny(DenyReason, &'static [&'static str]),
}

pub(super) struct Policy {
    pub(super) name: &'static str,
    pub(super) inventory: &'static [Inventory],
    pub(super) selectors: &'static [&'static str],
    pub(super) tags: &'static [&'static str],
    pub(super) adjustments: &'static [Adjustment],
    pub(super) rules: &'static [Rule],
}

impl Policy {
    pub(super) fn build(&self) -> Result<ServiceOverlay, NameError> {
        let capacity = self
            .rules
            .iter()
            .map(|rule| match rule {
                Rule::Defer(..) => 1,
                Rule::Deny(_, names) => names.len(),
            })
            .chain([self.inventory.len(), self.selectors.len(), self.tags.len()])
            .sum();
        let mut operations = Vec::with_capacity(capacity);
        for call in self.inventory {
            operations.push(operation(call)?);
        }
        for rule in self.rules {
            match *rule {
                Rule::Defer(name, reason) => operations.push((name, lowering::deferred(reason))),
                Rule::Deny(reason, names) => {
                    operations.extend(names.iter().map(|&name| (name, lowering::denied(reason))))
                }
            }
        }
        operations.extend(
            self.selectors
                .iter()
                .chain(self.tags)
                .map(|&name| (name, crate::overlay::model_defer::deferred())),
        );
        let mut overlay = service(self.name, operations)?;
        adjust(&mut overlay, self.adjustments)?;
        Ok(overlay)
    }
}

fn operation(spec: &Inventory) -> Result<(&'static str, OperationOverlay), NameError> {
    let mut overlay = lowering::operation(
        lowering::class(
            spec.input
                .iter()
                .any(|input| matches!(input, Input::Parent(..) | Input::AnyParent(..))),
        ),
        spec.scope,
        spec.items,
        identity(&spec.identity)?,
        lowering::paginator(path, &spec.token)?,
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
            let (resolved_member, binding) =
                lowering::from_entry(path, path, member, operation, source)?;
            overlay.bind.insert(resolved_member, binding);
        }
        Input::AnyParent(member, parents) => {
            let alternatives = parents
                .iter()
                .map(|(operation, source)| {
                    Ok(crate::overlay::BindingAlternative {
                        operation: OperationName::new(operation)?,
                        source: ContextSource::SelectedItem,
                        path: path(source)?,
                    })
                })
                .collect::<Result<Vec<_>, NameError>>()?;
            overlay
                .bind
                .insert(path(member)?, Binding::FromAny(alternatives));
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
        Input::String(..)
        | Input::Timestamp(..)
        | Input::Boolean(..)
        | Input::Strings(..)
        | Input::Structure(..)
        | Input::Filter(..) => {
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
        Input::Account(_)
        | Input::AccountList(_)
        | Input::Parent(..)
        | Input::AnyParent(..)
        | Input::Context(..) => {
            return Ok(None);
        }
    };
    Ok(Some(value))
}

pub(super) enum Adjustment {
    SecurityHub,
    Routing,
    PageSize(&'static str, i64),
    ExcludeMembers(&'static str, &'static [&'static str]),
    RowPolicy {
        operation: &'static str,
        field: &'static str,
    },
}

fn adjust(service: &mut ServiceOverlay, adjustments: &[Adjustment]) -> Result<(), NameError> {
    for adjustment in adjustments {
        match adjustment {
            Adjustment::SecurityHub => super::securityhub::adjust(service)?,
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

fn page_size(service: &mut ServiceOverlay, operation: &str, size: i64) -> Result<(), NameError> {
    operation_mut(service, operation)?.page_size = Some(size);
    Ok(())
}
