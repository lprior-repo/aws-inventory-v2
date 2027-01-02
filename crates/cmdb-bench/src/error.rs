use std::fmt::{Debug, Display, Formatter};

#[derive(Clone)]
pub(crate) struct BenchError(String);

impl BenchError {
    pub(crate) fn new(reason: impl Into<String>) -> Self {
        Self(reason.into())
    }
}

impl Debug for BenchError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        Debug::fmt(&self.0, formatter)
    }
}

impl Display for BenchError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for BenchError {}

impl From<String> for BenchError {
    fn from(reason: String) -> Self {
        Self(reason)
    }
}

impl From<&str> for BenchError {
    fn from(reason: &str) -> Self {
        Self(reason.to_owned())
    }
}

pub(crate) type BenchResult<T = ()> = Result<T, BenchError>;

pub(crate) fn text(error: impl Display) -> BenchError {
    BenchError::new(error.to_string())
}
