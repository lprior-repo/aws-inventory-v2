//! Error type shared by model loading, synthesis and the oracle.

use std::fmt;

/// Errors from loading models, synthesizing responses and reading them back.
#[derive(Debug)]
pub enum Error {
    /// A model file or directory could not be read.
    Io {
        path: String,
        source: std::io::Error,
    },
    /// The model is malformed or lacks a trait the synthesizer needs.
    Model(String),
    /// No operation matches the given name or request.
    UnknownOperation(String),
    /// The model uses a construct this crate does not synthesize.
    Unsupported(String),
    /// A response body or header does not match the model.
    Wire(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io { path, source } => write!(f, "reading {path}: {source}"),
            Self::Model(m) => write!(f, "model: {m}"),
            Self::UnknownOperation(m) => write!(f, "unknown operation: {m}"),
            Self::Unsupported(m) => write!(f, "unsupported: {m}"),
            Self::Wire(m) => write!(f, "wire: {m}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}

/// Result alias used throughout this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// Builds an [`Error::Model`] from any displayable message.
pub(crate) fn model_err(msg: impl fmt::Display) -> Error {
    Error::Model(msg.to_string())
}

/// Builds an [`Error::Wire`] from any displayable message.
pub(crate) fn wire_err(msg: impl fmt::Display) -> Error {
    Error::Wire(msg.to_string())
}
