use std::sync::Arc;

use tokio::{
    sync::mpsc,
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

pub(crate) async fn run<B: Backend>(
    backend: Arc<B>,
    mut receiver: mpsc::Receiver<Queued>,
    shared: Arc<Shared>,
) -> Result<(), &'static str> {
    let mut pending = None;
    let mut draining = false;
    loop {
        let command = match pending.take() {
            Some(command) => Some(command),
            None => receive(&mut receiver, &shared, &mut draining).await,
        };
        match command {
            None => return Ok(()),
            Some(Command::Barrier(sender)) => {
                stats::add(&shared.counters.barriers, 1);
                if sender.send(()).is_err() {
                    stats::add(&shared.counters.dropped, 1);
                }
            }
            Some(Command::Work(envelope)) => {
                let mut batch = Batch::new(shared.options);
                if let Err(envelope) = batch.push(envelope, shared.options) {
                    let crate::producer::Envelope { item, delivery, .. } = *envelope;
                    let kind = stats::Kind::of(&item);
                    drop(item);
                    stats::add(&shared.counters.outcomes(kind).rejected, 1);
                    delivery.send(
                        Err(inventory_engine::inventory::StoreError::Invalid(
                            "work item cannot enter an empty group-commit batch",
                        )),
                        &shared.counters,
                    );
                    continue;
                }
                let gathering = Instant::now();
                pending = gather(&mut batch, &mut receiver, &shared, &mut draining).await?;
                let items = batch.items.len();
                let committing = Instant::now();
                commit::commit(backend.as_ref(), batch, &shared).await?;
                // A page's own commit timer also covers its wait in this
                // lane's queue. These two spans separate the linger from the
                // transaction, so queueing is not mistaken for database time.
                tracing::trace!(target: "inventory_sched", kind = "lane_commit", items,
                    gather_us = committing.saturating_duration_since(gathering).as_micros(),
                    commit_us = committing.elapsed().as_micros());
            }
        }
    }
}

async fn receive(
    receiver: &mut mpsc::Receiver<Queued>,
    shared: &Shared,
    draining: &mut bool,
) -> Option<Command> {
    if *draining {
        return receiver.recv().await.map(Queued::into_command);
    }
    let queued = tokio::select! {
        biased;
        () = shared.closing.cancelled() => { receiver.close(); *draining = true; receiver.recv().await }
        command = receiver.recv() => command,
    };
    queued.map(Queued::into_command)
}

async fn gather(
    batch: &mut Batch,
    receiver: &mut mpsc::Receiver<Queued>,
    shared: &Shared,
    draining: &mut bool,
) -> Result<Option<Command>, &'static str> {
    let deadline = Instant::now()
        .checked_add(shared.options.flush_interval)
        .ok_or("batch flush deadline overflow")?;
    while !batch.full(shared.options) {
        let command = match receiver.try_recv() {
            Ok(command) => Some(command.into_command()),
            Err(mpsc::error::TryRecvError::Disconnected) => None,
            Err(mpsc::error::TryRecvError::Empty) => {
                if *draining || Instant::now() >= deadline {
                    return Ok(None);
                }
                tokio::select! {
                    biased;
                    () = shared.closing.cancelled() => { receiver.close(); *draining = true; continue; }
                    command = receiver.recv() => command.map(Queued::into_command),
                    () = sleep_until(deadline) => return Ok(None),
                }
            }
        };
        match command {
            None => return Ok(None),
            Some(Command::Barrier(sender)) => return Ok(Some(Command::Barrier(sender))),
            Some(Command::Work(envelope)) => {
                if let Err(envelope) = batch.push(envelope, shared.options) {
                    return Ok(Some(Command::Work(envelope)));
                }
            }
        }
    }
    Ok(None)
}
