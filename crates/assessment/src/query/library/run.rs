use super::capture_decision::{self, Reason};
use super::projection::{CapturedInventory, CapturedProjection, ProjectionError, Subject};
use super::{InventoryLibrary, InventoryRunOptions, LibraryRunError, Question, inventory_snapshot_schema};
use crate::query::{
    q03::{self, ColumnSchema, EvalRow, QueryBudget, QueryOutcome, QueryProvenance},
    q07,
};
use inventory_core::inventory::{AccountId, Region};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use tokio_util::sync::CancellationToken;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LibraryAnswer {
    pub columns: Vec<ColumnSchema>,
    pub rows: Vec<EvalRow>,
    pub provenance: QueryProvenance,
    pub scopes: Vec<(AccountId, Region)>,
    pub truncated: bool,
}

pub fn outcome_disposition(
    outcome: QueryOutcome,
) -> Result<(Vec<ColumnSchema>, Vec<EvalRow>, QueryProvenance, bool), Reason> {
    match outcome {
        QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => Ok((columns, rows, provenance, false)),
        QueryOutcome::Truncated {
            columns,
            rows,
            provenance,
            ..
        } => Ok((columns, rows, provenance, true)),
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
        ProjectionError::InvalidContract
        | ProjectionError::DuplicateSchema
        | ProjectionError::ConflictingScope
        | ProjectionError::ConflictingIdentity
        | ProjectionError::RecordFieldType
        | ProjectionError::MalformedRecord
        | ProjectionError::UnsupportedDetail
        | ProjectionError::Snapshot(_)
        | ProjectionError::Schema(_)
        | ProjectionError::Record(_) => Reason::InvalidStoredData,
    }
}

fn covered_scopes(
    projection: &inventory_assessment::query::library::projection::Projection,
    account: Option<&AccountId>,
    region: Option<&Region>,
) -> Vec<(AccountId, Region)> {
    projection
        .coverage()
        .scopes()
        .iter()
        .filter(|scope| account.is_none_or(|item_account| scope.account() == item_account))
        .filter(|scope| region.is_none_or(|item_region| scope.region() == item_region))
        .map(|scope| (scope.account().clone(), scope.region().clone()))
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub async fn run_library(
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
    let bound_projection = projection.into_parts();
    let outcome = library
        .run(
            subject,
            question,
            &bound_projection,
            &InventoryRunOptions::new(
                account.map(AccountId::as_str),
                region.map(Region::as_str),
                budget,
                cancel,
            ),
        )
        .await
        .map_err(|error| match error {
            LibraryRunError::CoverageIncomplete => Reason::CoverageIncomplete,
            LibraryRunError::UnknownSubject(_)
            | LibraryRunError::Query(_)
            | LibraryRunError::Allocation
            | LibraryRunError::QueryId(_) => Reason::Rejected,
        })?;
    let (columns, rows, provenance, truncated) = outcome_disposition(outcome)?;
    Ok(LibraryAnswer {
        columns,
        rows,
        provenance,
        scopes,
        truncated,
    })
}

pub fn hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(bytes)
}

pub fn scalar_json(scalar: &q03::Scalar) -> Value {
    match scalar {
        q03::Scalar::Null => Value::Null,
        q03::Scalar::Boolean(value) => json!(value),
        q03::Scalar::Integer(value) => json!(value),
        q03::Scalar::Text(value) => json!(value.as_ref()),
        q03::Scalar::TimestampMillis(value) => json!(value),
    }
}

pub fn answer_json(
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
        "status": if answer.truncated { "truncated" } else { "complete" },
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
            .map(|(item_account, item_region)| json!({"account_id": item_account.as_str(), "region": item_region.as_str()}))
            .collect::<Vec<_>>(),
        "evidence_ids": evidence_ids,
        "provenance": {
            "revision_id": answer.provenance.revision_id,
            "revision_time_ms": answer.provenance.revision_time_ms,
            "catalog_digest": hex(&answer.provenance.catalog_digest),
        },
    })
}

pub fn library_notes(question: Question) -> Value {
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
