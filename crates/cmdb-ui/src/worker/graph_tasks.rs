#[cfg(test)]
use super::DEFAULT_GRAPH_LIMITS;
use super::{
    Counts, Database, Duration, Graph, GraphConnection, GraphLimits, GraphNode, TAG_LIMIT,
    WorkerEvent, graph_from_edges, projection,
};
use crate::data::GroupTotal;
use inventory_read::model::{EdgeDirection, FRONTIER_BATCH, GraphEdge};
use std::collections::{BTreeMap, HashSet};

enum GraphConfig {
    Postgres,
    Unavailable(String),
    Configured { url: String, name: String },
}

pub(super) struct GraphAccess {
    config: GraphConfig,
    state: Result<GraphSession, GraphFailure>,
    last_node: Option<GraphNode>,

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
            (Some(present_url), Some(present_name)) => GraphConfig::Configured {
                url: present_url,
                name: present_name,
            },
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
                let Some(present_database) = database else {
                    return scoped_graph_failure(
                        &node,
                        "PostgreSQL graph fallback requires an inventory database".to_owned(),
                    );
                };
                let result = tokio::time::timeout(
                    Duration::from_secs(8),
                    postgres_neighborhood(present_database, &node, &self.limits, wiring),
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
            WorkerEvent::GraphStatus { .. }
            | WorkerEvent::Snapshot { .. }
            | WorkerEvent::PortableRejected { .. }
            | WorkerEvent::PageMore { .. }
            | WorkerEvent::ExploreAnswer { .. }
            | WorkerEvent::HarnessGraph { .. }
            | WorkerEvent::Estate { .. }
            | WorkerEvent::Ontology { .. }
            | WorkerEvent::Waste { .. }
            | WorkerEvent::LibraryQuestion { .. } => {}
        }
    }
}

pub(super) const POSTGRES_MAX_DEPTH: u8 = 3;
pub(super) const POSTGRES_MAX_NODES: usize = 500;
pub(super) const POSTGRES_MAX_EDGES: usize = 2_000;

async fn postgres_neighborhood(
    database: &Database,
    root: &GraphNode,
    limits: &GraphLimits,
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
        let (outgoing, outgoing_more) = snapshot
            .outgoing_edges_bounded(root, GROUP_READ_LIMIT)
            .await
            .map_err(|error| format!("PostgreSQL graph edge read failed · {error}"))?;
        let (incoming, incoming_more) = snapshot
            .incoming_edges_bounded(root, GROUP_READ_LIMIT)
            .await
            .map_err(|error| format!("PostgreSQL graph edge read failed · {error}"))?;
        let mut candidates = outgoing;
        candidates.extend(incoming);
        let (selected, totals, truncated) = select_grouped(
            candidates,
            root,
            limits.nodes,
            limits.edges,
            outgoing_more || incoming_more,
        )?;
        let mut graph = graph_from_edges(root, selected)?;
        graph.truncated = truncated;
        graph.group_totals = totals;
        graph.group_totals_partial = outgoing_more || incoming_more;
        graph.postgres_fallback = true;
        super::queries::enrich_graph(&mut snapshot, &mut graph)
            .await
            .map_err(|error| format!("PostgreSQL graph detail read failed · {error}"))?;
        Ok::<_, String>(graph)
    }
    .await;
    let finish = snapshot.finish().await;
    let mut graph = result?;
    finish.map_err(|error| format!("PostgreSQL graph snapshot finish failed · {error}"))?;
    if wiring {
        graph.truncated |= wire_in_own_snapshot(database, &mut graph).await;
    }
    Ok(graph)
}

async fn wire_in_own_snapshot(database: &Database, graph: &mut Graph) -> bool {
    let Ok(mut snapshot) = database.snapshot().await else {
        return true;
    };
    let cut = wire_neighbours(&mut snapshot, graph).await.unwrap_or(true);
    snapshot.finish().await.ok();
    cut
}

const WIRING_CALLS: usize = 20;

const WIRING_EDGE_LIMIT: usize = 100;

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

fn wiring_batches(nodes: &[GraphNode]) -> (Vec<&[GraphNode]>, bool) {
    let mut batches: Vec<&[GraphNode]> = nodes.chunks(FRONTIER_BATCH).collect();
    let cut_short = batches.len() > WIRING_CALLS;
    batches.truncate(WIRING_CALLS);
    (batches, cut_short)
}

