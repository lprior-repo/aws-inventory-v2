use inventory_engine::inventory::{
    CommitResult, PgStore, WorkBatchFailure, WorkCommit, WorkCommitResult, WorkLease,
};

pub type PageAck = (CommitResult, Option<WorkLease>);

pub(crate) trait Backend: Send + Sync + 'static {
    fn commit(
        &self,
        batch: Vec<WorkCommit>,
    ) -> impl Future<Output = Result<Vec<WorkCommitResult>, WorkBatchFailure>> + Send;
}

impl Backend for PgStore {
    async fn commit(
        &self,
        batch: Vec<WorkCommit>,
    ) -> Result<Vec<WorkCommitResult>, WorkBatchFailure> {
        self.commit_work_batch(batch).await
    }
}
