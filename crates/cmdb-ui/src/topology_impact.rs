use crate::topology_worker::{Deployments, Pending, TraceScope, Worker};
use inventory_core::inventory::ResourceKey;
use inventory_read::model::{EdgeDirection, FRONTIER_BATCH};
use inventory_relationships::traversal::Limits;
use std::collections::HashSet;
use std::fmt::Write;
#[cfg(test)]
use std::sync::mpsc;
use std::sync::mpsc::TryRecvError;
#[cfg(test)]
use std::time::Duration;

use cmdb_view::Database;
use inventory_read::model::{GraphEdge, GraphNode};
use makepad_widgets::makepad_platform::thread::SignalToUI;

use crate::data::Graph;
use crate::topology_path::Endpoint;
use cmdb_ui::portable::projection::{apply_resource_row, graph_from_edges};

const MAX_HOPS: usize = 3;
const MAX_DEPENDENTS: usize = 120;
const MAX_EDGES_PER_NODE: usize = 64;

pub(crate) struct ImpactReport {
    graph: Graph,
    status: String,
    evidence: String,
}

#[derive(Default)]
pub(crate) struct TopologyImpact {
    root: Option<Endpoint>,
    pending: Option<Pending<ImpactReport>>,
    report: Option<Result<ImpactReport, String>>,
}

impl TopologyImpact {
    pub fn launch(
        &mut self,
        worker: &mut Worker,
        database: &str,
        root: Endpoint,
        wake: SignalToUI,
    ) {
        if !self.available() {
            return;
        }
        let request = worker.impact(database, root.node.clone(), wake);
        self.root = Some(root);
        self.report = None;
        match request {
            Ok(pending) => self.pending = Some(pending),
            Err(error) => self.report = Some(Err(error)),
        }
    }

    pub fn clear(&mut self) {
        self.root = None;
        self.invalidate_result();
    }

    pub fn invalidate_result(&mut self) {
        self.report = None;
        if let Some(pending) = &mut self.pending {
            pending.invalidate();
        }
    }

    pub fn available(&self) -> bool {
        self.pending.is_none()
    }

    pub fn active(&self) -> bool {
        self.root.is_some()
    }

    pub fn poll(&mut self) -> bool {
        let Some(pending) = &self.pending else {
            return false;
        };
        let result = match pending.receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err("Impact search stopped before returning".to_owned())
            }
        };
        if pending.valid() && self.active() {
            self.report = Some(result);
        }
        self.pending = None;
        true
    }

    pub fn graph(&self) -> Option<&Graph> {
        self.report
            .as_ref()?
            .as_ref()
            .ok()
            .map(|report| &report.graph)
    }

    pub fn evidence(&self) -> &str {
        self.report
            .as_ref()
            .and_then(|report| report.as_ref().ok())
            .map_or("", |report| report.evidence.as_str())
    }

    pub fn status(&self) -> String {
        let Some(root) = &self.root else {
            return "Trace relationships in both directions from the selection.".to_owned();
        };
        let status = match &self.report {
            Some(Ok(report)) => report.status.as_str(),
            Some(Err(error)) => error.as_str(),
            None if self.pending.as_ref().is_some_and(Pending::valid) => "Tracing relationships…",
            None => "Ready to trace relationships.",
        };
        format!(
            "{} · {status}",
            cmdb_ui::naming::short_name("", &root.node.id)
        )
    }
}

pub(crate) async fn trace_estate(
    snapshot: &Deployments,
    root: &GraphNode,
) -> Result<ImpactReport, String> {
    let trace = snapshot
        .trace_bidirectional(
            root,
            None,
            Limits {
                hops: MAX_HOPS,
                reached: MAX_DEPENDENTS,
                branch: MAX_EDGES_PER_NODE,
            },
        )
        .await?;
    let witnesses = trace.witnesses()?;
    let mut hops = [0_usize; MAX_HOPS];
    for (depth, _) in &witnesses {
        let Some(layer) = depth.checked_sub(1).and_then(|n| hops.get_mut(n)) else {
            return Err("Invalid relationship distance".to_owned());
        };
        *layer = layer.saturating_add(1);
    }
    let mut status = impact_status(witnesses.len(), &hops, trace.limited());
    status.push_str(" · verified deployments only");
    Ok(ImpactReport {
        graph: trace.graph()?,
        evidence: impact_evidence(root, &status, &witnesses)?,
        status,
    })
}

