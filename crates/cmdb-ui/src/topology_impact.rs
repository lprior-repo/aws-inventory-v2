use std::collections::{HashSet, VecDeque};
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
    let mut frontier = VecDeque::from([(root.clone(), 0_usize)]);
    let mut witnesses = Vec::new();
    let mut hops = [0_usize; MAX_HOPS];
    let mut limited = false;
    'traverse: while let Some((node, depth)) = frontier.pop_front() {
        let Some(layer) = hops.get_mut(depth) else {
            continue;
        };
        let (edges, more) = snapshot
            .incoming_edges(&node, MAX_EDGES_PER_NODE)
            .await
            .map_err(|error| error.to_string())?;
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
            frontier.push_back((edge.from.clone(), distance));
            witnesses.push((distance, edge));
        }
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
}
