use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib20,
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
    inventory::{
        AccountId, Column, Kind, KindSchema, Region, ResourceId, ResourceKey, ScalarType, SqlName,
    },
    record::{FieldId, KeyRef, Record, RecordBuilder, ValueRef},
};
use proptest::prelude::*;
use std::{error::Error, sync::Arc};
use tokio_util::sync::CancellationToken;

macro_rules! ensure {
    ($condition:expr $(,)?) => {
        if !$condition {
            return Err(std::io::Error::other(concat!(
                "assertion failed: ",
                stringify!($condition)
            ))
            .into());
        }
    };
}

macro_rules! ensure_eq {
    ($left:expr, $right:expr $(,)?) => {
        let left = $left;
        let right = $right;
        if left != right {
            return Err(std::io::Error::other(format!(
                "assertion failed: left == right\n  left: {left:#?}\n right: {right:#?}"
            ))
            .into());
        }
    };
}

#[path = "../test_support/inventory_questions.rs"]
mod inventory_questions;

use inventory_questions::{CapturedQuestionFixture, FixtureResult};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";
const EAST: &str = "us-east-1";
const WEST: &str = "us-west-2";
const KIND: &str = "AWS::CloudFormation::Stack";
const STACK_A1: &str = "arn:aws:cloudformation:us-east-1:111111111111:stack/stack-a1/1";
const STACK_A2: &str = "arn:aws:cloudformation:us-east-1:111111111111:stack/stack-a2/1";
const STACK_A3: &str = "arn:aws:cloudformation:us-west-2:111111111111:stack/stack-a3/1";
const STACK_B1: &str = "arn:aws:cloudformation:us-east-1:222222222222:stack/stack-b1/1";
const STACK_B2: &str = "arn:aws:cloudformation:us-west-2:222222222222:stack/stack-b2/1";
const STACK_STATUS_FIELD: u32 = 25_956;

/// Native kind schema for the catalog-backed CloudFormation `StackStatus` field.
///
/// The field id is resolved against the real captured catalog so a silent
/// renumbering cannot pass as a stack status projection.
fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(KindSchema::new(
        kind.clone(),
        SqlName::parse("stack")?,
        vec![Column::new(
            vec![FieldId::new(STACK_STATUS_FIELD)?],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Stacks.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog CloudFormation stack kind differs from the production subject kind",
        )
        .into());
    }
    let state_path = schema
        .columns()
        .iter()
        .find_map(|column| {
            let [field] = column.path() else {
                return None;
            };
            let is_native_state =
                catalog.catalog().field_name(*field).ok() == Some(ailib20::STATE_FIELD_NAME);
            (is_native_state && column.scalar() == ScalarType::Text).then_some(vec![*field])
        })
        .ok_or_else(|| {
            std::io::Error::other("catalog has no direct text CloudFormation StackStatus field")
        })?;
    Ok((schema, state_path))
}

fn stack_record(status: Option<&str>, status_path: &[FieldId]) -> TestResult<Record> {
    let status_field = status_path
        .first()
        .ok_or_else(|| std::io::Error::other("StackStatus path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 8, 2)?;
    builder.begin_map(None)?;
    if let Some(status) = status {
        builder.scalar(Some(KeyRef::Field(*status_field)), ValueRef::Text(status))?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    id: &str,
    status: Option<&str>,
    kind: &Kind,
    status_path: &[FieldId],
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
        stack_record(status, status_path)?,
        detail,
    ))
}

/// Two-account captured fixture with independent stack semantics:
/// a complete CREATE_COMPLETE stack, a truncated stack with an observed
/// status, a complete stack whose observed status is absent (a NULL state
/// group per the documented observation contract), a status the client has
/// never modeled, and a complete DELETE_COMPLETE stack.
fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, status_path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            STACK_A1,
            Some("CREATE_COMPLETE"),
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            STACK_A2,
            Some("UPDATE_COMPLETE"),
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_A,
            WEST,
            STACK_A3,
            None,
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            EAST,
            STACK_B1,
            Some("FUTURE_STATUS_9"),
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            STACK_B2,
            Some("DELETE_COMPLETE"),
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
    ];
    CapturedQuestionFixture::two_account(
        Subject::Stacks,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Stacks, status_path)],
        rows,
        0xA11B_2020,
    )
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

