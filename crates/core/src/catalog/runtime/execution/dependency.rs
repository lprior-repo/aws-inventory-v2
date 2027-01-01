use super::{BindingSource, ExecutionIndexError};
use crate::catalog::runtime::BindingAlternativePlan;

const MAX_SOURCE_DEPTH: usize = 16;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Producer<'a> {
    pub service: &'a str,
    pub operation: &'a str,
    pub branch: Option<&'a str>,
}

pub(super) enum Dependency<'a> {
    Producer(Producer<'a>),
    Alternatives(&'a [BindingAlternativePlan]),
    AnyProducer,
    Independent,
}

pub(super) fn dependency(source: &BindingSource) -> Result<Dependency<'_>, ExecutionIndexError> {
    let mut leaf = source;
    for _ in 1..MAX_SOURCE_DEPTH {
        let BindingSource::Transformed { source: inner, .. } = leaf else {
            break;
        };
        leaf = inner;
    }
    match leaf {
        BindingSource::ContextFromBranch {
            service,
            operation,
            branch,
            ..
        } => Ok(Dependency::Producer(Producer {
            service,
            operation,
            branch: Some(branch),
        })),
        BindingSource::Operation {
            service, operation, ..
        }
        | BindingSource::OperationArn {
            service, operation, ..
        }
        | BindingSource::OperationUrl {
            service, operation, ..
        }
        | BindingSource::Context {
            service, operation, ..
        } => Ok(Dependency::Producer(Producer {
            service,
            operation,
            branch: None,
        })),
        BindingSource::ParentIdentity { .. } => Ok(Dependency::AnyProducer),
        BindingSource::Alternatives(alternatives) => {
            if alternatives.is_empty() || alternatives.len() > 8 {
                return Err(ExecutionIndexError::Inconsistent);
            }
            Ok(Dependency::Alternatives(alternatives))
        }
        BindingSource::Account
        | BindingSource::AccountList
        | BindingSource::Region
        | BindingSource::RegionList
        | BindingSource::Fixed(_) => Ok(Dependency::Independent),
        BindingSource::Transformed { .. } => Err(ExecutionIndexError::SourceDepth),
    }
}

pub(super) fn is_dependent(source: &BindingSource) -> Result<bool, ExecutionIndexError> {
    dependency(source).map(|value| !matches!(value, Dependency::Independent))
}

pub(super) fn producers(value: Dependency<'_>) -> impl Iterator<Item = Producer<'_>> {
    let single = match &value {
        Dependency::Producer(producer) => Some(*producer),
        Dependency::Alternatives(_) | Dependency::AnyProducer | Dependency::Independent => None,
    };
    let alternatives = match value {
        Dependency::Alternatives(alternatives) => alternatives,
        Dependency::Producer(_) | Dependency::AnyProducer | Dependency::Independent => &[],
    };
    single
        .into_iter()
        .chain(alternatives.iter().map(|alternative| Producer {
            service: &alternative.service,
            operation: &alternative.operation,
            branch: None,
        }))
}
