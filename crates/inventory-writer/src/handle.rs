use std::{fmt, sync::Arc};

use futures_util::{TryStreamExt, stream};
use inventory_core::inventory::{AccountId, ScopeOutcome};
use inventory_engine::inventory::{
    BatchCommit, ChangeStats, CommitResult, FleetLease, MAX_OUTCOME_DETAIL_BYTES, PageCommit,
    PgStore, ScopeFinish, StoreError, WorkLease,
};

use crate::{BufferedFleetStore, CommitTicket, FinishTicket, WriterStats, producer::Producer};

#[derive(Clone)]
pub struct WriterHandle {
    pub(crate) producer: Producer,
    pub(crate) store: Arc<PgStore>,
}

impl WriterHandle {
    pub fn uses_store(&self, store: &PgStore) -> bool {
        std::ptr::eq(self.store.as_ref(), store)
    }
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
        })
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

    pub async fn flush_account(&self, account: &AccountId) -> Result<(), StoreError> {
        self.producer.flush_lane(self.producer.lane(account)?).await
    }

    pub async fn flush(&self) -> Result<(), StoreError> {
        stream::iter((0..self.producer.lanes.len()).map(Ok))
            .try_for_each_concurrent(Some(self.producer.lanes.len()), |lane| {
                self.producer.flush_lane(lane)
            })
            .await
    }

    pub fn fleet_store<'a>(&'a self, lease: &FleetLease) -> BufferedFleetStore<'a> {
        BufferedFleetStore {
            inner: self.store.fleet_store(lease),
            writer: self,
            account: lease.account().clone(),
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
