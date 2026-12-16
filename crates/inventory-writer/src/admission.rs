//! A lane reservation precedes global byte admission, without holding an mpsc
//! Permit across an await. Unaccepted producers therefore cannot keep the closed
//! receiver alive during drain. Every queued command, including barriers, owns
//! one lane reservation until dequeue; try_reserve must then have capacity.
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};

use inventory_engine::inventory::StoreError;
use tokio::{
    sync::{OwnedSemaphorePermit, Semaphore, mpsc},
    time::Instant,
};

use crate::{
    error,
    producer::{Command, Shared},
};

pub(crate) struct Lane {
    sender: mpsc::Sender<Queued>,
    slots: Arc<Semaphore>,
    progress: Arc<Progress>,
}

pub(crate) struct Progress {
    generation: AtomicU64,
    changed: tokio::sync::Notify,
}

pub(crate) struct Queued {
    command: Command,
    _slot: SlotReservation,
}

struct SlotReservation {
    _permit: OwnedSemaphorePermit,
    progress: Arc<Progress>,
}

impl Drop for SlotReservation {
    fn drop(&mut self) {
        self.progress.generation.fetch_add(1, Ordering::AcqRel);
        self.progress.changed.notify_waiters();
    }
}

impl Queued {
    pub fn new(command: Command, slot: OwnedSemaphorePermit, progress: Arc<Progress>) -> Self {
        Self {
            command,
            _slot: SlotReservation {
                _permit: slot,
                progress,
            },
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
            progress: Arc::new(Progress {
                generation: AtomicU64::new(0),
                changed: tokio::sync::Notify::new(),
            }),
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
        tokio::pin!(request);
        let mut last_progress = self.progress.generation.load(Ordering::Acquire);
        let mut stall_deadline = deadline;
        loop {
            let changed = self.progress.changed.notified();
            tokio::pin!(changed);
            let observed_progress = self.progress.generation.load(Ordering::Acquire);
            if observed_progress != last_progress {
                last_progress = observed_progress;
                stall_deadline = Instant::now()
                    .checked_add(shared.options.enqueue_timeout)
                    .unwrap_or(deadline);
            }
            let result = tokio::select! {
                biased;
                () = shared.closing.cancelled() => return Err(error::closed()),
                permit = &mut request => permit.map_err(|_| error::closed()),
                () = tokio::time::sleep_until(stall_deadline) => {
                    let current = self.progress.generation.load(Ordering::Acquire);
                    if current == last_progress {
                        return Err(error::admission_timeout());
                    }
                    last_progress = current;
                    stall_deadline = Instant::now()
                        .checked_add(shared.options.enqueue_timeout)
                        .unwrap_or(deadline);
                    continue;
                }
                () = &mut changed => {
                    let current = self.progress.generation.load(Ordering::Acquire);
                    if current != last_progress {
                        last_progress = current;
                        stall_deadline = Instant::now()
                            .checked_add(shared.options.enqueue_timeout)
                            .unwrap_or(deadline);
                    }
                    continue;
                }
            }?;
            return Ok(result);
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

    pub fn progress_handle(&self) -> Arc<Progress> {
        Arc::clone(&self.progress)
    }

    pub fn queued(&self) -> usize {
        self.sender
            .max_capacity()
            .saturating_sub(self.sender.capacity())
    }
}
