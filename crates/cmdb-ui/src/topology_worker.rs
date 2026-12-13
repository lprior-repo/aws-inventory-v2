//! One bounded executor shared by both topology tools in a desktop session.
//! Connections are reused only for the exact same database configuration.
//! Every trace starts its own repeatable-read snapshot.

use std::sync::{Arc, mpsc};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use cmdb_view::Database;
use inventory_read::model::GraphNode;
use makepad_widgets::makepad_platform::thread::SignalToUI;
use tokio::sync::{mpsc as queue, oneshot};
use tokio::time::Instant;

use crate::topology_impact::{self, ImpactReport};
use crate::topology_path::{self, PathResult};

const TRACE_TIMEOUT: Duration = Duration::from_secs(8);
// The path and impact controls admit at most one pending request each.
const QUEUE_LIMIT: usize = 2;

pub(crate) struct Pending<T> {
    pub receiver: mpsc::Receiver<Result<T, String>>,
    cancel: Option<oneshot::Sender<()>>,
}

impl<T> Pending<T> {
    pub fn invalidate(&mut self) {
        // Closing the channel cancels running work. Even a reply already
        // queued when the selection changed must still be discarded.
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
    Path(GraphNode, GraphNode, Ticket<PathResult>),
    Impact(GraphNode, Ticket<ImpactReport>),
}

#[derive(Default)]
pub(crate) struct Worker {
    active: Option<Session>,
    // At most one previous worker can overlap a new one. Backpressure
    // prevents rapid configuration changes from accumulating threads.
    retiring: Vec<JoinHandle<()>>,
}

struct Session {
    target: Arc<str>,
    jobs: queue::Sender<Job>,
    shutdown: oneshot::Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl Worker {
    pub fn stop(&mut self) {
        if let Some(session) = self.active.take() {
            drop(session.shutdown);
            if let Some(thread) = session.thread {
                self.retiring.push(thread);
            }
        }
        // Even a finished thread may have thread-local destructors to run.
        // Joining it on the UI thread could delay closing the window.
        self.retiring.retain(|thread| !thread.is_finished());
    }

    pub fn path(
        &mut self,
        target: &str,
        from: GraphNode,
        to: GraphNode,
        wake: SignalToUI,
    ) -> Result<Pending<PathResult>, String> {
        self.submit(target, wake, |ticket| Job::Path(from, to, ticket))
    }

    pub fn impact(
        &mut self,
        target: &str,
        root: GraphNode,
        wake: SignalToUI,
    ) -> Result<Pending<ImpactReport>, String> {
        self.submit(target, wake, |ticket| Job::Impact(root, ticket))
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
        let target: Arc<str> = target.into();
        let database = Arc::clone(&target);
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
                // Keep the retiring slot until any blocking resolver finishes.
                // A timed shutdown could detach one per configuration change.
                drop(runtime);
            })
            .map_err(|error| format!("Could not start topology worker · {error}"))?;
        Ok(Self {
            target,
            jobs,
            shutdown,
            thread: Some(thread),
        })
    }
}

impl Drop for Worker {
    fn drop(&mut self) {
        // Signal shutdown even if the application is dropped without an
        // explicit shutdown event. Remaining handles may finish asynchronously.
        self.stop();
    }
}

async fn run(target: &str, mut jobs: queue::Receiver<Job>) {
    let mut database = None;
    while let Some(job) = jobs.recv().await {
        match job {
            Job::Path(from, to, ticket) => {
                ticket
                    .run("Path", async {
                        let db = connect(target, &mut database).await?;
                        topology_path::trace(db, &from, &to).await
                    })
                    .await;
            }
            Job::Impact(root, ticket) => {
                ticket
                    .run("Impact", async {
                        let db = connect(target, &mut database).await?;
                        topology_impact::trace(db, &root).await
                    })
                    .await;
            }
        }
    }
}

// SQLx rolls back and checks the connection before returning it to
// this one-slot pool. Keeping the pool bounds cancelled queries waiting
// on the server, even if a user rapidly changes selection.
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
        // Count queueing, connection setup and all reads against one deadline.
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
