use std::sync::mpsc;

use super::{
    eval::EvaluationCheckpoint, CompiledReadPlan, QueryBudget, QueryOutcome, SnapshotTables,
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
        tables,
        plan,
        budget,
        cancel,
        &super::EVAL_PERMITS,
        Some(EvaluationCheckpoint { after_work, reached, release }),
    ).await
}
