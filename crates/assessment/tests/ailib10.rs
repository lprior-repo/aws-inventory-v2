use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib10,
        projection::{
            CapturedDetail, CapturedInventory, CapturedResource, DetailMissingReason, Subject,
            SubjectFieldPath,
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
const KIND: &str = "AWS::EKS::Cluster";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let status = catalog
        .catalog()
        .field_id(ailib10::STATE_FIELD_NAME)?
        .ok_or_else(|| std::io::Error::other("catalog has no native EKS cluster status field"))?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("cluster")?,
        vec![inventory_core::inventory::Column::new(
            vec![status],
            ScalarType::Text,
        )?],
    )?);
    let path = vec![status];
    Ok((schema, path))
}

fn cluster_record(status: Option<&str>, status_path: &[FieldId]) -> TestResult<Record> {
    let field = status_path
        .first()
        .ok_or_else(|| std::io::Error::other("EKS cluster status path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    if let Some(status) = status {
        builder.scalar(Some(KeyRef::Field(*field)), ValueRef::Text(status))?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    name: &str,
    status: &str,
    kind: &Kind,
    status_path: &[FieldId],
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    resource_with_status(
        account,
        region,
        name,
        Some(status),
        kind,
        status_path,
        detail,
    )
}

fn resource_with_status(
    account: &str,
    region: &str,
    name: &str,
    status: Option<&str>,
    kind: &Kind,
    status_path: &[FieldId],
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: kind.clone(),
        id: ResourceId::parse(name)?,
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
            "cluster-a1",
            "ACTIVE",
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "cluster-a2",
            "CREATING",
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "cluster-b1",
            "ACTIVE",
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "cluster-b2",
            "FAILED",
            kind,
            &status_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Clusters,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Clusters, status_path)],
        rows,
        0xA11B_1001,
    )?)
}

