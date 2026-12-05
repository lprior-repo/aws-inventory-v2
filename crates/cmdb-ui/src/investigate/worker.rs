use super::tree::InvestigationRecord;
use cmdb_view::Database;
use inventory_read::model::GraphNode;
use makepad_widgets::makepad_platform::thread::SignalToUI;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use tokio::runtime::Builder;
use tokio::sync::watch;

#[derive(Clone, Debug)]
struct Request {
    generation: u64,
    database_url: Option<String>,
    node: Option<GraphNode>,
}

#[derive(Debug)]
pub(super) enum ReaderEvent {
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

pub(super) struct InvestigationReader {
    request: watch::Sender<Option<Request>>,
    events: Receiver<ReaderEvent>,
    join: Option<JoinHandle<()>>,
}

impl InvestigationReader {
    pub fn start(signal: SignalToUI) -> Self {
        let (request, receiver) = watch::channel(None::<Request>);
        let (events_tx, events) = mpsc::channel();
        let join = thread::Builder::new()
            .name("cmdb-investigation-reader".to_owned())
            .spawn(move || run(receiver, events_tx, signal))
            .ok();
        Self {
            request,
            events,
            join,
        }
    }

    pub fn request(&self, request: Option<RequestData>) {
        self.request.send_replace(request.map(|request| Request {
            generation: request.generation,
            database_url: request.database_url,
            node: request.node,
        }));
    }

    pub fn drain(&self) -> Vec<ReaderEvent> {
        self.events.try_iter().collect()
    }
}

pub(super) struct RequestData {
    pub generation: u64,
    pub database_url: Option<String>,
    pub node: Option<GraphNode>,
}

impl Drop for InvestigationReader {
    fn drop(&mut self) {
        self.request.send_replace(None);
        if let Some(join) = self.join.take() {
            match join.join() {
                Ok(()) | Err(_) => {}
            }
        }
    }
}

fn run(
    mut receiver: watch::Receiver<Option<Request>>,
    events: Sender<ReaderEvent>,
    signal: SignalToUI,
) {
    let Ok(runtime) = Builder::new_current_thread().enable_all().build() else {
        publish(
            &events,
            &signal,
            ReaderEvent::Failed {
                generation: 0,
                error: "Could not start the investigation runtime".to_owned(),
            },
        );
        return;
    };
    runtime.block_on(async move {
        let mut database: Option<(String, Database)> = None;
        loop {
            if receiver.changed().await.is_err() {
                break;
            }
            let Some(request) = receiver.borrow_and_update().clone() else {
                break;
            };
            let Some(node) = request.node.clone() else {
                publish(
                    &events,
                    &signal,
                    ReaderEvent::Cleared {
                        generation: request.generation,
                    },
                );
                continue;
            };
            let Some(database_url) = request.database_url.clone() else {
                publish(
                    &events,
                    &signal,
                    ReaderEvent::Failed {
                        generation: request.generation,
                        error: "PostgreSQL is not configured".to_owned(),
                    },
                );
                continue;
            };

            if database
                .as_ref()
                .is_none_or(|(url, _)| url != &database_url)
            {
                let opened = tokio::select! {
                    result = Database::open(&database_url) => result,
                    changed = receiver.changed() => {
                        if changed.is_err() { break; }
                        continue;
                    }
                };
                match opened {
                    Ok(opened) => database = Some((database_url.clone(), opened)),
                    Err(error) => {
                        publish(
                            &events,
                            &signal,
                            ReaderEvent::Failed {
                                generation: request.generation,
                                error: error.to_string(),
                            },
                        );
                        continue;
                    }
                }
            }

            let Some((_, database)) = database.as_ref() else {
                continue;
            };
            let result = tokio::select! {
                result = database.detail(&node) => result,
                changed = receiver.changed() => {
                    if changed.is_err() { break; }
                    continue;
                }
            };
            match result {
                Ok(Some(stored)) => match InvestigationRecord::from_stored(stored) {
                    Ok(record) => publish(
                        &events,
                        &signal,
                        ReaderEvent::Loaded {
                            generation: request.generation,
                            record,
                        },
                    ),
                    Err(error) => publish(
                        &events,
                        &signal,
                        ReaderEvent::Failed {
                            generation: request.generation,
                            error,
                        },
                    ),
                },
                Ok(None) => publish(
                    &events,
                    &signal,
                    ReaderEvent::Missing {
                        generation: request.generation,
                    },
                ),
                Err(error) => publish(
                    &events,
                    &signal,
                    ReaderEvent::Failed {
                        generation: request.generation,
                        error: error.to_string(),
                    },
                ),
            }
        }
    });
}

fn publish(events: &Sender<ReaderEvent>, signal: &SignalToUI, event: ReaderEvent) {
    if events.send(event).is_ok() {
        signal.set();
    }
}
