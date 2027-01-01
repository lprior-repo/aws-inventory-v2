use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cmdb_view::Database;
use inventory_read::model::{GraphEdge, GraphNode};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use tokio::sync::{mpsc as queue, oneshot};
use tokio::time::Instant;

use crate::data::{Estate, Row};
use crate::topology_impact::{self, ImpactReport};
use crate::topology_path::{self, PathResult};

mod deployments;
pub(crate) use deployments::Deployments;

#[derive(Clone)]
enum TraceSource {
    Database(Option<Arc<Vec<Row>>>),
    Estate(Arc<Deployments>),
}

#[derive(Default)]
pub(crate) struct TraceScope<'a>(Option<std::collections::HashSet<[&'a str; 4]>>);

impl<'a> TraceScope<'a> {
    pub(crate) fn new(rows: Option<&'a [Row]>) -> Self {
        Self(rows.map(|item_rows| {
            item_rows
                .iter()
                .map(|row| {
                    [
                        row.account.as_str(),
                        row.region.as_str(),
                        row.kind.as_str(),
                        row.id.as_str(),
                    ]
                })
                .collect()
        }))
    }

    pub(crate) fn restricted(&self) -> bool {
        self.0.is_some()
    }

    pub(crate) fn contains(&self, node: &GraphNode) -> bool {
        self.0.as_ref().is_none_or(|keys| {
            keys.contains(&[
                node.account.as_str(),
                node.region.as_str(),
                node.kind.as_str(),
                node.id.as_str(),
            ])
        })
    }

    pub(crate) fn permits(&self, edge: &GraphEdge) -> bool {
        self.contains(&edge.from) && self.contains(&edge.to)
    }
}

const TRACE_TIMEOUT: Duration = Duration::from_secs(8);
const QUEUE_LIMIT: usize = 2;

pub(crate) struct Pending<T> {
    pub receiver: mpsc::Receiver<Result<T, String>>,
    cancel: Option<oneshot::Sender<()>>,
}

impl<T> Pending<T> {
    pub fn invalidate(&mut self) {
        drop(self.cancel.take());
    }

    pub fn valid(&self) -> bool {
        self.cancel.is_some()
    }

    #[cfg(test)]
    pub fn fixture(receiver: mpsc::Receiver<Result<T, String>>) -> Self {
        Self {
            receiver,
            cancel: Some(oneshot::channel().0),
        }
    }
}

struct Ticket<T> {
    expires: Instant,
    cancelled: oneshot::Receiver<()>,
    reply: mpsc::SyncSender<Result<T, String>>,
    wake: SignalToUI,
}

enum Job {
    Path(GraphNode, GraphNode, TraceSource, Ticket<PathResult>),
    Impact(GraphNode, TraceSource, Ticket<ImpactReport>),
}

#[derive(Default)]
pub(crate) struct Worker {
    deployments: Option<Arc<Deployments>>,
    deployment_count: Option<usize>,
    active: Option<Session>,
    retiring: Vec<JoinHandle<()>>,
}

struct Session {
    target: Arc<str>,
    jobs: queue::Sender<Job>,
    shutdown: oneshot::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub(crate) fn set_deployment_count(&mut self, count: Option<u64>) {
        self.deployment_count = count.and_then(|n| usize::try_from(n).ok());
    }

    pub(crate) fn set_deployments(&mut self, estate: Option<&Estate>) {
        self.deployments = estate.and_then(Deployments::capture);
    }

    fn trace_source(&self, deployed_only: bool) -> Result<TraceSource, String> {
        if !deployed_only {
            return Ok(TraceSource::Database(
                self.deployments
                    .as_ref()
                    .map(|snapshot| Arc::clone(&snapshot.rows)),
            ));
        }
        let snapshot = self
            .deployments
            .as_ref()
            .filter(|snapshot| Some(snapshot.rows.len()) == self.deployment_count)
            .ok_or("Trace unavailable · refresh the deployment snapshot and relationships")?;
        Ok(TraceSource::Estate(Arc::clone(snapshot)))
    }

    pub fn stop(&mut self) {
        if let Some(session) = self.active.take() {
            drop(session.shutdown);
            if let Some(thread) = session.thread {
                self.retiring.push(thread);
            }
        }
        self.retiring.retain(|thread| !thread.is_finished());
    }

    pub fn path(
        &mut self,
        target: &str,
        from: GraphNode,
        to: GraphNode,
        wake: SignalToUI,
    ) -> Result<Pending<PathResult>, String> {
        let source = self.trace_source(crate::data::deployed_only())?;
        self.submit(target, wake, |ticket| Job::Path(from, to, source, ticket))
    }