/// Independent expected answers, derived from the native fixture rows only.
fn expected(question: Question) -> Vec<EvalRow> {
    match question {
        Question::Identifiers => vec![
            row(vec![text(ACCOUNT_A), text(EAST), text(STACK_A1)]),
            row(vec![text(ACCOUNT_A), text(EAST), text(STACK_A2)]),
            row(vec![text(ACCOUNT_A), text(WEST), text(STACK_A3)]),
            row(vec![text(ACCOUNT_B), text(EAST), text(STACK_B1)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(STACK_B2)]),
        ],
        Question::CountByAccount => vec![
            row(vec![text(ACCOUNT_A), integer(3)]),
            row(vec![text(ACCOUNT_B), integer(2)]),
        ],
        Question::CountByRegion => vec![
            row(vec![text(EAST), integer(3)]),
            row(vec![text(WEST), integer(2)]),
        ],
        Question::ByState => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("CREATE_COMPLETE"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("UPDATE_COMPLETE"),
                integer(1),
            ]),
            // A complete stack whose observed status is absent yields an
            // observed NULL state group, not an excluded row.
            row(vec![text(ACCOUNT_A), text(WEST), Scalar::Null, integer(1)]),
            row(vec![
                text(ACCOUNT_B),
                text(EAST),
                text("FUTURE_STATUS_9"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("DELETE_COMPLETE"),
                integer(1),
            ]),
        ],
        Question::MissingDetails => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(STACK_A2),
                text("truncated"),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(EAST),
                text(STACK_B1),
                text("decode_failed"),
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
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            let actual_schema = columns
                .iter()
                .map(|column| (column.name.as_str(), column.scalar_type))
                .collect::<Vec<_>>();
            ensure_eq!(
                actual_schema,
                expected_schema(question)
                    .iter()
                    .map(|(name, scalar, _)| (*name, *scalar))
                    .collect::<Vec<_>>()
            );
            ensure_eq!(rows, expected_rows);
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
            Subject::Stacks,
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

fn expected_name(question: Question) -> &'static str {
    match question {
        Question::Identifiers => "identifiers",
        Question::CountByAccount => "count_by_account",
        Question::CountByRegion => "count_by_region",
        Question::ByState => "by_state",
        Question::MissingDetails => "missing_details",
    }
}

fn assert_registration(pack: &InventoryPack<'_>) -> TestResult {
    ensure_eq!(pack.subject(), Subject::Stacks);
    ensure_eq!(pack.definitions().len(), Question::ALL.len());
    ensure_eq!(ailib20::SUBJECT, Subject::Stacks);
    ensure_eq!(ailib20::QUESTIONS, Question::ALL);
    ensure_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib20.identifiers",
            "ailib20.count_by_account",
            "ailib20.count_by_region",
            "ailib20.by_state",
            "ailib20.missing_details",
        ]
    );
    ensure_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [201, 202, 203, 204, 205]
    );
    for (definition, question) in pack.definitions().iter().zip(Question::ALL) {
        ensure_eq!(
            definition
                .parameters()
                .iter()
                .map(|parameter| parameter.name.as_str())
                .collect::<Vec<_>>(),
            vec!["account_id", "region", "kind"]
        );
        ensure!(
            definition
                .parameters()
                .iter()
                .all(|parameter| parameter.value_type
                    == inventory_assessment::query::q07::NamedParameterType::Text)
        );
        ensure!(
            definition
                .required_relations()
                .iter()
                .any(|relation| relation.as_str() == library::INVENTORY_RELATION)
        );
        ensure!(definition.sql().contains("inventory_resources"));
        ensure!(definition.sql().contains("account_id = $1"));
        ensure!(definition.sql().contains("region = $2"));
        ensure!(definition.sql().contains("kind = $3"));
        if question == Question::ByState {
            ensure!(definition.sql().contains("state_observed = TRUE"));
        }
        if question == Question::MissingDetails {
            ensure!(definition.sql().contains("details_complete = FALSE"));
        }
        let documentation = pack.documentation(question);
        ensure_eq!(documentation.stable_name, expected_name(question));
        let documented_schema = documentation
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
        ensure_eq!(documented_schema, expected_schema(question));
        ensure!(documentation.input_units.contains("UTF-8"));
        ensure!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            // Semantic check: the documented eligibility distinguishes an
            // observed absent status (NULL group) from unavailable evidence
            // (excluded), instead of matching wording.
            ensure!(
                documentation
                    .eligibility
                    .contains("observed subject-specific state")
            );
            ensure!(
                documentation
                    .eligibility
                    .contains("unavailable values are excluded")
            );
            ensure!(documentation.eligibility.contains("NULL state group"));
        }
        let schema = documentation
            .result_schema
            .iter()
            .map(|column| {
                format!(
                    "{} {} {}",
                    column.name,
                    column.scalar_type.to_ascii_uppercase(),
                    if column.nullable { "NULL" } else { "NOT NULL" }
                )
            })
            .collect::<Vec<_>>()
            .join(", ");
        let example = definition
            .examples()
            .first()
            .ok_or_else(|| std::io::Error::other("stack query has no catalog example"))?;
        ensure!(
            example
                .description
                .contains("Native kind: aws::cloudformation::stack")
        );
        ensure!(
            example
                .description
                .contains(&format!("Input units: {}", documentation.input_units))
        );
        ensure!(
            example
                .description
                .contains(&format!("Eligibility: {}", documentation.eligibility))
        );
        ensure!(
            example
                .description
                .contains(&format!("SQL result schema: {schema}."))
        );
    }
    Ok(())
}

