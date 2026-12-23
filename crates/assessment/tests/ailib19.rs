use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib19,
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
        AccountId, Kind, KindSchema, Region, ResourceId, ResourceKey, ScalarType, SqlName,
    },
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
const KIND: &str = "AWS::EC2::VPCEndpoint";
const ENDPOINT_A1: &str = "vpce-0123456789abcdef0";
const ENDPOINT_A2: &str = "vpce-0123456789abcdef1";
const ENDPOINT_A3: &str = "vpce-0123456789abcdef2";
const ENDPOINT_B1: &str = "vpce-0fedcba9876543210";
const ENDPOINT_B2: &str = "vpce-0fedcba9876543211";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("endpoint")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(26_130)?],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Endpoints.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog VPC endpoint kind differs from the production subject kind",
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
                catalog.catalog().field_name(*field).ok() == Some(ailib19::STATE_FIELD_NAME);
            (is_native_state && column.scalar() == ScalarType::Text).then_some(vec![*field])
        })
        .ok_or_else(|| {
            std::io::Error::other("catalog has no direct text VPC endpoint State field")
        })?;
    Ok((schema, state_path))
}

fn endpoint_record(state: Option<&str>, state_path: &[FieldId]) -> TestResult<Record> {
    let state_field = state_path
        .first()
        .ok_or_else(|| std::io::Error::other("VPC endpoint State path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 8, 2)?;
    builder.begin_map(None)?;
    if let Some(state) = state {
        builder.scalar(Some(KeyRef::Field(*state_field)), ValueRef::Text(state))?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    id: &str,
    state: Option<&str>,
    kind: &Kind,
    state_path: &[FieldId],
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
        endpoint_record(state, state_path)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, state_path) = native_schema()?;
    let kind = schema.kind();
    let subnet_kind = Kind::parse("AWS::EC2::Subnet")?;
    let subnet_schema = Arc::new(KindSchema::new(
        subnet_kind.clone(),
        SqlName::parse("subnet")?,
        vec![],
    )?);
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            ENDPOINT_A1,
            Some("available"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ENDPOINT_A2,
            Some("pending"),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ENDPOINT_A3,
            None,
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
        resource(
            ACCOUNT_B,
            EAST,
            ENDPOINT_B1,
            Some("available"),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ENDPOINT_B2,
            Some("rejected"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "subnet-001",
            Some("available"),
            &subnet_kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
    ];
    assert!(
        CapturedQuestionFixture::two_account(
            Subject::Endpoints,
            vec![schema.clone(), subnet_schema.clone()],
            vec![SubjectFieldPath::new(
                Subject::Endpoints,
                state_path.clone()
            )],
            rows.clone(),
            0xA11B_1919,
        )
        .is_err()
    );
    Ok(CapturedQuestionFixture::two_account_with_mixed_kinds(
        Subject::Endpoints,
        vec![schema, subnet_schema],
        vec![SubjectFieldPath::new(Subject::Endpoints, state_path)],
        rows,
        0xA11B_1919,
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
            row(vec![text(ACCOUNT_A), text(EAST), text(ENDPOINT_A1)]),
            row(vec![text(ACCOUNT_A), text(EAST), text(ENDPOINT_A2)]),
            row(vec![text(ACCOUNT_A), text(EAST), text(ENDPOINT_A3)]),
            row(vec![text(ACCOUNT_B), text(EAST), text(ENDPOINT_B1)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ENDPOINT_B2)]),
        ],
        Question::CountByAccount => vec![
            row(vec![text(ACCOUNT_A), integer(3)]),
            row(vec![text(ACCOUNT_B), integer(2)]),
        ],
        Question::CountByRegion => vec![
            row(vec![text(EAST), integer(4)]),
            row(vec![text(WEST), integer(1)]),
        ],
        Question::ByState => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("available"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("pending"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(EAST),
                text("available"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("rejected"),
                integer(1),
            ]),
        ],
        Question::MissingDetails => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(ENDPOINT_A2),
                text("truncated"),
            ]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(ENDPOINT_A3),
                text("not_captured"),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(EAST),
                text(ENDPOINT_B1),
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
            assert_eq!(
                actual_schema,
                expected_schema(question)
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
            Subject::Endpoints,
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
    assert_eq!(pack.subject(), Subject::Endpoints);
    assert_eq!(pack.definitions().len(), Question::ALL.len());
    assert_eq!(ailib19::SUBJECT, Subject::Endpoints);
    assert_eq!(ailib19::QUESTIONS, Question::ALL);
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib19.identifiers",
            "ailib19.count_by_account",
            "ailib19.count_by_region",
            "ailib19.by_state",
            "ailib19.missing_details",
        ]
    );
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [191, 192, 193, 194, 195]
    );
    for (definition, question) in pack.definitions().iter().zip(Question::ALL) {
        assert_eq!(
            definition
                .parameters()
                .iter()
                .map(|parameter| parameter.name.as_str())
                .collect::<Vec<_>>(),
            vec!["account_id", "region", "kind"]
        );
        assert!(
            definition
                .parameters()
                .iter()
                .all(|parameter| parameter.value_type
                    == inventory_assessment::query::q07::NamedParameterType::Text)
        );
        assert!(
            definition
                .required_relations()
                .iter()
                .any(|relation| relation.as_str() == library::INVENTORY_RELATION)
        );
        assert!(definition.sql().contains("inventory_resources"));
        assert!(definition.sql().contains("account_id = $1"));
        assert!(definition.sql().contains("region = $2"));
        assert!(definition.sql().contains("kind = $3"));
        if question == Question::ByState {
            assert!(definition.sql().contains("state_observed = TRUE"));
        }
        let documentation = pack.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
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
        assert_eq!(documented_schema, expected_schema(question));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("State"));
            assert!(documentation.eligibility.contains("absent or unavailable"));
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
            .ok_or_else(|| std::io::Error::other("endpoint query has no catalog example"))?;
        assert!(
            example
                .description
                .contains("Native kind: aws::ec2::vpc_endpoint")
        );
        assert!(
            example
                .description
                .contains(&format!("Input units: {}", documentation.input_units))
        );
        assert!(
            example
                .description
                .contains(&format!("Eligibility: {}", documentation.eligibility))
        );
        assert!(
            example
                .description
                .contains(&format!("SQL result schema: {schema}."))
        );
    }
    Ok(())
}

