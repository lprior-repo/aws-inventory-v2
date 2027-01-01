#[cfg(test)]
use super::{AtomicBool, DataWorker, EVENT_CAPACITY, mpsc, setup, shutdown_channel, thread};
#[cfg(test)]
mod tests;

use super::protocol::Scope;
use super::{
    Arc, Builder, Cancellation, Command, CommandReceiver, Duration, ExploreOutcome, Filter, Graph,
    GraphNode, Output, PreparedRefresh, Revisions, SignalToUI, SyncSender, WorkerConfig,
    WorkerEvent, WorkerState, apply_refresh, database_error, graph_failure, load_more,
    prepare_refresh, protocol, query_graph, query_page, report_timing, startup,
};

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
            Command::Refresh {
                revision,
                source,
                filter,
            } => {
                let refresh = if source == protocol::RefreshSource::CurrentView
                    && state.deployed.can_filter(filter.class)
                {
                    Ok(PreparedRefresh::Unchanged)
                } else {
                    let Some(Some(refresh)) =
                        runtime.block_on(self.cancellation.run(self.revisions.while_current(
                            Scope::Page,
                            revision,
                            super::queries::prepare_class(state, filter.class),
                        )))
                    else {
                        return !self.cancellation.is_stopped();
                    };
                    refresh
                };
                if !self.accept_refresh(state, revision, filter, refresh) {
                    return false;
                }
                if state.portable_rejection.is_some() {
                    return true;
                }
                self.run_graph(runtime, state, revision, None, false)
            }
            Command::Expand {
                revision,
                node,
                wiring,
                ticket: None,
            } => self.run_graph(runtime, state, revision, Some(node), wiring),
            Command::Expand {
                revision,
                node,
                wiring,
                ticket: Some(ticket),
            } => {
                let event = runtime.block_on(self.cancellation.run(query_graph(
                    state,
                    Some(node),
                    wiring,
                )));
                let status = match &event {
                    Some(WorkerEvent::GraphStatus { error }) => WorkerEvent::GraphStatus {
                        error: error.clone(),
                    },
                    _ => state.graph_status(),
                };
                self.emit(revision, status) && self.answer_explore(ticket, revision, event)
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
                event.is_some_and(|item_event| self.emit(revision, item_event))
            }
        }
    }

    fn run_graph(
        &mut self,
        runtime: &tokio::runtime::Runtime,
        state: &mut WorkerState,
        revision: u64,
        node: Option<GraphNode>,
        wiring: bool,
    ) -> bool {
        let Some(Some(event)) =
            runtime.block_on(self.cancellation.run(self.revisions.while_current(
                Scope::Graph,
                revision,
                query_graph(state, node, wiring),
            )))
        else {
            return !self.cancellation.is_stopped();
        };
        (matches!(event, WorkerEvent::GraphStatus { .. })
            || self.emit(revision, state.graph_status()))
            && self.emit(revision, event)
    }

    fn answer_explore(&self, ticket: u64, revision: u64, event: Option<WorkerEvent>) -> bool {
        let outcome = match event {
            Some(WorkerEvent::Graph { graph, error })
                if self.revisions.explore_current(revision) =>
            {
                ExploreOutcome::Loaded { graph, error }
            }
            Some(WorkerEvent::GraphStatus { error: Some(error) })
                if self.revisions.explore_current(revision) =>
            {
                ExploreOutcome::Loaded {
                    graph: Graph::default(),
                    error: Some(error),
                }
            }
            _ => ExploreOutcome::Superseded,
        };
        self.publish(Output {
            revision: Some(revision),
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
        estate.is_none_or(|event| {
            self.publish(Output {
                revision: None,
                event,
            })
        }) && self.emit(revision, snapshot)
    }

    fn initial_refresh(
        &mut self,
        runtime: &tokio::runtime::Runtime,
        state: &mut WorkerState,
    ) -> bool {
        if self.revisions.page() != 0 {
            return true;
        }
        let start = std::time::Instant::now();
        let Some(Some(refresh)) =
            runtime.block_on(self.cancellation.run(self.revisions.while_current(
                Scope::Page,
                0,
                prepare_refresh(state),
            )))
        else {
            report_timing("initial_cancelled", start);
            return !self.cancellation.is_stopped();
        };
        let phase = match &refresh {
            Err(_) | Ok(PreparedRefresh::PortableRejected(_)) => "initial_failed",
            Ok(_) => "initial_ready",
        };
        report_timing(phase, start);
        self.accept_refresh(state, 0, Filter::initial(), refresh)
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
    let start = std::time::Instant::now();
    let startup = runtime.block_on(context.cancellation.run(startup(config)));
    let phase = match &startup {
        Some(Ok(_)) => "startup_ready",
        Some(Err(_)) => "startup_failed",
        None => "startup_cancelled",
    };
    report_timing(phase, start);
    match startup {
        Some(Ok((mut state, initial))) => {
            let started = context.emit(0, state.graph_status())
                && match initial {
                    Some(present_initial) => context.emit(0, present_initial),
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

fn explore_ticket(command: &Command) -> Option<u64> {
    match command {
        Command::Expand { ticket, .. } => *ticket,
        Command::Page { ticket, .. } => Some(*ticket),
        Command::Refresh { .. }
        | Command::PageMore { .. }
        | Command::Stop
        | Command::Ontology { .. } => None,
    }
}
