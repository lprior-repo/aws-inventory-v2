use crate::cli::{McpArgs, ReadConnectionArgs};
use crate::command_output::settle;
use crate::query_command::{
    decision::Reason,
    execute_library,
    library_run::{answer_json, hex, scalar_json},
    select::{self, Surface, Target},
};
use inventory_assessment::query::{
    library::{InventoryLibrary, Question, inventory_snapshot_schema, projection::Subject},
    q03, q07, q08, q09,
};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_read::native::NativeReadOptions;
use inventory_read::{
    Cursor, PageBudget, QuerySpec, Reader, ReaderOptions, TagSpec,
    model::{EdgeDirection, GraphEdge, GraphNode},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{collections::BTreeSet, future::Future, process::ExitCode, time::Duration};
use tokio_util::sync::CancellationToken;

const MAX_PATH_DEPTH: usize = 3;
const FRONTIER_BATCH: usize = inventory_read::model::FRONTIER_BATCH;
const MAX_FRONTIER_EDGES: usize = 100;

#[cfg(test)]
#[allow(dead_code)]
#[path = "../crates/inventory-read/tests/postgres_support/mod.rs"]
mod read_support;

struct PathStep {
    key: inventory_core::inventory::ResourceKey,
    parent: Option<(usize, usize)>,
    depth: usize,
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
    settle(result.map_err(anyhow::Error::from), joined)?;
    Ok(ExitCode::SUCCESS)
}

fn database_url(connection: &ReadConnectionArgs) -> Result<String, String> {
    std::env::var(&connection.database_env).map_err(|_| {
        format!(
            "set {} to a local PostgreSQL reader URL",
            connection.database_env
        )
    })
}

fn check_active(cancel: &CancellationToken) -> Result<(), String> {
    if cancel.is_cancelled() {
        Err("Request cancelled".to_owned())
    } else {
        Ok(())
    }
}

async fn cancellable<T>(
    cancel: &CancellationToken,
    operation: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::select! {
        biased;
        () = cancel.cancelled() => Err("Request cancelled".to_owned()),
        result = operation => result,
    }
}

async fn dispatch(
    method: q09::ToolMethod,
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
    catalog: &q08::LocalQueryCatalog,
) -> Result<Value, String> {
    check_active(&cancel)?;
    if arguments.get("as_of_ms").is_some() {
        return unavailable_as_of();
    }
    let result = match method {
        q09::ToolMethod::NamedQuery => {
            named_query(arguments, budget, cancel, catalog, connection).await
        }
        q09::ToolMethod::Search => search(arguments, budget, cancel, connection).await,
        q09::ToolMethod::History => history(arguments, budget, cancel, connection).await,
        q09::ToolMethod::Path => path(arguments, budget, cancel, connection).await,
    }?;
    enforce_result_bytes(result, budget.max_bytes)
}

async fn named_query(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    catalog: &q08::LocalQueryCatalog,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    let started = std::time::Instant::now();
    let id_text = arguments
        .get("query_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "query_id is required".to_owned())?;
    let schema = inventory_snapshot_schema().map_err(|error| error.to_string())?;
    let library = InventoryLibrary::new(&schema).map_err(|error| error.to_string())?;
    let bundled = catalog.query_catalog();
    let directory = select::Directory::new(
        bundled
            .definitions()
            .iter()
            .chain(library.packs().iter().flat_map(|pack| pack.definitions())),
    );
    if let Ok(Target::Library(subject, question)) =
        select::resolve(Surface::Mcp, id_text, &directory)
    {
        let result = library_query(
            arguments, budget, &cancel, connection, &library, &schema, subject, question, started,
        )
        .await;
        check_active(&cancel)?;
        return result;
    }
    let id = q08::parse_query_id(id_text).map_err(|error| error.to_string())?;
    let query = catalog.resolve(id).map_err(|error| error.to_string())?;
    let outcome = catalog
        .execute(
            id,
            q03::QueryBudget {
                max_rows: budget.max_rows,
                max_bytes: budget.max_bytes,
                elapsed_ms: budget.deadline_ms,
                ..q03::QueryBudget::default()
            },
            &cancel,
        )
        .await
        .map_err(|error| error.to_string())?;
    check_active(&cancel)?;
    outcome_json(&query, outcome).map_err(|error| error.to_string())
}

#[allow(
    clippy::too_many_arguments,
    reason = "one request's parsed parts, passed once"
)]
async fn library_query(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
    connection: &ReadConnectionArgs,
    library: &InventoryLibrary<'_>,
    schema: &q03::SnapshotSchema,
    subject: Subject,
    question: Question,
    started: std::time::Instant,
) -> Result<Value, String> {
    let url = std::env::var(&connection.database_env)
        .ok()
        .filter(|url| !url.is_empty());
    let refused = |reason: Reason| format!("query refused: {}", reason.as_str());
    let request = select::check_request(
        subject,
        question,
        url.is_some(),
        arguments.get("account_id").and_then(Value::as_str),
        arguments.get("region").and_then(Value::as_str),
    )
    .map_err(refused)?;
    let deadline = Duration::from_millis(budget.deadline_ms);
    let options = NativeReadOptions {
        max_connections: connection.connections,
        acquire_timeout: Duration::from_millis(connection.acquire_timeout_ms).min(deadline),
        statement_timeout: Duration::from_millis(connection.statement_timeout_ms).min(deadline),
        max_snapshot_age: Duration::from_millis(connection.snapshot_max_age_ms).min(deadline),
    };
    let runtime = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())
        .map_err(|error| error.to_string())?;
    let remaining = |started: std::time::Instant| {
        budget
            .deadline_ms
            .saturating_sub(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX))
            .max(1)
    };
    let answer = execute_library(
        &runtime,
        &request,
        url.as_deref().unwrap_or_default(),
        options,
        q03::QueryBudget {
            max_rows: budget.max_rows,
            max_bytes: budget.max_bytes,
            elapsed_ms: remaining(started),
            ..q03::QueryBudget::default()
        },
        cancel,
    )
    .await
    .map_err(|error| error.to_string())?
    .map_err(refused)?;
    let query = crate::query_command::library_query(library, schema, subject, question)
        .map_err(|error| error.to_string())?;
    Ok(answer_json(
        &query,
        &answer,
        request.account.as_ref(),
        request.region.as_ref(),
    ))
}

