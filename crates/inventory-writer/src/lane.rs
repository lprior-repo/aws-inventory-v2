use std::sync::Arc;

use tokio::{
    sync::{mpsc, oneshot},
    time::{Instant, sleep_until},
};

use crate::{
    admission::Queued,
    backend::Backend,
    batch::Batch,
    commit,
    producer::{Command, Shared},
    stats,
};

struct Source<'a> {
    receiver: &'a mut mpsc::Receiver<Queued>,
    shared: &'a Shared,
    draining: bool,
}

enum Gather {
    Continue,
    Stop(Option<Command>),
}

pub(crate) async fn run<B: Backend>(
    backend: Arc<B>,
    mut receiver: mpsc::Receiver<Queued>,
    shared: Arc<Shared>,
) -> Result<(), &'static str> {
    let mut source = Source {
        receiver: &mut receiver,
        shared: shared.as_ref(),
        draining: false,
    };
    let mut pending = None;
    loop {
        let command = match pending.take() {
            Some(command) => Some(command),
            None => source.receive().await,
        };
        match command {
            None => return Ok(()),
            Some(Command::Barrier(sender)) => source.record_barrier(sender),
            Some(Command::Work(envelope)) => {
                pending = source.commit(backend.as_ref(), envelope).await?;
            }
        }
    }
}

impl Source<'_> {
    fn record_barrier(&self, sender: oneshot::Sender<()>) {
        stats::add(&self.shared.counters.barriers, 1);
        if sender.send(()).is_err() {
            stats::add(&self.shared.counters.dropped, 1);
        }
    }

    async fn receive(&mut self) -> Option<Command> {
        if self.draining {
            return self.receiver.recv().await.map(Queued::into_command);
        }
        let queued = tokio::select! {
            biased;
            () = self.shared.closing.cancelled() => { self.receiver.close(); self.draining = true; self.receiver.recv().await }
            command = self.receiver.recv() => command,
        };
        queued.map(Queued::into_command)
    }

    async fn commit<B: Backend>(
        &mut self,
        backend: &B,
        envelope: Box<crate::producer::Envelope>,
    ) -> Result<Option<Command>, &'static str> {
        let mut batch = Batch::new(self.shared.options);
        if let Err(failed_envelope) = batch.push(envelope, self.shared.options) {
            let crate::producer::Envelope { item, delivery, .. } = *failed_envelope;
            let kind = stats::Kind::of(&item);
            drop(item);
            stats::add(&self.shared.counters.outcomes(kind).rejected, 1);
            delivery.send(
                Err(inventory_engine::inventory::StoreError::Invalid(
                    "work item cannot enter an empty group-commit batch",
                )),
                &self.shared.counters,
            );
            return Ok(None);
        }
        let gathering = Instant::now();
        let pending = self.gather(&mut batch).await?;
        let items = batch.items.len();
        let committing = Instant::now();
        commit::commit(backend, batch, self.shared).await?;
        tracing::trace!(target: "inventory_sched", kind = "lane_commit", items,
            gather_us = committing.saturating_duration_since(gathering).as_micros(),
            commit_us = committing.elapsed().as_micros());
        Ok(pending)
    }

    async fn gather(&mut self, batch: &mut Batch) -> Result<Option<Command>, &'static str> {
        let deadline = Instant::now()
            .checked_add(self.shared.options.flush_interval)
            .ok_or("batch flush deadline overflow")?;
        while !batch.full(self.shared.options) {
            match self.gather_step(batch, deadline).await? {
                Gather::Continue => {}
                Gather::Stop(command) => return Ok(command),
            }
        }
        Ok(None)
    }

    async fn gather_step(
        &mut self,
        batch: &mut Batch,
        deadline: Instant,
    ) -> Result<Gather, &'static str> {
        let command = match self.receiver.try_recv() {
            Ok(command) => Some(command.into_command()),
            Err(mpsc::error::TryRecvError::Disconnected) => None,
            Err(mpsc::error::TryRecvError::Empty) => {
                if self.draining || Instant::now() >= deadline {
                    return Ok(Gather::Stop(None));
                }
                tokio::select! {
                    biased;
                    () = self.shared.closing.cancelled() => { self.receiver.close(); self.draining = true; return Ok(Gather::Continue); }
                    command = self.receiver.recv() => command.map(Queued::into_command),
                    () = sleep_until(deadline) => return Ok(Gather::Stop(None)),
                }
            }
        };
        let Some(command) = command else {
            return Ok(Gather::Stop(None));
        };
        match command {
            Command::Barrier(sender) => Ok(Gather::Stop(Some(Command::Barrier(sender)))),
            Command::Work(envelope) => match batch.push(envelope, self.shared.options) {
                Ok(()) => Ok(Gather::Continue),
                Err(failed_envelope) => Ok(Gather::Stop(Some(Command::Work(failed_envelope)))),
            },
        }
    }
}
