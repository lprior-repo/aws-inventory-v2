//! `Start` of the model: the argument checks that need no file, catalog or
//! database. Pure.

use super::decision::{MAX_QUERIES, Reason, Refusal, over, refuse};
use crate::query_command::select::library_target;
use inventory_assessment::{
    query::{
        library::{Question, Subject},
        q08,
    },
    report::delivery::path::entry_name_valid,
};
use inventory_core::inventory::AccountId;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Format {
    Json,
    Csv,
    Pdf,
}

/// The source argument: `--database-env` or `--history-dir` with
/// `--as-of-local-ms` (clap makes them exclusive and complete).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceArg<'a> {
    Database(&'a str),
    History(&'a Path, i64),
}

/// The command line as clap parsed it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RawRequest<'a> {
    pub format: Format,
    pub output: &'a Path,
    pub source: SourceArg<'a>,
    pub account: Option<&'a str>,
    pub queries: &'a [String],
}

/// One `--query`: its canonical id and library question.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QueryTarget {
    pub id: u32,
    pub subject: Subject,
    pub question: Question,
}

/// `--output` split into the existing directory and the new name in it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Output {
    pub parent: PathBuf,
    pub name: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Request {
    pub output: Output,
    pub account: Option<AccountId>,
    pub queries: Vec<QueryTarget>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ArgError {
    /// A malformed argument (exit 1): not a modelled refusal.
    Usage(String),
    Refused(Refusal),
}

/// The extension `--output` must carry: `.json`, `.pdf`, none for the CSV
/// bundle directory.
pub(crate) const fn extension(format: Format) -> Option<&'static str> {
    match format {
        Format::Json => Some("json"),
        Format::Pdf => Some("pdf"),
        Format::Csv => None,
    }
}

/// The longest directory entry Linux file systems accept, in bytes.
const MAX_NAME_BYTES: usize = 255;

pub(crate) fn output(path: &Path, format: Format) -> Result<Output, String> {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| format!("--output {} names no file", path.display()))?;
    // The publisher's own name rule, before anything is read.
    if !entry_name_valid(name) {
        return Err(format!(
            "--output {name:?} is not a portable file name: no control character, none of :<>\"|?*\\, no trailing dot or space, no device name such as CON"
        ));
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(format!(
            "--output file name is {} bytes; the limit is {MAX_NAME_BYTES}",
            name.len()
        ));
    }
    if format != Format::Csv
        && !path
            .as_os_str()
            .as_encoded_bytes()
            .ends_with(name.as_bytes())
    {
        return Err(format!(
            "--output {} names a directory, not a file",
            path.display()
        ));
    }
    let actual = Path::new(name).extension().and_then(|value| value.to_str());
    if actual != extension(format) {
        return Err(match extension(format) {
            Some(wanted) => format!("--output {name} must end in .{wanted} for this format"),
            None => format!("--output {name} names the new CSV bundle directory: no extension"),
        });
    }
    let parent = match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    };
    Ok(Output {
        parent,
        name: name.to_owned(),
    })
}

/// A `--query` id that names a library question the report can answer:
/// canonical (`Q11`..`Q205`), never a bundled sample, never `missing_details`.
pub(crate) fn query_target(selector: &str) -> Result<QueryTarget, Refusal> {
    let id = q08::parse_query_id(selector)
        .map_err(|error| refuse(Reason::InvalidQuery, format!("{selector}: {error}")))?;
    let (subject, question) = library_target(id.get()).ok_or_else(|| {
        refuse(
            Reason::InvalidQuery,
            format!("{selector} is not an inventory library question (Q11..Q205)"),
        )
    })?;
    if question == Question::MissingDetails {
        return Err(refuse(
            Reason::InvalidQuery,
            format!(
                "{selector} asks for missing details; detail evidence is not stored, so it would list every resource"
            ),
        ));
    }
    Ok(QueryTarget {
        id: id.get(),
        subject,
        question,
    })
}

/// `check_request`: argument syntax, then the refusals in the model's
/// order: `invalid_query`, `too_many_queries`, `query_needs_database`.
/// Repeated ids count once and keep their first position.
pub(crate) fn check_request(raw: &RawRequest<'_>) -> Result<Request, ArgError> {
    let output = output(raw.output, raw.format).map_err(ArgError::Usage)?;
    let account = raw
        .account
        .map(|account| {
            AccountId::parse(account)
                .map_err(|error| ArgError::Usage(format!("--account: {error}")))
        })
        .transpose()?;
    let mut queries: Vec<QueryTarget> = Vec::new();
    for selector in raw.queries {
        let target = query_target(selector).map_err(ArgError::Refused)?;
        if !queries.contains(&target) {
            queries.push(target);
        }
    }
    if over(queries.len(), MAX_QUERIES) {
        return Err(ArgError::Refused(refuse(
            Reason::TooManyQueries,
            format!("{} queries; at most {MAX_QUERIES}", queries.len()),
        )));
    }
    if matches!(raw.source, SourceArg::History(..)) && !queries.is_empty() {
        return Err(ArgError::Refused(refuse(
            Reason::QueryNeedsDatabase,
            "a .snap file has no database contract to answer --query; use --database-env",
        )));
    }
    Ok(Request {
        output,
        account,
        queries,
    })
}

#[cfg(test)]
mod tests;
