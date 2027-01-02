use super::graph_tasks::GroupPageRequest;
use super::{Filter, GraphNode, WorkerError, WorkerEvent};
use inventory_assessment::query::library::{Question, Subject};
use std::sync::atomic::{AtomicU64, Ordering};

pub(super) const COMMAND_CAPACITY: usize = 32;
pub(super) const EVENT_CAPACITY: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum RefreshSource {
    Database,
    CurrentView,
}

pub(super) enum Command {
    Refresh {
        revision: u64,
        source: RefreshSource,
        filter: Filter,
    },
    Expand {
        revision: u64,
        node: GraphNode,
        wiring: bool,
        ticket: Option<u64>,
    },
    PageMore {
        revision: u64,
        filter: Filter,
    },
    Page {
        revision: u64,
        node: GraphNode,
        group: GroupPageRequest,
        ticket: u64,
    },
    Stop,
    Ontology {
        revision: u64,
        kind_counts: Vec<(String, usize)>,
    },
    Waste {
        revision: u64,
    },
    LibraryQuestion {
        revision: u64,
        subject: Subject,
        question: Question,
    },
}

pub(super) struct Output {
    pub revision: Option<u64>,
    pub event: WorkerEvent,
}

pub(super) enum Scope {
    Page,
    Graph,
}

#[derive(Default)]
struct EstateDelivery {
    accepted_page: Option<u64>,
    pending: Option<WorkerEvent>,
}

#[derive(Default)]
pub(super) struct Revisions {
    estate: std::sync::Mutex<EstateDelivery>,
    changed: tokio::sync::Notify,
    serial: AtomicU64,
    page: AtomicU64,
    graph: AtomicU64,
    explore: AtomicU64,
    ontology: AtomicU64,
    waste: AtomicU64,
    library_question: AtomicU64,
}

impl Revisions {
    pub fn refresh(&self) -> Result<u64, WorkerError> {
        let revision = self.next()?;
        self.page.store(revision, Ordering::Release);
        self.graph.store(revision, Ordering::Release);
        self.changed.notify_waiters();
        Ok(revision)
    }

    pub fn ontology(&self) -> Result<u64, WorkerError> {
        let revision = self.next()?;
        self.ontology.store(revision, Ordering::Release);
        Ok(revision)
    }

    pub fn waste(&self) -> Result<u64, WorkerError> {
        let revision = self.next()?;
        self.waste.store(revision, Ordering::Release);
        Ok(revision)
    }

    pub fn library_question(&self) -> Result<u64, WorkerError> {
        let revision = self.next()?;
        self.library_question.store(revision, Ordering::Release);
        Ok(revision)
    }

    pub fn expand(&self) -> Result<u64, WorkerError> {
        let revision = self.next()?;
        self.graph.store(revision, Ordering::Release);
        self.changed.notify_waiters();
        Ok(revision)
    }

    pub fn explore(&self) -> Result<u64, WorkerError> {
        let revision = self.next()?;
        self.explore.store(revision, Ordering::Release);
        Ok(revision)
    }

    pub fn page(&self) -> u64 {
        self.page.load(Ordering::Acquire)
    }

    pub async fn while_current<T>(
        &self,
        scope: Scope,
        revision: u64,
        future: impl Future<Output = T>,
    ) -> Option<T> {
        let current = match scope {
            Scope::Page => &self.page,
            Scope::Graph => &self.graph,
        };
        tokio::select! {
            biased;
            () = self.wait_until_superseded(current, revision) => None,
            value = future => Some(value),
        }
    }

    async fn wait_until_superseded(&self, current: &AtomicU64, revision: u64) {
        let mut changed = std::pin::pin!(self.changed.notified());
        std::future::poll_fn(move |context| {
            if current.load(Ordering::Acquire) != revision {
                return std::task::Poll::Ready(());
            }
            if Future::poll(changed.as_mut(), context).is_ready() {
                changed.set(self.changed.notified());
                context.waker().wake_by_ref();
            }
            std::task::Poll::Pending
        })
        .await;
    }