pub(crate) async fn trace(
    database: &Database,
    root: &GraphNode,
    scope: &TraceScope<'_>,
) -> Result<ImpactReport, String> {
    if !scope.contains(root) {
        return Err("Trace unavailable · select a resource in the current deployed estate".into());
    }
    let mut snapshot = database
        .snapshot()
        .await
        .map_err(|error| error.to_string())?;
    let root_key = root.resource_key().map_err(|error| error.to_string())?;
    if snapshot
        .rows_for_keys(std::slice::from_ref(&root_key))
        .await
        .map_err(|error| error.to_string())?
        .is_empty()
    {
        return Err("The starting resource no longer exists in this inventory snapshot".to_owned());
    }

    let mut reader = FrontierReader(&mut snapshot);
    let ImpactTrace {
        witnesses,
        status,
        evidence,
    } = impact_trace(root, &mut reader, scope).await?;
    let mut graph = graph_from_edges(root, witnesses.into_iter().map(|(_, edge)| edge).collect())?;
    let keys = graph
        .nodes
        .iter()
        .map(|row| {
            inventory_read::model::resource_key([&row.account, &row.region, &row.kind, &row.id])
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|error| error.to_string())?;
    let rows = snapshot
        .rows_for_keys(&keys)
        .await
        .map_err(|error| error.to_string())?;
    if rows.len() != keys.len() {
        return Err("A reachable resource could not be read in the inventory snapshot".to_owned());
    }
    for (node, row) in graph.nodes.iter_mut().zip(rows) {
        apply_resource_row(node, row)?;
    }
    snapshot.finish().await.map_err(|error| error.to_string())?;
    Ok(ImpactReport {
        graph,
        status,
        evidence,
    })
}

struct ImpactTrace {
    witnesses: Vec<(usize, GraphEdge)>,
    status: String,
    evidence: String,
}

struct FrontierReader<'a>(&'a mut cmdb_view::DatabaseSnapshot);

trait Frontier {
    fn frontier(
        &mut self,
        nodes: &[GraphNode],
        limit: usize,
        direction: EdgeDirection,
    ) -> impl std::future::Future<Output = Result<Vec<(Vec<GraphEdge>, bool)>, cmdb_view::ViewError>>
    + Send;
}

impl<'a> Frontier for FrontierReader<'a> {
    fn frontier(
        &mut self,
        nodes: &[GraphNode],
        limit: usize,
        direction: EdgeDirection,
    ) -> impl std::future::Future<Output = Result<Vec<(Vec<GraphEdge>, bool)>, cmdb_view::ViewError>>
    + Send {
        self.0.edge_frontier(nodes, limit, direction)
    }
}

struct Layer<'a> {
    depth: usize,
    count: &'a mut usize,
}

struct ImpactSearch<'a, 'b> {
    scope: &'a TraceScope<'b>,
    seen: HashSet<ResourceKey>,
    witnesses: Vec<(usize, GraphEdge)>,
    limited: bool,
}

impl ImpactSearch<'_, '_> {
    fn absorb(
        &mut self,
        direction: EdgeDirection,
        edge: GraphEdge,
        layer: &mut Layer<'_>,
        next: &mut Vec<GraphNode>,
    ) -> Result<bool, String> {
        let neighbor = match direction {
            EdgeDirection::Incoming => &edge.from,
            EdgeDirection::Outgoing => &edge.to,
        };
        let neighbor_key = neighbor.resource_key().map_err(|error| error.to_string())?;
        if self.seen.contains(&neighbor_key) {
            return Ok(true);
        }
        if self.witnesses.len() >= MAX_DEPENDENTS {
            self.limited = true;
            return Ok(false);
        }
        self.seen.insert(neighbor_key);
        *layer.count = layer.count.saturating_add(1);
        let distance = layer.depth.saturating_add(1);
        next.push(neighbor.clone());
        self.witnesses.push((distance, edge));
        Ok(true)
    }

