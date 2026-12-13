use inventory_read::model::{EdgeDirection, FRONTIER_BATCH};
use std::collections::HashSet;
use std::fmt::Write;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use cmdb_view::Database;
use inventory_read::model::GraphNode;
use makepad_widgets::makepad_platform::thread::SignalToUI;

use crate::data::Graph;
use crate::topology_path::Endpoint;
use crate::worker::projection::{apply_resource_row, graph_from_edges};

const MAX_HOPS: usize = 3;
const MAX_DEPENDENTS: usize = 120;
const MAX_EDGES_PER_NODE: usize = 64;
const TIMEOUT: Duration = Duration::from_secs(8);

struct ImpactReport {
    graph: Graph,
    status: String,
    evidence: String,
}

struct PendingImpact {
    receiver: Receiver<Result<ImpactReport, String>>,
    valid: bool,
}

#[derive(Default)]
pub(crate) struct TopologyImpact {
    root: Option<Endpoint>,
    pending: Option<PendingImpact>,
    report: Option<Result<ImpactReport, String>>,
}

impl TopologyImpact {
    pub fn launch(&mut self, database: &str, root: Endpoint, wake: SignalToUI) {
        if !self.available() {
            return;
        }
        let database = database.to_owned();
        let node = root.node.clone();
        let (send, receive) = mpsc::sync_channel(1);
        self.root = Some(root);
        self.report = None;
        match std::thread::Builder::new()
            .name("cmdb-topology-impact".to_owned())
            .spawn(move || {
                let report = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| error.to_string())
                    .and_then(|runtime| {
                        runtime.block_on(async {
                            tokio::time::timeout(TIMEOUT, trace(&database, &node))
                                .await
                                .map_err(|_| "Impact search timed out after 8 seconds".to_owned())?
                        })
                    });
                if send.send(report).is_ok() {
                    wake.set();
                }
            }) {
            Ok(_) => {
                self.pending = Some(PendingImpact {
                    receiver: receive,
                    valid: true,
                });
            }
            Err(error) => {
                self.report = Some(Err(format!("Could not start impact search · {error}")))
            }
        }
    }

    pub fn clear(&mut self) {
        self.root = None;
        self.invalidate_result();
    }

    /// Hide completed evidence while retaining the selected root so the trace
    /// can be run again after deliberately returning to neighborhood view.
    pub fn invalidate_result(&mut self) {
        self.report = None;
        if let Some(pending) = &mut self.pending {
            pending.valid = false;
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
        if pending.valid && self.active() {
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
            return "Trace which recorded resources can reach the selection through incoming edges.".to_owned();
        };
        let status = match &self.report {
            Some(Ok(report)) => report.status.as_str(),
            Some(Err(error)) => error.as_str(),
            None if self.pending.as_ref().is_some_and(|pending| pending.valid) => {
                "Tracing incoming relationships…"
            }
            None => "Ready to trace incoming relationships.",
        };
        format!("{} · {status}", root.node.id)
    }
}

