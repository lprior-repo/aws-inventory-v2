use super::{
    EVAL_BATCH_ROWS,
    compile::{BinaryKind, CompiledReadPlan, ExprPlan, JoinKind, JoinPlan, UnaryKind},
    decision::{AggregateKind, SqlEquality, SqlValue},
    types::{
        EvalRow, MAX_VALUE_BYTES, MAX_WORK_BYTES, MAX_WORK_CELLS, QueryBudget, Scalar,
        SnapshotTables, TruncationReason,
    },
};
use std::{
    cmp::Ordering,
    collections::BTreeMap,
    sync::{Arc, mpsc},
};
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct EvalCursor {
    offset: usize,
    key: Option<[u8; 32]>,
    cached: Option<Arc<Evaluation>>,
}

impl EvalCursor {
    #[must_use]
    pub fn start() -> Self {
        Self::default()
    }
    #[must_use]
    pub fn offset(&self) -> usize {
        self.offset
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EvalBatch {
    pub columns: Vec<super::ColumnSchema>,
    pub rows: Vec<EvalRow>,
    pub next: Option<EvalCursor>,
    pub truncated: Option<TruncationReason>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum EvalError {
    #[error("snapshot schema does not match the read plan")]
    SchemaMismatch,
    #[error("evaluation cursor does not match this snapshot, plan, or budget")]
    CursorMismatch,
    #[error("evaluation work accounting overflowed")]
    WorkOverflow,
    #[error("bounded evaluation allocation failed")]
    Allocation,
    #[error("integer arithmetic overflowed")]
    ArithmeticOverflow,
    #[error("division by zero")]
    DivisionByZero,
    #[error("query expression has incompatible scalar types")]
    TypeMismatch,
    #[error("query evaluation was cancelled")]
    Cancelled,
    #[error("query evaluation exceeded its deadline")]
    Elapsed,
    #[error("bounded evaluation worker is unavailable")]
    WorkerUnavailable,
}

map_failure!(std::collections::TryReserveError => EvalError::Allocation);

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Evaluation {
    rows: Vec<EvalRow>,
    truncated: Option<TruncationReason>,
    budget: QueryBudget,
    snapshot_identity: Arc<u8>,
}

pub(super) struct EvaluationEnvelope {
    pub columns: Vec<super::ColumnSchema>,
    pub rows: Vec<EvalRow>,
    pub truncated: Option<TruncationReason>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct WorkRow(Vec<Scalar>);

fn decision_value(value: &Scalar) -> SqlValue<'_> {
    match value {
        Scalar::Null => SqlValue::Null,
        Scalar::Boolean(boolean_value) => SqlValue::Boolean(*boolean_value),
        Scalar::Integer(integer_value) => SqlValue::Integer(*integer_value),
        Scalar::Text(text_value) => SqlValue::Text(text_value.as_ref()),
        Scalar::TimestampMillis(timestamp_millis_value) => {
            SqlValue::TimestampMillis(*timestamp_millis_value)
        }
    }
}

struct GroupKey(Vec<Scalar>);

fn group_keys_equal(left: &[Scalar], right: &[Scalar]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut keys_match = true;
    for (current_left, current_right) in left.iter().zip(right) {
        keys_match = super::decision::group_membership_step(
            keys_match,
            decision_value(current_left),
            decision_value(current_right),
        );
        if !keys_match {
            break;
        }
    }
    keys_match
}

impl PartialEq for GroupKey {
    fn eq(&self, other: &Self) -> bool {
        group_keys_equal(&self.0, &other.0)
    }
}

impl Eq for GroupKey {}

impl Ord for GroupKey {
    fn cmp(&self, other: &Self) -> Ordering {
        if self == other {
            Ordering::Equal
        } else {
            self.0.cmp(&other.0)
        }
    }
}

impl PartialOrd for GroupKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

type GroupMap<'a> = BTreeMap<GroupKey, Vec<&'a WorkRow>>;

enum AggregateAccumulator {
    Count(i64),
    Sum(Option<i128>),
    Min(Option<Scalar>),
    Max(Option<Scalar>),
}

impl AggregateAccumulator {
    fn new(kind: AggregateKind) -> Self {
        match kind {
            AggregateKind::Count => Self::Count(0),
            AggregateKind::Sum => Self::Sum(None),
            AggregateKind::Min => Self::Min(None),
            AggregateKind::Max => Self::Max(None),
        }
    }

    fn add(&mut self, value: Scalar) -> Result<(), EvalError> {
        match self {
            Self::Count(count) => {
                *count = super::decision::counted_row_step(*count, decision_value(&value))
                    .map_err(|()| EvalError::ArithmeticOverflow)?;
            }
            Self::Sum(_) | Self::Min(_) | Self::Max(_) if matches!(value, Scalar::Null) => {}
            Self::Sum(sum) => {
                let Scalar::Integer(integer_value) = value else {
                    return Err(EvalError::TypeMismatch);
                };
                *sum = Some(
                    sum.unwrap_or(0)
                        .checked_add(i128::from(integer_value))
                        .ok_or(EvalError::ArithmeticOverflow)?,
                );
            }
            Self::Min(best) => update_extreme(best, value, Ordering::Less)?,
            Self::Max(best) => update_extreme(best, value, Ordering::Greater)?,
        }
        Ok(())
    }

    fn finish(self) -> Result<Scalar, EvalError> {
        Ok(match self {
            Self::Count(count) => Scalar::Integer(count),
            Self::Sum(Some(sum)) => Scalar::Integer(
                super::decision::checked_i64_result(sum).ok_or(EvalError::ArithmeticOverflow)?,
            ),
            Self::Sum(None) | Self::Min(None) | Self::Max(None) => Scalar::Null,
            Self::Min(Some(value)) | Self::Max(Some(value)) => value,
        })
    }
}

fn update_extreme(
    best: &mut Option<Scalar>,
    value: Scalar,
    target: Ordering,
) -> Result<(), EvalError> {
    match best {
        None => *best = Some(value),
        Some(current) => {
            let ordering = scalar_cmp(&value, current).ok_or(EvalError::TypeMismatch)?;
            if ordering == target {
                *best = Some(value);
            }
        }
    }
    Ok(())
}

pub(super) struct EvaluationCheckpoint {
    pub after_work: usize,
    pub reached: mpsc::SyncSender<()>,
    pub release: mpsc::Receiver<()>,
}

struct EvalState {
    work: usize,
    work_limit: usize,
    control: EvalControl,
    reason: Option<TruncationReason>,
}

impl EvalState {
    fn from_control(control: EvalControl, work_limit: usize) -> Self {
        Self {
            work: 0,
            work_limit,
            control,
            reason: None,
        }
    }

    fn charge(&mut self, amount: usize) -> bool {
        let Some(next) = self.work.checked_add(amount) else {
            return false;
        };
        if !super::decision::work_within_limit(next, self.work_limit) {
            return false;
        }
        self.work = next;
        true
    }

    fn check(&self) -> Result<(), EvalError> {
        self.control.check()
    }

    fn charge_row(&mut self) -> Result<bool, EvalError> {
        self.check()?;
        Ok(self.charge_or_limit(1))
    }

    fn charge_or_limit(&mut self, amount: usize) -> bool {
        self.charge(amount) || {
            self.reason = Some(TruncationReason::WorkLimit);
            false
        }
    }

    fn reserve_or_limit(&mut self, cells: usize, bytes: usize) -> bool {
        self.control.reserve_storage(cells, bytes) || {
            self.reason = Some(TruncationReason::WorkLimit);
            false
        }
    }

    fn release_storage(&mut self, cells: usize, bytes: usize) -> Result<(), EvalError> {
        self.control.release_storage(cells, bytes)
    }

    fn pause_after_batch(&mut self) -> Result<(), EvalError> {
        self.control.pause_after_batch(self.work)
    }
}

pub(super) struct EvalControl {
    cancel: Option<CancellationToken>,
    deadline: tokio::time::Instant,
    checkpoint: Option<EvaluationCheckpoint>,
    materialized_cells: usize,
    materialized_bytes: usize,
    max_work_cells: usize,
    max_work_bytes: usize,
}

impl EvalControl {
    pub(super) fn new(
        cancel: Option<CancellationToken>,
        deadline: tokio::time::Instant,
        checkpoint: Option<EvaluationCheckpoint>,
        max_work_cells: usize,
        max_work_bytes: usize,
    ) -> Self {
        Self {
            cancel,
            deadline,
            checkpoint,
            materialized_cells: 0,
            materialized_bytes: 0,
            max_work_cells,
            max_work_bytes,
        }
    }

    fn check(&self) -> Result<(), EvalError> {
        if self
            .cancel
            .as_ref()
            .is_some_and(CancellationToken::is_cancelled)
        {
            return Err(EvalError::Cancelled);
        }
        if tokio::time::Instant::now() >= self.deadline {
            return Err(EvalError::Elapsed);
        }
        Ok(())
    }

    fn reserve_storage(&mut self, cells: usize, bytes: usize) -> bool {
        let Some(next_cells) = self.materialized_cells.checked_add(cells) else {
            return false;
        };
        let Some(next_bytes) = self.materialized_bytes.checked_add(bytes) else {
            return false;
        };
        if next_cells > self.max_work_cells || next_bytes > self.max_work_bytes {
            return false;
        }
        self.materialized_cells = next_cells;
        self.materialized_bytes = next_bytes;
        true
    }

    fn release_storage(&mut self, cells: usize, bytes: usize) -> Result<(), EvalError> {
        self.materialized_cells = self
            .materialized_cells
            .checked_sub(cells)
            .ok_or(EvalError::WorkOverflow)?;
        self.materialized_bytes = self
            .materialized_bytes
            .checked_sub(bytes)
            .ok_or(EvalError::WorkOverflow)?;
        Ok(())
    }

    fn pause_after_batch(&mut self, work: usize) -> Result<(), EvalError> {
        if self
            .checkpoint
            .as_ref()
            .is_none_or(|checkpoint| work < checkpoint.after_work)
        {
            return Ok(());
        }
        let Some(checkpoint) = self.checkpoint.take() else {
            return Ok(());
        };
        checkpoint
            .reached
            .send(())
            .map_err(|_| EvalError::Cancelled)?;
        checkpoint
            .release
            .recv()
            .map_err(|_| EvalError::Cancelled)?;
        self.check()
    }
}

pub fn evaluate_snapshot_batch(
    tables: &SnapshotTables,
    plan: &CompiledReadPlan,
    cursor: EvalCursor,
    budget: QueryBudget,
) -> Result<EvalBatch, EvalError> {
    budget.validate().map_err(|_| EvalError::WorkOverflow)?;
    let key = evaluation_key(tables, plan);
    let evaluation = match cursor.cached.as_ref() {
        Some(cached)
            if cursor.key == Some(key)
                && cached.budget == budget
                && Arc::ptr_eq(&cached.snapshot_identity, tables.identity_token()) =>
        {
            Arc::clone(cached)
        }
        Some(_) => return Err(EvalError::CursorMismatch),
        None => {
            let deadline = super::deadline_after(budget.elapsed_ms).ok_or(EvalError::Elapsed)?;
            let result = evaluate_controlled(
                tables,
                plan,
                budget.clone(),
                EvalControl::new(None, deadline, None, MAX_WORK_CELLS, MAX_WORK_BYTES),
            )?;
            Arc::new(Evaluation {
                rows: result.rows,
                truncated: result.truncated,
                budget,
                snapshot_identity: Arc::clone(tables.identity_token()),
            })
        }
    };
    if cursor.offset > evaluation.rows.len() {
        return Err(EvalError::CursorMismatch);
    }
    let end = cursor
        .offset
        .checked_add(EVAL_BATCH_ROWS)
        .ok_or(EvalError::WorkOverflow)?
        .min(evaluation.rows.len());
    let mut rows = crate::try_vec(end.saturating_sub(cursor.offset), EvalError::Allocation)?;
    rows.extend(
        evaluation
            .rows
            .get(cursor.offset..end)
            .ok_or(EvalError::CursorMismatch)?
            .iter()
            .cloned(),
    );
    let next = if end < evaluation.rows.len() {
        Some(EvalCursor {
            offset: end,
            key: Some(key),
            cached: Some(evaluation.clone()),
        })
    } else {
        None
    };
    Ok(EvalBatch {
        columns: plan.output_schema.clone(),
        rows,
        next,
        truncated: evaluation.truncated,
    })
}

pub(super) fn evaluate_controlled(
    tables: &SnapshotTables,
    plan: &CompiledReadPlan,
    budget: QueryBudget,
    control: EvalControl,
) -> Result<EvaluationEnvelope, EvalError> {
    validate_plan_schema(tables, plan)?;
    let mut state = EvalState::from_control(control, budget.max_work_rows);
    let first = plan.sources.first().ok_or(EvalError::SchemaMismatch)?;
    let mut rows = load_source(tables, first, &mut state)?;
    for join in &plan.joins {
        if state.reason.is_some() {
            break;
        }
        rows = apply_join(tables, plan, rows, join, &mut state)?;
    }
    if state.reason.is_none() {
        rows = filter_rows(rows, plan.selection.as_ref(), plan, tables, &mut state)?;
    }
    let order_projected = !plan.group_by.is_empty() || plan.has_aggregates();
    if state.reason.is_none() && !plan.order_by.is_empty() && !order_projected {
        stable_order(&mut rows, plan, tables, &mut state)?;
    }
    if state.reason.is_none() {
        rows = project_rows(rows, plan, tables, &mut state)?;
    }
    if state.reason.is_none() && !plan.order_by.is_empty() && order_projected {
        stable_order_projected(&mut rows, plan, &mut state)?;
    }
    state.check()?;
    if state.reason == Some(TruncationReason::WorkLimit) {
        rows.clear();
    }
    let (selected, output_reason) = limit_output(rows, plan, budget, state.reason)?;
    Ok(EvaluationEnvelope {
        columns: plan.output_schema.clone(),
        rows: selected,
        truncated: output_reason,
    })
}

fn evaluation_key(tables: &SnapshotTables, plan: &CompiledReadPlan) -> [u8; 32] {
    use sha2::{Digest, Sha256};
    let mut hash = Sha256::new();
    hash.update(plan.fingerprint);
    hash.update(tables.provenance().revision_id.as_bytes());
    hash.update(tables.provenance().revision_time_ms.to_le_bytes());
    hash.update(tables.provenance().catalog_digest);
    hash.finalize().into()
}

fn validate_plan_schema(tables: &SnapshotTables, plan: &CompiledReadPlan) -> Result<(), EvalError> {
    if plan.sources.is_empty()
        || plan.projection.is_empty()
        || plan.projection.len() != plan.output_schema.len()
    {
        return Err(EvalError::SchemaMismatch);
    }
    for source in &plan.sources {
        let declared = plan
            .source_schema
            .iter()
            .find(|relation| relation.name.eq_ignore_ascii_case(&source.relation))
            .ok_or(EvalError::SchemaMismatch)?;
        let supplied = tables
            .schema()
            .relation(&source.relation)
            .ok_or(EvalError::SchemaMismatch)?;
        if declared != supplied || tables.table(&source.relation).is_none() {
            return Err(EvalError::SchemaMismatch);
        }
    }
    Ok(())
}

fn load_source(
    tables: &SnapshotTables,
    source: &super::compile::SourcePlan,
    state: &mut EvalState,
) -> Result<Vec<WorkRow>, EvalError> {
    let table = tables
        .table(&source.relation)
        .ok_or(EvalError::SchemaMismatch)?;
    let mut rows = Vec::new();
    for input in table.rows() {
        if !state.charge_row()? {
            break;
        }
        let bytes = row_encoded_bytes(input)?;
        if !state.reserve_or_limit(input.len(), bytes) {
            break;
        }
        state.pause_after_batch()?;
        let mut row = crate::try_vec(input.len(), EvalError::Allocation)?;
        row.extend(input.iter().cloned());
        rows.try_reserve(1)?;
        rows.push(WorkRow(row));
    }
    Ok(rows)
}

fn apply_join(
    tables: &SnapshotTables,
    plan: &CompiledReadPlan,
    left_rows: Vec<WorkRow>,
    join: &JoinPlan,
    state: &mut EvalState,
) -> Result<Vec<WorkRow>, EvalError> {
    let source = plan
        .sources
        .get(join.source_index)
        .ok_or(EvalError::SchemaMismatch)?;
    let table = tables
        .table(&source.relation)
        .ok_or(EvalError::SchemaMismatch)?;
    let relation = tables
        .schema()
        .relation(&source.relation)
        .ok_or(EvalError::SchemaMismatch)?;
    let mut output = Vec::new();
    for left in left_rows {
        let (left_cells, left_bytes) = row_shape(&left)?;
        let mut matched = false;
        for right in table.rows() {
            if !state.charge_row()? {
                return Ok(output);
            }
            let joined_cells = left_cells
                .checked_add(right.len())
                .ok_or(EvalError::WorkOverflow)?;
            let joined_bytes = left_bytes
                .checked_add(row_encoded_bytes(right)?)
                .ok_or(EvalError::WorkOverflow)?;
            if !state.reserve_or_limit(joined_cells, joined_bytes) {
                return Ok(output);
            }
            state.pause_after_batch()?;
            let joined_work = WorkRow(joined_row(&left, right)?);
            let include = match (join.kind, join.on.as_ref()) {
                (JoinKind::Cross, None) => true,
                (_, Some(expression)) => {
                    boolean_operand(eval_expr(expression, &joined_work, plan, tables.schema())?)?
                        == Some(true)
                }
                _ => false,
            };
            if include {
                matched = true;
                output.try_reserve(1)?;
                output.push(joined_work);
            } else {
                state.release_storage(joined_cells, joined_bytes)?;
            }
        }
        if join.kind == JoinKind::Left
            && !matched
            && !append_null_join(
                left,
                (left_cells, left_bytes),
                relation.columns.len(),
                state,
                &mut output,
            )?
        {
            return Ok(output);
        }
        state.release_storage(left_cells, left_bytes)?;
    }
    Ok(output)
}

fn append_null_join(
    left: WorkRow,
    (left_cells, left_bytes): (usize, usize),
    null_cells: usize,
    state: &mut EvalState,
    output: &mut Vec<WorkRow>,
) -> Result<bool, EvalError> {
    let joined_cells = left_cells
        .checked_add(null_cells)
        .ok_or(EvalError::WorkOverflow)?;
    let joined_bytes = left_bytes
        .checked_add(null_cells)
        .ok_or(EvalError::WorkOverflow)?;
    if !state.reserve_or_limit(joined_cells, joined_bytes) {
        return Ok(false);
    }
    let mut joined = left.0;
    joined.try_reserve(null_cells)?;
    joined.extend((0..null_cells).map(|_| Scalar::Null));
    output.try_reserve(1)?;
    output.push(WorkRow(joined));
    Ok(true)
}

fn joined_row(left: &WorkRow, right: &[Scalar]) -> Result<Vec<Scalar>, EvalError> {
    let capacity = left
        .0
        .len()
        .checked_add(right.len())
        .ok_or(EvalError::WorkOverflow)?;
    let mut row = crate::try_vec(capacity, EvalError::Allocation)?;
    row.extend(left.0.iter().cloned());
    row.extend(right.iter().cloned());
    Ok(row)
}

fn row_shape(row: &WorkRow) -> Result<(usize, usize), EvalError> {
    Ok((row.0.len(), row_encoded_bytes(&row.0)?))
}

fn row_encoded_bytes(row: &[Scalar]) -> Result<usize, EvalError> {
    row.iter().try_fold(0usize, |total, value| {
        total
            .checked_add(value.encoded_bytes().ok_or(EvalError::WorkOverflow)?)
            .ok_or(EvalError::WorkOverflow)
    })
}

fn filter_rows(
    rows: Vec<WorkRow>,
    selection: Option<&ExprPlan>,
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<Vec<WorkRow>, EvalError> {
    let Some(present_selection) = selection else {
        return Ok(rows);
    };
    let mut filtered = Vec::new();
    for row in rows {
        if !state.charge_row()? {
            break;
        }
        state.pause_after_batch()?;
        let value = eval_expr(present_selection, &row, plan, tables.schema())?;
        match super::decision::row_for_group(true, decision_value(&value)) {
            Ok(true) => filtered.push(row),
            Ok(false) => {
                let (cells, bytes) = row_shape(&row)?;
                state.release_storage(cells, bytes)?;
            }
            Err(()) => return Err(EvalError::TypeMismatch),
        }
    }
    Ok(filtered)
}

fn project_rows(
    rows: Vec<WorkRow>,
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<Vec<WorkRow>, EvalError> {
    if plan
        .projection
        .iter()
        .any(|item| matches!(&item.expression, ExprPlan::Function { .. }))
    {
        return project_aggregates(&rows, plan, tables, state);
    }
    if !plan.group_by.is_empty() {
        return project_grouped(&rows, plan, tables, state);
    }
    let mut projected = Vec::new();
    for row in rows {
        if !state.charge_row()? {
            break;
        }
        state.pause_after_batch()?;
        let mut values = crate::try_vec(plan.projection.len(), EvalError::Allocation)?;
        for item in &plan.projection {
            values.push(eval_expr(&item.expression, &row, plan, tables.schema())?);
        }
        let (cells, bytes) = row_shape(&row)?;
        let output_bytes = row_encoded_bytes(&values)?;
        state.release_storage(cells, bytes)?;
        if !state.reserve_or_limit(values.len(), output_bytes) {
            break;
        }
        projected.try_reserve(1)?;
        projected.push(WorkRow(values));
    }
    Ok(projected)
}

fn project_aggregates(
    rows: &[WorkRow],
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<Vec<WorkRow>, EvalError> {
    if !plan.group_by.is_empty() {
        return project_grouped(rows, plan, tables, state);
    }
    let mut values = crate::try_vec(plan.projection.len(), EvalError::Allocation)?;
    for item in &plan.projection {
        let ExprPlan::Function { function, argument } = &item.expression else {
            return Err(EvalError::TypeMismatch);
        };
        let mut accumulator = AggregateAccumulator::new(*function);
        for row in rows {
            if !state.charge_row()? {
                break;
            }
            state.pause_after_batch()?;
            let value = match argument {
                Some(present_argument) => eval_expr(present_argument, row, plan, tables.schema())?,
                None => Scalar::Integer(1),
            };
            accumulator.add(value)?;
        }
        if state.reason.is_some() {
            return Ok(Vec::new());
        }
        values.try_reserve(1)?;
        values.push(accumulator.finish()?);
    }
    let bytes = row_encoded_bytes(&values)?;
    if !state.reserve_or_limit(values.len(), bytes) {
        return Ok(Vec::new());
    }
    let mut result = crate::try_vec(1, EvalError::Allocation)?;
    result.push(WorkRow(values));
    Ok(result)
}

fn accumulate_group(
    (function, argument): (AggregateKind, Option<&ExprPlan>),
    members: &[&WorkRow],
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<Option<AggregateAccumulator>, EvalError> {
    let mut accumulator = AggregateAccumulator::new(function);
    for row in members {
        if !state.charge_row()? {
            return Ok(None);
        }
        match argument {
            Some(expression) => {
                let value = eval_expr(expression, row, plan, tables.schema())?;
                accumulator.add(value)?;
            }
            None => {
                let AggregateAccumulator::Count(count) = &mut accumulator else {
                    return Err(EvalError::TypeMismatch);
                };
                *count = super::decision::admitted_group_count_step(
                    *count,
                    true,
                    SqlValue::Boolean(true),
                )
                .map_err(|()| EvalError::ArithmeticOverflow)?;
            }
        }
    }
    Ok(Some(accumulator))
}

fn project_grouped(
    rows: &[WorkRow],
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<Vec<WorkRow>, EvalError> {
    let groups = group_rows(rows, plan, tables, state)?;
    if state.reason.is_some() {
        return Ok(Vec::new());
    }
    let mut output = crate::try_vec(groups.len(), EvalError::Allocation)?;
    for (key, members) in &groups {
        state.check()?;
        let Some(projected) = project_group(&key.0, members, plan, tables, state)? else {
            return Ok(Vec::new());
        };
        output.push(projected);
    }
    Ok(output)
}

fn group_rows<'a>(
    rows: &'a [WorkRow],
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<GroupMap<'a>, EvalError> {
    let mut groups: GroupMap<'a> = BTreeMap::new();
    for row in rows {
        if !state.charge_row()? {
            return Ok(BTreeMap::new());
        }
        let mut key = GroupKey(Vec::new());
        key.0.try_reserve(plan.group_by.len())?;
        let mut key_bytes = 0usize;
        for expression in &plan.group_by {
            let value = eval_expr(expression, row, plan, tables.schema())?;
            let bytes = value.encoded_bytes().ok_or(EvalError::WorkOverflow)?;
            if !state.reserve_or_limit(1, bytes) {
                return Ok(BTreeMap::new());
            }
            key_bytes = key_bytes
                .checked_add(bytes)
                .ok_or(EvalError::WorkOverflow)?;
            key.0.push(value);
        }
        if groups.contains_key(&key) {
            state.release_storage(key.0.len(), key_bytes)?;
        }
        let group = groups.entry(key).or_default();
        group.try_reserve(1)?;
        group.push(row);
    }
    Ok(groups)
}

fn project_group(
    key: &[Scalar],
    members: &[&WorkRow],
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<Option<WorkRow>, EvalError> {
    let key_bytes = row_encoded_bytes(key)?;
    let first = members.first().ok_or(EvalError::SchemaMismatch)?;
    let mut projected = crate::try_vec(plan.projection.len(), EvalError::Allocation)?;
    for item in &plan.projection {
        match &item.expression {
            ExprPlan::Function { function, argument } => {
                let Some(accumulator) = accumulate_group(
                    (*function, argument.as_deref()),
                    members,
                    plan,
                    tables,
                    state,
                )?
                else {
                    return Ok(None);
                };
                projected.try_reserve(1)?;
                projected.push(accumulator.finish()?);
            }
            ExprPlan::Column { .. }
            | ExprPlan::Literal(_)
            | ExprPlan::Parameter { .. }
            | ExprPlan::Unary { .. }
            | ExprPlan::Binary { .. }
            | ExprPlan::IsNull { .. } => {
                projected.push(eval_expr(&item.expression, first, plan, tables.schema())?)
            }
        }
    }
    let output_bytes = row_encoded_bytes(&projected)?;
    let group_cells = key.len();
    state.release_storage(group_cells, key_bytes)?;
    if !state.reserve_or_limit(projected.len(), output_bytes) {
        return Ok(None);
    }
    Ok(Some(WorkRow(projected)))
}

fn eval_expr(
    expr: &ExprPlan,
    row: &WorkRow,
    plan: &CompiledReadPlan,
    schema: &super::SnapshotSchema,
) -> Result<Scalar, EvalError> {
    match expr {
        ExprPlan::Column { source, column } => {
            let offset = plan
                .sources
                .iter()
                .take(*source)
                .try_fold(0usize, |sum, item_source| {
                    schema
                        .relation(&item_source.relation)
                        .and_then(|relation| sum.checked_add(relation.columns.len()))
                })
                .ok_or(EvalError::SchemaMismatch)?;
            row.0
                .get(offset.checked_add(*column).ok_or(EvalError::WorkOverflow)?)
                .cloned()
                .ok_or(EvalError::SchemaMismatch)
        }
        ExprPlan::Literal(value) => Ok(value.clone()),
        ExprPlan::Parameter { index } => plan
            .parameters
            .get(*index)
            .cloned()
            .ok_or(EvalError::SchemaMismatch),
        ExprPlan::Unary {
            operator,
            expression,
        } => {
            let value = eval_expr(expression, row, plan, schema)?;
            match (operator, value) {
                (UnaryKind::Not, Scalar::Boolean(boolean_value)) => {
                    Ok(Scalar::Boolean(!boolean_value))
                }
                (UnaryKind::Plus, Scalar::Integer(integer_value)) => {
                    Ok(Scalar::Integer(integer_value))
                }
                (UnaryKind::Minus, Scalar::Integer(integer_value)) => integer_value
                    .checked_neg()
                    .map(Scalar::Integer)
                    .ok_or(EvalError::ArithmeticOverflow),
                (_, Scalar::Null) => Ok(Scalar::Null),
                _ => Err(EvalError::TypeMismatch),
            }
        }
        ExprPlan::Binary {
            operator,
            left,
            right,
        } => {
            let left_value = eval_expr(left, row, plan, schema)?;
            let right_value = eval_expr(right, row, plan, schema)?;
            eval_binary(*operator, left_value, right_value)
        }
        ExprPlan::IsNull {
            expression,
            negated,
        } => {
            let is_null = matches!(eval_expr(expression, row, plan, schema)?, Scalar::Null);
            Ok(Scalar::Boolean(if *negated { !is_null } else { is_null }))
        }
        ExprPlan::Function { .. } => Err(EvalError::TypeMismatch),
    }
}

fn eval_binary(operator: BinaryKind, left: Scalar, right: Scalar) -> Result<Scalar, EvalError> {
    match operator {
        BinaryKind::Eq | BinaryKind::NotEq => {
            let equal = match super::decision::sql_typed_equality(
                decision_value(&left),
                decision_value(&right),
            ) {
                SqlEquality::Equal => true,
                SqlEquality::NotEqual => false,
                SqlEquality::Null => return Ok(Scalar::Null),
                SqlEquality::TypeMismatch => return Err(EvalError::TypeMismatch),
            };
            Ok(Scalar::Boolean(if operator == BinaryKind::Eq {
                equal
            } else {
                !equal
            }))
        }
        BinaryKind::And | BinaryKind::Or => {
            let resolved_left = boolean_operand(left)?;
            let resolved_right = boolean_operand(right)?;
            let absorbing = operator == BinaryKind::Or;
            if resolved_left == Some(absorbing) || resolved_right == Some(absorbing) {
                return Ok(Scalar::Boolean(absorbing));
            }
            if resolved_left.is_none() || resolved_right.is_none() {
                return Ok(Scalar::Null);
            }
            Ok(Scalar::Boolean(!absorbing))
        }
        BinaryKind::Lt | BinaryKind::LtEq | BinaryKind::Gt | BinaryKind::GtEq => {
            if matches!(left, Scalar::Null) || matches!(right, Scalar::Null) {
                return Ok(Scalar::Null);
            }
            let ordering = scalar_cmp(&left, &right).ok_or(EvalError::TypeMismatch)?;
            let result = match operator {
                BinaryKind::Lt => ordering == Ordering::Less,
                BinaryKind::LtEq => ordering != Ordering::Greater,
                BinaryKind::Gt => ordering == Ordering::Greater,
                BinaryKind::GtEq => ordering != Ordering::Less,
                BinaryKind::And
                | BinaryKind::Or
                | BinaryKind::Eq
                | BinaryKind::NotEq
                | BinaryKind::Add
                | BinaryKind::Subtract
                | BinaryKind::Multiply
                | BinaryKind::Divide => false,
            };
            Ok(Scalar::Boolean(result))
        }
        BinaryKind::Add | BinaryKind::Subtract | BinaryKind::Multiply | BinaryKind::Divide => {
            eval_arithmetic(operator, left, right)
        }
    }
}

fn eval_arithmetic(operator: BinaryKind, left: Scalar, right: Scalar) -> Result<Scalar, EvalError> {
    if matches!(left, Scalar::Null) || matches!(right, Scalar::Null) {
        return Ok(Scalar::Null);
    }
    match (left, right) {
        (Scalar::Integer(integer_left), Scalar::Integer(integer_right)) => {
            if operator == BinaryKind::Divide && integer_right == 0 {
                return Err(EvalError::DivisionByZero);
            }
            let value = match operator {
                BinaryKind::Add => integer_left.checked_add(integer_right),
                BinaryKind::Subtract => integer_left.checked_sub(integer_right),
                BinaryKind::Multiply => integer_left.checked_mul(integer_right),
                BinaryKind::Divide => integer_left.checked_div(integer_right),
                BinaryKind::And
                | BinaryKind::Or
                | BinaryKind::Eq
                | BinaryKind::NotEq
                | BinaryKind::Lt
                | BinaryKind::LtEq
                | BinaryKind::Gt
                | BinaryKind::GtEq => None,
            };
            value
                .map(Scalar::Integer)
                .ok_or(EvalError::ArithmeticOverflow)
        }
        _ => Err(EvalError::TypeMismatch),
    }
}

fn boolean_operand(value: Scalar) -> Result<Option<bool>, EvalError> {
    match value {
        Scalar::Null => Ok(None),
        Scalar::Boolean(boolean_value) => Ok(Some(boolean_value)),
        Scalar::Integer(_) | Scalar::Text(_) | Scalar::TimestampMillis(_) => {
            Err(EvalError::TypeMismatch)
        }
    }
}

fn scalar_cmp(left: &Scalar, right: &Scalar) -> Option<Ordering> {
    match (left, right) {
        (Scalar::Boolean(boolean_left), Scalar::Boolean(boolean_right)) => {
            Some(boolean_left.cmp(boolean_right))
        }
        (Scalar::Integer(integer_left), Scalar::Integer(integer_right))
        | (Scalar::TimestampMillis(integer_left), Scalar::TimestampMillis(integer_right)) => {
            Some(integer_left.cmp(integer_right))
        }
        (Scalar::Text(text_left), Scalar::Text(text_right)) => Some(text_left.cmp(text_right)),
        (Scalar::Null, Scalar::Null) => Some(Ordering::Equal),
        (Scalar::Null, _) => Some(Ordering::Less),
        (_, Scalar::Null) => Some(Ordering::Greater),
        _ => None,
    }
}

fn stable_order(
    rows: &mut Vec<WorkRow>,
    plan: &CompiledReadPlan,
    tables: &SnapshotTables,
    state: &mut EvalState,
) -> Result<(), EvalError> {
    if rows.len() < 2 || !charge_sort(rows.len(), state)? {
        return Ok(());
    }
    let mut keyed = crate::try_vec_exact(rows.len(), EvalError::Allocation)?;
    for row in rows.iter() {
        let mut key = crate::try_vec_exact(plan.order_by.len(), EvalError::Allocation)?;
        for item in &plan.order_by {
            key.push(eval_expr(&item.expression, row, plan, tables.schema())?);
        }
        keyed.push(key);
    }
    sort_by_keys(rows, keyed, plan, state)
}

fn stable_order_projected(
    rows: &mut Vec<WorkRow>,
    plan: &CompiledReadPlan,
    state: &mut EvalState,
) -> Result<(), EvalError> {
    if rows.len() < 2 || !charge_sort(rows.len(), state)? {
        return Ok(());
    }
    let mut positions = crate::try_vec_exact(plan.order_by.len(), EvalError::Allocation)?;
    for item in &plan.order_by {
        positions.push(
            plan.projection
                .iter()
                .position(|projection| projection.expression == item.expression)
                .ok_or(EvalError::TypeMismatch)?,
        );
    }
    let mut keyed = crate::try_vec_exact(rows.len(), EvalError::Allocation)?;
    for row in rows.iter() {
        let mut key = crate::try_vec_exact(positions.len(), EvalError::Allocation)?;
        for position in &positions {
            key.push(
                row.0
                    .get(*position)
                    .ok_or(EvalError::SchemaMismatch)?
                    .clone(),
            );
        }
        keyed.push(key);
    }
    sort_by_keys(rows, keyed, plan, state)
}

fn charge_sort(len: usize, state: &mut EvalState) -> Result<bool, EvalError> {
    state.check()?;
    let depth = len
        .checked_sub(1)
        .map(|largest| usize::BITS.saturating_sub(largest.leading_zeros()))
        .and_then(|depth| usize::try_from(depth).ok())
        .ok_or(EvalError::WorkOverflow)?;
    let comparisons = len.checked_mul(depth).ok_or(EvalError::WorkOverflow)?;
    Ok(state.charge_or_limit(comparisons))
}

fn sort_by_keys(
    rows: &mut Vec<WorkRow>,
    keys: Vec<Vec<Scalar>>,
    plan: &CompiledReadPlan,
    state: &mut EvalState,
) -> Result<(), EvalError> {
    for (column, _) in plan.order_by.iter().enumerate() {
        let mut witness: Option<&Scalar> = None;
        for key in &keys {
            let value = key.get(column).ok_or(EvalError::SchemaMismatch)?;
            match (witness, value) {
                (_, Scalar::Null) => {}
                (None, inner_value) => witness = Some(inner_value),
                (Some(present_witness), matched_value) => {
                    scalar_cmp(present_witness, matched_value).ok_or(EvalError::TypeMismatch)?;
                }
            }
        }
    }
    let mut keyed = crate::try_vec_exact(rows.len(), EvalError::Allocation)?;
    keyed.extend(keys.into_iter().zip(rows.drain(..)));
    keyed.sort_by(|(left, _), (right, _)| compare_keys(left, right, plan));
    state.check()?;
    rows.extend(keyed.into_iter().map(|(_, row)| row));
    Ok(())
}

fn compare_keys(left: &[Scalar], right: &[Scalar], plan: &CompiledReadPlan) -> Ordering {
    for ((a, b), item) in left.iter().zip(right).zip(&plan.order_by) {
        let ordering = match (a, b) {
            (Scalar::Null, Scalar::Null) => Ordering::Equal,
            (Scalar::Null, _) if item.nulls_first => Ordering::Less,
            (Scalar::Null, _) => Ordering::Greater,
            (_, Scalar::Null) if item.nulls_first => Ordering::Greater,
            (_, Scalar::Null) => Ordering::Less,
            _ => {
                let ordering = scalar_cmp(a, b).unwrap_or(Ordering::Equal);
                if item.descending {
                    ordering.reverse()
                } else {
                    ordering
                }
            }
        };
        if ordering != Ordering::Equal {
            return ordering;
        }
    }
    Ordering::Equal
}

fn limit_output(
    rows: Vec<WorkRow>,
    plan: &CompiledReadPlan,
    budget: QueryBudget,
    mut reason: Option<TruncationReason>,
) -> Result<(Vec<EvalRow>, Option<TruncationReason>), EvalError> {
    let offset = plan.offset.min(rows.len());
    if plan.output_schema.len() > budget.max_columns {
        return Ok((Vec::new(), Some(TruncationReason::CellLimit)));
    }
    let available = rows.len().saturating_sub(offset);
    let semantic_rows = plan.limit.map_or(available, |limit| available.min(limit));
    let budget_limited = semantic_rows > budget.max_rows;
    let max_rows = semantic_rows.min(budget.max_rows);
    let mut output = crate::try_vec(max_rows, EvalError::Allocation)?;
    let mut bytes = 0usize;
    let mut cells = 0usize;
    for row in rows.iter().skip(offset) {
        if output.len() >= max_rows {
            if budget_limited {
                reason = Some(TruncationReason::RowLimit);
            }
            break;
        }
        let row_cells = row.0.len();
        if cells
            .checked_add(row_cells)
            .filter(|total| *total <= budget.max_cells)
            .is_none()
        {
            reason = Some(TruncationReason::CellLimit);
            break;
        }
        let row_bytes = row
            .0
            .iter()
            .try_fold(0usize, |sum, cell| sum.checked_add(cell.encoded_bytes()?))
            .ok_or(EvalError::WorkOverflow)?;
        if bytes
            .checked_add(row_bytes)
            .filter(|total| *total <= budget.max_bytes)
            .is_none()
        {
            reason = Some(TruncationReason::ByteLimit);
            break;
        }
        if row.0.iter().any(|cell| {
            cell.encoded_bytes()
                .is_none_or(|size| size > MAX_VALUE_BYTES)
        }) {
            reason = Some(TruncationReason::ByteLimit);
            break;
        }
        bytes = bytes
            .checked_add(row_bytes)
            .ok_or(EvalError::WorkOverflow)?;
        cells = cells
            .checked_add(row_cells)
            .ok_or(EvalError::WorkOverflow)?;
        output.try_reserve(1)?;
        output.push(EvalRow(row.0.clone()));
    }
    Ok((output, reason))
}

#[cfg(test)]
mod tests {
    use super::{BinaryKind, EvalError, Scalar, eval_binary};

    #[test]
    fn boolean_connectives_follow_sql_three_valued_logic() {
        let cases = [
            (
                BinaryKind::Or,
                Scalar::Null,
                Scalar::Boolean(true),
                Scalar::Boolean(true),
            ),
            (
                BinaryKind::Or,
                Scalar::Boolean(true),
                Scalar::Null,
                Scalar::Boolean(true),
            ),
            (
                BinaryKind::Or,
                Scalar::Null,
                Scalar::Boolean(false),
                Scalar::Null,
            ),
            (
                BinaryKind::Or,
                Scalar::Boolean(false),
                Scalar::Null,
                Scalar::Null,
            ),
            (BinaryKind::Or, Scalar::Null, Scalar::Null, Scalar::Null),
            (
                BinaryKind::And,
                Scalar::Null,
                Scalar::Boolean(false),
                Scalar::Boolean(false),
            ),
            (
                BinaryKind::And,
                Scalar::Boolean(false),
                Scalar::Null,
                Scalar::Boolean(false),
            ),
            (
                BinaryKind::And,
                Scalar::Null,
                Scalar::Boolean(true),
                Scalar::Null,
            ),
            (
                BinaryKind::And,
                Scalar::Boolean(true),
                Scalar::Null,
                Scalar::Null,
            ),
            (BinaryKind::And, Scalar::Null, Scalar::Null, Scalar::Null),
            (
                BinaryKind::And,
                Scalar::Boolean(true),
                Scalar::Boolean(true),
                Scalar::Boolean(true),
            ),
            (
                BinaryKind::Or,
                Scalar::Boolean(false),
                Scalar::Boolean(false),
                Scalar::Boolean(false),
            ),
        ];
        for (operator, left, right, expected) in cases {
            assert_eq!(eval_binary(operator, left, right), Ok(expected));
        }
        for operator in [BinaryKind::And, BinaryKind::Or] {
            assert_eq!(
                eval_binary(operator, Scalar::Null, Scalar::Integer(1)),
                Err(EvalError::TypeMismatch)
            );
            assert_eq!(
                eval_binary(operator, Scalar::Integer(1), Scalar::Boolean(true)),
                Err(EvalError::TypeMismatch)
            );
        }
    }
}
