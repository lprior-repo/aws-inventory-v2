use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib08,
        projection::{
            CapturedDetail, CapturedInventory, CapturedProjection, CapturedResource,
            DetailMissingReason, ProjectionError, Subject, SubjectFieldPath,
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
const KIND: &str = "AWS::ElasticLoadBalancing::LoadBalancer";
const ARN_A1: &str =
    "arn:aws:elasticloadbalancing:us-east-1:111111111111:loadbalancer/app/alpha/0123456789abcdef";
const ARN_A2: &str =
    "arn:aws:elasticloadbalancing:us-east-1:111111111111:loadbalancer/net/bravo/1123456789abcdef";
const ARN_B1: &str =
    "arn:aws:elasticloadbalancing:us-east-1:222222222222:loadbalancer/app/charlie/2123456789abcdef";
const ARN_B2: &str =
    "arn:aws:elasticloadbalancing:us-west-2:222222222222:loadbalancer/net/delta/3123456789abcdef";

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("load_balancer")?,
        vec![
            inventory_core::inventory::Column::new(vec![FieldId::new(15_178)?], ScalarType::Text)?,
            inventory_core::inventory::Column::new(
                vec![FieldId::new(26_130)?, FieldId::new(4_497)?],
                ScalarType::Text,
            )?,
        ],
    )?);
    let named_path = |names: &[&str]| {
        schema.columns().iter().find_map(|column| {
            let matches_names =
                column.path().len() == names.len()
                    && column.path().iter().zip(names).all(|(field, name)| {
                        catalog.catalog().field_name(*field).ok() == Some(*name)
                    });
            (matches_names && column.scalar() == ScalarType::Text).then(|| column.path().to_vec())
        })
    };
    let arn_path = named_path(&["LoadBalancerArn"])
        .ok_or_else(|| std::io::Error::other("catalog has no direct text LoadBalancerArn field"))?;
    let state_path = named_path(&["State", "Code"]).ok_or_else(|| {
        std::io::Error::other("catalog has no nested text LoadBalancer.State.Code field")
    })?;
    if schema.kind().as_str() != Subject::LoadBalancers.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog load-balancer kind differs from the production subject kind",
        )
        .into());
    }
    Ok((schema, arn_path, state_path))
}

fn load_balancer_record(
    arn: &str,
    state: &str,
    arn_path: &[FieldId],
    state_path: &[FieldId],
) -> TestResult<Record> {
    let arn_field = arn_path
        .first()
        .ok_or_else(|| std::io::Error::other("load-balancer ARN path is empty"))?;
    let [state_field, code_field] = state_path else {
        return Err(std::io::Error::other("load-balancer state path is not State.Code").into());
    };
    let mut builder = RecordBuilder::new(2048, 16, 8)?;
    builder.begin_map(None)?;
    builder.scalar(Some(KeyRef::Field(*arn_field)), ValueRef::Text(arn))?;
    builder.begin_map(Some(KeyRef::Field(*state_field)))?;
    builder.scalar(Some(KeyRef::Field(*code_field)), ValueRef::Text(state))?;
    builder.end()?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    id: &str,
    state: &str,
    detail: CapturedDetail,
    arn_path: &[FieldId],
    state_path: &[FieldId],
) -> TestResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(id)?,
    };
    Ok(CapturedResource::new(
        key,
        load_balancer_record(id, state, arn_path, state_path)?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, arn_path, state_path) = native_schema()?;
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A1,
            "active",
            CapturedDetail::Complete,
            &arn_path,
            &state_path,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            ARN_A2,
            "provisioning",
            CapturedDetail::Missing(DetailMissingReason::Truncated),
            &arn_path,
            &state_path,
        )?,
        resource(
            ACCOUNT_B,
            EAST,
            ARN_B1,
            "active",
            CapturedDetail::Complete,
            &arn_path,
            &state_path,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            ARN_B2,
            "active",
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
            &arn_path,
            &state_path,
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::LoadBalancers,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::LoadBalancers, state_path)],
        rows,
        0xA11B_0808,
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

