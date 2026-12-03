mod counts;
mod deny;
pub(crate) mod model;
pub(crate) mod report;

use std::path::{Path, PathBuf};

pub use deny::{DenyList, ParseError, ParseErrorKind};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum DenyReason {
    Content,

    Secret,

    Paid,

    Mutating,

    ReferenceData,
}

impl std::str::FromStr for DenyReason {
    type Err = ParseErrorKind;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "content" => Ok(Self::Content),
            "secret" => Ok(Self::Secret),
            "paid" => Ok(Self::Paid),
            "mutating" => Ok(Self::Mutating),
            "reference-data" => Ok(Self::ReferenceData),
            _ => Err(ParseErrorKind::UnknownReason),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Class {
    Enumerate,

    Expand,

    Denied(DenyReason),

    Unclassified,
}

#[derive(Debug, Clone, Copy)]
pub struct OperationFacts<'a> {
    pub service: &'a str,

    pub name: &'a str,

    pub has_required_input: bool,

    pub readonly: bool,
}

fn has_read_verb(name: &str) -> bool {
    crate::smithy::READ_PREFIXES
        .iter()
        .any(|prefix| name.starts_with(prefix))
}

#[must_use]
pub fn classify(facts: &OperationFacts<'_>, deny: &DenyList<'_>) -> Class {
    if !has_read_verb(facts.name) {
        return Class::Denied(DenyReason::Mutating);
    }
    if let Some(reason) = deny.reason(facts) {
        return Class::Denied(reason);
    }
    if !(facts.name.starts_with("List") || facts.name.starts_with("Describe")) {
        return Class::Unclassified;
    }
    if facts.has_required_input {
        Class::Expand
    } else {
        Class::Enumerate
    }
}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum Error {
    #[error(transparent)]
    DenyList(#[from] ParseError),

    #[error(transparent)]
    Model(#[from] crate::smithy::Error),
    #[error(transparent)]
    ModelSource(#[from] crate::model_source::Error),
    #[error(transparent)]
    Report(#[from] crate::report::ReportError),

    #[error("{file}: {source}")]
    Io {
        file: PathBuf,
        source: std::io::Error,
    },

    #[error("must-deny line {line} matches no operation: {key}")]
    UnmatchedEntry { line: usize, key: String },

    #[error("invalid model service path: {0}")]
    InvalidModelPath(PathBuf),

    #[error("{file}: {source}")]
    InvalidInput {
        file: PathBuf,
        #[source]
        source: crate::model_source::InputError,
    },

    #[error(transparent)]
    InputResolution(#[from] crate::model_source::InputError),

    #[error("classification resource limit exceeded")]
    Limit,

    #[error("classification counts do not sum to the operation total")]
    CountMismatch,

    #[error("{0}")]
    ReportMismatch(String),

    #[error(transparent)]
    Formatting(#[from] std::fmt::Error),
}

pub fn build_report(_root: &Path, source: &Path) -> Result<String, Error> {
    build_report_with_policy(source, &DenyList::builtin())
}

pub fn build_report_with_policy(source: &Path, deny: &DenyList<'_>) -> Result<String, Error> {
    report::build_with_policy(source, deny)
}

pub fn run(root: &Path, source: &Path, mode: crate::ReportMode) -> Result<(), Error> {
    run_with_policy(root, source, mode, &DenyList::builtin())
}

pub fn run_with_policy(
    root: &Path,
    source: &Path,
    mode: crate::ReportMode,
    deny: &DenyList<'_>,
) -> Result<(), Error> {
    let text = build_report_with_policy(source, deny)?;
    crate::report::publish(&root.join(report::REPORT), &text, mode)?;
    Ok(())
}
