use crate::topology_worker::{Deployments, Pending, TraceScope, Worker};
use inventory_read::model::{EdgeDirection, FRONTIER_BATCH};
use inventory_relationships::traversal::Limits;
use std::collections::HashMap;
use std::sync::mpsc::TryRecvError;
#[cfg(test)]
use std::time::Duration;

use cmdb_view::{Database, DatabaseSnapshot};
use inventory_core::inventory::ResourceKey;
use inventory_read::model::{GraphEdge, GraphNode};
use makepad_widgets::makepad_platform::thread::SignalToUI;

use crate::{
    data::{Graph, Row},
    worker::projection::{apply_resource_row, graph_from_edges},
};

const MAX_HOPS: u8 = 6;
const MAX_RESOURCES: usize = 256;
const MAX_BRANCH: usize = 96;

#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Endpoint {
    pub node: GraphNode,
    pub title: String,
}

impl From<Row> for Endpoint {
    fn from(row: Row) -> Self {
        Self {
            title: row.name,
            node: GraphNode {
                account: row.account,
                region: row.region,
                kind: row.kind,
                id: row.id,
            },
        }
    }
}

struct PendingPath {
    from: GraphNode,
    to: GraphNode,
    response: Pending<PathResult>,
}

pub(crate) struct PathResult {
    graph: Option<Graph>,
    message: String,
    chain: String,
    evidence: String,
}

pub(crate) const PORTABLE_PATH_MESSAGE: &str =
    "No database is configured, so the path was not searched.";

#[derive(Default)]
pub(crate) struct TopologyPath {
    pub start: Option<Endpoint>,
    pub target: Option<Endpoint>,
    pending: Option<PendingPath>,
    result: Option<Result<PathResult, String>>,
    pub portable_note: Option<String>,
}

impl TopologyPath {
    pub fn update(&mut self, endpoint: Endpoint, start: bool) {
        let slot = if start {
            &mut self.start
        } else {
            &mut self.target
        };
        if slot.as_ref() != Some(&endpoint) {
            *slot = Some(endpoint);
            self.portable_note = None;
            self.result = None;
            if let Some(pending) = &mut self.pending {
                pending.response.invalidate();
            }
        }
    }

    pub fn reverse(&mut self) {
        if self.can_search() {
            std::mem::swap(&mut self.start, &mut self.target);
            self.invalidate_result();
        }
    }

    pub fn clear(&mut self) {
        self.start = None;
        self.target = None;
        self.portable_note = None;
        self.invalidate_result();
    }

    pub fn invalidate_result(&mut self) {
        self.portable_note = None;
        self.result = None;
        if let Some(pending) = &mut self.pending {
            pending.response.invalidate();
        }
    }

    pub fn can_search(&self) -> bool {
        self.pending.is_none() && self.start.is_some() && self.target.is_some()
    }

    pub fn launch(&mut self, worker: &mut Worker, database: &str, wake: SignalToUI) {
        let (Some(from), Some(to), true) = (&self.start, &self.target, self.can_search()) else {
            return;
        };
        match worker.path(database, from.node.clone(), to.node.clone(), wake) {
            Ok(response) => {
                self.result = None;
                self.pending = Some(PendingPath {
                    from: from.node.clone(),
                    to: to.node.clone(),
                    response,
                });
            }
            Err(error) => self.result = Some(Err(error)),
        }
    }

    pub fn poll(&mut self) -> bool {
        let Some(pending) = &self.pending else {
            return false;
        };
        let reply = match pending.response.receiver.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err("Path search stopped before returning".to_owned())
            }
        };
        if pending.response.valid()
            && self
                .start
                .as_ref()
                .is_some_and(|from| from.node == pending.from)
            && self.target.as_ref().is_some_and(|to| to.node == pending.to)
        {
            self.result = Some(reply);
        }
        self.pending = None;
        true
    }

    #[cfg(test)]
    pub fn result_is_none(&self) -> bool {
        self.result.is_none()
    }

    pub fn status(&self) -> &str {
        if let Some(note) = &self.portable_note {
            return note;
        }
        match &self.result {
            Some(Ok(result)) => &result.message,
            Some(Err(error)) => error,
            None if self.pending.is_some() => "Searching directed relationships…",
            None if self.can_search() => "Ready to search outgoing relationships",
            None => "Use selected resources to set the start and target.",
        }
    }

    pub fn graph(&self) -> Option<&Graph> {
        self.result.as_ref()?.as_ref().ok()?.graph.as_ref()
    }

    pub fn evidence(&self) -> &str {
        self.result
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .map_or("", |result| result.evidence.as_str())
    }

    pub fn chain(&self) -> &str {
        self.result
            .as_ref()
            .and_then(|result| result.as_ref().ok())
            .map_or("", |result| result.chain.as_str())
    }
}

