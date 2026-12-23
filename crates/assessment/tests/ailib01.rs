use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib01,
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
const KIND: &str = "AWS::EC2::Instance";
const STATE_PATH: [u32; 2] = [26_130, 17_136];

fn catalog_schema() -> TestResult<Arc<KindSchema>> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("instance")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(26_130)?, FieldId::new(17_136)?],
            ScalarType::Text,
        )?],
    )?);
    let state_path = [FieldId::new(STATE_PATH[0])?, FieldId::new(STATE_PATH[1])?];
    if catalog.catalog().field_name(state_path[0])? != "State"
        || catalog.catalog().field_name(state_path[1])? != "Name"
    {
        return Err(
            std::io::Error::other("catalog field IDs do not identify Instance.State.Name").into(),
        );
    }
    if !schema
        .columns()
        .iter()
        .any(|column| column.path() == state_path.as_slice() && column.scalar() == ScalarType::Text)
    {
        return Err(std::io::Error::other("catalog has no text Instance.State.Name field").into());
    }
    Ok(schema)
}

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let schema = catalog_schema()?;
    let path = STATE_PATH
        .into_iter()
        .map(FieldId::new)
        .collect::<Result<Vec<_>, _>>()?;
    Ok((schema, path))
}

fn instance_record(state: Option<&str>) -> TestResult<Record> {
    let state_id = FieldId::new(STATE_PATH[0])?;
    let name_id = FieldId::new(STATE_PATH[1])?;
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    builder.begin_map(Some(KeyRef::Field(state_id)))?;
    if let Some(state) = state {
        builder.scalar(Some(KeyRef::Field(name_id)), ValueRef::Text(state))?;
    }
    builder.end()?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    id: &str,
    state: Option<&str>,
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(id)?,
    };
    Ok(CapturedResource::new(key, instance_record(state)?, detail))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, path) = native_schema()?;
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            "i-a1",
            Some("running"),
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "i-a2",
            Some("stopped"),
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "i-a3",
            None,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
        resource(ACCOUNT_A, EAST, "i-a4", None, CapturedDetail::Complete)?,
        resource(
            ACCOUNT_A,
            WEST,
            "i-a5",
            Some("stopped"),
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            EAST,
            "i-b0",
            Some("running"),
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "i-b1",
            Some("running"),
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "i-b2",
            Some("running"),
            CapturedDetail::Complete,
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Instances,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Instances, path)],
        rows,
        0xA11B_0101,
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
                row(vec![text(ACCOUNT_A), text(EAST), text("i-a1")]),
                row(vec![text(ACCOUNT_A), text(EAST), text("i-a2")]),
                row(vec![text(ACCOUNT_A), text(EAST), text("i-a3")]),
                row(vec![text(ACCOUNT_A), text(EAST), text("i-a4")]),
                row(vec![text(ACCOUNT_A), text(WEST), text("i-a5")]),
                row(vec![text(ACCOUNT_B), text(EAST), text("i-b0")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("i-b1")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("i-b2")]),
            ],
        ),
        Question::CountByAccount => (
            vec!["account_id", "resource_count"],
            vec![
                row(vec![text(ACCOUNT_A), integer(5)]),
                row(vec![text(ACCOUNT_B), integer(3)]),
            ],
        ),
        Question::CountByRegion => (
            vec!["region", "resource_count"],
            vec![
                row(vec![text(EAST), integer(5)]),
                row(vec![text(WEST), integer(3)]),
            ],
        ),
        Question::ByState => (
            vec!["account_id", "region", "state", "resource_count"],
            vec![
                row(vec![text(ACCOUNT_A), text(EAST), Scalar::Null, integer(1)]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("running"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("stopped"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(WEST),
                    text("stopped"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(EAST),
                    text("running"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("running"),
                    integer(2),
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
                    text("i-a2"),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("i-a3"),
                    text("not_captured"),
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
    library: &InventoryLibrary<'_>,
    question: Question,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
    account: Option<&str>,
    region: Option<&str>,
) -> Result<QueryOutcome, library::LibraryRunError> {
    library
        .run(
            Subject::Instances,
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

fn assert_coverage_flags(
    coverage: &library::projection::CoverageReport,
    account: Option<&str>,
    region: Option<&str>,
    expected: bool,
) {
    assert_eq!(
        coverage.is_complete_for(Subject::Instances, account, region),
        expected
    );
    assert_eq!(
        library::decision::coverage_complete_by_scopes(
            coverage,
            Subject::Instances,
            account,
            region,
        ),
        expected,
    );
    assert_eq!(
        library::decision::coverage_complete(coverage, Subject::Instances, account, region),
        expected,
    );
}

#[tokio::test]
async fn all_five_instance_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let projection = fixture.project(Subject::Instances)?;
    let (tables, coverage) = projection.into_parts();
    let inventory = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("projected inventory relation is missing"))?;
    assert_eq!(inventory.rows().len(), 8);
    let mut unobserved_state_count = 0usize;
    for row in inventory.rows() {
        let (expected_observed, expected_state) = match row.get(3) {
            Some(Scalar::Text(id)) if id.as_ref() == "i-a3" => (false, Scalar::Null),
            Some(Scalar::Text(id)) if id.as_ref() == "i-a4" => (true, Scalar::Null),
            Some(Scalar::Text(id)) if id.as_ref() == "i-a5" => (true, text("stopped")),
            Some(Scalar::Text(id)) if id.as_ref() == "i-a1" => (true, text("running")),
            Some(Scalar::Text(id)) if id.as_ref() == "i-a2" => (true, text("stopped")),
            Some(Scalar::Text(id)) if id.as_ref().starts_with("i-b") => (true, text("running")),
            _ => {
                return Err(std::io::Error::other(
                    "projected instance row has unexpected resource ID",
                )
                .into());
            }
        };
        if !expected_observed {
            unobserved_state_count += 1;
        }
        assert_eq!(row.get(4), Some(&expected_state));
        assert_eq!(row.get(5), Some(&Scalar::Boolean(expected_observed)));
    }
    assert_eq!(unobserved_state_count, 1);
    let direct = ailib01::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    assert!(library.pack(Subject::Instances).is_some());

    assert_instance_registration_contract(&direct, &schema)?;

    for question in Question::ALL {
        let documentation = direct.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        let actual_columns = documentation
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
        let expected_columns = expected_schema(question);
        assert_instance_catalog_metadata(&direct, question, documentation, &expected_columns)?;
        let (_, rows) = expected(question);
        assert_eq!(actual_columns, expected_columns);
        assert_rows(
            run_pack(&direct, question, &tables, &coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_library(&library, question, &tables, &coverage, None, None).await?,
            question,
            rows,
        )?;
    }
    assert_rows(
        run_library(
            &library,
            Question::Identifiers,
            &tables,
            &coverage,
            Some(ACCOUNT_A),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![text(ACCOUNT_A), text(WEST), text("i-a5")])],
    )?;
    Ok(())
}

fn assert_instance_registration_contract(
    direct: &InventoryPack<'_>,
    schema: &SnapshotSchema,
) -> TestResult {
    assert_eq!(direct.subject(), Subject::Instances);
    assert_eq!(direct.definitions().len(), Question::ALL.len());
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib01.identifiers",
            "ailib01.count_by_account",
            "ailib01.count_by_region",
            "ailib01.by_state",
            "ailib01.missing_details",
        ]
    );
    let expected_ids = [11, 12, 13, 14, 15];
    for (question, expected_id) in Question::ALL.into_iter().zip(expected_ids) {
        let query_id = direct.query_id(question)?;
        assert_eq!(query_id.get(), expected_id);
        assert!(
            direct
                .definitions()
                .iter()
                .any(|definition| definition.id() == query_id)
        );
    }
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
    }
    assert_eq!(ailib01::SUBJECT, Subject::Instances);
    assert_eq!(ailib01::QUESTIONS, Question::ALL);
    let registered = ailib01::register(schema)?;
    assert_eq!(registered.definitions().len(), Question::ALL.len());
    Ok(())
}

fn assert_instance_catalog_metadata(
    pack: &InventoryPack<'_>,
    question: Question,
    documentation: library::QuestionDocumentation,
    columns: &[(&'static str, Q03ScalarType, bool)],
) -> TestResult {
    let definition = pack
        .definitions()
        .iter()
        .find(|definition| definition.name().ends_with(documentation.stable_name))
        .ok_or_else(|| std::io::Error::other("named instance question is missing"))?;
    let example = definition.examples().first().ok_or_else(|| {
        std::io::Error::other("named instance question has no documented example")
    })?;
    let result_schema = columns
        .iter()
        .map(|(name, scalar, nullable)| {
            let scalar_name = match scalar {
                Q03ScalarType::Text => "TEXT",
                Q03ScalarType::Integer => "INTEGER",
                Q03ScalarType::Boolean => "BOOLEAN",
                Q03ScalarType::TimestampMillis => "TIMESTAMP_MILLIS",
            };
            format!(
                "{name} {scalar_name} {}",
                if *nullable { "NULL" } else { "NOT NULL" }
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    assert!(
        example
            .description
            .contains("Native kind: aws::ec2::instance")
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
            .contains(&format!("SQL result schema: {result_schema}."))
    );
    if question == Question::ByState {
        assert!(documentation.eligibility.contains("observed absent field"));
        assert!(documentation.eligibility.contains("NULL state group"));
        assert_eq!(columns[2], ("state", Q03ScalarType::Text, true));
    }
    Ok(())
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

#[test]
fn unsupported_instance_detail_cannot_be_projected_as_successful_evidence() -> FixtureResult {
    let fixture = fixture()?;
    let capture = fixture.capture();
    let mut resources = capture.resources().to_vec();
    let first = resources
        .first_mut()
        .ok_or_else(|| std::io::Error::other("instance fixture has no resource"))?;
    let key = first.key().clone();
    let record = first.record().clone();
    *first = CapturedResource::new(key, record, CapturedDetail::Unsupported);
    let unsupported = CapturedQuestionFixture::two_account(
        Subject::Instances,
        capture.schemas().to_vec(),
        capture.subject_fields().to_vec(),
        resources,
        0xA11B_01FF,
    )?;
    assert!(matches!(
        unsupported.project(Subject::Instances),
        Err(library::projection::ProjectionError::UnsupportedDetail),
    ));
    Ok(())
}

#[tokio::test]
async fn unknown_scope_is_rejected_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib01::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    assert!(library.pack(Subject::Instances).is_some());
    let baseline = fixture.project(Subject::Instances)?.into_parts();
    assert_coverage_flags(&baseline.1, None, None, true);
    assert_coverage_flags(&baseline.1, Some(ACCOUNT_A), Some(EAST), true);
    assert_coverage_flags(&baseline.1, Some("333333333333"), None, false);

    assert_rows(
        run_library(
            &library,
            Question::CountByAccount,
            &baseline.0,
            &baseline.1,
            Some(ACCOUNT_A),
            None,
        )
        .await?,
        Question::CountByAccount,
        vec![row(vec![text(ACCOUNT_A), integer(5)])],
    )?;

    let adverse = fixture
        .without_coverage_at(ACCOUNT_A, EAST)?
        .project(Subject::Instances)?
        .into_parts();
    assert_coverage_flags(&adverse.1, None, None, false);
    assert_coverage_flags(&adverse.1, Some(ACCOUNT_A), Some(EAST), false);
    assert_coverage_flags(&adverse.1, Some(ACCOUNT_A), Some(WEST), true);
    assert_coverage_flags(&adverse.1, Some(ACCOUNT_B), None, true);
    assert_coverage_flags(&adverse.1, Some(ACCOUNT_B), Some(EAST), true);
    assert_coverage_flags(&adverse.1, Some(ACCOUNT_B), Some(WEST), true);
    assert_coverage_flags(&adverse.1, Some("333333333333"), None, false);
    for question in Question::ALL {
        assert!(matches!(
            run_library(&library, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(&direct, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_library(
            &library,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_A),
            Some(EAST)
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete),
    ));
    assert_rows(
        run_library(
            &library,
            Question::CountByAccount,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_A),
            Some(WEST),
        )
        .await?,
        Question::CountByAccount,
        vec![row(vec![text(ACCOUNT_A), integer(1)])],
    )?;
    assert_rows(
        run_library(
            &library,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_A),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![text(ACCOUNT_A), text(WEST), text("i-a5")])],
    )?;
    assert_rows(
        run_library(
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
        run_library(
            &library,
            Question::Identifiers,
            &adverse.0,
            &adverse.1,
            Some(ACCOUNT_B),
            Some(EAST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![text(ACCOUNT_B), text(EAST), text("i-b0")])],
    )?;
    assert_rows(
        run_library(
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
            row(vec![text(ACCOUNT_B), text(WEST), text("i-b1")]),
            row(vec![text(ACCOUNT_B), text(WEST), text("i-b2")]),
        ],
    )?;
    assert_rows(
        run_library(
            &library,
            Question::Identifiers,
            &baseline.0,
            &baseline.1,
            Some(ACCOUNT_A),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![text(ACCOUNT_A), text(WEST), text("i-a5")])],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::Instances)?
        .into_parts();
    assert_coverage_flags(&recovered.1, None, None, true);
    assert_coverage_flags(&recovered.1, Some(ACCOUNT_A), Some(EAST), true);
    assert_coverage_flags(&recovered.1, Some("333333333333"), None, false);
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_library(&library, question, &recovered.0, &recovered.1, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(&direct, question, &recovered.0, &recovered.1, None, None).await?,
            question,
            rows,
        )?;
    }

    let repeated_fixture = fixture.permuted(0xA11B_0102, true)?;
    let captured = repeated_fixture.capture().resources();
    assert_eq!(captured.len(), fixture.capture().resources().len() + 1);
    let repeated_key = captured
        .last()
        .ok_or_else(|| std::io::Error::other("repeated capture has no resource"))?
        .key();
    assert_eq!(
        captured
            .iter()
            .filter(|row| row.key() == repeated_key)
            .count(),
        2
    );
    let repeated = repeated_fixture.project(Subject::Instances)?.into_parts();
    assert_coverage_flags(&repeated.1, None, None, true);
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_library(&library, question, &repeated.0, &repeated.1, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(&direct, question, &repeated.0, &repeated.1, None, None).await?,
            question,
            rows,
        )?;
    }

    let mut conflicting_rows = fixture.capture().resources().to_vec();
    conflicting_rows.push(resource(
        ACCOUNT_A,
        EAST,
        "i-a1",
        Some("terminated"),
        CapturedDetail::Complete,
    )?);
    let conflicting = CapturedInventory::new(
        fixture.capture().contract().clone(),
        fixture.capture().schemas().to_vec(),
        fixture.capture().subject_fields().to_vec(),
        fixture.capture().scopes().to_vec(),
        conflicting_rows,
    )?;
    assert!(matches!(
        CapturedProjection::project(&conflicting, Subject::Instances),
        Err(ProjectionError::ConflictingIdentity)
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(8))]

    #[test]
    fn seeded_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let base = fixture.project(Subject::Instances).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Instances).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let library = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            if library.pack(Subject::Instances).is_none() {
                return Err(TestCaseError::fail("instances pack not registered"));
            }
            let pack = ailib01::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let (_, rows) = expected(question);
                let before = run_pack(&pack, question, &base.0, &base.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&pack, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed = run_library(&library, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
