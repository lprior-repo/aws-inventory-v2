use anyhow::Context;
use inventory_assessment::query::{q03, q06};
use std::process::ExitCode;

pub(super) fn render_local_result(
    result: q06::AsOfQueryResult,
) -> anyhow::Result<(String, ExitCode)> {
    let q06::AsOfQueryResult { outcome, source } = result;
    let inner_source = source.ok_or_else(|| match &outcome {
        q03::QueryOutcome::Unavailable(_) => anyhow::anyhow!(
            "no revision at or before the requested time in the caller-selected local file set; this does not establish previous absence, system-wide absence, or retention completeness"
        ),
        q03::QueryOutcome::Cancelled => anyhow::anyhow!("local as-of SQL was cancelled"),
        q03::QueryOutcome::Rejected(error) => anyhow::anyhow!("local as-of SQL rejected: {error}"),
        q03::QueryOutcome::Complete { .. } | q03::QueryOutcome::Truncated { .. } => anyhow::anyhow!("local as-of SQL returned no source provenance"),
    })?;
    let (columns, rows, status) = match outcome {
        q03::QueryOutcome::Complete { columns, rows, .. } => (columns, rows, "complete"),
        q03::QueryOutcome::Truncated {
            columns,
            rows,
            reason,
            ..
        } => {
            let table = render_rows(columns, rows)?;
            return Ok((
                format!(
                    "source_set=caller-selected-local-files complete_generation_roster=false\nlocal_file_id={} snapshot_time_ms={} coverage={:?} query=truncated:{reason:?}\n{}",
                    inner_source.provenance.revision_id,
                    inner_source.provenance.revision_time_ms,
                    inner_source.coverage,
                    table
                ),
                ExitCode::from(2),
            ));
        }
        q03::QueryOutcome::Cancelled => {
            return Err(anyhow::anyhow!("local as-of SQL was cancelled"));
        }
        q03::QueryOutcome::Rejected(error) => {
            return Err(anyhow::anyhow!("local as-of SQL rejected: {error}"));
        }
        q03::QueryOutcome::Unavailable(_) => {
            return Err(anyhow::anyhow!("local as-of SQL has no selected revision"));
        }
    };
    let table = render_rows(columns, rows)?;
    Ok((
        format!(
            "source_set=caller-selected-local-files complete_generation_roster=false\nlocal_file_id={} snapshot_time_ms={} coverage={:?} query={status}\n{}",
            inner_source.provenance.revision_id,
            inner_source.provenance.revision_time_ms,
            inner_source.coverage,
            table
        ),
        ExitCode::SUCCESS,
    ))
}

fn render_rows(columns: Vec<q03::ColumnSchema>, rows: Vec<q03::EvalRow>) -> anyhow::Result<String> {
    let mut rendered_rows = Vec::new();
    rendered_rows
        .try_reserve_exact(rows.len())
        .map_err(|_| anyhow::anyhow!("query output allocation failed"))?;
    for row in rows {
        let mut cells = Vec::new();
        cells
            .try_reserve_exact(row.0.len())
            .map_err(|_| anyhow::anyhow!("query output allocation failed"))?;
        for value in row.0 {
            cells.push(render_scalar(value)?);
        }
        rendered_rows.push(cells);
    }
    let columns_iter = columns.into_iter().map(|column| column.name).collect();
    crate::sql_command::table::render(
        &inventory_engine::sql::SqlResult {
            columns: columns_iter,
            rows: rendered_rows,
        },
        inventory_engine::sql::Bounds::default().bytes,
    )
    .context("rendering local SQL result")
}