fn status_fixture(recovered: bool) -> FixtureResult<CapturedQuestionFixture> {
    let (schema, status_path) = native_schema()?;
    let kind = schema.kind();
    let recovered_status = recovered.then_some("ACTIVE");
    let rows = vec![
        resource_with_status(
            ACCOUNT_A,
            EAST,
            "cluster-a1",
            recovered_status,
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "cluster-a2",
            "ACTIVE",
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource_with_status(
            ACCOUNT_B,
            WEST,
            "cluster-b1",
            recovered_status,
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "cluster-b2",
            "ACTIVE",
            kind,
            &status_path,
            CapturedDetail::Complete,
        )?,
    ];
    CapturedQuestionFixture::two_account(
        Subject::Clusters,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Clusters, status_path)],
        rows,
        0xA11B_1002,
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

fn expected(question: Question) -> (Vec<&'static str>, Vec<EvalRow>) {
    match question {
        Question::Identifiers => (
            vec!["account_id", "region", "resource_id"],
            vec![
                row(vec![text(ACCOUNT_A), text(EAST), text("cluster-a1")]),
                row(vec![text(ACCOUNT_A), text(EAST), text("cluster-a2")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b1")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b2")]),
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
                    text("ACTIVE"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("CREATING"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("ACTIVE"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("FAILED"),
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
                    text("cluster-a2"),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("cluster-b2"),
                    text("decode_failed"),
                ]),
            ],
        ),
    }
}

fn expected_schema(question: Question) -> Vec<(&'static str, Q03ScalarType, bool)> {
    let (names, scalar) = match question {
        Question::Identifiers => (vec!["account_id", "region", "resource_id"], "text"),
        Question::CountByAccount => (vec!["account_id", "resource_count"], "count"),
        Question::CountByRegion => (vec!["region", "resource_count"], "count"),
        Question::ByState => (
            vec!["account_id", "region", "state", "resource_count"],
            "state",
        ),
        Question::MissingDetails => (
            vec![
                "account_id",
                "region",
                "resource_id",
                "detail_missing_reason",
            ],
            "missing",
        ),
    };
    names
        .into_iter()
        .map(|name| {
            let (scalar_type, nullable) = match (scalar, name) {
                ("count", "resource_count") => (Q03ScalarType::Integer, false),
                (_, "resource_count") => (Q03ScalarType::Integer, false),
                ("state", "state") => (Q03ScalarType::Text, true),
                ("missing", "detail_missing_reason") => (Q03ScalarType::Text, true),
                _ => (Q03ScalarType::Text, false),
            };
            (name, scalar_type, nullable)
        })
        .collect()
}

fn assert_rows(
    outcome: QueryOutcome,
    question: Question,
    expected_rows: Vec<EvalRow>,
) -> TestResult {
    let expected_columns = expected(question).0;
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
            Subject::Clusters,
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

fn inventory_rows(tables: &SnapshotTables) -> TestResult<&[Vec<Scalar>]> {
    tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .map(|table| table.rows())
        .ok_or_else(|| std::io::Error::other("inventory relation is missing").into())
}

fn projected_status_row(
    account: &str,
    region: &str,
    name: &str,
    state: Scalar,
    observed: bool,
) -> Vec<Scalar> {
    vec![
        text(account),
        text(region),
        text(KIND),
        text(name),
        state,
        Scalar::Boolean(observed),
        Scalar::Boolean(true),
        Scalar::Null,
    ]
}

fn expected_status_projection(recovered: bool) -> Vec<Vec<Scalar>> {
    let recovered_state = || {
        if recovered {
            text("ACTIVE")
        } else {
            Scalar::Null
        }
    };
    vec![
        projected_status_row(ACCOUNT_A, EAST, "cluster-a1", recovered_state(), recovered),
        projected_status_row(ACCOUNT_A, EAST, "cluster-a2", text("ACTIVE"), true),
        projected_status_row(ACCOUNT_B, WEST, "cluster-b1", recovered_state(), recovered),
        projected_status_row(ACCOUNT_B, WEST, "cluster-b2", text("ACTIVE"), true),
    ]
}

fn check_status_projection(tables: &SnapshotTables, recovered: bool) -> TestResult {
    let expected = expected_status_projection(recovered);
    let actual = inventory_rows(tables)?;
    if actual != expected.as_slice() {
        return Err(std::io::Error::other(format!(
            "EKS status projection mismatch: expected {expected:?}, actual {actual:?}"
        ))
        .into());
    }
    Ok(())
}

fn status_identifiers() -> Vec<EvalRow> {
    vec![
        row(vec![text(ACCOUNT_A), text(EAST), text("cluster-a1")]),
        row(vec![text(ACCOUNT_A), text(EAST), text("cluster-a2")]),
        row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b1")]),
        row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b2")]),
    ]
}

fn status_groups(recovered: bool) -> Vec<EvalRow> {
    let count = if recovered { 2 } else { 1 };
    vec![
        row(vec![
            text(ACCOUNT_A),
            text(EAST),
            text("ACTIVE"),
            integer(count),
        ]),
        row(vec![
            text(ACCOUNT_B),
            text(WEST),
            text("ACTIVE"),
            integer(count),
        ]),
    ]
}

async fn assert_status_consumer_answers(
    consumer: &InventoryLibrary<'_>,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
    recovered: bool,
) -> TestResult {
    assert_rows(
        run_consumer(
            consumer,
            Question::Identifiers,
            tables,
            coverage,
            None,
            None,
        )
        .await?,
        Question::Identifiers,
        status_identifiers(),
    )?;
    assert_rows(
        run_consumer(
            consumer,
            Question::CountByAccount,
            tables,
            coverage,
            None,
            None,
        )
        .await?,
        Question::CountByAccount,
        vec![
            row(vec![text(ACCOUNT_A), integer(2)]),
            row(vec![text(ACCOUNT_B), integer(2)]),
        ],
    )?;
    assert_rows(
        run_consumer(consumer, Question::ByState, tables, coverage, None, None).await?,
        Question::ByState,
        status_groups(recovered),
    )
}

#[tokio::test]
async fn all_five_cluster_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Clusters)?.into_parts();
    let direct = ailib10::new(&schema)?;
    let registered = ailib10::register(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::Clusters)
        .ok_or_else(|| std::io::Error::other("EKS cluster pack not registered"))?;

    assert_eq!(direct.subject(), Subject::Clusters);
    assert_eq!(direct.definitions().len(), 5);
    assert_eq!(ailib10::SUBJECT, Subject::Clusters);
    assert_eq!(ailib10::QUESTIONS, Question::ALL);
    assert_eq!(registered.definitions().len(), Question::ALL.len());
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib10.identifiers",
            "ailib10.count_by_account",
            "ailib10.count_by_region",
            "ailib10.by_state",
            "ailib10.missing_details",
        ]
    );
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [101, 102, 103, 104, 105]
    );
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
            .ok_or_else(|| std::io::Error::other("EKS cluster query has no catalog example"))?;
        assert!(
            example
                .description
                .contains(Subject::Clusters.native_kind())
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
                    .contains("native EKS cluster `status` field")
            );
        }
        let actual_schema = documentation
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
        assert_eq!(actual_schema, expected_schema(question));
        let rows = expected(question).1;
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
    assert_rows(
        run_pack(
            consumer,
            Question::ByState,
            &tables,
            &coverage,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::ByState,
        vec![
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("ACTIVE"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("FAILED"),
                integer(1),
            ]),
        ],
    )?;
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
async fn unknown_cluster_scope_is_rejected_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib10::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Clusters)?.into_parts();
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
        .project(Subject::Clusters)?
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
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![
            row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b1")]),
            row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b2")]),
        ],
    )?;

    let single_scope = fixture.without_coverage_at(ACCOUNT_A, EAST)?;
    assert_eq!(
        single_scope.capture().scopes().len(),
        fixture.capture().scopes().len(),
        "single-scope adverse must retain the full scope roster",
    );
    let single_parts = single_scope.project(Subject::Clusters)?.into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(
                &library,
                question,
                &single_parts.0,
                &single_parts.1,
                None,
                None
            )
            .await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_consumer(
            &library,
            Question::CountByAccount,
            &single_parts.0,
            &single_parts.1,
            Some(ACCOUNT_A),
            None
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert_rows(
        run_consumer(
            &library,
            Question::CountByAccount,
            &single_parts.0,
            &single_parts.1,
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
            &single_parts.0,
            &single_parts.1,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![
            row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b1")]),
            row(vec![text(ACCOUNT_B), text(WEST), text("cluster-b2")]),
        ],
    )?;

    let recovered = fixture.recovered().project(Subject::Clusters)?.into_parts();
    for question in Question::ALL {
        let rows = expected(question).1;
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

#[tokio::test]
async fn model_shaped_cluster_status_payloads_are_counted_by_state() -> TestResult {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    for (subject, expected_name, kind, status) in [
        (Subject::Clusters, "status", KIND, "ACTIVE"),
        (
            Subject::Containers,
            "status",
            "AWS::ECS::Cluster",
            "RUNNING",
        ),
        (
            Subject::Certificates,
            "Status",
            "AWS::ACM::Certificate",
            "ISSUED",
        ),
    ] {
        let registration = library::subject_fields::subject_registration(&catalog, subject)?;
        let [status_field] = registration.field.path() else {
            return Err("status path is not a direct field".into());
        };
        assert_eq!(
            catalog.catalog().field_name(*status_field)?,
            expected_name,
            "unexpected modeled field for {subject:?}",
        );
        let mut builder = RecordBuilder::new(1024, 8, 2)?;
        builder.begin_map(None)?;
        builder.scalar(Some(KeyRef::Field(*status_field)), ValueRef::Text(status))?;
        builder.end()?;
        let record = builder.finish()?;
        let key = ResourceKey {
            account: AccountId::parse(ACCOUNT_A)?,
            region: Region::parse(EAST)?,
            kind: Kind::parse(kind)?,
            id: ResourceId::parse("resource-1")?,
        };
        let capture = CapturedInventory::new(
            inventory_read::native::NativeReadContract {
                endpoint_host: "fixture".to_owned(),
                endpoint_port: 5432,
                catalog_digest: [1; 32],
                database_name: "inventory".to_owned(),
                database_oid: 1,
                collation: "C".to_owned(),
                collation_version: None,
                collation_provider: "libc".to_owned(),
                locale: Some("C".to_owned()),
                actual_collation_version: None,
            },
            vec![registration.schema.clone()],
            vec![registration.field.clone()],
            vec![library::projection::CapturedScope::new(
                key.account.clone(),
                key.region.clone(),
                key.kind.clone(),
                library::projection::CapturedCoverage::Complete,
            )],
            vec![CapturedResource::new(key, record, CapturedDetail::Complete)],
        )?;
        let (tables, coverage) =
            library::projection::CapturedProjection::project(&capture, subject)?.into_parts();
        let schema = snapshot_schema()?;
        let pack = InventoryLibrary::new(&schema)?;
        assert_rows(
            pack.pack(subject)
                .ok_or_else(|| std::io::Error::other("subject pack is not registered"))?
                .run(
                    Question::ByState,
                    &tables,
                    &coverage,
                    None,
                    None,
                    QueryBudget::default(),
                    &CancellationToken::new(),
                )
                .await?,
            Question::ByState,
            vec![row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(status),
                integer(1),
            ])],
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn absent_cluster_status_is_unobserved_and_recovers_without_losing_rows() -> TestResult {
    let schema = snapshot_schema()?;
    let consumer = InventoryLibrary::new(&schema)?;
    let absent = status_fixture(false)?
        .project(Subject::Clusters)?
        .into_parts();
    check_status_projection(&absent.0, false)?;
    assert_status_consumer_answers(&consumer, &absent.0, &absent.1, false).await?;

    let recovered = status_fixture(true)?
        .project(Subject::Clusters)?
        .into_parts();
    check_status_projection(&recovered.0, true)?;
    assert_status_consumer_answers(&consumer, &recovered.0, &recovered.1, true).await
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_1001),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_cluster_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let base = fixture.project(Subject::Clusters).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Clusters).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let pack = ailib10::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let consumer = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question).1;
                let direct_before = run_pack(&pack, question, &base.0, &base.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let direct_after = run_pack(&pack, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_before = run_consumer(&consumer, question, &base.0, &base.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_after = run_consumer(&consumer, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(direct_before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(direct_after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumer_before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumer_after, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
