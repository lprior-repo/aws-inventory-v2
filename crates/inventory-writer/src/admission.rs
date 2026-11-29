//! A lane reservation precedes global byte admission, without holding an mpsc
//! Permit across an await. Unaccepted producers therefore cannot keep the closed
//! receiver alive during drain. Every queued command, including barriers, owns
//! one lane reservation until dequeue; try_reserve must then have capacity.
use std::sync::Arc;

use inventory_engine::inventory::StoreError;
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore, mpsc},
    time::{Instant, timeout_at},
};

use crate::{
    error,
    producer::{Command, Shared},
};

pub(crate) struct Lane {
    sender: mpsc::Sender<Queued>,
    slots: Arc<Semaphore>,
}

pub(crate) struct Queued {
    command: Command,
    _slot: OwnedSemaphorePermit,
}

impl Queued {
    pub fn new(command: Command, slot: OwnedSemaphorePermit) -> Self {
        Self {
            command,
            _slot: slot,
        }
    }

    pub fn into_command(self) -> Command {
        self.command
    }
}

impl Lane {
    pub fn new(sender: mpsc::Sender<Queued>) -> Self {
        let capacity = sender.max_capacity();
        Self {
            sender,
            slots: Arc::new(Semaphore::new(capacity)),
        }
    }

    #[tracing::instrument(skip_all)]
    pub async fn reserve(
        &self,
        shared: &Shared,
        deadline: Instant,
    ) -> Result<OwnedSemaphorePermit, StoreError> {
        if self.sender.is_closed() {
            return Err(error::closed());
        }
        let request = Arc::clone(&self.slots).acquire_owned();
        tokio::select! {
            biased;
            () = shared.closing.cancelled() => Err(error::closed()),
            result = timeout_at(deadline, request) => result.map_err(|_| error::admission_timeout())?
                .map_err(|_| error::closed()),
        }
    }

    pub fn try_slot(&self) -> Result<mpsc::Permit<'_, Queued>, StoreError> {
        self.sender.try_reserve().map_err(|failure| match failure {
            mpsc::error::TrySendError::Closed(()) => error::closed(),
            mpsc::error::TrySendError::Full(()) => StoreError::Invalid(
                "writer lane reservation invariant failed; work was not enqueued",
            ),
        })
    }

    pub fn queued(&self) -> usize {
        self.sender
            .max_capacity()
            .saturating_sub(self.sender.capacity())
    }
}
