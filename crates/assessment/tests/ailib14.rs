use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib14,
        projection::{
            CapturedDetail, CapturedInventory, CapturedProjection, CapturedResource,
            DetailMissingReason, ProjectionError, Subject, SubjectFieldPath,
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
const KIND: &str = "AWS::SNS::Topic";
const ARN_A_STANDARD: &str = "arn:aws:sns:us-east-1:111111111111:orders";
const ARN_A_FIFO: &str = "arn:aws:sns:us-east-1:111111111111:events.fifo";
const ARN_B_FIFO: &str = "arn:aws:sns:us-west-2:222222222222:orders.fifo";
const ARN_B_UNOBSERVED: &str = "arn:aws:sns:us-west-2:222222222222:audit";
const ARN_B_UNKNOWN: &str = "arn:aws:sns:us-west-2:222222222222:pending";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("topic")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(2_003)?],
            ScalarType::Blob,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Topics.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog SNS topic kind differs from the production subject kind",
        )
        .into());
    }
    let attributes = FieldId::new(2_003)?;
    if catalog.catalog().field_name(attributes)? != "Attributes"
        || !schema.columns().iter().any(|column| {
            column.path().len() == 1
                && column.path().first() == Some(&attributes)
                && column.scalar() == ScalarType::Blob
        })
    {
        return Err(std::io::Error::other(
            "catalog has no map-valued Attributes path for SNS topics",
        )
        .into());
    }
    let attributes_path = vec![attributes];
    Ok((schema, attributes_path))
}

fn topic_record(fifo_topic: Option<&str>, attributes_path: &[FieldId]) -> TestResult<Record> {
    let [attributes_field] = attributes_path else {
        return Err(std::io::Error::other("SNS Attributes map path is malformed").into());
    };
    let mut builder = RecordBuilder::new(1024, 12, 4)?;
    builder.begin_map(None)?;
    builder.begin_map(Some(KeyRef::Field(*attributes_field)))?;
    if let Some(value) = fifo_topic {
        builder.scalar(Some(KeyRef::Name("FifoTopic")), ValueRef::Text(value))?;
    }
    builder.end()?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    arn: &str,
    fifo_topic: Option<&str>,
    kind: &Kind,
    attributes_path: &[FieldId],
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
        topic_record(fifo_topic, attributes_path)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, attributes_path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_STANDARD,
            Some("FALSE"),
            kind,
            &attributes_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_FIFO,
            Some("true"),
            kind,
            &attributes_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_FIFO,
            Some("true"),
            kind,
            &attributes_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_UNOBSERVED,
            None,
            kind,
            &attributes_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_UNKNOWN,
            Some("unknown"),
            kind,
            &attributes_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Topics,
        vec![schema],
        vec![SubjectFieldPath::topic_fifo_attribute(attributes_path)],
        rows,
        0xA11B_1414,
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
            row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_FIFO)]),
            row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_STANDARD)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_UNOBSERVED)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_FIFO)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_UNKNOWN)]),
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
            row(vec![text(ACCOUNT_A), text(EAST), text("fifo"), integer(1)]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("standard"),
                integer(1),
            ]),
            row(vec![text(ACCOUNT_B), text(WEST), text("fifo"), integer(1)]),
        ],
        Question::MissingDetails => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(ARN_A_FIFO),
                text("truncated"),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text(ARN_B_UNOBSERVED),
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
                text(ARN_B_UNKNOWN),
                text("truncated"),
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
                    .map(|column| (column.name.as_str(), column.scalar_type, column.nullable))
                    .collect::<Vec<_>>(),
                expected_columns
                    .iter()
                    .map(|(name, scalar, nullable)| (*name, *scalar, *nullable))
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