pub(crate) async fn trace_estate(
    snapshot: &Deployments,
    from: &GraphNode,
    to: &GraphNode,
) -> Result<PathResult, String> {
    let trace = snapshot
        .trace(
            from,
            Some(to),
            Limits {
                hops: usize::from(MAX_HOPS),
                reached: MAX_RESOURCES.saturating_sub(1),
                branch: MAX_BRANCH,
            },
        )
        .await?;
    let graph = trace.graph()?;
    if graph.edges.is_empty() && from != to {
        return Ok(no_path(trace.limited(), true));
    }
    describe_path(from, graph, trace.limited(), true)
}

pub(crate) async fn trace(
    database: &Database,
    from: &GraphNode,
    to: &GraphNode,
    scope: &TraceScope<'_>,
) -> Result<PathResult, String> {
    if !scope.contains(from) || !scope.contains(to) {
        return Err(
            "Path unavailable · select both endpoints in the current deployed estate".into(),
        );
    }
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| error.to_string())?;
    let source = from.resource_key().map_err(|error| error.to_string())?;
    let target = to.resource_key().map_err(|error| error.to_string())?;
    let endpoint_keys = if source == target {
        vec![source.clone()]
    } else {
        vec![source.clone(), target.clone()]
    };
    let present = snapshot
        .rows_for_keys(&endpoint_keys)
        .await
        .map_err(|error| error.to_string())?;
    if present.len() != endpoint_keys.len() {
        return Err("The start or target no longer exists in this inventory snapshot".to_owned());
    }
    let mut discovered = HashMap::from([(source.clone(), None)]);
    let limited = search_path(&mut snapshot, from, &target, scope, &mut discovered).await?;
    if discovered.contains_key(&target) {
        let edges = path_edges(target, &discovered)?;
        let result = path_result(&mut snapshot, from, edges, limited, scope.restricted()).await?;
        snapshot.finish().await.map_err(|error| error.to_string())?;
        return Ok(result);
    }
    snapshot.finish().await.map_err(|error| error.to_string())?;
    Ok(no_path(limited, scope.restricted()))
}

struct FrontierSearch<'a, 'b> {
    target: &'a ResourceKey,
    scope: &'a TraceScope<'b>,
    discovered: &'a mut HashMap<ResourceKey, Option<GraphEdge>>,
    limited: bool,
}

