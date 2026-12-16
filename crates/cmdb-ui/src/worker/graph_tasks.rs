use super::*;
use inventory_read::model::{EdgeDirection, FRONTIER_BATCH, GraphEdge};
use std::collections::HashSet;

enum GraphConfig {
    Postgres,
    Unavailable(String),
    Configured { url: String, name: String },
}

pub(super) struct GraphAccess {
    config: GraphConfig,
    state: Result<GraphSession, GraphFailure>,
    last_node: Option<GraphNode>,
    /// Whether the last expansion asked for the wiring pass; a refresh repeats it.
    last_wiring: bool,
    limits: GraphLimits,
}

struct GraphSession {
    connection: Option<GraphConnection>,
    access_error: Option<String>,
}

struct GraphFailure {
    error: String,
    access_failure: bool,
}

fn connect_graph(
    config: &GraphConfig,
    access_error: Option<&str>,
) -> Result<GraphSession, GraphFailure> {
    match config {
        GraphConfig::Unavailable(error) => Err(GraphFailure {
            error: error.clone(),
            access_failure: true,
        }),
        GraphConfig::Postgres => Ok(GraphSession {
            connection: None,
            access_error: access_error.map(str::to_owned),
        }),
        GraphConfig::Configured { url, name } => GraphConnection::connect(url, name)
            .map(|connection| GraphSession {
                connection: Some(connection),
                access_error: access_error.map(str::to_owned),
            })
            .map_err(|error| GraphFailure {
                error: classify_graph_error(error),
                access_failure: true,
            }),
    }
}

impl GraphAccess {
    pub fn new(url: Option<String>, name: Option<String>, limits: GraphLimits) -> Self {
        let config = match (url, name) {
            (None, None) => GraphConfig::Postgres,
            (Some(url), Some(name)) => GraphConfig::Configured { url, name },
            _ => GraphConfig::Unavailable("configure both --graph-url and --graph-name".to_owned()),
        };
        let state = connect_graph(
            &config,
            (!matches!(&config, GraphConfig::Postgres)).then_some("connection not yet checked"),
        );
        Self {
            config,
            state,
            last_node: None,
            last_wiring: false,
            limits,
        }
    }

    pub fn reconnect(&mut self) {
        self.state = connect_graph(&self.config, self.access_error());
    }

    pub fn status(&self) -> WorkerEvent {
        WorkerEvent::GraphStatus {
            error: self.access_error().map(str::to_owned),
        }
    }

    fn access_error(&self) -> Option<&str> {
        match &self.state {
            Ok(session) => session.access_error.as_deref(),
            Err(GraphFailure {
                error,
                access_failure: true,
            }) => Some(error),
            Err(GraphFailure {
                access_failure: false,
                ..
            }) => None,
        }
    }

    #[cfg(test)]
    pub async fn refresh(&mut self) -> WorkerEvent {
        self.reconnect();
        if let Some(node) = self.last_node.take() {
            return self.expand(node).await;
        }
        self.status()
    }

    pub(super) async fn refresh_with_database(&mut self, database: &Database) -> WorkerEvent {
        self.reconnect();
        if let Some(node) = self.last_node.take() {
            let wiring = self.last_wiring;
            return self.expand_inner(Some(database), node, wiring).await;
        }
        self.status()
    }

    #[cfg(test)]
    pub async fn expand(&mut self, node: GraphNode) -> WorkerEvent {
        self.expand_inner(None, node, false).await
    }

    pub(super) async fn expand_with_database(
        &mut self,
        database: &Database,
        node: GraphNode,
        wiring: bool,
    ) -> WorkerEvent {
        self.expand_inner(Some(database), node, wiring).await
    }

