use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib13,
        projection::{
            CapturedDetail, CapturedResource, DetailMissingReason, Subject, SubjectFieldPath,
        },
    },
    q03::{
        EvalRow, QueryBudget, QueryOutcome, Scalar, ScalarType as Q03ScalarType, SnapshotSchema,
        SnapshotTables,
    },
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Kind, KindSchema, Region, ResourceId, ResourceKey, ScalarType},
    record::{FieldId, KeyRef, Record, RecordBuilder, ValueRef},
};
use proptest::prelude::*;
use std::{error::Error, sync::Arc};
use tokio_util::sync::CancellationToken;

#[path = "../test_support/inventory_questions.rs"]
mod inventory_questions;

use inventory_questions::{CapturedQuestionFixture, FixtureResult};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";
const EAST: &str = "us-east-1";
const WEST: &str = "us-west-2";
const KIND: &str = "AWS::SQS::Queue";
const ARN_A_STANDARD: &str = "arn:aws:sqs:us-east-1:111111111111:orders";
const ARN_A_FIFO: &str = "arn:aws:sqs:us-east-1:111111111111:events.fifo";
const ARN_B_FIFO: &str = "arn:aws:sqs:us-west-2:222222222222:orders.fifo";
const ARN_B_UNRECOGNIZED: &str = "arn:aws:sqs:us-west-2:222222222222:audit";
const ARN_B_ABSENT: &str = "arn:aws:sqs:us-west-2:222222222222:retention";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("queue")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(2_003)?, FieldId::new(17_136)?],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Queues.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog SQS queue kind differs from the production subject kind",
        )
        .into());
    }
    let state_path = schema
        .columns()
        .iter()
        .find_map(|column| {
            let names_match = column.path().len() == 2
                && column
                    .path()
                    .first()
                    .and_then(|field| catalog.catalog().field_name(*field).ok())
                    == Some("Attributes");
            (names_match && column.scalar() == ScalarType::Text).then(|| column.path().to_vec())
        })
        .ok_or_else(|| {
            std::io::Error::other("catalog has no text Attributes.FifoQueue queue field")
        })?;
    Ok((schema, state_path))
}

fn queue_record(state: Option<&str>, state_path: &[FieldId]) -> TestResult<Record> {
    let [attributes_field, fifo_field] = state_path else {
        return Err(
            std::io::Error::other("queue FIFO field path is not Attributes.FifoQueue").into(),
        );
    };
    let mut builder = RecordBuilder::new(1024, 12, 4)?;
    builder.begin_map(None)?;
    builder.begin_map(Some(KeyRef::Field(*attributes_field)))?;
    if let Some(value) = state {
        builder.scalar(Some(KeyRef::Field(*fifo_field)), ValueRef::Text(value))?;
    }
    builder.end()?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    arn: &str,
    fifo_attribute: Option<&str>,
    kind: &Kind,
    state_path: &[FieldId],
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: kind.clone(),
        id: ResourceId::parse(arn)?,
    };
    Ok(CapturedResource::new(
        key,
        queue_record(fifo_attribute, state_path)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, state_path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_STANDARD,
            Some("FALSE"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_FIFO,
            Some("TrUe"),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_FIFO,
            Some("true"),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_UNRECOGNIZED,
            Some("TRUE "),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_ABSENT,
            None,
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Queues,
        vec![schema],
        vec![SubjectFieldPath::queue_fifo(state_path)],
        rows,
        0xA11B_1313,
    )?)
}

fn snapshot_schema() -> TestResult<SnapshotSchema> {
    Ok(library::inventory_snapshot_schema()?)
}

fn text(value: &str) -> Scalar {
    Scalar::Text(value.into())
}
fn integer(value: i64) -> Scalar {
    Scalar::Integer(value)
}
fn row(values: Vec<Scalar>) -> EvalRow {
    EvalRow(values)
}

