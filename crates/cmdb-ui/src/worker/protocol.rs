use super::graph_tasks::GroupPageRequest;
use super::{Filter, GraphNode, WorkerEvent};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) const COMMAND_CAPACITY: usize = 32;
pub(super) const EVENT_CAPACITY: usize = 64;

pub(super) enum Command {
    Refresh {
        revision: u64,
        filter: Filter,
    },
    Expand {
        revision: u64,
        node: GraphNode,
        wiring: bool,
        /// Set for an explorer request; its answer echoes this ticket.
        ticket: Option<u64>,
    },
    PageMore {
        revision: u64,
        filter: Filter,
    },
    /// One page of a neighbour group of an expanded root; shares the expansion revision.
    Page {
        revision: u64,
        node: GraphNode,
        group: GroupPageRequest,
        ticket: u64,
    },
    Stop,
    /// One bounded read of stored relationships for the ontology tab.
    Ontology {
        revision: u64,
        kind_counts: Vec<(String, usize)>,
    },
}

pub(super) struct Output {
    pub revision: Option<u64>,
    pub event: WorkerEvent,
}

#[derive(Default)]
pub(super) struct Revisions {
    serial: AtomicU64,
    page: AtomicU64,
    graph: AtomicU64,
    explore: AtomicU64,
    ontology: AtomicU64,
}

impl Revisions {
    pub fn refresh(&self) -> Result<u64, String> {
        let revision = self.next()?;
        self.page.store(revision, Ordering::Release);
        self.graph.store(revision, Ordering::Release);
        Ok(revision)
    }

    /// A new schema read supersedes any earlier one still running.
    pub fn ontology(&self) -> Result<u64, String> {
        let revision = self.next()?;
        self.ontology.store(revision, Ordering::Release);
        Ok(revision)
    }

    pub fn expand(&self) -> Result<u64, String> {
        let revision = self.next()?;
        self.graph.store(revision, Ordering::Release);
        Ok(revision)
    }

    /// Explorer loads have their own revision: only another explorer load supersedes
    /// them, never a refresh, a filter change or a plain selection expansion.
    pub fn explore(&self) -> Result<u64, String> {
        let revision = self.next()?;
        self.explore.store(revision, Ordering::Release);
        Ok(revision)
    }

    pub fn page(&self) -> u64 {
        self.page.load(Ordering::Acquire)
    }

    fn next(&self) -> Result<u64, String> {
        self.serial
            .try_update(Ordering::AcqRel, Ordering::Acquire, |value| {
                value.checked_add(1)
            })
            .map(|previous| previous.saturating_add(1))
            .map_err(|_| "inventory request revision exhausted".to_owned())
    }

    pub fn accepts(&self, output: &Output) -> bool {
        let Some(revision) = output.revision else {
            return true;
        };
        let latest = match &output.event {
            WorkerEvent::Snapshot { .. }
            | WorkerEvent::PortableRejected { .. }
            | WorkerEvent::PageMore { .. }
            | WorkerEvent::Estate { .. } => &self.page,
            WorkerEvent::GraphStatus { .. }
            | WorkerEvent::Graph { .. }
            | WorkerEvent::ExploreAnswer { .. }
            | WorkerEvent::HarnessGraph { .. } => &self.graph,
            WorkerEvent::Ontology { .. } => &self.ontology,
        };
        latest.load(Ordering::Acquire) == revision
    }

    /// Whether the explorer revision is still `revision`, so a load answering it is current.
    pub fn explore_current(&self, revision: u64) -> bool {
        self.explore.load(Ordering::Acquire) == revision
    }

    pub fn accepts_command(&self, command: &Command) -> bool {
        match command {
            Command::Refresh { revision, .. } | Command::PageMore { revision, .. } => {
                self.page() == *revision
            }
            Command::Expand {
                revision, ticket, ..
            } => {
                let latest = if ticket.is_some() {
                    &self.explore
                } else {
                    &self.graph
                };
                latest.load(Ordering::Acquire) == *revision
            }
            Command::Page { revision, .. } => self.explore.load(Ordering::Acquire) == *revision,
            Command::Stop => false,
            Command::Ontology { revision, .. } => {
                self.ontology.load(Ordering::Acquire) == *revision
            }
        }
    }
}

pub(super) fn current_events(
    outputs: impl Iterator<Item = Output>,
    revisions: &Revisions,
) -> Vec<WorkerEvent> {
    let mut explore = Vec::new();
    let (status, graph, page, appended, estate, ontology) = outputs
        .take(EVENT_CAPACITY)
        .filter(|output| revisions.accepts(output))
        .fold(
            (None, None, None, None, None, None),
            |(status, graph, page, appended, estate, ontology), output| {
                let rejected = matches!(&page, Some(WorkerEvent::PortableRejected { .. }));
                match output.event {
                    event @ WorkerEvent::ExploreAnswer { .. } => {
                        // Every explorer answer is owed; none may be coalesced away.
                        explore.push(event);
                        (status, graph, page, appended, estate, ontology)
                    }
                    event @ WorkerEvent::GraphStatus { .. } => {
                        (Some(event), graph, page, appended, estate, ontology)
                    }
                    event @ (WorkerEvent::Graph { .. } | WorkerEvent::HarnessGraph { .. }) => {
                        (status, Some(event), page, appended, estate, ontology)
                    }
                    WorkerEvent::Snapshot { .. } if rejected => {
                        (status, graph, page, None, None, ontology)
                    }
                    event @ WorkerEvent::Snapshot { .. } => {
                        (status, graph, Some(event), None, estate, ontology)
                    }
                    event @ WorkerEvent::PortableRejected { .. } => {
                        // Rejection is absorbing for every page-domain success,
                        // whether that success was queued before or after it.
                        (status, graph, Some(event), None, None, ontology)
                    }
                    WorkerEvent::PageMore { .. } if rejected => {
                        (status, graph, page, None, None, ontology)
                    }
                    event @ WorkerEvent::PageMore { .. } => {
                        (status, graph, page, Some(event), estate, ontology)
                    }
                    WorkerEvent::Estate { .. } if rejected => {
                        (status, graph, page, appended, None, ontology)
                    }
                    event @ WorkerEvent::Estate { .. } => {
                        (status, graph, page, appended, Some(event), ontology)
                    }
                    event @ WorkerEvent::Ontology { .. } => {
                        (status, graph, page, appended, estate, Some(event))
                    }
                }
            },
        );
    status
        .into_iter()
        .chain(graph)
        .chain(page)
        .chain(appended)
        .chain(estate)
        .chain(ontology)
        .chain(explore)
        .collect()
}

#[cfg(test)]
#[path = "protocol/tests.rs"]
mod tests;