fn expected(question: Question) -> (Vec<&'static str>, Vec<EvalRow>) {
    match question {
        Question::Identifiers => (
            vec!["account_id", "region", "resource_id"],
            vec![
                row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A1)]),
                row(vec![text(ACCOUNT_A), text(EAST), text(ARN_A2)]),
                row(vec![text(ACCOUNT_B), text(EAST), text(ARN_B1)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B2)]),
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
                    text("active"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("provisioning"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(EAST),
                    text("active"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("active"),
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
                    text(ARN_A2),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(ARN_B2),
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
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            assert_eq!(
                columns
                    .iter()
                    .map(|column| (column.name.as_str(), column.scalar_type))
                    .collect::<Vec<_>>(),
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
            Subject::LoadBalancers,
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
async fn all_five_load_balancer_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let projection = fixture.project(Subject::LoadBalancers)?.into_parts();
    let direct = ailib08::register(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let _consumer = library
        .pack(Subject::LoadBalancers)
        .ok_or_else(|| std::io::Error::other("load-balancer pack not registered"))?;

    assert_eq!(direct.subject(), Subject::LoadBalancers);
    assert_eq!(direct.definitions().len(), 5);
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib08.identifiers",
            "ailib08.count_by_account",
            "ailib08.count_by_region",
            "ailib08.by_state",
            "ailib08.missing_details",
        ]
    );
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [81, 82, 83, 84, 85]
    );
    assert_eq!(ailib08::SUBJECT, Subject::LoadBalancers);
    assert_eq!(ailib08::QUESTIONS, Question::ALL);
    for definition in direct.definitions() {
        assert_eq!(definition.parameters().len(), 3);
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
            .ok_or_else(|| std::io::Error::other("load-balancer query has no catalog example"))?;
        assert!(
            example
                .description
                .contains(Subject::LoadBalancers.native_kind())
        );
        assert!(example.description.contains("account_id: UTF-8"));
        assert!(example.description.contains("Eligibility:"));
        assert!(example.description.contains("SQL result schema:"));
    }

    for question in Question::ALL {
        let documentation = direct.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(!documentation.eligibility.is_empty());
        if question == Question::Identifiers {
            assert!(documentation.input_units.contains("LoadBalancerArn"));
        }
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("State.Code"));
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
        assert_eq!(
            documentation
                .result_schema
                .iter()
                .map(|column| column.name)
                .collect::<Vec<_>>(),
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
async fn missing_load_balancer_scope_is_unknown_without_cross_account_results_and_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib08::new(&schema)?;
    let consumer = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::LoadBalancers)?.into_parts();
    assert_rows(
        run_consumer(
            &consumer,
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
        .project(Subject::LoadBalancers)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(&consumer, question, &adverse, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(&direct, question, &adverse, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    assert!(matches!(
        run_consumer(
            &consumer,
            Question::Identifiers,
            &adverse,
            Some(ACCOUNT_A),
            None
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert!(matches!(
        run_consumer(
            &consumer,
            Question::Identifiers,
            &baseline,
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
            &consumer,
            Question::Identifiers,
            &adverse,
            Some(ACCOUNT_B),
            Some(EAST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![text(ACCOUNT_B), text(EAST), text(ARN_B1)])],
    )?;
    assert_rows(
        run_consumer(
            &consumer,
            Question::Identifiers,
            &adverse,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![row(vec![text(ACCOUNT_B), text(WEST), text(ARN_B2)])],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::LoadBalancers)?
        .into_parts();
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_consumer(&consumer, question, &recovered, None, None).await?,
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

#[test]
fn external_conflicting_payload_repeat_is_rejected_without_projection_rows() -> TestResult {
    let fixture = fixture()?;
    let (_, arn_path, state_path) = native_schema()?;
    let mut rows = fixture.capture().resources().to_vec();
    rows.push(resource(
        ACCOUNT_A,
        EAST,
        ARN_A1,
        "inactive",
        CapturedDetail::Complete,
        &arn_path,
        &state_path,
    )?);
    let capture = CapturedInventory::new(
        fixture.capture().contract().clone(),
        fixture.capture().schemas().to_vec(),
        fixture.capture().subject_fields().to_vec(),
        fixture.capture().scopes().to_vec(),
        rows,
    )?;

    match CapturedProjection::project(&capture, Subject::LoadBalancers) {
        Err(ProjectionError::ConflictingIdentity) => Ok(()),
        Err(error) => Err(format!("unexpected projection rejection: {error}").into()),
        Ok(_) => Err("conflicting identity repeat produced projection rows".into()),
    }
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 8,
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_0808),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_reorder_and_identity_repeat_preserve_every_load_balancer_answer(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::LoadBalancers).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::LoadBalancers).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let pack = ailib08::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let consumer = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question).1;
                let direct = run_pack(&pack, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed = run_consumer(&consumer, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(direct, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
            for question in Question::ALL {
                let rows = expected(question).1;
                let baseline_result = run_pack(&pack, question, &baseline, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(baseline_result, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
            Ok::<(), TestCaseError>(())
        })?;
    }
}
