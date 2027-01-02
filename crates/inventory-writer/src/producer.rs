use std::{
    collections::HashMap,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    sync::{Arc, Mutex, Weak},
};

use inventory_core::inventory::{AccountId, ScopeKey};
use inventory_engine::inventory::{
    BatchCommit, BatchCounts, ChangeStats, ScopeFinish, StoreError, WorkCommit, WorkCommitResult,
};
use tokio::{
    sync::{Notify, OwnedSemaphorePermit, Semaphore, mpsc, oneshot},
    time::{Instant, timeout_at},
};
use tokio_util::sync::CancellationToken;

use crate::{
    PageAck, WriterStats,
    admission::{Lane, Queued},
    error,
    options::Options,
    stats::{self, Counters, Kind},
};

pub struct CommitTicket {
    receiver: oneshot::Receiver<Result<PageAck, StoreError>>,
}

impl CommitTicket {
    pub async fn wait(self) -> Result<PageAck, StoreError> {
        self.receiver
            .await
            .unwrap_or_else(|_| Err(error::unknown()))
    }
}

pub struct FinishTicket {
    receiver: oneshot::Receiver<Result<ChangeStats, StoreError>>,
}

impl FinishTicket {
    pub async fn wait(self) -> Result<ChangeStats, StoreError> {
        self.receiver
            .await
            .unwrap_or_else(|_| Err(error::unknown()))
    }
}

pub(crate) struct AccountBarrier {
    accepted: AtomicUsize,
    uncertain: AtomicBool,
    settled: Notify,
}

impl AccountBarrier {
    pub(crate) fn new() -> Self {
        Self {
            accepted: AtomicUsize::new(0),
            uncertain: AtomicBool::new(false),
            settled: Notify::new(),
        }
    }

    pub(crate) fn accepted(&self) {
        self.accepted.fetch_add(1, Ordering::AcqRel);
    }

    pub(crate) fn settle(&self) {
        self.accepted.fetch_sub(1, Ordering::AcqRel);
        self.settled.notify_waiters();
    }

    pub(crate) async fn wait(&self, deadline: Instant) -> Result<(), StoreError> {
        loop {
            let notified = self.settled.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if self.accepted.load(Ordering::Acquire) == 0 {
                return self.settled_result();
            }
            timeout_at(deadline, notified)
                .await
                .map_err(|_| error::unknown())?;
        }
    }

    fn settled_result(&self) -> Result<(), StoreError> {
        if self.uncertain.load(Ordering::Acquire) {
            return Err(error::unknown());
        }
        Ok(())
    }

    pub(crate) fn uncertain(&self) {
        self.uncertain.store(true, Ordering::Release);
    }
}

pub(crate) enum Command {
    Work(Box<Envelope>),
    Barrier(oneshot::Sender<()>),
}

pub(crate) struct Envelope {
    pub item: WorkCommit,
    pub delivery: Delivery,
    pub counts: BatchCounts,
}

pub(crate) struct Delivery {
    sender: Option<Reply>,
    kind: Kind,
    _payload: OwnedSemaphorePermit,
    counters: Arc<Counters>,
    account_barrier: Arc<AccountBarrier>,
}

enum Reply {
    Page(oneshot::Sender<Result<PageAck, StoreError>>),
    Finish(oneshot::Sender<Result<ChangeStats, StoreError>>),
}

impl Delivery {
    pub(crate) fn kind(&self) -> Kind {
        self.kind
    }

    pub fn send(mut self, result: Result<WorkCommitResult, StoreError>, counters: &Counters) {
        let Some(sender) = self.sender.take() else {
            return;
        };
        if let Err(error) = &result
            && !crate::error::definitely_rejected(error)
        {
            self.account_barrier.uncertain();
        }
        let dropped = match sender {
            Reply::Page(page_sender) => page_sender
                .send(result.and_then(|item_result| match item_result {
                    WorkCommitResult::Page {
                        result: matched_result,
                        kept,
                    } => Ok((matched_result, kept.map(|lease| *lease))),
                    WorkCommitResult::Finish(_) => Err(error::unknown()),
                }))
                .is_err(),
            Reply::Finish(finish_sender) => finish_sender
                .send(result.and_then(|item_result| match item_result {
                    WorkCommitResult::Finish(stats) => Ok(stats),
                    WorkCommitResult::Page { .. } => Err(error::unknown()),
                }))
                .is_err(),
        };
        if dropped {
            stats::add(&counters.dropped, 1);
        }
    }
}

impl Drop for Delivery {
    fn drop(&mut self) {
        if self.sender.is_some() {
            self.account_barrier.uncertain();
            let counters = self.counters.outcomes(self.kind);
            stats::add(&counters.aborted, 1);
            stats::add(&counters.ambiguous, 1);
        }
        self.account_barrier.settle();
    }
}

pub(crate) struct Shared {
    pub options: Options,
    pub bytes: Arc<Semaphore>,
    pub closing: CancellationToken,
    pub counters: Arc<Counters>,
    pub account_barriers: Mutex<HashMap<AccountId, Weak<AccountBarrier>>>,
}