fn wired_edges(
    pages: &[(Vec<GraphEdge>, bool)],
    keys: &HashSet<String>,
    known: &[crate::data::Edge],
) -> Result<(Vec<crate::data::Edge>, bool), String> {
    let mut seen: HashSet<(String, String, String, String)> = known
        .iter()
        .map(|edge| {
            (
                edge.from.clone(),
                edge.to.clone(),
                edge.label.clone(),
                edge.provenance.clone(),
            )
        })
        .collect();
    let cut = pages.iter().fold(false, |cut, (_, more)| cut | *more);
    let mut edges = Vec::new();
    for edge in pages.iter().flat_map(|(page, _)| page.iter()) {
        if let Some(converted) = wire_edge(edge, keys, &mut seen)? {
            edges.push(converted);
        }
    }
    Ok((edges, cut))
}

fn wire_edge(
    edge: &GraphEdge,
    keys: &HashSet<String>,
    seen: &mut HashSet<(String, String, String, String)>,
) -> Result<Option<crate::data::Edge>, String> {
    let from = projection::graph_node_key(&edge.from)?;
    let to = projection::graph_node_key(&edge.to)?;
    if !keys.contains(&from) || !keys.contains(&to) {
        return Ok(None);
    }
    if !seen.insert((
        from.clone(),
        to.clone(),
        edge.relation.clone(),
        edge.provenance.clone(),
    )) {
        return Ok(None);
    }
    Ok(Some(crate::data::Edge {
        from,
        to,
        label: edge.relation.clone(),
        provenance: edge.provenance.clone(),
    }))
}

const GROUP_LIMIT: usize = 200;

pub(super) const GROUP_SAMPLE: usize = 24;

const GROUP_READ_LIMIT: usize = 4_000;

type GroupMembers = (GroupKey, BTreeMap<String, GraphEdge>);

type Sampled = (String, GraphEdge);

type GroupKey = (String, bool, String);

fn select_grouped(
    candidates: Vec<GraphEdge>,
    root: &GraphNode,
    node_limit: usize,
    edge_limit: usize,
    mut truncated: bool,
) -> Result<(Vec<GraphEdge>, Vec<GroupTotal>, bool), String> {
    let root_key = projection::graph_node_key(root)?;
    let mut groups: BTreeMap<GroupKey, BTreeMap<String, GraphEdge>> = BTreeMap::new();
    for edge in candidates {
        let (neighbor, outgoing) = incident_neighbor(&edge, root)?;
        let kind = neighbor.kind.clone();
        let neighbor_key = projection::graph_node_key(neighbor)?;
        if neighbor_key == root_key {
            continue;
        }
        groups
            .entry((edge.relation.clone(), outgoing, kind))
            .or_default()
            .entry(neighbor_key)
            .or_insert(edge);
    }
    if groups.len() > GROUP_LIMIT {
        truncated = true;
    }
    let kept: Vec<GroupMembers> = groups.into_iter().take(GROUP_LIMIT).collect();
    let totals = kept
        .iter()
        .map(|((relation, outgoing, kind), members)| GroupTotal {
            relation: relation.clone(),
            outgoing: *outgoing,
            kind: kind.clone(),
            total: members.len(),
        })
        .collect();
    let samples: Vec<Vec<Sampled>> = kept
        .into_iter()
        .map(|(_, members)| members.into_iter().take(GROUP_SAMPLE).collect())
        .collect();

    let (edges, truncated) = sample_by_rank(&samples, root_key, node_limit, edge_limit, truncated);
    Ok((edges, totals, truncated))
}

fn incident_neighbor<'a>(
    edge: &'a GraphEdge,
    root: &GraphNode,
) -> Result<(&'a GraphNode, bool), String> {
    if &edge.from == root {
        return Ok((&edge.to, true));
    }
    if &edge.to == root {
        return Ok((&edge.from, false));
    }
    Err("PostgreSQL returned a non-incident graph edge".to_owned())
}

struct RankSampling {
    known: HashSet<String>,
    edges: Vec<GraphEdge>,
    node_limit: usize,
    edge_limit: usize,
}

