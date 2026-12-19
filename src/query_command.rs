use crate::cli::QueryCommand;
use inventory_assessment::query::{q03, q07, q08};
use serde_json::{Value, json};
use std::fmt::Write as _;
use tokio_util::sync::CancellationToken;

const OFFLINE_ROW_LIMIT: usize = 1_000;

#[derive(Debug, thiserror::Error)]
enum LocalQueryCliError {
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

type CliResult = Result<(String, std::process::ExitCode), LocalQueryCliError>;

fn resolve_selector<'a>(
    local: &'a q08::LocalQueryCatalog,
    selector: &str,
) -> Result<q07::ValidatedNamedQuery<'a>, q08::CatalogLookupError> {
    match local.resolve_name(selector) {
        Ok(query) => Ok(query),
        Err(q08::CatalogLookupError::UnknownName) => {
            let is_id_selector = q08::selector_may_be_query_id(selector);
            if !q08::decision::selector_is_resolved(false, is_id_selector) {
                return Err(q08::CatalogLookupError::UnknownName);
            }
            let id = q08::parse_query_id(selector).map_err(q08::CatalogLookupError::from)?;
            local.resolve(id)
        }
        Err(error) => Err(error),
    }
}

pub(super) async fn execute(
    command: QueryCommand,
) -> anyhow::Result<(String, std::process::ExitCode)> {
    let local = q08::LocalQueryCatalog::bundled()?;
    let rendered = match command {
        QueryCommand::List => render_list(&local).map_err(LocalQueryCliError::from),
        QueryCommand::Show { query: selector } => {
            let query = resolve_selector(&local, &selector).map_err(LocalQueryCliError::from)?;
            render_query(&query)
        }
        QueryCommand::Execute { query: selector } => {
            let query = resolve_selector(&local, &selector).map_err(LocalQueryCliError::from)?;
            let outcome = local
                .execute(
                    query.id(),
                    q03::QueryBudget {
                        max_rows: OFFLINE_ROW_LIMIT,
                        ..q03::QueryBudget::default()
                    },
                    &CancellationToken::new(),
                )
                .await
                .map_err(LocalQueryCliError::from)?;
            render_outcome(&query, outcome).map_err(LocalQueryCliError::from)
        }
    };
    rendered.map_err(anyhow::Error::from)
}

fn render_list(local: &q08::LocalQueryCatalog) -> CliResult {
    let queries = local.list()?;
    let entries: Vec<Value> = queries
        .iter()
        .map(query_summary)
        .collect::<Result<_, _>>()?;
    let output = serde_json::to_string_pretty(&json!({"queries": entries}))?;
    Ok((output, std::process::ExitCode::SUCCESS))
}

fn render_query(query: &q07::ValidatedNamedQuery<'_>) -> CliResult {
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
    Ok((output, std::process::ExitCode::SUCCESS))
}

fn query_summary(query: &q07::ValidatedNamedQuery<'_>) -> Result<Value, std::fmt::Error> {
    Ok(json!({
        "id": query.id().to_string(),
        "name": query.name(),
        "version": query.version(),
        "plan_hash": hex_digest(query.plan_hash())?,
    }))
}

fn render_outcome(query: &q07::ValidatedNamedQuery<'_>, outcome: q03::QueryOutcome) -> CliResult {
    match outcome {
        q03::QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => render_rows(
            query,
            "complete",
            columns,
            rows,
            provenance,
            None,
            std::process::ExitCode::SUCCESS,
        ),
        q03::QueryOutcome::Truncated {
            columns,
            rows,
            reason,
            provenance,
        } => render_rows(
            query,
            "truncated",
            columns,
            rows,
            provenance,
            Some(format!("{reason:?}")),
            std::process::ExitCode::from(2),
        ),
        q03::QueryOutcome::Cancelled => Err(LocalQueryCliError::Cancelled),
        q03::QueryOutcome::Rejected(error) => Err(LocalQueryCliError::Rejected(error)),
        q03::QueryOutcome::Unavailable(error) => Err(LocalQueryCliError::Unavailable(error)),
    }
}

fn render_rows(
    query: &q07::ValidatedNamedQuery<'_>,
    status: &str,
    columns: Vec<q03::ColumnSchema>,
    rows: Vec<q03::EvalRow>,
    provenance: q03::QueryProvenance,
    truncation: Option<String>,
    exit_code: std::process::ExitCode,
) -> CliResult {
    let column_names: Vec<&str> = columns.iter().map(|column| column.name.as_str()).collect();
    let values: Vec<Vec<Value>> = rows
        .iter()
        .map(|row| row.0.iter().map(scalar_json).collect())
        .collect();
    let digest = hex_digest(provenance.catalog_digest)?;
    let mut result = json!({
        "status": status,
        "query": query_summary(query)?,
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