    async fn expand_inner(
        &mut self,
        database: Option<&Database>,
        node: GraphNode,
        wiring: bool,
    ) -> WorkerEvent {
        if self.state.is_err() {
            self.reconnect();
        }
        self.last_node = Some(node.clone());
        self.last_wiring = wiring;
        let session = match &self.state {
            Ok(session) => session,
            Err(failure) => return scoped_graph_failure(&node, failure.error.clone()),
        };
        let (event, access_failure) = match (&self.config, &session.connection) {
            (GraphConfig::Postgres, None) => {
                let Some(database) = database else {
                    return scoped_graph_failure(
                        &node,
                        "PostgreSQL graph fallback requires an inventory database".to_owned(),
                    );
                };
                let result = tokio::time::timeout(
                    Duration::from_secs(8),
                    postgres_neighborhood(database, &node, self.limits, wiring),
                )
                .await;
                match result {
                    Ok(Ok(graph)) => (WorkerEvent::Graph { graph, error: None }, false),
                    Ok(Err(error)) => (scoped_graph_failure(&node, error), true),
                    Err(_) => (
                        scoped_graph_failure(
                            &node,
                            "PostgreSQL neighborhood query timed out after 8 seconds".to_owned(),
                        ),
                        true,
                    ),
                }
            }
            (GraphConfig::Configured { .. }, Some(connection)) => {
                let result = tokio::time::timeout(
                    Duration::from_secs(8),
                    connection.neighbors_with_tags(&node, self.limits, TAG_LIMIT),
                )
                .await;
                match result {
                    Ok(Ok((neighborhood, tags))) => {
                        (neighborhood_event(&node, neighborhood, tags), false)
                    }
                    Ok(Err(error)) => {
                        let access_failure = graph_access_failure(&error);
                        (
                            scoped_graph_failure(&node, classify_graph_error(error)),
                            access_failure,
                        )
                    }
                    Err(_) => (
                        scoped_graph_failure(
                            &node,
                            "connection/query timed out after 8 seconds".to_owned(),
                        ),
                        true,
                    ),
                }
            }
            _ => return graph_failure("graph configuration state is inconsistent".to_owned()),
        };
        self.record(&event, access_failure);
        event
    }

    fn record(&mut self, event: &WorkerEvent, access_failure: bool) {
        match event {
            WorkerEvent::Graph {
                error: Some(error), ..
            } => {
                self.state = Err(GraphFailure {
                    error: error.clone(),
                    access_failure,
                });
            }
            WorkerEvent::Graph { error: None, .. } => {
                if let Ok(session) = &mut self.state {
                    session.access_error = None;
                }
            }
            _ => {}
        }
    }
}

pub(super) const POSTGRES_MAX_DEPTH: u8 = 3;
pub(super) const POSTGRES_MAX_NODES: usize = 500;
pub(super) const POSTGRES_MAX_EDGES: usize = 2_000;
const POSTGRES_MAX_EDGE_SCAN_FACTOR: usize = 2;

async fn postgres_neighborhood(
    database: &Database,
    root: &GraphNode,
    limits: GraphLimits,
    wiring: bool,
) -> Result<Graph, String> {
    if limits.depth == 0
        || limits.depth > POSTGRES_MAX_DEPTH
        || limits.nodes == 0
        || limits.nodes > POSTGRES_MAX_NODES
        || limits.edges == 0
        || limits.edges > POSTGRES_MAX_EDGES
    {
        return Err("invalid PostgreSQL graph limits".to_owned());
    }
    root.resource_key().map_err(|error| error.to_string())?;
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| format!("PostgreSQL graph snapshot failed · {error}"))?;
    let result = async {
        let endpoint_limit = limits.edges.saturating_mul(POSTGRES_MAX_EDGE_SCAN_FACTOR);
        let (outgoing, outgoing_more) = snapshot
            .outgoing_edges_bounded(root, endpoint_limit)
            .await
            .map_err(|error| format!("PostgreSQL graph edge read failed · {error}"))?;
        let (incoming, incoming_more) = snapshot
            .incoming_edges_bounded(root, endpoint_limit)
            .await
            .map_err(|error| format!("PostgreSQL graph edge read failed · {error}"))?;
        let mut candidates = outgoing;
        candidates.extend(incoming);
        let (selected, truncated) = select_incident_edges(
            candidates,
            root,
            limits.nodes,
            limits.edges,
            outgoing_more || incoming_more,
        )?;
        let mut graph = graph_from_edges(root, selected)?;
        graph.truncated = truncated;
        graph.postgres_fallback = true;
        if wiring {
            // The wiring pass only adds edges. If it fails, the neighbourhood stays
            // as loaded and is marked truncated, so the user sees it is incomplete.
            let cut = wire_neighbours(&mut snapshot, &mut graph)
                .await
                .unwrap_or(true);
            graph.truncated |= cut;
        }
        super::queries::enrich_graph(&mut snapshot, &mut graph)
            .await
            .map_err(|error| format!("PostgreSQL graph detail read failed · {error}"))?;
        Ok::<_, String>(graph)
    }
    .await;
    let finish = snapshot.finish().await;
    let graph = result?;
    finish.map_err(|error| format!("PostgreSQL graph snapshot finish failed · {error}"))?;
    Ok(graph)
}

