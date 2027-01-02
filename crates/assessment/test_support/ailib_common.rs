#![allow(dead_code)]

use inventory_assessment::query::{
    library::projection::{BoundProjection, Subject},
    library::{
        self, InventoryLibrary, InventoryPack, InventoryRunOptions, LibraryRunError, Question,
    },
    q03::{EvalRow, QueryBudget, QueryOutcome, ScalarType},
};
use inventory_core::record::{FieldId, KeyRef, Record, RecordBuilder, ValueRef};
use std::error::Error;
use tokio_util::sync::CancellationToken;

pub(crate) type TestResult<T = ()> = Result<T, Box<dyn Error>>;

pub(crate) fn expected_name(question: Question) -> &'static str {
    match question {
        Question::Identifiers => "identifiers",
        Question::CountByAccount => "count_by_account",
        Question::CountByRegion => "count_by_region",
        Question::ByState => "by_state",
        Question::MissingDetails => "missing_details",
    }
}

pub(crate) fn expected_schema(question: Question) -> Vec<(&'static str, ScalarType, bool)> {
    match question {
        Question::Identifiers => vec![
            ("account_id", ScalarType::Text, false),
            ("region", ScalarType::Text, false),
            ("resource_id", ScalarType::Text, false),
        ],
        Question::CountByAccount => vec![
            ("account_id", ScalarType::Text, false),
            ("resource_count", ScalarType::Integer, false),
        ],
        Question::CountByRegion => vec![
            ("region", ScalarType::Text, false),
            ("resource_count", ScalarType::Integer, false),
        ],
        Question::ByState => vec![
            ("account_id", ScalarType::Text, false),
            ("region", ScalarType::Text, false),
            ("state", ScalarType::Text, true),
            ("resource_count", ScalarType::Integer, false),
        ],
        Question::MissingDetails => vec![
            ("account_id", ScalarType::Text, false),
            ("region", ScalarType::Text, false),
            ("resource_id", ScalarType::Text, false),
            ("detail_missing_reason", ScalarType::Text, true),
        ],
    }
}

pub(crate) fn expected_result_columns(question: Question) -> Vec<library::ResultColumn> {
    expected_schema(question)
        .into_iter()
        .map(|(name, scalar, nullable)| library::ResultColumn {
            name,
            scalar_type: match scalar {
                ScalarType::Integer => "integer",
                ScalarType::Boolean | ScalarType::Text | ScalarType::TimestampMillis => "text",
            },
            nullable,
        })
        .collect()
}

pub(crate) fn assert_rows(
    outcome: QueryOutcome,
    question: Question,
    expected_rows: Vec<EvalRow>,
) -> TestResult {
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            assert_eq!(
                columns
                    .iter()
                    .map(|column| (column.name.as_str(), column.scalar_type, column.nullable))
                    .collect::<Vec<_>>(),
                expected_schema(question)
            );
            assert_eq!(rows, expected_rows);
            Ok(())
        }
        other => Err(std::io::Error::other(format!(
            "expected complete {question:?} result, received {other:?}"
        ))
        .into()),
    }
}

pub(crate) async fn run_pack(
    pack: &InventoryPack<'_>,
    question: Question,
    projection: &BoundProjection,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, LibraryRunError> {
    pack.run(
        question,
        projection,
        &InventoryRunOptions::new(
            account,
            region,
            QueryBudget::default(),
            &CancellationToken::new(),
        ),
    )
    .await
}

pub(crate) async fn run_consumer(
    consumer: &InventoryLibrary<'_>,
    subject: Subject,
    question: Question,
    projection: &BoundProjection,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, LibraryRunError> {
    consumer
        .run(
            subject,
            question,
            projection,
            &InventoryRunOptions::new(
                account,
                region,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await
}

pub(crate) fn text_record(
    path: &[FieldId],
    value: Option<&str>,
    label: &'static str,
) -> TestResult<Record> {
    let field = path.first().ok_or_else(|| std::io::Error::other(label))?;
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    if let Some(present_value) = value {
        builder.scalar(Some(KeyRef::Field(*field)), ValueRef::Text(present_value))?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}