fn render_scalar(value: q03::Scalar) -> anyhow::Result<inventory_engine::sql::SqlValue> {
    Ok(match value {
        q03::Scalar::Null => inventory_engine::sql::SqlValue::Null,
        q03::Scalar::Boolean(boolean_value) => inventory_engine::sql::SqlValue::Bool(boolean_value),
        q03::Scalar::Integer(integer_value) => inventory_engine::sql::SqlValue::Int(integer_value),
        q03::Scalar::Text(text_value) => {
            inventory_engine::sql::SqlValue::Text(text_value.to_string())
        }
        q03::Scalar::TimestampMillis(timestamp_millis_value) => {
            let micros = u32::try_from(
                timestamp_millis_value
                    .rem_euclid(1_000)
                    .checked_mul(1_000)
                    .ok_or_else(|| anyhow::anyhow!("timestamp conversion overflow"))?,
            )?;
            inventory_engine::sql::SqlValue::Timestamp {
                seconds: timestamp_millis_value.div_euclid(1_000),
                micros,
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_assessment::query::q01;
    use inventory_engine::sql::SqlValue;

    fn result_with_source(outcome: q03::QueryOutcome) -> q06::AsOfQueryResult {
        q06::AsOfQueryResult {
            outcome,
            source: Some(q06::AsOfSource {
                provenance: provenance(),
                coverage: q01::ScopeCoverageState::Complete,
            }),
        }
    }

    fn result_without_source(outcome: q03::QueryOutcome) -> q06::AsOfQueryResult {
        q06::AsOfQueryResult {
            outcome,
            source: None,
        }
    }

    fn provenance() -> q03::QueryProvenance {
        q03::QueryProvenance {
            revision_id: "rev-1".to_owned(),
            revision_time_ms: 1,
            catalog_digest: [0; 32],
        }
    }

    fn columns() -> Vec<q03::ColumnSchema> {
        vec![q03::ColumnSchema::new("id", q03::ScalarType::Text, false)]
    }

    fn rows() -> Vec<q03::EvalRow> {
        vec![q03::EvalRow(vec![q03::Scalar::Text("i-1".into())])]
    }

    #[test]
    fn truncated_local_result_exits_with_partial_code() {
        let rendered = render_local_result(result_with_source(q03::QueryOutcome::Truncated {
            columns: columns(),
            rows: rows(),
            reason: q03::TruncationReason::RowLimit,
            provenance: provenance(),
        }));
        assert!(
            matches!(&rendered, Ok((text, code))
                if text.contains("source_set=caller-selected-local-files complete_generation_roster=false")
                    && text.contains("local_file_id=rev-1 snapshot_time_ms=1 coverage=Complete query=truncated:RowLimit")
                    && text.contains("i-1")
                    && *code == ExitCode::from(2)),
            "{rendered:?}"
        );
    }

    #[test]
    fn complete_local_result_exits_successfully() {
        let rendered = render_local_result(result_with_source(q03::QueryOutcome::Complete {
            columns: columns(),
            rows: rows(),
            provenance: provenance(),
        }));
        assert!(
            matches!(&rendered, Ok((text, code))
                if text.contains("source_set=caller-selected-local-files complete_generation_roster=false")
                    && text.contains("local_file_id=rev-1 snapshot_time_ms=1 coverage=Complete query=complete")
                    && text.contains("i-1")
                    && *code == ExitCode::SUCCESS),
            "{rendered:?}"
        );
    }

    #[test]
    fn missing_source_maps_every_outcome_variant_to_expected_error() {
        let unavailable = render_local_result(result_without_source(
            q03::QueryOutcome::Unavailable(q03::AsOfError::NoRevisionAtOrBefore),
        ));
        assert!(matches!(
            unavailable,
            Err(error) if error.to_string().contains("no revision at or before the requested time in the caller-selected local file set")
        ));

        let cancelled = render_local_result(result_without_source(q03::QueryOutcome::Cancelled));
        assert!(matches!(
            cancelled,
            Err(error) if error.to_string() == "local as-of SQL was cancelled"
        ));

        let rejected = render_local_result(result_without_source(q03::QueryOutcome::Rejected(
            q03::QueryReject::Parse,
        )));
        assert!(matches!(
            rejected,
            Err(error) if error.to_string().starts_with("local as-of SQL rejected:")
        ));

        let complete_without_source =
            render_local_result(result_without_source(q03::QueryOutcome::Complete {
                columns: columns(),
                rows: rows(),
                provenance: provenance(),
            }));
        assert!(matches!(
            complete_without_source,
            Err(error) if error.to_string() == "local as-of SQL returned no source provenance"
        ));

        let truncated_without_source =
            render_local_result(result_without_source(q03::QueryOutcome::Truncated {
                columns: columns(),
                rows: rows(),
                reason: q03::TruncationReason::ByteLimit,
                provenance: provenance(),
            }));
        assert!(matches!(
            truncated_without_source,
            Err(error) if error.to_string() == "local as-of SQL returned no source provenance"
        ));
    }

    #[test]
    fn sourced_non_tabular_outcomes_return_expected_errors() {
        let cancelled = render_local_result(result_with_source(q03::QueryOutcome::Cancelled));
        assert!(matches!(
            cancelled,
            Err(error) if error.to_string() == "local as-of SQL was cancelled"
        ));

        let rejected = render_local_result(result_with_source(q03::QueryOutcome::Rejected(
            q03::QueryReject::ForbiddenStatement,
        )));
        assert!(matches!(
            rejected,
            Err(error) if error.to_string().starts_with("local as-of SQL rejected:")
        ));

        let unavailable = render_local_result(result_with_source(q03::QueryOutcome::Unavailable(
            q03::AsOfError::NoRevisionAtOrBefore,
        )));
        assert!(matches!(
            unavailable,
            Err(error) if error.to_string() == "local as-of SQL has no selected revision"
        ));
    }

    #[test]
    fn render_scalar_converts_primitive_and_timestamp_values() {
        assert!(matches!(
            render_scalar(q03::Scalar::Null),
            Ok(SqlValue::Null)
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::Boolean(true)),
            Ok(SqlValue::Bool(true))
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::Boolean(false)),
            Ok(SqlValue::Bool(false))
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::Integer(-42)),
            Ok(SqlValue::Int(-42))
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::Text("res-1".into())),
            Ok(SqlValue::Text(text)) if text == "res-1"
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::TimestampMillis(0)),
            Ok(SqlValue::Timestamp {
                seconds: 0,
                micros: 0,
            })
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::TimestampMillis(1_234)),
            Ok(SqlValue::Timestamp {
                seconds: 1,
                micros: 234_000,
            })
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::TimestampMillis(-1)),
            Ok(SqlValue::Timestamp {
                seconds: -1,
                micros: 999_000,
            })
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::TimestampMillis(-1_000)),
            Ok(SqlValue::Timestamp {
                seconds: -1,
                micros: 0,
            })
        ));
        assert!(matches!(
            render_scalar(q03::Scalar::TimestampMillis(-1_250)),
            Ok(SqlValue::Timestamp {
                seconds: -2,
                micros: 750_000,
            })
        ));
    }

    #[test]
    fn render_rows_formats_mixed_scalar_types() {
        let columns = vec![
            q03::ColumnSchema::new("flag", q03::ScalarType::Boolean, false),
            q03::ColumnSchema::new("count", q03::ScalarType::Integer, false),
            q03::ColumnSchema::new("id", q03::ScalarType::Text, false),
            q03::ColumnSchema::new("ts", q03::ScalarType::TimestampMillis, false),
            q03::ColumnSchema::new("opt", q03::ScalarType::Text, true),
        ];
        let rows = vec![q03::EvalRow(vec![
            q03::Scalar::Boolean(true),
            q03::Scalar::Integer(7),
            q03::Scalar::Text("r-1".into()),
            q03::Scalar::TimestampMillis(1_234),
            q03::Scalar::Null,
        ])];
        let rendered = render_rows(columns, rows);
        assert!(matches!(
            &rendered,
            Ok(table)
                if table.contains("flag")
                    && table.contains("true")
                    && table.contains("7")
                    && table.contains("r-1")
                    && table.contains("1970-01-01T00:00:01.234000Z")
                    && table.contains("NULL")
        ));
    }
}