impl RankSampling {
    fn new(root_key: String, node_limit: usize, edge_limit: usize) -> Self {
        Self {
            known: HashSet::from([root_key]),
            edges: Vec::new(),
            node_limit,
            edge_limit,
        }
    }

    fn take_rank(&mut self, samples: &[Vec<Sampled>], rank: usize) -> bool {
        for sample in samples {
            let Some((neighbor_key, edge)) = sample.get(rank) else {
                continue;
            };
            if !self.accept(neighbor_key) {
                return false;
            }
            self.edges.push(edge.clone());
        }
        true
    }

    fn accept(&mut self, neighbor_key: &str) -> bool {
        let fresh = !self.known.contains(neighbor_key);
        if fresh && self.known.len() >= self.node_limit {
            return false;
        }
        if self.edges.len() >= self.edge_limit {
            return false;
        }
        if fresh {
            self.known.insert(neighbor_key.to_owned());
        }
        true
    }
}

fn sample_by_rank(
    samples: &[Vec<Sampled>],
    root_key: String,
    node_limit: usize,
    edge_limit: usize,
    truncated: bool,
) -> (Vec<GraphEdge>, bool) {
    let mut sampling = RankSampling::new(root_key, node_limit, edge_limit);
    for rank in 0..GROUP_SAMPLE {
        if !sampling.take_rank(samples, rank) {
            return (sampling.edges, true);
        }
    }
    (sampling.edges, truncated)
}

