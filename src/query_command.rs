//! `aws-inventory query`: the bundled q08 samples, unchanged, and the
//! inventory library questions (`specs/tla/query_library`). Decisions live
//! in the pure submodules; this file and `capture::read_*` are the shell.

use crate::cli::QueryCommand;
use inventory_assessment::query::{
    library::{
        InventoryLibrary, Question, inventory_snapshot_schema, projection::Subject, query_id_value,
        subject_fields::subject_registration,
    },
    q03, q07, q08,
};
use inventory_core::{catalog::runtime::RuntimeCatalog, inventory::Kind};
use inventory_read::native::{NativeReadOptions, NativeReader};
use serde_json::{Value, json};
use std::{fmt::Write as _, process::ExitCode, time::Duration};
use tokio_util::sync::CancellationToken;

pub(crate) mod capture;
pub(crate) mod decision;
pub(crate) mod library_run;
pub(crate) mod select;

use decision::Reason;
use library_run::LibraryAnswer;
use select::{LibraryRequest, Surface, Target};

const OFFLINE_ROW_LIMIT: usize = 1_000;
/// Exit code of a library refusal: nothing on standard output.
const REFUSED: u8 = 3;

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

/// The library's validated definition of one question.
pub(crate) fn library_query<'a>(
    library: &'a InventoryLibrary<'_>,
    schema: &q03::SnapshotSchema,
    subject: Subject,
    question: Question,
) -> anyhow::Result<q07::ValidatedNamedQuery<'a>> {
    let pack = library
        .pack(subject)
        .ok_or_else(|| anyhow::anyhow!("library pack {subject:?} is missing"))?;
    let id = query_id_value(subject, question);
    let definition = pack
        .definitions()
        .iter()
        .find(|definition| definition.id().get() == id)
        .ok_or_else(|| anyhow::anyhow!("library question Q{id} is missing"))?;
    Ok(q07::validate_named_query(
        definition,
        &q07::QueryCatalog::new(pack.definitions(), schema),
    )?)
}

pub(super) async fn execute(
    command: QueryCommand,
) -> anyhow::Result<(String, std::process::ExitCode)> {
    let local = q08::LocalQueryCatalog::bundled()?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let bundled = local.query_catalog();
    let directory = select::Directory::new(
        bundled
            .definitions()
            .iter()
            .chain(library.packs().iter().flat_map(|pack| pack.definitions())),
    );
    let selected = |selector: &str| {
        select::resolve(Surface::Cli, selector, &directory)
            .map_err(|reason| anyhow::anyhow!(select::selection_message(reason, selector)))
    };
    let rendered = match command {
        QueryCommand::List => render_list(&local, &library, &schema),
        QueryCommand::Show { query: selector } => match selected(&selector)? {
            Target::Bundled(_) => {
                let query = local
                    .resolve_selector(&selector)
                    .map_err(LocalQueryCliError::from)?;
                render_query(&query)
            }
            Target::Library(subject, question) => {
                let query = library_query(&library, &schema, subject, question)?;
                render_library_query(&query, question)
            }
        },
        QueryCommand::Execute {
            query: selector,
            database_env,
            account,
            region,
        } => match selected(&selector)? {
            Target::Bundled(_) => {
                let query = local
                    .resolve_selector(&selector)
                    .map_err(LocalQueryCliError::from)?;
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
                render_outcome(&query, outcome)
            }
            Target::Library(subject, question) => {
                let url = database_env
                    .as_deref()
                    .and_then(|name| std::env::var(name).ok())
                    .filter(|url| !url.is_empty());
                let request = match select::check_request(
                    subject,
                    question,
                    url.is_some(),
                    account.as_deref(),
                    region.as_deref(),
                ) {
                    Ok(request) => request,
                    Err(reason) => return Ok(refused(reason)),
                };
                let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
                let answer = execute_library(
                    &catalog,
                    &request,
                    url.as_deref().unwrap_or_default(),
                    CLI_READ_OPTIONS,
                    q03::QueryBudget::default(),
                    &CancellationToken::new(),
                )
                .await?;
                return match answer {
                    Ok(answer) => {
                        let query = library_query(&library, &schema, subject, question)?;
                        let value = library_run::answer_json(
                            &query,
                            &answer,
                            request.account.as_ref(),
                            request.region.as_ref(),
                        );
                        Ok((serde_json::to_string_pretty(&value)?, ExitCode::SUCCESS))
                    }
                    Err(reason) => Ok(refused(reason)),
                };
            }
        },
    };
    rendered.map_err(anyhow::Error::from)
}

/// A refusal writes nothing to standard output.
fn refused(reason: Reason) -> (String, ExitCode) {
    eprintln!("aws-inventory: query refused: {}", reason.as_str());
    (String::new(), ExitCode::from(REFUSED))
}

/// Connection bounds of one CLI library read.
const CLI_READ_OPTIONS: NativeReadOptions = NativeReadOptions {
    max_connections: 1,
    acquire_timeout: Duration::from_secs(5),
    statement_timeout: Duration::from_secs(30),
    max_snapshot_age: Duration::from_secs(60),
};

