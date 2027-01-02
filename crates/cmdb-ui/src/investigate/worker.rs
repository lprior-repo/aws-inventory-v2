use super::fields::{FieldLabels, FieldNames};
use super::tree::InvestigationRecord;
use crate::portable::{PortableConfig, reader as portable};
use cmdb_view::Database;
use inventory_read::model::{GraphNode, StoredResource, resource_key};
use makepad_widgets::makepad_platform::thread::SignalToUI;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender, TryRecvError};
use std::thread::{self, JoinHandle};
use tokio::runtime::Builder;
use tokio::sync::watch;
use tokio::task::JoinHandle as TaskHandle;

#[derive(Clone, Debug)]
struct Request {
    generation: u64,
    database_url: Option<String>,
    portable: Option<PortableConfig>,
    node: Option<GraphNode>,
}

#[derive(Debug)]
pub(super) enum ReaderEvent {
    Stopped {
        error: String,
    },
    Cleared {
        generation: u64,
    },
    Loaded {
        generation: u64,
        record: InvestigationRecord,
    },
    Missing {
        generation: u64,
    },
    Failed {
        generation: u64,
        error: String,
    },
}

impl ReaderEvent {
    pub(super) fn applies_to(&self, current: u64) -> bool {
        match self {
            Self::Stopped { .. } => true,
            Self::Cleared { generation }
            | Self::Loaded { generation, .. }
            | Self::Missing { generation }
            | Self::Failed { generation, .. } => *generation == current,
        }
    }
}

pub(super) struct InvestigationReader {
    request: Option<watch::Sender<Option<Request>>>,
    events: Receiver<ReaderEvent>,
    join: Option<JoinHandle<()>>,
}

impl InvestigationReader {
    pub fn start(signal: SignalToUI) -> std::io::Result<Self> {
        let (request, receiver) = watch::channel(None::<Request>);
        let (events_tx, events) = mpsc::channel();
        let join = thread::Builder::new()
            .name("cmdb-investigation-reader".to_owned())
            .spawn(move || run(receiver, events_tx, signal))?;
        Ok(Self {
            request: Some(request),
            events,
            join: Some(join),
        })
    }

    pub fn request(&self, request: Option<RequestData>) {
        let Some(sender) = self.request.as_ref() else {
            return;
        };
        sender.send_replace(request.map(|item_request| Request {
            generation: item_request.generation,
            database_url: item_request.database_url,
            portable: item_request.portable,
            node: item_request.node,
        }));
    }

    pub fn drain(&self) -> (Vec<ReaderEvent>, bool) {
        drain_events(&self.events)
    }
}

fn drain_events(events: &Receiver<ReaderEvent>) -> (Vec<ReaderEvent>, bool) {
    let mut drained = Vec::new();
    loop {
        match events.try_recv() {
            Ok(event) => drained.push(event),
            Err(TryRecvError::Empty) => return (drained, false),
            Err(TryRecvError::Disconnected) => return (drained, true),
        }
    }
}

pub(super) struct RequestData {
    pub generation: u64,
    pub database_url: Option<String>,
    pub portable: Option<PortableConfig>,
    pub node: Option<GraphNode>,
}

impl Drop for InvestigationReader {
    fn drop(&mut self) {
        drop(self.request.take());
        if let Some(join) = self.join.take() {
            match join.join() {
                Ok(()) | Err(_) => {}
            }
        }
    }
}

struct Session {
    url: String,
    database: Arc<Database>,
    fields: FieldLoad,
}

struct PortableSession {
    resources: Arc<Vec<StoredResource>>,
    fields: FieldLabels,
}

enum FieldLoad {
    Pending(TaskHandle<Result<FieldLabels, FieldLabels>>),
    Ready(FieldLabels),
    Retry,
}

impl FieldLoad {
    fn start(database: &Arc<Database>) -> Self {
        let loader = Arc::clone(database);
        Self::Pending(tokio::spawn(
            async move { load_field_labels(&loader).await },
        ))
    }
}

