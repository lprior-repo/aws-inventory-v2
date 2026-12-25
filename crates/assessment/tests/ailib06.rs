use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib06,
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
const KIND: &str = "AWS::EC2::EIP";
const ASSOCIATION_ID: u32 = 1_848;
const INSTANCE_ID: u32 = 13_214;
const NETWORK_INTERFACE_ID: u32 = 17_307;

fn native_schema() -> TestResult<(Arc<KindSchema>, FieldId, FieldId, FieldId)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("eip")?,
        vec![
            inventory_core::inventory::Column::new(
                vec![FieldId::new(ASSOCIATION_ID)?],
                ScalarType::Text,
            )?,
            inventory_core::inventory::Column::new(
                vec![FieldId::new(INSTANCE_ID)?],
                ScalarType::Text,
            )?,
            inventory_core::inventory::Column::new(
                vec![FieldId::new(NETWORK_INTERFACE_ID)?],
                ScalarType::Text,
            )?,
        ],
    )?);
    let association_id = FieldId::new(ASSOCIATION_ID)?;
    let instance_id = FieldId::new(INSTANCE_ID)?;
    let network_interface_id = FieldId::new(NETWORK_INTERFACE_ID)?;
    for (field, expected_name) in [
        (association_id, "AssociationId"),
        (instance_id, "InstanceId"),
        (network_interface_id, "NetworkInterfaceId"),
    ] {
        if catalog.catalog().field_name(field)? != expected_name {
            return Err(std::io::Error::other(format!(
                "catalog field ID does not identify {expected_name}"
            ))
            .into());
        }
        if !schema.columns().iter().any(|column| {
            column.path() == std::slice::from_ref(&field) && column.scalar() == ScalarType::Text
        }) {
            return Err(std::io::Error::other(format!(
                "pinned EIP schema has no text {expected_name} field"
            ))
            .into());
        }
    }
    Ok((schema, association_id, instance_id, network_interface_id))
}

fn address_record(
    paths: (FieldId, FieldId, FieldId),
    association_id: Option<&str>,
    instance_id: Option<&str>,
    network_interface_id: Option<&str>,
) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(1024, 16, 4)?;
    builder.begin_map(None)?;
    for (field, value) in [
        (paths.0, association_id),
        (paths.1, instance_id),
        (paths.2, network_interface_id),
    ] {
        if let Some(value) = value {
            builder.scalar(Some(KeyRef::Field(field)), ValueRef::Text(value))?;
        }
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    id: &str,
    paths: (FieldId, FieldId, FieldId),
    association_id: Option<&str>,
    instance_id: Option<&str>,
    network_interface_id: Option<&str>,
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(id)?,
    };
    Ok(CapturedResource::new(
        key,
        address_record(paths, association_id, instance_id, network_interface_id)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, association_path, instance_path, network_interface_path) = native_schema()?;
    let paths = (association_path, instance_path, network_interface_path);
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            "198.51.100.10",
            paths,
            Some("eipassoc-a1"),
            Some("i-a1"),
            None,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "198.51.100.11",
            paths,
            None,
            None,
            None,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            WEST,
            "198.51.100.12",
            paths,
            Some("eipassoc-a2"),
            Some("i-a2"),
            None,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "198.51.100.20",
            paths,
            Some("eipassoc-b1"),
            None,
            Some("eni-b1"),
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "198.51.100.21",
            paths,
            None,
            None,
            None,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "198.51.100.22",
            paths,
            None,
            None,
            None,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "198.51.100.13",
            paths,
            None,
            Some("i-a3"),
            None,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            WEST,
            "198.51.100.14",
            paths,
            None,
            None,
            Some("eni-a4"),
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "198.51.100.15",
            paths,
            Some("eipassoc-a5"),
            None,
            None,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "198.51.100.23",
            paths,
            None,
            Some("i-b3"),
            None,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Addresses,
        vec![schema],
        vec![SubjectFieldPath::eip_association(
            vec![association_path],
            vec![instance_path],
            vec![network_interface_path],
        )],
        rows,
        0xA11B_0601,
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
                row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.10")]),
                row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.11")]),
                row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.13")]),
                row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.15")]),
                row(vec![text(ACCOUNT_A), text(WEST), text("198.51.100.12")]),
                row(vec![text(ACCOUNT_A), text(WEST), text("198.51.100.14")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.20")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.21")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.22")]),
                row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.23")]),
            ],
        ),
        Question::CountByAccount => (
            vec!["account_id", "resource_count"],
            vec![
                row(vec![text(ACCOUNT_A), integer(6)]),
                row(vec![text(ACCOUNT_B), integer(4)]),
            ],
        ),
        Question::CountByRegion => (
            vec!["region", "resource_count"],
            vec![
                row(vec![text(EAST), integer(4)]),
                row(vec![text(WEST), integer(6)]),
            ],
        ),
        Question::ByState => (
            vec!["account_id", "region", "state", "resource_count"],
            vec![
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("associated"),
                    integer(3),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("unassociated"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(WEST),
                    text("associated"),
                    integer(2),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("associated"),
                    integer(2),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("unassociated"),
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
                    text(WEST),
                    text("198.51.100.12"),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("198.51.100.22"),
                    text("decode_failed"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("198.51.100.23"),
                    text("truncated"),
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
                (_, "resource_count") => (Q03ScalarType::Integer, false),
                ("state", "state") => (Q03ScalarType::Text, true),
                ("missing", "detail_missing_reason") => (Q03ScalarType::Text, true),
                _ => (Q03ScalarType::Text, false),
            };
            (name, scalar_type, nullable)
        })
        .collect()
}