    async fn expand_group<F: Frontier>(
        &mut self,
        reader: &mut F,
        group: &[GraphNode],
        layer: &mut Layer<'_>,
        next: &mut Vec<GraphNode>,
    ) -> Result<bool, String> {
        for direction in [EdgeDirection::Incoming, EdgeDirection::Outgoing] {
            let batches = reader
                .frontier(group, MAX_EDGES_PER_NODE, direction)
                .await
                .map_err(|error| error.to_string())?;
            self.limited |= batches.iter().any(|(_, more)| *more);
            for edge in batches
                .into_iter()
                .flat_map(|(edges, _)| edges)
                .filter(|edge| self.scope.permits(edge))
            {
                if !self.absorb(direction, edge, layer, next)? {
                    return Ok(false);
                }
            }
        }
        Ok(true)
    }

    async fn expand_layer<F: Frontier>(
        &mut self,
        reader: &mut F,
        frontier: &[GraphNode],
        layer: &mut Layer<'_>,
        next: &mut Vec<GraphNode>,
    ) -> Result<bool, String> {
        for group in frontier.chunks(FRONTIER_BATCH) {
            if !self.expand_group(reader, group, layer, next).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}

async fn impact_trace<F: Frontier>(
    root: &GraphNode,
    reader: &mut F,
    scope: &TraceScope<'_>,
) -> Result<ImpactTrace, String> {
    let root_key = root.resource_key().map_err(|error| error.to_string())?;
    let mut search = ImpactSearch {
        scope,
        seen: HashSet::from([root_key]),
        witnesses: Vec::new(),
        limited: false,
    };
    let mut frontier = vec![root.clone()];
    let mut hops = [0_usize; MAX_HOPS];
    for (depth, count) in hops.iter_mut().enumerate() {
        if frontier.is_empty() {
            break;
        }
        let mut next = Vec::new();
        let mut layer = Layer { depth, count };
        if !search
            .expand_layer(reader, &frontier, &mut layer, &mut next)
            .await?
        {
            break;
        }
        frontier = next;
    }
    let mut status = impact_status(search.witnesses.len(), &hops, search.limited);
    if scope.restricted() {
        status.push_str(" · verified deployments only");
    }
    let evidence = impact_evidence(root, &status, &search.witnesses)?;
    Ok(ImpactTrace {
        witnesses: search.witnesses,
        status,
        evidence,
    })
}

fn impact_status(count: usize, hops: &[usize; MAX_HOPS], limited: bool) -> String {
    let qualifier = if limited { "at least " } else { "" };
    let distances = if limited { "observed " } else { "" };
    let [first, second, third] = hops;
    format!(
        "{qualifier}{count} reachable within 3 hops · {distances}H1 {first} / H2 {second} / H3 {third}{}",
        if limited { " · scan limited" } else { "" }
    )
}

fn impact_evidence(
    root: &GraphNode,
    status: &str,
    witnesses: &[(usize, GraphEdge)],
) -> Result<String, String> {
    let describe =
        |node: &GraphNode| format!("{}/{}/{}/{}", node.account, node.region, node.kind, node.id);
    let mut evidence = format!(
        "Recorded relationships for {}\n{status}\nMinimum observed distance | Source → Target | Relationship [provenance]\n",
        describe(root)
    );
    for (distance, edge) in witnesses {
        writeln!(
            evidence,
            "{distance} | {} → {} | {} [{}]",
            describe(&edge.from),
            describe(&edge.to),
            edge.relation,
            edge.provenance
        )
        .map_err(|error| error.to_string())?;
    }
    Ok(evidence)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready() -> TopologyImpact {
        TopologyImpact {
            root: Some(Endpoint {
                node: GraphNode {
                    account: "123456789012".to_owned(),
                    region: "us-west-2".to_owned(),
                    kind: "AWS::EC2::VPC".to_owned(),
                    id: "vpc-example".to_owned(),
                },
                title: "Fixture".to_owned(),
            }),
            ..TopologyImpact::default()
        }
    }

    fn pending(impact: &mut TopologyImpact) -> mpsc::SyncSender<Result<ImpactReport, String>> {
        let (send, receiver) = mpsc::sync_channel(1);
        impact.pending = Some(Pending::fixture(receiver));
        send
    }

    #[test]
    fn invalidation_discards_queued_report_but_allows_deliberate_rerun()
    -> Result<(), Box<dyn std::error::Error>> {
        let mut impact = ready();
        pending(&mut impact).send(Ok(ImpactReport {
            graph: Graph::default(),
            status: "old status".to_owned(),
            evidence: "old evidence".to_owned(),
        }))?;
        assert!(impact.status().contains("Tracing"));
        impact.invalidate_result();
        assert_invalidated_report_discarded(&mut impact);

        let send = pending(&mut impact);
        assert!(!impact.poll());
        assert!(!impact.available());
        send.send(Ok(ImpactReport {
            graph: Graph::default(),
            status: "fresh status".to_owned(),
            evidence: "fresh evidence".to_owned(),
        }))?;
        assert!(impact.poll());
        assert!(impact.available());
        assert!(impact.graph().is_some());
        assert_eq!(impact.evidence(), "fresh evidence");
        assert!(impact.status().contains("fresh status"));
        Ok(())
    }

    fn assert_invalidated_report_discarded(impact: &mut TopologyImpact) {
        assert!(impact.active());
        assert!(!impact.available());
        assert!(impact.status().contains("Ready"));
        assert!(impact.poll());
        assert!(impact.available());
        assert!(impact.graph().is_none());
        assert!(impact.evidence().is_empty());
        assert!(!impact.status().contains("old status"));
    }

    #[test]
    fn disconnect_is_visible_only_for_the_current_trace() {
        let mut impact = ready();
        let send = pending(&mut impact);
        impact.invalidate_result();
        drop(send);
        assert!(impact.poll());
        assert!(impact.available());
        assert!(impact.status().contains("Ready"));

        drop(pending(&mut impact));
        assert!(impact.poll());
        assert!(impact.status().contains("stopped before returning"));

        let next_send = pending(&mut impact);
        impact.clear();
        assert!(!impact.active());
        assert!(!impact.available());
        drop(next_send);
        assert!(impact.poll());
        assert!(impact.available());
        assert!(impact.report.is_none());
    }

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

    fn settle(impact: &mut TopologyImpact) -> bool {
        let start = std::time::Instant::now();
        while start.elapsed().as_millis() < DEADLINE_MS {
            if impact.poll() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(2));
        }
        false
    }

    fn finished(impact: &mut TopologyImpact, database: &str, root: Endpoint) -> String {
        let mut worker = Worker::default();
        impact.launch(&mut worker, database, root, SignalToUI::default());
        assert!(settle(impact), "impact worker never replied");
        impact.status()
    }

    #[test]
    fn status_without_a_root_explains_what_the_trace_does() {
        let impact = TopologyImpact::default();
        assert_eq!(
            impact.status(),
            "Trace relationships in both directions from the selection."
        );
        assert!(!impact.active());
        assert!(impact.available());
        assert!(impact.graph().is_none());
        assert_eq!(impact.evidence(), "");
    }

    #[test]
    fn launch_shows_the_tracing_status_and_blocks_relaunch() {
        let mut impact = TopologyImpact::default();
        let mut worker = Worker::default();
        impact.launch(
            &mut worker,
            MISSING_DB,
            endpoint("root"),
            SignalToUI::default(),
        );
        assert!(impact.active());
        assert!(!impact.available());
        assert_eq!(impact.status(), "root · Tracing relationships…");
        assert!(impact.graph().is_none());
        assert!(settle(&mut impact));
        assert!(impact.available());
    }

    #[test]
    fn launch_with_an_unreachable_database_surfaces_the_error_text() {
        let mut impact = TopologyImpact::default();
        let status = finished(&mut impact, MISSING_DB, endpoint("root"));

        assert_eq!(status, "root · PostgreSQL connection failed");
        assert!(impact.graph().is_none());
    }

    #[test]
    fn launch_is_refused_while_a_trace_is_pending() {
        let mut impact = TopologyImpact::default();
        let mut worker = Worker::default();
        impact.launch(
            &mut worker,
            MISSING_DB,
            endpoint("root"),
            SignalToUI::default(),
        );
        let before = impact.status();
        impact.launch(
            &mut worker,
            MISSING_DB,
            endpoint("other"),
            SignalToUI::default(),
        );
        assert_eq!(impact.status(), before);
        assert!(settle(&mut impact));

        assert!(impact.status().starts_with("root · "));
    }

    #[test]
    fn clear_forgets_the_root_and_report() {
        let mut impact = TopologyImpact::default();
        let mut worker = Worker::default();
        impact.launch(
            &mut worker,
            MISSING_DB,
            endpoint("root"),
            SignalToUI::default(),
        );
        assert!(settle(&mut impact));
        impact.clear();
        assert!(!impact.active());
        assert!(impact.graph().is_none());
        assert_eq!(
            impact.status(),
            "Trace relationships in both directions from the selection."
        );
    }

    #[test]
    fn invalidate_result_hides_the_report_but_keeps_the_root_for_a_rerun() {
        let mut impact = TopologyImpact::default();
        let mut worker = Worker::default();
        impact.launch(
            &mut worker,
            MISSING_DB,
            endpoint("root"),
            SignalToUI::default(),
        );
        assert!(settle(&mut impact));
        impact.invalidate_result();
        assert!(impact.active());
        assert!(impact.available());
        assert!(impact.graph().is_none());
        assert_eq!(impact.status(), "root · Ready to trace relationships.");
        let status = finished(&mut impact, MISSING_DB, endpoint("root"));
        assert_eq!(status, "root · PostgreSQL connection failed");
    }

    #[test]
    fn reply_arriving_after_clear_is_discarded() {
        let mut impact = TopologyImpact::default();
        let mut worker = Worker::default();
        impact.launch(
            &mut worker,
            MISSING_DB,
            endpoint("root"),
            SignalToUI::default(),
        );
        impact.clear();
        assert!(settle(&mut impact));
        assert!(impact.graph().is_none());
        assert_eq!(
            impact.status(),
            "Trace relationships in both directions from the selection."
        );
    }

    fn incoming(edges: Vec<GraphEdge>) -> std::collections::HashMap<String, Vec<GraphEdge>> {
        let mut table: std::collections::HashMap<String, Vec<GraphEdge>> =
            std::collections::HashMap::new();
        for edge in edges {
            table.entry(edge.to.id.clone()).or_default().push(edge);
        }
        table
    }

    struct TableReader(std::collections::HashMap<String, Vec<GraphEdge>>);

    impl Frontier for TableReader {
        fn frontier(
            &mut self,
            nodes: &[GraphNode],
            _limit: usize,
            direction: EdgeDirection,
        ) -> impl std::future::Future<
            Output = Result<Vec<(Vec<GraphEdge>, bool)>, cmdb_view::ViewError>,
        > + Send {
            let ids: std::collections::HashSet<&str> =
                nodes.iter().map(|node| node.id.as_str()).collect();
            let mut edges = Vec::new();
            for list in self.0.values() {
                for edge in list {
                    let hit = match direction {
                        EdgeDirection::Incoming => ids.contains(edge.to.id.as_str()),
                        EdgeDirection::Outgoing => ids.contains(edge.from.id.as_str()),
                    };
                    if hit {
                        edges.push(edge.clone());
                    }
                }
            }
            std::future::ready(Ok(vec![(edges, false)]))
        }
    }

    fn run_trace(root: &GraphNode, edges: Vec<GraphEdge>) -> Result<ImpactTrace, String> {
        let table = incoming(edges);
        let mut reader = TableReader(table);
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .map_err(|error| error.to_string())?;
        runtime.block_on(impact_trace(root, &mut reader, &TraceScope::default()))
    }

    fn witness_distances(trace: &ImpactTrace) -> Vec<usize> {
        trace
            .witnesses
            .iter()
            .map(|(distance, _)| *distance)
            .collect()
    }

    #[tokio::test]
    async fn deployed_trace_excludes_hidden_intermediates_and_their_dependents() -> TestResult {
        let node =
            |id: &str| fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, id);
        let mut elsewhere = node("visible");
        elsewhere.region = "eu-central-1".into();
        let root = node("root");
        let mut reader = TableReader(incoming(vec![
            fixtures::edge(&node("visible"), &root, "references", "model"),
            fixtures::edge(&elsewhere, &root, "references", "model"),
            fixtures::edge(&node("excluded"), &root, "references", "model"),
            fixtures::edge(&node("behind"), &node("excluded"), "references", "model"),
        ]));
        let rows = ["root", "visible", "behind"].map(|id| crate::data::Row {
            account: fixtures::ACCOUNT.into(),
            region: fixtures::REGION.into(),
            kind: fixtures::KIND.into(),
            id: id.into(),
            ..Default::default()
        });
        let scope = TraceScope::new(Some(&rows));
        let trace = impact_trace(&root, &mut reader, &scope).await?;
        assert_eq!(witness_distances(&trace), vec![1]);
        assert!(trace.evidence.contains("visible"));
        assert!(!trace.evidence.contains("excluded"));
        assert!(!trace.evidence.contains("behind"));
        assert!(trace.status.contains("verified deployments only"));
        Ok(())
    }