/// Most `edge_frontier` calls one expansion makes to wire its neighbours together.
const WIRING_CALLS: usize = 20;
/// Outgoing edges read per node by one wiring call.
const WIRING_EDGE_LIMIT: usize = 100;

/// Adds the edges between nodes the neighbourhood already holds: each node's
/// outgoing edges are read in batches of `FRONTIER_BATCH`, at most `WIRING_CALLS`
/// batches, and only edges whose both ends are in `graph` are kept. Returns whether
/// the read was cut short by the bound or by a node's edge page.
async fn wire_neighbours(
    snapshot: &mut cmdb_view::DatabaseSnapshot,
    graph: &mut Graph,
) -> Result<bool, String> {
    let nodes: Vec<GraphNode> = graph
        .nodes
        .iter()
        .map(|row| GraphNode {
            account: row.account.clone(),
            region: row.region.clone(),
            kind: row.kind.clone(),
            id: row.id.clone(),
        })
        .collect();
    let (batches, cut_short) = wiring_batches(&nodes);
    let mut pages = Vec::new();
    for batch in batches {
        let page = snapshot
            .edge_frontier(batch, WIRING_EDGE_LIMIT, EdgeDirection::Outgoing)
            .await
            .map_err(|error| format!("PostgreSQL graph wiring read failed · {error}"))?;
        pages.extend(page);
    }
    let keys: HashSet<String> = graph.nodes.iter().map(|row| row.key.clone()).collect();
    let (edges, page_cut) = wired_edges(&pages, &keys, &graph.edges)?;
    graph.edges.extend(edges);
    Ok(cut_short || page_cut)
}

/// The batches of nodes one wiring pass asks about, and whether some nodes were left out.
fn wiring_batches(nodes: &[GraphNode]) -> (Vec<&[GraphNode]>, bool) {
    let mut batches: Vec<&[GraphNode]> = nodes.chunks(FRONTIER_BATCH).collect();
    let cut_short = batches.len() > WIRING_CALLS;
    batches.truncate(WIRING_CALLS);
    (batches, cut_short)
}

/// Keeps the pages' edges whose both ends are in `keys` and that `known` does not
/// already hold. Returns the kept edges and whether any page was cut short.
fn wired_edges(
    pages: &[(Vec<GraphEdge>, bool)],
    keys: &HashSet<String>,
    known: &[crate::data::Edge],
) -> Result<(Vec<crate::data::Edge>, bool), String> {
    let mut seen: HashSet<(String, String, String)> = known
        .iter()
        .map(|edge| (edge.from.clone(), edge.to.clone(), edge.label.clone()))
        .collect();
    let mut edges = Vec::new();
    let mut cut = false;
    for (page, more) in pages {
        cut |= *more;
        for edge in page {
            let from = projection::graph_node_key(&edge.from)?;
            let to = projection::graph_node_key(&edge.to)?;
            if !keys.contains(&from) || !keys.contains(&to) {
                continue;
            }
            if !seen.insert((from.clone(), to.clone(), edge.relation.clone())) {
                continue;
            }
            edges.push(crate::data::Edge {
                from,
                to,
                label: edge.relation.clone(),
                provenance: edge.provenance.clone(),
            });
        }
    }
    Ok((edges, cut))
}