fn outcome_json(
    query: &q07::ValidatedNamedQuery<'_>,
    outcome: q03::QueryOutcome,
) -> Result<Value, serde_json::Error> {
    let (status, columns, rows, provenance, truncation) = match outcome {
        q03::QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => ("complete", columns, rows, provenance, None),
        q03::QueryOutcome::Truncated {
            columns,
            rows,
            reason,
            provenance,
        } => (
            "truncated",
            columns,
            rows,
            provenance,
            Some(format!("{reason:?}")),
        ),
        q03::QueryOutcome::Cancelled => return Ok(json!({"status":"cancelled","evidence_ids":[]})),
        q03::QueryOutcome::Rejected(reason) => {
            return Ok(
                json!({"status":"rejected","reason":format!("{reason:?}"),"evidence_ids":[]}),
            );
        }
        q03::QueryOutcome::Unavailable(reason) => {
            return Ok(
                json!({"status":"unavailable","reason":format!("{reason:?}"),"evidence_ids":[]}),
            );
        }
    };
    let query = json!({
        "id": query.id().to_string(),
        "name": query.name(),
        "version": query.version(),
        "plan_hash": hex(&query.plan_hash()),
    });
    let values = rows
        .iter()
        .map(|row| row.0.iter().map(scalar_json).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let evidence_ids = values
        .iter()
        .filter_map(|row| row.first().and_then(Value::as_str))
        .collect::<Vec<_>>();
    let mut result = json!({
        "status": status,
        "query": query,
        "columns": columns.iter().map(|column| column.name.as_str()).collect::<Vec<_>>(),
        "rows": values,
        "evidence_ids": evidence_ids,
        "provenance": {
            "revision_id": provenance.revision_id,
            "revision_time_ms": provenance.revision_time_ms,
            "catalog_digest": hex(&provenance.catalog_digest),
        },
    });
    if let Some(reason) = truncation
        && let Some(object) = result.as_object_mut()
    {
        object.insert("truncation_reason".to_owned(), Value::String(reason));
    }
    Ok(result)
}

async fn search(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    let spec = QuerySpec {
        account: string_arg(&arguments, "account"),
        region: string_arg(&arguments, "region"),
        kind: string_arg(&arguments, "kind"),
        text: string_arg(&arguments, "text"),
        tag: string_arg(&arguments, "tag_key").map(|key| TagSpec {
            key,
            value: string_arg(&arguments, "tag_value"),
        }),
        ..QuerySpec::default()
    };
    let after = match arguments.get("next") {
        None => None,
        Some(value) => {
            let token = value
                .as_str()
                .ok_or_else(|| "next must be text".to_owned())?;
            Some(Cursor::parse(token).map_err(|error| error.to_string())?)
        }
    };
    let reader = open_reader_cancelled(connection, budget, &cancel).await?;
    let result = search_reader(&reader, spec, after.as_ref(), budget, &cancel).await;
    reader.close().await;
    result
}

async fn search_reader(
    reader: &Reader,
    spec: QuerySpec,
    after: Option<&Cursor>,
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, String> {
    check_active(cancel)?;
    let query = reader.prepare(spec).map_err(|error| error.to_string())?;
    let mut max_rows = u16::try_from(budget.max_rows).map_err(|error| error.to_string())?;
    loop {
        let page = reader
            .live_page(
                &query,
                after,
                PageBudget {
                    max_rows,
                    max_bytes: budget.max_bytes,
                },
                cancel,
            )
            .await
            .map_err(|error| error.to_string())?;
        check_active(cancel)?;
        let returned = page.rows.len();
        let evidence_ids = page
            .rows
            .iter()
            .map(|row| row.key.id.as_str())
            .collect::<Vec<_>>();
        let response = json!({
            "status": if page.next.is_some() { "truncated" } else { "complete" },
            "as_of": {"kind":"current_read_snapshot"},
            "query_digest": query.fingerprint(),
            "contract": page.contract,
            "evidence_ids": evidence_ids,
            "rows": page.rows,
            "next": page.next,
        });
        if returned <= 1 || fits_result_bytes(&response, budget.max_bytes) {
            return Ok(response);
        }
        max_rows = u16::try_from(returned / 2).map_err(|error| error.to_string())?;
    }
}

async fn history(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    let now_ms = i64::try_from(now.as_millis()).map_err(|error| error.to_string())?;
    let reader = open_reader_cancelled(connection, budget, &cancel).await?;
    let search = string_arg(&arguments, "search").unwrap_or_default();
    let query = inventory_read::model::ScopeFreshnessQuery {
        search,
        ..inventory_read::model::ScopeFreshnessQuery::default()
    };
    let result = async {
        check_active(&cancel)?;
        let report = reader
            .scope_freshness_matching(now_ms, budget.max_rows, &query, &cancel)
            .await;
        check_active(&cancel)?;
        report.map_err(|error| error.to_string())
    }
    .await;
    reader.close().await;
    let report = result?;
    let evidence_ids = report
        .scopes
        .iter()
        .map(|scope| scope.sweep_id.as_str())
        .collect::<Vec<_>>();
    let returned = u64::try_from(report.scopes.len()).map_err(|error| error.to_string())?;
    let status = if report.matching_scopes > returned {
        "truncated"
    } else {
        "complete"
    };
    let response = json!({
        "status": status,
        "as_of": {"kind":"current_read_snapshot"},
        "evidence_ids": evidence_ids,
        "history": {
            "now_ms": report.now_ms,
            "scopes": report.scopes,
            "total_scopes": report.total_scopes,
            "matching_scopes": report.matching_scopes,
            "counts": report.counts,
        },
    });
    Ok(response)
}

async fn path(
    arguments: Value,
    budget: q09::ToolBudget,
    cancel: CancellationToken,
    connection: &ReadConnectionArgs,
) -> Result<Value, String> {
    let from = parse_node(
        arguments
            .get("from")
            .ok_or_else(|| "from is required".to_owned())?,
    )?;
    let to = parse_node(
        arguments
            .get("to")
            .ok_or_else(|| "to is required".to_owned())?,
    )?;
    let url = database_url(connection)?;
    let database = cancellable(&cancel, async {
        inventory_read::pg::Database::open_topology(&url, Duration::from_millis(budget.deadline_ms))
            .await
            .map_err(|error| error.to_string())
    })
    .await?;
    let result = async {
        let mut snapshot = cancellable(&cancel, async {
            database.snapshot().await.map_err(|error| error.to_string())
        })
        .await?;
        let outcome = cancellable(
            &cancel,
            search_path(&mut snapshot, &from, &to, budget, &cancel),
        )
        .await;
        settle(
            outcome,
            snapshot.finish().await.map_err(|error| error.to_string()),
        )
    }
    .await;
    database.close().await;
    result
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
    if snapshot
        .rows_for_keys(std::slice::from_ref(&from_key))
        .await
        .map_err(|error| error.to_string())?
        .is_empty()
    {
        return Ok(
            json!({"status":"not_found","as_of":{"kind":"current_read_snapshot"},"path":[],"nodes":[],"evidence_ids":[]}),
        );
    }
    if from_key == to_key {
        return Ok(
            json!({"status":"complete","as_of":{"kind":"current_read_snapshot"},"path":[],"nodes":[from],"evidence_ids":[]}),
        );
    }
    walk_path(snapshot, &from_key, &to_key, budget, cancel).await
}

trait PathStore {
    fn frontier_edges(
        &mut self,
        nodes: &[GraphNode],
        limit: usize,
        direction: EdgeDirection,
    ) -> impl Future<Output = Result<Vec<(Vec<GraphEdge>, bool)>, String>> + Send;

    fn node_exists(
        &mut self,
        key: &inventory_core::inventory::ResourceKey,
    ) -> impl Future<Output = Result<bool, String>> + Send;
}

impl PathStore for inventory_read::pg::Snapshot {
    async fn frontier_edges(
        &mut self,
        nodes: &[GraphNode],
        limit: usize,
        direction: EdgeDirection,
    ) -> Result<Vec<(Vec<GraphEdge>, bool)>, String> {
        inventory_read::pg::Snapshot::edge_frontier(self, nodes, limit, direction)
            .await
            .map_err(|error| error.to_string())
    }

    async fn node_exists(
        &mut self,
        key: &inventory_core::inventory::ResourceKey,
    ) -> Result<bool, String> {
        self.rows_for_keys(std::slice::from_ref(key))
            .await
            .map(|rows| !rows.is_empty())
            .map_err(|error| error.to_string())
    }
}

async fn walk_path(
    snapshot: &mut impl PathStore,
    from_key: &inventory_core::inventory::ResourceKey,
    to_key: &inventory_core::inventory::ResourceKey,
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Value, String> {
    let mut steps = Vec::new();
    steps
        .try_reserve_exact(budget.max_rows.saturating_add(1))
        .map_err(|error| error.to_string())?;
    steps.push(PathStep {
        key: from_key.clone(),
        parent: None,
        depth: 0,
    });
    let mut visited = BTreeSet::new();
    visited.insert(from_key.clone());
    let mut frontier = vec![0_usize];
    let mut edges: Vec<GraphEdge> = Vec::new();
    let mut incomplete = false;
    while !frontier.is_empty() {
        check_active(cancel)?;
        let depth = frontier
            .first()
            .and_then(|index| steps.get(*index))
            .map_or(0, |step| step.depth);
        if depth >= MAX_PATH_DEPTH {
            incomplete = true;
            break;
        }
        let next = expand_path_frontier(
            snapshot,
            &frontier,
            &mut steps,
            &mut edges,
            &mut visited,
            to_key,
            budget,
            cancel,
        )
        .await?;
        if let Some(found) = next.found {
            let node = steps
                .get(found)
                .map(|step| step.key.clone())
                .ok_or_else(|| "path result node is missing".to_owned())?;
            if !snapshot.node_exists(&node).await? {
                return Ok(
                    json!({"status":"incomplete","as_of":{"kind":"current_read_snapshot"},"path":[],"nodes":[],"evidence_ids":[]}),
                );
            }
            return render_path(&steps, &edges, found, incomplete || next.incomplete);
        }
        incomplete |= next.incomplete;
        frontier = next.frontier;
    }
    Ok(
        json!({"status":if incomplete { "incomplete" } else { "not_found" },"as_of":{"kind":"current_read_snapshot"},"path":[],"nodes":[],"evidence_ids":[]}),
    )
}

struct ExpandedPath {
    frontier: Vec<usize>,
    found: Option<usize>,
    incomplete: bool,
}

#[allow(
    clippy::too_many_arguments,
    reason = "one bounded path search's state, passed once per frontier"
)]
async fn expand_path_frontier(
    snapshot: &mut impl PathStore,
    frontier: &[usize],
    steps: &mut Vec<PathStep>,
    edges: &mut Vec<GraphEdge>,
    visited: &mut BTreeSet<inventory_core::inventory::ResourceKey>,
    target: &inventory_core::inventory::ResourceKey,
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<ExpandedPath, String> {
    let mut following = Vec::new();
    let mut incomplete = false;
    for batch in frontier.chunks(FRONTIER_BATCH) {
        let nodes = batch
            .iter()
            .map(|index| {
                steps
                    .get(*index)
                    .map(|step| GraphNode::from(&step.key))
                    .ok_or_else(|| "path frontier step is missing".to_owned())
            })
            .collect::<Result<Vec<_>, _>>()?;
        let outgoing = read_frontier(snapshot, &nodes, EdgeDirection::Outgoing, cancel).await?;
        let incoming = read_frontier(snapshot, &nodes, EdgeDirection::Incoming, cancel).await?;
        for (slot, index) in batch.iter().enumerate() {
            check_active(cancel)?;
            steps
                .get(*index)
                .ok_or_else(|| "path step is missing".to_owned())?;
            let outgoing_rows = outgoing
                .get(slot)
                .ok_or_else(|| "outgoing path page is missing".to_owned())?;
            let incoming_rows = incoming
                .get(slot)
                .ok_or_else(|| "incoming path page is missing".to_owned())?;
            incomplete |= outgoing_rows.1 || incoming_rows.1;
            let Some(current_node) = nodes.get(slot) else {
                return Err("path batch node is missing".to_owned());
            };
            for edge in outgoing_rows.0.iter().chain(&incoming_rows.0) {
                let Some(neighbor) = neighbor(edge, current_node) else {
                    continue;
                };
                let neighbor_key = neighbor.resource_key().map_err(|error| error.to_string())?;
                if visited.contains(&neighbor_key) {
                    continue;
                }
                if &neighbor_key != target
                    && (steps.len() >= budget.max_rows.saturating_add(1)
                        || edges.len() >= budget.max_rows)
                {
                    incomplete = true;
                    continue;
                }
                let edge_index = edges.len();
                edges.push(edge.clone());
                visited.insert(neighbor_key.clone());
                let parent = steps
                    .get(*index)
                    .ok_or_else(|| "path parent step is missing".to_owned())?;
                let child_depth = parent.depth.saturating_add(1);
                let next_index = steps.len();
                steps.push(PathStep {
                    key: neighbor_key.clone(),
                    parent: Some((*index, edge_index)),
                    depth: child_depth,
                });
                if &neighbor_key == target {
                    return Ok(ExpandedPath {
                        frontier: following,
                        found: Some(next_index),
                        incomplete,
                    });
                }
                if child_depth < MAX_PATH_DEPTH {
                    following.push(next_index);
                } else {
                    incomplete = true;
                }
            }
        }
    }
    Ok(ExpandedPath {
        frontier: following,
        found: None,
        incomplete,
    })
}

async fn read_frontier(
    snapshot: &mut impl PathStore,
    nodes: &[GraphNode],
    direction: EdgeDirection,
    cancel: &CancellationToken,
) -> Result<Vec<(Vec<GraphEdge>, bool)>, String> {
    check_active(cancel)?;
    let result = snapshot
        .frontier_edges(nodes, MAX_FRONTIER_EDGES, direction)
        .await?;
    check_active(cancel)?;
    Ok(result)
}

fn render_path(
    steps: &[PathStep],
    edges: &[GraphEdge],
    mut index: usize,
    incomplete: bool,
) -> Result<Value, String> {
    let mut path = Vec::new();
    let mut nodes = Vec::new();
    loop {
        let step = steps
            .get(index)
            .ok_or_else(|| "path predecessor is invalid".to_owned())?;
        nodes.push(node_json(&step.key));
        match step.parent {
            Some((parent, edge_index)) => {
                let edge = edges
                    .get(edge_index)
                    .ok_or_else(|| "path edge is invalid".to_owned())?;
                path.push(edge_json(edge));
                index = parent;
            }
            None => break,
        }
    }
    path.reverse();
    nodes.reverse();
    let evidence_ids = path
        .iter()
        .filter_map(|edge| edge.get("evidence_id").and_then(Value::as_str))
        .collect::<Vec<_>>();
    Ok(
        json!({"status":if incomplete { "path_found_incomplete_frontier" } else { "complete" },"as_of":{"kind":"current_read_snapshot"},"path":path,"nodes":nodes,"evidence_ids":evidence_ids}),
    )
}

fn edge_json(edge: &GraphEdge) -> Value {
    let edge_id = edge_identity(edge);
    json!({
        "from":edge.from,
        "to":edge.to,
        "relation":edge.relation,
        "source":edge.provenance,
        "evidence_id":edge_id,
        "evidence_time":"not_observed",
    })
}

fn node_json(key: &inventory_core::inventory::ResourceKey) -> Value {
    json!({"account":key.account.as_str(),"region":key.region.as_str(),"kind":key.kind.as_str(),"id":key.id.as_str()})
}

fn edge_identity(edge: &GraphEdge) -> String {
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory/local-edge/v1\0");
    for component in [
        edge.from.account.as_str(),
        edge.from.region.as_str(),
        edge.from.kind.as_str(),
        edge.from.id.as_str(),
        edge.to.account.as_str(),
        edge.to.region.as_str(),
        edge.to.kind.as_str(),
        edge.to.id.as_str(),
        edge.relation.as_str(),
        edge.provenance.as_str(),
    ] {
        hash.update(component.as_bytes());
        hash.update([0]);
    }
    format!("local-edge:{}", hex(&hash.finalize()))
}

fn neighbor<'a>(edge: &'a GraphEdge, current: &GraphNode) -> Option<&'a GraphNode> {
    if &edge.from == current {
        Some(&edge.to)
    } else if &edge.to == current {
        Some(&edge.from)
    } else {
        None
    }
}