/// The shell of one library request: every database read in one native
/// snapshot, then the pure capture and run. Refusals are `Ok(Err(reason))`;
/// `Err` is a failure that is no refusal (a query error mid-read).
pub(crate) async fn execute_library(
    catalog: &RuntimeCatalog<'_>,
    request: &LibraryRequest,
    url: &str,
    options: NativeReadOptions,
    budget: q03::QueryBudget,
    cancel: &CancellationToken,
) -> anyhow::Result<Result<LibraryAnswer, Reason>> {
    let Ok(registration) = subject_registration(catalog, request.subject) else {
        return Ok(Err(Reason::UnsupportedSchema));
    };
    let planned = match capture::planned_roots(catalog, request.subject) {
        Ok(planned) => planned,
        Err(reason) => return Ok(Err(reason)),
    };
    let operations = match capture::root_operations(&planned) {
        Ok(operations) => operations,
        Err(reason) => return Ok(Err(reason)),
    };
    let kind = Kind::parse(request.subject.catalog_kind())?;
    let Ok(reader) = NativeReader::open(url, options).await else {
        return Ok(Err(Reason::DbUnavailable));
    };
    let read = read_capture(
        &reader,
        catalog,
        request,
        &planned,
        operations.as_deref(),
        &kind,
    )
    .await;
    reader.close().await;
    let (contract, observed, resources) = match read? {
        Ok(read) => read,
        Err(reason) => return Ok(Err(reason)),
    };
    let capture = match capture::build_capture(contract, &registration, &kind, observed, resources)
    {
        Ok(capture) => capture,
        Err(reason) => return Ok(Err(reason)),
    };
    Ok(library_run::run_library(
        &capture,
        request.subject,
        request.question,
        request.account.as_ref(),
        request.region.as_ref(),
        budget,
        cancel,
    )
    .await)
}

type Read = (
    inventory_read::native::NativeReadContract,
    Vec<inventory_assessment::query::library::projection::CapturedScope>,
    Vec<(
        inventory_core::inventory::ResourceKey,
        inventory_core::record::Record,
    )>,
);

/// `OpenSnapshot`, `ReadScopes` (with the early gate) and `ReadPage`, all on
/// one native snapshot.
async fn read_capture(
    reader: &NativeReader,
    catalog: &RuntimeCatalog<'_>,
    request: &LibraryRequest,
    planned: &[capture::PlannedRoot],
    operations: Option<
        &[(
            inventory_core::inventory::ServiceId,
            inventory_core::inventory::OperationId,
        )],
    >,
    kind: &Kind,
) -> anyhow::Result<Result<Read, Reason>> {
    let Ok(mut snapshot) = reader.snapshot().await else {
        return Ok(Err(Reason::DbUnavailable));
    };
    if !capture::catalog_matches(snapshot.contract(), catalog) {
        return Ok(Err(Reason::CatalogMismatch));
    }
    let refusal =
        |error: inventory_read::native::NativeReadError| match capture::read_refusal(&error) {
            Some(reason) => Ok(Err(reason)),
            None => Err(anyhow::Error::from(error)),
        };
    let rows = match operations {
        None => Vec::new(),
        Some(operations) => match capture::read_scopes(
            &mut snapshot,
            operations,
            request.account.as_ref(),
            request.region.as_ref(),
        )
        .await
        {
            Ok(Ok(rows)) => rows,
            Ok(Err(reason)) => return Ok(Err(reason)),
            Err(error) => return refusal(error),
        },
    };
    let observed = capture::captured_coverage(&rows, planned, kind);
    if let Some(reason) = capture::early_gate(&observed) {
        return Ok(Err(reason));
    }
    let resources = match capture::read_resources(
        &mut snapshot,
        kind,
        request.account.as_ref(),
        request.region.as_ref(),
    )
    .await
    {
        Ok(Ok(resources)) => resources,
        Ok(Err(reason)) => return Ok(Err(reason)),
        Err(error) => return refusal(error),
    };
    let contract = snapshot.contract().clone();
    if let Err(error) = snapshot.finish().await {
        return refusal(error);
    }
    Ok(Ok((contract, observed, resources)))
}

fn render_list(
    local: &q08::LocalQueryCatalog,
    library: &InventoryLibrary<'_>,
    schema: &q03::SnapshotSchema,
) -> CliResult {
    let mut queries = local.list()?;
    for pack in library.packs() {
        let catalog = q07::QueryCatalog::new(pack.definitions(), schema);
        for definition in pack.definitions() {
            queries.push(
                q07::validate_named_query(definition, &catalog)
                    .map_err(q08::CatalogLookupError::from)?,
            );
        }
    }
    let entries: Vec<Value> = queries
        .iter()
        .map(query_summary)
        .collect::<Result<_, _>>()?;
    let output = serde_json::to_string_pretty(&json!({"queries": entries}))?;
    Ok((output, std::process::ExitCode::SUCCESS))
}

fn render_library_query(query: &q07::ValidatedNamedQuery<'_>, question: Question) -> CliResult {
    let (mut output, code) = render_query(query)?;
    let mut value: Value = serde_json::from_str(&output)?;
    let object = value
        .as_object_mut()
        .ok_or(LocalQueryCliError::OutputShape)?;
    object.insert("library".to_owned(), library_run::library_notes(question));
    output = serde_json::to_string_pretty(&value)?;
    Ok((output, code))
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
