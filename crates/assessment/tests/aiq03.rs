#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

use inventory_assessment::query::q03::{
    self, AsOfError, ColumnSchema, QueryBudget, QueryOutcome, QueryProvenance, Scalar, ScalarType,
    SnapshotArchive, SnapshotSchema, SnapshotTable, SnapshotTables, TruncationReason,
};
use std::error::Error;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn fixture(revision: &str, time: i64) -> TestResult<SnapshotTables> {
    let schema = SnapshotSchema::new(vec![
        q03::RelationSchema::new(
            "resources",
            vec![
                ColumnSchema::new("id", ScalarType::Text, false),
                ColumnSchema::new("group_id", ScalarType::Integer, false),
                ColumnSchema::new("cost", ScalarType::Integer, false),
            ],
        ),
        q03::RelationSchema::new(
            "groups",
            vec![
                ColumnSchema::new("id", ScalarType::Integer, false),
                ColumnSchema::new("label", ScalarType::Text, true),
            ],
        ),
    ])?;
    Ok(SnapshotTables::new(
        schema,
        vec![
            SnapshotTable::new(
                "resources",
                vec![
                    vec![
                        Scalar::Text("r1".into()),
                        Scalar::Integer(1),
                        Scalar::Integer(10),
                    ],
                    vec![
                        Scalar::Text("r2".into()),
                        Scalar::Integer(1),
                        Scalar::Integer(20),
                    ],
                    vec![
                        Scalar::Text("r3".into()),
                        Scalar::Integer(2),
                        Scalar::Integer(7),
                    ],
                ],
            ),
            SnapshotTable::new(
                "groups",
                vec![
                    vec![Scalar::Integer(1), Scalar::Text("compute".into())],
                    vec![Scalar::Integer(2), Scalar::Text("storage".into())],
                ],
            ),
        ],
        QueryProvenance::new(revision, time, [7; 32]),
    )?)
}

fn plan(sql: &str, tables: &SnapshotTables) -> TestResult<q03::CompiledReadPlan> {
    let ast = q03::parse_read_ast(sql, q03::AstLimits::default())?;
    Ok(q03::compile_read_plan(ast, tables.schema())?)
}

