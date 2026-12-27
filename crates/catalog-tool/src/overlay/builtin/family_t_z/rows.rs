use super::{inventory, path, paths, token};
use crate::overlay::{
    Binding, FixedValue, Identity, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
};

pub(super) const NEXT: Option<(&'static str, &'static str)> = Some(("NextToken", "NextToken"));

pub(super) const NEXT_LOWER: Option<(&'static str, &'static str)> =
    Some(("nextToken", "nextToken"));

pub(super) enum IdentitySpec {
    Arn(&'static str),
    Key(&'static [&'static str]),
}

#[derive(Clone, Copy)]
enum BindingSpec {
    From(&'static str, &'static str, &'static str),
    Account(&'static str),
}

#[derive(Clone, Copy)]
enum BindingSet {
    None,
    One(BindingSpec),
    Two(BindingSpec, BindingSpec),
}

impl BindingSet {
    fn has_from(&self) -> bool {
        match self {
            Self::None => false,
            Self::One(binding) => matches!(binding, BindingSpec::From(..)),
            Self::Two(first, second) => {
                matches!(first, BindingSpec::From(..)) || matches!(second, BindingSpec::From(..))
            }
        }
    }
}

enum FixedSpec {
    String(&'static str, &'static str),
    Boolean(&'static str, bool),
}

pub(super) struct Row {
    pub operation: &'static str,
    pub items: &'static str,
    pub identity: IdentitySpec,
    pub tokens: Option<(&'static str, &'static str)>,
    pub scope: Scope,
    pub queryable: &'static [&'static str],
    pub tags: Option<&'static str>,
    bindings: BindingSet,
    fixed: Option<FixedSpec>,
    pub page_size: Option<i64>,
    pub excluded: &'static [&'static str],
}

impl Row {
    pub const fn region(
        operation: &'static str,
        items: &'static str,
        identity: IdentitySpec,
        tokens: Option<(&'static str, &'static str)>,
        queryable: &'static [&'static str],
    ) -> Self {
        Self {
            operation,
            items,
            identity,
            tokens,
            scope: Scope::Region,
            queryable,
            tags: None,
            bindings: BindingSet::None,
            fixed: None,
            page_size: None,
            excluded: &[],
        }
    }