pub(super) async fn postgres_group_page(
    database: &Database,
    root: &GraphNode,
    group: &GroupPageRequest,
) -> Result<Graph, String> {
    root.resource_key().map_err(|error| error.to_string())?;
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| format!("PostgreSQL graph snapshot failed · {error}"))?;
    let result = async {
        let (candidates, more) = if group.outgoing {
            snapshot
                .outgoing_edges_bounded(root, GROUP_READ_LIMIT)
                .await
        } else {
            snapshot
                .incoming_edges_bounded(root, GROUP_READ_LIMIT)
                .await
        }
        .map_err(|error| format!("PostgreSQL graph edge read failed · {error}"))?;
        let (selected, total) = group_page(root, group, candidates)?;
        let mut graph = graph_from_edges(root, selected)?;
        graph.truncated = more;
        graph.group_totals = vec![total];
        graph.group_totals_partial = more;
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

fn group_page(
    root: &GraphNode,
    group: &GroupPageRequest,
    candidates: Vec<GraphEdge>,
) -> Result<(Vec<GraphEdge>, GroupTotal), String> {
    let mut members: BTreeMap<String, GraphEdge> = BTreeMap::new();
    for edge in candidates {
        let neighbor_key = {
            let neighbor = if group.outgoing { &edge.to } else { &edge.from };
            if neighbor.kind != group.kind || edge.relation != group.relation || neighbor == root {
                continue;
            }
            projection::graph_node_key(neighbor)?
        };
        members.entry(neighbor_key).or_insert(edge);
    }
    let total = GroupTotal {
        relation: group.relation.clone(),
        outgoing: group.outgoing,
        kind: group.kind.clone(),
        total: members.len(),
    };
    let selected = members
        .into_values()
        .skip(group.offset)
        .take(group.limit)
        .collect();
    Ok((selected, total))
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GroupPageRequest {
    pub relation: String,
    pub outgoing: bool,
    pub kind: String,
    pub offset: usize,
    pub limit: usize,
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
        cmdb_view::ViewError::Store(_)
        | cmdb_view::ViewError::Backend(_)
        | cmdb_view::ViewError::GraphResponse
        | cmdb_view::ViewError::GraphLimits => false,
    }
}

fn classify_graph_error(error: cmdb_view::ViewError) -> String {
    match error {
        cmdb_view::ViewError::Backend(cmdb_view::GraphError::Transport(message)) => {
            let detail = match message.strip_prefix("connection refused: ") {
                Some(present_message) => present_message,
                None => message.as_str(),
            };
            format!("connection/query unavailable · {detail}")
        }
        cmdb_view::ViewError::Backend(source) => format!("connection/query unavailable · {source}"),
        cmdb_view::ViewError::GraphTimeout => "connection/query timed out".to_owned(),
        cmdb_view::ViewError::GraphName => "invalid graph configuration · graph name".to_owned(),
        cmdb_view::ViewError::GraphResponse => "invalid graph response".to_owned(),
        cmdb_view::ViewError::Store(_) | cmdb_view::ViewError::GraphLimits => {
            format!("graph query rejected · {error}")
        }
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

pub(super) fn scoped_graph_failure(node: &GraphNode, error: String) -> WorkerEvent {
    match projection::graph_node_key(node) {
        Ok(root) => WorkerEvent::Graph {
            graph: Graph {
                tag_root: Some(root),
                ..Graph::default()
            },
            error: Some(error),
        },
        Err(failed_error) => graph_failure(format!("invalid graph identity · {failed_error}")),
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
        let (selected, _, truncated) = select_grouped(candidates, &root, 2, 3, false)?;
        assert_eq!(selected, [reverse.clone(), forward.clone()]);
        assert!(!truncated);

        let (next_selected, _, next_truncated) = select_grouped(
            vec![forward.clone(), forward.clone(), forward.clone()],
            &root,
            2,
            1,
            false,
        )?;
        assert_eq!(next_selected, [forward.clone()]);
        assert!(!next_truncated);

        let (resolved_selected, _, resolved_truncated) =
            select_grouped(vec![forward], &root, 1, 2, false)?;
        assert!(resolved_selected.is_empty());
        assert!(resolved_truncated);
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
                WorkerEvent::GraphStatus { error: Some(present_error) } if present_error == message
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
            WorkerEvent::GraphStatus { error: Some(present_error) } if present_error == message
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

    #[test]
    fn given_the_same_relation_from_two_origins_when_wired_then_only_the_new_origin_survives()
    -> Result<(), String> {
        let keys: HashSet<String> = [key("a"), key("b")].into_iter().collect();
        let mut model = edge("a", "b", "uses");
        model.provenance = "model".to_owned();
        let mut scan = edge("a", "b", "uses");
        scan.provenance = "scan".to_owned();
        let pages = vec![(vec![model, scan], false)];
        let known = vec![crate::data::Edge {
            from: key("a"),
            to: key("b"),
            label: "uses".to_owned(),
            provenance: "model".to_owned(),
        }];

        let (edges, cut) = wired_edges(&pages, &keys, &known)?;

        assert!(!cut);
        assert_eq!(
            edges.len(),
            1,
            "the model edge is known; only the scan edge is new"
        );
        assert_eq!(
            edges.first().map(|edge| edge.provenance.as_str()),
            Some("scan")
        );
        Ok(())
    }

    #[test]
    fn given_two_origins_on_one_triple_when_nothing_is_known_then_both_are_kept()
    -> Result<(), String> {
        let keys: HashSet<String> = [key("a"), key("b")].into_iter().collect();
        let mut model = edge("a", "b", "uses");
        model.provenance = "model".to_owned();
        let mut scan = edge("a", "b", "uses");
        scan.provenance = "scan".to_owned();
        let pages = vec![(vec![model, scan], false)];

        let (edges, cut) = wired_edges(&pages, &keys, &[])?;

        assert!(!cut);
        assert_eq!(edges.len(), 2, "distinct provenances are distinct edges");
        let mut origins: Vec<&str> = edges.iter().map(|edge| edge.provenance.as_str()).collect();
        origins.sort_unstable();
        assert_eq!(origins, ["model", "scan"]);
        Ok(())
    }
}

#[cfg(test)]
mod grouped_tests {
    use super::*;

    fn node(id: &str, kind: &str) -> GraphNode {
        GraphNode {
            account: "111111111111".to_owned(),
            region: "us-east-1".to_owned(),
            kind: kind.to_owned(),
            id: id.to_owned(),
        }
    }

    fn out(root: &GraphNode, id: &str, kind: &str, relation: &str) -> GraphEdge {
        GraphEdge {
            from: root.clone(),
            to: node(id, kind),
            relation: relation.to_owned(),
            provenance: "model".to_owned(),
        }
    }

    fn root() -> GraphNode {
        node("vpc-hub", "AWS::EC2::VPC")
    }

    #[test]
    fn given_two_groups_when_selected_then_totals_are_true_counts_and_samples_are_capped() {
        let root = root();
        let mut candidates = Vec::new();
        for index in 0..30 {
            candidates.push(out(
                &root,
                &format!("subnet-{index:02}"),
                "AWS::EC2::Subnet",
                "IN_VPC",
            ));
        }
        for index in 0..5 {
            candidates.push(out(
                &root,
                &format!("sg-{index}"),
                "AWS::EC2::SecurityGroup",
                "IN_VPC",
            ));
        }
        let (edges, totals, truncated) =
            select_grouped(candidates, &root, 200, 500, false).expect("selected");
        let subnet = totals
            .iter()
            .find(|t| t.kind == "AWS::EC2::Subnet")
            .expect("subnet group");
        let sg = totals
            .iter()
            .find(|t| t.kind == "AWS::EC2::SecurityGroup")
            .expect("sg group");
        assert_eq!((subnet.total, sg.total), (30, 5));
        assert_eq!(
            edges.len(),
            GROUP_SAMPLE + 5,
            "24 sampled subnets and all 5 groups"
        );
        assert!(!truncated);
    }

    #[test]
    fn given_small_node_cap_when_selected_then_every_group_gets_a_share() {
        let root = root();
        let mut candidates = Vec::new();
        for index in 0..30 {
            candidates.push(out(
                &root,
                &format!("subnet-{index:02}"),
                "AWS::EC2::Subnet",
                "IN_VPC",
            ));
        }
        for index in 0..3 {
            candidates.push(out(
                &root,
                &format!("sg-{index}"),
                "AWS::EC2::SecurityGroup",
                "IN_VPC",
            ));
        }
        let (edges, _, truncated) =
            select_grouped(candidates, &root, 10, 500, false).expect("selected");
        let sg_count = edges
            .iter()
            .filter(|e| e.to.kind == "AWS::EC2::SecurityGroup")
            .count();
        assert_eq!(
            sg_count, 3,
            "the small group is not starved by the large one"
        );
        assert!(truncated, "the node cap cut the large group");
    }

    #[test]
    fn given_more_than_group_limit_when_selected_then_truncated_and_totals_capped() {
        let root = root();
        let candidates: Vec<GraphEdge> = (0..=GROUP_LIMIT)
            .map(|index| {
                out(
                    &root,
                    &format!("n{index}"),
                    &format!("AWS::Kind::K{index:03}"),
                    "uses",
                )
            })
            .collect();
        let (_, totals, truncated) =
            select_grouped(candidates, &root, 1_000, 1_000, false).expect("selected");
        assert_eq!(totals.len(), GROUP_LIMIT);
        assert!(truncated);
    }

    #[test]
    fn given_a_page_past_the_last_member_when_read_then_it_is_empty_and_reports_the_true_total() {
        let root = root();
        let page = GroupPageRequest {
            relation: "IN_VPC".to_owned(),
            outgoing: true,
            kind: "AWS::EC2::Subnet".to_owned(),
            offset: 24,
            limit: 24,
        };
        let candidates: Vec<GraphEdge> = (0..24)
            .map(|index| {
                out(
                    &root,
                    &format!("subnet-{index:02}"),
                    "AWS::EC2::Subnet",
                    "IN_VPC",
                )
            })
            .collect();
        let (selected, total) = group_page(&root, &page, candidates).expect("page");
        assert!(selected.is_empty());
        assert_eq!(total.total, 24);
    }

    #[test]
    fn given_one_group_when_sampled_then_the_first_members_in_key_order_are_kept() {
        let root = root();
        let candidates: Vec<GraphEdge> = (0..30)
            .rev()
            .map(|index| {
                out(
                    &root,
                    &format!("subnet-{index:02}"),
                    "AWS::EC2::Subnet",
                    "IN_VPC",
                )
            })
            .collect();
        let (edges, _, _) = select_grouped(candidates, &root, 200, 500, false).expect("selected");
        let mut ids: Vec<String> = edges.iter().map(|edge| edge.to.id.clone()).collect();
        ids.sort();
        let mut by_key: Vec<(String, String)> = (0..30)
            .map(|index| {
                let member = node(&format!("subnet-{index:02}"), "AWS::EC2::Subnet");
                (
                    projection::graph_node_key(&member).unwrap_or_default(),
                    member.id,
                )
            })
            .collect();
        by_key.sort();
        let mut expected: Vec<String> = by_key
            .into_iter()
            .take(GROUP_SAMPLE)
            .map(|(_, id)| id)
            .collect();
        expected.sort();
        assert_eq!(ids, expected);
    }
}