impl FrontierSearch<'_, '_> {
    async fn expand(
        &mut self,
        snapshot: &mut DatabaseSnapshot,
        frontier: &[GraphNode],
        next: &mut Vec<GraphNode>,
    ) -> Result<bool, String> {
        for group in frontier.chunks(FRONTIER_BATCH) {
            let pages = snapshot
                .edge_frontier(group, MAX_BRANCH, EdgeDirection::Outgoing)
                .await
                .map_err(|error| error.to_string())?;
            if self.visit_pages(pages, next)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn visit_pages(
        &mut self,
        pages: Vec<(Vec<GraphEdge>, bool)>,
        next: &mut Vec<GraphNode>,
    ) -> Result<bool, String> {
        for (edges, more) in pages {
            if self.visit_edges(edges, more, next)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn visit_edges(
        &mut self,
        edges: Vec<GraphEdge>,
        more: bool,
        next: &mut Vec<GraphNode>,
    ) -> Result<bool, String> {
        self.limited |= more;
        let permitted = edges.into_iter().filter(|edge| self.scope.permits(edge));
        visit_page(
            permitted,
            self.target,
            self.discovered,
            next,
            &mut self.limited,
        )
    }
}

async fn search_path(
    snapshot: &mut DatabaseSnapshot,
    from: &GraphNode,
    target: &ResourceKey,
    scope: &TraceScope<'_>,
    discovered: &mut HashMap<ResourceKey, Option<GraphEdge>>,
) -> Result<bool, String> {
    let mut search = FrontierSearch {
        target,
        scope,
        discovered,
        limited: false,
    };
    let mut frontier = vec![from.clone()];
    for _ in 0..MAX_HOPS {
        if frontier.is_empty() || search.discovered.contains_key(target) {
            break;
        }
        let mut next = Vec::new();
        if search.expand(snapshot, &frontier, &mut next).await? {
            return Ok(search.limited);
        }
        frontier = next;
    }
    Ok(search.limited || (!frontier.is_empty() && !search.discovered.contains_key(target)))
}

fn visit_page(
    edges: impl Iterator<Item = GraphEdge>,
    target: &ResourceKey,
    discovered: &mut HashMap<ResourceKey, Option<GraphEdge>>,
    next: &mut Vec<GraphNode>,
    limited: &mut bool,
) -> Result<bool, String> {
    for edge in edges {
        let neighbor = edge.to.resource_key().map_err(|error| error.to_string())?;
        if discovered.contains_key(&neighbor) {
            continue;
        }
        if discovered.len() >= MAX_RESOURCES {
            *limited = true;
            break;
        }
        let found = &neighbor == target;
        next.push(edge.to.clone());
        discovered.insert(neighbor, Some(edge));
        if found {
            return Ok(true);
        }
    }
    Ok(false)
}

fn no_path(limited: bool, restricted: bool) -> PathResult {
    PathResult {
        graph: None,
        message: if limited {
            "No directed path found before reaching the search limits".to_owned()
        } else if restricted {
            "No directed path found among verified deployments".to_owned()
        } else {
            "No directed path exists in the recorded relationships".to_owned()
        },
        chain: String::new(),
        evidence: String::new(),
    }
}

fn path_edges(
    mut target: ResourceKey,
    discovered: &HashMap<ResourceKey, Option<GraphEdge>>,
) -> Result<Vec<GraphEdge>, String> {
    let mut edges = Vec::new();
    while let Some(Some(edge)) = discovered.get(&target) {
        edges.push(edge.clone());
        target = edge
            .from
            .resource_key()
            .map_err(|error| error.to_string())?;
    }
    edges.reverse();
    Ok(edges)
}

async fn path_result(
    snapshot: &mut DatabaseSnapshot,
    root: &GraphNode,
    edges: Vec<GraphEdge>,
    limited: bool,
    restricted: bool,
) -> Result<PathResult, String> {
    let mut graph = graph_from_edges(root, edges)?;
    let keys: Vec<_> = graph
        .nodes
        .iter()
        .map(|row| {
            inventory_read::model::resource_key([&row.account, &row.region, &row.kind, &row.id])
        })
        .collect::<Result<_, _>>()
        .map_err(|error| error.to_string())?;
    let rows = snapshot
        .rows_for_keys(&keys)
        .await
        .map_err(|error| error.to_string())?;
    if rows.len() != keys.len() {
        return Err("A path resource could not be read in the inventory snapshot".to_owned());
    }
    for (node, stored) in graph.nodes.iter_mut().zip(rows) {
        apply_resource_row(node, stored)?;
    }
    describe_path(root, graph, limited, restricted)
}

fn describe_path(
    root: &GraphNode,
    graph: Graph,
    limited: bool,
    restricted: bool,
) -> Result<PathResult, String> {
    let hops = graph.edges.len();
    let identities: HashMap<_, _> = graph
        .nodes
        .iter()
        .map(|row| {
            (
                row.key.as_str(),
                format!(
                    "{} ({}/{}/{}/{})",
                    row.name, row.account, row.region, row.kind, row.id
                ),
            )
        })
        .collect();
    let mut evidence = graph
        .edges
        .iter()
        .map(|edge| {
            format!(
                "{} → {}  ·  {} [{}]",
                identities
                    .get(edge.from.as_str())
                    .map_or(edge.from.as_str(), String::as_str),
                identities
                    .get(edge.to.as_str())
                    .map_or(edge.to.as_str(), String::as_str),
                edge.label,
                edge.provenance,
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    if hops == 0
        && let Some(identity) = identities.values().next()
    {
        evidence = format!("{identity} · start and target are the same resource");
    }
    let mut chain = cmdb_ui::naming::short_name("", &root.id).into_owned();
    for edge in &graph.edges {
        let to = graph
            .nodes
            .iter()
            .find(|node| node.key == edge.to)
            .ok_or_else(|| "A path edge is missing its target resource".to_owned())?;
        chain.push_str(&format!(
            "  — {} →  {}",
            edge.label,
            cmdb_ui::naming::short_name("", &to.id)
        ));
    }
    let noun = if hops == 1 { "hop" } else { "hops" };
    let mut message = if limited {
        format!("Directed path found · {hops} {noun} · search hit at least one limit")
    } else {
        format!("Directed path found · {hops} {noun}")
    };
    if restricted {
        message.push_str(" · verified deployments only");
        evidence = format!("{message}\n{evidence}");
    }
    Ok(PathResult {
        graph: Some(graph),
        evidence,
        message,
        chain,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::worker::tests::isolation::supervised_async;
    use crate::worker::tests::real::fixtures::{self, TestResult};

    const DEADLINE_MS: u128 = 10_000;
    const MISSING_DB: &str = "/nonexistent/cmdb-topology-test";

    fn endpoint(id: &str) -> Endpoint {
        Endpoint {
            title: id.to_owned(),
            node: fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, id),
        }
    }

    fn bad_endpoint() -> Endpoint {
        Endpoint {
            title: "bogus".to_owned(),
            node: GraphNode {
                account: "not-an-account".to_owned(),
                region: fixtures::REGION.to_owned(),
                kind: fixtures::KIND.to_owned(),
                id: "bogus".to_owned(),
            },
        }
    }

    fn both(path: &mut TopologyPath, start: Endpoint, target: Endpoint) {
        path.update(start, true);
        path.update(target, false);
    }

    fn settle(path: &mut TopologyPath) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < DEADLINE_MS {
            if path.poll() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    fn finished(path: &mut TopologyPath, database: &str) -> String {
        let mut worker = Worker::default();
        path.launch(&mut worker, database, SignalToUI::default());
        assert!(settle(path), "path worker never replied");
        path.status().to_owned()
    }

    #[test]
    fn swapping_endpoints_invalidates_the_previous_direction() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        path.result = Some(Ok(no_path(false, true)));
        path.reverse();
        assert!(path.start == Some(endpoint("b")));
        assert!(path.target == Some(endpoint("a")));
        assert!(path.result.is_none());
        assert!(path.can_search());
    }

    #[test]
    fn row_becomes_an_endpoint() {
        let row = Row {
            account: "1".to_owned(),
            region: "r".to_owned(),
            kind: "k".to_owned(),
            id: "i".to_owned(),
            name: "named".to_owned(),
            ..Default::default()
        };
        let endpoint = Endpoint::from(row);
        assert_eq!(endpoint.title, "named");
        assert_eq!(endpoint.node.account, "1");
        assert_eq!(endpoint.node.region, "r");
        assert_eq!(endpoint.node.kind, "k");
        assert_eq!(endpoint.node.id, "i");
    }

    #[test]
    fn status_before_any_endpoint_asks_for_both() {
        let path = TopologyPath::default();
        assert_eq!(
            path.status(),
            "Use selected resources to set the start and target."
        );
        assert!(!path.can_search());
        assert!(path.graph().is_none());
        assert_eq!(path.evidence(), "");
        assert_eq!(path.chain(), "");
    }

    #[test]
    fn status_with_only_one_endpoint_still_asks_for_both() {
        let mut path = TopologyPath::default();
        path.update(endpoint("a"), true);
        assert_eq!(
            path.status(),
            "Use selected resources to set the start and target."
        );
        assert!(!path.can_search());
    }

    #[test]
    fn status_with_both_endpoints_is_ready_to_search() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        assert_eq!(path.status(), "Ready to search outgoing relationships");
        assert!(path.can_search());
    }

    #[test]
    fn clear_resets_endpoints_status_and_result() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        path.result = Some(Err("stale".to_owned()));
        path.clear();
        assert!(path.start.is_none());
        assert!(path.target.is_none());
        assert!(path.result.is_none());
        assert!(!path.can_search());
        assert_eq!(
            path.status(),
            "Use selected resources to set the start and target."
        );
    }

    #[test]
    fn invalidate_result_hides_a_finished_search_but_keeps_endpoints() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        path.result = Some(Err("stale".to_owned()));
        path.invalidate_result();
        assert!(path.result.is_none());
        assert!(path.start.is_some());
        assert!(path.target.is_some());
        assert!(path.can_search());
        assert_eq!(path.status(), "Ready to search outgoing relationships");
    }

    #[test]
    fn changing_an_endpoint_drops_the_previous_result() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        path.result = Some(Err("old".to_owned()));
        path.update(endpoint("c"), false);
        assert!(path.result.is_none());
        assert!(path.can_search());
    }

    #[test]
    fn re_selecting_the_same_endpoint_keeps_the_result() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        path.result = Some(Err("kept".to_owned()));
        path.update(endpoint("b"), false);
        assert_eq!(path.status(), "kept");
    }

    #[test]
    fn launch_without_both_endpoints_does_nothing() {
        let mut path = TopologyPath::default();
        path.update(endpoint("a"), true);
        let mut worker = Worker::default();
        path.launch(&mut worker, MISSING_DB, SignalToUI::default());
        assert!(path.pending.is_none());
        assert!(path.result.is_none());
        assert!(!path.poll());
    }

    #[test]
    fn launch_with_an_unreachable_database_reports_the_error() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        let mut worker = Worker::default();
        path.launch(&mut worker, MISSING_DB, SignalToUI::default());
        assert_eq!(path.status(), "Searching directed relationships…");
        assert!(!path.can_search());
        assert!(settle(&mut path), "path worker never replied");
        assert_eq!(path.status(), "PostgreSQL connection failed");
        assert!(path.graph().is_none());
        assert!(path.can_search());
        assert!(!path.poll(), "poll after completion must stay quiet");
    }

    #[test]
    fn launch_is_refused_while_a_search_is_pending() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        let mut worker = Worker::default();
        path.launch(&mut worker, MISSING_DB, SignalToUI::default());
        let before = path.status().to_owned();
        path.launch(&mut worker, MISSING_DB, SignalToUI::default());
        assert_eq!(path.status(), before, "second launch must be ignored");
        assert!(settle(&mut path));
    }

    #[test]
    fn result_arriving_for_a_superseded_search_is_discarded() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        let mut worker = Worker::default();
        path.launch(&mut worker, MISSING_DB, SignalToUI::default());
        path.update(endpoint("c"), false);
        assert!(settle(&mut path));
        assert!(path.result.is_none());
        assert!(path.can_search());
        assert_eq!(path.status(), "Ready to search outgoing relationships");
    }

