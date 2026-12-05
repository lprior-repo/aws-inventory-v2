use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{self, Receiver, TryRecvError};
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
const PATH_TIMEOUT: Duration = Duration::from_secs(8);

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
    valid: bool,
    response: Receiver<Result<PathResult, String>>,
}

struct PathResult {
    graph: Option<Graph>,
    message: String,
    chain: String,
    evidence: String,
}

#[derive(Default)]
pub(crate) struct TopologyPath {
    pub start: Option<Endpoint>,
    pub target: Option<Endpoint>,
    pending: Option<PendingPath>,
    result: Option<Result<PathResult, String>>,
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
            self.result = None;
            if let Some(pending) = &mut self.pending {
                pending.valid = false;
            }
        }
    }

    pub fn clear(&mut self) {
        self.start = None;
        self.target = None;
        self.invalidate_result();
    }

    pub fn invalidate_result(&mut self) {
        self.result = None;
        if let Some(pending) = &mut self.pending {
            pending.valid = false;
        }
    }

    pub fn can_search(&self) -> bool {
        self.pending.is_none() && self.start.is_some() && self.target.is_some()
    }

    pub fn launch(&mut self, database: &str, wake: SignalToUI) {
        let (Some(from), Some(to), true) = (&self.start, &self.target, self.can_search()) else {
            return;
        };
        let (request_from, request_to) = (from.node.clone(), to.node.clone());
        let (source, target) = (request_from.clone(), request_to.clone());
        let database = database.to_owned();
        let (reply, response) = mpsc::sync_channel(1);
        let spawn = std::thread::Builder::new()
            .name("cmdb-topology-path".to_owned())
            .spawn(move || {
                let result = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .map_err(|error| error.to_string())
                    .and_then(|runtime| {
                        runtime.block_on(async {
                            tokio::time::timeout(PATH_TIMEOUT, trace(&database, &source, &target))
                                .await
                                .map_err(|_| "Path search timed out after 8 seconds".to_owned())?
                        })
                    });
                if reply.send(result).is_ok() {
                    wake.set();
                }
            });
        match spawn {
            Ok(_) => {
                self.result = None;
                self.pending = Some(PendingPath {
                    from: request_from,
                    to: request_to,
                    valid: true,
                    response,
                });
            }
            Err(error) => self.result = Some(Err(format!("Could not start path search · {error}"))),
        }
    }

    pub fn poll(&mut self) -> bool {
        let Some(pending) = &self.pending else {
            return false;
        };
        let reply = match pending.response.try_recv() {
            Ok(reply) => reply,
            Err(TryRecvError::Empty) => return false,
            Err(TryRecvError::Disconnected) => {
                Err("Path search stopped before returning".to_owned())
            }
        };
        if pending.valid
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

    pub fn status(&self) -> &str {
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

async fn trace(database: &str, from: &GraphNode, to: &GraphNode) -> Result<PathResult, String> {
    let database = Database::open(database)
        .await
        .map_err(|error| error.to_string())?;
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
    let mut pending = VecDeque::from([(source, 0_u8)]);
    let mut limited = false;
    'traversal: while !discovered.contains_key(&target) {
        let Some((current, depth)) = pending.pop_front() else {
            break;
        };
        if depth >= MAX_HOPS {
            limited = true;
            continue;
        }
        let (edges, more) = snapshot
            .outgoing_edges(&GraphNode::from(&current), MAX_BRANCH)
            .await
            .map_err(|error| error.to_string())?;
        limited |= more;
        for edge in edges {
            let neighbor = edge.to.resource_key().map_err(|error| error.to_string())?;
            if discovered.contains_key(&neighbor) {
                continue;
            }
            if discovered.len() >= MAX_RESOURCES {
                limited = true;
                break;
            }
            let found = neighbor == target;
            pending.push_back((neighbor.clone(), depth.saturating_add(1)));
            discovered.insert(neighbor, Some(edge));
            if found {
                break 'traversal;
            }
        }
    }
    if discovered.contains_key(&target) {
        let edges = path_edges(target, &discovered)?;
        let result = path_result(&mut snapshot, from, edges, limited).await?;
        snapshot.finish().await.map_err(|error| error.to_string())?;
        return Ok(result);
    }
    snapshot.finish().await.map_err(|error| error.to_string())?;
    Ok(PathResult {
        graph: None,
        message: if limited {
            "No directed path found before reaching the search limits".to_owned()
        } else {
            "No directed path exists in the recorded relationships".to_owned()
        },
        chain: String::new(),
        evidence: String::new(),
    })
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
) -> Result<PathResult, String> {
    let hops = edges.len();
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
                    .map(String::as_str)
                    .unwrap_or(edge.from.as_str()),
                identities
                    .get(edge.to.as_str())
                    .map(String::as_str)
                    .unwrap_or(edge.to.as_str()),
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
    let mut chain = root.id.clone();
    for edge in &graph.edges {
        let to = graph
            .nodes
            .iter()
            .find(|node| node.key == edge.to)
            .ok_or_else(|| "A path edge is missing its target resource".to_owned())?;
        chain.push_str(&format!("  — {} →  {}", edge.label, to.id));
    }
    let noun = if hops == 1 { "hop" } else { "hops" };
    let message = if limited {
        format!("Directed path found · {hops} {noun} · search hit at least one limit")
    } else {
        format!("Directed path found · {hops} {noun}")
    };
    Ok(PathResult {
        graph: Some(graph),
        evidence,
        message,
        chain,
    })
}