fn expected(question: Question) -> (Vec<&'static str>, Vec<EvalRow>) {
    match question {
        Question::Identifiers => (
            vec!["account_id", "region", "resource_id"],
            vec![
                row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_FIFO)]),
                row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_STANDARD)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_UNRECOGNIZED)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_FIFO)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ABSENT)]),
            ],
        ),
        Question::CountByAccount => (
            vec!["account_id", "resource_count"],
            vec![
                row(vec![text(ACCOUNT_A), integer(2)]),
                row(vec![text(ACCOUNT_B), integer(3)]),
            ],
        ),
        Question::CountByRegion => (
            vec!["region", "resource_count"],
            vec![
                row(vec![text(EAST), integer(2)]),
                row(vec![text(WEST), integer(3)]),
            ],
        ),
        Question::ByState => (
            vec!["account_id", "region", "state", "resource_count"],
            vec![
                row(vec![text(ACCOUNT_A), text(EAST), text("fifo"), integer(1)]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("standard"),
                    integer(1),
                ]),
                row(vec![text(ACCOUNT_B), text(WEST), text("fifo"), integer(1)]),
            ],
        ),
        Question::MissingDetails => (
            vec![
                "account_id",
                "region",
                "resource_id",
                "detail_missing_reason",
            ],
            vec![
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text(ARN_A_FIFO),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(ARN_B_UNRECOGNIZED),
                    text("not_captured"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(ARN_B_FIFO),
                    text("decode_failed"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(ARN_B_ABSENT),
                    text("not_captured"),
                ]),
            ],
        ),
    }
}

fn expected_schema(question: Question) -> Vec<(&'static str, Q03ScalarType, bool)> {
    match question {
        Question::Identifiers => vec![
            ("account_id", Q03ScalarType::Text, false),
            ("region", Q03ScalarType::Text, false),
            ("resource_id", Q03ScalarType::Text, false),
        ],
        Question::CountByAccount => vec![
            ("account_id", Q03ScalarType::Text, false),
            ("resource_count", Q03ScalarType::Integer, false),
        ],
        Question::CountByRegion => vec![
            ("region", Q03ScalarType::Text, false),
            ("resource_count", Q03ScalarType::Integer, false),
        ],
        Question::ByState => vec![
            ("account_id", Q03ScalarType::Text, false),
            ("region", Q03ScalarType::Text, false),
            ("state", Q03ScalarType::Text, true),
            ("resource_count", Q03ScalarType::Integer, false),
        ],
        Question::MissingDetails => vec![
            ("account_id", Q03ScalarType::Text, false),
            ("region", Q03ScalarType::Text, false),
            ("resource_id", Q03ScalarType::Text, false),
            ("detail_missing_reason", Q03ScalarType::Text, true),
        ],
    }
}

fn expected_name(question: Question) -> &'static str {
    match question {
        Question::Identifiers => "identifiers",
        Question::CountByAccount => "count_by_account",
        Question::CountByRegion => "count_by_region",
        Question::ByState => "by_state",
        Question::MissingDetails => "missing_details",
    }
}

