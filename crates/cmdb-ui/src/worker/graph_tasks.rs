use super::*;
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
            return self.expand_inner(Some(database), node).await;
        }
        self.status()
    }

    #[cfg(test)]
    pub async fn expand(&mut self, node: GraphNode) -> WorkerEvent {
        self.expand_inner(None, node).await
    }

    pub(super) async fn expand_with_database(
        &mut self,
        database: &Database,
        node: GraphNode,
    ) -> WorkerEvent {
        self.expand_inner(Some(database), node).await
    }

    async fn expand_inner(&mut self, database: Option<&Database>, node: GraphNode) -> WorkerEvent {
        if self.state.is_err() {
            self.reconnect();
        }
        self.last_node = Some(node.clone());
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
                    postgres_neighborhood(database, &node, self.limits),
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

const POSTGRES_MAX_DEPTH: u8 = 3;
const POSTGRES_MAX_NODES: usize = 500;
const POSTGRES_MAX_EDGES: usize = 2_000;
const POSTGRES_MAX_EDGE_SCAN_FACTOR: usize = 2;

async fn postgres_neighborhood(
    database: &Database,
    root: &GraphNode,
    limits: GraphLimits,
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
        let mut edges = Vec::new();
        let mut known_nodes = HashSet::from([projection::graph_node_key(root)?]);
        // Fetch bounded endpoint prefixes instead of counting and sorting the complete
        // incident degree. The first `limits.edges` rows of the merged union are always
        // contained in the first `limits.edges` rows of each endpoint.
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
        let mut seen_edges = HashSet::new();
        let mut truncated = outgoing_more || incoming_more;
        let candidate_count = candidates.len();
        for (candidate_index, edge) in candidates.into_iter().enumerate() {
            let identity = (
                edge.from.account.clone(),
                edge.from.region.clone(),
                edge.from.kind.clone(),
                edge.from.id.clone(),
                edge.to.account.clone(),
                edge.to.region.clone(),
                edge.to.kind.clone(),
                edge.to.id.clone(),
                edge.relation.clone(),
                edge.provenance.clone(),
            );
            if !seen_edges.insert(identity) {
                continue;
            }
            let neighbor = if edge.from == *root {
                edge.to.clone()
            } else if edge.to == *root {
                edge.from.clone()
            } else {
                return Err("PostgreSQL returned a non-incident graph edge".to_owned());
            };
            let neighbor_key = projection::graph_node_key(&neighbor)?;
            if !known_nodes.contains(&neighbor_key) && known_nodes.len() >= limits.nodes {
                truncated = true;
                continue;
            }
            known_nodes.insert(neighbor_key);
            edges.push(edge);
            if edges.len() >= limits.edges {
                truncated |= outgoing_more
                    || incoming_more
                    || candidate_index.saturating_add(1) < candidate_count;
                break;
            }
        }

        let mut graph = graph_from_edges(root, edges)?;
        graph.truncated = truncated;
        graph.postgres_fallback = true;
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

    fn configured_access() -> GraphAccess {
        GraphAccess::new(
            Some("redis://127.0.0.1:6379".to_owned()),
            Some("inventory".to_owned()),
            DEFAULT_GRAPH_LIMITS,
        )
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
}
