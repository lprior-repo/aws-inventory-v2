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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SourceArg<'a> {
    Database(&'a str),
    History(&'a Path, i64),
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct RawRequest<'a> {
    pub format: Format,
    pub output: &'a Path,
    pub source: SourceArg<'a>,
    pub account: Option<&'a str>,
    pub queries: &'a [String],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct QueryTarget {
    pub id: u32,
    pub subject: Subject,
    pub question: Question,
}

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
    Usage(String),
    Refused(Refusal),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct OutputError(pub(crate) String);

impl std::fmt::Display for OutputError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for OutputError {}

pub(crate) const fn extension(format: Format) -> Option<&'static str> {
    match format {
        Format::Json => Some("json"),
        Format::Pdf => Some("pdf"),
        Format::Csv => None,
    }
}

const MAX_NAME_BYTES: usize = 255;

pub(crate) fn output(path: &Path, format: Format) -> Result<Output, OutputError> {
    let invalid = OutputError;
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .filter(|name| !name.is_empty())
        .ok_or_else(|| invalid(format!("--output {} names no file", path.display())))?;
    let drive_relative = matches!(
        path.components().next(),
        Some(std::path::Component::Prefix(_))
    ) && !path.has_root();
    if drive_relative || !entry_name_valid(name) {
        return Err(invalid(format!(
            "--output {name:?} is not a portable file name: no control character, none of :<>\"|?*\\, no trailing dot or space, no device name such as CON"
        )));
    }
    if name.len() > MAX_NAME_BYTES {
        return Err(invalid(format!(
            "--output file name is {} bytes; the limit is {MAX_NAME_BYTES}",
            name.len()
        )));
    }
    if format != Format::Csv
        && !path
            .as_os_str()
            .as_encoded_bytes()
            .ends_with(name.as_bytes())
    {
        return Err(invalid(format!(
            "--output {} names a directory, not a file",
            path.display()
        )));
    }
    let actual = Path::new(name).extension().and_then(|value| value.to_str());
    if actual != extension(format) {
        return Err(invalid(match extension(format) {
            Some(wanted) => format!("--output {name} must end in .{wanted} for this format"),
            None => format!("--output {name} names the new CSV bundle directory: no extension"),
        }));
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

pub(crate) fn check_request(raw: &RawRequest<'_>) -> Result<Request, ArgError> {
    let output =
        output(raw.output, raw.format).map_err(|error| ArgError::Usage(error.to_string()))?;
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
