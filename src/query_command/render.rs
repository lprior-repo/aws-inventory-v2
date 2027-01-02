use super::select::LibraryRequest;
use inventory_assessment::query::library::{
    capture_decision::Reason,
    run::{self as library_run, LibraryAnswer},
};
use inventory_assessment::query::{
    library::{InventoryLibrary, Question, Subject},
    q03, q07, q08,
};
use serde_json::{Value, json};
use std::{fmt::Write as _, process::ExitCode};

pub(super) const REFUSED: u8 = 3;

#[derive(Debug, thiserror::Error)]
pub(super) enum LocalQueryCliError {
    #[error(transparent)]
    Lookup(q08::CatalogLookupError),
    #[error(transparent)]
    Execution(q07::NamedQueryRunError),
    #[error("could not serialize local query output: {0}")]
    Output(#[from] serde_json::Error),
    #[error("could not format local query digest: {0}")]
    DigestFormat(#[from] std::fmt::Error),
    #[error("could not construct local query output object")]
    OutputShape,
    #[error("local named query was cancelled")]
    Cancelled,
    #[error("local named query rejected: {0}")]
    Rejected(q03::QueryReject),
    #[error("local named query unavailable: {0}")]
    Unavailable(q03::AsOfError),
}

impl From<q08::CatalogLookupError> for LocalQueryCliError {
    fn from(error: q08::CatalogLookupError) -> Self {
        Self::Lookup(error)
    }
}

impl From<q07::NamedQueryRunError> for LocalQueryCliError {
    fn from(error: q07::NamedQueryRunError) -> Self {
        Self::Execution(error)
    }
}

pub(super) type CliResult = Result<(String, ExitCode), LocalQueryCliError>;

pub(super) fn refusal_message(reason: Reason) -> String {
    format!("aws-inventory: query refused: {}", reason.as_str())
}

pub(super) fn render_list(
    local: &q08::LocalQueryCatalog,
    library: &InventoryLibrary<'_>,
    schema: &q03::SnapshotSchema,
) -> CliResult {
    let mut entries: Vec<Value> = local
        .list()?
        .iter()
        .map(|query| query_summary(query, None))
        .collect::<Result<_, _>>()?;
    for pack in library.packs() {
        let subject = pack.subject();
        let catalog = q07::QueryCatalog::new(pack.definitions(), schema);
        for definition in pack.definitions() {
            let query = q07::validate_named_query(definition, &catalog)
                .map_err(q08::CatalogLookupError::from)?;
            let question = Question::ALL
                .into_iter()
                .find(|question| question.id_value(subject) == query.id().get());
            entries.push(query_summary(
                &query,
                question.map(|item_question| (subject, item_question)),
            )?);
        }
    }
    let output = serde_json::to_string_pretty(&json!({"queries": entries}))?;
    Ok((output, ExitCode::SUCCESS))
}

pub(super) fn render_library_query(
    query: &q07::ValidatedNamedQuery<'_>,
    subject: Subject,
    question: Question,
) -> CliResult {
    let (mut output, code) = render_query(query)?;
    let mut value: Value = serde_json::from_str(&output)?;
    let object = value
        .as_object_mut()
        .ok_or(LocalQueryCliError::OutputShape)?;
    object.insert(
        "library".to_owned(),
        library_discovery(subject, question, library_run::library_notes(question)),
    );
    output = serde_json::to_string_pretty(&value)?;
    Ok((output, code))
}

fn library_discovery(subject: Subject, question: Question, notes: Value) -> Value {
    let mut discovery = json!({
        "subject": format!("{subject:?}"),
        "pack": subject.pack_number(),
        "catalog_kind": subject.catalog_kind(),
        "question": question.documentation_for(subject).stable_name,
    });
    if let (Some(object), Value::Object(object_notes)) = (discovery.as_object_mut(), notes) {
        object.extend(object_notes);
    }
    discovery
}

pub(super) fn render_query(query: &q07::ValidatedNamedQuery<'_>) -> CliResult {
    let plan_hash = hex_digest(query.plan_hash())?;
    let relations: Vec<&str> = query
        .required_relations()
        .iter()
        .map(|relation| relation.as_str())
        .collect();
    let value = json!({
        "id": query.id().to_string(),
        "name": query.name(),
        "version": query.version(),
        "plan_hash": plan_hash,
        "required_relations": relations,
        "sql": query.sql(),
    });
    let output = serde_json::to_string_pretty(&value)?;
    Ok((output, ExitCode::SUCCESS))
}

pub(super) fn render_library_answer(
    query: &q07::ValidatedNamedQuery<'_>,
    answer: &LibraryAnswer,
    request: &LibraryRequest,
) -> CliResult {
    let value = library_run::answer_json(
        query,
        answer,
        request.account.as_ref(),
        request.region.as_ref(),
    );
    let output = serde_json::to_string_pretty(&value)?;
    Ok((output, ExitCode::SUCCESS))
}

fn query_summary(
    query: &q07::ValidatedNamedQuery<'_>,
    library: Option<(Subject, Question)>,
) -> Result<Value, std::fmt::Error> {
    let mut value = json!({
        "id": query.id().to_string(),
        "name": query.name(),
        "version": query.version(),
        "plan_hash": hex_digest(query.plan_hash())?,
        "requires_database": library.is_some(),
    });
    if let Some((subject, question)) = library
        && let Some(object) = value.as_object_mut()
    {
        object.insert(
            "library".to_owned(),
            json!({
                "subject": format!("{subject:?}"),
                "pack": subject.pack_number(),
                "catalog_kind": subject.catalog_kind(),
                "question": question.documentation_for(subject).stable_name,
            }),
        );
    }
    Ok(value)
}

pub(super) fn render_outcome(
    query: &q07::ValidatedNamedQuery<'_>,
    outcome: q03::QueryOutcome,
) -> CliResult {
    match outcome {
        q03::QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => render_rows(
            query,
            "complete",
            (columns, rows),
            provenance,
            (None, ExitCode::SUCCESS),
        ),
        q03::QueryOutcome::Truncated {
            columns,
            rows,
            reason,
            provenance,
        } => render_rows(
            query,
            "truncated",
            (columns, rows),
            provenance,
            (Some(format!("{reason:?}")), ExitCode::from(2)),
        ),
        q03::QueryOutcome::Cancelled => Err(LocalQueryCliError::Cancelled),
        q03::QueryOutcome::Rejected(error) => Err(LocalQueryCliError::Rejected(error)),
        q03::QueryOutcome::Unavailable(error) => Err(LocalQueryCliError::Unavailable(error)),
    }
}

fn render_rows(
    query: &q07::ValidatedNamedQuery<'_>,
    status: &str,
    (columns, rows): (Vec<q03::ColumnSchema>, Vec<q03::EvalRow>),
    provenance: q03::QueryProvenance,
    (truncation, exit_code): (Option<String>, ExitCode),
) -> CliResult {
    let column_names: Vec<&str> = columns.iter().map(|column| column.name.as_str()).collect();
    let values: Vec<Vec<Value>> = rows
        .iter()
        .map(|row| row.0.iter().map(scalar_json).collect())
        .collect();
    let digest = hex_digest(provenance.catalog_digest)?;
    let mut result = json!({
        "status": status,
        "query": query_summary(query, None)?,
        "columns": column_names,
        "rows": values,
        "provenance": {
            "revision_id": provenance.revision_id,
            "revision_time_ms": provenance.revision_time_ms,
            "catalog_digest": digest,
        },
    });
    if let Some(reason) = truncation {
        let Some(object) = result.as_object_mut() else {
            return Err(LocalQueryCliError::OutputShape);
        };
        object.insert("truncation_reason".to_owned(), Value::String(reason));
    }
    let output = serde_json::to_string_pretty(&result)?;
    Ok((output, exit_code))
}

fn scalar_json(scalar: &q03::Scalar) -> Value {
    match scalar {
        q03::Scalar::Null => Value::Null,
        q03::Scalar::Boolean(value) => json!(value),
        q03::Scalar::Integer(value) => json!(value),
        q03::Scalar::Text(value) => json!(value.as_ref()),
        q03::Scalar::TimestampMillis(value) => json!(value),
    }
}

fn hex_digest(bytes: [u8; 32]) -> Result<String, std::fmt::Error> {
    let mut output = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        write!(&mut output, "{byte:02x}")?;
    }
    Ok(output)
}

#[cfg(test)]
mod tests;
