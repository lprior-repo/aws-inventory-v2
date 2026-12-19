use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib16,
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
const KIND: &str = "AWS::Logs::LogGroup";
const LOG_API: &str = "/app/api";
const LOG_WORKER: &str = "/app/worker";
const LOG_AUDIT: &str = "/prod/audit";
const LOG_METRICS: &str = "/prod/metrics";
const LOG_UNKNOWN_CLASS: &str = "/prod/unknown-class";
const LOG_API_ID: &str = "lg-api";
const LOG_WORKER_ID: &str = "lg-worker";
const LOG_AUDIT_ID: &str = "lg-audit";
const LOG_METRICS_ID: &str = "lg-metrics";
const LOG_UNKNOWN_CLASS_ID: &str = "lg-unknown-class";

fn named_text_path(
    catalog: &RuntimeCatalog,
    schema: &KindSchema,
    name: &str,
) -> TestResult<Vec<FieldId>> {
    schema
        .columns()
        .iter()
        .find_map(|column| {
            let is_named_text = column.path().len() == 1
                && column
                    .path()
                    .first()
                    .and_then(|field| catalog.catalog().field_name(*field).ok())
                    == Some(name)
                && column.scalar() == ScalarType::Text;
            is_named_text.then(|| column.path().to_vec())
        })
        .ok_or_else(|| {
            std::io::Error::other(format!("catalog has no direct text {name} field")).into()
        })
}

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("log_group")?,
        vec![
            inventory_core::inventory::Column::new(vec![FieldId::new(17_136)?], ScalarType::Text)?,
            inventory_core::inventory::Column::new(vec![FieldId::new(40_163)?], ScalarType::Text)?,
        ],
    )?);
    if schema.kind().as_str() != Subject::LogGroups.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog log-group kind differs from the production subject kind",
        )
        .into());
    }
    let name_path = named_text_path(&catalog, &schema, "Name")?;
    let class_path = named_text_path(&catalog, &schema, ailib16::STATE_FIELD_NAME)?;
    Ok((schema, name_path, class_path))
}

fn log_group_record(
    name: &str,
    class: Option<&str>,
    name_path: &[FieldId],
    class_path: &[FieldId],
) -> TestResult<Record> {
    let name_field = name_path
        .first()
        .ok_or_else(|| std::io::Error::other("logGroupName path is empty"))?;
    let class_field = class_path
        .first()
        .ok_or_else(|| std::io::Error::other("logGroupClass path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 8, 2)?;
    builder.begin_map(None)?;
    builder.scalar(Some(KeyRef::Field(*name_field)), ValueRef::Text(name))?;
    if let Some(class) = class {
        builder.scalar(Some(KeyRef::Field(*class_field)), ValueRef::Text(class))?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    id: &str,
    name: &str,
    class: Option<&str>,
    kind: &Kind,
    name_path: &[FieldId],
    class_path: &[FieldId],
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: kind.clone(),
        id: ResourceId::parse(id)?,
    };
    Ok(CapturedResource::new(
        key,
        log_group_record(name, class, name_path, class_path)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, name_path, class_path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            LOG_API_ID,
            LOG_API,
            Some("STANDARD"),
            kind,
            &name_path,
            &class_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            LOG_WORKER_ID,
            LOG_WORKER,
            Some("INFREQUENT_ACCESS"),
            kind,
            &name_path,
            &class_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            LOG_AUDIT_ID,
            LOG_AUDIT,
            Some("DELIVERY"),
            kind,
            &name_path,
            &class_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            LOG_METRICS_ID,
            LOG_METRICS,
            Some("STANDARD"),
            kind,
            &name_path,
            &class_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            LOG_UNKNOWN_CLASS_ID,
            LOG_UNKNOWN_CLASS,
            None,
            kind,
            &name_path,
            &class_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::LogGroups,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::LogGroups, class_path)],
        rows,
        0xA11B_1601,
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

fn expected(question: Question) -> Vec<EvalRow> {
    match question {
        Question::Identifiers => vec![
            row(vec![text(ACCOUNT_A), text(EAST), text(LOG_API_ID)]),
            row(vec![text(ACCOUNT_A), text(EAST), text(LOG_WORKER_ID)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(LOG_AUDIT_ID)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(LOG_METRICS_ID)]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text(LOG_UNKNOWN_CLASS_ID),
            ]),
        ],
        Question::CountByAccount => vec![
            row(vec![text(ACCOUNT_A), integer(2)]),
            row(vec![text(ACCOUNT_B), integer(3)]),
        ],
        Question::CountByRegion => vec![
            row(vec![text(EAST), integer(2)]),
            row(vec![text(WEST), integer(3)]),
        ],
        Question::ByState => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("INFREQUENT_ACCESS"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("STANDARD"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("DELIVERY"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("STANDARD"),
                integer(1),
            ]),
        ],
        Question::MissingDetails => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(LOG_WORKER_ID),
                text("truncated"),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text(LOG_AUDIT_ID),
                text("decode_failed"),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text(LOG_UNKNOWN_CLASS_ID),
                text("not_captured"),
            ]),
        ],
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
            Subject::LogGroups,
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

fn assert_registration(direct: &InventoryPack<'_>, schema: &SnapshotSchema) -> TestResult {
    assert_eq!(direct.subject(), Subject::LogGroups);
    assert_eq!(direct.definitions().len(), 5);
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib16.identifiers",
            "ailib16.count_by_account",
            "ailib16.count_by_region",
            "ailib16.by_state",
            "ailib16.missing_details",
        ]
    );
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [161, 162, 163, 164, 165]
    );
    assert_eq!(ailib16::SUBJECT, Subject::LogGroups);
    assert_eq!(ailib16::QUESTIONS, Question::ALL);
    assert_eq!(ailib16::STATE_FIELD_NAME, "logGroupClass");
    for definition in direct.definitions() {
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
        assert_eq!(definition.examples().len(), 1);
        let example = definition
            .examples()
            .first()
            .ok_or_else(|| std::io::Error::other("log-group query has no catalog example"))?;
        assert!(
            example
                .description
                .contains(Subject::LogGroups.native_kind())
        );
        assert!(example.description.contains("account_id: UTF-8"));
        assert!(example.description.contains("Eligibility:"));
        assert!(example.description.contains("SQL result schema:"));
        if definition.name() == "ailib16.by_state" {
            assert!(example.description.contains("logGroupClass"));
            assert!(
                example
                    .description
                    .to_ascii_lowercase()
                    .contains("storage class")
            );
            assert!(
                example
                    .description
                    .to_ascii_lowercase()
                    .contains("not lifecycle")
            );
            assert!(
                example
                    .description
                    .contains("absent or unavailable values are excluded")
            );
        }
    }
    let state = direct
        .definitions()
        .iter()
        .find(|definition| definition.name() == "ailib16.by_state")
        .ok_or_else(|| std::io::Error::other("log-group ByState query is not registered"))?;
    assert!(state.sql().contains("state_observed = TRUE"));
    let registered = ailib16::register(schema)?;
    assert_eq!(registered.definitions().len(), Question::ALL.len());
    Ok(())
}

