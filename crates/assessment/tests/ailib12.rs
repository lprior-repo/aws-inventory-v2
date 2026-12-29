#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, LibraryRunError, Question, ailib12,
        projection::{
            CapturedDetail, CapturedResource, DetailMissingReason, Subject, SubjectFieldPath,
        },
    },
    q03::{EvalRow, Scalar, ScalarType as Q03ScalarType, SnapshotSchema},
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Kind, KindSchema, Region, ResourceId, ResourceKey, ScalarType},
    record::FieldId,
};
use proptest::prelude::*;
use std::{error::Error, sync::Arc};

#[path = "../test_support/ailib_common.rs"]
mod ailib_common;
#[path = "../test_support/inventory_questions.rs"]
mod inventory_questions;

use ailib_common::{
    assert_rows, expected_name, expected_schema, run_consumer, run_pack, text_record,
};
use inventory_questions::{CapturedQuestionFixture, FixtureResult};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";
const EAST: &str = "us-east-1";
const WEST: &str = "us-west-2";
const KIND: &str = "AWS::Lambda::Function";
const STATE_FIELD_ID: u32 = 26_130;

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("function")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(26_130)?],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Functions.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog Lambda function kind differs from production native kind",
        )
        .into());
    }
    let field = FieldId::new(STATE_FIELD_ID)?;
    if catalog.catalog().field_name(field)? != "State" {
        return Err(
            std::io::Error::other("catalog field ID does not identify Lambda State").into(),
        );
    }
    let path = vec![field];
    if !schema
        .columns()
        .iter()
        .any(|column| column.path() == path.as_slice() && column.scalar() == ScalarType::Text)
    {
        return Err(std::io::Error::other("catalog has no text Lambda State field").into());
    }
    Ok((schema, path))
}

fn resource(
    account: &str,
    region: &str,
    arn: &str,
    state: &str,
    state_path: &[FieldId],
    detail: CapturedDetail,
) -> TestResult<CapturedResource> {
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(KIND)?,
        id: ResourceId::parse(arn)?,
    };
    Ok(CapturedResource::new(
        key,
        text_record(state_path, Some(state), "function state path is empty")?,
        detail,
    ))
}

fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, state_path) = native_schema()?;
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            "arn:aws:lambda:us-east-1:111111111111:function:alpha",
            "Active",
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            "arn:aws:lambda:us-east-1:111111111111:function:beta",
            "Pending",
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "arn:aws:lambda:us-west-2:222222222222:function:gamma",
            "Active",
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            "arn:aws:lambda:us-west-2:222222222222:function:delta",
            "Failed",
            &state_path,
            CapturedDetail::Complete,
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Functions,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Functions, state_path)],
        rows,
        0xA11B_1212,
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
    let arn_a1 = "arn:aws:lambda:us-east-1:111111111111:function:alpha";
    let arn_a2 = "arn:aws:lambda:us-east-1:111111111111:function:beta";
    let arn_b1 = "arn:aws:lambda:us-west-2:222222222222:function:delta";
    let arn_b2 = "arn:aws:lambda:us-west-2:222222222222:function:gamma";
    match question {
        Question::Identifiers => (
            vec!["account_id", "region", "resource_id"],
            vec![
                row(vec![text(ACCOUNT_A), text(EAST), text(arn_a1)]),
                row(vec![text(ACCOUNT_A), text(EAST), text(arn_a2)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(arn_b1)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(arn_b2)]),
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
                    text("Active"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("Pending"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("Active"),
                    integer(1),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("Failed"),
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
                    text(arn_a2),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text("arn:aws:lambda:us-west-2:222222222222:function:gamma"),
                    text("decode_failed"),
                ]),
            ],
        ),
    }
}

#[tokio::test]
async fn all_five_function_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let projection = fixture.project(Subject::Functions)?.into_parts();
    let direct = ailib12::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;

    assert_eq!(direct.subject(), Subject::Functions);
    assert_eq!(direct.definitions().len(), 5);
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib12.identifiers",
            "ailib12.count_by_account",
            "ailib12.count_by_region",
            "ailib12.by_state",
            "ailib12.missing_details",
        ]
    );
    assert_eq!(
        direct
            .definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [121, 122, 123, 124, 125]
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
        assert!(definition.sql().contains("account_id = $1"));
        assert!(definition.sql().contains("region = $2"));
        assert!(definition.sql().contains("kind = $3"));
        assert!(definition.examples().iter().any(|example| {
            example.label == "catalog-contract-v1"
                && example
                    .description
                    .contains("Native kind: aws::lambda::function")
                && example.description.contains("Input units:")
                && example.description.contains("Eligibility:")
                && example.description.contains("SQL result schema:")
        }));
    }
    assert_eq!(ailib12::SUBJECT, Subject::Functions);
    assert_eq!(ailib12::QUESTIONS, Question::ALL);
    assert_eq!(
        ailib12::register(&schema)?.definitions().len(),
        Question::ALL.len()
    );

    for question in Question::ALL {
        let documentation = direct.documentation(question);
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
        let (_, rows) = expected(question);
        assert_rows(
            run_pack(&direct, question, &projection, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_consumer(
                &library,
                Subject::Functions,
                question,
                &projection,
                None,
                None,
            )
            .await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn missing_function_scope_is_unknown_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib12::new(&schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Functions)?.into_parts();

    assert_rows(
        run_consumer(
            &library,
            Subject::Functions,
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
        .project(Subject::Functions)?
        .into_parts();
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(&library, Subject::Functions, question, &adverse, None, None).await,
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
            Subject::Functions,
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
            Subject::Functions,
            Question::Identifiers,
            &adverse,
            Some(ACCOUNT_A),
            Some(WEST)
        )
        .await,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    assert!(matches!(
        run_consumer(
            &library,
            Subject::Functions,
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
            &library,
            Subject::Functions,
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
            Subject::Functions,
            Question::Identifiers,
            &adverse,
            Some(ACCOUNT_B),
            Some(WEST),
        )
        .await?,
        Question::Identifiers,
        vec![
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("arn:aws:lambda:us-west-2:222222222222:function:delta"),
            ]),
            row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("arn:aws:lambda:us-west-2:222222222222:function:gamma"),
            ]),
        ],
    )?;

    let recovered = fixture
        .recovered()
        .project(Subject::Functions)?
        .into_parts();
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_consumer(
                &library,
                Subject::Functions,
                question,
                &recovered,
                None,
                None,
            )
            .await?,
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
    fn seeded_reorder_and_identity_repeat_preserve_function_answers(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Functions).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Functions).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let library = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let direct = ailib12::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question).1;
                let before = run_pack(&direct, question, &baseline, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&direct, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumed = run_consumer(&library, Subject::Functions, question, &permuted, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(before, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(after, question, rows.clone()).map_err(|error| TestCaseError::fail(error.to_string()))?;
                assert_rows(consumed, question, rows).map_err(|error| TestCaseError::fail(error.to_string()))?;
            }
                    Ok::<(), TestCaseError>(())
        })?;
    }
}