    #[test]
    fn invalidate_result_while_pending_discards_the_reply() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        let mut worker = Worker::default();
        path.launch(&mut worker, MISSING_DB, SignalToUI::default());
        path.invalidate_result();
        assert!(settle(&mut path));
        assert!(path.result.is_none());
        assert_eq!(path.status(), "Ready to search outgoing relationships");
    }

    #[test]
    fn clear_while_pending_discards_the_reply() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), endpoint("b"));
        let mut worker = Worker::default();
        path.launch(&mut worker, MISSING_DB, SignalToUI::default());
        path.clear();
        assert!(settle(&mut path));
        assert!(path.result.is_none());
        assert_eq!(
            path.status(),
            "Use selected resources to set the start and target."
        );
    }

    #[test]
    fn malformed_endpoint_account_is_handled_without_panicking() {
        let mut path = TopologyPath::default();
        both(&mut path, endpoint("a"), bad_endpoint());
        let status = finished(&mut path, MISSING_DB);
        assert_eq!(status, "PostgreSQL connection failed");
        assert!(path.graph().is_none());
        assert!(path.can_search());
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn a_malformed_endpoint_account_is_rejected_before_any_search() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            fixture
                .commit(
                    "topo-path-missing-endpoint",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A")],
                    &[],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, endpoint("a"), bad_endpoint());
            let status = finished(&mut path, fixture.url());
            assert_eq!(status, "account must contain exactly 12 ASCII digits");
            assert!(path.graph().is_none());
            assert!(path.chain().is_empty());
            assert!(path.can_search());
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn deployed_path_skips_an_excluded_shortcut_and_rejects_hidden_endpoints() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let edge = |from: &str, to: &str| {
                fixtures::edge(
                    &endpoint(from).node,
                    &endpoint(to).node,
                    "references",
                    "model",
                )
            };
            fixture
                .commit(
                    "topo-path-deployments",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[
                        ("a", "A"),
                        ("b", "B"),
                        ("c", "C"),
                        ("d", "D"),
                        ("hidden", "Hidden"),
                    ],
                    &[
                        edge("a", "hidden"),
                        edge("hidden", "d"),
                        edge("a", "b"),
                        edge("b", "c"),
                        edge("c", "d"),
                    ],
                    1,
                )
                .await?;
            let estate = crate::data::Estate {
                nodes: ["a", "b", "c", "d"]
                    .into_iter()
                    .map(|id| Row {
                        account: fixtures::ACCOUNT.into(),
                        region: fixtures::REGION.into(),
                        kind: fixtures::KIND.into(),
                        id: id.into(),
                        ..Default::default()
                    })
                    .collect::<Vec<_>>()
                    .into(),
                ..Default::default()
            };
            let mut worker = Worker::default();
            worker.set_deployment_count(Some(4));
            worker.set_deployments(Some(&estate));
            let mut path = TopologyPath::default();
            both(&mut path, endpoint("a"), endpoint("d"));
            path.launch(&mut worker, fixture.url(), SignalToUI::default());
            assert!(settle(&mut path));
            assert!(path.status().contains("3 hops"));
            assert!(!path.evidence().contains("hidden"));
            assert_eq!(path.graph().ok_or("missing deployed path")?.nodes.len(), 4);
            path.update(endpoint("hidden"), false);
            path.launch(&mut worker, fixture.url(), SignalToUI::default());
            assert!(settle(&mut path));
            assert!(path.status().contains("unavailable"));
            assert!(path.graph().is_none() && path.evidence().is_empty());
            worker.stop();
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn path_across_a_chain_is_found_with_hop_count_chain_and_evidence() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let (a, b, c) = (endpoint("a"), endpoint("b"), endpoint("c"));
            fixture
                .commit(
                    "topo-path-chain",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A"), ("b", "B"), ("c", "C")],
                    &[
                        fixtures::edge(&a.node, &b.node, "references", "model"),
                        fixtures::edge(&b.node, &c.node, "references", "model"),
                    ],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, a, c);
            assert_eq!(
                finished(&mut path, fixture.url()),
                "Directed path found · 2 hops"
            );
            assert_eq!(path.chain(), "a  — references →  b  — references →  c");
            let graph = path.graph().ok_or("no path graph")?;
            assert_eq!(graph.nodes.len(), 3);
            assert_eq!(graph.edges.len(), 2);
            let evidence = path.evidence();
            assert!(
                evidence.contains("A ("),
                "evidence names the stored resource: {evidence}"
            );
            assert!(
                evidence.contains("[model]"),
                "evidence cites provenance: {evidence}"
            );
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn frontier_batches_preserve_tie_order_and_depth_cutoff() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let ids: Vec<_> = (0..=FRONTIER_BATCH)
                .map(|i| format!("branch-{i:02}"))
                .collect();
            let mut rows: Vec<_> = ids.iter().map(|id| (id.as_str(), id.as_str())).collect();
            rows.push(("start", "Start"));
            for id in ["tie", "unique", "a", "b", "c", "d", "e"] {
                rows.push((id, id));
            }
            let edge = |from: &str, to: &str| {
                fixtures::edge(
                    &endpoint(from).node,
                    &endpoint(to).node,
                    "references",
                    "model",
                )
            };
            let mut edges: Vec<_> = ids.iter().rev().map(|id| edge("start", id)).collect();
            edges.extend([
                edge("branch-16", "tie"),
                edge("branch-15", "tie"),
                edge("branch-16", "unique"),
                edge("unique", "a"),
                edge("a", "b"),
                edge("b", "c"),
                edge("c", "d"),
                edge("d", "e"),
            ]);
            fixture
                .commit(
                    "topo-path-frontier",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &rows,
                    &edges,
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, endpoint("start"), endpoint("tie"));
            assert_eq!(
                finished(&mut path, fixture.url()),
                "Directed path found · 2 hops"
            );
            assert_eq!(
                path.chain(),
                "start  — references →  branch-15  — references →  tie"
            );
            both(&mut path, endpoint("start"), endpoint("d"));
            assert_eq!(
                finished(&mut path, fixture.url()),
                "Directed path found · 6 hops"
            );
            both(&mut path, endpoint("start"), endpoint("e"));
            assert_eq!(
                finished(&mut path, fixture.url()),
                "No directed path found before reaching the search limits"
            );
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn a_single_hop_path_uses_the_singular_noun() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let (a, b) = (endpoint("a"), endpoint("b"));
            fixture
                .commit(
                    "topo-path-one-hop",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A"), ("b", "B")],
                    &[fixtures::edge(&a.node, &b.node, "references", "model")],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, a, b);
            assert_eq!(
                finished(&mut path, fixture.url()),
                "Directed path found · 1 hop"
            );
            assert_eq!(path.chain(), "a  — references →  b");
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn a_reverse_only_edge_means_no_directed_path() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let (a, b) = (endpoint("a"), endpoint("b"));
            fixture
                .commit(
                    "topo-path-reverse",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A"), ("b", "B")],
                    &[fixtures::edge(&b.node, &a.node, "references", "model")],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, a, b);
            assert_eq!(
                finished(&mut path, fixture.url()),
                "No directed path exists in the recorded relationships"
            );
            assert!(path.graph().is_none());
            assert_eq!(path.chain(), "");
            assert_eq!(path.evidence(), "");
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn disconnected_resources_have_no_path() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            fixture
                .commit(
                    "topo-path-split",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A"), ("b", "B"), ("c", "C")],
                    &[fixtures::edge(
                        &endpoint("c").node,
                        &endpoint("b").node,
                        "references",
                        "model",
                    )],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, endpoint("a"), endpoint("b"));
            assert_eq!(
                finished(&mut path, fixture.url()),
                "No directed path exists in the recorded relationships"
            );
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn same_resource_as_start_and_target_is_a_zero_hop_path() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            fixture
                .commit(
                    "topo-path-same",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A")],
                    &[],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, endpoint("a"), endpoint("a"));
            assert_eq!(
                finished(&mut path, fixture.url()),
                "Directed path found · 0 hops"
            );
            assert_eq!(path.chain(), "a");
            let evidence = path.evidence();
            assert!(
                evidence.ends_with(" · start and target are the same resource"),
                "{evidence}"
            );
            let graph = path.graph().ok_or("no path graph")?;
            assert_eq!(graph.nodes.len(), 1);
            assert!(graph.edges.is_empty());
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn unknown_target_is_reported_as_missing_from_the_snapshot() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            fixture
                .commit(
                    "topo-path-unknown",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A")],
                    &[],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, endpoint("a"), endpoint("ghost"));
            assert_eq!(
                finished(&mut path, fixture.url()),
                "The start or target no longer exists in this inventory snapshot"
            );
            assert!(path.graph().is_none());
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn a_cycle_still_finds_the_direct_path_without_looping() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let (a, b) = (endpoint("a"), endpoint("b"));
            fixture
                .commit(
                    "topo-path-cycle",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("a", "A"), ("b", "B")],
                    &[
                        fixtures::edge(&a.node, &b.node, "references", "model"),
                        fixtures::edge(&b.node, &a.node, "references", "model"),
                    ],
                    1,
                )
                .await?;
            let mut path = TopologyPath::default();
            both(&mut path, b, a);
            assert_eq!(
                finished(&mut path, fixture.url()),
                "Directed path found · 1 hop"
            );
            assert_eq!(path.chain(), "b  — references →  a");
            fixture.finish().await
        })
    }
}