fn parse_node(value: &Value) -> Result<GraphNode, String> {
    let field = |name: &str| {
        value
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("path endpoint field {name} must be text"))
    };
    let node = GraphNode {
        account: field("account")?,
        region: field("region")?,
        kind: field("kind")?,
        id: field("id")?,
    };
    node.resource_key().map_err(|error| error.to_string())?;
    Ok(node)
}

async fn open_reader_cancelled(
    connection: &ReadConnectionArgs,
    budget: q09::ToolBudget,
    cancel: &CancellationToken,
) -> Result<Reader, String> {
    let reader = cancellable(cancel, open_reader(connection, budget)).await?;
    if cancel.is_cancelled() {
        reader.close().await;
        return Err("Request cancelled".to_owned());
    }
    Ok(reader)
}

async fn open_reader(
    connection: &ReadConnectionArgs,
    budget: q09::ToolBudget,
) -> Result<Reader, String> {
    let url = database_url(connection)?;
    Reader::open(
        &url,
        ReaderOptions {
            max_connections: connection.connections,
            acquire_timeout: Duration::from_millis(
                connection.acquire_timeout_ms.min(budget.deadline_ms),
            ),
            statement_timeout: Duration::from_millis(
                connection.statement_timeout_ms.min(budget.deadline_ms),
            ),
            max_snapshot_age: Duration::from_millis(
                connection.snapshot_max_age_ms.min(budget.deadline_ms),
            ),
        },
    )
    .await
    .map_err(|error| error.to_string())
}

