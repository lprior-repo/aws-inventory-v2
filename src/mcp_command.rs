mod budget;
mod parse;
mod path;
mod render;

use crate::cli::{McpArgs, ReadConnectionArgs};
use crate::query_command::{execute_library, library_run::answer_json};
use inventory_assessment::query::{
    library::{InventoryLibrary, Question, inventory_snapshot_schema, projection::Subject},
    q03, q08, q09,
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

pub(super) async fn run(options: McpArgs) -> anyhow::Result<ExitCode> {
    let shutdown = CancellationToken::new();
    let watcher = crate::signal_watcher::SignalWatcher::spawn(
        &shutdown,
        crate::signal_watcher::shutdown_signal(),
        |error| tracing::warn!(%error, "MCP signal watcher failed"),
    );
    let catalog = q08::LocalQueryCatalog::bundled()?;
    let result = q09::serve_stdio(&shutdown, |method, arguments, budget, cancel| {
        dispatch(
            method,
            arguments,
            budget,
            cancel,
            &options.connection,
            &catalog,
        )
    })
    .await;
    let joined = watcher.finish("joining MCP signal watcher").await;
    joined?;
    result?;
    Ok(ExitCode::SUCCESS)
}

async fn dispatch(
    method: q09::ToolMethod,
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
    catalog: &q08::LocalQueryCatalog,
) -> Result<Value, String> {
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    if parse::has_as_of_ms(&arguments) {
        return render::unavailable_as_of();
    }
    let result = match method {
        q09::ToolMethod::NamedQuery => {
            named_query(arguments, budget, cancel, catalog, connection).await
        }
        q09::ToolMethod::Search => search(arguments, budget, cancel, connection).await,
        q09::ToolMethod::History => history(arguments, budget, cancel, connection).await,
        q09::ToolMethod::Path => path(arguments, budget, cancel, connection).await,
    }?;
    budget::enforce_result_bytes(result, budget.max_bytes)
}

async fn named_query(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    catalog: &q08::LocalQueryCatalog,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    let started = std::time::Instant::now();
    let id_text = parse::query_id(&arguments)?;
    let schema = inventory_snapshot_schema().map_err(|error| error.to_string())?;
    let library = InventoryLibrary::new(&schema).map_err(|error| error.to_string())?;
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
    let id = q08::parse_query_id(id_text).map_err(|error| error.to_string())?;
    let query = catalog.resolve(id).map_err(|error| error.to_string())?;
    let outcome = catalog
        .execute(
            id,
            budget::query_budget(budget, budget.deadline_ms),
            &cancel,
        )
        .await
        .map_err(|error| error.to_string())?;
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    render::outcome_json(&query, outcome).map_err(|error| error.to_string())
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
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
    connection: &ReadConnectionArgs,
    call: LibraryCall<'_, '_>,
) -> Result<Value, String> {
    let url = parse::non_empty_env(std::env::var(&connection.database_env));
    let request =
        parse::parse_library_request(call.subject, call.question, url.is_some(), &arguments)
            .map_err(render::refused_message)?;
    let options = budget::reader_options(connection, budget);
    let runtime = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())
        .map_err(|error| error.to_string())?;
    let remaining_ms = budget::remaining_deadline_ms(budget.deadline_ms, call.started.elapsed());
    let answer = execute_library(
        &runtime,
        &request,
        url.as_deref().unwrap_or_default(),
        options,
        budget::query_budget(budget, remaining_ms),
        cancel,
    )
    .await
    .map_err(|_| "PostgreSQL read failed".to_owned())?
    .map_err(render::refused_message)?;
    let query =
        crate::query_command::library_query(call.library, call.schema, call.subject, call.question)
            .map_err(|error| error.to_string())?;
    Ok(answer_json(
        &query,
        &answer,
        request.account.as_ref(),
        request.region.as_ref(),
    ))
}