fn assert_rows(outcome: QueryOutcome, question: Question, rows: Vec<EvalRow>) -> TestResult {
    let (expected_columns, _) = expected(question);
    let expected_schema = expected_schema(question);
    match outcome {
        QueryOutcome::Complete {
            columns,
            rows: actual_rows,
            ..
        } => {
            assert_eq!(
                columns
                    .iter()
                    .map(|column| column.name.as_str())
                    .collect::<Vec<_>>(),
                expected_columns
            );
            assert_eq!(
                columns
                    .iter()
                    .map(|column| (column.name.as_str(), column.scalar_type))
                    .collect::<Vec<_>>(),
                expected_schema
                    .iter()
                    .map(|(name, scalar, _)| (*name, *scalar))
                    .collect::<Vec<_>>()
            );
            assert_eq!(actual_rows, rows);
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

fn assert_definition_metadata(description: &str, question: Question) {
    let documentation = question.documentation_for(Subject::Addresses);
    let schema = documentation
        .result_schema
        .iter()
        .map(|column| {
            let nullability = if column.nullable { "NULL" } else { "NOT NULL" };
            format!(
                "{} {} {}",
                column.name,
                column.scalar_type.to_ascii_uppercase(),
                nullability
            )
        })
        .collect::<Vec<_>>()
        .join(", ");
    assert_eq!(
        description,
        format!(
            "Native kind: {}; Input units: {}; Eligibility: {}; SQL result schema: {}.",
            Subject::Addresses.native_kind(),
            documentation.input_units,
            documentation.eligibility,
            schema,
        )
    );
}

fn assert_registration(direct: &InventoryPack<'_>, registered: &InventoryPack<'_>) -> TestResult {
    assert_eq!(direct.subject(), Subject::Addresses);
    assert_eq!(direct.definitions().len(), Question::ALL.len());
    assert_eq!(registered.definitions().len(), Question::ALL.len());
    assert_eq!(ailib06::SUBJECT, Subject::Addresses);
    assert_eq!(ailib06::QUESTIONS, Question::ALL);
    let names = vec![
        "ailib06.identifiers",
        "ailib06.count_by_account",
        "ailib06.count_by_region",
        "ailib06.by_state",
        "ailib06.missing_details",
    ];
    let ids = vec![61, 62, 63, 64, 65];
    for pack in [direct, registered] {
        assert_eq!(
            pack.definitions()
                .iter()
                .map(|definition| definition.name())
                .collect::<Vec<_>>(),
            names
        );
        assert_eq!(
            pack.definitions()
                .iter()
                .map(|definition| definition.id().get())
                .collect::<Vec<_>>(),
            ids
        );
    }
    for (definition, question) in direct.definitions().iter().zip(Question::ALL) {
        assert_eq!(definition.parameters().len(), 3);
        assert!(definition.sql().contains("inventory_resources"));
        assert!(
            definition.sql().contains("$1")
                && definition.sql().contains("$2")
                && definition.sql().contains("$3")
        );
        let example = definition.examples().first().ok_or_else(|| {
            std::io::Error::other("named address query is missing catalog documentation")
        })?;
        assert_definition_metadata(&example.description, question);
    }
    Ok(())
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
            Subject::Addresses,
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
async fn all_five_address_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let projection = fixture.project(Subject::Addresses)?.into_parts();
    let direct = ailib06::new(&schema)?;
    let registered = ailib06::register(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let consumer = library
        .pack(Subject::Addresses)
        .ok_or_else(|| std::io::Error::other("address pack not registered"))?;

    assert_registration(&direct, &registered)?;
    assert_eq!(
        consumer
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>()
    );
    assert_eq!(
        consumer
            .definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        direct
            .definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>()
    );
    for question in Question::ALL {
        let documentation = direct.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("associated"));
            assert!(documentation.eligibility.contains("unassociated"));
            assert!(documentation.eligibility.contains("complete"));
        }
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
        assert_eq!(
            schema.iter().map(|column| column.0).collect::<Vec<_>>(),
            expected(question).0
        );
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
async fn unknown_scope_is_rejected_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib06::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Addresses)?.into_parts();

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
        vec![row(vec![text(ACCOUNT_A), integer(6)])],
    )?;

    let adverse = fixture
        .without_coverage_at(ACCOUNT_A, WEST)?
        .project(Subject::Addresses)?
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
    assert!(matches!(
        run_consumer(
            &library,
            Question::Identifiers,
            &adverse,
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
            &adverse,
            Some(ACCOUNT_B),
            None,
        )
        .await?,
        Question::CountByAccount,
        vec![row(vec![text(ACCOUNT_B), integer(4)])],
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
        vec![
            row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.20")]),
            row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.21")]),
            row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.22")]),
            row(vec![text(ACCOUNT_B), text(WEST), text("198.51.100.23")]),
        ],
    )?;
    assert_rows(
        run_consumer(
            &library,
            Question::CountByRegion,
            &adverse,
            Some(ACCOUNT_A),
            Some(EAST),
        )
        .await?,
        Question::CountByRegion,
        vec![row(vec![text(EAST), integer(4)])],
    )?;
    assert_rows(
        run_consumer(
            &library,
            Question::Identifiers,
            &adverse,
            Some(ACCOUNT_A),
            Some(EAST),
        )
        .await?,
        Question::Identifiers,
        vec![
            row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.10")]),
            row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.11")]),
            row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.13")]),
            row(vec![text(ACCOUNT_A), text(EAST), text("198.51.100.15")]),
        ],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::Addresses)?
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
    #![proptest_config(ProptestConfig::with_cases(8))]

    #[test]
    fn seeded_reorder_and_identity_repeat_preserve_every_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Addresses).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Addresses).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let pack = ailib06::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let library = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question).1;
                let before = run_pack(&pack, question, &baseline, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&pack, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed = run_consumer(&library, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
