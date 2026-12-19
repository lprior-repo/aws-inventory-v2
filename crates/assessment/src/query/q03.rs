mod cancel;
mod compile;
mod decision;
mod eval;
#[cfg(inventory_verus)]
mod proofaiq03;
mod types;

use tokio::sync::{Semaphore, SemaphorePermit};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;
pub use types::{MAX_WORK_BYTES, MAX_WORK_CELLS};

pub use compile::{
    AstLimits, BinaryKind, BindError, CompiledReadPlan, ExprPlan, JoinKind, PlanDependency,
    QueryReject, ReadAst, ReadPlanTemplate, UnaryKind, compile_read_plan,
    compile_read_plan_template, parse_read_ast,
};

pub use decision::AggregateKind;
pub use eval::{EvalBatch, EvalCursor, EvalError, evaluate_snapshot_batch};
pub use types::EvalRow;
pub use types::SchemaError;

/// A prepared offline read query that can page the same immutable snapshot and plan.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfflineQuery {
    plan: CompiledReadPlan,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfflineQueryBatch {
    pub columns: Vec<ColumnSchema>,
    pub rows: Vec<EvalRow>,
    pub next: Option<EvalCursor>,
    pub truncated: Option<TruncationReason>,
    pub provenance: QueryProvenance,
}

/// A prepared query pinned to the immutable snapshot used for every page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SnapshotQuery<'a> {
    tables: &'a SnapshotTables,
    query: OfflineQuery,
}

impl<'a> SnapshotQuery<'a> {
    pub fn compile(
        sql: &str,
        tables: &'a SnapshotTables,
        limits: AstLimits,
    ) -> Result<Self, QueryReject> {
        let query = OfflineQuery::compile(sql, tables.schema(), limits)?;
        Ok(Self { tables, query })
    }

    pub fn plan(&self) -> &CompiledReadPlan {
        self.query.plan()
    }

    pub fn tables(&self) -> &SnapshotTables {
        self.tables
    }

    /// Split a pinned query into owned inputs for a bounded blocking worker.
    pub fn into_owned_parts(self) -> (SnapshotTables, CompiledReadPlan) {
        (self.tables.clone(), self.query.plan)
    }

    /// Create owned worker inputs without consuming this pinned query.
    pub fn cloned_parts(&self) -> (SnapshotTables, CompiledReadPlan) {
        (self.tables.clone(), self.query.plan.clone())
    }

    pub fn evaluate_batch(
        &self,
        cursor: EvalCursor,
        budget: QueryBudget,
    ) -> Result<OfflineQueryBatch, EvalError> {
        self.query.evaluate_batch(self.tables, cursor, budget)
    }
}

impl OfflineQuery {
    pub fn compile(
        sql: &str,
        schema: &SnapshotSchema,
        limits: AstLimits,
    ) -> Result<Self, QueryReject> {
        let ast = parse_read_ast(sql, limits)?;
        let plan = compile_read_plan(ast, schema)?;
        Ok(Self { plan })
    }

    pub fn plan(&self) -> &CompiledReadPlan {
        &self.plan
    }

    pub fn evaluate_batch(
        &self,
        tables: &SnapshotTables,
        cursor: EvalCursor,
        budget: QueryBudget,
    ) -> Result<OfflineQueryBatch, EvalError> {
        evaluate_plan_batch(tables, &self.plan, cursor, budget)
    }
}

/// Evaluate one page of a fixed plan, retaining snapshot provenance for consumers.
pub fn evaluate_plan_batch(
    tables: &SnapshotTables,
    plan: &CompiledReadPlan,
    cursor: EvalCursor,
    budget: QueryBudget,
) -> Result<OfflineQueryBatch, EvalError> {
    let batch = evaluate_snapshot_batch(tables, plan, cursor, budget)?;
    Ok(OfflineQueryBatch {
        columns: batch.columns,
        rows: batch.rows,
        next: batch.next,
        truncated: batch.truncated,
        provenance: tables.provenance().clone(),
    })
}
pub use types::{
    ArchiveError, AsOfError, ColumnSchema, MAX_INPUT_ROWS, MAX_VALUE_BYTES, QueryBudget,
    QueryOutcome, QueryProvenance, RelationSchema, Scalar, ScalarType, SnapshotArchive,
    SnapshotError, SnapshotSchema, SnapshotTable, SnapshotTables, TruncationReason,
};

