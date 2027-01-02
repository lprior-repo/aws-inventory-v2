use std::io::Write as _;

#[derive(Debug)]
enum HarnessError {
    Invalid(String),
    Io(std::io::Error),
}
impl HarnessError {
    fn invalid(reason: impl Into<String>) -> Self {
        Self::Invalid(reason.into())
    }
}
impl std::fmt::Display for HarnessError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(reason) => reason.fmt(f),
            Self::Io(error) => error.fmt(f),
        }
    }
}
include!("finish_result.rs");
fn input<T>(kind: &str, label: &str, value: T) -> Result<T, HarnessError> {
    match kind {
        "ok" => Ok(value),
        "invalid" => Err(HarnessError::invalid(label)),
        _ => Err(HarnessError::Io(std::io::Error::other(label))),
    }
}
fn emit(result: &str, cleanup: &str) {
    let (kind, message) = match finish_result(
        input(result, "operation", "payload"),
        input(cleanup, "cleanup", ()),
    ) {
        Ok(payload) => ("value", payload.to_owned()),
        Err(error @ HarnessError::Invalid(_)) => ("invalid", error.to_string()),
        Err(error @ HarnessError::Io(_)) => ("io", error.to_string()),
    };
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "{result}|{cleanup}|{kind}|{message}"
    ) {
        panic!("failed printing to stdout: {error}");
    }
}

fn main() {
    for result in ["ok", "invalid", "io"] {
        for cleanup in ["ok", "invalid", "io"] {
            emit(result, cleanup);
        }
    }
}