async fn search(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    let cursor = match arguments.get("next") {
        None | Some(Value::Null) => None,
        Some(Value::String(token)) => {
            Some(inventory_read::Cursor::parse(token).map_err(|_| "invalid search cursor")?)
        }
        Some(_) => return Err("invalid search cursor".to_owned()),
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
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, String> {
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    let query = reader.prepare(spec).map_err(|error| error.to_string())?;
    let page_budget = budget::search_page_budget(budget)?;
    let page = reader
        .live_page(&query, cursor, page_budget, cancel)
        .await
        .map_err(|_| "PostgreSQL read failed".to_owned())?;
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    Ok(render::search_response(query.fingerprint(), page))
}

async fn history(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    if parse::has_as_of_ms(&arguments) {
        return render::unavailable_as_of();
    }
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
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
        .map_err(|_| "PostgreSQL read failed".to_owned());
    if cancel.is_cancelled() {
        reader.close().await;
        return Err(render::cancelled_error());
    }
    reader.close().await;
    render::history_response(result?)
}

async fn path(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    tokio::time::timeout(
        budget::topology_deadline(budget),
        path_with_deadline(arguments, budget, cancel, connection),
    )
    .await
    .map_err(|_| "topology deadline exceeded".to_owned())?
}

async fn path_with_deadline(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    let (from, to) = parse::parse_path_endpoints(&arguments)?;
    let url = parse::non_empty_env(std::env::var(&connection.database_env))
        .ok_or_else(|| render::missing_database_env(&connection.database_env))?;
    let database = tokio::select! {
        biased;
        () = cancel.cancelled() => return Err(render::cancelled_error()),
        result = inventory_read::pg::Database::open_topology(&url, budget::topology_deadline(budget)) => {
            result.map_err(|_| "PostgreSQL read failed".to_owned())?
        }
    };
    if cancel.is_cancelled() {
        database.close().await;
        return Err(render::cancelled_error());
    }
    let mut snapshot = tokio::select! {
        biased;
        () = cancel.cancelled() => {
            database.close().await;
            return Err(render::cancelled_error());
        }
        result = database.snapshot() => match result {
            Ok(snapshot) => snapshot,
            Err(_) => {
                database.close().await;
                return Err("PostgreSQL read failed".to_owned());
            }
        }
    };
    if cancel.is_cancelled() {
        let _finished = snapshot.finish().await;
        database.close().await;
        return Err(render::cancelled_error());
    }
    let outcome = tokio::select! {
        biased;
        () = cancel.cancelled() => Err(render::cancelled_error()),
        result = search_path(&mut snapshot, &from, &to, budget, &cancel) => result,
    };
    let finish = snapshot
        .finish()
        .await
        .map_err(|_| "PostgreSQL read failed".to_owned());
    database.close().await;
    let value = outcome?;
    finish?;
    Ok(value)
}

async fn search_path(
    snapshot: &mut inventory_read::pg::Snapshot,
    from: &GraphNode,
    to: &GraphNode,
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, String> {
    let from_key = from.resource_key().map_err(|error| error.to_string())?;
    let to_key = to.resource_key().map_err(|error| error.to_string())?;
    let exists = !snapshot
        .rows_for_keys(std::slice::from_ref(&from_key))
        .await
        .map_err(|_| "PostgreSQL read failed".to_owned())?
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
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, String> {
    let mut search = PathSearch::new(from_key, to_key, budget.max_rows)?;
    while let Some(frontier) = search.take_frontier() {
        if cancel.is_cancelled() {
            return Err(render::cancelled_error());
        }
        if let Some((found, incomplete)) =
            expand_path_frontier(snapshot, &frontier, &mut search, cancel).await?
        {
            let node = search.step_key(found)?;
            if snapshot
                .rows_for_keys(std::slice::from_ref(&node))
                .await
                .map_err(|_| "PostgreSQL read failed".to_owned())?
                .is_empty()
            {
                return Ok(render::empty_path_response("incomplete"));
            }
            return render::render_path(search.steps(), search.edges(), found, incomplete);
        }
    }
    Ok(render::empty_path_response(search.exhausted_status()))
}

async fn expand_path_frontier(
    snapshot: &mut inventory_read::pg::Snapshot,
    frontier: &[usize],
    search: &mut PathSearch,
    cancel: &CancellationToken,
) -> Result<Option<(usize, bool)>, String> {
    let mut expansion = FrontierExpansion::new();
    for batch in frontier.chunks(FRONTIER_BATCH) {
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
            if let Some(found) = search.expand_slot(*index, slot, &pages, &mut expansion)? {
                return Ok(Some((
                    found,
                    search.is_incomplete() || expansion.incomplete,
                )));
            }
        }
    }
    search.advance_frontier(expansion);
    Ok(None)
}

async fn read_frontier(
    snapshot: &mut inventory_read::pg::Snapshot,
    nodes: &[GraphNode],
    direction: EdgeDirection,
    cancel: &CancellationToken,
) -> Result<Vec<(Vec<GraphEdge>, bool)>, String> {
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    let result = snapshot
        .edge_frontier(nodes, MAX_FRONTIER_EDGES, direction)
        .await
        .map_err(|_| "PostgreSQL read failed".to_owned())?;
    if cancel.is_cancelled() {
        return Err(render::cancelled_error());
    }
    Ok(result)
}

async fn open_reader_cancelled(
    connection: &ReadConnectionArgs,
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Reader, String> {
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
    budget: q09::ToolBudget,
) -> Result<Reader, String> {
    let url = parse::non_empty_env(std::env::var(&connection.database_env))
        .ok_or_else(|| render::missing_database_env(&connection.database_env))?;
    Reader::open(&url, budget::reader_options(connection, budget))
        .await
        .map_err(|_| "PostgreSQL read failed".to_owned())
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
        let call = |arguments: Value| {
            named_query(
                arguments,
                q09::ToolBudget::named_query_default(),
                CancellationToken::new(),
                &catalog,
                &connection,
            )
        };
        anyhow::ensure!(
            call(json!({"query_id": "Q11"})).await
                == Err("query refused: database_required".to_owned())
        );
        anyhow::ensure!(
            call(json!({"query_id": "Q205", "account_id": ""})).await
                == Err("query refused: database_required".to_owned())
        );
        anyhow::ensure!(
            call(json!({"query_id": "Q16"})).await == Err("unknown local query Q16".to_owned())
        );
        anyhow::ensure!(
            call(json!({"query_id": "ailib01.identifiers"})).await
                == Err(q08::parse_query_id("ailib01.identifiers")
                    .err()
                    .map(|error| error.to_string())
                    .unwrap_or_default())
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
                named_query(
                    json!({"query_id": "Q1"}),
                    q09::ToolBudget {
                        max_rows: 1,
                        ..q09::ToolBudget::named_query_default()
                    },
                    CancellationToken::new(),
                    &catalog,
                    &connection(),
                )
                .await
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
        let result = dispatch(
            q09::ToolMethod::NamedQuery,
            json!({"query_id": "Q2"}),
            q09::ToolBudget::named_query_default(),
            cancelled,
            &connection,
            &catalog,
        )
        .await;
        anyhow::ensure!(result == Err("Request cancelled".to_owned()));

        let as_of = dispatch(
            q09::ToolMethod::Search,
            json!({"as_of_ms": 1_700_000_000_000_i64}),
            q09::ToolBudget::search_default(),
            CancellationToken::new(),
            &connection,
            &catalog,
        )
        .await;
        anyhow::ensure!(as_of == render::unavailable_as_of());

        let tiny_budget = q09::ToolBudget {
            max_bytes: 10,
            ..q09::ToolBudget::named_query_default()
        };
        let oversized = dispatch(
            q09::ToolMethod::NamedQuery,
            json!({"query_id": "Q2"}),
            tiny_budget,
            CancellationToken::new(),
            &connection,
            &catalog,
        )
        .await;
        anyhow::ensure!(oversized == Err("Tool result exceeds its byte budget".to_owned()));
        Ok(())
    }
}