async fn trace(database: &str, root: &GraphNode) -> Result<ImpactReport, String> {
    let database = Database::open(database)
        .await
        .map_err(|error| error.to_string())?;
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
    let mut seen = HashSet::from([root_key]);
    let mut frontier = vec![root.clone()];
    let mut witnesses = Vec::new();
    let mut hops = [0_usize; MAX_HOPS];
    let mut limited = false;
    'traverse: for (depth, layer) in hops.iter_mut().enumerate() {
        if frontier.is_empty() {
            break;
        }
        let mut next = Vec::new();
        for group in frontier.chunks(FRONTIER_BATCH) {
            let pages = snapshot
                .edge_frontier(group, MAX_EDGES_PER_NODE, EdgeDirection::Incoming)
                .await
                .map_err(|error| error.to_string())?;
            for (edges, more) in pages {
                limited |= more;
                for edge in edges {
                    let from = edge
                        .from
                        .resource_key()
                        .map_err(|error| error.to_string())?;
                    if seen.contains(&from) {
                        continue;
                    }
                    if witnesses.len() >= MAX_DEPENDENTS {
                        limited = true;
                        break 'traverse;
                    }
                    seen.insert(from);
                    *layer = layer.saturating_add(1);
                    let distance = depth.saturating_add(1);
                    next.push(edge.from.clone());
                    witnesses.push((distance, edge));
                }
            }
        }
        frontier = next;
    }

    let describe =
        |node: &GraphNode| format!("{}/{}/{}/{}", node.account, node.region, node.kind, node.id);
    let count = witnesses.len();
    let qualifier = if limited { "at least " } else { "" };
    let distances = if limited { "observed " } else { "" };
    let [first, second, third] = hops;
    let status = format!(
        "{qualifier}{count} reachable within 3 hops · {distances}H1 {first} / H2 {second} / H3 {third}{}",
        if limited { " · scan limited" } else { "" }
    );
    let mut evidence = format!(
        "Recorded incoming reachability for {}\n{status}\nMinimum observed distance | Source → Target | Relationship [provenance]\n",
        describe(root)
    );
    for (distance, edge) in &witnesses {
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
        impact.pending = Some(PendingImpact {
            receiver,
            valid: true,
        });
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
        assert!(impact.active());
        assert!(!impact.available());
        assert!(impact.status().contains("Ready"));
        assert!(impact.poll());
        assert!(impact.available());
        assert!(impact.graph().is_none());
        assert!(impact.evidence().is_empty());
        assert!(!impact.status().contains("old status"));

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

        let send = pending(&mut impact);
        impact.clear();
        assert!(!impact.active());
        assert!(!impact.available());
        drop(send);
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
        impact.launch(database, root, SignalToUI::default());
        assert!(settle(impact), "impact worker never replied");
        impact.status()
    }

    #[test]
    fn status_without_a_root_explains_what_the_trace_does() {
        let impact = TopologyImpact::default();
        assert_eq!(
            impact.status(),
            "Trace which recorded resources can reach the selection through incoming edges."
        );
        assert!(!impact.active());
        assert!(impact.available());
        assert!(impact.graph().is_none());
        assert_eq!(impact.evidence(), "");
    }

    #[test]
    fn launch_shows_the_tracing_status_and_blocks_relaunch() {
        let mut impact = TopologyImpact::default();
        impact.launch(MISSING_DB, endpoint("root"), SignalToUI::default());
        assert!(impact.active());
        assert!(!impact.available());
        assert_eq!(impact.status(), "root · Tracing incoming relationships…");
        assert!(impact.graph().is_none());
        assert!(settle(&mut impact));
        assert!(impact.available());
    }

    #[test]
    fn launch_with_an_unreachable_database_surfaces_the_error_text() {
        let mut impact = TopologyImpact::default();
        let status = finished(&mut impact, MISSING_DB, endpoint("root"));
        // The trace ran and reported that the database could not be reached.
        assert_eq!(status, "root · PostgreSQL connection failed");
        assert!(impact.graph().is_none());
    }

    #[test]
    fn launch_is_refused_while_a_trace_is_pending() {
        let mut impact = TopologyImpact::default();
        impact.launch(MISSING_DB, endpoint("root"), SignalToUI::default());
        let before = impact.status();
        impact.launch(MISSING_DB, endpoint("other"), SignalToUI::default());
        assert_eq!(impact.status(), before);
        assert!(settle(&mut impact));
        // The refused launch left the pending trace's root in place.
        assert!(impact.status().starts_with("root · "));
    }

    #[test]
    fn clear_forgets_the_root_and_report() {
        let mut impact = TopologyImpact::default();
        impact.launch(MISSING_DB, endpoint("root"), SignalToUI::default());
        assert!(settle(&mut impact));
        impact.clear();
        assert!(!impact.active());
        assert!(impact.graph().is_none());
        assert_eq!(
            impact.status(),
            "Trace which recorded resources can reach the selection through incoming edges."
        );
    }

    #[test]
    fn invalidate_result_hides_the_report_but_keeps_the_root_for_a_rerun() {
        let mut impact = TopologyImpact::default();
        impact.launch(MISSING_DB, endpoint("root"), SignalToUI::default());
        assert!(settle(&mut impact));
        impact.invalidate_result();
        assert!(impact.active());
        assert!(impact.available());
        assert!(impact.graph().is_none());
        assert_eq!(
            impact.status(),
            "root · Ready to trace incoming relationships."
        );
        let status = finished(&mut impact, MISSING_DB, endpoint("root"));
        assert_eq!(status, "root · PostgreSQL connection failed");
    }

    #[test]
    fn reply_arriving_after_clear_is_discarded() {
        let mut impact = TopologyImpact::default();
        impact.launch(MISSING_DB, endpoint("root"), SignalToUI::default());
        impact.clear();
        assert!(settle(&mut impact));
        assert!(impact.graph().is_none());
        assert_eq!(
            impact.status(),
            "Trace which recorded resources can reach the selection through incoming edges."
        );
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
            assert!(
                impact
                    .evidence()
                    .contains("Recorded incoming reachability for")
            );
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
            // Each evidence row names the resources at that hop, the
            // relationship and where it was recorded.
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
            // Hop 2 does not skip the middle resource to reach the root.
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