#[derive(Clone)]
pub(crate) struct Producer {
    pub shared: Arc<Shared>,
    pub lanes: Arc<[Lane]>,
}

impl Producer {
    pub(crate) fn account_barrier(&self, account: &AccountId) -> Arc<AccountBarrier> {
        let mut barriers = match self.shared.account_barriers.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        };
        if let Some(barrier) = barriers.get(account).and_then(Weak::upgrade) {
            return barrier;
        }
        barriers.retain(|_, barrier| barrier.strong_count() > 0);
        let barrier = Arc::new(AccountBarrier::new());
        barriers.insert(account.clone(), Arc::downgrade(&barrier));
        barrier
    }

    pub(crate) async fn flush_account(&self, barrier: &AccountBarrier) -> Result<(), StoreError> {
        barrier.wait(self.deadline()?).await?;
        stats::add(&self.shared.counters.barriers, 1);
        Ok(())
    }

    pub async fn enqueue(&self, item: BatchCommit) -> Result<CommitTicket, StoreError> {
        let (sender, receiver) = oneshot::channel();
        self.enqueue_item(WorkCommit::Page(item), Reply::Page(sender), None)
            .await?;
        Ok(CommitTicket { receiver })
    }

    pub(crate) async fn enqueue_page_with_expected_children(
        &self,
        item: BatchCommit,
        expected_children: Vec<inventory_core::inventory::ScopeKey>,
        barrier: Option<Arc<AccountBarrier>>,
    ) -> Result<CommitTicket, StoreError> {
        let (sender, receiver) = oneshot::channel();
        self.enqueue_item(
            WorkCommit::PageWithExpectedChildren {
                item,
                expected_children,
            },
            Reply::Page(sender),
            barrier,
        )
        .await?;
        Ok(CommitTicket { receiver })
    }

    pub async fn enqueue_finish(&self, item: ScopeFinish) -> Result<FinishTicket, StoreError> {
        let (sender, receiver) = oneshot::channel();
        self.enqueue_item(WorkCommit::Finish(item), Reply::Finish(sender), None)
            .await?;
        Ok(FinishTicket { receiver })
    }

    pub(crate) async fn enqueue_page_tracked(
        &self,
        item: BatchCommit,
        barrier: Arc<AccountBarrier>,
    ) -> Result<CommitTicket, StoreError> {
        let (sender, receiver) = oneshot::channel();
        self.enqueue_item(WorkCommit::Page(item), Reply::Page(sender), Some(barrier))
            .await?;
        Ok(CommitTicket { receiver })
    }

    pub(crate) async fn enqueue_finish_tracked(
        &self,
        item: ScopeFinish,
        barrier: Arc<AccountBarrier>,
    ) -> Result<FinishTicket, StoreError> {
        let (sender, receiver) = oneshot::channel();
        self.enqueue_item(
            WorkCommit::Finish(item),
            Reply::Finish(sender),
            Some(barrier),
        )
        .await?;
        Ok(FinishTicket { receiver })
    }

    async fn enqueue_item(
        &self,
        item: WorkCommit,
        sender: Reply,
        account_barrier: Option<Arc<AccountBarrier>>,
    ) -> Result<(), StoreError> {
        let mut counts = BatchCounts::default();
        counts.try_add_work(&item)?;
        let bytes = counts.payload_bytes().max(1);
        if bytes > self.shared.options.max_batch_bytes {
            return Err(StoreError::Invalid(
                "work item exceeds configured group-commit byte bound",
            ));
        }
        let lane = self.lane(item.lease().scope())?;
        let (admission, payload) = self.reserve_capacity(lane, bytes).await?;
        let slot = self.reserve_slot(lane)?;
        if self.shared.closing.is_cancelled() {
            return Err(error::closed());
        }
        let kind = Kind::of(&item);
        let inner_account_barrier =
            account_barrier.unwrap_or_else(|| self.account_barrier(item.lease().scope().account()));
        inner_account_barrier.accepted();
        stats::add(&self.shared.counters.outcomes(kind).accepted, 1);
        slot.send(Queued::new(
            Command::Work(Box::new(Envelope {
                item,
                delivery: Delivery {
                    sender: Some(sender),
                    kind,
                    _payload: payload,
                    counters: Arc::clone(&self.shared.counters),
                    account_barrier: inner_account_barrier,
                },
                counts,
            })),
            admission,
            self.lanes
                .get(lane)
                .ok_or(StoreError::Invalid("group writer lane is absent"))?
                .progress_handle(),
        ));
        Ok(())
    }

    async fn reserve_capacity(
        &self,
        lane: usize,
        bytes: usize,
    ) -> Result<(OwnedSemaphorePermit, OwnedSemaphorePermit), StoreError> {
        let deadline = self.deadline()?;
        let lane_started = Instant::now();
        let admission = self.reserve_lane(lane, deadline).await?;
        tracing::trace!(
            target: "inventory_sched",
            kind = "lane_admission_wait",
            lane,
            wait_us = lane_started.elapsed().as_micros()
        );
        let payload = self.reserve_payload(bytes).await?;
        Ok((admission, payload))
    }

    async fn reserve_payload(&self, bytes: usize) -> Result<OwnedSemaphorePermit, StoreError> {
        let byte_started = Instant::now();
        let byte_deadline = self.deadline()?;
        let payload = self.reserve_bytes(bytes, byte_deadline).await?;
        tracing::trace!(
            target: "inventory_sched",
            kind = "byte_admission_wait",
            requested_bytes = bytes,
            wait_us = byte_started.elapsed().as_micros()
        );
        Ok(payload)
    }

    async fn reserve_bytes(
        &self,
        bytes: usize,
        deadline: Instant,
    ) -> Result<OwnedSemaphorePermit, StoreError> {
        let amount =
            u32::try_from(bytes).map_err(|_| StoreError::Invalid("work byte bound overflow"))?;
        let request = Arc::clone(&self.shared.bytes).acquire_many_owned(amount);
        let permit = tokio::select! {
            biased;
            () = self.shared.closing.cancelled() => return Err(error::closed()),
            result = timeout_at(deadline, request) => result.map_err(|_| error::admission_timeout())?
                .map_err(|_| error::closed())?,
        };
        stats::maximum(&self.shared.counters.max_reserved, self.reserved_bytes());
        Ok(permit)
    }

    async fn reserve_lane(
        &self,
        lane: usize,
        deadline: Instant,
    ) -> Result<OwnedSemaphorePermit, StoreError> {
        self.lanes
            .get(lane)
            .ok_or(StoreError::Invalid("group writer lane is absent"))?
            .reserve(&self.shared, deadline)
            .await
    }

    fn reserve_slot(&self, lane: usize) -> Result<mpsc::Permit<'_, Queued>, StoreError> {
        if self.shared.closing.is_cancelled() {
            return Err(error::closed());
        }
        self.lanes
            .get(lane)
            .ok_or(StoreError::Invalid("group writer lane is absent"))?
            .try_slot()
    }

    pub async fn flush_lane(&self, lane: usize) -> Result<(), StoreError> {
        let target = self
            .lanes
            .get(lane)
            .ok_or(StoreError::Invalid("group writer lane is absent"))?;
        let admission = target.reserve(&self.shared, self.deadline()?).await?;
        let slot = self.reserve_slot(lane)?;
        let (sender, receiver) = oneshot::channel();
        slot.send(Queued::new(
            Command::Barrier(sender),
            admission,
            target.progress_handle(),
        ));
        target
            .while_progressing(
                self.shared.options.enqueue_timeout,
                self.deadline()?,
                receiver,
            )
            .await
            .ok_or_else(error::unknown)?
            .map_err(|_| error::unknown())
    }

    pub fn lane(&self, scope: &ScopeKey) -> Result<usize, StoreError> {
        let isolated = self.shared.options.isolated;
        let ordinary = self
            .lanes
            .len()
            .saturating_sub(usize::from(!isolated.is_empty()));
        if isolated.contains(&(scope.service().as_str(), scope.operation().as_str())) {
            return Ok(ordinary);
        }
        let lanes =
            u64::try_from(ordinary).map_err(|_| StoreError::Invalid("writer lane count"))?;
        let lane = shard(scope)
            .checked_rem(lanes)
            .ok_or(StoreError::Invalid("writer has no lanes"))?;
        usize::try_from(lane).map_err(|_| StoreError::Invalid("writer lane index overflow"))
    }

    fn deadline(&self) -> Result<Instant, StoreError> {
        if self.shared.closing.is_cancelled() {
            return Err(error::closed());
        }
        Instant::now()
            .checked_add(self.shared.options.enqueue_timeout)
            .ok_or(StoreError::Invalid("writer admission deadline overflow"))
    }

    fn reserved_bytes(&self) -> usize {
        self.shared
            .options
            .max_pending_bytes
            .saturating_sub(self.shared.bytes.available_permits())
    }

    pub fn statistics(&self) -> WriterStats {
        let queued = self
            .lanes
            .iter()
            .fold(0_usize, |sum, lane| sum.saturating_add(lane.queued()));
        self.shared.counters.snapshot(self.reserved_bytes(), queued)
    }

    pub fn close(&self) {
        self.shared.closing.cancel();
        self.shared.bytes.close();
    }
}

fn shard(scope: &ScopeKey) -> u64 {
    let hash = [
        scope.account().as_str(),
        scope.region().as_str(),
        scope.service().as_str(),
    ]
    .into_iter()
    .fold(0xcbf2_9ce4_8422_2325_u64, |hash, part| {
        part.bytes().chain([0xff]).fold(hash, |item_hash, byte| {
            (item_hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
        })
    });
    hash ^ (hash >> 32)
}