impl Session {
    fn new(url: String, database: Database) -> Self {
        let inner_database = Arc::new(database);
        let fields = FieldLoad::start(&inner_database);
        Self {
            url,
            database: inner_database,
            fields,
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let FieldLoad::Pending(task) = &self.fields {
            task.abort();
        }
    }
}

async fn load_field_labels(database: &Database) -> Result<FieldLabels, FieldLabels> {
    let unavailable = |reason: String| FieldLabels::Unavailable(Arc::from(reason));
    match database.reviewed_catalog().await {
        Ok(Some(bytes)) => Ok(FieldNames::from_catalog(&bytes).map_or_else(
            |error| unavailable(format!("reviewed catalog is unreadable: {error}")),
            |names| FieldLabels::Resolved(Arc::new(names)),
        )),
        Ok(None) => Ok(unavailable("no reviewed catalog is stored".to_owned())),
        Err(error) => Err(unavailable(error.to_string())),
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Stop,
    Break,
    Continue,
}

fn changed_step(changed: Result<(), watch::error::RecvError>) -> Step {
    if changed.is_err() {
        Step::Stop
    } else {
        Step::Continue
    }
}

struct Runner {
    receiver: watch::Receiver<Option<Request>>,
    events: Sender<ReaderEvent>,
    signal: SignalToUI,
    session: Option<Session>,
}

impl Runner {
    async fn drive(mut self) {
        loop {
            if self.receiver.changed().await.is_err() {
                return;
            }
            if self.answer().await == Step::Stop {
                return;
            }
        }
    }

    async fn answer(&mut self) -> Step {
        loop {
            match self.handle_request().await {
                Step::Continue => {}
                step => return step,
            }
        }
    }

    async fn handle_request(&mut self) -> Step {
        let Some(request) = self.receiver.borrow_and_update().clone() else {
            return Step::Stop;
        };
        let Some(node) = request.node.clone() else {
            publish(
                &self.events,
                &self.signal,
                ReaderEvent::Cleared {
                    generation: request.generation,
                },
            );
            return Step::Break;
        };
        if let Some(config) = request.portable.clone() {
            return self.serve_portable(&request, &node, config);
        }
        let Some(database_url) = request.database_url.clone() else {
            publish(
                &self.events,
                &self.signal,
                ReaderEvent::Failed {
                    generation: request.generation,
                    error: "PostgreSQL or a portable snapshot is not configured".to_owned(),
                },
            );
            return Step::Break;
        };
        self.serve_database(&request, &node, &database_url).await
    }

    fn serve_portable(
        &mut self,
        request: &Request,
        node: &GraphNode,
        config: PortableConfig,
    ) -> Step {
        self.session = None;
        if request.database_url.is_some() {
            publish(
                &self.events,
                &self.signal,
                ReaderEvent::Failed {
                    generation: request.generation,
                    error: "specify only one investigation source".to_owned(),
                },
            );
            return Step::Break;
        }
        let open = match portable::read_for_inspection(&config) {
            Ok(snapshot) => {
                let fields = FieldNames::from_catalog(&snapshot.catalog).map_or_else(
                    |error| {
                        FieldLabels::Unavailable(Arc::from(format!(
                            "reviewed catalog is unreadable: {error}"
                        )))
                    },
                    |names| FieldLabels::Resolved(Arc::new(names)),
                );
                PortableSession {
                    resources: snapshot.resources,
                    fields,
                }
            }
            Err(error) => {
                publish(
                    &self.events,
                    &self.signal,
                    ReaderEvent::Failed {
                        generation: request.generation,
                        error: error.to_string(),
                    },
                );
                return Step::Break;
            }
        };
        let key = match resource_key([&node.account, &node.region, &node.kind, &node.id]) {
            Ok(key) => key,
            Err(error) => {
                publish(
                    &self.events,
                    &self.signal,
                    ReaderEvent::Failed {
                        generation: request.generation,
                        error: error.to_string(),
                    },
                );
                return Step::Break;
            }
        };
        let stored = open
            .resources
            .iter()
            .find(|stored| stored.key == key)
            .cloned();
        match stored {
            Some(present_stored) => {
                match InvestigationRecord::from_stored(present_stored, open.fields) {
                    Ok(record) => publish(
                        &self.events,
                        &self.signal,
                        ReaderEvent::Loaded {
                            generation: request.generation,
                            record,
                        },
                    ),
                    Err(error) => publish(
                        &self.events,
                        &self.signal,
                        ReaderEvent::Failed {
                            generation: request.generation,
                            error: error.to_string(),
                        },
                    ),
                }
            }
            None => publish(
                &self.events,
                &self.signal,
                ReaderEvent::Missing {
                    generation: request.generation,
                },
            ),
        }
        Step::Break
    }

    async fn serve_database(
        &mut self,
        request: &Request,
        node: &GraphNode,
        database_url: &str,
    ) -> Step {
        let Self {
            receiver,
            events,
            signal,
            session,
        } = self;
        if session
            .as_ref()
            .is_none_or(|item_session| item_session.url != database_url)
        {
            *session = None;
            let opened = tokio::select! {
                result = Database::open(database_url) => result,
                changed = receiver.changed() => return changed_step(changed),
            };
            match opened {
                Ok(resolved_opened) => {
                    *session = Some(Session::new(database_url.to_owned(), resolved_opened))
                }
                Err(error) => {
                    publish(
                        events,
                        signal,
                        ReaderEvent::Failed {
                            generation: request.generation,
                            error: error.to_string(),
                        },
                    );
                    return Step::Break;
                }
            }
        }

        let Some(present_session) = session.as_mut() else {
            return Step::Break;
        };
        if matches!(present_session.fields, FieldLoad::Retry) {
            present_session.fields = FieldLoad::start(&present_session.database);
        }
        let result = tokio::select! {
            result = present_session.database.detail(node) => result,
            changed = receiver.changed() => return changed_step(changed),
        };
        let fields = match &mut present_session.fields {
            FieldLoad::Ready(fields) => fields.clone(),
            FieldLoad::Retry => FieldLabels::Unavailable(Arc::from("catalog load pending")),
            FieldLoad::Pending(task) => {
                let loaded = tokio::select! {
                    loaded = task => loaded.unwrap_or_else(|error| Err(FieldLabels::Unavailable(Arc::from(format!("catalog load failed: {error}"))))),
                    changed = receiver.changed() => return changed_step(changed),
                };
                match loaded {
                    Ok(fields) => {
                        present_session.fields = FieldLoad::Ready(fields.clone());
                        fields
                    }
                    Err(fields) => {
                        present_session.fields = FieldLoad::Retry;
                        fields
                    }
                }
            }
        };
        match result {
            Ok(Some(stored)) => match InvestigationRecord::from_stored(stored, fields) {
                Ok(record) => publish(
                    events,
                    signal,
                    ReaderEvent::Loaded {
                        generation: request.generation,
                        record,
                    },
                ),
                Err(error) => publish(
                    events,
                    signal,
                    ReaderEvent::Failed {
                        generation: request.generation,
                        error: error.to_string(),
                    },
                ),
            },
            Ok(None) => publish(
                events,
                signal,
                ReaderEvent::Missing {
                    generation: request.generation,
                },
            ),
            Err(error) => publish(
                events,
                signal,
                ReaderEvent::Failed {
                    generation: request.generation,
                    error: error.to_string(),
                },
            ),
        }
        Step::Break
    }
}

fn run(
    receiver: watch::Receiver<Option<Request>>,
    events: Sender<ReaderEvent>,
    signal: SignalToUI,
) {
    let Ok(runtime) = Builder::new_current_thread().enable_all().build() else {
        publish(
            &events,
            &signal,
            ReaderEvent::Stopped {
                error: "Could not start the investigation runtime".to_owned(),
            },
        );
        return;
    };
    runtime.block_on(
        Runner {
            receiver,
            events,
            signal,
            session: None,
        }
        .drive(),
    );
}

fn publish(events: &Sender<ReaderEvent>, signal: &SignalToUI, event: ReaderEvent) {
    if events.send(event).is_ok() {
        signal.set();
    }
}

#[cfg(test)]
mod tests {
    use super::{ReaderEvent, Request, drain_events};
    use std::sync::mpsc;

    #[test]
    fn draining_a_live_reader_is_not_stopped() {
        let (_sender, receiver) = mpsc::channel();
        let (events, stopped) = drain_events(&receiver);
        assert!(events.is_empty());
        assert!(!stopped, "a live reader must not report stopped");
    }

    #[test]
    fn draining_reports_stopped_once_the_reader_thread_has_exited() {
        let (sender, receiver) = mpsc::channel();
        sender
            .send(ReaderEvent::Cleared { generation: 1 })
            .expect("queued event");
        drop(sender);
        let (events, stopped) = drain_events(&receiver);
        assert_eq!(
            events.len(),
            1,
            "events queued before exit are still drained"
        );
        assert!(stopped, "an exited reader must report stopped");
    }

    #[test]
    fn reader_shutdown_is_not_filtered_like_a_stale_request_error() {
        let stale = ReaderEvent::Failed {
            generation: 0,
            error: "old request".to_owned(),
        };
        assert!(!stale.applies_to(42));
        assert!(stale.applies_to(0));
        let stopped = ReaderEvent::Stopped {
            error: "runtime unavailable".to_owned(),
        };
        assert!(stopped.applies_to(42));
        assert!(stopped.applies_to(0));
    }
    use tokio::sync::watch;

    #[tokio::test]
    async fn a_new_request_is_observable_after_cancelling_the_previous_one() {
        let (sender, mut receiver) = watch::channel(None::<Request>);
        sender.send_replace(Some(Request {
            generation: 1,
            database_url: Some("postgres://first".into()),
            portable: None,
            node: None,
        }));
        assert!(receiver.changed().await.is_ok());
        assert_eq!(
            receiver
                .borrow_and_update()
                .as_ref()
                .map(|request| request.generation),
            Some(1)
        );

        sender.send_replace(Some(Request {
            generation: 2,
            database_url: Some("postgres://second".into()),
            portable: None,
            node: None,
        }));
        assert!(receiver.changed().await.is_ok());
        assert_eq!(
            receiver
                .borrow_and_update()
                .as_ref()
                .map(|request| request.generation),
            Some(2)
        );
    }

    #[tokio::test]
    async fn closing_the_request_sender_unblocks_shutdown() {
        let (sender, mut receiver) = watch::channel(None::<Request>);
        drop(sender);
        assert!(receiver.changed().await.is_err());
    }
}