fn select_incident_edges(
    mut candidates: Vec<GraphEdge>,
    root: &GraphNode,
    node_limit: usize,
    edge_limit: usize,
    mut truncated: bool,
) -> Result<(Vec<GraphEdge>, bool), String> {
    candidates.sort_by(|a, b| {
        (
            &a.from.account,
            &a.from.region,
            &a.from.kind,
            &a.from.id,
            &a.to.account,
            &a.to.region,
            &a.to.kind,
            &a.to.id,
            &a.relation,
            &a.provenance,
        )
            .cmp(&(
                &b.from.account,
                &b.from.region,
                &b.from.kind,
                &b.from.id,
                &b.to.account,
                &b.to.region,
                &b.to.kind,
                &b.to.id,
                &b.relation,
                &b.provenance,
            ))
    });
    let candidate_count = candidates.len();
    let mut candidates = candidates.into_iter().enumerate().peekable();
    let mut known_nodes = HashSet::from([projection::graph_node_key(root)?]);
    let mut edges = Vec::new();

    while let Some((candidate_index, edge)) = candidates.next() {
        while candidates.next_if(|(_, next)| next == &edge).is_some() {}
        let neighbor = if &edge.from == root {
            &edge.to
        } else if &edge.to == root {
            &edge.from
        } else {
            return Err("PostgreSQL returned a non-incident graph edge".to_owned());
        };
        let neighbor_key = projection::graph_node_key(neighbor)?;
        if !known_nodes.contains(&neighbor_key) && known_nodes.len() >= node_limit {
            truncated = true;
            continue;
        }
        known_nodes.insert(neighbor_key);
        edges.push(edge);
        if edges.len() >= edge_limit {
            truncated |= candidate_index.saturating_add(1) < candidate_count;
            break;
        }
    }

    Ok((edges, truncated))
}

fn graph_access_failure(error: &cmdb_view::ViewError) -> bool {
    match error {
        cmdb_view::ViewError::GraphTimeout
        | cmdb_view::ViewError::GraphName
        | cmdb_view::ViewError::Backend(
            cmdb_view::GraphError::Transport(_)
            | cmdb_view::GraphError::Timeout
            | cmdb_view::GraphError::GraphName,
        ) => true,
        cmdb_view::ViewError::Backend(cmdb_view::GraphError::Command(message)) => {
            message.contains("NOAUTH") || message.contains("WRONGPASS")
        }
        _ => false,
    }
}

fn classify_graph_error(error: cmdb_view::ViewError) -> String {
    match error {
        cmdb_view::ViewError::Backend(cmdb_view::GraphError::Transport(message)) => {
            let detail = match message.strip_prefix("connection refused: ") {
                Some(message) => message,
                None => message.as_str(),
            };
            format!("connection/query unavailable · {detail}")
        }
        cmdb_view::ViewError::Backend(source) => format!("connection/query unavailable · {source}"),
        cmdb_view::ViewError::GraphTimeout => "connection/query timed out".to_owned(),
        cmdb_view::ViewError::GraphName => "invalid graph configuration · graph name".to_owned(),
        cmdb_view::ViewError::GraphResponse => "invalid graph response".to_owned(),
        other => format!("graph query rejected · {other}"),
    }
}

fn neighborhood_event(
    node: &GraphNode,
    neighborhood: cmdb_view::GraphNeighborhood,
    tags: cmdb_view::TagAffiliations,
) -> WorkerEvent {
    let result = graph_from_edges(node, neighborhood.edges).map(|mut graph| {
        graph.truncated = neighborhood.truncated;
        graph.tag_affiliations = tags.affiliations;
        graph.tags_truncated = tags.truncated;
        graph
    });
    match result {
        Ok(graph) => WorkerEvent::Graph { graph, error: None },
        Err(error) => scoped_graph_failure(node, format!("invalid graph identity · {error}")),
    }
}

fn scoped_graph_failure(node: &GraphNode, error: String) -> WorkerEvent {
    match projection::graph_node_key(node) {
        Ok(root) => WorkerEvent::Graph {
            graph: Graph {
                tag_root: Some(root),
                ..Graph::default()
            },
            error: Some(error),
        },
        Err(error) => graph_failure(format!("invalid graph identity · {error}")),
    }
}

pub(super) fn graph_failure(error: String) -> WorkerEvent {
    WorkerEvent::Graph {
        graph: Graph::default(),
        error: Some(error),
    }
}