fn assert_mixed_kind_projection(tables: &SnapshotTables) -> TestResult {
    let relation = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("endpoint projection has no inventory relation"))?;
    assert_eq!(relation.rows().len(), 5);
    assert!(
        relation.rows().iter().all(|row| {
            row.get(2) == Some(&text(KIND)) && row.get(3) != Some(&text("subnet-001"))
        })
    );
    Ok(())
}

fn assert_state_projection(tables: &SnapshotTables) -> TestResult {
    let relation = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("endpoint projection has no inventory relation"))?;
    assert_eq!(relation.rows().len(), 5);
    let missing_state = relation
        .rows()
        .iter()
        .find(|row| row.get(3) == Some(&text(ENDPOINT_A3)))
        .ok_or_else(|| {
            std::io::Error::other("not-captured endpoint is absent from the native projection")
        })?;
    assert_eq!(missing_state.get(4), Some(&Scalar::Null));
    assert_eq!(missing_state.get(5), Some(&Scalar::Boolean(false)));
    Ok(())
}

#[tokio::test]
async fn all_five_endpoint_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Endpoints)?.into_parts();
    assert_mixed_kind_projection(&tables)?;
    let wrong_kind_scope = fixture.without_coverage_for_kind_at(ACCOUNT_A, EAST, "AWS::EC2::VPC");
    assert!(wrong_kind_scope.is_err());
    let direct = ailib19::new(&schema)?;
    let registered = ailib19::register(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::Endpoints)
        .ok_or_else(|| std::io::Error::other("endpoint pack not registered"))?;
    assert_state_projection(&tables)?;
    assert_registration(&direct)?;
    assert_registration(consumer)?;
    assert_eq!(registered.definitions().len(), Question::ALL.len());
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
async fn missing_endpoint_scope_is_unknown_then_recovers_without_cross_account_matches()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib19::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Endpoints)?.into_parts();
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
        .project(Subject::Endpoints)?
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

    let wrong_region_scope =
        fixture.without_coverage_for_kind_at(ACCOUNT_A, WEST, "AWS::EC2::Subnet");
    assert!(wrong_region_scope.is_err());
    let subnet_adverse =
        fixture.without_coverage_for_kind_at(ACCOUNT_A, EAST, "AWS::EC2::Subnet")?;
    assert!(subnet_adverse.capture().scopes().iter().any(|scope| {
        scope.account().as_str() == ACCOUNT_A
            && scope.region().as_str() == EAST
            && scope.kind().as_str() == "AWS::EC2::Subnet"
            && scope.coverage()
                == library::projection::CapturedCoverage::Unknown(
                    library::projection::CoverageFailure::MissingScope,
                )
    }));
    let subnet_adverse = subnet_adverse.project(Subject::Endpoints)?.into_parts();
    for question in Question::ALL {
        assert_rows(
            run_consumer(
                &library,
                question,
                &subnet_adverse.0,
                &subnet_adverse.1,
                None,
                None,
            )
            .await?,
            question,
            expected(question),
        )?;
    }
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
        vec![row(vec![text(ACCOUNT_B), text(EAST), text(ENDPOINT_B1)])],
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
        vec![row(vec![text(ACCOUNT_B), text(WEST), text(ENDPOINT_B2)])],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::Endpoints)?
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
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_1919),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_endpoint_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let base = fixture.project(Subject::Endpoints).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Endpoints).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let direct = ailib19::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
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
async fn complete_endpoint_without_state_is_excluded_from_state_groups() -> TestResult {
    let (native, state_path) = native_schema()?;
    let kind = native.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            ENDPOINT_A1,
            Some("available"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ENDPOINT_A2,
            None,
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            EAST,
            ENDPOINT_B1,
            Some("pending"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
    ];
    let fixture = CapturedQuestionFixture::two_account(
        Subject::Endpoints,
        vec![Arc::clone(&native)],
        vec![SubjectFieldPath::new(Subject::Endpoints, state_path)],
        rows,
        0xA11B_1920,
    )?;
    let (tables, coverage) = fixture.project(Subject::Endpoints)?.into_parts();
    let schema = snapshot_schema()?;
    let direct = ailib19::new(&schema)?;
    assert_rows(
        run_pack(&direct, Question::ByState, &tables, &coverage, None, None).await?,
        Question::ByState,
        vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("available"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(EAST),
                text("pending"),
                integer(1),
            ]),
        ],
    )
}
