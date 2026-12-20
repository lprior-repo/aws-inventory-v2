use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib15,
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
const KIND: &str = "AWS::ECS::Cluster";
const ARN_A_ACTIVE: &str = "arn:aws:ecs:us-east-1:111111111111:cluster/alpha";
const ARN_A_PROVISIONING: &str = "arn:aws:ecs:us-east-1:111111111111:cluster/beta";
const ARN_B_ACTIVE: &str = "arn:aws:ecs:us-west-2:222222222222:cluster/gamma";
const ARN_B_ABSENT: &str = "arn:aws:ecs:us-west-2:222222222222:cluster/epsilon";
const ARN_B_UNOBSERVED: &str = "arn:aws:ecs:us-west-2:222222222222:cluster/delta";

#[test]
fn container_subject_binding_matches_production_catalog() {
    assert_eq!(Subject::Containers.pack_number(), 15);
    assert_eq!(Subject::Containers.native_kind(), "aws::ecs::cluster");
    assert_eq!(Subject::Containers.catalog_kind(), KIND);
}

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("cluster")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(26_218)?],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Containers.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog ECS cluster kind differs from production subject kind",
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
            let is_status = catalog.catalog().field_name(*field).ok() == Some("Status");
            (is_status && column.scalar() == ScalarType::Text).then_some(vec![*field])
        })
        .ok_or_else(|| {
            std::io::Error::other("catalog has no direct text ECS cluster status field")
        })?;
    Ok((schema, state_path))
}

fn cluster_record(status: Option<&str>, status_path: &[FieldId]) -> TestResult<Record> {
    let [status_field] = status_path else {
        return Err(std::io::Error::other("ECS cluster status path is not a direct field").into());
    };
    let mut builder = RecordBuilder::new(1024, 8, 2)?;
    builder.begin_map(None)?;
    if let Some(value) = status {
        builder.scalar(Some(KeyRef::Field(*status_field)), ValueRef::Text(value))?;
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
        cluster_record(status, status_path)?,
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
            ARN_A_ACTIVE,
            Some("ACTIVE"),
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A_PROVISIONING,
            Some("PROVISIONING"),
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_ACTIVE,
            Some("ACTIVE"),
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_UNOBSERVED,
            None,
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B_ABSENT,
            None,
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Containers,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Containers, status_path)],
        rows,
        0xA11B_1515,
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
            row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_ACTIVE)]),
            row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A_PROVISIONING)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_UNOBSERVED)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ABSENT)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ACTIVE)]),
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
                text("ACTIVE"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("PROVISIONING"),
                integer(1),
            ]),
            row(vec![text(ACCOUNT_B), text(WEST), Scalar::Null, integer(1)]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("ACTIVE"),
                integer(1),
            ]),
        ],
        Question::MissingDetails => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(ARN_A_PROVISIONING),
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
                text(ARN_B_ACTIVE),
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
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            let columns = columns
                .iter()
                .map(|column| (column.name.as_str(), column.scalar_type))
                .collect::<Vec<_>>();
            assert_eq!(
                columns,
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
            Subject::Containers,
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
    assert_eq!(pack.subject(), Subject::Containers);
    assert_eq!(pack.definitions().len(), Question::ALL.len());
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib15.identifiers",
            "ailib15.count_by_account",
            "ailib15.count_by_region",
            "ailib15.by_state",
            "ailib15.missing_details",
        ]
    );
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [151, 152, 153, 154, 155]
    );
    assert_eq!(ailib15::SUBJECT, Subject::Containers);
    assert_eq!(ailib15::QUESTIONS, Question::ALL);
    for definition in pack.definitions() {
        assert!(definition.sql().contains("inventory_resources"));
        assert!(
            definition.sql().contains("$1")
                && definition.sql().contains("$2")
                && definition.sql().contains("$3")
        );
        assert_eq!(definition.parameters().len(), 3);
        assert_eq!(definition.examples().len(), 1);
        let example = definition
            .examples()
            .first()
            .ok_or_else(|| std::io::Error::other("ECS query has no catalog example"))?;
        assert!(
            example
                .description
                .contains(Subject::Containers.native_kind())
        );
        assert!(example.description.contains("Input units:"));
        assert!(example.description.contains("Eligibility:"));
        assert!(example.description.contains("SQL result schema:"));
    }
    let state = pack
        .definitions()
        .iter()
        .find(|definition| definition.name() == "ailib15.by_state")
        .ok_or_else(|| std::io::Error::other("ECS state query is not registered"))?;
    assert!(state.sql().contains("state_observed = TRUE"));
    let example = state
        .examples()
        .first()
        .ok_or_else(|| std::io::Error::other("ECS state query has no metadata"))?;
    assert!(example.description.contains("native status"));
    assert!(
        example
            .description
            .contains("complete detail with absent Status forms a NULL group")
    );
    assert!(
        example
            .description
            .contains("absent Status with incomplete detail is unobserved and excluded")
    );
    Ok(())
}

