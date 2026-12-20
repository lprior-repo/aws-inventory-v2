#[cfg(test)]
mod tests;

use super::*;

pub(super) struct WorkerContext {
    commands: CommandReceiver<Command>,
    events: SyncSender<Output>,
    signal: SignalToUI,
    cancellation: Cancellation,
    revisions: Arc<Revisions>,
}

impl WorkerContext {
    pub fn new(
        commands: CommandReceiver<Command>,
        events: SyncSender<Output>,
        signal: SignalToUI,
        cancellation: Cancellation,
        revisions: Arc<Revisions>,
    ) -> Self {
        Self {
            commands,
            events,
            signal,
            cancellation,
            revisions,
        }
    }

    fn emit(&self, revision: u64, event: WorkerEvent) -> bool {
        let output = Output {
            revision: Some(revision),
            event,
        };
        if self.cancellation.is_stopped() || !self.revisions.accepts(&output) {
            return !self.cancellation.is_stopped();
        }
        self.publish(output)
    }

    fn publish(&self, output: Output) -> bool {
        match self.events.send(output) {
            Ok(()) => {
                self.signal.set();
                true
            }
            Err(error) => {
                tracing::debug!(error = %error, "CMDB UI disconnected worker output");
                false
            }
        }
    }

    fn report_failure(&self, error: String) {
        let graph = graph_failure(format!("database unavailable · {error}"));
        if self.publish(Output {
            revision: None,
            event: graph,
        }) {
            self.publish(Output {
                revision: None,
                event: database_error(error),
            });
        }
    }

    fn run_commands(&mut self, runtime: &tokio::runtime::Runtime, mut state: WorkerState) {
        let result = std::iter::repeat(()).try_for_each(|()| {
            let Some(command) = self.commands.blocking_recv() else {
                return Err(());
            };
            if self.cancellation.is_stopped() || matches!(command, Command::Stop) {
                return Err(());
            }
            if !self.revisions.accepts_command(&command) {
                // A superseded explorer request still owes its one answer.
                if let Some(ticket) = explore_ticket(&command) {
                    self.publish(Output {
                        revision: None,
                        event: WorkerEvent::ExploreAnswer {
                            ticket,
                            outcome: ExploreOutcome::Superseded,
                        },
                    });
                }
                return Ok(());
            }
            self.process(command, runtime, &mut state)
                .then_some(())
                .ok_or(())
        });
        if result.is_err() {
            tracing::debug!("CMDB worker command intake closed");
        }
    }

    fn process(
        &mut self,
        command: Command,
        runtime: &tokio::runtime::Runtime,
        state: &mut WorkerState,
    ) -> bool {
        let _entered = runtime.enter();
        match command {
            Command::Refresh { revision, filter } => {
                let Some(refresh) = runtime.block_on(self.cancellation.run(prepare_refresh(state)))
                else {
                    return false;
                };
                if !self.accept_refresh(state, revision, filter, refresh) {
                    return false;
                }
                if self.revisions.page() != revision {
                    return true;
                }
                if state.portable_rejection.is_some() {
                    // The rejection event already clears failed evidence or
                    // preserves the current view for empty input. A following
                    // graph error must not clear an otherwise preserved view.
                    return true;
                }
                let status =
                    runtime.block_on(self.cancellation.run(query_graph(state, None, false)));
                status.is_some_and(|event| {
                    (matches!(event, WorkerEvent::GraphStatus { .. })
                        || self.emit(revision, state.graph_status()))
                        && self.emit(revision, event)
                })
            }
            Command::Expand {
                revision,
                node,
                wiring,
                ticket,
            } => {
                let event = runtime.block_on(self.cancellation.run(query_graph(
                    state,
                    Some(node),
                    wiring,
                )));
                match ticket {
                    Some(ticket) => {
                        let status = self.emit(revision, state.graph_status());
                        self.answer_explore(ticket, revision, event) && status
                    }
                    None => event.is_some_and(|event| {
                        (matches!(event, WorkerEvent::GraphStatus { .. })
                            || self.emit(revision, state.graph_status()))
                            && self.emit(revision, event)
                    }),
                }
            }
            Command::Page {
                revision,
                node,
                group,
                ticket,
            } => {
                let event = runtime.block_on(self.cancellation.run(query_page(state, node, group)));
                self.answer_explore(ticket, revision, event)
            }
            Command::PageMore { revision, filter } => {
                // Refresh and append share a page revision, independent of graph selection.
                let event = load_more(state, filter);
                self.emit(revision, event)
            }
            Command::Stop => false,
            Command::Ontology {
                revision,
                kind_counts,
            } => {
                let event = runtime.block_on(
                    self.cancellation
                        .run(super::ontology::ontology_pass(state, &kind_counts)),
                );
                event.is_some_and(|event| self.emit(revision, event))
            }
        }
    }

