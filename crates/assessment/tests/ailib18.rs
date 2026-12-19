use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib18,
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
const KIND: &str = "AWS::ACM::Certificate";
const ARN_A_ISSUED: &str =
    "arn:aws:acm:us-east-1:111111111111:certificate/00000000-0000-0000-0000-000000000001";
const ARN_A_PENDING: &str =
    "arn:aws:acm:us-east-1:111111111111:certificate/00000000-0000-0000-0000-000000000002";
const ARN_B_ISSUED: &str =
    "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000003";
const ARN_B_EXPIRED: &str =
    "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000004";
const ARN_B_STATUS_UNAVAILABLE: &str =
    "arn:aws:acm:us-west-2:222222222222:certificate/00000000-0000-0000-0000-000000000005";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("certificate")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(26_218)?],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Certificates.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog ACM certificate kind differs from production subject kind",
        )
        .into());
    }
    let status_path = schema
        .columns()
        .iter()
        .find_map(|column| {
            let named_status = column.path().len() == 1
                && column
                    .path()
                    .first()
                    .and_then(|field| catalog.catalog().field_name(*field).ok())
                    == Some(ailib18::STATE_FIELD_NAME);
            (named_status && column.scalar() == ScalarType::Text).then(|| column.path().to_vec())
        })
        .ok_or_else(|| {
            std::io::Error::other("pinned ACM certificate schema has no direct text Status field")
        })?;
    Ok((schema, status_path))
}

fn certificate_record(status: Option<&str>, status_path: &[FieldId]) -> TestResult<Record> {
    let status_field = status_path
        .first()
        .ok_or_else(|| std::io::Error::other("ACM Status field path is empty"))?;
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
    arn: &str,
    status: Option<&str>,
    kind: &Kind,
    status_path: &[FieldId],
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
        certificate_record(status, status_path)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, status_path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_ISSUED,
            Some("ISSUED"),
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_PENDING,
            Some("PENDING_VALIDATION"),
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_ISSUED,
            Some("ISSUED"),
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_EXPIRED,
            Some("EXPIRED"),
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_STATUS_UNAVAILABLE,
            None,
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Certificates,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Certificates, status_path)],
        rows,
        0xA11B_1801,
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
                row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_ISSUED)]),
                row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_PENDING)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ISSUED)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_EXPIRED)]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(ARN_B_STATUS_UNAVAILABLE),
                ]),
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
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("ISSUED"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("PENDING_VALIDATION"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("EXPIRED"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("ISSUED"),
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
                    text(ARN_A_PENDING),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(ARN_B_ISSUED),
                    text("decode_failed"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(ARN_B_STATUS_UNAVAILABLE),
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
            Subject::Certificates,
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

fn assert_registration(pack: &InventoryPack<'_>) -> TestResult {
    assert_eq!(pack.subject(), Subject::Certificates);
    assert_eq!(pack.definitions().len(), Question::ALL.len());
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib18.identifiers",
            "ailib18.count_by_account",
            "ailib18.count_by_region",
            "ailib18.by_state",
            "ailib18.missing_details",
        ]
    );
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [181, 182, 183, 184, 185]
    );
    assert_eq!(ailib18::SUBJECT, Subject::Certificates);
    assert_eq!(ailib18::QUESTIONS, Question::ALL);
    assert_eq!(ailib18::STATE_FIELD_NAME, "Status");
    for (definition, question) in pack.definitions().iter().zip(Question::ALL) {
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
        assert!(
            definition
                .required_relations()
                .iter()
                .any(|relation| relation.as_str() == library::INVENTORY_RELATION)
        );
        assert!(definition.sql().contains("inventory_resources"));
        assert!(
            definition.sql().contains("$1")
                && definition.sql().contains("$2")
                && definition.sql().contains("$3")
        );
        let documentation = question.documentation_for(Subject::Certificates);
        assert_eq!(definition.examples().len(), 1);
        let example = definition
            .examples()
            .first()
            .ok_or_else(|| std::io::Error::other("ACM query has no catalog example"))?;
        assert!(
            example
                .description
                .contains(Subject::Certificates.native_kind())
        );
        assert!(example.description.contains("account_id: UTF-8"));
        assert!(example.description.contains("Eligibility:"));
        assert!(example.description.contains("SQL result schema:"));
        let schema = documentation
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
        assert_eq!(schema, expected_schema(question));
        if question == Question::ByState {
            assert!(
                documentation
                    .eligibility
                    .contains("ACM certificate Status lifecycle values")
            );
            assert!(
                documentation
                    .eligibility
                    .contains("absent or unavailable status evidence is excluded")
            );
            assert!(example.description.contains("Status"));
        }
    }
    Ok(())
}

async fn assert_all_answers(
    direct: &InventoryPack<'_>,
    registry: &InventoryLibrary<'_>,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
) -> TestResult {
    for question in Question::ALL {
        let documentation = question.documentation_for(Subject::Certificates);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        let rows = expected(question).1;
        assert_rows(
            run_pack(direct, question, tables, coverage, None, None).await?,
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
async fn all_five_certificate_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Certificates)?.into_parts();
    let direct = ailib18::new(&schema)?;
    let registered = ailib18::register(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    let consumer = registry
        .pack(Subject::Certificates)
        .ok_or_else(|| std::io::Error::other("certificate pack not registered"))?;
    assert_registration(&direct)?;
    assert_registration(&registered)?;
    assert_registration(consumer)?;
    assert_all_answers(&direct, &registry, &tables, &coverage).await
}

#[tokio::test]
async fn missing_certificate_scope_is_unknown_then_recovers_without_stale_or_cross_account_results()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib18::new(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Certificates)?.into_parts();
    let account_a_rows = vec![row(vec![text(ACCOUNT_A), integer(2)])];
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
        account_a_rows,
    )?;

    let adverse = fixture
        .without_coverage(ACCOUNT_A)?
        .project(Subject::Certificates)?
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
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ISSUED)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_EXPIRED)]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text(ARN_B_STATUS_UNAVAILABLE),
            ]),
        ],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::Certificates)?
        .into_parts();
    assert_all_answers(&direct, &registry, &recovered.0, &recovered.1).await
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_1801),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_certificate_reorder_and_identity_repeat_preserve_all_five_results(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Certificates).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Certificates).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let registry = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let direct = ailib18::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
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
