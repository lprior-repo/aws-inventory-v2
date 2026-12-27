use super::super::{lowering, path, service};
use crate::{
    classes::DenyReason,
    overlay::{
        FixedValue, Identity, MemberPath, NameError, OperationOverlay, OverlayClass, Paginator,
        Scope, ServiceOverlay,
    },
};

pub(super) type Entry = (&'static str, OperationOverlay);
pub(super) type Query = &'static [&'static str];
pub(super) type Bindings = &'static [(&'static str, &'static str, &'static str)];
pub(super) type Decision = (&'static str, Review);

#[derive(Clone, Copy)]
pub(super) enum Review {
    Summary(&'static str),
    Requires(&'static str, &'static str),
    Directory(&'static str),
    Mutating(&'static str),
    FreeTier(&'static str),
    Custom(&'static str, &'static str),
    Exact(&'static str),
}

impl Review {
    pub(super) const fn summary(excerpt: &'static str) -> Self {
        Self::Summary(excerpt)
    }
    pub(super) const fn requires(fields: &'static str, excerpt: &'static str) -> Self {
        Self::Requires(fields, excerpt)
    }
    pub(super) const fn directory(excerpt: &'static str) -> Self {
        Self::Directory(excerpt)
    }
    pub(super) const fn mutating(excerpt: &'static str) -> Self {
        Self::Mutating(excerpt)
    }
    pub(super) const fn free_tier(excerpt: &'static str) -> Self {
        Self::FreeTier(excerpt)
    }
    pub(super) const fn custom(prefix: &'static str, excerpt: &'static str) -> Self {
        Self::Custom(prefix, excerpt)
    }
    pub(super) const fn exact(reason: &'static str) -> Self {
        Self::Exact(reason)
    }

    fn render(self) -> String {
        const SUMMARY: &str = "Not a reviewed resource-enumeration policy; the operation remains noncallable rather than implying complete collection.";
        const DIRECTORY: &str = "These APIs operate on directory users/groups and memberships (directory content), not AWS resource metadata. No directory object content is authorized.";
        const MUTATING: &str =
            "State-changing operation; no inventory read capability is approved.";
        const FREE_TIER: &str = "Free Tier account-plan, usage, and activity APIs describe billing/usage rather than independently identifiable AWS infrastructure resources.";
        match self {
            Self::Summary(excerpt) => format!("{SUMMARY} Pinned operation: {excerpt}"),
            Self::Requires(fields, excerpt) => format!(
                "Requires {fields}; no reviewed complete parent binding and selected-item resource identity is authorized for this operation. Pinned operation: {excerpt}"
            ),
            Self::Directory(excerpt) => format!("{DIRECTORY} Pinned operation: {excerpt}"),
            Self::Mutating(excerpt) => format!("{MUTATING} Pinned operation: {excerpt}"),
            Self::FreeTier(excerpt) => format!("{FREE_TIER} Pinned operation: {excerpt}"),
            Self::Custom(prefix, excerpt) => format!("{prefix} Pinned operation: {excerpt}"),
            Self::Exact(reason) => reason.to_owned(),
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum K {
    Arn(&'static str),
    Key(&'static [&'static str]),
    Correlated(&'static [&'static str], &'static [&'static str]),
    RequestInteger(&'static str, &'static str),
}
#[derive(Clone, Copy)]
pub(super) enum P {
    None,
    Token(&'static str, &'static str),
    Truncated(&'static str, &'static str, &'static str),
}
#[derive(Clone, Copy)]
pub(super) struct Op {
    pub operation: &'static str,
    pub items: &'static str,
    pub identity: K,
    pub paginator: P,
    pub query: Query,
    pub bind: Bindings,
    pub inherited: &'static [(&'static str, &'static str, &'static str)],
    pub tags: Option<&'static str>,
    pub excluded: &'static [&'static str],
    pub account: bool,
    pub without_settings: bool,
    pub fixed: Option<(&'static str, &'static str)>,
    pub fixed_integer: Option<(&'static str, i64)>,
    pub timestamp: Option<&'static str>,
}

pub(super) const fn op(
    operation: &'static str,
    items: &'static str,
    identity: K,
    paginator: P,
) -> Op {
    Op {
        operation,
        items,
        identity,
        paginator,
        query: &[],
        bind: &[],
        inherited: &[],
        tags: None,
        excluded: &[],
        account: false,
        without_settings: false,
        fixed: None,
        fixed_integer: None,
        timestamp: None,
    }
}

pub(super) const fn listed(
    operation: &'static str,
    items: &'static str,
    identity: K,
    paginator: P,
    query: Query,
) -> Op {
    op(operation, items, identity, paginator).query(query)
}

pub(super) const fn bound(
    operation: &'static str,
    items: &'static str,
    identity: K,
    paginator: P,
    bind: Bindings,
    query: Query,
) -> Op {
    op(operation, items, identity, paginator)
        .bind(bind)
        .query(query)
}

pub(super) const fn karn(member: &'static str) -> K {
    K::Arn(member)
}
pub(super) const fn arn() -> K {
    karn("arn")
}
pub(super) const fn kkey(members: &'static [&'static str]) -> K {
    K::Key(members)
}
pub(super) const fn corr(request: &'static [&'static str], selected: &'static [&'static str]) -> K {
    K::Correlated(request, selected)
}
pub(super) const fn corr_int(request: &'static str, selected: &'static str) -> K {
    K::RequestInteger(request, selected)
}
pub(super) const fn page() -> P {
    P::None
}
pub(super) const fn tok(output: &'static str) -> P {
    P::Token("nextToken", output)
}
pub(super) const fn next_token() -> P {
    tok2("NextToken", "NextToken")
}
pub(super) const fn next() -> P {
    tok("nextToken")
}
pub(super) const fn tok2(input: &'static str, output: &'static str) -> P {
    P::Token(input, output)
}
pub(super) const fn marker() -> P {
    tok2("Marker", "Marker")
}
pub(super) const fn trunc(input: &'static str, output: &'static str, more: &'static str) -> P {
    P::Truncated(input, output, more)
}

impl Op {
    pub(super) const fn query(mut self, values: Query) -> Self {
        self.query = values;
        self
    }
    pub(super) const fn bind(mut self, values: Bindings) -> Self {
        self.bind = values;
        self
    }
    pub(super) const fn inherit(
        mut self,
        values: &'static [(&'static str, &'static str, &'static str)],
    ) -> Self {
        self.inherited = values;
        self
    }
    pub(super) const fn tags(mut self, member: &'static str) -> Self {
        self.tags = Some(member);
        self
    }
    pub(super) const fn exclude(mut self, values: &'static [&'static str]) -> Self {
        self.excluded = values;
        self
    }
    pub(super) const fn account(mut self) -> Self {
        self.account = true;
        self
    }
    pub(super) const fn no_settings(mut self) -> Self {
        self.without_settings = true;
        self
    }
    pub(super) const fn string(mut self, input: &'static str, value: &'static str) -> Self {
        self.fixed = Some((input, value));
        self
    }
    pub(super) const fn integer(mut self, input: &'static str, value: i64) -> Self {
        self.fixed_integer = Some((input, value));
        self
    }
    pub(super) const fn timestamp(mut self, input: &'static str) -> Self {
        self.timestamp = Some(input);
        self
    }
    pub(super) fn entry(self) -> Result<Entry, NameError> {
        let identity = match self.identity {
            K::Arn(member) => lowering::identity_arn(path, member)?,
            K::Key(members) => lowering::identity_key(path, members)?,
            K::Correlated(request, selected) => {
                lowering::identity_correlated(MemberPath::new, request, selected)?
            }
            K::RequestInteger(request, selected) => Identity::CorrelatedKey(vec![
                crate::overlay::IdentityField::Request(MemberPath::new(request)?),
                crate::overlay::IdentityField::SelectedInteger {
                    path: MemberPath::new(selected)?,
                    minimum: i64::from(i32::MIN),
                    maximum: i64::from(i32::MAX),
                },
            ]),
        };
        let paginator = match self.paginator {
            P::None => Paginator::None,
            P::Token(input, output) => lowering::token(MemberPath::new, input, output)?,
            P::Truncated(input, output, more) => {
                lowering::truncated(MemberPath::new, input, output, more)?
            }
        };
        let scope = if self.account {
            Scope::Account
        } else {
            Scope::Region
        };
        let mut plan = lowering::operation(
            OverlayClass::Enumerate,
            scope,
            self.items,
            identity,
            paginator,
        )?;
        plan.queryable = lowering::members(path, self.query)?;
        plan.bind = lowering::from_entries(MemberPath::new, path, self.bind)?;
        for (input, operation, member) in self.inherited {
            let (input, binding) =
                lowering::context_entry(MemberPath::new, input, operation, member)?;
            plan.bind.insert(input, binding);
        }
        if let Some(tags) = self.tags {
            plan.tags = Some(MemberPath::selected(tags)?);
        }
        plan.exclude_response_members = lowering::members(path, self.excluded)?;
        if let Some((input, value)) = self.fixed {
            plan.fixed.insert(
                MemberPath::new(input)?,
                FixedValue::String(value.to_owned()),
            );
        }
        if let Some((input, value)) = self.fixed_integer {
            plan.fixed
                .insert(MemberPath::new(input)?, FixedValue::Integer(value));
        }
        if self.without_settings {
            plan.fixed.insert(
                MemberPath::new("WithoutSettings")?,
                FixedValue::Boolean(true),
            );
        }
        if let Some(input) = self.timestamp {
            let time = inventory_core::record::Time::new(0, 0).map_err(|_| NameError {
                value: "epoch timestamp".to_owned(),
            })?;
            plan.fixed
                .insert(MemberPath::new(input)?, FixedValue::Timestamp(time));
        }
        if !self.bind.is_empty() || !self.inherited.is_empty() {
            plan.class = Some(OverlayClass::Expand);
        }
        Ok((self.operation, plan))
    }
}

