//! `Execute` of the model: the library run over a capture the caller built
//! (the query command and MCP read one from PostgreSQL; the client report
//! builds its own), and the rendering of its answer. No I/O here.

use super::decision::{self, Reason};
use inventory_assessment::query::{
    library::{
        InventoryLibrary, LibraryRunError, Question, inventory_snapshot_schema,
        projection::{CapturedInventory, CapturedProjection, ProjectionError, Subject},
    },
    q03::{self, ColumnSchema, EvalRow, QueryBudget, QueryOutcome, QueryProvenance},
    q07,
};
use inventory_core::inventory::{AccountId, Region};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use tokio_util::sync::CancellationToken;

/// A complete library answer and the (account, region) scopes it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LibraryAnswer {
    pub columns: Vec<ColumnSchema>,
    pub rows: Vec<EvalRow>,
    pub provenance: QueryProvenance,
    pub scopes: Vec<(AccountId, Region)>,
}

/// `outcome_disposition`: only `Complete` is an answer; every `Truncated`,
/// `Rejected`, `Unavailable` and `Cancelled` refuses with no rows.
pub(crate) fn outcome_disposition(
    outcome: QueryOutcome,
) -> Result<(Vec<ColumnSchema>, Vec<EvalRow>, QueryProvenance), Reason> {
    match outcome {
        QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => Ok((columns, rows, provenance)),
        QueryOutcome::Truncated { reason, .. } => Err(decision::truncation(matches!(
            reason,
            q03::TruncationReason::ElapsedTime
        ))),
        QueryOutcome::Rejected(_) => Err(Reason::Rejected),
        QueryOutcome::Unavailable(_) => Err(Reason::Unavailable),
        QueryOutcome::Cancelled => Err(Reason::Cancelled),
    }
}

const fn projection_refusal(error: &ProjectionError) -> Reason {
    match error {
        ProjectionError::UnsupportedSchema | ProjectionError::InvalidSubjectField => {
            Reason::UnsupportedSchema
        }
        ProjectionError::Limit | ProjectionError::Allocation => Reason::TooLarge,
        ProjectionError::MissingScope => Reason::CoverageIncomplete,
        _ => Reason::InvalidStoredData,
    }
}

/// The (account, region) scopes of the subject the selection covers.
fn covered_scopes(
    projection: &inventory_assessment::query::library::projection::Projection,
    account: Option<&AccountId>,
    region: Option<&Region>,
) -> Vec<(AccountId, Region)> {
    projection
        .coverage()
        .scopes()
        .iter()
        .filter(|scope| account.is_none_or(|account| scope.account() == account))
        .filter(|scope| region.is_none_or(|region| scope.region() == region))
        .map(|scope| (scope.account().clone(), scope.region().clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Projects the capture for `subject` and runs one library question behind
/// the library's own coverage gate. Absent filters are `None`.
pub(crate) async fn run_library(
    capture: &CapturedInventory,
    subject: Subject,
    question: Question,
    account: Option<&AccountId>,
    region: Option<&Region>,
    budget: QueryBudget,
    cancel: &CancellationToken,
) -> Result<LibraryAnswer, Reason> {
    let projection = CapturedProjection::project(capture, subject)
        .map_err(|error| projection_refusal(&error))?;
    let scopes = covered_scopes(&projection, account, region);
    let schema = inventory_snapshot_schema().map_err(|_| Reason::InvalidStoredData)?;
    let library = InventoryLibrary::new(&schema).map_err(|_| Reason::InvalidStoredData)?;
    let (tables, coverage) = projection.into_parts();
    let outcome = library
        .run(
            subject,
            question,
            &tables,
            &coverage,
            account.map(AccountId::as_str),
            region.map(Region::as_str),
            budget,
            cancel,
        )
        .await
        .map_err(|error| match error {
            LibraryRunError::CoverageIncomplete => Reason::CoverageIncomplete,
            _ => Reason::Rejected,
        })?;
    let (columns, rows, provenance) = outcome_disposition(outcome)?;
    Ok(LibraryAnswer {
        columns,
        rows,
        provenance,
        scopes,
    })
}

pub(crate) fn hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(bytes)
}

pub(crate) fn scalar_json(scalar: &q03::Scalar) -> Value {
    match scalar {
        q03::Scalar::Null => Value::Null,
        q03::Scalar::Boolean(value) => json!(value),
        q03::Scalar::Integer(value) => json!(value),
        q03::Scalar::Text(value) => json!(value.as_ref()),
        q03::Scalar::TimestampMillis(value) => json!(value),
    }
}

/// The answer as one JSON object, the same on the CLI and MCP; MCP adds its
/// evidence ids, the `resource_id` column of each row.
pub(crate) fn answer_json(
    query: &q07::ValidatedNamedQuery<'_>,
    answer: &LibraryAnswer,
    account: Option<&AccountId>,
    region: Option<&Region>,
) -> Value {
    let resource_column = answer
        .columns
        .iter()
        .position(|column| column.name == "resource_id");
    let rows = answer
        .rows
        .iter()
        .map(|row| row.0.iter().map(scalar_json).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let evidence_ids = rows
        .iter()
        .filter_map(|row| resource_column.and_then(|column| row.get(column)).cloned())
        .collect::<Vec<_>>();
    json!({
        "status": "complete",
        "query": {
            "id": query.id().to_string(),
            "name": query.name(),
            "version": query.version(),
            "plan_hash": hex(&query.plan_hash()),
        },
        "filters": {
            "account_id": account.map(AccountId::as_str),
            "region": region.map(Region::as_str),
        },
        "columns": answer.columns.iter().map(|column| column.name.as_str()).collect::<Vec<_>>(),
        "rows": rows,
        "scopes": answer
            .scopes
            .iter()
            .map(|(account, region)| json!({"account_id": account.as_str(), "region": region.as_str()}))
            .collect::<Vec<_>>(),
        "evidence_ids": evidence_ids,
        "provenance": {
            "revision_id": answer.provenance.revision_id,
            "revision_time_ms": answer.provenance.revision_time_ms,
            "catalog_digest": hex(&answer.provenance.catalog_digest),
        },
    })
}

/// What `show` adds for a library question: its inputs, and for the two
/// questions that depend on detail evidence, that none is stored.
pub(crate) fn library_notes(question: Question) -> Value {
    let note = match question {
        Question::MissingDetails => Some(
            "Detail evidence is not stored, so every resource of the selection is listed with reason not_captured.",
        ),
        Question::ByState => Some(
            "Counts only resources whose stored record has the state field; an absent state is not observed and is never a group.",
        ),
        Question::Identifiers | Question::CountByAccount | Question::CountByRegion => None,
    };
    json!({
        "inputs": ["--account", "--region", "--database-env"],
        "note": note,
    })
}

#[cfg(test)]
mod tests;