fn assert_rows(
    outcome: QueryOutcome,
    question: Question,
    expected_rows: Vec<EvalRow>,
) -> TestResult {
    let expected_columns = expected_schema(question);
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            assert_eq!(
                columns
                    .iter()
                    .map(|column| (column.name.as_str(), column.scalar_type))
                    .collect::<Vec<_>>(),
                expected_columns
                    .iter()
                    .map(|(name, scalar, _)| (*name, *scalar))
                    .collect::<Vec<_>>()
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

async fn run_pack(
    pack: &InventoryPack<'_>,
    question: Question,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, LibraryRunError> {
    pack.run(
        question,
        tables,
        coverage,
        account,
        region,
        QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await
}

async fn run_consumer(
    consumer: &InventoryLibrary<'_>,
    question: Question,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, LibraryRunError> {
    consumer
        .run(
            Subject::Queues,
            question,
            tables,
            coverage,
            account,
            region,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await
}

fn assert_queue_registration(pack: &InventoryPack<'_>) -> TestResult {
    assert_eq!(pack.subject(), Subject::Queues);
    assert_eq!(pack.definitions().len(), 5);
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib13.identifiers",
            "ailib13.count_by_account",
            "ailib13.count_by_region",
            "ailib13.by_state",
            "ailib13.missing_details",
        ]
    );
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [131, 132, 133, 134, 135]
    );
    assert_eq!(ailib13::SUBJECT, Subject::Queues);
    assert_eq!(ailib13::QUESTIONS, Question::ALL);
    for definition in pack.definitions() {
        assert_queue_definition(pack, definition)?;
    }
    Ok(())
}

fn assert_queue_definition(
    pack: &InventoryPack<'_>,
    definition: &inventory_assessment::query::q07::NamedQueryDefinition,
) -> TestResult {
    let question = Question::ALL
        .iter()
        .find(|question| {
            definition.name() == format!("ailib13.{}", pack.documentation(**question).stable_name)
        })
        .copied()
        .ok_or_else(|| {
            std::io::Error::other("queue definition has no corresponding named question")
        })?;
    let documentation = pack.documentation(question);
    assert!(
        definition
            .required_relations()
            .iter()
            .any(|relation| relation.as_str() == library::INVENTORY_RELATION)
    );
    assert!(definition.examples().iter().flat_map(|example| example.bindings()).any(|binding|
        matches!(binding, inventory_assessment::query::q07::NamedValue::Text { name, value }
            if name.as_str() == "kind" && value == Subject::Queues.catalog_kind()
        )
    ));
    assert_eq!(
        definition
            .parameters()
            .iter()
            .map(|parameter| (parameter.name.as_str(), parameter.value_type))
            .collect::<Vec<_>>(),
        vec![
            (
                "account_id",
                inventory_assessment::query::q07::NamedParameterType::Text
            ),
            (
                "region",
                inventory_assessment::query::q07::NamedParameterType::Text
            ),
            (
                "kind",
                inventory_assessment::query::q07::NamedParameterType::Text
            ),
        ]
    );
    assert!(definition.sql().contains("inventory_resources"));
    assert!(
        definition.sql().contains("$1")
            && definition.sql().contains("$2")
            && definition.sql().contains("$3")
    );
    match question {
        Question::Identifiers => assert!(
            definition
                .sql()
                .contains("ORDER BY account_id, region, resource_id")
        ),
        Question::CountByAccount => assert!(definition.sql().contains("GROUP BY account_id")),
        Question::CountByRegion => assert!(definition.sql().contains("GROUP BY region")),
        Question::ByState => assert!(
            definition.sql().contains("state_observed = TRUE")
                && definition
                    .sql()
                    .contains("GROUP BY account_id, region, state")
        ),
        Question::MissingDetails => assert!(definition.sql().contains("details_complete = FALSE")),
    }
    assert_eq!(
        documentation
            .result_schema
            .iter()
            .map(|column| column.name)
            .collect::<Vec<_>>(),
        expected_schema(question)
            .iter()
            .map(|(name, _, _)| *name)
            .collect::<Vec<_>>()
    );
    assert_eq!(definition.examples().len(), 1);
    let example = definition
        .examples()
        .first()
        .ok_or_else(|| std::io::Error::other("queue query has no catalog example"))?;
    assert!(example.description.contains(Subject::Queues.native_kind()));
    assert!(
        example
            .description
            .contains("Input units: account_id: UTF-8")
    );
    assert!(example.description.contains("Eligibility:"));
    assert!(example.description.contains("SQL result schema:"));
    for (column, (name, scalar_type, nullable)) in documentation
        .result_schema
        .iter()
        .zip(expected_schema(question))
    {
        assert_eq!(column.name, name);
        assert_eq!(
            column.scalar_type,
            match scalar_type {
                Q03ScalarType::Text => "text",
                Q03ScalarType::Integer => "integer",
                Q03ScalarType::Boolean => "boolean",
                Q03ScalarType::TimestampMillis => "timestamp_millis",
            }
        );
        assert_eq!(column.nullable, nullable);
        let nullability = if nullable { "NULL" } else { "NOT NULL" };
        assert!(example.description.contains(&format!(
            "{name} {} {nullability}",
            match scalar_type {
                Q03ScalarType::Text => "TEXT",
                Q03ScalarType::Integer => "INTEGER",
                Q03ScalarType::Boolean => "BOOLEAN",
                Q03ScalarType::TimestampMillis => "TIMESTAMP_MILLIS",
            }
        )));
    }
    if question == Question::ByState {
        assert!(example.description.contains("Attributes.FifoQueue"));
        assert!(example.description.contains("`true` = fifo"));
        assert!(example.description.contains("`false` = standard"));
        assert!(example.description.contains("not lifecycle state"));
        assert!(
            example
                .description
                .contains("unavailable values are excluded")
        );
    }
    Ok(())
}

fn assert_queue_projection(tables: &SnapshotTables) -> TestResult {
    let rows = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| {
            std::io::Error::other("queue projection has no inventory resource relation")
        })?
        .rows();
    assert!(rows.iter().all(|row| row.len() == 8));
    assert!(
        rows.iter()
            .any(|row| row.get(3) == Some(&Scalar::Text(ARN_A_FIFO.into()))
                && row.get(4) == Some(&Scalar::Text("fifo".into()))
                && row.get(5) == Some(&Scalar::Boolean(true)))
    );
    assert!(rows.iter().any(
        |row| row.get(3) == Some(&Scalar::Text(ARN_A_STANDARD.into()))
            && row.get(4) == Some(&Scalar::Text("standard".into()))
            && row.get(5) == Some(&Scalar::Boolean(true))
    ));
    assert!(
        rows.iter()
            .filter(
                |row| row.get(3) == Some(&Scalar::Text(ARN_B_UNRECOGNIZED.into()))
                    || row.get(3) == Some(&Scalar::Text(ARN_B_ABSENT.into()))
            )
            .all(|row| row.get(4) == Some(&Scalar::Null)
                && row.get(5) == Some(&Scalar::Boolean(false)))
    );
    Ok(())
}

async fn assert_queue_answers(
    pack: &InventoryPack<'_>,
    registry: &InventoryLibrary<'_>,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
) -> TestResult {
    for question in Question::ALL {
        let documentation = pack.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("Attributes.FifoQueue"));
            assert!(documentation.eligibility.contains("not lifecycle state"));
            assert!(
                documentation
                    .eligibility
                    .contains("unavailable values are excluded")
            );
        }
        let result_schema = documentation
            .result_schema
            .iter()
            .map(|column| {
                (
                    column.name,
                    match column.scalar_type {
                        "integer" => Q03ScalarType::Integer,
                        _ => Q03ScalarType::Text,
                    },
                    column.nullable,
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(result_schema, expected_schema(question));
        let rows = expected(question).1;
        assert_rows(
            run_pack(pack, question, tables, coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_consumer(registry, question, tables, coverage, None, None).await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn all_five_queue_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Queues)?.into_parts();
    let direct = ailib13::new(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    let consumer = registry
        .pack(Subject::Queues)
        .ok_or_else(|| std::io::Error::other("queue pack not registered"))?;
    assert_queue_projection(&tables)?;
    assert_queue_registration(&direct)?;
    assert_queue_registration(consumer)?;
    let registered = ailib13::register(&schema)?;
    assert_eq!(registered.definitions().len(), Question::ALL.len());
    assert_queue_answers(&direct, &registry, &tables, &coverage).await
}

#[tokio::test]
async fn missing_queue_scope_is_unknown_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib13::new(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Queues)?.into_parts();

    assert_rows(
        run_consumer(
            &registry,
            Question::CountByAccount,
            &baseline.0,
            &baseline.1,
            Some(ACCOUNT_A),
            None,
        )
        .await?,
        Question::CountByAccount,
        vec![row(vec![text(ACCOUNT_A), integer(2)])],
    )?;
    let adverse = fixture
        .without_coverage(ACCOUNT_A)?
        .project(Subject::Queues)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(&registry, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(&direct, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_consumer(
            &registry,
            Question::CountByAccount,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_A),
            None
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert!(matches!(
        run_consumer(
            &registry,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_A),
            Some(WEST)
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert!(matches!(
        run_consumer(
            &registry,
            Question::Identifiers,
            &baseline.0,
            &baseline.1,
            Some(ACCOUNT_A),
            Some(WEST)
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert_rows(
        run_consumer(
            &registry,
            Question::CountByAccount,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_B),
            None,
        )
        .await?,
        Question::CountByAccount,
        vec![row(vec![text(ACCOUNT_B), integer(3)])],
    )?;
    assert_rows(
        run_consumer(
            &registry,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_UNRECOGNIZED)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_FIFO)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ABSENT)]),
        ],
    )?;

    let recovered = fixture.recovered().project(Subject::Queues)?.into_parts();
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_consumer(&registry, question, &recovered.0, &recovered.1, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(&direct, question, &recovered.0, &recovered.1, None, None).await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

fn complete_detail_capture(
    schema: &Arc<KindSchema>,
    state_path: &[FieldId],
    account_b_arn: &str,
    account_b_fifo: Option<&str>,
    seed: u64,
) -> TestResult<CapturedQuestionFixture> {
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_STANDARD,
            Some("FALSE"),
            kind,
            state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            account_b_arn,
            account_b_fifo,
            kind,
            state_path,
            CapturedDetail::Complete,
        )?,
    ];
    CapturedQuestionFixture::two_account(
        Subject::Queues,
        vec![schema.clone()],
        vec![SubjectFieldPath::queue_fifo(state_path.to_vec())],
        rows,
        seed,
    )
}

fn expect_projected_state(
    tables: &SnapshotTables,
    arn: &str,
    expected_state: &Scalar,
    expected_observed: bool,
) -> TestResult {
    let projected = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("queue projection has no resource relation"))?
        .rows()
        .iter()
        .find(|row| row.get(3) == Some(&text(arn)))
        .ok_or_else(|| std::io::Error::other("queue row was not projected"))?;
    if projected.get(4) != Some(expected_state) {
        return Err(std::io::Error::other(format!(
            "expected state {expected_state:?} for {arn}, got {:?}",
            projected.get(4)
        ))
        .into());
    }
    let observed_scalar = Scalar::Boolean(expected_observed);
    if projected.get(5) != Some(&observed_scalar) {
        return Err(std::io::Error::other(format!(
            "expected observed={observed_scalar:?} for {arn}, got {:?}",
            projected.get(5)
        ))
        .into());
    }
    Ok(())
}

fn expect_by_state_rows(outcome: QueryOutcome, expected_rows: &[EvalRow]) -> TestResult {
    match outcome {
        QueryOutcome::Complete { rows, .. } => {
            if rows.as_slice() != expected_rows {
                return Err(std::io::Error::other(format!(
                    "by_state rows differ: got {rows:?}, expected {expected_rows:?}"
                ))
                .into());
            }
            Ok(())
        }
        other => Err(std::io::Error::other(format!(
            "expected complete by_state result, received {other:?}"
        ))
        .into()),
    }
}

#[tokio::test]
async fn complete_detail_unavailable_fifo_is_excluded_then_recovers() -> TestResult {
    let (schema, state_path) = native_schema()?;
    let snapshot_schema = library::inventory_snapshot_schema()?;
    let pack = ailib13::new(&snapshot_schema)?;
    let standard_row = |account: &str, region: &str| {
        row(vec![
            text(account),
            text(region),
            text("standard"),
            integer(1),
        ])
    };

    let absent = complete_detail_capture(&schema, &state_path, ARN_B_ABSENT, None, 0xA11B_1314)?;
    let (tables, coverage) = absent.project(Subject::Queues)?.into_parts();
    expect_projected_state(&tables, ARN_B_ABSENT, &Scalar::Null, false)?;
    expect_by_state_rows(
        run_pack(&pack, Question::ByState, &tables, &coverage, None, None).await?,
        &[standard_row(ACCOUNT_A, EAST)],
    )?;

    let unrecognized = complete_detail_capture(
        &schema,
        &state_path,
        ARN_B_UNRECOGNIZED,
        Some("TRUE "),
        0xA11B_1315,
    )?;
    let (tables, coverage) = unrecognized.project(Subject::Queues)?.into_parts();
    expect_projected_state(&tables, ARN_B_UNRECOGNIZED, &Scalar::Null, false)?;
    expect_by_state_rows(
        run_pack(&pack, Question::ByState, &tables, &coverage, None, None).await?,
        &[standard_row(ACCOUNT_A, EAST)],
    )?;

    let recovered = complete_detail_capture(
        &schema,
        &state_path,
        ARN_B_UNRECOGNIZED,
        Some("FALSE"),
        0xA11B_1316,
    )?;
    let (tables, coverage) = recovered.project(Subject::Queues)?.into_parts();
    expect_projected_state(&tables, ARN_B_UNRECOGNIZED, &text("standard"), true)?;
    expect_by_state_rows(
        run_pack(&pack, Question::ByState, &tables, &coverage, None, None).await?,
        &[standard_row(ACCOUNT_A, EAST), standard_row(ACCOUNT_B, WEST)],
    )?;
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    #[test]
    fn seeded_queue_permutations_and_identity_repeats_keep_all_five_answers(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Queues).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Queues).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let registry = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let direct = ailib13::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question).1;
                let before = run_pack(&direct, question, &baseline.0, &baseline.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&direct, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed = run_consumer(&registry, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