fn require_coverage_incomplete(outcome: Result<QueryOutcome, LibraryRunError>) -> TestResult {
    match outcome {
        Err(LibraryRunError::CoverageIncomplete) => Ok(()),
        other => Err(std::io::Error::other(format!(
            "expected incomplete topic coverage, received {other:?}"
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
            Subject::Topics,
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

fn assert_registration(pack: &InventoryPack<'_>, schema: &SnapshotSchema) -> TestResult {
    assert_eq!(pack.subject(), Subject::Topics);
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib14.identifiers",
            "ailib14.count_by_account",
            "ailib14.count_by_region",
            "ailib14.by_state",
            "ailib14.missing_details",
        ]
    );
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [141, 142, 143, 144, 145]
    );
    for definition in pack.definitions() {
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
        let example = definition
            .examples()
            .first()
            .ok_or_else(|| std::io::Error::other("topic query has no catalog example"))?;
        assert!(example.description.contains(Subject::Topics.native_kind()));
        assert!(example.description.contains("account_id: UTF-8"));
        assert!(example.description.contains("Eligibility:"));
        assert!(example.description.contains("SQL result schema:"));
        if definition.name() == "ailib14.by_state" {
            for requirement in [
                "Attributes.FifoTopic",
                "`true` = fifo",
                "`false` = standard",
                "not lifecycle state",
                "unavailable values are excluded",
            ] {
                assert!(example.description.contains(requirement));
            }
        }
    }
    assert_eq!(ailib14::SUBJECT, Subject::Topics);
    assert_eq!(ailib14::QUESTIONS, Question::ALL);
    assert_eq!(
        ailib14::register(schema)?.definitions().len(),
        Question::ALL.len()
    );
    for question in Question::ALL {
        let documentation = pack.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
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
    }
    Ok(())
}

#[tokio::test]
async fn all_five_topic_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    assert_topic_state_projection(&fixture)?;
    let (tables, coverage) = fixture.project(Subject::Topics)?.into_parts();
    let direct = ailib14::new(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    let consumer = registry
        .pack(Subject::Topics)
        .ok_or_else(|| std::io::Error::other("topic pack not registered"))?;
    assert_registration(&direct, &schema)?;
    assert_registration(consumer, &schema)?;

    for question in Question::ALL {
        let rows = expected(question);
        assert_rows(
            run_pack(&direct, question, &tables, &coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_consumer(&registry, question, &tables, &coverage, None, None).await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

fn assert_topic_state_projection(fixture: &CapturedQuestionFixture) -> TestResult {
    let projected = fixture.project(Subject::Topics)?;
    let table = projected
        .tables()
        .tables()
        .first()
        .ok_or_else(|| std::io::Error::other("topic projection has no inventory table"))?;
    let rows = table.rows();
    assert_eq!(rows.len(), 5);
    for row in rows {
        let [_, _, _, resource_id, state, observed, _, _] = row.as_slice() else {
            return Err(std::io::Error::other(
                "topic projected row has an invalid inventory schema",
            )
            .into());
        };
        let expected_state = match resource_id {
            Scalar::Text(id) if id.as_ref() == ARN_A_STANDARD => Some("standard"),
            Scalar::Text(id) if id.as_ref() == ARN_A_FIFO || id.as_ref() == ARN_B_FIFO => {
                Some("fifo")
            }
            Scalar::Text(id) if id.as_ref() == ARN_B_UNOBSERVED || id.as_ref() == ARN_B_UNKNOWN => {
                None
            }
            _ => {
                return Err(std::io::Error::other(
                    "topic projection contains an unexpected resource identity",
                )
                .into());
            }
        };
        let valid_state = match expected_state {
            Some(expected) => {
                *state == Scalar::Text(expected.into()) && *observed == Scalar::Boolean(true)
            }
            None => *state == Scalar::Null && *observed == Scalar::Boolean(false),
        };
        if !valid_state {
            return Err(std::io::Error::other(
                "topic FIFO state projection differs from catalog field evidence",
            )
            .into());
        }
    }
    Ok(())
}

fn capture_with_topic_label(
    fixture: &CapturedQuestionFixture,
    target_id: &str,
    label: &str,
    keep_original: bool,
    attributes_path: &[FieldId],
) -> TestResult<CapturedInventory> {
    let source = fixture.capture();
    let original = source
        .resources()
        .iter()
        .find(|resource| resource.key().id.as_str() == target_id)
        .ok_or_else(|| std::io::Error::other("topic fixture identity is absent"))?;
    let replacement = CapturedResource::new(
        original.key().clone(),
        topic_record(Some(label), attributes_path)?,
        original.detail(),
    );
    let mut resources = source
        .resources()
        .iter()
        .filter(|resource| keep_original || resource.key().id.as_str() != target_id)
        .cloned()
        .collect::<Vec<_>>();
    resources.push(replacement);
    Ok(CapturedInventory::new(
        source.contract().clone(),
        source.schemas().to_vec(),
        source.subject_fields().to_vec(),
        source.scopes().to_vec(),
        resources,
    )?)
}

#[tokio::test]
async fn invalid_topic_fifo_label_is_not_observed_or_grouped() -> TestResult {
    let fixture = fixture()?;
    let (_, attributes_path) = native_schema()?;
    let capture = capture_with_topic_label(
        &fixture,
        ARN_A_STANDARD,
        "not-a-boolean",
        false,
        &attributes_path,
    )?;
    let (tables, coverage) = CapturedProjection::project(&capture, Subject::Topics)?.into_parts();
    let table = tables
        .tables()
        .first()
        .ok_or_else(|| std::io::Error::other("topic projection has no inventory table"))?;
    let projected = table
        .rows()
        .iter()
        .find(|row| matches!(row.get(3), Some(Scalar::Text(id)) if id.as_ref() == ARN_A_STANDARD))
        .ok_or_else(|| std::io::Error::other("invalid-label topic was not projected"))?;
    if projected.get(4) != Some(&Scalar::Null) {
        return Err(std::io::Error::other("invalid label produced a non-null state").into());
    }
    if projected.get(5) != Some(&Scalar::Boolean(false)) {
        return Err(std::io::Error::other("invalid label was observed as valid").into());
    }
    let topics = table
        .rows()
        .iter()
        .filter(|row| row.get(2) == Some(&text(KIND)))
        .count();
    if topics != 5 {
        return Err(std::io::Error::other("invalid label changed topic cardinality").into());
    }

    let schema = snapshot_schema()?;
    let registry = InventoryLibrary::new(&schema)?;
    assert_rows(
        run_consumer(&registry, Question::ByState, &tables, &coverage, None, None).await?,
        Question::ByState,
        vec![
            row(vec![text(ACCOUNT_A), text(EAST), text("fifo"), integer(1)]),
            row(vec![text(ACCOUNT_B), text(WEST), text("fifo"), integer(1)]),
        ],
    )?;
    Ok(())
}

#[test]
fn conflicting_repeat_of_topic_identity_is_rejected_by_projection() -> TestResult {
    let fixture = fixture()?;
    let (_, attributes_path) = native_schema()?;
    let capture =
        capture_with_topic_label(&fixture, ARN_A_STANDARD, "true", true, &attributes_path)?;
    if !matches!(
        CapturedProjection::project(&capture, Subject::Topics),
        Err(ProjectionError::ConflictingIdentity)
    ) {
        return Err(std::io::Error::other("conflicting topic identity was accepted").into());
    }
    Ok(())
}

#[tokio::test]
async fn missing_topic_scope_is_unknown_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib14::new(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Topics)?.into_parts();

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
        .project(Subject::Topics)?
        .into_parts();
    require_coverage_incomplete(
        run_consumer(
            &registry,
            Question::CountByAccount,
            &adverse.0,
            &adverse.1,
            None,
            None,
        )
        .await,
    )?;
    let region_adverse = fixture
        .without_coverage_at(ACCOUNT_B, WEST)?
        .project(Subject::Topics)?
        .into_parts();
    require_coverage_incomplete(
        run_consumer(
            &registry,
            Question::Identifiers,
            &region_adverse.0,
            &region_adverse.1,
            None,
            None,
        )
        .await,
    )?;
    for question in Question::ALL {
        require_coverage_incomplete(
            run_consumer(&registry, question, &adverse.0, &adverse.1, None, None).await,
        )?;
        require_coverage_incomplete(
            run_pack(&direct, question, &adverse.0, &adverse.1, None, None).await,
        )?;
    }
    require_coverage_incomplete(
        run_consumer(
            &registry,
            Question::CountByAccount,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_A),
            None,
        )
        .await,
    )?;
    require_coverage_incomplete(
        run_consumer(
            &registry,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_A),
            Some(WEST),
        )
        .await,
    )?;
    require_coverage_incomplete(
        run_consumer(
            &registry,
            Question::Identifiers,
            &baseline.0,
            &baseline.1,
            Some(ACCOUNT_A),
            Some(WEST),
        )
        .await,
    )?;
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
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_UNOBSERVED)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_FIFO)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_UNKNOWN)]),
        ],
    )?;

    let recovered = fixture.recovered().project(Subject::Topics)?.into_parts();
    for question in Question::ALL {
        let rows = expected(question);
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

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    #[test]
    fn seeded_topic_permutations_and_identity_repeats_keep_all_five_answers(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Topics).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Topics).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let registry = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let direct = ailib14::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question);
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