    /// Publishes the one answer an explorer request owes. It carries the graph only
    /// while the request's revision is still current; otherwise it is superseded.
    /// A cancelled query is superseded too, unless the worker is stopping.
    fn answer_explore(&self, ticket: u64, revision: u64, event: Option<WorkerEvent>) -> bool {
        let outcome = match event {
            Some(WorkerEvent::Graph { graph, error })
                if self.revisions.explore_current(revision) =>
            {
                ExploreOutcome::Loaded { graph, error }
            }
            _ => ExploreOutcome::Superseded,
        };
        self.publish(Output {
            revision: None,
            event: WorkerEvent::ExploreAnswer { ticket, outcome },
        }) && !self.cancellation.is_stopped()
    }

    fn accept_refresh(
        &self,
        state: &mut WorkerState,
        revision: u64,
        filter: Filter,
        refresh: Result<PreparedRefresh, String>,
    ) -> bool {
        if self.cancellation.is_stopped() {
            return false;
        }
        if self.revisions.page() != revision {
            return true;
        }
        let (snapshot, estate) = apply_refresh(state, filter, refresh);
        // An accepted estate belongs to the database session, not the filter.
        // Deliver it even if the user changes filters before draining the queue.
        self.emit(revision, snapshot)
            && estate.is_none_or(|event| {
                self.publish(Output {
                    revision: None,
                    event,
                })
            })
    }

    /// The first table page (and estate map) for a database session.
    fn initial_refresh(
        &mut self,
        runtime: &tokio::runtime::Runtime,
        state: &mut WorkerState,
    ) -> bool {
        let Some(refresh) = runtime.block_on(self.cancellation.run(prepare_refresh(state))) else {
            return false;
        };
        self.accept_refresh(state, 0, Filter::default(), refresh)
    }
}

pub(super) fn run_worker(config: WorkerConfig, mut context: WorkerContext) {
    let runtime = match Builder::new_current_thread().enable_all().build() {
        Ok(runtime) => runtime,
        Err(error) => {
            context.report_failure(format!("worker runtime unavailable · {error}"));
            return;
        }
    };
    let _entered = runtime.enter();
    let startup = runtime.block_on(context.cancellation.run(startup(config)));
    match startup {
        Some(Ok((mut state, initial))) => {
            let started = context.emit(0, state.graph_status())
                && match initial {
                    Some(initial) => context.emit(0, initial),
                    None => context.initial_refresh(&runtime, &mut state),
                };
            if started {
                context.run_commands(&runtime, state);
            }
        }
        Some(Err(error)) => context.report_failure(error),
        None => tracing::debug!("CMDB worker startup cancelled"),
    }
    runtime.shutdown_timeout(Duration::from_millis(100));
}

/// The ticket of an explorer command, which owes exactly one answer.
fn explore_ticket(command: &Command) -> Option<u64> {
    match command {
        Command::Expand { ticket, .. } => *ticket,
        Command::Page { ticket, .. } => Some(*ticket),
        _ => None,
    }
}
