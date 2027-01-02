use std::{fmt, sync::Arc};

use futures_util::{TryStreamExt, stream};
use inventory_core::inventory::{ScopeKey, ScopeOutcome};
use inventory_engine::inventory::{
    BatchCommit, ChangeStats, CommitResult, FleetLease, MAX_OUTCOME_DETAIL_BYTES, PageCommit,
    PgStore, ScopeFinish, StoreError, WorkLease,
};

use crate::{
    BufferedFleetStore, CommitTicket, FinishTicket, WriterStats,
    producer::{AccountBarrier, Producer},
};

#[derive(Clone)]
pub struct WriterHandle {
    pub(crate) producer: Producer,
    pub(crate) store: Arc<PgStore>,
}

impl WriterHandle {
    pub fn uses_store(&self, store: &PgStore) -> bool {
        std::ptr::eq(self.store.as_ref(), store)
    }
    #[must_use]
    pub fn statistics(&self) -> WriterStats {
        self.producer.statistics()
    }

    pub async fn enqueue(&self, item: BatchCommit) -> Result<CommitTicket, StoreError> {
        self.producer.enqueue(item).await
    }

    pub async fn enqueue_finish(&self, item: ScopeFinish) -> Result<FinishTicket, StoreError> {
        self.producer.enqueue_finish(item).await
    }

    pub async fn finish_scope(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        if detail.is_some_and(|text| text.len() > MAX_OUTCOME_DETAIL_BYTES) {
            return Err(StoreError::Invalid("scope outcome detail exceeds bounds"));
        }
        self.enqueue_finish(ScopeFinish {
            lease,
            outcome,
            observed_at_ms,
            detail: detail.map(str::to_owned),
            carry_forward: None,
        })
        .await?
        .wait()
        .await
    }

    pub async fn carry_forward_scope(
        &self,
        lease: WorkLease,
        previous_sweep: &inventory_engine::inventory::SweepId,
        observed_at_ms: i64,
        detail: Option<&str>,
    ) -> Result<ChangeStats, StoreError> {
        if detail.is_some_and(|text| text.len() > MAX_OUTCOME_DETAIL_BYTES) {
            return Err(StoreError::Invalid("scope outcome detail exceeds bounds"));
        }
        self.enqueue_finish(ScopeFinish {
            lease,
            outcome: ScopeOutcome::Complete,
            observed_at_ms,
            detail: detail.map(str::to_owned),
            carry_forward: Some(previous_sweep.clone()),
        })
        .await?
        .wait()
        .await
    }

    pub(crate) async fn carry_forward_scope_tracked(
        &self,
        lease: WorkLease,
        previous_sweep: &inventory_engine::inventory::SweepId,
        observed_at_ms: i64,
        detail: Option<&str>,
        barrier: Arc<AccountBarrier>,
    ) -> Result<ChangeStats, StoreError> {
        if detail.is_some_and(|text| text.len() > MAX_OUTCOME_DETAIL_BYTES) {
            return Err(StoreError::Invalid("scope outcome detail exceeds bounds"));
        }
        self.enqueue_finish_tracked(
            ScopeFinish {
                lease,
                outcome: ScopeOutcome::Complete,
                observed_at_ms,
                detail: detail.map(str::to_owned),
                carry_forward: Some(previous_sweep.clone()),
            },
            barrier,
        )
        .await?
        .wait()
        .await
    }

    pub async fn commit_page(&self, page: PageCommit) -> Result<CommitResult, StoreError> {
        Ok(self
            .enqueue(BatchCommit {
                page,
                keep_ms: None,
            })
            .await?
            .wait()
            .await?
            .0)
    }

    pub async fn commit_page_with_expected_children(
        &self,
        page: PageCommit,
        expected_children: Vec<ScopeKey>,
        keep_ms: Option<i64>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.producer
            .enqueue_page_with_expected_children(
                BatchCommit { page, keep_ms },
                expected_children,
                None,
            )
            .await?
            .wait()
            .await
    }

