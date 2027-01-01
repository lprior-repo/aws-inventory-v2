use std::error::Error;
use std::fmt;

use aws_smithy_types::error::ErrorMetadata;

pub const EMPTY_OR_UNSET: &str = "cannot be empty or unset";

#[derive(Clone, Debug, PartialEq, Eq)]
enum BuildErrorKind {
    InvalidField {
        field: String,
        details: String,
    },
    MissingField {
        field: String,
        details: &'static str,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BuildError {
    kind: BuildErrorKind,
}

impl BuildError {
    pub fn missing_field(field: impl Into<String>) -> Self {
        Self {
            kind: BuildErrorKind::MissingField {
                field: field.into(),
                details: EMPTY_OR_UNSET,
            },
        }
    }

    pub fn invalid_field(field: impl Into<String>, details: impl Into<String>) -> Self {
        Self {
            kind: BuildErrorKind::InvalidField {
                field: field.into(),
                details: details.into(),
            },
        }
    }
}

impl fmt::Display for BuildError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            BuildErrorKind::InvalidField { field, details } => {
                write!(
                    formatter,
                    "invalid field in input: {field} (details: {details})"
                )
            }
            BuildErrorKind::MissingField { field, details } => {
                write!(formatter, "{field} was missing: {details}")
            }
        }
    }
}

impl Error for BuildError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SerdeError {
    InvalidInput { message: String },
    Custom { message: String },
}

impl SerdeError {
    pub fn invalid_input(message: impl Into<String>) -> Self {
        Self::InvalidInput {
            message: message.into(),
        }
    }

    pub fn custom(message: impl Into<String>) -> Self {
        Self::Custom {
            message: message.into(),
        }
    }
}

impl fmt::Display for SerdeError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidInput { message } => write!(formatter, "invalid input: {message}"),
            Self::Custom { message } => formatter.write_str(message),
        }
    }
}

impl Error for SerdeError {}

#[derive(Debug)]
pub struct Unhandled {
    pub source: ErrorMetadata,
    pub meta: ErrorMetadata,
}

#[derive(Debug)]
pub enum OperationError {
    Unhandled(Unhandled),
}

impl OperationError {
    #[must_use]
    pub fn unhandled(source: ErrorMetadata) -> Self {
        Self::Unhandled(Unhandled {
            source,
            meta: ErrorMetadata::default(),
        })
    }
}

impl fmt::Display for OperationError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("unhandled error")
    }
}

impl Error for OperationError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Unhandled(inner) => Some(&inner.source),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Detail(pub String);

impl fmt::Display for Detail {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl Error for Detail {}

#[must_use]
pub fn snake_case(name: &str) -> String {
    let mut out = String::with_capacity(name.len().saturating_add(4));
    let mut previous: Option<char> = None;
    let mut letters = name.chars().peekable();
    while let Some(letter) = letters.next() {
        let lower_next = letters.peek().is_some_and(|next| next.is_lowercase());
        let boundary = previous.is_some_and(|before| {
            letter.is_uppercase()
                && (before.is_lowercase() || before.is_ascii_digit() || lower_next)
        });
        if boundary {
            out.push('_');
        }
        out.extend(letter.to_lowercase());
        previous = Some(letter);
    }
    out
}
