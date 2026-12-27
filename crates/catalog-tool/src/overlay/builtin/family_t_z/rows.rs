use super::{inventory, path, paths, token};
use crate::overlay::{
    Binding, FixedValue, Identity, NameError, OperationOverlay, OverlayClass, Paginator, Scope,
};

pub(super) enum IdentitySpec {
    Arn(&'static str),
    Key(&'static [&'static str]),
}

pub(super) enum BindingSpec {
    From(&'static str, &'static str, &'static str),
    Account(&'static str),
}

pub(super) enum FixedSpec {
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
    pub bindings: &'static [BindingSpec],
    pub fixed: &'static [FixedSpec],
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
            bindings: &[],
            fixed: &[],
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

    pub const fn tags(mut self, member: &'static str) -> Self {
        self.tags = Some(member);
        self
    }

    pub const fn bind(mut self, values: &'static [BindingSpec]) -> Self {
        self.bindings = values;
        self
    }

    pub const fn fixed(mut self, values: &'static [FixedSpec]) -> Self {
        self.fixed = values;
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
        for fixed in self.fixed {
            let (member, value) = match fixed {
                FixedSpec::String(member, value) => {
                    (*member, FixedValue::String((*value).to_owned()))
                }
                FixedSpec::Boolean(member, value) => (*member, FixedValue::Boolean(*value)),
            };
            operation.fixed.insert(path(member)?, value);
        }
        for binding in self.bindings {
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
        }
        operation.page_size = self.page_size;
        if self
            .bindings
            .iter()
            .any(|binding| matches!(binding, BindingSpec::From(..)))
        {
            operation.class = Some(OverlayClass::Expand);
        }
        Ok(operation)
    }
}

pub(super) fn compiled(rows: &[Row]) -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    rows.iter()
        .map(|row| Ok((row.operation, row.build()?)))
        .collect()
}