    pub const fn arn(
        operation: &'static str,
        items: &'static str,
        member: &'static str,
        tokens: Option<(&'static str, &'static str)>,
        queryable: &'static [&'static str],
    ) -> Self {
        Self::region(
            operation,
            items,
            IdentitySpec::Arn(member),
            tokens,
            queryable,
        )
    }

    pub const fn key(
        operation: &'static str,
        items: &'static str,
        members: &'static [&'static str],
        tokens: Option<(&'static str, &'static str)>,
        queryable: &'static [&'static str],
    ) -> Self {
        Self::region(
            operation,
            items,
            IdentitySpec::Key(members),
            tokens,
            queryable,
        )
    }

    pub const fn get_arn(
        operation: &'static str,
        items: &'static str,
        member: &'static str,
        queryable: &'static [&'static str],
    ) -> Self {
        Self::arn(operation, items, member, None, queryable)
    }

    pub const fn get_key(
        operation: &'static str,
        items: &'static str,
        members: &'static [&'static str],
        queryable: &'static [&'static str],
    ) -> Self {
        Self::key(operation, items, members, None, queryable)
    }

    pub const fn list_arn(
        operation: &'static str,
        items: &'static str,
        member: &'static str,
        tokens: Option<(&'static str, &'static str)>,
        page: i64,
        queryable: &'static [&'static str],
    ) -> Self {
        Self::arn(operation, items, member, tokens, queryable).page(page)
    }

    pub const fn list_key(
        operation: &'static str,
        items: &'static str,
        members: &'static [&'static str],
        tokens: Option<(&'static str, &'static str)>,
        page: i64,
        queryable: &'static [&'static str],
    ) -> Self {
        Self::key(operation, items, members, tokens, queryable).page(page)
    }

    pub const fn tags(mut self, member: &'static str) -> Self {
        self.tags = Some(member);
        self
    }

    pub const fn from(
        mut self,
        input: &'static str,
        parent: &'static str,
        field: &'static str,
    ) -> Self {
        self.bindings = BindingSet::One(BindingSpec::From(input, parent, field));
        self
    }

    pub const fn same(mut self, input: &'static str, parent: &'static str) -> Self {
        self.bindings = BindingSet::One(BindingSpec::From(input, parent, input));
        self
    }

    pub const fn same2(
        mut self,
        first: (&'static str, &'static str),
        second: (&'static str, &'static str),
    ) -> Self {
        self.bindings = BindingSet::Two(
            BindingSpec::From(first.0, first.1, first.0),
            BindingSpec::From(second.0, second.1, second.0),
        );
        self
    }

    pub const fn account(mut self, input: &'static str) -> Self {
        self.bindings = BindingSet::One(BindingSpec::Account(input));
        self
    }

    pub const fn fixed_string(mut self, member: &'static str, value: &'static str) -> Self {
        self.fixed = Some(FixedSpec::String(member, value));
        self
    }

    pub const fn fixed_bool(mut self, member: &'static str, value: bool) -> Self {
        self.fixed = Some(FixedSpec::Boolean(member, value));
        self
    }

    pub const fn page(mut self, size: i64) -> Self {
        self.page_size = Some(size);
        self
    }

    pub const fn exclude(mut self, values: &'static [&'static str]) -> Self {
        self.excluded = values;
        self
    }

    pub(super) fn build(&self) -> Result<OperationOverlay, NameError> {
        let identity = match self.identity {
            IdentitySpec::Arn(member) => Identity::Arn(path(member)?),
            IdentitySpec::Key(members) => Identity::Key(paths(members)?),
        };
        let paginator = match self.tokens {
            Some((input, output)) => token(input, output)?,
            None => Paginator::None,
        };
        let mut operation = inventory(self.items, identity, paginator, self.scope)?;
        operation.queryable = paths(self.queryable)?;
        operation.tags = self.tags.map(path).transpose()?;
        operation.exclude_response_members = paths(self.excluded)?;
        if let Some(fixed) = &self.fixed {
            let (member, value) = match fixed {
                FixedSpec::String(member, value) => {
                    (*member, FixedValue::String((*value).to_owned()))
                }
                FixedSpec::Boolean(member, value) => (*member, FixedValue::Boolean(*value)),
            };
            operation.fixed.insert(path(member)?, value);
        }
        match self.bindings {
            BindingSet::None => {}
            BindingSet::One(binding) => apply_binding(&mut operation, binding)?,
            BindingSet::Two(first, second) => {
                apply_binding(&mut operation, first)?;
                apply_binding(&mut operation, second)?;
            }
        }
        operation.page_size = self.page_size;
        if self.bindings.has_from() {
            operation.class = Some(OverlayClass::Expand);
        }
        Ok(operation)
    }
}

fn apply_binding(operation: &mut OperationOverlay, binding: BindingSpec) -> Result<(), NameError> {
    match binding {
        BindingSpec::From(input, parent, field) => {
            operation.bind.insert(
                path(input)?,
                Binding::From {
                    operation: super::name(parent)?,
                    path: path(field)?,
                },
            );
        }
        BindingSpec::Account(input) => {
            operation.bind.insert(path(input)?, Binding::Account);
        }
    }
    Ok(())
}

pub(super) fn compiled(rows: &[Row]) -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    rows.iter()
        .map(|row| Ok((row.operation, row.build()?)))
        .collect()
}

pub(super) fn compiled_all(
    parts: &[&[Row]],
) -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    parts
        .iter()
        .flat_map(|part| part.iter().map(|row| Ok((row.operation, row.build()?))))
        .collect()
}
