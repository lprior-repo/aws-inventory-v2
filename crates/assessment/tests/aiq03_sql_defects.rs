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

use inventory_assessment::query::q03::{
    self, ColumnSchema, QueryBudget, QueryOutcome, QueryProvenance, RelationSchema, Scalar,
    ScalarType, SnapshotSchema, SnapshotTable, SnapshotTables,
};
use std::error::Error;
use tokio_util::sync::CancellationToken;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn tables(rows: &[(Option<i64>, i64)]) -> TestResult<SnapshotTables> {
    let schema = SnapshotSchema::new(vec![RelationSchema::new(
        "r",
        vec![
            ColumnSchema::new("a", ScalarType::Integer, true),
            ColumnSchema::new("b", ScalarType::Integer, false),
        ],
    )])?;
    let rows = rows
        .iter()
        .map(|(a, b)| vec![a.map_or(Scalar::Null, Scalar::Integer), Scalar::Integer(*b)])
        .collect();
    Ok(SnapshotTables::new(
        schema,
        vec![SnapshotTable::new("r", rows)],
        QueryProvenance::new("r1", 1, [7; 32]),
    )?)
}

async fn run(sql: &str, tables: &SnapshotTables) -> Result<Vec<Option<i64>>, String> {
    let ast = q03::parse_read_ast(sql, q03::AstLimits::default()).map_err(|e| format!("{e:?}"))?;
    let plan = q03::compile_read_plan(ast, tables.schema()).map_err(|e| format!("{e:?}"))?;
    match q03::execute_snapshot(
        tables,
        &plan,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
    {
        QueryOutcome::Complete { rows, .. } => Ok(rows
            .into_iter()
            .map(|row| match row.0.first() {
                Some(Scalar::Integer(value)) => Some(*value),
                _ => None,
            })
            .collect()),
        other => Err(format!("{other:?}")),
    }
}

#[tokio::test]
async fn sum_keeps_a_wide_running_total() -> TestResult {
    let fits = tables(&[(Some(i64::MAX), 1), (Some(1), 1), (Some(-1), 1), (None, 1)])?;
    assert_eq!(run("SELECT SUM(a) FROM r", &fits).await?, [Some(i64::MAX)]);
    assert_eq!(
        run("SELECT SUM(a) FROM r GROUP BY b", &fits).await?,
        [Some(i64::MAX)]
    );
    let over = tables(&[(Some(i64::MAX), 1), (Some(1), 1)])?;
    assert!(run("SELECT SUM(a) FROM r", &over).await.is_err());
    assert!(run("SELECT SUM(a) FROM r GROUP BY b", &over).await.is_err());
    assert_eq!(run("SELECT SUM(a) FROM r", &tables(&[])?).await?, [None]);
    Ok(())
}

#[tokio::test]
async fn explicit_null_placement_is_independent_of_direction() -> TestResult {
    let data = tables(&[(Some(1), 0), (None, 0), (Some(2), 0)])?;
    for (order, expected) in [
        ("a ASC NULLS LAST", [Some(1), Some(2), None]),
        ("a ASC NULLS FIRST", [None, Some(1), Some(2)]),
        ("a DESC NULLS FIRST", [None, Some(2), Some(1)]),
        ("a DESC NULLS LAST", [Some(2), Some(1), None]),
        ("a", [None, Some(1), Some(2)]),
        ("a DESC", [Some(2), Some(1), None]),
    ] {
        assert_eq!(
            run(&format!("SELECT a FROM r ORDER BY {order}"), &data).await?,
            expected,
            "{order}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn order_by_positions_and_output_names_use_the_projection() -> TestResult {
    let data = tables(&[(Some(2), 3), (Some(1), 4), (Some(3), 1)])?;
    assert_eq!(
        run("SELECT a FROM r ORDER BY 1", &data).await?,
        [Some(1), Some(2), Some(3)]
    );
    assert!(run("SELECT a FROM r ORDER BY 0", &data).await.is_err());
    assert!(run("SELECT a FROM r ORDER BY 2", &data).await.is_err());
    assert_eq!(
        run("SELECT a AS b FROM r ORDER BY b DESC LIMIT 1", &data).await?,
        [Some(3)]
    );
    Ok(())
}

#[tokio::test]
async fn invalid_aliases_and_predicates_are_rejected_at_compile_time() -> TestResult {
    for data in [tables(&[(Some(1), 1)])?, tables(&[])?] {
        for sql in [
            "SELECT b FROM r AS x(b, a) ORDER BY a",
            "SELECT x.a FROM r x INNER JOIN r y ON y.a",
            "SELECT x.a FROM r x LEFT JOIN r y ON y.a",
            "SELECT a FROM r WHERE a",
            "SELECT x.a FROM r x JOIN r y ON x.a = z.a JOIN r z ON y.a = z.a",
        ] {
            let outcome = run(sql, &data).await;
            assert!(
                outcome.as_ref().is_err_and(|e| !e.starts_with("Complete")),
                "{sql}: {outcome:?}"
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn division_by_zero_is_not_reported_as_overflow() -> TestResult {
    let data = tables(&[(Some(5), 0)])?;
    let zero = run("SELECT a / b FROM r", &data).await;
    let zero = zero.err().ok_or("division by zero succeeded")?;
    let overflow = run("SELECT a / b FROM r", &tables(&[(Some(i64::MIN), -1)])?)
        .await
        .err()
        .ok_or("overflow succeeded")?;
    assert_ne!(zero, overflow);
    Ok(())
}