    #[test]
    fn impact_trace_assigns_each_dependent_to_its_hop() -> TestResult {
        let root = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "root");
        let level_one = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "l1");
        let level_two = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "l2");
        let edges = vec![
            GraphEdge {
                from: level_one.clone(),
                to: root.clone(),
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            },
            GraphEdge {
                from: level_two.clone(),
                to: level_one.clone(),
                relation: "uses".to_owned(),
                provenance: "scan".to_owned(),
            },
        ];

        let trace = run_trace(&root, edges)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

        assert_eq!(witness_distances(&trace), vec![1, 2]);
        assert_eq!(
            trace.status,
            "2 reachable within 3 hops · H1 1 / H2 1 / H3 0"
        );
        assert!(trace.evidence.contains("1 | ") && trace.evidence.contains("2 | "));
        Ok(())
    }

    #[test]
    fn impact_trace_stops_at_a_cycle_without_double_counting() -> TestResult {
        let root = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "root");
        let peer = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "peer");

        let edges = vec![
            GraphEdge {
                from: peer.clone(),
                to: root.clone(),
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            },
            GraphEdge {
                from: root.clone(),
                to: peer.clone(),
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            },
        ];

        let trace = run_trace(&root, edges)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

        assert_eq!(witness_distances(&trace), vec![1]);
        assert_eq!(
            trace.status,
            "1 reachable within 3 hops · H1 1 / H2 0 / H3 0"
        );
        Ok(())
    }

    #[test]
    fn impact_trace_finds_outgoing_neighbors_from_the_frontier() -> TestResult {
        let root = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "root");
        let child = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "child");
        let edges = vec![GraphEdge {
            from: root.clone(),
            to: child.clone(),
            relation: "uses".to_owned(),
            provenance: "model".to_owned(),
        }];

        let trace = run_trace(&root, edges)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

        assert_eq!(witness_distances(&trace), vec![1]);
        assert_eq!(
            trace.status,
            "1 reachable within 3 hops · H1 1 / H2 0 / H3 0"
        );
        assert!(trace.evidence.contains("child"));
        Ok(())
    }

    #[test]
    fn impact_trace_expands_both_directions_in_one_layer() -> TestResult {
        let root = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "root");
        let incoming = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "in");
        let outgoing = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "out");
        let edges = vec![
            GraphEdge {
                from: incoming.clone(),
                to: root.clone(),
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            },
            GraphEdge {
                from: root.clone(),
                to: outgoing.clone(),
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            },
        ];

        let trace = run_trace(&root, edges)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

        assert_eq!(witness_distances(&trace), vec![1, 1]);
        assert_eq!(
            trace.status,
            "2 reachable within 3 hops · H1 2 / H2 0 / H3 0"
        );
        Ok(())
    }

    #[test]
    fn impact_trace_follows_an_outgoing_chain_per_hop() -> TestResult {
        let root = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "root");
        let level_one = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "l1");
        let level_two = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "l2");
        let edges = vec![
            GraphEdge {
                from: root.clone(),
                to: level_one.clone(),
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            },
            GraphEdge {
                from: level_one.clone(),
                to: level_two.clone(),
                relation: "uses".to_owned(),
                provenance: "scan".to_owned(),
            },
        ];

        let trace = run_trace(&root, edges)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

        assert_eq!(witness_distances(&trace), vec![1, 2]);
        assert_eq!(
            trace.status,
            "2 reachable within 3 hops · H1 1 / H2 1 / H3 0"
        );
        Ok(())
    }

    #[test]
    fn impact_trace_stops_at_the_dependent_limit_and_says_so() -> TestResult {
        let root = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "root");

        let edges: Vec<GraphEdge> = (0..(MAX_DEPENDENTS + 10))
            .map(|index| GraphEdge {
                from: fixtures::node(
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    fixtures::KIND,
                    &format!("dep{index:03}"),
                ),
                to: root.clone(),
                relation: "uses".to_owned(),
                provenance: "model".to_owned(),
            })
            .collect();

        let trace = run_trace(&root, edges)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

        assert_eq!(
            trace.witnesses.len(),
            MAX_DEPENDENTS,
            "the cap bounds witnesses"
        );
        assert_eq!(
            trace.status,
            format!(
                "at least {MAX_DEPENDENTS} reachable within 3 hops · observed H1 {MAX_DEPENDENTS} / H2 0 / H3 0 · scan limited"
            )
        );
        Ok(())
    }

    #[test]
    fn impact_status_marks_a_truncated_scan() {
        assert_eq!(
            impact_status(3, &[1, 2, 0], true),
            "at least 3 reachable within 3 hops · observed H1 1 / H2 2 / H3 0 · scan limited"
        );
        assert_eq!(
            impact_status(3, &[1, 2, 0], false),
            "3 reachable within 3 hops · H1 1 / H2 2 / H3 0"
        );
    }

    #[test]
    fn impact_evidence_lists_each_witness_with_distance_and_provenance() -> TestResult {
        let root = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "root");
        let source = fixtures::node(fixtures::ACCOUNT, fixtures::REGION, fixtures::KIND, "src");
        let status = impact_status(1, &[1, 0, 0], false);
        let witnesses = vec![(
            1,
            GraphEdge {
                from: source,
                to: root.clone(),
                relation: "depends-on".to_owned(),
                provenance: "scan".to_owned(),
            },
        )];

        let evidence = impact_evidence(&root, &status, &witnesses)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

        assert!(evidence.starts_with("Recorded relationships for"));
        assert!(evidence.contains(&status));
        assert!(evidence.contains("1 | "));
        assert!(evidence.contains("depends-on [scan]"));
        Ok(())
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn an_isolated_resource_has_no_reachable_dependents() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            fixture
                .commit(
                    "topo-impact-isolated",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("root", "Root")],
                    &[],
                    1,
                )
                .await?;
            let mut impact = TopologyImpact::default();
            let status = finished(&mut impact, fixture.url(), endpoint("root"));
            assert_eq!(
                status,
                "root · 0 reachable within 3 hops · H1 0 / H2 0 / H3 0"
            );
            let graph = impact.graph().ok_or("report graph missing")?;
            assert_eq!(graph.nodes.len(), 1);
            assert!(graph.edges.is_empty());
            assert!(impact.evidence().contains("Recorded relationships for"));
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn a_chain_of_incoming_edges_is_counted_per_hop() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let (root, l1, l2) = (endpoint("root"), endpoint("level-1"), endpoint("level-2"));
            fixture
                .commit(
                    "topo-impact-chain",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("root", "Root"), ("level-1", "L1"), ("level-2", "L2")],
                    &[
                        fixtures::edge(&l1.node, &root.node, "references", "model"),
                        fixtures::edge(&l2.node, &l1.node, "references", "model"),
                    ],
                    1,
                )
                .await?;
            let mut impact = TopologyImpact::default();
            let status = finished(&mut impact, fixture.url(), root);
            assert_eq!(
                status,
                "root · 2 reachable within 3 hops · H1 1 / H2 1 / H3 0"
            );
            let graph = impact.graph().ok_or("report graph missing")?;
            assert_eq!(graph.nodes.len(), 3);
            assert_eq!(graph.edges.len(), 2);

            let at = |id: &str| {
                format!(
                    "{}/{}/{}/{}",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    fixtures::KIND,
                    id
                )
            };
            let evidence = impact.evidence();
            assert!(
                evidence.contains(&format!(
                    "1 | {} → {} | references [model]",
                    at("level-1"),
                    at("root")
                )),
                "first hop: {evidence}"
            );
            assert!(
                evidence.contains(&format!(
                    "2 | {} → {} | references [model]",
                    at("level-2"),
                    at("level-1")
                )),
                "second hop: {evidence}"
            );

            assert!(!evidence.contains(&format!("2 | {} → {}", at("level-2"), at("root"))));
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn a_cycle_counts_each_resource_once() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let (root, peer) = (endpoint("root"), endpoint("peer"));
            fixture
                .commit(
                    "topo-impact-cycle",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("root", "Root"), ("peer", "Peer")],
                    &[
                        fixtures::edge(&peer.node, &root.node, "references", "model"),
                        fixtures::edge(&root.node, &peer.node, "references", "model"),
                    ],
                    1,
                )
                .await?;
            let mut impact = TopologyImpact::default();
            let status = finished(&mut impact, fixture.url(), root);
            assert_eq!(
                status,
                "root · 1 reachable within 3 hops · H1 1 / H2 0 / H3 0"
            );
            let graph = impact.graph().ok_or("report graph missing")?;
            assert_eq!(graph.nodes.len(), 2);
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn disconnected_resources_are_not_counted() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            let (root, lone) = (endpoint("root"), endpoint("lone"));
            let other = endpoint("other");
            fixture
                .commit(
                    "topo-impact-split",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("root", "Root"), ("lone", "Lone"), ("other", "Other")],
                    &[fixtures::edge(
                        &other.node,
                        &lone.node,
                        "references",
                        "model",
                    )],
                    1,
                )
                .await?;
            let mut impact = TopologyImpact::default();
            let status = finished(&mut impact, fixture.url(), root);
            assert_eq!(
                status,
                "root · 0 reachable within 3 hops · H1 0 / H2 0 / H3 0"
            );
            let graph = impact.graph().ok_or("report graph missing")?;
            assert_eq!(graph.nodes.len(), 1);
            fixture.finish().await
        })
    }

    #[test]
    #[ignore = "requires INVENTORY_POSTGRES_URL with CREATEDB"]
    fn an_unknown_root_is_reported_as_missing_from_the_snapshot() -> TestResult {
        supervised_async(|| async {
            let fixture = fixtures::Fixture::new().await?;
            fixture
                .commit(
                    "topo-impact-unknown",
                    fixtures::ACCOUNT,
                    fixtures::REGION,
                    &[("root", "Root")],
                    &[],
                    1,
                )
                .await?;
            let mut impact = TopologyImpact::default();
            let status = finished(&mut impact, fixture.url(), endpoint("ghost"));
            assert_eq!(
                status,
                "ghost · The starting resource no longer exists in this inventory snapshot"
            );
            assert!(impact.graph().is_none());
            fixture.finish().await
        })
    }
}