fn assert_projection(tables: &SnapshotTables) -> TestResult {
    let inventory = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("ECS projection has no inventory relation"))?;
    assert!(
        inventory
            .rows()
            .iter()
            .all(|row| row.len() == library::INVENTORY_COLUMNS.len())
    );
    assert!(
        inventory
            .rows()
            .iter()
            .any(|row| row.get(3) == Some(&text(ARN_A_ACTIVE))
                && row.get(4) == Some(&text("ACTIVE"))
                && row.get(5) == Some(&Scalar::Boolean(true)))
    );
    assert!(
        inventory
            .rows()
            .iter()
            .any(|row| row.get(3) == Some(&text(ARN_B_UNOBSERVED))
                && row.get(4) == Some(&Scalar::Null)
                && row.get(5) == Some(&Scalar::Boolean(false)))
    );
    assert!(
        inventory
            .rows()
            .iter()
            .any(|row| row.get(3) == Some(&text(ARN_B_ABSENT))
                && row.get(4) == Some(&Scalar::Null)
                && row.get(5) == Some(&Scalar::Boolean(true))
                && row.get(6) == Some(&Scalar::Boolean(true)))
    );
    Ok(())
}

async fn assert_all_answers(
    pack: &InventoryPack<'_>,
    library: &InventoryLibrary<'_>,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
) -> TestResult {
    for question in Question::ALL {
        let documentation = pack.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(
            documentation.input_units.contains("account_id")
                && documentation.input_units.contains("region")
        );
        assert!(documentation.input_units.contains("UTF-8"));
        assert_eq!(
            documentation
                .result_schema
                .iter()
                .map(|column| (
                    column.name,
                    match column.scalar_type {
                        "integer" => Q03ScalarType::Integer,
                        _ => Q03ScalarType::Text,
                    },
                    column.nullable
                ))
                .collect::<Vec<_>>(),
            expected_schema(question)
        );
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("ECS cluster status"));
            assert!(
                documentation
                    .eligibility
                    .contains("complete detail with absent Status forms a NULL group")
            );
            assert!(
                documentation
                    .eligibility
                    .contains("absent Status with incomplete detail is unobserved and excluded")
            );
        }
        let rows = expected(question);
        assert_rows(
            run_pack(pack, question, tables, coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_consumer(library, question, tables, coverage, None, None).await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn all_five_container_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Containers)?.into_parts();
    let direct = ailib15::new(&schema)?;
    let consumer = InventoryLibrary::new(&schema)?;
    assert_projection(&tables)?;
    assert_registration(&direct)?;
    let registered = ailib15::register(&schema)?;
    assert_registration(&registered)?;
    assert_registration(
        consumer
            .pack(Subject::Containers)
            .ok_or_else(|| std::io::Error::other("ECS container pack is not registered"))?,
    )?;
    assert_all_answers(&direct, &consumer, &tables, &coverage).await
}

#[tokio::test]
async fn missing_container_coverage_is_unknown_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib15::new(&schema)?;
    let consumer = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Containers)?.into_parts();
    assert_rows(
        run_consumer(
            &consumer,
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
        .project(Subject::Containers)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(&consumer, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(&direct, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_consumer(
            &consumer,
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
            &consumer,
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
            &consumer,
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
            &consumer,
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
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ABSENT)]),
            row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B_ACTIVE)]),
        ],
    )?;
    let single_scope = fixture
        .without_coverage_at(ACCOUNT_B, WEST)?
        .project(Subject::Containers)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(
                &consumer,
                question,
                &single_scope.0,
                &single_scope.1,
                None,
                None
            )
            .await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert_rows(
        run_consumer(
            &consumer,
            Question::CountByAccount,
            &single_scope.0,
            &single_scope.1,
            Some(ACCOUNT_A),
            None,
        )
        .await?,
        Question::CountByAccount,
        vec![row(vec![text(ACCOUNT_A), integer(2)])],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::Containers)?
        .into_parts();
    assert_all_answers(&direct, &consumer, &recovered.0, &recovered.1).await
}

fn assert_conflicting_container_identity(capture: &CapturedInventory) {
    assert!(matches!(
        CapturedProjection::project(capture, Subject::Containers),
        Err(ProjectionError::ConflictingIdentity)
    ));
}

#[test]
fn conflicting_container_identity_repeat_is_rejected_by_public_projection() -> TestResult {
    let fixture = fixture()?;
    let capture = fixture.capture();
    let original = capture
        .resources()
        .first()
        .ok_or_else(|| std::io::Error::other("ECS fixture has no resource to repeat"))?;
    let conflicting = CapturedResource::new(
        original.key().clone(),
        original.record().clone(),
        CapturedDetail::Missing(DetailMissingReason::Truncated),
    );
    let mut resources = capture.resources().to_vec();
    resources.push(conflicting);
    let capture = CapturedInventory::new(
        capture.contract().clone(),
        capture.schemas().to_vec(),
        capture.subject_fields().to_vec(),
        capture.scopes().to_vec(),
        resources,
    )?;
    assert_conflicting_container_identity(&capture);
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_1515),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_container_reorder_and_identity_repeat_preserve_all_answers(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let permuted = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Containers).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let changed = permuted.project(Subject::Containers).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let pack = ailib15::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let consumer = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question);
                let before = run_pack(&pack, question, &baseline.0, &baseline.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&pack, question, &changed.0, &changed.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed = run_consumer(&consumer, question, &changed.0, &changed.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