    pub fn impact(
        &mut self,
        target: &str,
        root: GraphNode,
        wake: SignalToUI,
    ) -> Result<Pending<ImpactReport>, String> {
        let source = self.trace_source(crate::data::deployed_only())?;
        self.submit(target, wake, |ticket| Job::Impact(root, source, ticket))
    }

    fn submit<T>(
        &mut self,
        target: &str,
        wake: SignalToUI,
        job: impl FnOnce(Ticket<T>) -> Job,
    ) -> Result<Pending<T>, String> {
        let expires = Instant::now()
            .checked_add(TRACE_TIMEOUT)
            .ok_or("Invalid trace deadline")?;
        if self
            .active
            .as_ref()
            .is_none_or(|s| s.target.as_ref() != target || s.jobs.is_closed())
        {
            self.stop();
            if self.retiring.len() >= 2 {
                return Err("Previous topology workers are still stopping".to_owned());
            }
            self.active = Some(Session::start(target)?);
        }
        let session = self.active.as_ref().ok_or("Topology worker unavailable")?;
        let (reply, receiver) = mpsc::sync_channel(1);
        let (cancel, cancelled) = oneshot::channel();
        session
            .jobs
            .try_send(job(Ticket {
                expires,
                cancelled,
                reply,
                wake,
            }))
            .map_err(|error| match error {
                queue::error::TrySendError::Full(_) => "Topology worker queue is full",
                queue::error::TrySendError::Closed(_) => "Topology worker stopped",
            })?;
        Ok(Pending {
            receiver,
            cancel: Some(cancel),
        })
    }
}

impl Session {
    fn start(target: &str) -> Result<Self, String> {
        let inner_target: Arc<str> = target.into();
        let database = Arc::clone(&inner_target);
        let (jobs, receiver) = queue::channel(QUEUE_LIMIT);
        let (shutdown, stopped) = oneshot::channel();
        let thread = thread::Builder::new()
            .name("cmdb-topology".to_owned())
            .spawn(move || {
                let runtime = match tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                {
                    Ok(runtime) => runtime,
                    Err(error) => {
                        tracing::error!(%error, "Topology runtime unavailable");
                        return;
                    }
                };
                runtime.block_on(async {
                    tokio::select! {
                        biased;
                        _ = stopped => {},
                        () = run(&database, receiver) => {},
                    }
                });
                drop(runtime);
            })
            .map_err(|error| format!("Could not start topology worker · {error}"))?;
        Ok(Self {
            target: inner_target,
            jobs,
            shutdown,
            thread: Some(thread),
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        self.stop();
    }
}

async fn run(target: &str, mut jobs: queue::Receiver<Job>) {
    let mut database = None;
    while let Some(job) = jobs.recv().await {
        match job {
            Job::Path(from, to, source, ticket) => {
                ticket
                    .run("Path", async {
                        match source {
                            TraceSource::Estate(snapshot) => {
                                topology_path::trace_estate(&snapshot, &from, &to).await
                            }
                            TraceSource::Database(rows) => {
                                let db = connect(target, &mut database).await?;
                                let scope = TraceScope::new(rows.as_deref().map(Vec::as_slice));
                                topology_path::trace(db, &from, &to, &scope).await
                            }
                        }
                    })
                    .await;
            }
            Job::Impact(root, source, ticket) => {
                ticket
                    .run("Impact", async {
                        match source {
                            TraceSource::Estate(snapshot) => {
                                topology_impact::trace_estate(&snapshot, &root).await
                            }
                            TraceSource::Database(rows) => {
                                let db = connect(target, &mut database).await?;
                                let scope = TraceScope::new(rows.as_deref().map(Vec::as_slice));
                                topology_impact::trace(db, &root, &scope).await
                            }
                        }
                    })
                    .await;
            }
        }
    }
}

async fn connect<'a>(
    target: &str,
    database: &'a mut Option<Database>,
) -> Result<&'a Database, String> {
    if database.is_none() {
        *database = Some(
            Database::open_topology(target, TRACE_TIMEOUT)
                .await
                .map_err(|error| error.to_string())?,
        );
    }
    database
        .as_ref()
        .ok_or_else(|| "Database unavailable".to_owned())
}

impl<T> Ticket<T> {
    async fn run(self, kind: &str, trace: impl Future<Output = Result<T, String>>) {
        let Self {
            expires,
            cancelled,
            reply,
            wake,
        } = self;
        let result = tokio::select! {
            biased;
            _ = cancelled => Err("Search cancelled".to_owned()),
            () = tokio::time::sleep_until(expires) => Err(format!("{kind} search timed out after 8 seconds")),
            result = trace => result,
        };
        if reply.send(result).is_ok() {
            wake.set();
        }
    }
}

#[cfg(test)]
mod tests;