fn string_arg(arguments: &Value, name: &str) -> Option<String> {
    arguments
        .get(name)
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn unavailable_as_of() -> Result<Value, String> {
    Ok(
        json!({"status":"unavailable","reason":"no verified historical inventory snapshot is available","as_of":{"kind":"unavailable"},"evidence_ids":[]}),
    )
}

fn enforce_result_bytes(value: Value, maximum: usize) -> Result<Value, String> {
    let mut counter = BoundedSize {
        bytes: 0,
        maximum,
        exceeded: false,
    };
    match serde_json::to_writer(&mut counter, &value) {
        Ok(()) => Ok(value),
        Err(_) if counter.exceeded => Err("Tool result exceeds its byte budget".to_owned()),
        Err(error) => Err(error.to_string()),
    }
}

fn fits_result_bytes(value: &Value, maximum: usize) -> bool {
    let mut counter = BoundedSize {
        bytes: 0,
        maximum,
        exceeded: false,
    };
    serde_json::to_writer(&mut counter, value).is_ok()
}

struct BoundedSize {
    bytes: usize,
    maximum: usize,
    exceeded: bool,
}

impl std::io::Write for BoundedSize {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        let Some(total) = self.bytes.checked_add(bytes.len()) else {
            self.exceeded = true;
            return Err(std::io::Error::other("result byte count overflow"));
        };
        if total > self.maximum {
            self.exceeded = true;
            return Err(std::io::Error::other("result exceeds its byte budget"));
        }
        self.bytes = total;
        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    #[allow(clippy::panic_in_result_fn, reason = "test assertions")]
    async fn library_ids_refuse_without_a_database_and_bundled_ids_are_unchanged()
    -> Result<(), q08::LocalCatalogError> {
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
        assert_eq!(
            call(json!({"query_id": "Q11"})).await,
            Err("query refused: database_required".to_owned())
        );
        assert_eq!(
            call(json!({"query_id": "Q205", "account_id": ""})).await,
            Err("query refused: database_required".to_owned())
        );
        assert_eq!(
            call(json!({"query_id": "Q16"})).await,
            Err("unknown local query Q16".to_owned())
        );
        assert_eq!(
            call(json!({"query_id": "ailib01.identifiers"})).await,
            Err(q08::parse_query_id("ailib01.identifiers")
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default())
        );
        assert!(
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

    struct FrontierFake {
        edges: Vec<GraphEdge>,
    }

    impl PathStore for FrontierFake {
        async fn frontier_edges(
            &mut self,
            nodes: &[GraphNode],
            limit: usize,
            direction: EdgeDirection,
        ) -> Result<Vec<(Vec<GraphEdge>, bool)>, String> {
            Ok(nodes
                .iter()
                .map(|node| {
                    let matching: Vec<GraphEdge> = self
                        .edges
                        .iter()
                        .filter(|edge| match direction {
                            EdgeDirection::Outgoing => &edge.from == node,
                            EdgeDirection::Incoming => &edge.to == node,
                        })
                        .cloned()
                        .collect();
                    let truncated = matching.len() > limit;
                    (matching.into_iter().take(limit).collect(), truncated)
                })
                .collect())
        }

        async fn node_exists(
            &mut self,
            _key: &inventory_core::inventory::ResourceKey,
        ) -> Result<bool, String> {
            Ok(true)
        }
    }

    fn graph_node(id: &str) -> GraphNode {
        GraphNode {
            account: "111111111111".to_owned(),
            region: "global".to_owned(),
            kind: "AWS::Example::Kind0".to_owned(),
            id: id.to_owned(),
        }
    }

    fn graph_edge(from: &GraphNode, to: &GraphNode) -> GraphEdge {
        GraphEdge {
            from: from.clone(),
            to: to.clone(),
            relation: "attached".to_owned(),
            provenance: "catalog".to_owned(),
        }
    }

    #[tokio::test]
    #[allow(clippy::panic_in_result_fn, reason = "test assertions")]
    async fn path_keeps_an_earlier_truncated_frontier_when_a_later_layer_finds_the_target()
    -> Result<(), String> {
        let a = graph_node("a");
        let b = graph_node("b");
        let target = graph_node("t");
        let mut edges = vec![graph_edge(&a, &b)];
        edges.extend((1..100).map(|index| graph_edge(&a, &graph_node(&format!("n{index}")))));
        edges.push(graph_edge(&a, &target));
        edges.push(graph_edge(&b, &target));
        let mut store = FrontierFake { edges };
        let budget = q09::ToolBudget {
            max_rows: 256,
            ..q09::ToolBudget::named_query_default()
        };
        let value = walk_path(
            &mut store,
            &a.resource_key().map_err(|error| error.to_string())?,
            &target.resource_key().map_err(|error| error.to_string())?,
            budget,
            &CancellationToken::new(),
        )
        .await?;
        assert_eq!(
            value.get("status"),
            Some(&json!("path_found_incomplete_frontier")),
            "{value}"
        );
        assert_eq!(value["path"].as_array().map(Vec::len), Some(2), "{value}");
        Ok(())
    }

    #[tokio::test]
    async fn a_target_beyond_the_row_limit_on_the_first_node_is_still_found() -> Result<(), String>
    {
        let a = graph_node("a");
        let target = graph_node("target");
        let mut store = FrontierFake {
            edges: vec![
                graph_edge(&a, &graph_node("n1")),
                graph_edge(&a, &graph_node("n2")),
                graph_edge(&a, &target),
            ],
        };
        let budget = q09::ToolBudget {
            max_rows: 1,
            ..q09::ToolBudget::named_query_default()
        };
        let value = walk_path(
            &mut store,
            &a.resource_key().map_err(|error| error.to_string())?,
            &target.resource_key().map_err(|error| error.to_string())?,
            budget,
            &CancellationToken::new(),
        )
        .await?;
        assert_eq!(value["path"].as_array().map(Vec::len), Some(1), "{value}");
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn a_search_page_larger_than_the_byte_budget_is_shortened_and_continued()
    -> Result<(), Box<dyn std::error::Error>> {
        let fixture = read_support::Fixture::empty().await?;
        let ids = ["one", "two", "three", "four"];
        for (commit, (id, at)) in ["a", "b", "c", "d"]
            .into_iter()
            .zip(ids.into_iter().zip([10_i64, 20, 30, 40]))
        {
            fixture
                .commit(commit, "111111111111", "global", 0, &[id], at)
                .await?;
        }
        let reader = Reader::open(fixture.url(), ReaderOptions::default()).await?;
        let cancel = CancellationToken::new();
        let full = search_reader(
            &reader,
            QuerySpec::default(),
            None,
            q09::ToolBudget::search_default(),
            &cancel,
        )
        .await?;
        let budget = q09::ToolBudget {
            max_bytes: serde_json::to_vec(&full)?.len().saturating_sub(1),
            ..q09::ToolBudget::search_default()
        };
        let mut seen = 0_usize;
        let mut after = None;
        for _ in 0..ids.len() {
            let page = search_reader(
                &reader,
                QuerySpec::default(),
                after.as_ref(),
                budget,
                &cancel,
            )
            .await?;
            let page = enforce_result_bytes(page, budget.max_bytes)?;
            seen = seen.saturating_add(page["rows"].as_array().map_or(0, Vec::len));
            match page["next"].as_str() {
                Some(token) => after = Some(Cursor::parse(token)?),
                None => break,
            }
        }
        assert_eq!(seen, ids.len());
        reader.close().await;
        fixture.finish().await?;
        Ok(())
    }

    #[tokio::test]
    #[ignore = "requires INVENTORY_POSTGRES_URL"]
    async fn search_continuation_returns_each_record_once_across_pages()
    -> Result<(), Box<dyn std::error::Error>> {
        let fixture = read_support::Fixture::empty().await?;
        fixture
            .commit("a", "111111111111", "global", 0, &["one"], 10)
            .await?;
        fixture
            .commit("b", "111111111111", "global", 0, &["two"], 20)
            .await?;
        let reader = Reader::open(fixture.url(), ReaderOptions::default()).await?;
        let budget = q09::ToolBudget {
            max_rows: 1,
            ..q09::ToolBudget::search_default()
        };
        let cancel = CancellationToken::new();
        let first = search_reader(&reader, QuerySpec::default(), None, budget, &cancel).await?;
        assert_eq!(first["status"], json!("truncated"), "{first}");
        let token = first["next"]
            .as_str()
            .ok_or("first page must carry a continuation")?;
        let cursor = Cursor::parse(token)?;
        let second = search_reader(
            &reader,
            QuerySpec::default(),
            Some(&cursor),
            budget,
            &cancel,
        )
        .await?;
        assert_eq!(second["status"], json!("complete"), "{second}");
        let ids: Vec<&str> = [&first, &second]
            .into_iter()
            .flat_map(|page| {
                page["evidence_ids"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
            })
            .collect();
        assert_eq!(ids, ["one", "two"]);
        reader.close().await;
        fixture.finish().await?;
        Ok(())
    }
}
