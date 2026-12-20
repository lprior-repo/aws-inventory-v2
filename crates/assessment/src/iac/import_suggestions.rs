mod decision;
mod native;

use super::declared_config::DeclaredConfigSource;
pub use decision::ImportRejection;
pub use native::{NativeImportEvidence, NativeKindMapping, preview_import_suggestions};
use thiserror::Error;

const MAX_COMMAND_PREVIEW_BYTES: usize = 64 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportCommand {
    program: &'static str,
    arguments: Vec<String>,
}

impl ImportCommand {
    fn new(program: &'static str, arguments: &[&str]) -> Result<Self, ImportSuggestionError> {
        let mut owned = Vec::new();
        owned
            .try_reserve_exact(arguments.len())
            .map_err(|_| ImportSuggestionError::AllocationFailed)?;
        for argument in arguments {
            owned.push(copy_string(argument)?);
        }
        Ok(Self {
            program,
            arguments: owned,
        })
    }

    pub fn program(&self) -> &str {
        self.program
    }

    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }

    /// Render an inert POSIX-shell preview. Every word is single-quoted and
    /// embedded single quotes use the exact `'\''` sequence.
    pub fn preview(&self) -> Result<String, ImportSuggestionError> {
        let mut total = 0usize;
        for (index, value) in self.words().enumerate() {
            if index > 0 {
                total = total
                    .checked_add(1)
                    .ok_or(ImportSuggestionError::PreviewLimitExceeded)?;
            }
            total = total
                .checked_add(quoted_len(value)?)
                .ok_or(ImportSuggestionError::PreviewLimitExceeded)?;
        }
        if total > MAX_COMMAND_PREVIEW_BYTES {
            return Err(ImportSuggestionError::PreviewLimitExceeded);
        }
        let mut output = String::new();
        output
            .try_reserve_exact(total)
            .map_err(|_| ImportSuggestionError::AllocationFailed)?;
        for (index, value) in self.words().enumerate() {
            if index > 0 {
                output.push(' ');
            }
            push_quoted(&mut output, value);
        }
        Ok(output)
    }

    fn words(&self) -> impl Iterator<Item = &str> {
        core::iter::once(self.program).chain(self.arguments.iter().map(String::as_str))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImportSuggestion {
    format: DeclaredConfigSource,
    target: String,
    native_id: String,
    command: Option<ImportCommand>,
}

impl ImportSuggestion {
    pub fn format(&self) -> DeclaredConfigSource {
        self.format
    }

    pub fn target(&self) -> &str {
        &self.target
    }

    pub fn native_id(&self) -> &str {
        &self.native_id
    }

    pub fn command(&self) -> Option<&ImportCommand> {
        self.command.as_ref()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImportPreview {
    Suggested(ImportSuggestion),
    Rejected(ImportRejection),
}

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum ImportSuggestionError {
    #[error("import suggestion allocation failed")]
    AllocationFailed,
    #[error("import command preview exceeds the output limit")]
    PreviewLimitExceeded,
    #[error("native import evidence is invalid or inconsistent")]
    InvalidNativeEvidence,
    #[error("current and target native evidence formats differ")]
    MismatchedNativeFormats,
}

#[derive(Clone, Copy)]
enum ValidatedTarget<'a> {
    Identifier(&'a str),
    Terraform {
        program: &'static str,
        address: &'a str,
    },
    Pulumi {
        resource_type: &'a str,
        name: &'a str,
    },
}

fn build_suggestion(
    format: DeclaredConfigSource,
    target: ValidatedTarget<'_>,
    native_id: &str,
) -> Result<ImportSuggestion, ImportSuggestionError> {
    let (target, command) = match target {
        ValidatedTarget::Identifier(value) => (copy_string(value)?, None),
        ValidatedTarget::Terraform { program, address } => {
            let command = ImportCommand::new(program, &["import", address, native_id])?;
            (copy_string(address)?, Some(command))
        }
        ValidatedTarget::Pulumi {
            resource_type,
            name,
        } => {
            let command =
                ImportCommand::new("pulumi", &["import", resource_type, name, native_id])?;
            (copy_string(name)?, Some(command))
        }
    };
    Ok(ImportSuggestion {
        format,
        target,
        native_id: copy_string(native_id)?,
        command,
    })
}

fn valid_text(value: &str, maximum: usize) -> bool {
    !value.is_empty() && value.len() <= maximum && !value.chars().any(char::is_control)
}

fn copy_string(value: &str) -> Result<String, ImportSuggestionError> {
    let mut output = String::new();
    output
        .try_reserve_exact(value.len())
        .map_err(|_| ImportSuggestionError::AllocationFailed)?;
    output.push_str(value);
    Ok(output)
}

fn quoted_len(value: &str) -> Result<usize, ImportSuggestionError> {
    let quotes = value.chars().filter(|character| *character == '\'').count();
    let escaping = quotes
        .checked_mul(3)
        .ok_or(ImportSuggestionError::PreviewLimitExceeded)?;
    value
        .len()
        .checked_add(2)
        .and_then(|length| length.checked_add(escaping))
        .ok_or(ImportSuggestionError::PreviewLimitExceeded)
}

fn push_quoted(output: &mut String, value: &str) {
    output.push('\'');
    let mut segments = value.split('\'').peekable();
    while let Some(segment) = segments.next() {
        output.push_str(segment);
        if segments.peek().is_some() {
            output.push_str("'\\''");
        }
    }
    output.push('\'');
}
