mod customer;
mod estate;
mod extra_edges;
mod frame_harness;
mod graph_tasks;
mod lifecycle;
mod library;
mod ontology;
mod supplement;
pub(crate) mod tag_sources;
mod waste;
pub(crate) use cmdb_ui::portable::{projection, reader as portable};
mod protocol;
mod queries;
mod runner;
#[cfg(test)]
mod test_events;
#[cfg(test)]
pub(crate) mod tests;

pub use cmdb_ui::portable::{PortableConfig, PortableDeployment, PortableReadError};
pub use estate::DeploymentRule;

use crate::data::{Counts, Filter, Graph, Row};
use cmdb_view::{Database, GraphConnection, GraphLimits};
use estate::Deployed;
pub use graph_tasks::GroupPageRequest;
use graph_tasks::{GraphAccess, database_error, graph_failure};
use inventory_read::model::GraphNode;
use lifecycle::{Cancellation, Shutdown, shutdown_channel};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use projection::graph_from_edges;
use protocol::{COMMAND_CAPACITY, Command, EVENT_CAPACITY, Output, Revisions, current_events};
use queries::{
    PreparedRefresh, apply_refresh, load_more, prepare_refresh, query_graph, query_page,
};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use tokio::runtime::Builder;
use tokio::sync::mpsc::{Receiver as CommandReceiver, Sender as CommandSender};