    pub(crate) async fn commit_page_with_expected_children_tracked(
        &self,
        page: PageCommit,
        expected_children: Vec<ScopeKey>,
        keep_ms: Option<i64>,
        barrier: Arc<AccountBarrier>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.producer
            .enqueue_page_with_expected_children(
                BatchCommit { page, keep_ms },
                expected_children,
                Some(barrier),
            )
            .await?
            .wait()
            .await
    }

    pub(crate) async fn commit_page_tracked(
        &self,
        page: PageCommit,
        barrier: Arc<AccountBarrier>,
    ) -> Result<CommitResult, StoreError> {
        self.producer
            .enqueue_page_tracked(
                BatchCommit {
                    page,
                    keep_ms: None,
                },
                barrier,
            )
            .await?
            .wait()
            .await
            .map(|(result, _)| result)
    }

    pub async fn commit_page_keeping(
        &self,
        page: PageCommit,
        keep_ms: i64,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.enqueue(BatchCommit {
            page,
            keep_ms: Some(keep_ms),
        })
        .await?
        .wait()
        .await
    }

    pub(crate) async fn commit_page_keeping_tracked(
        &self,
        page: PageCommit,
        keep_ms: i64,
        barrier: Arc<AccountBarrier>,
    ) -> Result<(CommitResult, Option<WorkLease>), StoreError> {
        self.producer
            .enqueue_page_tracked(
                BatchCommit {
                    page,
                    keep_ms: Some(keep_ms),
                },
                barrier,
            )
            .await?
            .wait()
            .await
    }

    pub(crate) async fn finish_scope_tracked(
        &self,
        lease: WorkLease,
        outcome: ScopeOutcome,
        observed_at_ms: i64,
        detail: Option<&str>,
        barrier: Arc<AccountBarrier>,
    ) -> Result<ChangeStats, StoreError> {
        if detail.is_some_and(|text| text.len() > MAX_OUTCOME_DETAIL_BYTES) {
            return Err(StoreError::Invalid("scope outcome detail exceeds bounds"));
        }
        self.enqueue_finish_tracked(
            ScopeFinish {
                lease,
                outcome,
                observed_at_ms,
                detail: detail.map(str::to_owned),
                carry_forward: None,
            },
            barrier,
        )
        .await?
        .wait()
        .await
    }

    async fn enqueue_finish_tracked(
        &self,
        item: ScopeFinish,
        barrier: Arc<AccountBarrier>,
    ) -> Result<FinishTicket, StoreError> {
        self.producer.enqueue_finish_tracked(item, barrier).await
    }

    pub async fn flush_scope(&self, scope: &ScopeKey) -> Result<(), StoreError> {
        self.producer.flush_lane(self.producer.lane(scope)?).await
    }

    pub(crate) async fn flush_account(&self, barrier: &AccountBarrier) -> Result<(), StoreError> {
        self.producer.flush_account(barrier).await
    }

    pub async fn flush(&self) -> Result<(), StoreError> {
        stream::iter((0..self.producer.lanes.len()).map(Ok))
            .try_for_each_concurrent(Some(self.producer.lanes.len()), |lane| {
                self.producer.flush_lane(lane)
            })
            .await
    }

    #[must_use]
    pub fn fleet_store<'a>(&'a self, lease: &FleetLease) -> BufferedFleetStore<'a> {
        BufferedFleetStore {
            inner: self.store.fleet_store(lease),
            writer: self,
            account: lease.account().clone(),
            account_barrier: self.producer.account_barrier(lease.account()),
        }
    }
}

impl fmt::Debug for WriterHandle {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("WriterHandle")
            .field("options", &self.producer.shared.options.spec)
            .field("closing", &self.producer.shared.closing.is_cancelled())
            .field("statistics", &self.statistics())
            .finish()
    }
}
