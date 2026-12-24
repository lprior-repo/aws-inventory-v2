use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib07,
        projection::{
            CapturedDetail, CapturedResource, DetailMissingReason, Subject, SubjectFieldPath,
        },
    },
    q03::{
        EvalRow, QueryBudget, QueryOutcome, Scalar, ScalarType as Q03ScalarType, SnapshotSchema,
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
const KIND: &str = "AWS::EC2::NatGateway";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("nat_gateway")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(26_130)?],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::NatGateways.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog NAT kind does not match the production native kind",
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
            let is_native_state = catalog.catalog().field_name(*field).ok() == Some("State");
            (column.scalar() == ScalarType::Text && is_native_state).then_some(vec![*field])
        })
        .ok_or_else(|| {
            std::io::Error::other("catalog has no text State field for native EC2 NAT gateways")
        })?;
    Ok((schema, state_path))
}

fn nat_gateway_record(state: Option<&str>, state_path: &[FieldId]) -> TestResult<Record> {
    let state_field = state_path
        .first()
        .ok_or_else(|| std::io::Error::other("NAT gateway State path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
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
        nat_gateway_record(state, state_path)?,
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
            "nat-0123456789abcdef0",
            Some("available"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "nat-0123456789abcdef1",
            Some("pending"),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            EAST,
            "nat-0fedcba9876543210",
            Some("available"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "nat-0fedcba9876543211",
            None,
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::NatGateways,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::NatGateways, state_path)],
        rows,
        0xA11B_0701,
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
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("nat-0123456789abcdef0"),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("nat-0123456789abcdef1"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(EAST),
                    text("nat-0fedcba9876543210"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("nat-0fedcba9876543211"),
                ]),
            ],
        ),
        Question::CountByAccount => (
            vec!["account_id", "resource_count"],
            vec![
                row(vec![text(ACCOUNT_A), integer(2)]),
                row(vec![text(ACCOUNT_B), integer(2)]),
            ],
        ),
        Question::CountByRegion => (
            vec!["region", "resource_count"],
            vec![
                row(vec![text(EAST), integer(3)]),
                row(vec![text(WEST), integer(1)]),
            ],
        ),
        Question::ByState => (
            vec!["account_id", "region", "state", "resource_count"],
            vec![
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
                    text("nat-0123456789abcdef1"),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("nat-0fedcba9876543211"),
                    text("decode_failed"),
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
    projection: &library::projection::BoundProjection,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, LibraryRunError> {
    pack.run(
        question,
        projection,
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
    projection: &library::projection::BoundProjection,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, LibraryRunError> {
    consumer
        .run(
            Subject::NatGateways,
            question,
            projection,
            account,
            region,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await
}

#[tokio::test]
async fn all_five_nat_gateway_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let projection = fixture.project(Subject::NatGateways)?.into_parts();
    let inventory = projection
        .tables()
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("NAT gateway projection has no inventory relation"))?;
    assert!(
        inventory
            .rows()
            .iter()
            .all(
                |row| row.get(4).zip(row.get(5)).is_some_and(|(state, observed)| {
                    matches!(
                        (state, observed),
                        (Scalar::Text(_), Scalar::Boolean(true))
                            | (Scalar::Null, Scalar::Boolean(false))
                    )
                })
            )
    );
    assert!(inventory.rows().iter().any(|row| {
        row.get(3)
            .is_some_and(|id| *id == text("nat-0fedcba9876543211"))
            && row.get(4).is_some_and(|state| *state == Scalar::Null)
            && row
                .get(5)
                .is_some_and(|observed| *observed == Scalar::Boolean(false))
    }));
    let direct = ailib07::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::NatGateways)
        .ok_or_else(|| std::io::Error::other("NAT gateway pack not registered"))?;

    assert_eq!(direct.subject(), Subject::NatGateways);
    assert_eq!(direct.definitions().len(), 5);
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib07.identifiers",
            "ailib07.count_by_account",
            "ailib07.count_by_region",
            "ailib07.by_state",
            "ailib07.missing_details",
        ]
    );
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [71, 72, 73, 74, 75]
    );
    assert_eq!(ailib07::SUBJECT, Subject::NatGateways);
    assert_eq!(ailib07::QUESTIONS, Question::ALL);
    let registered = ailib07::register(&schema)?;
    assert_eq!(registered.definitions().len(), Question::ALL.len());

    let by_state = direct
        .definitions()
        .iter()
        .find(|definition| definition.name() == "ailib07.by_state")
        .ok_or_else(|| std::io::Error::other("NAT gateway state query is not registered"))?;
    assert!(by_state.sql().contains("state_observed = TRUE"));
    for definition in direct.definitions() {
        assert_eq!(definition.parameters().len(), 3);
        assert!(
            definition
                .parameters()
                .iter()
                .all(|parameter| parameter.value_type
                    == inventory_assessment::query::q07::NamedParameterType::Text)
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
            .ok_or_else(|| std::io::Error::other("NAT gateway query has no catalog example"))?;
        assert!(
            example
                .description
                .contains(Subject::NatGateways.native_kind())
        );
        assert!(example.description.contains("account_id: UTF-8"));
        assert!(example.description.contains("Eligibility:"));
        assert!(example.description.contains("SQL result schema:"));
    }
    for question in Question::ALL {
        let documentation = direct.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            assert!(
                documentation
                    .eligibility
                    .contains("catalog-validated State field")
            );
            assert!(
                documentation
                    .eligibility
                    .contains("unavailable state evidence is excluded")
            );
            assert!(
                documentation
                    .eligibility
                    .contains("observed NULL state group")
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
                        "boolean" => Q03ScalarType::Boolean,
                        "timestamp_millis" => Q03ScalarType::TimestampMillis,
                        _ => Q03ScalarType::Text,
                    },
                    column.nullable,
                )
            })
            .collect::<Vec<_>>();
        assert_eq!(result_schema, expected_schema(question));
        let rows = expected(question).1;
        assert_rows(
            run_pack(&direct, question, &projection, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_consumer(&library, question, &projection, None, None).await?,
            question,
            rows,
        )?;
    }
    assert!(matches!(
        run_consumer(
            &library,
            Question::Identifiers,
            &projection,
            Some(ACCOUNT_A),
            Some(WEST)
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    Ok(())
}

#[tokio::test]
async fn unknown_nat_gateway_scope_is_rejected_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib07::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::NatGateways)?.into_parts();

    assert_rows(
        run_consumer(
            &library,
            Question::CountByAccount,
            &baseline,
            Some(ACCOUNT_A),
            None,
        )
        .await?,
        Question::CountByAccount,
        vec![row(vec![text(ACCOUNT_A), integer(2)])],
    )?;

    let adverse = fixture
        .without_coverage(ACCOUNT_A)?
        .project(Subject::NatGateways)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(&library, question, &adverse, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(&direct, question, &adverse, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_consumer(
            &library,
            Question::CountByAccount,
            &adverse,
            Some(ACCOUNT_A),
            None
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert_rows(
        run_consumer(
            &library,
            Question::Identifiers,
            &adverse,
            Some(ACCOUNT_B),
            Some(EAST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![
            text(ACCOUNT_B),
            text(EAST),
            text("nat-0fedcba9876543210"),
        ])],
    )?;
    assert_rows(
        run_consumer(
            &library,
            Question::CountByAccount,
            &adverse,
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
            &adverse,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![
            text(ACCOUNT_B),
            text(WEST),
            text("nat-0fedcba9876543211"),
        ])],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::NatGateways)?
        .into_parts();
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_consumer(&library, question, &recovered, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(&direct, question, &recovered, None, None).await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_0701),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_nat_gateway_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let base = fixture.project(Subject::NatGateways).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::NatGateways).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let pack = ailib07::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let consumer = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question).1;
                let direct_before = run_pack(&pack, question, &base, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let direct_after = run_pack(&pack, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed_before = run_consumer(&consumer, question, &base, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed_after = run_consumer(&consumer, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(direct_before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(direct_after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed_before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed_after, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