const PAGE_LIMIT: usize = 500;
const TAG_LIMIT: usize = 256;
pub const DEFAULT_GRAPH_LIMITS: GraphLimits = GraphLimits {
    depth: 2,
    nodes: 200,
    edges: 500,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerError(String);

impl WorkerError {
    fn new(message: impl Into<String>) -> Self {
        Self(message.into())
    }
}

impl std::fmt::Display for WorkerError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for WorkerError {}

impl std::ops::Deref for WorkerError {
    type Target = str;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl From<String> for WorkerError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

impl From<&str> for WorkerError {
    fn from(message: &str) -> Self {
        Self(message.to_owned())
    }
}

impl From<WorkerError> for String {
    fn from(error: WorkerError) -> Self {
        error.0
    }
}

impl PartialEq<String> for WorkerError {
    fn eq(&self, other: &String) -> bool {
        self.0 == *other
    }
}

impl PartialEq<&str> for WorkerError {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<WorkerError> for String {
    fn eq(&self, other: &WorkerError) -> bool {
        *self == other.0
    }
}

impl PartialEq<WorkerError> for &str {
    fn eq(&self, other: &WorkerError) -> bool {
        *self == other.0
    }
}

pub fn parse_lod_config(config: &str) -> Result<GraphLimits, WorkerError> {
    let parts: Vec<&str> = config.split(':').collect();
    let [depth_part, nodes_part, edges_part] = parts.as_slice() else {
        return Err(format!("CMDB_UI_LOD requires depth:nodes:edges, got: {config}").into());
    };
    let depth: u8 = depth_part
        .parse()
        .map_err(|_| format!("invalid depth: {depth_part}"))?;
    let nodes: usize = nodes_part
        .parse()
        .map_err(|_| format!("invalid nodes: {nodes_part}"))?;
    let edges: usize = edges_part
        .parse()
        .map_err(|_| format!("invalid edges: {edges_part}"))?;
    let limits = GraphLimits {
        depth,
        nodes,
        edges,
    };

    if depth == 0 || depth > graph_tasks::POSTGRES_MAX_DEPTH {
        return Err(format!(
            "CMDB_UI_LOD depth must be between 1 and {}, got: {depth}",
            graph_tasks::POSTGRES_MAX_DEPTH
        )
        .into());
    }
    if nodes == 0 || nodes > graph_tasks::POSTGRES_MAX_NODES {
        return Err(format!(
            "CMDB_UI_LOD nodes must be between 1 and {}, got: {nodes}",
            graph_tasks::POSTGRES_MAX_NODES
        )
        .into());
    }
    if edges == 0 || edges > graph_tasks::POSTGRES_MAX_EDGES {
        return Err(format!(
            "CMDB_UI_LOD edges must be between 1 and {}, got: {edges}",
            graph_tasks::POSTGRES_MAX_EDGES
        )
        .into());
    }
    Ok(limits)
}

#[derive(Clone)]
pub struct WorkerConfig {
    pub database: Option<String>,
    pub portable: Option<PortableConfig>,
    pub graph_url: Option<String>,
    pub graph_name: Option<String>,
    pub graph_limits: GraphLimits,
    pub frame_harness: Option<crate::frame_harness::FrameConfig>,

    pub deployment: DeploymentRule,
    pub timeouts: RefreshTimeouts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RefreshTimeouts {
    pub refresh: Duration,

    pub classify: Duration,
}

impl Default for RefreshTimeouts {
    fn default() -> Self {
        Self {
            refresh: Duration::from_secs(10),
            classify: Duration::from_secs(60),
        }
    }
}

impl std::fmt::Debug for WorkerConfig {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let database = self.database.as_deref().map(|target| {
            if inventory_read::model::is_postgres_url(target) {
                "[PostgreSQL URL redacted]"
            } else {
                target
            }
        });
        let graph_url = self.graph_url.as_ref().map(|_| "[Graph URL redacted]");
        formatter
            .debug_struct("WorkerConfig")
            .field("database", &database)
            .field("portable", &self.portable)
            .field("graph_url", &graph_url)
            .field("graph_name", &self.graph_name)
            .field("graph_limits", &self.graph_limits)
            .field("frame_harness", &self.frame_harness)
            .field("timeouts", &self.timeouts)
            .finish()
    }
}

impl PartialEq for WorkerConfig {
    fn eq(&self, other: &Self) -> bool {
        self.database == other.database
            && self.portable == other.portable
            && self.graph_url == other.graph_url
            && self.graph_name == other.graph_name
            && self.graph_limits == other.graph_limits
            && self.frame_harness == other.frame_harness
            && std::ptr::fn_addr_eq(self.deployment, other.deployment)
            && self.timeouts == other.timeouts
    }
}

impl Default for WorkerConfig {
    fn default() -> Self {
        Self {
            database: None,
            portable: None,
            graph_url: None,
            graph_name: None,
            graph_limits: DEFAULT_GRAPH_LIMITS,
            frame_harness: None,
            deployment: inventory_deployment::classify,
            timeouts: RefreshTimeouts::default(),
        }
    }
}

#[derive(Debug)]
pub enum ExploreOutcome {
    Loaded { graph: Graph, error: Option<String> },
    Superseded,
}

#[derive(Debug)]
pub enum WorkerEvent {
    GraphStatus {
        error: Option<String>,
    },
    Snapshot {
        counts: Counts,
        rows: Vec<Row>,
        total: u64,
        has_more: bool,
        error: Option<String>,
    },
    PortableRejected {
        error: String,
        preserve_view: bool,
    },
    PageMore {
        filter: Filter,
        rows: Vec<Row>,
        has_more: bool,
        error: Option<String>,
    },
    Graph {
        graph: Graph,
        error: Option<String>,
    },

    ExploreAnswer {
        ticket: u64,
        outcome: ExploreOutcome,
    },
    HarnessGraph {
        graph: crate::dag::graph::DagGraph,
        resources: u64,
        edges: u64,
    },

    Estate {
        estate: crate::data::Estate,
        error: Option<String>,
    },

    Ontology {
        model: crate::ontology::model::OntologyModel,
        samples: Vec<crate::ontology::model::RelationSample>,
        error: Option<String>,
    },

    Waste {
        report: Result<crate::cost::model::CostReport, String>,
    },

    LibraryQuestion {
        result: crate::question_library::model::LibraryResult,
    },
}

pub struct DataWorker {
    commands: CommandSender<Command>,
    events: Option<Receiver<Output>>,
    revisions: Arc<Revisions>,
    shutdown: Shutdown,
    thread: Option<JoinHandle<()>>,
    disconnect_reported: AtomicBool,
    terminal_error_delivered: AtomicBool,
    #[cfg(test)]
    pending_test_events: std::cell::RefCell<test_events::WaitState>,
}

impl DataWorker {
    pub fn start(config: WorkerConfig, signal: SignalToUI) -> Self {
        let (commands, receiver) = tokio::sync::mpsc::channel(COMMAND_CAPACITY);
        let (events, outputs) = mpsc::sync_channel(EVENT_CAPACITY);
        let revisions = Arc::new(Revisions::default());
        let (shutdown, cancellation) = shutdown_channel();
        let worker_revisions = Arc::clone(&revisions);
        let thread = thread::spawn(move || {
            let context = runner::WorkerContext::new(
                receiver,
                events,
                signal,
                cancellation,
                worker_revisions,
            );
            runner::run_worker(config, context);
        });
        Self {
            commands,
            events: Some(outputs),
            revisions,
            shutdown,
            thread: Some(thread),
            disconnect_reported: AtomicBool::new(false),
            terminal_error_delivered: AtomicBool::new(false),
            #[cfg(test)]
            pending_test_events: std::cell::RefCell::default(),
        }
    }

    pub fn refresh(&self, filter: Filter) -> Result<(), WorkerError> {
        self.request_rows(filter, protocol::RefreshSource::Database)
    }

    pub(crate) fn filter_rows(&self, filter: Filter) -> Result<(), WorkerError> {
        self.request_rows(filter, protocol::RefreshSource::CurrentView)
    }

    fn request_rows(
        &self,
        filter: Filter,
        source: protocol::RefreshSource,
    ) -> Result<(), WorkerError> {
        let permit = self.commands.try_reserve().map_err(command_error)?;
        #[cfg(test)]
        self.check_test_command().map_err(WorkerError::from)?;
        let revision = self.revisions.refresh()?;
        #[cfg(test)]
        self.pending_test_events
            .borrow_mut()
            .begin(revision, true)
            .map_err(WorkerError::from)?;
        permit.send(Command::Refresh {
            revision,
            source,
            filter,
        });
        Ok(())
    }

    pub fn load_more(&self, filter: Filter) -> Result<(), WorkerError> {
        let permit = self.commands.try_reserve().map_err(command_error)?;
        permit.send(Command::PageMore {
            revision: self.revisions.page(),
            filter,
        });
        Ok(())
    }

    #[cfg(test)]
    pub fn expand(&self, node: GraphNode) -> Result<(), WorkerError> {
        self.expand_wired(node, false)
    }

    pub fn expand_wired(&self, node: GraphNode, wiring: bool) -> Result<(), WorkerError> {
        self.expand_explored(node, wiring, None)
    }

    pub fn expand_explored(
        &self,
        node: GraphNode,
        wiring: bool,
        ticket: Option<u64>,
    ) -> Result<(), WorkerError> {
        let permit = self.commands.try_reserve().map_err(command_error)?;
        #[cfg(test)]
        self.check_test_command().map_err(WorkerError::from)?;
        let revision = if ticket.is_some() {
            self.revisions.explore()?
        } else {
            self.revisions.expand()?
        };
        #[cfg(test)]
        self.pending_test_events
            .borrow_mut()
            .begin(revision, false)
            .map_err(WorkerError::from)?;
        permit.send(Command::Expand {
            revision,
            node,
            wiring,
            ticket,
        });
        Ok(())
    }

    pub fn page(
        &self,
        node: GraphNode,
        group: GroupPageRequest,
        ticket: u64,
    ) -> Result<(), WorkerError> {
        let permit = self.commands.try_reserve().map_err(command_error)?;
        #[cfg(test)]
        self.check_test_command().map_err(WorkerError::from)?;
        let revision = self.revisions.explore()?;
        #[cfg(test)]
        self.pending_test_events
            .borrow_mut()
            .begin(revision, false)
            .map_err(WorkerError::from)?;
        permit.send(Command::Page {
            revision,
            node,
            group,
            ticket,
        });
        Ok(())
    }

    pub fn invalidate_graph(&self) -> Result<(), WorkerError> {
        self.revisions.expand()?;
        #[cfg(test)]
        self.pending_test_events.borrow_mut().cancel_graph();
        Ok(())
    }

    pub fn ontology(&self, kind_counts: Vec<(String, usize)>) -> Result<(), WorkerError> {
        let permit = self.commands.try_reserve().map_err(command_error)?;
        let revision = self.revisions.ontology()?;
        permit.send(Command::Ontology {
            revision,
            kind_counts,
        });
        Ok(())
    }

    pub fn waste(&self) -> Result<(), WorkerError> {
        let permit = self.commands.try_reserve().map_err(command_error)?;
        let revision = self.revisions.waste()?;
        permit.send(Command::Waste { revision });
        Ok(())
    }

    pub fn library_question(
        &self,
        subject: inventory_assessment::query::library::Subject,
        question: inventory_assessment::query::library::Question,
    ) -> Result<(), WorkerError> {
        let permit = self.commands.try_reserve().map_err(command_error)?;
        let revision = self.revisions.library_question()?;
        permit.send(Command::LibraryQuestion {
            revision,
            subject,
            question,
        });
        Ok(())
    }

    pub fn is_closed(&self) -> bool {
        self.commands.is_closed()
    }

    pub fn drain(&self) -> Vec<WorkerEvent> {
        self.events.as_ref().map_or_else(Vec::new, |events| {
            let mut drained = self.drain_channel(events.try_iter());
            self.note_terminal_error(&drained);
            self.report_disconnect(events, &mut drained);
            drained
        })
    }

    fn drain_channel(&self, outputs: impl Iterator<Item = Output>) -> Vec<WorkerEvent> {
        #[cfg(test)]
        {
            self.drain_test_events(outputs)
        }
        #[cfg(not(test))]
        {
            current_events(outputs, &self.revisions)
        }
    }

    fn note_terminal_error(&self, drained: &[WorkerEvent]) {
        if drained.iter().any(is_terminal_error) {
            self.terminal_error_delivered.store(true, Ordering::Release);
        }
    }

    fn report_disconnect(&self, events: &Receiver<Output>, drained: &mut Vec<WorkerEvent>) {
        if self.disconnect_reported.load(Ordering::Acquire)
            || self.terminal_error_delivered.load(Ordering::Acquire)
        {
            return;
        }
        match events.try_recv() {
            Err(TryRecvError::Disconnected) => {
                self.disconnect_reported.store(true, Ordering::Release);
                drained.push(database_error(
                    "inventory worker stopped without publishing a result".to_owned(),
                ));
            }
            Ok(output) => {
                let late = self.drain_channel(std::iter::once(output));
                self.note_terminal_error(&late);
                drained.extend(late);
            }
            Err(TryRecvError::Empty) => {}
        }
    }
}

fn is_terminal_error(event: &WorkerEvent) -> bool {
    match event {
        WorkerEvent::Snapshot { error, .. } | WorkerEvent::Graph { error, .. } => error.is_some(),
        WorkerEvent::PortableRejected { .. } => true,
        WorkerEvent::GraphStatus { .. }
        | WorkerEvent::PageMore { .. }
        | WorkerEvent::ExploreAnswer { .. }
        | WorkerEvent::HarnessGraph { .. }
        | WorkerEvent::Estate { .. }
        | WorkerEvent::Ontology { .. }
        | WorkerEvent::Waste { .. }
        | WorkerEvent::LibraryQuestion { .. } => false,
    }
}

impl Drop for DataWorker {
    fn drop(&mut self) {
        self.shutdown.stop();
        drop(self.events.take());
        if let Err(error) = self.commands.try_send(Command::Stop) {
            tracing::debug!(error = %error, "CMDB worker stop already signaled");
        }
        join_worker_thread(self.thread.take());
    }
}

fn join_worker_thread(worker: Option<JoinHandle<()>>) {
    if let Some(worker) = worker
        && worker.join().is_err()
    {
        tracing::error!("CMDB data worker panicked");
    }
}

fn command_error(error: tokio::sync::mpsc::error::TrySendError<()>) -> WorkerError {
    match error {
        tokio::sync::mpsc::error::TrySendError::Full(()) => {
            WorkerError::new("inventory worker queue is full")
        }
        tokio::sync::mpsc::error::TrySendError::Closed(()) => {
            WorkerError::new("inventory worker stopped")
        }
    }
}

enum WorkerSource {
    Database(Box<DatabaseWorkerSource>),
    Portable { config: PortableConfig },
}

struct DatabaseWorkerSource {
    graph: GraphAccess,
    database: Database,
    url: String,
}

struct WorkerState {
    source: WorkerSource,
    page: PageState,
    deployment: DeploymentRule,
    timeouts: RefreshTimeouts,
    deployed: Deployed,
    portable_rejection: Option<PortableReadError>,
}

impl WorkerState {
    fn rejected_event(&self) -> Option<WorkerEvent> {
        self.portable_rejection
            .as_ref()
            .map(|error| WorkerEvent::PortableRejected {
                error: error.message.clone(),
                preserve_view: error.preserve_view(),
            })
    }

    fn graph_status(&self) -> WorkerEvent {
        if let Some(error) = &self.portable_rejection {
            return WorkerEvent::GraphStatus {
                error: Some(error.message.clone()),
            };
        }
        match &self.source {
            WorkerSource::Database(source) => source.graph.status(),
            WorkerSource::Portable { .. } => WorkerEvent::GraphStatus {
                error: Some(portable::GRAPH_UNAVAILABLE.to_owned()),
            },
        }
    }
}

struct PageState {
    filter: Filter,

    next: Option<usize>,

    total: u64,

    sent: u64,
}

impl PageState {
    fn new(filter: Filter, next: Option<usize>, total: u64, sent: u64) -> Self {
        Self {
            filter,
            next,
            total,
            sent,
        }
    }
}

fn report_timing(phase: &'static str, start: std::time::Instant) {
    if std::env::var("CMDB_UI_WORKER_TIMING").as_deref() == Ok("1") {
        cmdb_ui::output::stderr(format_args!(
            "cmdb-worker phase={phase} elapsed_ms={}\n",
            start.elapsed().as_millis()
        ));
    }
}

async fn startup(
    mut config: WorkerConfig,
) -> Result<(WorkerState, Option<WorkerEvent>), WorkerError> {
    if let Some(portable) = config.portable.clone() {
        if config.database.is_some() {
            return Err("specify only one inventory source".into());
        }
        if config.graph_url.is_some() || config.graph_name.is_some() {
            return Err("portable snapshots do not use a graph service".into());
        }
        let state = WorkerState {
            source: WorkerSource::Portable { config: portable },
            page: PageState::new(Filter::default(), None, 0, 0),
            deployment: config.deployment,
            timeouts: config.timeouts,
            deployed: Deployed::default(),
            portable_rejection: None,
        };
        return Ok((state, None));
    }
    let url = match config.database.take() {
        Some(url) => url,
        None => return Err("missing --database URL".into()),
    };
    tokio::time::timeout(Duration::from_secs(10), setup(url, config))
        .await
        .map_err(|_| WorkerError::new("database startup timed out after 10 seconds"))?
}

async fn setup(
    url: String,
    config: WorkerConfig,
) -> Result<(WorkerState, Option<WorkerEvent>), WorkerError> {
    let database = Database::open_refresh_session(&url)
        .await
        .map_err(|error| WorkerError::new(error.to_string()))?;
    let initial = if config.frame_harness.is_some() {
        let (graph, resources, edges) = frame_harness::load(&database)
            .await
            .map_err(WorkerError::new)?;
        Some(WorkerEvent::HarnessGraph {
            graph,
            resources,
            edges,
        })
    } else {
        None
    };
    let graph = GraphAccess::new(config.graph_url, config.graph_name, config.graph_limits);
    let state = WorkerState {
        source: WorkerSource::Database(Box::new(DatabaseWorkerSource { graph, database, url })),
        page: PageState::new(Filter::default(), None, 0, 0),
        deployment: config.deployment,
        timeouts: config.timeouts,
        deployed: Deployed::default(),
        portable_rejection: None,
    };
    Ok((state, initial))
}
