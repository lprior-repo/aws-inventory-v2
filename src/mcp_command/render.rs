use super::{McpError, PathError, path::PathStep};
use inventory_assessment::query::library::capture_decision::Reason;
use inventory_assessment::query::{q03, q07};
use inventory_core::inventory::ResourceKey;
use inventory_read::{
    HeaderPage,
    model::{GraphEdge, GraphNode, ScopeFreshnessReport},
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;

pub(super) fn cancelled_error() -> McpError {
    McpError::Cancelled
}

pub(super) fn missing_database_env(env_name: &str) -> McpError {
    McpError::MissingDatabaseEnv {
        env_name: env_name.to_owned(),
    }
}

pub(super) fn refused_message(reason: Reason) -> McpError {
    McpError::Refused(reason)
}

pub(super) fn unavailable_as_of() -> Value {
    json!({
        "status": "unavailable",
        "reason": "no verified historical inventory snapshot is available",
        "as_of": {"kind": "unavailable"},
        "evidence_ids": [],
    })
}

pub(super) fn outcome_json(
    query: &q07::ValidatedNamedQuery<'_>,
    outcome: q03::QueryOutcome,
) -> Result<Value, serde_json::Error> {
    let (status, columns, rows, provenance, truncation) = match outcome {
        q03::QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => ("complete", columns, rows, provenance, None),
        q03::QueryOutcome::Truncated {
            columns,
            rows,
            reason,
            provenance,
        } => (
            "truncated",
            columns,
            rows,
            provenance,
            Some(format!("{reason:?}")),
        ),
        q03::QueryOutcome::Cancelled => {
            return Ok(terminal_outcome_json("cancelled", None));
        }
        q03::QueryOutcome::Rejected(reason) => {
            return Ok(terminal_outcome_json(
                "rejected",
                Some(format!("{reason:?}")),
            ));
        }
        q03::QueryOutcome::Unavailable(reason) => {
            return Ok(terminal_outcome_json(
                "unavailable",
                Some(format!("{reason:?}")),
            ));
        }
    };
    let inner_query = json!({
        "id": query.id().to_string(),
        "name": query.name(),
        "version": query.version(),
        "plan_hash": hex(&query.plan_hash()),
    });
    let values = rows
        .iter()
        .map(|row| row.0.iter().map(scalar_json).collect::<Vec<_>>())
        .collect::<Vec<_>>();
    let id_column = columns
        .iter()
        .position(|column| column.name == "resource_id")
        .or_else(|| columns.iter().position(|column| column.name == "id"));
    let evidence_ids = values
        .iter()
        .filter_map(|row| row.get(id_column?).and_then(Value::as_str))
        .collect::<Vec<_>>();
    let mut result = json!({
        "status": status,
        "query": inner_query,
        "columns": columns.iter().map(|column| column.name.as_str()).collect::<Vec<_>>(),
        "rows": values,
        "evidence_ids": evidence_ids,
        "provenance": {
            "revision_id": provenance.revision_id,
            "revision_time_ms": provenance.revision_time_ms,
            "catalog_digest": hex(&provenance.catalog_digest),
        },
    });
    if let Some(reason) = truncation
        && let Some(object) = result.as_object_mut()
    {
        object.insert("truncation_reason".to_owned(), Value::String(reason));
    }
    Ok(result)
}

fn terminal_outcome_json(status: &str, reason: Option<String>) -> Value {
    match reason {
        Some(reason) => json!({
            "status": status,
            "reason": reason,
            "evidence_ids": [],
        }),
        None => json!({"status": status, "evidence_ids": []}),
    }
}

pub(super) fn scalar_json(scalar: &q03::Scalar) -> Value {
    match scalar {
        q03::Scalar::Null => Value::Null,
        q03::Scalar::Boolean(value) => json!(value),
        q03::Scalar::Integer(value) => json!(value),
        q03::Scalar::Text(value) => json!(value.as_ref()),
        q03::Scalar::TimestampMillis(value) => json!(value),
    }
}

pub(super) fn search_response(query_digest: &str, page: HeaderPage) -> Value {
    let evidence_ids = page
        .rows
        .iter()
        .map(|row| row.key.id.as_str())
        .collect::<Vec<_>>();
    json!({
        "status": if page.next.is_some() { "truncated" } else { "complete" },
        "as_of": {"kind": "current_read_snapshot"},
        "query_digest": query_digest,
        "contract": page.contract,
        "evidence_ids": evidence_ids,
        "rows": page.rows,
        "next": page.next,
    })
}

pub(super) fn history_response(
    report: ScopeFreshnessReport,
) -> Result<Value, std::num::TryFromIntError> {
    let evidence_ids = report
        .scopes
        .iter()
        .map(|scope| scope.sweep_id.as_str())
        .collect::<Vec<_>>();
    let returned = u64::try_from(report.scopes.len())?;
    let status = if report.matching_scopes > returned {
        "truncated"
    } else {
        "complete"
    };
    Ok(json!({
        "status": status,
        "as_of": {"kind": "current_read_snapshot"},
        "evidence_ids": evidence_ids,
        "history": {
            "now_ms": report.now_ms,
            "scopes": report.scopes,
            "total_scopes": report.total_scopes,
            "matching_scopes": report.matching_scopes,
            "counts": report.counts,
        },
    }))
}

pub(super) fn empty_path_response(status: &str) -> Value {
    json!({
        "status": status,
        "as_of": {"kind": "current_read_snapshot"},
        "path": [],
        "nodes": [],
        "evidence_ids": [],
    })
}

pub(super) fn same_node_path_response(node: &GraphNode, exists: bool) -> Value {
    if !exists {
        return empty_path_response("not_found");
    }
    json!({
        "status": "complete",
        "as_of": {"kind": "current_read_snapshot"},
        "path": [],
        "nodes": [node],
        "evidence_ids": [],
    })
}

pub(super) fn render_path(
    steps: &[PathStep],
    edges: &[GraphEdge],
    mut index: usize,
    incomplete: bool,
) -> Result<Value, PathError> {
    let mut path = Vec::new();
    let mut nodes = Vec::new();
    let mut seen = BTreeSet::new();
    for _ in 0..steps.len().saturating_add(1) {
        if !seen.insert(index) {
            return Err(PathError::InvalidPredecessor);
        }
        let step = steps.get(index).ok_or(PathError::InvalidPredecessor)?;
        nodes.push(node_json(&step.key));
        match step.parent {
            Some((parent, edge_index)) => {
                let edge = edges.get(edge_index).ok_or(PathError::InvalidEdge)?;
                path.push(edge_json(edge));
                index = parent;
            }
            None => break,
        }
    }
    path.reverse();
    nodes.reverse();
    let evidence_ids = path
        .iter()
        .filter_map(|edge| edge.get("evidence_id").and_then(Value::as_str))
        .collect::<Vec<_>>();
    Ok(json!({
        "status": if incomplete { "path_found_incomplete_frontier" } else { "complete" },
        "as_of": {"kind": "current_read_snapshot"},
        "path": path,
        "nodes": nodes,
        "evidence_ids": evidence_ids,
    }))
}

pub(super) fn edge_json(edge: &GraphEdge) -> Value {
    let edge_id = edge_identity(edge);
    json!({
        "from": edge.from,
        "to": edge.to,
        "relation": edge.relation,
        "source": edge.provenance,
        "evidence_id": edge_id,
        "evidence_time": "not_observed",
    })
}

pub(super) fn node_json(key: &ResourceKey) -> Value {
    json!({
        "account": key.account.as_str(),
        "region": key.region.as_str(),
        "kind": key.kind.as_str(),
        "id": key.id.as_str(),
    })
}

pub(super) fn edge_identity(edge: &GraphEdge) -> String {
    let mut hash = Sha256::new();
    hash.update(b"aws-inventory/local-edge/v1\0");
    for component in [
        edge.from.account.as_str(),
        edge.from.region.as_str(),
        edge.from.kind.as_str(),
        edge.from.id.as_str(),
        edge.to.account.as_str(),
        edge.to.region.as_str(),
        edge.to.kind.as_str(),
        edge.to.id.as_str(),
        edge.relation.as_str(),
        edge.provenance.as_str(),
    ] {
        hash.update(component.as_bytes());
        hash.update([0]);
    }
    format!("local-edge:{}", hex(&hash.finalize()))
}

pub(super) fn hex(bytes: &[u8]) -> String {
    base16ct::lower::encode_string(bytes)
}

#[cfg(test)]
mod tests;
