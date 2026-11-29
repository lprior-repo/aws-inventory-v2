use inventory_engine::inventory::{
    CommitResult, PgStore, StoreError, WorkCommit, WorkCommitResult, WorkLease,
};

pub type PageAck = (CommitResult, Option<WorkLease>);

pub(crate) trait Backend: Send + Sync + 'static {
    fn commit(
        &self,
        batch: &[WorkCommit],
    ) -> impl Future<Output = Result<Vec<WorkCommitResult>, StoreError>> + Send;
}

impl Backend for PgStore {
    async fn commit(&self, batch: &[WorkCommit]) -> Result<Vec<WorkCommitResult>, StoreError> {
        self.commit_work_batch(batch).await
    }
}