pub(super) fn database_error(error: String) -> WorkerEvent {
    WorkerEvent::Snapshot {
        counts: Counts::default(),
        rows: Vec::new(),
        total: 0,
        has_more: false,
        error: Some(error),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::tests::isolation::supervised_async;
    use crate::worker::tests::real::fixtures::TestResult;

    fn configured_access() -> GraphAccess {
        GraphAccess::new(
            Some("redis://127.0.0.1:6379".to_owned()),
            Some("inventory".to_owned()),
            DEFAULT_GRAPH_LIMITS,
        )
    }

    #[test]
    fn selection_sorts_and_deduplicates_before_applying_node_and_edge_limits() -> Result<(), String>
    {
        let root = GraphNode {
            account: "111111111111".into(),
            region: "us-east-1".into(),
            kind: "AWS::EC2::VPC".into(),
            id: "root".into(),
        };
        let neighbor = GraphNode {
            id: "neighbor".into(),
            ..root.clone()
        };
        let forward = GraphEdge {
            from: root.clone(),
            to: neighbor.clone(),
            relation: "uses".into(),
            provenance: "model".into(),
        };
        let reverse = GraphEdge {
            from: neighbor,
            to: root.clone(),
            relation: "uses".into(),
            provenance: "model".into(),
        };
        let candidates = vec![
            forward.clone(),
            forward.clone(),
            reverse.clone(),
            reverse.clone(),
        ];
        let (selected, truncated) = select_incident_edges(candidates, &root, 2, 3, false)?;
        assert_eq!(selected, [reverse.clone(), forward.clone()]);
        assert!(!truncated);

        // The edge cap retains the original candidate index, so duplicate raw
        // rows after the selected edge still report that the scan was cut short.
        let (selected, truncated) = select_incident_edges(
            vec![forward.clone(), forward.clone(), forward.clone()],
            &root,
            2,
            1,
            false,
        )?;
        assert_eq!(selected, [forward.clone()]);
        assert!(truncated);

        let (selected, truncated) = select_incident_edges(vec![forward], &root, 1, 2, false)?;
        assert!(selected.is_empty());
        assert!(truncated);
        Ok(())
    }

    #[tokio::test]
    async fn given_no_selected_node_when_refreshing_then_unchecked_connection_is_not_success() {
        let mut access = GraphAccess::new(
            Some("redis://127.0.0.1:6379".to_owned()),
            Some("inventory".to_owned()),
            DEFAULT_GRAPH_LIMITS,
        );
        assert!(
            matches!(access.refresh().await, WorkerEvent::GraphStatus { error: Some(error) } if error == "connection not yet checked")
        );
    }

    #[test]
    fn given_graph_timeout_when_classified_then_timeout_is_distinct_from_invalid_data() {
        assert_eq!(
            classify_graph_error(cmdb_view::ViewError::GraphTimeout),
            "connection/query timed out"
        );
        assert_eq!(
            classify_graph_error(cmdb_view::ViewError::GraphResponse),
            "invalid graph response"
        );
    }

    #[test]
    fn given_graph_access_failure_when_recorded_then_status_reports_the_failure() {
        use cmdb_view::{GraphError, ViewError};

        for error in [
            ViewError::GraphTimeout,
            ViewError::GraphName,
            ViewError::Backend(GraphError::Timeout),
            ViewError::Backend(GraphError::GraphName),
            ViewError::Backend(GraphError::Transport("connection reset".to_owned())),
            ViewError::Backend(GraphError::Command(
                "NOAUTH Authentication required".to_owned(),
            )),
            ViewError::Backend(GraphError::Command(
                "WRONGPASS invalid credentials".to_owned(),
            )),
        ] {
            let mut access = configured_access();
            let access_failure = graph_access_failure(&error);
            let message = classify_graph_error(error);
            access.record(&graph_failure(message.clone()), access_failure);
            assert!(matches!(
                access.status(),
                WorkerEvent::GraphStatus { error: Some(error) } if error == message
            ));
        }
    }

    #[test]
    fn given_graph_query_rejection_when_recorded_then_access_status_stays_available() {
        use cmdb_view::{GraphError, ViewError};

        for error in [
            ViewError::GraphResponse,
            ViewError::GraphLimits,
            ViewError::Backend(GraphError::Command("invalid query syntax".to_owned())),
        ] {
            let mut access = configured_access();
            let access_failure = graph_access_failure(&error);
            let event = graph_failure(classify_graph_error(error));
            access.record(&event, access_failure);
            assert!(matches!(event, WorkerEvent::Graph { error: Some(_), .. }));
            assert!(matches!(
                access.status(),
                WorkerEvent::GraphStatus { error: None }
            ));
        }
    }

    #[test]
    fn given_graph_access_failure_when_reconnected_then_success_clears_the_status() {
        let mut access = configured_access();
        let error = cmdb_view::ViewError::GraphTimeout;
        let access_failure = graph_access_failure(&error);
        let message = classify_graph_error(error);
        access.record(&graph_failure(message.clone()), access_failure);
        access.reconnect();
        assert!(matches!(
            access.status(),
            WorkerEvent::GraphStatus { error: Some(error) } if error == message
        ));
        access.record(
            &WorkerEvent::Graph {
                graph: Graph::default(),
                error: None,
            },
            false,
        );
        assert!(matches!(
            access.status(),
            WorkerEvent::GraphStatus { error: None }
        ));
    }

    fn node(id: &str) -> GraphNode {
        GraphNode {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            kind: "AWS::Example::Thing".to_owned(),
            id: id.to_owned(),
        }
    }

    fn root_key(node: &GraphNode) -> String {
        projection::graph_node_key(node).unwrap_or_default()
    }

    #[test]
    fn given_an_unreachable_graph_when_expanding_then_the_failure_is_scoped_to_the_node()
    -> TestResult {
        supervised_async(|| async {
            let mut access = GraphAccess::new(
                Some("redis://127.0.0.1:1".to_owned()),
                Some("inventory".to_owned()),
                DEFAULT_GRAPH_LIMITS,
            );
            let root = node("root");
            let event = access.expand(root.clone()).await;
            let WorkerEvent::Graph { graph, error } = event else {
                assert!(false, "expected a graph event, got {event:?}");
                return Ok::<_, Box<dyn std::error::Error>>(());
            };
            assert_eq!(graph.tag_root, Some(root_key(&root)));
            assert!(graph.nodes.is_empty());
            assert!(
                error
                    .as_deref()
                    .is_some_and(|message| message.starts_with("connection/query unavailable"))
            );
            assert!(matches!(
                access.status(),
                WorkerEvent::GraphStatus { error: Some(_) }
            ));
            Ok::<_, Box<dyn std::error::Error>>(())
        })?;
        Ok(())
    }
    #[test]
    fn given_a_successful_query_when_recorded_then_the_previous_access_failure_is_cleared() {
        let mut access = configured_access();
        access.state = Err(GraphFailure {
            error: "connection/query timed out".to_owned(),
            access_failure: true,
        });
        access.reconnect();
        let event = WorkerEvent::Graph {
            graph: Graph::default(),
            error: None,
        };
        access.record(&event, false);
        assert!(matches!(
            access.status(),
            WorkerEvent::GraphStatus { error: None }
        ));
    }

    #[test]
    fn given_an_empty_node_id_when_expanding_without_a_database_then_the_failure_is_not_scoped()
    -> TestResult {
        supervised_async(|| async {
            let mut access = GraphAccess::new(None, None, DEFAULT_GRAPH_LIMITS);
            let event = access.expand(node("")).await;
            let _ = &event;
            let WorkerEvent::Graph { graph, error } = &event else {
                assert!(false, "expected a graph event, got {event:?}");
                return Ok::<_, Box<dyn std::error::Error>>(());
            };
            assert_eq!(*graph, Graph::default());
            assert!(
                error
                    .as_deref()
                    .is_some_and(|message| message.starts_with("invalid graph identity · "))
            );
            Ok(())
        })?;
        Ok(())
    }
    #[test]
    fn given_partial_configuration_when_creating_access_then_only_both_options_configure_a_graph() {
        let only_url = GraphAccess::new(
            Some("redis://127.0.0.1:1".to_owned()),
            None,
            DEFAULT_GRAPH_LIMITS,
        );
        let only_url_status = only_url.status();
        assert!(matches!(
            only_url_status,
            WorkerEvent::GraphStatus { error: Some(error) } if error == "configure both --graph-url and --graph-name"
        ));
        let only_name = GraphAccess::new(None, Some("inventory".to_owned()), DEFAULT_GRAPH_LIMITS);
        assert!(matches!(
            only_name.status(),
            WorkerEvent::GraphStatus { error: Some(error) } if error == "configure both --graph-url and --graph-name"
        ));
    }

    #[test]
    fn given_no_database_when_expanding_then_the_postgres_fallback_reports_its_requirement()
    -> TestResult {
        supervised_async(|| async {
            let mut access = GraphAccess::new(None, None, DEFAULT_GRAPH_LIMITS);
            let root = node("root");
            let event = access.expand(root.clone()).await;
            let WorkerEvent::Graph { graph, error } = event else {
                assert!(false, "expected a graph event, got {event:?}");
                return Ok::<_, Box<dyn std::error::Error>>(());
            };
            assert_eq!(graph.tag_root, Some(root_key(&root)));
            assert_eq!(
                error,
                Some("PostgreSQL graph fallback requires an inventory database".to_owned())
            );
            Ok::<_, Box<dyn std::error::Error>>(())
        })?;
        Ok(())
    }
    #[test]
    fn given_malformed_nodes_when_building_a_failure_then_it_is_not_scoped() {
        let mut broken = node("x");
        broken.account = "not-an-account".to_owned();
        let event = scoped_graph_failure(&broken, "boom".to_owned());
        let WorkerEvent::Graph { graph, error } = &event else {
            return assert!(false, "expected a graph event, got {event:?}");
        };
        assert_eq!(*graph, Graph::default());
        assert!(
            error
                .as_deref()
                .is_some_and(|message| message.starts_with("invalid graph identity · "))
        );
    }

    #[test]
    fn given_valid_nodes_when_building_an_event_then_it_is_scoped_to_the_node_and_keeps_truncation()
    {
        let root = node("root");
        let peer = node("peer");
        let neighborhood = cmdb_view::GraphNeighborhood {
            edges: vec![inventory_read::model::GraphEdge {
                from: root.clone(),
                to: peer.clone(),
                relation: "uses".to_owned(),
                provenance: "reviewed-rule".to_owned(),
            }],
            truncated: true,
        };
        let tags = cmdb_view::TagAffiliations {
            affiliations: vec![],
            truncated: false,
        };
        let event = neighborhood_event(&root, neighborhood, tags);
        let WorkerEvent::Graph { graph, error } = event else {
            return assert!(false, "expected a graph event, got {event:?}");
        };
        assert_eq!(error, None);
        assert!(graph.truncated);
        assert!(!graph.postgres_fallback);
        assert_eq!(graph.nodes.len(), 2);
        assert_eq!(graph.tag_root, Some(root_key(&root)));
        let edge = graph.edges.first().cloned().unwrap_or(crate::data::Edge {
            from: String::new(),
            to: String::new(),
            label: String::new(),
            provenance: String::new(),
        });
        assert_eq!(
            (edge.from, edge.to, edge.label, edge.provenance),
            (
                root_key(&root),
                root_key(&peer),
                "uses".to_owned(),
                "reviewed-rule".to_owned()
            )
        );
    }

    #[test]
    fn given_an_edge_with_a_malformed_endpoint_when_building_an_event_then_it_fails_instead_of_dropping_it()
     {
        let mut broken = node("peer");
        broken.id = String::new();
        let neighborhood = cmdb_view::GraphNeighborhood {
            edges: vec![inventory_read::model::GraphEdge {
                from: node("root"),
                to: broken,
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            }],
            truncated: false,
        };
        let event = neighborhood_event(
            &node("root"),
            neighborhood,
            cmdb_view::TagAffiliations {
                affiliations: vec![],
                truncated: false,
            },
        );
        let WorkerEvent::Graph { graph, error } = event else {
            return assert!(false, "expected a graph event, got {event:?}");
        };
        assert_eq!(graph.tag_root, Some(root_key(&node("root"))));
        assert!(
            error
                .as_deref()
                .is_some_and(|message| message.starts_with("invalid graph identity · "))
        );
    }

    #[test]
    fn given_a_configured_graph_without_a_connection_when_expanding_then_the_state_is_named_inconsistent()
    -> TestResult {
        supervised_async(|| async {
            let mut access = configured_access();
            access.state = Ok(GraphSession {
                connection: None,
                access_error: None,
            });
            let root = node("root");
            let event = access.expand(root).await;
            let WorkerEvent::Graph { graph, error } = event else {
                assert!(false, "expected a graph event, got unexpected status");
                return Ok::<_, Box<dyn std::error::Error>>(());
            };
            assert_eq!(graph, Graph::default());
            assert_eq!(
                error,
                Some("graph configuration state is inconsistent".to_owned())
            );
            Ok(())
        })?;
        Ok(())
    }
    #[test]
    fn given_a_selected_node_when_refreshing_then_the_last_expansion_is_repeated() -> TestResult {
        supervised_async(|| async {
            let mut access = GraphAccess::new(None, None, DEFAULT_GRAPH_LIMITS);
            let root = node("root");
            access.expand(root.clone()).await;
            let event = access.refresh().await;
            let WorkerEvent::Graph { graph, error } = event else {
                assert!(
                    false,
                    "expected the last expansion to be repeated, got {event:?}"
                );
                return Ok::<_, Box<dyn std::error::Error>>(());
            };
            assert_eq!(graph.tag_root, Some(root_key(&root)));
            assert_eq!(
                error,
                Some("PostgreSQL graph fallback requires an inventory database".to_owned())
            );
            Ok::<_, Box<dyn std::error::Error>>(())
        })?;
        Ok(())
    }
    #[test]
    fn given_transport_errors_when_classified_then_the_refusal_prefix_is_removed() {
        let message = classify_graph_error(cmdb_view::ViewError::Backend(
            cmdb_view::GraphError::Transport("connection refused: redis://127.0.0.1:1".to_owned()),
        ));
        assert_eq!(
            message,
            "connection/query unavailable · redis://127.0.0.1:1"
        );
        assert_eq!(
            classify_graph_error(cmdb_view::ViewError::Backend(
                cmdb_view::GraphError::GraphName
            )),
            "connection/query unavailable · graph name is invalid"
        );
    }
}

#[cfg(test)]
mod wiring_tests {
    use super::*;

    fn node(id: &str) -> GraphNode {
        GraphNode {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            kind: "AWS::Example::Thing".to_owned(),
            id: id.to_owned(),
        }
    }

    fn edge(from: &str, to: &str, relation: &str) -> GraphEdge {
        GraphEdge {
            from: node(from),
            to: node(to),
            relation: relation.to_owned(),
            provenance: "model".to_owned(),
        }
    }

    fn key(id: &str) -> String {
        projection::graph_node_key(&node(id)).unwrap_or_default()
    }

    #[test]
    fn given_three_hundred_forty_nodes_when_batched_then_twenty_calls_of_sixteen_and_a_cut() {
        let nodes: Vec<GraphNode> = (0..340).map(|index| node(&format!("n{index}"))).collect();

        let (batches, cut_short) = wiring_batches(&nodes);

        assert_eq!(batches.len(), WIRING_CALLS);
        assert!(batches.iter().all(|batch| batch.len() == FRONTIER_BATCH));
        assert!(cut_short);
    }

    #[test]
    fn given_a_small_neighbourhood_when_batched_then_one_call_and_no_cut() {
        let nodes: Vec<GraphNode> = (0..5).map(|index| node(&format!("n{index}"))).collect();

        let (batches, cut_short) = wiring_batches(&nodes);

        assert_eq!(batches.len(), 1);
        assert_eq!(batches.first().map(|batch| batch.len()), Some(5));
        assert!(!cut_short);
    }

    #[test]
    fn given_edges_inside_and_outside_the_graph_when_wired_then_only_inside_new_edges_are_kept()
    -> Result<(), String> {
        let keys: HashSet<String> = [key("a"), key("b")].into_iter().collect();
        let pages = vec![(
            vec![
                edge("a", "b", "uses"),
                edge("a", "c", "uses"),
                edge("b", "a", "backs up"),
            ],
            false,
        )];
        let known = vec![crate::data::Edge {
            from: key("a"),
            to: key("b"),
            label: "uses".to_owned(),
            provenance: "model".to_owned(),
        }];

        let (edges, cut) = wired_edges(&pages, &keys, &known)?;

        assert!(!cut);
        assert_eq!(edges.len(), 1);
        assert_eq!(
            edges.first().map(|edge| edge.label.as_str()),
            Some("backs up")
        );
        assert_eq!(
            edges.first().map(|edge| edge.from.as_str()),
            Some(key("b").as_str())
        );
        Ok(())
    }

    #[test]
    fn given_a_page_cut_short_when_wired_then_the_cut_is_reported() -> Result<(), String> {
        let keys: HashSet<String> = [key("a"), key("b")].into_iter().collect();
        let pages = vec![(vec![edge("a", "b", "uses")], true)];

        let (edges, cut) = wired_edges(&pages, &keys, &[])?;

        assert_eq!(edges.len(), 1);
        assert!(cut);
        Ok(())
    }
}