fn assert_state_projection(tables: &SnapshotTables) -> TestResult {
    let relation = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("stack projection has no inventory relation"))?;
    ensure_eq!(relation.rows().len(), 5);
    let absent_status = relation
        .rows()
        .iter()
        .find(|row| row.get(3) == Some(&text(STACK_A3)))
        .ok_or_else(|| {
            std::io::Error::other("complete stack with absent status is absent from the projection")
        })?;
    ensure_eq!(absent_status.get(4), Some(&Scalar::Null));
    ensure_eq!(absent_status.get(5), Some(&Scalar::Boolean(true)));
    ensure_eq!(absent_status.get(6), Some(&Scalar::Boolean(true)));
    ensure_eq!(absent_status.get(7), Some(&Scalar::Null));
    Ok(())
}

#[tokio::test]
async fn all_five_stack_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Stacks)?.into_parts();
    let direct = ailib20::new(&schema)?;
    let registered = ailib20::register(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::Stacks)
        .ok_or_else(|| std::io::Error::other("stack pack not registered"))?;
    assert_state_projection(&tables)?;
    assert_registration(&direct)?;
    assert_registration(consumer)?;
    ensure_eq!(registered.definitions().len(), Question::ALL.len());
    for question in Question::ALL {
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

#[tokio::test]
async fn missing_stack_scope_is_unknown_then_recovers_without_cross_account_matches() -> TestResult
{
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib20::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Stacks)?.into_parts();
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
        vec![row(vec![text(ACCOUNT_A), integer(3)])],
    )?;

    let adverse = fixture
        .without_coverage(ACCOUNT_A)?
        .project(Subject::Stacks)?
        .into_parts();
    for question in Question::ALL {
        ensure!(matches!(
            run_consumer(&library, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        ensure!(matches!(
            run_pack(&direct, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    ensure!(matches!(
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
    ensure!(matches!(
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
        vec![row(vec![text(ACCOUNT_B), integer(2)])],
    )?;
    assert_rows(
        run_consumer(
            &library,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_B),
            Some(EAST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![text(ACCOUNT_B), text(EAST), text(STACK_B1)])],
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
        vec![row(vec![text(ACCOUNT_B), text(WEST), text(STACK_B2)])],
    )?;

    let recovered = fixture.recovered().project(Subject::Stacks)?.into_parts();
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
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_2020),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_stack_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let base = fixture.project(Subject::Stacks).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Stacks).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let direct = ailib20::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let library = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question);
                let before = run_pack(&direct, question, &base.0, &base.1, None, None).await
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

#[tokio::test]
async fn complete_stack_without_status_yields_null_state_group() -> TestResult {
    let (native, status_path) = native_schema()?;
    let kind = native.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            STACK_A1,
            Some("CREATE_COMPLETE"),
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            WEST,
            STACK_A3,
            None,
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            EAST,
            STACK_B1,
            Some("UPDATE_ROLLBACK_COMPLETE"),
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
    ];
    let fixture = CapturedQuestionFixture::two_account(
        Subject::Stacks,
        vec![Arc::clone(&native)],
        vec![SubjectFieldPath::new(Subject::Stacks, status_path)],
        rows,
        0xA11B_2021,
    )?;
    let (tables, coverage) = fixture.project(Subject::Stacks)?.into_parts();
    let schema = snapshot_schema()?;
    let direct = ailib20::new(&schema)?;
    assert_rows(
        run_pack(&direct, Question::ByState, &tables, &coverage, None, None).await?,
        Question::ByState,
        vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("CREATE_COMPLETE"),
                integer(1),
            ]),
            row(vec![text(ACCOUNT_A), text(WEST), Scalar::Null, integer(1)]),
            row(vec![
                text(ACCOUNT_B),
                text(EAST),
                text("UPDATE_ROLLBACK_COMPLETE"),
                integer(1),
            ]),
        ],
    )
}
