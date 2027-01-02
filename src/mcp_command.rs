mod budget;
mod parse;
mod path;
mod render;

use crate::cli::{McpArgs, ReadConnectionArgs};
use crate::query_command::{LibraryExecutionOptions, execute_library};
use inventory_assessment::query::library::run::answer_json;
use inventory_assessment::query::{
    library::{InventoryLibrary, Question, inventory_snapshot_schema, projection::Subject},
    q03, q07, q08, q09,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_read::{
    QuerySpec, Reader,
    model::{EdgeDirection, GraphEdge, GraphNode},
};
use path::{BatchPages, FRONTIER_BATCH, FrontierExpansion, MAX_FRONTIER_EDGES, PathSearch};
use serde_json::Value;
use std::process::ExitCode;
use tokio_util::sync::CancellationToken;

#[derive(Debug, thiserror::Error)]
pub(super) enum McpError {
    #[error("Request cancelled")]
    Cancelled,
    #[error("query_id is required")]
    MissingQueryId,
    #[error("path endpoint field {field} must be text")]
    EndpointField { field: &'static str },
    #[error("from is required")]
    MissingFrom,
    #[error("to is required")]
    MissingTo,
    #[error("set {env_name} to a local PostgreSQL reader URL")]
    MissingDatabaseEnv { env_name: String },
    #[error("query refused: {0}")]
    Refused(inventory_assessment::query::library::capture_decision::Reason),
    #[error("invalid search cursor")]
    InvalidCursor,
    #[error("PostgreSQL read failed")]
    PostgresRead,
    #[error("topology deadline exceeded")]
    TopologyDeadline,
    #[error("Tool result exceeds its byte budget")]
    ResultTooLarge,
    #[error(transparent)]
    Schema(#[from] q03::SchemaError),
    #[error(transparent)]
    Library(#[from] inventory_assessment::query::library::LibraryBuildError),
    #[error(transparent)]
    QueryId(#[from] q08::QueryIdParseError),
    #[error(transparent)]
    Lookup(#[from] q08::CatalogLookupError),
    #[error(transparent)]
    Execution(#[from] q07::NamedQueryRunError),
    #[error(transparent)]
    Output(#[from] serde_json::Error),
    #[error(transparent)]
    RuntimeCatalog(#[from] inventory_core::catalog::runtime::RuntimeCatalogError),
    #[error("{0}")]
    LibraryQuery(anyhow::Error),
    #[error(transparent)]
    Clock(#[from] std::time::SystemTimeError),
    #[error(transparent)]
    TimeConversion(#[from] std::num::TryFromIntError),
    #[error(transparent)]
    Read(#[from] inventory_read::ReadError),
    #[error(transparent)]
    Store(#[from] inventory_read::StoreError),
    #[error(transparent)]
    Allocation(#[from] std::collections::TryReserveError),
    #[error(transparent)]
    Path(#[from] PathError),
}

impl From<anyhow::Error> for McpError {
    fn from(error: anyhow::Error) -> Self {
        Self::LibraryQuery(error)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub(super) enum PathError {
    #[error("path frontier step is missing")]
    FrontierStepMissing,
    #[error("path step is missing")]
    StepMissing,
    #[error("outgoing path page is missing")]
    OutgoingPageMissing,
    #[error("incoming path page is missing")]
    IncomingPageMissing,
    #[error("path batch node is missing")]
    BatchNodeMissing,
    #[error("path parent step is missing")]
    ParentStepMissing,
    #[error("path result node is missing")]
    ResultNodeMissing,
    #[error("path predecessor is invalid")]
    InvalidPredecessor,
    #[error("path edge is invalid")]
    InvalidEdge,
}

pub(super) async fn run(options: McpArgs) -> anyhow::Result<ExitCode> {
    let shutdown = CancellationToken::new();
    let watcher = crate::signal_watcher::SignalWatcher::spawn(
        &shutdown,
        crate::signal_watcher::shutdown_signal(),
        |error| tracing::warn!(%error, "MCP signal watcher failed"),
    );
    let catalog = q08::LocalQueryCatalog::bundled()?;
    let result = q09::serve_stdio(&shutdown, |method, arguments, budget, cancel| {
        let connection = &options.connection;
        let catalog = &catalog;
        async move {
            let context = QueryContext {
                connection,
                catalog,
            };
            dispatch(method, arguments, &budget, cancel, &context)
                .await
                .map_err(|error| error.to_string())
        }
    })
    .await;
    let joined = watcher.finish("joining MCP signal watcher").await;
    joined?;
    result?;
    Ok(ExitCode::SUCCESS)
}

struct QueryContext<'a> {
    connection: &'a ReadConnectionArgs,
    catalog: &'a q08::LocalQueryCatalog,
}

async fn dispatch(
    method: q09::ToolMethod,
    arguments: Value,
    budget: &q09::ToolBudget,
    cancel: CancellationToken,
    context: &QueryContext<'_>,
) -> Result<Value, McpError> {
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    if parse::has_as_of_ms(&arguments) {
        return Ok(render::unavailable_as_of());
    }
    let result = match method {
        q09::ToolMethod::NamedQuery => named_query(arguments, budget, cancel, context).await,
        q09::ToolMethod::Search => search(arguments, budget, cancel, context.connection).await,
        q09::ToolMethod::History => history(arguments, budget, cancel, context.connection).await,
        q09::ToolMethod::Path => path(arguments, budget, cancel, context.connection).await,
    }?;
    budget::enforce_result_bytes(result, budget.max_bytes)
}

async fn named_query(
    arguments: Value,
    budget: &q09::ToolBudget,
    cancel: CancellationToken,
    context: &QueryContext<'_>,
) -> Result<Value, McpError> {
    let connection = context.connection;
    let catalog = context.catalog;
    let started = std::time::Instant::now();
    let id_text = parse::query_id(&arguments)?;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    if let Some((subject, question)) = parse::resolve_library_target(id_text, catalog, &library) {
        let call = LibraryCall {
            library: &library,
            schema: &schema,
            subject,
            question,
            started,
        };
        let result = library_query(arguments, budget, &cancel, connection, call).await;
        if cancel.is_cancelled() {
            return Err(render::cancelled_error());
        }
        return result;
    }
    let id = q08::parse_query_id(id_text)?;
    let query = catalog.resolve(id)?;
    let outcome = catalog
        .execute(
            id,
            budget::query_budget(*budget, budget.deadline_ms),
            &cancel,
        )
        .await?;
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    Ok(render::outcome_json(&query, outcome)?)
}

struct LibraryCall<'lib, 'schema> {
    library: &'lib InventoryLibrary<'schema>,
    schema: &'schema q03::SnapshotSchema,
    subject: Subject,
    question: Question,
    started: std::time::Instant,
}

async fn library_query(
    arguments: Value,
    budget: &q09::ToolBudget,
    cancel: &CancellationToken,
    connection: &ReadConnectionArgs,
    call: LibraryCall<'_, '_>,
) -> Result<Value, McpError> {
    let url = parse::non_empty_env(std::env::var(&connection.database_env));
    let request =
        parse::parse_library_request(call.subject, call.question, url.is_some(), &arguments)
            .map_err(render::refused_message)?;
    let options = budget::reader_options(connection, *budget);
    let runtime = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
    let remaining_ms = budget::remaining_deadline_ms(budget.deadline_ms, call.started.elapsed());
    let execution_options = LibraryExecutionOptions {
        read: options,
        query: budget::query_budget(*budget, remaining_ms),
    };
    let answer = execute_library(
        &runtime,
        &request,
        url.as_deref().unwrap_or_default(),
        execution_options,
        cancel,
    )
    .await
    .map_err(|_| McpError::PostgresRead)?
    .map_err(render::refused_message)?;
    let query = crate::query_command::library_query(
        call.library,
        call.schema,
        call.subject,
        call.question,
    )?;
    Ok(answer_json(
        &query,
        &answer,
        request.account.as_ref(),
        request.region.as_ref(),
    ))
}

async fn search(
    arguments: Value,
    budget: &q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, McpError> {
    let cursor = match arguments.get("next") {
        None | Some(Value::Null) => None,
        Some(Value::String(token)) => {
            Some(inventory_read::Cursor::parse(token).map_err(|_| McpError::InvalidCursor)?)
        }
        Some(_) => return Err(McpError::InvalidCursor),
    };
    let spec = parse::parse_search_spec(&arguments);
    let reader = open_reader_cancelled(connection, budget, &cancel).await?;
    let result = search_reader(&reader, spec, cursor.as_ref(), budget, &cancel).await;
    reader.close().await;
    result
}

async fn search_reader(
    reader: &Reader,
    spec: QuerySpec,
    cursor: Option<&inventory_read::Cursor>,
    budget: &q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    let query = reader.prepare(spec)?;
    let page_budget = budget::search_page_budget(*budget)?;
    let page = reader
        .live_page(&query, cursor, page_budget, cancel)
        .await
        .map_err(|_| McpError::PostgresRead)?;
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    Ok(render::search_response(query.fingerprint(), page))
}

async fn history(
    arguments: Value,
    budget: &q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, McpError> {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
    let now_ms = parse::epoch_millis(now)?;
    let reader = open_reader_cancelled(connection, budget, &cancel).await?;
    let query = parse::parse_history_query(&arguments);
    if cancel.is_cancelled() {
        reader.close().await;
        return Err(render::cancelled_error());
    }
    let result = reader
        .scope_freshness_matching(now_ms, budget.max_rows, &query, &cancel)
        .await
        .map_err(|_| McpError::PostgresRead);
    if cancel.is_cancelled() {
        reader.close().await;
        return Err(render::cancelled_error());
    }
    reader.close().await;
    Ok(render::history_response(result?)?)
}

async fn path(
    arguments: Value,
    budget: &q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, McpError> {
    tokio::time::timeout(
        budget::topology_deadline(*budget),
        path_with_deadline(arguments, budget, cancel, connection),
    )
    .await
    .map_err(|_| McpError::TopologyDeadline)?
}

async fn path_with_deadline(
    arguments: Value,
    budget: &q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, McpError> {
    let (from, to) = parse::parse_path_endpoints(&arguments)?;
    let url = parse::non_empty_env(std::env::var(&connection.database_env))
        .ok_or_else(|| render::missing_database_env(&connection.database_env))?;
    let database = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(render::cancelled_error()),
        result = inventory_read::pg::Database::open_topology(&url, budget::topology_deadline(*budget)) => {
            result.map_err(|_| McpError::PostgresRead)?
        }
    };
    let result = snapshot_path(&database, &from, &to, budget, &cancel).await;
    database.close().await;
    result
}

async fn snapshot_path(
    database: &inventory_read::pg::Database,
    from: &GraphNode,
    to: &GraphNode,
    budget: &q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    let mut snapshot = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(render::cancelled_error()),
        result = database.snapshot() => result.map_err(|_| McpError::PostgresRead)?,
    };
    if cancel.is_cancelled() {
        let _finished = snapshot.finish().await;
        return Err(render::cancelled_error());
    }
    let outcome = tokio::select! {
        biased;
        () = cancel.cancelled() => Err(render::cancelled_error()),
        result = search_path(&mut snapshot, from, to, budget, cancel) => result,
    };
    let finish = snapshot.finish().await.map_err(|_| McpError::PostgresRead);
    let value = outcome?;
    finish?;
    Ok(value)
}

async fn search_path(
    snapshot: &mut inventory_read::pg::Snapshot,
    from: &GraphNode,
    to: &GraphNode,
    budget: &q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    let from_key = from.resource_key()?;
    let to_key = to.resource_key()?;
    let exists = !snapshot
        .rows_for_keys(std::slice::from_ref(&from_key))
        .await
        .map_err(|_| McpError::PostgresRead)?
        .is_empty();
    if from_key == to_key {
        return Ok(render::same_node_path_response(from, exists));
    }
    if !exists {
        return Ok(render::empty_path_response("not_found"));
    }
    walk_path(snapshot, from_key, to_key, budget, cancel).await
}

async fn walk_path(
    snapshot: &mut inventory_read::pg::Snapshot,
    from_key: inventory_core::inventory::ResourceKey,
    to_key: inventory_core::inventory::ResourceKey,
    budget: &q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, McpError> {
    let mut search = PathSearch::new(from_key, to_key, budget.max_rows)?;
    while let Some(frontier) = search.take_frontier() {
        if cancel.is_cancelled() {
            return Err(render::cancelled_error());
        }
        let Some((found, incomplete)) =
            expand_path_frontier(snapshot, &frontier, &mut search, cancel).await?
        else {
            continue;
        };
        return found_path(snapshot, &search, found, incomplete).await;
    }
    Ok(render::empty_path_response(search.exhausted_status()))
}

async fn found_path(
    snapshot: &mut inventory_read::pg::Snapshot,
    search: &PathSearch,
    found: usize,
    incomplete: bool,
) -> Result<Value, McpError> {
    let node = search.step_key(found)?;
    if snapshot
        .rows_for_keys(std::slice::from_ref(&node))
        .await
        .map_err(|_| McpError::PostgresRead)?
        .is_empty()
    {
        return Ok(render::empty_path_response("incomplete"));
    }
    Ok(render::render_path(
        search.steps(),
        search.edges(),
        found,
        incomplete,
    )?)
}

async fn expand_path_frontier(
    snapshot: &mut inventory_read::pg::Snapshot,
    frontier: &[usize],
    search: &mut PathSearch,
    cancel: &CancellationToken,
) -> Result<Option<(usize, bool)>, McpError> {
    let mut expansion = FrontierExpansion::new();
    for batch in frontier.chunks(FRONTIER_BATCH) {
        if let Some(found) =
            expand_path_batch(snapshot, batch, search, cancel, &mut expansion).await?
        {
            return Ok(Some((
                found,
                search.is_incomplete() || expansion.incomplete,
            )));
        }
    }
    search.advance_frontier(expansion);
    Ok(None)
}

async fn expand_path_batch(
    snapshot: &mut inventory_read::pg::Snapshot,
    batch: &[usize],
    search: &mut PathSearch,
    cancel: &CancellationToken,
    expansion: &mut FrontierExpansion,
) -> Result<Option<usize>, McpError> {
    let nodes = search.batch_nodes(batch)?;
    let outgoing = read_frontier(snapshot, &nodes, EdgeDirection::Outgoing, cancel).await?;
    let incoming = read_frontier(snapshot, &nodes, EdgeDirection::Incoming, cancel).await?;
    let pages = BatchPages {
        nodes: &nodes,
        outgoing: &outgoing,
        incoming: &incoming,
    };
    for (slot, index) in batch.iter().enumerate() {
        if cancel.is_cancelled() {
            return Err(render::cancelled_error());
        }
        let Some(found) = search.expand_slot(*index, slot, &pages, expansion)? else {
            continue;
        };
        return Ok(Some(found));
    }
    Ok(None)
}

async fn read_frontier(
    snapshot: &mut inventory_read::pg::Snapshot,
    nodes: &[GraphNode],
    direction: EdgeDirection,
    cancel: &CancellationToken,
) -> Result<Vec<(Vec<GraphEdge>, bool)>, McpError> {
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    let result = snapshot
        .edge_frontier(nodes, MAX_FRONTIER_EDGES, direction)
        .await
        .map_err(|_| McpError::PostgresRead)?;
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    Ok(result)
}

async fn open_reader_cancelled(
    connection: &ReadConnectionArgs,
    budget: &q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Reader, McpError> {
    let reader = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(render::cancelled_error()),
        result = open_reader(connection, budget) => result?,
    };
    if cancel.is_cancelled() {
        reader.close().await;
        return Err(render::cancelled_error());
    }
    Ok(reader)
}

async fn open_reader(
    connection: &ReadConnectionArgs,
    budget: &q09::ToolBudget,
) -> Result<Reader, McpError> {
    let url = parse::non_empty_env(std::env::var(&connection.database_env))
        .ok_or_else(|| render::missing_database_env(&connection.database_env))?;
    Reader::open(&url, budget::reader_options(connection, *budget))
        .await
        .map_err(|_| McpError::PostgresRead)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn connection() -> ReadConnectionArgs {
        ReadConnectionArgs {
            database_env: "AWS_INVENTORY_TEST_UNSET_DATABASE_URL".to_owned(),
            connections: 1,
            acquire_timeout_ms: 100,
            statement_timeout_ms: 100,
            snapshot_max_age_ms: 1_000,
        }
    }

    #[tokio::test]
    async fn library_ids_refuse_without_a_database_and_bundled_ids_are_unchanged()
    -> anyhow::Result<()> {
        let catalog = q08::LocalQueryCatalog::bundled()?;
        let connection = connection();
        let budget = q09::ToolBudget::named_query_default();
        let context = QueryContext {
            connection: &connection,
            catalog: &catalog,
        };
        let call =
            |arguments: Value| named_query(arguments, &budget, CancellationToken::new(), &context);
        anyhow::ensure!(
            call(json!({"query_id": "Q11"}))
                .await
                .unwrap_err()
                .to_string()
                == "query refused: database_required"
        );
        anyhow::ensure!(
            call(json!({"query_id": "Q205", "account_id": ""}))
                .await
                .unwrap_err()
                .to_string()
                == "query refused: database_required"
        );
        anyhow::ensure!(
            call(json!({"query_id": "Q16"}))
                .await
                .unwrap_err()
                .to_string()
                == "unknown local query Q16"
        );
        anyhow::ensure!(
            call(json!({"query_id": "ailib01.identifiers"}))
                .await
                .unwrap_err()
                .to_string()
                == q08::parse_query_id("ailib01.identifiers")
                    .err()
                    .map(|error| error.to_string())
                    .unwrap_or_default()
        );
        anyhow::ensure!(
            call(json!({"query_id": "Q2"}))
                .await
                .is_ok_and(|value| value.get("status") == Some(&json!("complete")))
        );
        Ok(())
    }

    #[tokio::test]
    async fn named_query_output_row_limit_is_not_the_work_limit() {
        let result = match q08::LocalQueryCatalog::bundled() {
            Ok(catalog) => {
                let budget = q09::ToolBudget {
                    max_rows: 1,
                    ..q09::ToolBudget::named_query_default()
                };
                let connection = connection();
                let context = QueryContext {
                    connection: &connection,
                    catalog: &catalog,
                };
                named_query(
                    json!({"query_id": "Q1"}),
                    &budget,
                    CancellationToken::new(),
                    &context,
                )
                .await
                .map_err(|error| error.to_string())
            }
            Err(error) => Err(error.to_string()),
        };
        assert_eq!(
            result
                .as_ref()
                .ok()
                .map(|value| (value.get("status"), value.get("rows"))),
            Some((Some(&json!("truncated")), Some(&json!([["i-1"]])))),
            "{result:?}"
        );
    }

    #[tokio::test]
    async fn dispatch_short_circuits_cancelled_and_as_of_and_enforces_byte_budget()
    -> anyhow::Result<()> {
        let catalog = q08::LocalQueryCatalog::bundled()?;
        let connection = connection();
        let cancelled = CancellationToken::new();
        cancelled.cancel();
        let budget = q09::ToolBudget::named_query_default();
        let context = QueryContext {
            connection: &connection,
            catalog: &catalog,
        };
        let result = dispatch(
            q09::ToolMethod::NamedQuery,
            json!({"query_id": "Q2"}),
            &budget,
            cancelled,
            &context,
        )
        .await;
        anyhow::ensure!(result.unwrap_err().to_string() == "Request cancelled");

        let search_budget = q09::ToolBudget::search_default();
        let as_of = dispatch(
            q09::ToolMethod::Search,
            json!({"as_of_ms": 1_700_000_000_000_i64}),
            &search_budget,
            CancellationToken::new(),
            &context,
        )
        .await;
        anyhow::ensure!(as_of.is_ok_and(|value| value == render::unavailable_as_of()));

        let tiny_budget = q09::ToolBudget {
            max_bytes: 10,
            ..q09::ToolBudget::named_query_default()
        };
        let oversized = dispatch(
            q09::ToolMethod::NamedQuery,
            json!({"query_id": "Q2"}),
            &tiny_budget,
            CancellationToken::new(),
            &context,
        )
        .await;
        anyhow::ensure!(
            oversized.unwrap_err().to_string() == "Tool result exceeds its byte budget"
        );
        Ok(())
    }
}