    fn next(&self) -> Result<u64, WorkerError> {
        self.serial
            .try_update(Ordering::AcqRel, Ordering::Acquire, |value| {
                value.checked_add(1)
            })
            .map(|previous| previous.saturating_add(1))
            .map_err(|_| WorkerError::new("inventory request revision exhausted"))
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
            WorkerEvent::ExploreAnswer { .. } => &self.explore,
            WorkerEvent::GraphStatus { .. } if self.explore_current(revision) => return true,
            WorkerEvent::GraphStatus { .. }
            | WorkerEvent::Graph { .. }
            | WorkerEvent::HarnessGraph { .. } => &self.graph,
            WorkerEvent::Ontology { .. } => &self.ontology,
            WorkerEvent::Waste { .. } => &self.waste,
            WorkerEvent::LibraryQuestion { .. } => &self.library_question,
        };
        latest.load(Ordering::Acquire) == revision
    }

    fn deliver_estate(
        &self,
        page: Option<&WorkerEvent>,
        estate: Option<WorkerEvent>,
    ) -> Option<WorkerEvent> {
        if page.is_none() && estate.is_none() {
            return None;
        }
        let mut delivery = match self.estate.lock() {
            Ok(delivery) => delivery,
            Err(poisoned) => poisoned.into_inner(),
        };
        let revision = self.page();
        if let Some(present_page) = page {
            if !matches!(present_page, WorkerEvent::Snapshot { error: None, .. }) {
                *delivery = EstateDelivery::default();
                return None;
            }
            delivery.accepted_page = Some(revision);
        }
        if estate.is_some() {
            delivery.pending = estate;
        }
        if delivery.accepted_page == Some(revision) {
            return delivery.pending.take();
        }
        None
    }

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
            Command::Waste { revision } => self.waste.load(Ordering::Acquire) == *revision,
            Command::LibraryQuestion { revision, .. } => {
                self.library_question.load(Ordering::Acquire) == *revision
            }
        }
    }
}

fn current_event(output: Output, revisions: &Revisions) -> Option<WorkerEvent> {
    if revisions.accepts(&output) {
        return Some(output.event);
    }
    let WorkerEvent::ExploreAnswer { ticket, .. } = output.event else {
        return None;
    };
    Some(WorkerEvent::ExploreAnswer {
        ticket,
        outcome: super::ExploreOutcome::Superseded,
    })
}

pub(super) fn current_events(
    outputs: impl Iterator<Item = Output>,
    revisions: &Revisions,
) -> Vec<WorkerEvent> {
    let mut explore = Vec::new();
    let mut waste = None;
    let mut library_question = None;
    let (status, graph, page, appended, estate, ontology) = outputs
        .take(EVENT_CAPACITY)
        .filter_map(|output| current_event(output, revisions))
        .fold(
            (None, None, None, None, None, None),
            |(status, graph, page, appended, estate, ontology), event| {
                let rejected = matches!(
                    &page,
                    Some(
                        WorkerEvent::PortableRejected { .. }
                            | WorkerEvent::Snapshot { error: Some(_), .. }
                    )
                );
                match event {
                    WorkerEvent::ExploreAnswer { .. } => {
                        explore.push(event);
                        (status, graph, page, appended, estate, ontology)
                    }
                    WorkerEvent::Waste { .. } => {
                        waste = Some(event);
                        (status, graph, page, appended, estate, ontology)
                    }
                    WorkerEvent::LibraryQuestion { .. } => {
                        library_question = Some(event);
                        (status, graph, page, appended, estate, ontology)
                    }
                    WorkerEvent::GraphStatus { .. } => {
                        (Some(event), graph, page, appended, estate, ontology)
                    }
                    WorkerEvent::Graph { .. } | WorkerEvent::HarnessGraph { .. } => {
                        (status, Some(event), page, appended, estate, ontology)
                    }
                    WorkerEvent::Snapshot { .. } if rejected => {
                        (status, graph, page, None, None, ontology)
                    }
                    WorkerEvent::PortableRejected { .. }
                    | WorkerEvent::Snapshot { error: Some(_), .. } => {
                        (status, graph, Some(event), None, None, ontology)
                    }
                    WorkerEvent::Snapshot { .. } => {
                        (status, graph, Some(event), None, estate, ontology)
                    }
                    WorkerEvent::PageMore { .. } if rejected => {
                        (status, graph, page, None, None, ontology)
                    }
                    WorkerEvent::PageMore { .. } => {
                        (status, graph, page, Some(event), estate, ontology)
                    }
                    WorkerEvent::Estate { .. } if rejected => {
                        (status, graph, page, appended, None, ontology)
                    }
                    WorkerEvent::Estate { .. } => {
                        (status, graph, page, appended, Some(event), ontology)
                    }
                    WorkerEvent::Ontology { .. } => {
                        (status, graph, page, appended, estate, Some(event))
                    }
                }
            },
        );
    let estate_ref = revisions.deliver_estate(page.as_ref(), estate);
    status
        .into_iter()
        .chain(graph)
        .chain(page)
        .chain(appended)
        .chain(estate_ref)
        .chain(ontology)
        .chain(waste)
        .chain(library_question)
        .chain(explore)
        .collect()
}

#[cfg(test)]
#[path = "protocol/tests.rs"]
mod tests;
