use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib04,
        projection::{
            CapturedDetail, CapturedResource, DetailMissingReason, Subject, SubjectFieldPath,
        },
    },
    q03::{EvalRow, QueryBudget, QueryOutcome, Scalar, SnapshotSchema, SnapshotTables},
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
const KIND: &str = "AWS::EC2::VPC";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("vpc")?,
        vec![
            inventory_core::inventory::Column::new(vec![FieldId::new(30_111)?], ScalarType::Text)?,
            inventory_core::inventory::Column::new(vec![FieldId::new(26_130)?], ScalarType::Text)?,
        ],
    )?);
    if schema.kind().as_str() != Subject::Vpcs.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog VPC kind does not match the production native kind",
        )
        .into());
    }
    let field_path = |expected_name: &str| {
        schema
            .columns()
            .iter()
            .find(|column| {
                column.scalar() == ScalarType::Text
                    && column.path().len() == 1
                    && column.path().last().is_some_and(|field| {
                        catalog.catalog().field_name(*field).ok() == Some(expected_name)
                    })
            })
            .map(|column| column.path().to_vec())
    };
    let id_path = field_path("VpcId").ok_or_else(|| {
        std::io::Error::other("catalog has no direct text VpcId field for native EC2 VPCs")
    })?;
    let state_path = field_path("State").ok_or_else(|| {
        std::io::Error::other("catalog has no direct text State field for native EC2 VPCs")
    })?;
    Ok((schema, id_path, state_path))
}

fn vpc_record(
    id: &str,
    state: Option<&str>,
    id_path: &[FieldId],
    state_path: &[FieldId],
) -> TestResult<Record> {
    let id_field = id_path
        .first()
        .ok_or_else(|| std::io::Error::other("VPC ID path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    builder.scalar(Some(KeyRef::Field(*id_field)), ValueRef::Text(id))?;
    if let Some(state) = state {
        let state_field = state_path
            .first()
            .ok_or_else(|| std::io::Error::other("VPC state path is empty"))?;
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
    id_path: &[FieldId],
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
        vpc_record(id, state, id_path, state_path)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, id_path, state_path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            "vpc-0123456789abcdef0",
            Some("available"),
            kind,
            &id_path,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "vpc-0123456789abcde01",
            Some("pending"),
            kind,
            &id_path,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "vpc-0fedcba9876543210",
            Some("available"),
            kind,
            &id_path,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "vpc-0fedcba9876543211",
            None,
            kind,
            &id_path,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Vpcs,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Vpcs, state_path)],
        rows,
        0xA11B_0404,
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
                    text("vpc-0123456789abcde01"),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("vpc-0123456789abcdef0"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("vpc-0fedcba9876543210"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("vpc-0fedcba9876543211"),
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
                row(vec![text(EAST), integer(2)]),
                row(vec![text(WEST), integer(2)]),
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
                    text(WEST),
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
                    text("vpc-0123456789abcde01"),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("vpc-0fedcba9876543211"),
                    text("decode_failed"),
                ]),
            ],
        ),
    }
}

fn assert_rows(
    outcome: QueryOutcome,
    question: Question,
    expected_rows: Vec<EvalRow>,
) -> TestResult {
    let (expected_columns, _) = expected(question);
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            assert_eq!(
                columns
                    .iter()
                    .map(|column| column.name.as_str())
                    .collect::<Vec<_>>(),
                expected_columns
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
) -> Result<QueryOutcome, library::LibraryRunError> {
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

async fn run_library(
    catalog: &InventoryLibrary<'_>,
    question: Question,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, library::LibraryRunError> {
    catalog
        .run(
            Subject::Vpcs,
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

#[tokio::test]
async fn all_five_vpc_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let projection = fixture.project(Subject::Vpcs)?;
    let (tables, coverage) = projection.into_parts();
    let direct = ailib04::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::Vpcs)
        .ok_or_else(|| std::io::Error::other("VPC pack not registered"))?;

    assert_eq!(direct.subject(), Subject::Vpcs);
    assert_eq!(direct.definitions().len(), 5);
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib04.identifiers",
            "ailib04.count_by_account",
            "ailib04.count_by_region",
            "ailib04.by_state",
            "ailib04.missing_details",
        ]
    );
    assert_eq!(ailib04::QUESTIONS, Question::ALL);

    for question in Question::ALL {
        let documentation = direct.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(!documentation.eligibility.is_empty());
        let actual_columns = documentation
            .result_schema
            .iter()
            .map(|column| column.name)
            .collect::<Vec<_>>();
        let (expected_columns, rows) = expected(question);
        assert_eq!(actual_columns, expected_columns);
        assert_rows(
            run_pack(&direct, question, &tables, &coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(consumer, question, &tables, &coverage, None, None).await?,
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
async fn unknown_vpc_scope_is_rejected_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib04::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::Vpcs)
        .ok_or_else(|| std::io::Error::other("VPC pack not registered"))?;
    let baseline = fixture.project(Subject::Vpcs)?.into_parts();

    assert_rows(
        run_pack(
            consumer,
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
        .project(Subject::Vpcs)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_pack(consumer, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_pack(
            &direct,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            None,
            None
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert!(matches!(
        run_pack(
            consumer,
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
        run_pack(
            consumer,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_B),
            Some(EAST)
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert!(matches!(
        run_pack(
            consumer,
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
        run_pack(
            consumer,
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
        run_pack(
            consumer,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("vpc-0fedcba9876543210"),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("vpc-0fedcba9876543211"),
            ]),
        ],
    )?;

    let recovered = fixture.recovered().project(Subject::Vpcs)?.into_parts();
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_pack(consumer, question, &recovered.0, &recovered.1, None, None).await?,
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
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_0404),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_vpc_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let base = fixture.project(Subject::Vpcs).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Vpcs).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let pack = ailib04::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let consumer = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let (_, rows) = expected(question);
                let before = run_pack(&pack, question, &base.0, &base.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&pack, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_before = run_library(&consumer, question, &base.0, &base.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_after = run_library(&consumer, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumer_before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumer_after, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