macro_rules! inventory_rows {
    ($($operation:literal => $build:ident($($arg:expr),+) $(.$method:ident($($value:expr),*))*,)+) => {
        super::support::entries(&[$(
            super::support::$build($operation, $($arg),+)$(.$method($($value),*))*
        ),+])
    };
}

pub(super) use inventory_rows;

macro_rules! decisions {
    ($($operation:literal => $reason:expr,)+) => {
        pub(super) const ENTRIES: &[super::support::Decision] = &[$(($operation, $reason)),+];
    };
}

pub(super) use decisions;

pub(super) fn entries(values: &[Op]) -> Result<Vec<Entry>, NameError> {
    values.iter().map(|value| value.entry()).collect()
}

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

pub(super) fn queried(mut entry: Entry, members: &[&str]) -> Result<Entry, NameError> {
    entry.1.queryable = lowering::members(path, members)?;
    Ok(entry)
}

pub(super) fn deferred(operation: &'static str, reason: &str) -> Entry {
    (operation, lowering::deferred(reason))
}

pub(super) fn denied(operation: &'static str, reason: DenyReason) -> Entry {
    (operation, lowering::denied(reason))
}

pub(super) fn denied_only(
    service_name: &'static str,
    denials: &'static [(&'static str, DenyReason)],
) -> Result<ServiceOverlay, NameError> {
    reviewed(service_name, Vec::new(), &[], denials)
}

pub(super) fn deferred_only(
    service_name: &'static str,
    dispositions: &'static [&'static [Decision]],
) -> Result<ServiceOverlay, NameError> {
    reviewed(service_name, Vec::new(), dispositions, &[])
}

pub(super) fn reviewed(
    service_name: &str,
    callable: Vec<Entry>,
    dispositions: &[&[Decision]],
    denials: &[(&'static str, DenyReason)],
) -> Result<ServiceOverlay, NameError> {
    reviewed_with_model_deferrals(service_name, callable, dispositions, denials, &[])
}

pub(super) fn reviewed_with_model_deferrals(
    service_name: &str,
    callable: Vec<Entry>,
    dispositions: &[&[Decision]],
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
                    .map(|&(operation, reason)| deferred(operation, &reason.render())),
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