#[tokio::test]
async fn aggregation_join_projection_asof_and_adverse_recovery() -> TestResult {
    let old = fixture("r1", 10)?;
    let current = fixture("r2", 20)?;
    let two_rows = SnapshotTables::new(
        current.schema().clone(),
        vec![
            SnapshotTable::new(
                "resources",
                current
                    .tables()
                    .first()
                    .ok_or("missing resources table")?
                    .rows()
                    .iter()
                    .take(2)
                    .cloned()
                    .collect(),
            ),
            current
                .tables()
                .get(1)
                .ok_or("missing groups table")?
                .clone(),
        ],
        QueryProvenance::new("R1", 10, [7; 32]),
    )?;
    let count_two = q03::execute_snapshot(
        &two_rows,
        &plan("SELECT COUNT(*) AS n FROM resources", &two_rows)?,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    match count_two {
        QueryOutcome::Complete {
            rows, provenance, ..
        } => {
            check_eq!(rows, vec![q03::EvalRow(vec![Scalar::Integer(2)])]);
            check_eq!(provenance.revision_id, "R1");
        }
        other => return Err(format!("unexpected 2-row count: {other:?}").into()),
    }
    let archive = SnapshotArchive::new(vec![old.clone(), current.clone()])?;
    let query = "SELECT g.label AS name, SUM(r.cost) AS total FROM resources r INNER JOIN groups g ON r.group_id = g.id GROUP BY g.label ORDER BY g.label";
    let compiled = plan(query, &current)?;
    check!(compiled.has_aggregates());
    let left_join = plan(
        "SELECT r.id, g.id FROM resources r LEFT JOIN groups g ON r.group_id = g.id",
        &current,
    )?;
    check!(!left_join.has_aggregates());
    check_eq!(
        left_join
            .output_schema()
            .get(1)
            .map(|column| column.nullable),
        Some(true)
    );
    let aliased_nullable = plan("SELECT g.label AS group_label FROM groups AS g", &current)?;
    check_eq!(
        aliased_nullable
            .output_schema()
            .first()
            .map(|column| column.nullable),
        Some(true)
    );
    let non_nullable = plan("SELECT g.id AS group_id FROM groups AS g", &current)?;
    check_eq!(
        non_nullable
            .output_schema()
            .first()
            .map(|column| column.nullable),
        Some(false)
    );
    let count = plan("SELECT COUNT(*) AS n FROM resources", &current)?;
    check_eq!(
        count.output_schema().first().map(|column| column.nullable),
        Some(false)
    );
    let grouped_count = plan(
        "SELECT g.id, COUNT(*) AS n FROM groups g GROUP BY g.id",
        &current,
    )?;
    check_eq!(
        grouped_count
            .output_schema()
            .get(1)
            .map(|column| column.nullable),
        Some(false)
    );
    let output = q03::execute_as_of(
        &archive,
        &compiled,
        QueryBudget::default(),
        10,
        &CancellationToken::new(),
    )
    .await;
    let parameter_template = q03::compile_read_plan_template(
        q03::parse_read_ast(
            "SELECT r.cost FROM resources r WHERE r.id = $1",
            q03::AstLimits::default(),
        )?,
        current.schema(),
    )?;
    check_eq!(parameter_template.parameter_types(), &[ScalarType::Text]);
    check_eq!(
        parameter_template.bind(&[]).err(),
        Some(q03::BindError::MissingBindings {
            expected: 1,
            actual: 0
        })
    );
    check_eq!(
        parameter_template.bind(&[Scalar::Integer(1)]).err(),
        Some(q03::BindError::TypeMismatch {
            index: 1,
            expected: ScalarType::Text,
            actual: Some(ScalarType::Integer)
        })
    );
    let bound = parameter_template.bind(&[Scalar::Text("r1".into())])?;
    let bound_result = q03::execute_snapshot(
        &current,
        &bound,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(matches!(bound_result, QueryOutcome::Complete { ref rows, .. } if rows.len() == 1));
    let null_bound = parameter_template.bind(&[Scalar::Null])?;
    check_eq!(null_bound.parameters(), &[Scalar::Null]);
    let mismatched_parameters = q03::compile_read_plan_template(
        q03::parse_read_ast(
            "SELECT r.id FROM resources r WHERE r.id = $1 AND r.cost = $1",
            q03::AstLimits::default(),
        )?,
        current.schema(),
    );
    check!(matches!(
        mismatched_parameters,
        Err(q03::QueryReject::ParameterTypeConflict)
    ));
    match output {
        QueryOutcome::Complete {
            rows, provenance, ..
        } => {
            check_eq!(provenance.revision_id, "r1");
            check_eq!(rows.len(), 2);
            check_eq!(
                rows.first().map(|row| row.0.clone()),
                Some(vec![Scalar::Text("compute".into()), Scalar::Integer(30)])
            );
        }
        other => return Err(format!("unexpected result: {other:?}").into()),
    }

    let exact_row_budget = QueryBudget {
        max_rows: 3,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &current,
        &plan("SELECT id FROM resources ORDER BY id", &current)?,
        exact_row_budget,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => check_eq!(
            rows,
            vec![
                q03::EvalRow(vec![Scalar::Text("r1".into())]),
                q03::EvalRow(vec![Scalar::Text("r2".into())]),
                q03::EvalRow(vec![Scalar::Text("r3".into())]),
            ]
        ),
        other => return Err(format!("unexpected exact row budget result: {other:?}").into()),
    }

    let work_plan = plan("SELECT id FROM resources WHERE id != 'never'", &current)?;
    let public_work_query = q03::SnapshotQuery::compile(
        "SELECT id FROM resources WHERE id != 'never'",
        &current,
        q03::AstLimits::default(),
    )?;
    let mut sources = work_plan.sources();
    let (relation, _) = sources.next().ok_or("missing work-test source")?;
    check!(sources.next().is_none());
    check!(work_plan.joins().next().is_none());
    check!(work_plan.selection().is_some());
    check!(work_plan.group_by().is_empty());
    check!(work_plan.order_by().next().is_none());
    let predicate = work_plan.selection().ok_or("missing work-test predicate")?;
    check!(matches!(predicate, q03::ExprPlan::Binary { .. }));
    let input_rows = current
        .tables()
        .iter()
        .find(|table| table.name() == relation)
        .map(|table| table.rows().len())
        .ok_or("missing work-test input table")?;
    let exact_work = input_rows.checked_mul(3).ok_or("work threshold overflow")?;
    check_eq!(exact_work, 9);
    let public_work_batch = public_work_query.evaluate_batch(
        q03::EvalCursor::start(),
        QueryBudget {
            max_work_rows: exact_work,
            ..QueryBudget::default()
        },
    )?;
    let q03::OfflineQueryBatch {
        columns,
        rows,
        next,
        truncated,
        provenance,
    } = public_work_batch;
    check_eq!(columns, work_plan.output_schema().to_vec());
    check_eq!(
        rows,
        vec![
            q03::EvalRow(vec![Scalar::Text("r1".into())]),
            q03::EvalRow(vec![Scalar::Text("r2".into())]),
            q03::EvalRow(vec![Scalar::Text("r3".into())]),
        ]
    );
    check_eq!(provenance, *current.provenance());
    check!(next.is_none());
    check!(truncated.is_none());
    let one_under_work = exact_work
        .checked_sub(1)
        .ok_or("work threshold underflow")?;
    let one_under_public_batch = public_work_query.evaluate_batch(
        q03::EvalCursor::start(),
        QueryBudget {
            max_work_rows: one_under_work,
            ..QueryBudget::default()
        },
    )?;
    check_eq!(
        one_under_public_batch.columns,
        work_plan.output_schema().to_vec()
    );
    check!(one_under_public_batch.rows.is_empty());
    check_eq!(
        one_under_public_batch.truncated,
        Some(TruncationReason::WorkLimit)
    );
    check!(one_under_public_batch.next.is_none());
    check_eq!(one_under_public_batch.provenance, *current.provenance());
    let exact_work_budget = QueryBudget {
        max_work_rows: exact_work,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &current,
        &work_plan,
        exact_work_budget,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete {
            columns: next_columns,
            rows: next_rows,
            provenance: next_provenance,
        } => {
            check_eq!(next_columns, work_plan.output_schema().to_vec());
            check_eq!(
                next_rows,
                vec![
                    q03::EvalRow(vec![Scalar::Text("r1".into())]),
                    q03::EvalRow(vec![Scalar::Text("r2".into())]),
                    q03::EvalRow(vec![Scalar::Text("r3".into())]),
                ]
            );
            check_eq!(next_provenance, *current.provenance());
        }
        QueryOutcome::Truncated { .. } => {
            return Err("exact work budget must complete the filtered projection".into());
        }
        QueryOutcome::Cancelled => {
            return Err("exact work budget query was unexpectedly cancelled".into());
        }
        QueryOutcome::Rejected(reject) => {
            return Err(
                format!("exact work budget query was unexpectedly rejected: {reject:?}").into(),
            );
        }
        QueryOutcome::Unavailable(error) => {
            return Err(
                format!("exact work budget query was unexpectedly unavailable: {error:?}").into(),
            );
        }
    }
    let bounded_work = QueryBudget {
        max_work_rows: one_under_work,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &current,
        &work_plan,
        bounded_work,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Truncated {
            columns: next_columns,
            rows: next_rows,
            reason: TruncationReason::WorkLimit,
            provenance: next_provenance,
        } => {
            check_eq!(next_columns, work_plan.output_schema().to_vec());
            check!(next_rows.is_empty());
            check_eq!(next_provenance, *current.provenance());
        }
        other => return Err(format!("unexpected one-under WorkLimit result: {other:?}").into()),
    }
    let recovered = q03::execute_snapshot(
        &current,
        &work_plan,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    match recovered {
        QueryOutcome::Complete {
            rows: next_rows,
            provenance: next_provenance,
            ..
        } => {
            check_eq!(
                next_rows,
                vec![
                    q03::EvalRow(vec![Scalar::Text("r1".into())]),
                    q03::EvalRow(vec![Scalar::Text("r2".into())]),
                    q03::EvalRow(vec![Scalar::Text("r3".into())]),
                ]
            );
            check_eq!(next_provenance, *current.provenance());
        }
        other => return Err(format!("unexpected WorkLimit recovery: {other:?}").into()),
    }

    Ok(())
}

#[tokio::test]
async fn snapshot_query_rejects_forbidden_inputs_and_recovers() -> TestResult {
    let snapshot = fixture("r2", 20)?;
    let sql = "SELECT COUNT(*) AS n FROM resources";
    let accepted = q03::SnapshotQuery::compile(sql, &snapshot, q03::AstLimits::default())?;
    let initial = accepted.evaluate_batch(q03::EvalCursor::start(), QueryBudget::default())?;
    check_eq!(
        initial.columns,
        vec![ColumnSchema::new("n", ScalarType::Integer, false)]
    );
    check_eq!(initial.rows, vec![q03::EvalRow(vec![Scalar::Integer(3)])]);
    check_eq!(initial.provenance, *snapshot.provenance());
    check!(initial.next.is_none());
    check!(initial.truncated.is_none());

    check!(matches!(
        q03::SnapshotQuery::compile(
            "DELETE FROM resources",
            &snapshot,
            q03::AstLimits::default()
        ),
        Err(q03::QueryReject::ForbiddenStatement)
    ));
    let external_sql = "SELECT * FROM pg_read_file('/etc/passwd')";
    let external_ast = q03::parse_read_ast(external_sql, q03::AstLimits::default())?;
    check!(external_ast.node_count() > 0);
    check!(matches!(
        q03::SnapshotQuery::compile(external_sql, &snapshot, q03::AstLimits::default()),
        Err(q03::QueryReject::UnsupportedAstNode)
    ));

    let recovered = q03::SnapshotQuery::compile(sql, &snapshot, q03::AstLimits::default())?;
    let recovered_batch =
        recovered.evaluate_batch(q03::EvalCursor::start(), QueryBudget::default())?;
    check_eq!(recovered_batch.columns, initial.columns);
    check_eq!(recovered_batch.rows, initial.rows);
    check_eq!(recovered_batch.provenance, *snapshot.provenance());
    check!(recovered_batch.next.is_none());
    check!(recovered_batch.truncated.is_none());
    Ok(())
}

#[tokio::test]
async fn snapshot_query_work_budget_exact_and_one_under_are_observable() -> TestResult {
    let snapshot = fixture("r2", 20)?;
    let sql = "SELECT id FROM resources WHERE id != 'never'";
    let query = q03::SnapshotQuery::compile(sql, &snapshot, q03::AstLimits::default())?;
    let exact_work = 9usize;
    let rows = vec![
        q03::EvalRow(vec![Scalar::Text("r1".into())]),
        q03::EvalRow(vec![Scalar::Text("r2".into())]),
        q03::EvalRow(vec![Scalar::Text("r3".into())]),
    ];
    let exact = query.evaluate_batch(
        q03::EvalCursor::start(),
        QueryBudget {
            max_work_rows: exact_work,
            ..QueryBudget::default()
        },
    )?;
    check_eq!(
        exact.columns,
        vec![ColumnSchema::new("id", ScalarType::Text, false)]
    );
    check_eq!(exact.rows, rows);
    check_eq!(exact.provenance, *snapshot.provenance());
    check!(exact.next.is_none());
    check!(exact.truncated.is_none());

    let one_under_work = exact_work
        .checked_sub(1)
        .ok_or("work threshold underflow")?;
    let one_under = query.evaluate_batch(
        q03::EvalCursor::start(),
        QueryBudget {
            max_work_rows: one_under_work,
            ..QueryBudget::default()
        },
    )?;
    check_eq!(one_under.columns, exact.columns);
    check!(one_under.rows.is_empty());
    check_eq!(one_under.truncated, Some(TruncationReason::WorkLimit));
    check_eq!(one_under.provenance, *snapshot.provenance());
    check!(one_under.next.is_none());
    Ok(())
}

#[tokio::test]
async fn immutable_parameter_template_rejects_bad_binding_and_recovers() -> TestResult {
    let snapshot = fixture("r1", 10)?;
    let sql = "SELECT id FROM resources WHERE cost >= $1 ORDER BY id";
    let ast = q03::parse_read_ast(sql, q03::AstLimits::default())?;
    let template = q03::compile_read_plan_template(ast, snapshot.schema())?;
    check_eq!(template.parameter_types(), &[ScalarType::Integer]);
    check_eq!(template.dependencies().len(), 1);
    check_eq!(
        template
            .dependencies()
            .first()
            .map(|dependency| dependency.relation.as_str()),
        Some("resources")
    );
    check_eq!(
        template
            .dependencies()
            .first()
            .map(|dependency| dependency.columns.clone()),
        Some(vec!["cost".to_owned(), "id".to_owned()])
    );

    check!(matches!(
        template.bind(&[]),
        Err(q03::BindError::MissingBindings {
            expected: 1,
            actual: 0
        })
    ));
    check!(matches!(
        template.bind(&[Scalar::Text("20".into())]),
        Err(q03::BindError::TypeMismatch { index: 1, .. })
    ));
    let batch_plan = plan("SELECT id FROM resources", &snapshot)?;
    let wrong_budget_cursor = q03::evaluate_snapshot_batch(
        &snapshot,
        &batch_plan,
        q03::EvalCursor::start(),
        QueryBudget {
            max_rows: 2,
            ..QueryBudget::default()
        },
    )?;
    if let Some(next) = wrong_budget_cursor.next {
        check_eq!(
            q03::evaluate_snapshot_batch(&snapshot, &batch_plan, next, QueryBudget::default())
                .err(),
            Some(q03::EvalError::CursorMismatch)
        );
    }
    let null_binding = template.bind(&[Scalar::Null])?;
    check_eq!(null_binding.parameters(), &[Scalar::Null]);
    check_eq!(null_binding.parameter_types(), &[ScalarType::Integer]);
    let first = template.bind(&[Scalar::Integer(20)])?;
    match q03::execute_snapshot(
        &snapshot,
        &first,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => check_eq!(
            rows.iter()
                .map(|row| row.0.first().cloned())
                .collect::<Vec<_>>(),
            vec![Some(Scalar::Text("r2".into()))]
        ),
        other => return Err(format!("unexpected bound result: {other:?}").into()),
    }
    let recovered = template.bind(&[Scalar::Integer(10)])?;
    match q03::execute_snapshot(
        &snapshot,
        &recovered,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => {
            check_eq!(
                rows,
                vec![
                    q03::EvalRow(vec![Scalar::Text("r1".into())]),
                    q03::EvalRow(vec![Scalar::Text("r2".into())]),
                ]
            );
        }
        other => return Err(format!("unexpected rebound result: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn aggregate_validation_rejects_invalid_shapes_and_recovers() -> TestResult {
    let snapshot = fixture("r1", 10)?;
    let invalid = [
        "SELECT id, SUM(cost) FROM resources",
        "SELECT SUM(cost) + 1 FROM resources",
        "SELECT id FROM resources WHERE COUNT(*) > 1",
        "SELECT id FROM resources GROUP BY COUNT(*)",
        "SELECT SUM(COUNT(cost)) FROM resources",
    ];
    for sql in invalid {
        let result = q03::parse_read_ast(sql, q03::AstLimits::default())
            .and_then(|ast| q03::compile_read_plan(ast, snapshot.schema()));
        check!(result.is_err());
    }
    let valid = plan("SELECT COUNT(*) AS n FROM resources", &snapshot)?;
    check!(valid.has_aggregates());
    match q03::execute_snapshot(
        &snapshot,
        &valid,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => {
            check_eq!(rows, vec![q03::EvalRow(vec![Scalar::Integer(3)])])
        }
        other => return Err(format!("unexpected aggregate recovery: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn query_rejections_and_result_budget_are_visible() -> TestResult {
    let snapshot = fixture("r1", 10)?;
    check!(matches!(
        q03::parse_read_ast(
            "SELECT * FROM pg_read_file('/etc/passwd')",
            q03::AstLimits::default()
        )
        .and_then(|ast| q03::compile_read_plan(ast, snapshot.schema())),
        Err(q03::QueryReject::UnsupportedAstNode)
    ));
    check!(matches!(
        q03::parse_read_ast("SELECT missing FROM resources", q03::AstLimits::default())
            .and_then(|ast| q03::compile_read_plan(ast, snapshot.schema())),
        Err(q03::QueryReject::UnknownIdentifier)
    ));
    let compiled = plan("SELECT id FROM resources", &snapshot)?;
    let byte_limited = QueryBudget {
        max_bytes: 14,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &snapshot,
        &compiled,
        byte_limited,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Truncated {
            rows,
            reason: TruncationReason::ByteLimit,
            ..
        } => {
            check_eq!(
                rows,
                vec![
                    q03::EvalRow(vec![Scalar::Text("r1".into())]),
                    q03::EvalRow(vec![Scalar::Text("r2".into())])
                ]
            );
        }
        other => return Err(format!("unexpected byte budget result: {other:?}").into()),
    }
    let cell_limited = QueryBudget {
        max_cells: 2,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &snapshot,
        &compiled,
        cell_limited,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Truncated {
            rows,
            reason: TruncationReason::CellLimit,
            ..
        } => {
            check_eq!(
                rows,
                vec![
                    q03::EvalRow(vec![Scalar::Text("r1".into())]),
                    q03::EvalRow(vec![Scalar::Text("r2".into())])
                ]
            );
        }
        other => return Err(format!("unexpected cell budget result: {other:?}").into()),
    }
    let exact_byte_budget = QueryBudget {
        max_bytes: 21,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &snapshot,
        &compiled,
        exact_byte_budget,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => check_eq!(rows.len(), 3),
        other => return Err(format!("unexpected exact byte budget result: {other:?}").into()),
    }
    let exact_cell_budget = QueryBudget {
        max_cells: 3,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &snapshot,
        &compiled,
        exact_cell_budget,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => check_eq!(rows.len(), 3),
        other => return Err(format!("unexpected exact cell budget result: {other:?}").into()),
    }
    let two_columns = plan("SELECT id, cost FROM resources", &snapshot)?;
    let column_limited = QueryBudget {
        max_columns: 1,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &snapshot,
        &two_columns,
        column_limited,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Truncated {
            rows,
            reason: TruncationReason::CellLimit,
            ..
        } => check!(rows.is_empty()),
        other => return Err(format!("unexpected column budget result: {other:?}").into()),
    }
    let exact_columns = QueryBudget {
        max_columns: 2,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(
        &snapshot,
        &two_columns,
        exact_columns,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { columns, rows, .. } => {
            check_eq!(columns.len(), 2);
            check_eq!(rows.len(), 3);
        }
        other => return Err(format!("unexpected exact column budget result: {other:?}").into()),
    }
    let budget = QueryBudget {
        max_rows: 2,
        ..QueryBudget::default()
    };
    match q03::execute_snapshot(&snapshot, &compiled, budget, &CancellationToken::new()).await {
        QueryOutcome::Truncated {
            rows,
            reason: TruncationReason::RowLimit,
            ..
        } => {
            check_eq!(
                rows,
                vec![
                    q03::EvalRow(vec![Scalar::Text("r1".into())]),
                    q03::EvalRow(vec![Scalar::Text("r2".into())])
                ]
            );
        }
        other => return Err(format!("unexpected budget result: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn cursor_pages_are_ordered_complete_and_terminal() -> TestResult {
    let base = fixture("pages", 30)?;
    let schema = base.schema().clone();
    let resource_rows = (0..513)
        .map(|index| {
            vec![
                Scalar::Text(format!("r{index:03}").into()),
                Scalar::Integer(1),
                Scalar::Integer(i64::from(index)),
            ]
        })
        .collect();
    let snapshot = SnapshotTables::new(
        schema,
        vec![
            SnapshotTable::new("resources", resource_rows),
            base.tables().get(1).ok_or("missing groups table")?.clone(),
        ],
        QueryProvenance::new("pages", 30, [9; 32]),
    )?;
    let compiled = plan("SELECT id FROM resources ORDER BY id", &snapshot)?;
    let pinned = q03::SnapshotQuery::compile(
        "SELECT id FROM resources ORDER BY id",
        &snapshot,
        q03::AstLimits::default(),
    )?;
    let budget = QueryBudget::default();
    let first = pinned.evaluate_batch(q03::EvalCursor::start(), budget.clone())?;
    check_eq!(first.provenance, *snapshot.provenance());
    let changed_snapshot = SnapshotTables::new(
        snapshot.schema().clone(),
        vec![
            SnapshotTable::new(
                "resources",
                vec![vec![
                    Scalar::Text("changed".into()),
                    Scalar::Integer(1),
                    Scalar::Integer(1),
                ]],
            ),
            snapshot
                .tables()
                .get(1)
                .ok_or("missing groups table")?
                .clone(),
        ],
        QueryProvenance::new("pages", 30, [9; 32]),
    )?;
    check_eq!(
        q03::evaluate_snapshot_batch(
            &changed_snapshot,
            &compiled,
            first.next.clone().ok_or("missing next cursor")?,
            budget.clone()
        )
        .err(),
        Some(q03::EvalError::CursorMismatch)
    );
    let (worker_tables, worker_plan) = pinned.cloned_parts();
    check_eq!(worker_tables.provenance(), snapshot.provenance());
    check_eq!(worker_plan, compiled);
    let mut cursor = first.next;
    let mut rows = first.rows;
    let mut page_count = 1usize;
    while let Some(current) = cursor.take() {
        let batch = pinned.evaluate_batch(current, budget.clone())?;
        page_count = page_count.checked_add(1).ok_or("page count overflow")?;
        rows.extend(batch.rows);
        cursor = batch.next;
        if cursor.is_none() {
            check_eq!(batch.truncated, None);
        }
    }
    let expected = (0..513)
        .map(|index| q03::EvalRow(vec![Scalar::Text(format!("r{index:03}").into())]))
        .collect::<Vec<_>>();
    check_eq!(page_count, 3);
    check_eq!(rows, expected);
    Ok(())
}

#[tokio::test]
async fn read_only_identity_ctes_are_bounded_and_adverse_ctes_reject() -> TestResult {
    let snapshot = fixture("r1", 10)?;
    let mut bounded_ctes = String::from("WITH c0 AS (SELECT * FROM resources)");
    for index in 1..q03::MAX_CTES {
        bounded_ctes.push_str(&format!(", c{index} AS (SELECT * FROM c{})", index - 1));
    }
    bounded_ctes.push_str(&format!(
        " SELECT id FROM c{} ORDER BY id",
        q03::MAX_CTES - 1
    ));
    let bounded_plan = plan(&bounded_ctes, &snapshot)?;
    check_eq!(bounded_plan.sources().count(), 1);
    match q03::execute_snapshot(
        &snapshot,
        &bounded_plan,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete {
            rows, provenance, ..
        } => {
            check_eq!(
                rows,
                vec![
                    q03::EvalRow(vec![Scalar::Text("r1".into())]),
                    q03::EvalRow(vec![Scalar::Text("r2".into())]),
                    q03::EvalRow(vec![Scalar::Text("r3".into())]),
                ]
            );
            check_eq!(provenance, *snapshot.provenance());
        }
        other => return Err(format!("unexpected max-CTE result: {other:?}").into()),
    }
    let mut excessive_ctes = String::from("WITH c0 AS (SELECT * FROM resources)");
    for index in 1..=q03::MAX_CTES {
        excessive_ctes.push_str(&format!(", c{index} AS (SELECT * FROM c{})", index - 1));
    }
    excessive_ctes.push_str(&format!(" SELECT id FROM c{}", q03::MAX_CTES));
    check!(matches!(
        q03::parse_read_ast(&excessive_ctes, q03::AstLimits::default()),
        Err(q03::QueryReject::AstBudget)
    ));

    let cte = plan(
        "WITH resource_rows AS (SELECT * FROM resources), filtered_rows AS (SELECT * FROM resource_rows) SELECT id FROM filtered_rows ORDER BY id",
        &snapshot,
    )?;
    match q03::execute_snapshot(
        &snapshot,
        &cte,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => check_eq!(
            rows,
            vec![
                q03::EvalRow(vec![Scalar::Text("r1".into())]),
                q03::EvalRow(vec![Scalar::Text("r2".into())]),
                q03::EvalRow(vec![Scalar::Text("r3".into())]),
            ]
        ),
        other => return Err(format!("unexpected CTE result: {other:?}").into()),
    }
    let adverse = [
        "WITH resource_rows AS (SELECT * FROM resources WHERE cost > 0) SELECT id FROM resource_rows",
        "WITH RECURSIVE resource_rows AS (SELECT * FROM resources) SELECT id FROM resource_rows",
        "WITH resource_rows(id) AS (SELECT * FROM resources) SELECT id FROM resource_rows",
        "WITH resource_rows AS (SELECT * FROM resources LIMIT 1) SELECT id FROM resource_rows",
    ];
    for sql in adverse {
        let result = q03::parse_read_ast(sql, q03::AstLimits::default())
            .and_then(|ast| q03::compile_read_plan(ast, snapshot.schema()));
        check!(result.is_err());
    }
    Ok(())
}

#[test]
fn parser_handles_bounded_arbitrary_utf8_and_sql_bytes() -> TestResult {
    use proptest::prelude::*;
    let strategy = prop::collection::vec(any::<u8>(), 0..256);
    proptest!(|(bytes in strategy)| {
        if let Ok(sql) = std::str::from_utf8(&bytes) {
            let result = q03::parse_read_ast(sql, q03::AstLimits::default());
            if let Ok(ast) = result {
                prop_assert!(ast.node_count() <= q03::MAX_AST_NODES);
            }
        }
    });
    let too_large = "x".repeat(q03::MAX_SQL_BYTES + 1);
    check!(matches!(
        q03::parse_read_ast(&too_large, q03::AstLimits::default()),
        Err(q03::QueryReject::SqlBytesLimit)
    ));
    Ok(())
}

#[tokio::test]
async fn cancellation_stops_in_flight_scan_and_same_plan_recovers() -> TestResult {
    use std::sync::mpsc;
    let base = fixture("r1", 10)?;
    let schema = base.schema().clone();
    let resource_rows = (0..8_192)
        .map(|index| {
            vec![
                Scalar::Text(format!("r{index:05}").into()),
                Scalar::Integer(1),
                Scalar::Integer(10),
            ]
        })
        .collect();
    let group_rows = base
        .tables()
        .get(1)
        .ok_or("missing groups table")?
        .rows()
        .to_vec();
    let snapshot = SnapshotTables::new(
        schema,
        vec![
            SnapshotTable::new("resources", resource_rows),
            SnapshotTable::new("groups", group_rows),
        ],
        QueryProvenance::new("r1", 10, [7; 32]),
    )?;
    let compiled = plan("SELECT id FROM resources ORDER BY id", &snapshot)?;
    let cancel = CancellationToken::new();
    let (reached_tx, reached_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let worker_cancel = cancel.clone();
    let worker_snapshot = snapshot.clone();
    let worker_plan = compiled.clone();
    let worker = tokio::spawn(async move {
        q03::execute_snapshot_with_checkpoint(
            &worker_snapshot,
            &worker_plan,
            QueryBudget::default(),
            &worker_cancel,
            4_096,
            reached_tx,
            release_rx,
        )
        .await
    });
    tokio::task::spawn_blocking(move || reached_rx.recv()).await??;
    cancel.cancel();
    release_tx.send(())?;
    check_eq!(worker.await?, QueryOutcome::Cancelled);
    let retry = q03::execute_snapshot(
        &snapshot,
        &compiled,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    match retry {
        QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => {
            check_eq!(columns, compiled.output_schema().to_vec());
            check_eq!(
                rows,
                (0..8_192)
                    .map(|index| {
                        q03::EvalRow(vec![Scalar::Text(format!("r{index:05}").into())])
                    })
                    .collect::<Vec<_>>()
            );
            check_eq!(provenance, *snapshot.provenance());
        }
        other => {
            return Err(format!("unexpected same-plan cancellation recovery: {other:?}").into());
        }
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn deadline_expires_during_evaluation_and_recovers_after_release() -> TestResult {
    use std::sync::mpsc;
    let snapshot = fixture("r1", 10)?;
    let compiled = plan("SELECT id FROM resources", &snapshot)?;
    let cancel = CancellationToken::new();
    let (reached_tx, reached_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let worker_cancel = cancel.clone();
    let worker_snapshot = snapshot.clone();
    let worker_plan = compiled.clone();
    let worker = tokio::spawn(async move {
        q03::execute_snapshot_with_checkpoint(
            &worker_snapshot,
            &worker_plan,
            QueryBudget {
                elapsed_ms: 10,
                ..QueryBudget::default()
            },
            &worker_cancel,
            1,
            reached_tx,
            release_rx,
        )
        .await
    });
    tokio::task::spawn_blocking(move || reached_rx.recv()).await??;
    tokio::time::advance(std::time::Duration::from_millis(10)).await;
    release_tx.send(())?;
    match worker.await? {
        QueryOutcome::Truncated {
            columns,
            rows,
            reason: TruncationReason::ElapsedTime,
            provenance,
        } => {
            check_eq!(columns, compiled.output_schema().to_vec());
            check!(rows.is_empty());
            check_eq!(provenance, *snapshot.provenance());
        }
        other => {
            return Err(format!("unexpected result after execution deadline: {other:?}").into());
        }
    }
    tokio::time::resume();
    match q03::execute_snapshot(
        &snapshot,
        &compiled,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => check_eq!(
            rows,
            vec![
                q03::EvalRow(vec![Scalar::Text("r1".into())]),
                q03::EvalRow(vec![Scalar::Text("r2".into())]),
                q03::EvalRow(vec![Scalar::Text("r3".into())]),
            ]
        ),
        other => return Err(format!("unexpected recovery result: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn cancellation_is_terminal_and_asof_miss_recovers() -> TestResult {
    let snapshot = fixture("r1", 10)?;
    let compiled = plan("SELECT COUNT(*) AS n FROM resources", &snapshot)?;
    let cancel = CancellationToken::new();
    cancel.cancel();
    check_eq!(
        q03::execute_snapshot(&snapshot, &compiled, QueryBudget::default(), &cancel).await,
        QueryOutcome::Cancelled
    );

    let empty = SnapshotArchive::new(Vec::new())?;
    check_eq!(
        empty.select_as_of(10).err(),
        Some(AsOfError::NoRevisionAtOrBefore)
    );
    let archive = SnapshotArchive::new(vec![snapshot.clone()])?;
    match q03::execute_as_of(
        &archive,
        &compiled,
        QueryBudget::default(),
        10,
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete {
            provenance, rows, ..
        } => {
            check_eq!(provenance.revision_id, "r1");
            check_eq!(
                rows.first().map(|row| row.0.clone()),
                Some(vec![Scalar::Integer(3)])
            );
        }
        other => return Err(format!("unexpected retry: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn ungrouped_aggregate_ordered_by_its_aggregate_returns_one_row() -> TestResult {
    let tables = fixture("r1", 10)?;
    let compiled = plan(
        "SELECT COUNT(*) AS n FROM resources ORDER BY COUNT(*)",
        &tables,
    )?;
    match q03::execute_snapshot(
        &tables,
        &compiled,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => {
            check_eq!(rows, vec![q03::EvalRow(vec![Scalar::Integer(3)])]);
        }
        other => return Err(format!("unexpected aggregate order: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn ordering_thousands_of_rows_stays_within_the_default_work_budget() -> TestResult {
    let base = fixture("r1", 10)?;
    let rows = (0..1_500)
        .map(|index| {
            vec![
                Scalar::Text(format!("r{index:04}").into()),
                Scalar::Integer(1),
                Scalar::Integer(index),
            ]
        })
        .collect();
    let tables = SnapshotTables::new(
        base.schema().clone(),
        vec![
            SnapshotTable::new("resources", rows),
            base.tables().get(1).ok_or("missing groups table")?.clone(),
        ],
        QueryProvenance::new("r1", 10, [7; 32]),
    )?;
    let compiled = plan("SELECT id FROM resources ORDER BY id DESC", &tables)?;
    match q03::execute_snapshot(
        &tables,
        &compiled,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete {
            rows: matched_rows, ..
        } => {
            check_eq!(matched_rows.len(), 1_500);
            check_eq!(
                matched_rows.first().map(|row| row.0.clone()),
                Some(vec![Scalar::Text("r1499".into())])
            );
            check_eq!(
                matched_rows.last().map(|row| row.0.clone()),
                Some(vec![Scalar::Text("r0000".into())])
            );
        }
        other => return Err(format!("unexpected large order: {other:?}").into()),
    }
    Ok(())
}
