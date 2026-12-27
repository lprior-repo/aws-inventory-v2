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
pub(super) enum BindingSpec {
    From(&'static str, &'static str, &'static str),
    Account(&'static str),
}

impl BindingSpec {
    pub(super) const fn same(input: &'static str, parent: &'static str) -> Self {
        Self::From(input, parent, input)
    }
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
    pub queryable: &'static [&'static str],
    pub tags: Option<&'static str>,
    pub bindings: &'static [BindingSpec],
    pub fixed: Option<FixedSpec>,
    pub page_size: Option<i64>,
    pub excluded: &'static [&'static str],
}

impl Row {
    pub(super) const fn new(
        operation: &'static str,
        items: &'static str,
        identity: IdentitySpec,
        queryable: &'static [&'static str],
    ) -> Self {
        Self {
            operation,
            items,
            identity,
            queryable,
            tokens: None,
            tags: None,
            bindings: &[],
            fixed: None,
            page_size: None,
            excluded: &[],
        }
    }

    fn build(&self) -> Result<OperationOverlay, NameError> {
        let identity = match self.identity {
            IdentitySpec::Arn(member) => Identity::Arn(path(member)?),
            IdentitySpec::Key(members) => Identity::Key(paths(members)?),
        };
        let paginator = match self.tokens {
            Some((input, output)) => token(input, output)?,
            None => Paginator::None,
        };
        let mut operation = inventory(self.items, identity, paginator, Scope::Region)?;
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
        for &binding in self.bindings {
            apply_binding(&mut operation, binding)?;
        }
        operation.page_size = self.page_size;
        Ok(operation)
    }
}

fn apply_binding(operation: &mut OperationOverlay, binding: BindingSpec) -> Result<(), NameError> {
    match binding {
        BindingSpec::From(input, parent, field) => {
            operation.class = Some(OverlayClass::Expand);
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
    compiled_all(&[rows])
}

pub(super) fn compiled_all(
    parts: &[&[Row]],
) -> Result<Vec<(&'static str, OperationOverlay)>, NameError> {
    parts
        .iter()
        .flat_map(|part| part.iter().map(|row| Ok((row.operation, row.build()?))))
        .collect()
}