#[tokio::test]
async fn all_five_log_group_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    assert_eq!(fixture.capture().resources().len(), 5);
    let (tables, coverage) = fixture.project(Subject::LogGroups)?.into_parts();
    let direct = ailib16::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    assert!(library.pack(Subject::LogGroups).is_some());
    assert_registration(&direct, &schema)?;

    let projected = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| {
            std::io::Error::other("log-group projection has no inventory resource relation")
        })?;
    let unknown_class = projected
        .rows()
        .iter()
        .find(|projected_row| projected_row.get(3) == Some(&text(LOG_UNKNOWN_CLASS_ID)))
        .ok_or_else(|| {
            std::io::Error::other("fixture's missing-class log group was not projected")
        })?;
    assert_eq!(unknown_class.get(4), Some(&Scalar::Null));
    assert_eq!(unknown_class.get(5), Some(&Scalar::Boolean(false)));
    assert_eq!(unknown_class.get(6), Some(&Scalar::Boolean(false)));

    for question in Question::ALL {
        let documentation = direct.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("logGroupClass"));
            assert!(
                documentation
                    .eligibility
                    .to_ascii_lowercase()
                    .contains("storage class")
            );
            assert!(documentation.eligibility.contains("not lifecycle"));
            assert!(
                documentation
                    .eligibility
                    .contains("absent or unavailable values are excluded")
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
        let rows = expected(question);
        assert_rows(
            run_pack(&direct, question, &tables, &coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_consumer(&library, question, &tables, &coverage, None, None).await?,
            question,
            rows,
        )?;
    }
    Ok(())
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

#[tokio::test]
async fn missing_log_group_scope_is_unknown_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib16::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::LogGroups)?.into_parts();

    assert_rows(
        run_consumer(
            &library,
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
        .project(Subject::LogGroups)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(&library, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(&direct, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_consumer(
            &library,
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
            &library,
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
            &library,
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
            &library,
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
            &library,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![
            row(vec![text(ACCOUNT_B), text(WEST), text(LOG_AUDIT_ID)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(LOG_METRICS_ID)]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text(LOG_UNKNOWN_CLASS_ID),
            ]),
        ],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::LogGroups)?
        .into_parts();
    for question in Question::ALL {
        let rows = expected(question);
        assert_rows(
            run_consumer(&library, question, &recovered.0, &recovered.1, None, None).await?,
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

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_1601),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_log_group_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::LogGroups).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::LogGroups).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let library = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let direct = ailib16::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question);
                let before = run_pack(&direct, question, &baseline.0, &baseline.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&direct, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed = run_consumer(&library, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