pub const MAX_SQL_BYTES: usize = 65_536;
pub const MAX_AST_NODES: usize = 4_096;
pub const MAX_AST_DEPTH: usize = 32;
pub const MAX_JOINS: usize = 16;
pub const MAX_CTES: usize = 16;
pub const MAX_BIND_VALUES: usize = 256;
pub const MAX_OUTPUT_ROWS: usize = 10_000;
pub const MAX_OUTPUT_BYTES: usize = 8_388_608;
pub const MAX_OUTPUT_COLUMNS: usize = 256;
pub const MAX_OUTPUT_CELLS: usize = 100_000;
pub const MAX_ELAPSED_MS: u64 = 60_000;
pub const EVAL_BATCH_ROWS: usize = 256;
static EVAL_PERMITS: Semaphore = Semaphore::const_new(4);

#[doc(hidden)]
pub use cancel::execute_snapshot_with_checkpoint;

/// Evaluate a previously compiled plan against one immutable, already-pinned snapshot.
/// No SQL is sent to the database and no external capability is available here.
pub async fn execute_snapshot(
    tables: &SnapshotTables,
    plan: &CompiledReadPlan,
    budget: QueryBudget,
    cancel: &CancellationToken,
) -> QueryOutcome {
    execute_snapshot_controlled(tables, plan, budget, cancel, &EVAL_PERMITS, None).await
}

async fn execute_snapshot_controlled(
    tables: &SnapshotTables,
    plan: &CompiledReadPlan,
    budget: QueryBudget,
    cancel: &CancellationToken,
    permits: &'static Semaphore,
    checkpoint: Option<eval::EvaluationCheckpoint>,
) -> QueryOutcome {
    if cancel.is_cancelled() {
        return QueryOutcome::Cancelled;
    }
    if budget.validate().is_err() {
        return QueryOutcome::Rejected(QueryReject::InvalidBudget);
    }
    let Some(deadline) = deadline_after(budget.elapsed_ms) else {
        return elapsed_outcome(plan, tables);
    };
    let permit = match tokio::select! {
        _ = cancel.cancelled() => return QueryOutcome::Cancelled,
        _ = tokio::time::sleep_until(deadline) => return elapsed_outcome(plan, tables),
        result = permits.acquire() => result,
    } {
        Ok(permit) => permit,
        Err(_) => {
            return QueryOutcome::Rejected(QueryReject::Evaluation(EvalError::WorkerUnavailable));
        }
    };
    let worker_cancel = cancel.child_token();
    run_evaluation(EvaluationRequest {
        tables: tables.clone(),
        plan: plan.clone(),
        budget,
        deadline,
        caller_cancel: cancel.clone(),
        worker_cancel,
        permit,
        checkpoint,
    })
    .await
}

struct EvaluationRequest {
    tables: SnapshotTables,
    plan: CompiledReadPlan,
    budget: QueryBudget,
    deadline: Instant,
    caller_cancel: CancellationToken,
    worker_cancel: CancellationToken,
    permit: SemaphorePermit<'static>,
    checkpoint: Option<eval::EvaluationCheckpoint>,
}

fn deadline_after(milliseconds: u64) -> Option<Instant> {
    Instant::now().checked_add(std::time::Duration::from_millis(milliseconds))
}

fn elapsed_outcome(plan: &CompiledReadPlan, tables: &SnapshotTables) -> QueryOutcome {
    QueryOutcome::Truncated {
        columns: plan.output_schema().to_vec(),
        rows: Vec::new(),
        reason: TruncationReason::ElapsedTime,
        provenance: tables.provenance().clone(),
    }
}

