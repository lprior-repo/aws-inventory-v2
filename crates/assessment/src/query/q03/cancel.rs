use std::sync::mpsc;

use super::{
    CompiledReadPlan, QueryBudget, QueryOutcome, SnapshotTables, eval::EvaluationCheckpoint,
};
use tokio_util::sync::CancellationToken;

#[doc(hidden)]
pub async fn execute_snapshot_with_checkpoint(
    tables: &SnapshotTables,
    plan: &CompiledReadPlan,
    budget: QueryBudget,
    cancel: &CancellationToken,
    after_work: usize,
    reached: mpsc::SyncSender<()>,
    release: mpsc::Receiver<()>,
) -> QueryOutcome {
    super::execute_snapshot_controlled(
        &super::SnapshotExecution {
            tables,
            plan,
            cancel,
            permits: &super::EVAL_PERMITS,
        },
        budget,
        Some(EvaluationCheckpoint {
            after_work,
            reached,
            release,
        }),
    )
    .await
}