async fn run_evaluation(request: EvaluationRequest) -> QueryOutcome {
    let EvaluationRequest {
        tables,
        plan,
        budget,
        deadline,
        caller_cancel,
        worker_cancel,
        permit,
        checkpoint,
    } = request;
    let worker_tables = tables.clone();
    let worker_plan = plan.clone();
    let worker_budget = budget.clone();
    let worker_token = worker_cancel.clone();
    let _cancel_on_drop = CancelOnDrop(worker_cancel.clone());
    let mut worker = tokio::task::spawn_blocking(move || {
        let _permit = permit;
        eval::evaluate_controlled(
            &worker_tables,
            &worker_plan,
            worker_budget.clone(),
            eval::EvalControl::new(
                Some(worker_token),
                deadline,
                checkpoint,
                MAX_WORK_CELLS,
                MAX_WORK_BYTES,
            ),
        )
    });
    let evaluated = tokio::select! {
        _ = tokio::time::sleep_until(deadline) => {
            worker_cancel.cancel();
            match worker.await { Ok(_) | Err(_) => {} }
            return elapsed_outcome(&plan, &tables);
        }
        _ = caller_cancel.cancelled() => {
            worker_cancel.cancel();
            match worker.await { Ok(_) | Err(_) => {} }
            return QueryOutcome::Cancelled;
        }
        result = &mut worker => result,
    };
    match evaluated {
        Ok(Ok(result)) if !caller_cancel.is_cancelled() => outcome_from_evaluation(result, &tables),
        Ok(Err(EvalError::Cancelled)) | Ok(Ok(_)) => QueryOutcome::Cancelled,
        Ok(Err(EvalError::Elapsed)) => elapsed_outcome(&plan, &tables),
        Ok(Err(error)) => QueryOutcome::Rejected(QueryReject::Evaluation(error)),
        Err(_) => QueryOutcome::Rejected(QueryReject::Evaluation(EvalError::WorkerUnavailable)),
    }
}

struct CancelOnDrop(CancellationToken);

impl Drop for CancelOnDrop {
    fn drop(&mut self) {
        self.0.cancel();
    }
}

fn outcome_from_evaluation(
    result: eval::EvaluationEnvelope,
    tables: &SnapshotTables,
) -> QueryOutcome {
    match result.truncated {
        Some(reason) => QueryOutcome::Truncated {
            columns: result.columns,
            rows: result.rows,
            reason,
            provenance: tables.provenance().clone(),
        },
        None => QueryOutcome::Complete {
            columns: result.columns,
            rows: result.rows,
            provenance: tables.provenance().clone(),
        },
    }
}

/// Execute against a revision archive, choosing the greatest committed revision
/// timestamp at or before `as_of_ms` and stable-breaking ties by revision ID.
pub async fn execute_as_of(
    archive: &SnapshotArchive,
    plan: &CompiledReadPlan,
    budget: QueryBudget,
    as_of_ms: i64,
    cancel: &CancellationToken,
) -> QueryOutcome {
    match archive.select_as_of(as_of_ms) {
        Ok(tables) => execute_snapshot(tables, plan, budget, cancel).await,
        Err(error) => QueryOutcome::Unavailable(error),
    }
}

#[cfg(test)]
mod admission_tests {
    use super::*;

    #[tokio::test(start_paused = true)]
    async fn deadline_expires_while_waiting_for_an_isolated_permit_pool()
    -> Result<(), Box<dyn std::error::Error>> {
        static TEST_PERMITS: Semaphore = Semaphore::const_new(4);
        let tables = SnapshotTables::new(
            SnapshotSchema::new(vec![RelationSchema::new(
                "resources",
                vec![ColumnSchema::new("id", ScalarType::Text, false)],
            )])?,
            vec![SnapshotTable::new(
                "resources",
                vec![vec![Scalar::Text("r1".into())]],
            )],
            QueryProvenance::new("admission", 7, [3; 32]),
        )?;
        let ast = parse_read_ast("SELECT id FROM resources", AstLimits::default())?;
        let plan = compile_read_plan(ast, tables.schema())?;
        let held = TEST_PERMITS.try_acquire_many(4)?;
        let budget = QueryBudget {
            elapsed_ms: 10,
            ..QueryBudget::default()
        };
        let worker_tables = tables.clone();
        let worker_plan = plan.clone();
        let token = CancellationToken::new();
        let request = tokio::spawn(async move {
            execute_snapshot_controlled(
                &worker_tables,
                &worker_plan,
                budget,
                &token,
                &TEST_PERMITS,
                None,
            )
            .await
        });
        tokio::task::yield_now().await;
        tokio::time::advance(std::time::Duration::from_millis(10)).await;
        let result = request.await?;
        drop(held);
        match result {
            QueryOutcome::Truncated {
                columns,
                rows,
                reason: TruncationReason::ElapsedTime,
                provenance,
            } if columns.as_slice() == plan.output_schema()
                && rows.is_empty()
                && provenance == *tables.provenance() =>
            {
                Ok(())
            }
            other => Err(format!("unexpected result after admission deadline: {other:?}").into()),
        }
    }
}
