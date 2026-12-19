use inventory_assessment::query::{
    library::{
        self,
        projection::{CapturedDetail, CapturedResource, Projection, Subject, SubjectFieldPath},
    },
    q03::{self, EvalRow, QueryOutcome, Scalar},
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{AccountId, Kind, KindSchema, Region, ResourceId, ResourceKey, ScalarType},
    record::{FieldId, KeyRef, Record, RecordBuilder, ValueRef},
};
use proptest::prelude::*;
use std::{error::Error, sync::Arc};
use tokio_util::sync::CancellationToken;

#[macro_use]
#[path = "support/checks.rs"]
mod checks;
#[path = "../test_support/inventory_questions.rs"]
mod inventory_questions;

use inventory_questions::{CapturedQuestionFixture, FixtureResult};
use library::{Question, ailib03, projection::DetailMissingReason};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

const ACCOUNT_A: &str = "111111111111";
const ACCOUNT_B: &str = "222222222222";
const STATE_FIELD_ID: u32 = 26_130;

fn native_schema() -> FixtureResult<(Vec<Arc<KindSchema>>, Vec<SubjectFieldPath>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(Subject::Snapshots.catalog_kind())?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("snapshot")?,
        vec![inventory_core::inventory::Column::new(
            vec![FieldId::new(26_130)?],
            ScalarType::Text,
        )?],
    )?);
    let state = schema
        .columns()
        .iter()
        .find_map(|column| {
            let [field] = column.path() else {
                return None;
            };
            let exact_native_state = catalog.catalog().field_name(*field).ok() == Some("State");
            (column.scalar() == ScalarType::Text && exact_native_state).then_some(*field)
        })
        .ok_or_else(|| {
            std::io::Error::other("pinned EC2 snapshot schema has no text State field")
        })?;
    if state.value() != STATE_FIELD_ID {
        return Err("pinned EC2 snapshot State field ID changed".into());
    }
    Ok((
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Snapshots, vec![state])],
    ))
}

fn expected_catalog_schema(question: Question) -> &'static str {
    match question {
        Question::Identifiers => {
            "account_id TEXT NOT NULL, region TEXT NOT NULL, resource_id TEXT NOT NULL"
        }
        Question::CountByAccount => "account_id TEXT NOT NULL, resource_count INTEGER NOT NULL",
        Question::CountByRegion => "region TEXT NOT NULL, resource_count INTEGER NOT NULL",
        Question::ByState => {
            "account_id TEXT NOT NULL, region TEXT NOT NULL, state TEXT NULL, resource_count INTEGER NOT NULL"
        }
        Question::MissingDetails => {
            "account_id TEXT NOT NULL, region TEXT NOT NULL, resource_id TEXT NOT NULL, detail_missing_reason TEXT NULL"
        }
    }
}

fn expected_schema(question: Question) -> &'static [library::ResultColumn] {
    match question {
        Question::Identifiers => &[
            library::ResultColumn {
                name: "account_id",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "region",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "resource_id",
                scalar_type: "text",
                nullable: false,
            },
        ],
        Question::CountByAccount => &[
            library::ResultColumn {
                name: "account_id",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "resource_count",
                scalar_type: "integer",
                nullable: false,
            },
        ],
        Question::CountByRegion => &[
            library::ResultColumn {
                name: "region",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "resource_count",
                scalar_type: "integer",
                nullable: false,
            },
        ],
        Question::ByState => &[
            library::ResultColumn {
                name: "account_id",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "region",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "state",
                scalar_type: "text",
                nullable: true,
            },
            library::ResultColumn {
                name: "resource_count",
                scalar_type: "integer",
                nullable: false,
            },
        ],
        Question::MissingDetails => &[
            library::ResultColumn {
                name: "account_id",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "region",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "resource_id",
                scalar_type: "text",
                nullable: false,
            },
            library::ResultColumn {
                name: "detail_missing_reason",
                scalar_type: "text",
                nullable: true,
            },
        ],
    }
}

fn captured_snapshot(
    account: &str,
    region: &str,
    id: &str,
    state: Option<&str>,
    detail: CapturedDetail,
) -> FixtureResult<CapturedResource> {
    let field = FieldId::new(STATE_FIELD_ID)?;
    let mut builder = RecordBuilder::new(4096, 16, 8)?;
    builder.begin_map(None)?;
    if let Some(state) = state {
        builder.scalar(Some(KeyRef::Field(field)), ValueRef::Text(state))?;
    }
    builder.end()?;
    let record: Record = builder.finish()?;
    let key = ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(Subject::Snapshots.catalog_kind())?,
        id: ResourceId::parse(id)?,
    };
    Ok(CapturedResource::new(key, record, detail))
}

fn fixture(seed: u64) -> FixtureResult<CapturedQuestionFixture> {
    let (schemas, paths) = native_schema()?;
    let rows = vec![
        captured_snapshot(
            ACCOUNT_A,
            "us-east-1",
            "snap-a",
            Some("completed"),
            CapturedDetail::Complete,
        )?,
        captured_snapshot(
            ACCOUNT_A,
            "us-east-1",
            "snap-b",
            Some("pending"),
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
        captured_snapshot(
            ACCOUNT_A,
            "us-west-2",
            "snap-c",
            Some("completed"),
            CapturedDetail::Complete,
        )?,
        captured_snapshot(
            ACCOUNT_B,
            "us-east-1",
            "snap-a",
            Some("error"),
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        captured_snapshot(
            ACCOUNT_B,
            "us-east-1",
            "snap-e",
            None,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
        captured_snapshot(
            ACCOUNT_B,
            "us-east-1",
            "snap-f",
            None,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
    ];
    CapturedQuestionFixture::two_account(Subject::Snapshots, schemas, paths, rows, seed)
}

fn complete_rows(outcome: QueryOutcome, expected_columns: &[&str]) -> TestResult<Vec<EvalRow>> {
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            let names = columns
                .iter()
                .map(|column| column.name.as_str())
                .collect::<Vec<_>>();
            check_eq!(names, expected_columns);
            Ok(rows)
        }
        other => Err(format!("expected a complete offline inventory result, got {other:?}").into()),
    }
}

async fn run_question(
    pack: &library::InventoryPack<'_>,
    projection: &Projection,
    question: Question,
    expected_columns: &[&str],
) -> TestResult<Vec<EvalRow>> {
    let outcome = pack
        .run(
            question,
            projection.tables(),
            projection.coverage(),
            None,
            None,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    complete_rows(outcome, expected_columns)
}

async fn all_rows(
    pack: &library::InventoryPack<'_>,
    projection: &Projection,
) -> TestResult<Vec<Vec<EvalRow>>> {
    let mut results = Vec::new();
    for (question, columns) in [
        (
            Question::Identifiers,
            &["account_id", "region", "resource_id"][..],
        ),
        (
            Question::CountByAccount,
            &["account_id", "resource_count"][..],
        ),
        (Question::CountByRegion, &["region", "resource_count"][..]),
        (
            Question::ByState,
            &["account_id", "region", "state", "resource_count"][..],
        ),
        (
            Question::MissingDetails,
            &[
                "account_id",
                "region",
                "resource_id",
                "detail_missing_reason",
            ][..],
        ),
    ] {
        results.push(run_question(pack, projection, question, columns).await?);
    }
    Ok(results)
}

async fn consuming_library_rows(
    library: &library::InventoryLibrary<'_>,
    projection: &Projection,
) -> TestResult<Vec<Vec<EvalRow>>> {
    let mut results = Vec::new();
    for (question, columns) in [
        (
            Question::Identifiers,
            &["account_id", "region", "resource_id"][..],
        ),
        (
            Question::CountByAccount,
            &["account_id", "resource_count"][..],
        ),
        (Question::CountByRegion, &["region", "resource_count"][..]),
        (
            Question::ByState,
            &["account_id", "region", "state", "resource_count"][..],
        ),
        (
            Question::MissingDetails,
            &[
                "account_id",
                "region",
                "resource_id",
                "detail_missing_reason",
            ][..],
        ),
    ] {
        let outcome = library
            .run(
                Subject::Snapshots,
                question,
                projection.tables(),
                projection.coverage(),
                None,
                None,
                q03::QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await?;
        results.push(complete_rows(outcome, columns)?);
    }
    Ok(results)
}

fn expected(texts: &[&str]) -> EvalRow {
    EvalRow(
        texts
            .iter()
            .map(|value| Scalar::Text(Arc::from(*value)))
            .collect(),
    )
}

fn counted(first: &str, count: i64) -> EvalRow {
    EvalRow(vec![Scalar::Text(Arc::from(first)), Scalar::Integer(count)])
}

fn native_runtime() -> TestResult<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(Into::into)
}

#[tokio::test]
async fn snapshots_register_five_distinct_documented_offline_questions() -> TestResult {
    let schema = library::inventory_snapshot_schema()?;
    let pack = ailib03::new(&schema)?;
    check_eq!(pack.subject(), Subject::Snapshots);
    check_eq!(pack.definitions().len(), 5);
    check_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        vec![31, 32, 33, 34, 35]
    );
    check_eq!(ailib03::QUESTIONS, Question::ALL);
    let expected_names = [
        "ailib03.identifiers",
        "ailib03.count_by_account",
        "ailib03.count_by_region",
        "ailib03.by_state",
        "ailib03.missing_details",
    ];
    for (question, expected_name) in Question::ALL.into_iter().zip(expected_names) {
        let definition = pack
            .definitions()
            .iter()
            .find(|definition| definition.name() == expected_name)
            .ok_or_else(|| std::io::Error::other("snapshot question registration is missing"))?;
        check_eq!(definition.sql().contains("$1"), true);
        check_eq!(definition.sql().contains("$2"), true);
        check_eq!(definition.sql().contains("$3"), true);
        check_eq!(definition.parameters().len(), 3);
        check_eq!(
            definition
                .parameters()
                .iter()
                .map(|parameter| parameter.name.as_str())
                .collect::<Vec<_>>(),
            vec!["account_id", "region", "kind"]
        );
        check!(
            definition
                .parameters()
                .iter()
                .all(|parameter| parameter.value_type
                    == inventory_assessment::query::q07::NamedParameterType::Text)
        );
        check_eq!(
            definition.action(),
            &inventory_assessment::query::q07::QueryAction::ReadOnly
        );
        check!(definition.sql().contains("inventory_resources"));
        check_eq!(definition.examples().len(), 1);
        let example = definition
            .examples()
            .first()
            .ok_or_else(|| std::io::Error::other("snapshot query has no catalog example"))?;
        let catalog_description = &example.description;
        check!(catalog_description.contains(Subject::Snapshots.native_kind()));
        check!(catalog_description.contains("account_id: UTF-8"));
        check!(catalog_description.contains("Eligibility:"));
        check!(catalog_description.contains("SQL result schema:"));
        check!(catalog_description.contains(expected_catalog_schema(question)));
        let documentation = pack.documentation(question);
        check_eq!(
            documentation.stable_name,
            expected_name.trim_start_matches("ailib03.")
        );
        check!(documentation.input_units.contains("UTF-8"));
        check!(documentation.input_units.contains("region"));
        check!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            check!(
                documentation
                    .eligibility
                    .contains("unavailable values are excluded")
            );
        }
        let result_columns = expected_schema(question);
        check_eq!(documentation.result_schema, result_columns);
        check_eq!(
            definition
                .required_relations()
                .iter()
                .map(|relation| relation.as_str())
                .collect::<Vec<_>>(),
            vec![library::INVENTORY_RELATION]
        );
    }
    Ok(())
}

#[tokio::test]
async fn captured_snapshots_answer_all_five_questions_with_exact_rows() -> TestResult {
    let fixture = fixture(308_503)?;
    let projection = fixture.project(Subject::Snapshots)?;
    let pack = ailib03::new(projection.tables().schema())?;
    check_eq!(
        projection
            .coverage()
            .is_complete_for(Subject::Snapshots, None, None),
        true
    );

    check_eq!(
        run_question(
            &pack,
            &projection,
            Question::Identifiers,
            &["account_id", "region", "resource_id"]
        )
        .await?,
        vec![
            expected(&[ACCOUNT_A, "us-east-1", "snap-a"]),
            expected(&[ACCOUNT_A, "us-east-1", "snap-b"]),
            expected(&[ACCOUNT_A, "us-west-2", "snap-c"]),
            expected(&[ACCOUNT_B, "us-east-1", "snap-a"]),
            expected(&[ACCOUNT_B, "us-east-1", "snap-e"]),
            expected(&[ACCOUNT_B, "us-east-1", "snap-f"]),
        ],
    );
    check_eq!(
        run_question(
            &pack,
            &projection,
            Question::CountByAccount,
            &["account_id", "resource_count"]
        )
        .await?,
        vec![counted(ACCOUNT_A, 3), counted(ACCOUNT_B, 3)],
    );
    check_eq!(
        run_question(
            &pack,
            &projection,
            Question::CountByRegion,
            &["region", "resource_count"]
        )
        .await?,
        vec![counted("us-east-1", 5), counted("us-west-2", 1)],
    );
    check_eq!(
        run_question(
            &pack,
            &projection,
            Question::ByState,
            &["account_id", "region", "state", "resource_count"]
        )
        .await?,
        vec![
            EvalRow(vec![
                Scalar::Text(ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("completed".into()),
                Scalar::Integer(1)
            ]),
            EvalRow(vec![
                Scalar::Text(ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("pending".into()),
                Scalar::Integer(1)
            ]),
            EvalRow(vec![
                Scalar::Text(ACCOUNT_A.into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("completed".into()),
                Scalar::Integer(1)
            ]),
            EvalRow(vec![
                Scalar::Text(ACCOUNT_B.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("error".into()),
                Scalar::Integer(1)
            ]),
        ],
    );
    check_eq!(
        run_question(
            &pack,
            &projection,
            Question::MissingDetails,
            &[
                "account_id",
                "region",
                "resource_id",
                "detail_missing_reason"
            ]
        )
        .await?,
        vec![
            expected(&[ACCOUNT_A, "us-east-1", "snap-b", "not_captured"]),
            expected(&[ACCOUNT_B, "us-east-1", "snap-a", "decode_failed"]),
            expected(&[ACCOUNT_B, "us-east-1", "snap-e", "not_captured"]),
            expected(&[ACCOUNT_B, "us-east-1", "snap-f", "truncated"]),
        ],
    );

    let consumer = library::InventoryLibrary::new(projection.tables().schema())?;
    check_eq!(
        consuming_library_rows(&consumer, &projection).await?,
        all_rows(&pack, &projection).await?,
    );
    Ok(())
}

#[tokio::test]
async fn missing_snapshot_scope_is_unknown_and_success_recovers_without_stale_results() -> TestResult
{
    let baseline = fixture(3_085)?;
    let baseline_projection = baseline.project(Subject::Snapshots)?;
    let pack = ailib03::new(baseline_projection.tables().schema())?;
    let valid = run_question(
        &pack,
        &baseline_projection,
        Question::CountByAccount,
        &["account_id", "resource_count"],
    )
    .await?;
    let state_rows = run_question(
        &pack,
        &baseline_projection,
        Question::ByState,
        &["account_id", "region", "state", "resource_count"],
    )
    .await?;
    check!(!state_rows.contains(&EvalRow(vec![
        Scalar::Text(ACCOUNT_B.into()),
        Scalar::Text("us-east-1".into()),
        Scalar::Null,
        Scalar::Integer(1)
    ])));
    check_eq!(valid, vec![counted(ACCOUNT_A, 3), counted(ACCOUNT_B, 3)]);

    let adverse = baseline.without_coverage(ACCOUNT_B)?;
    let adverse_projection = adverse.project(Subject::Snapshots)?;
    check_eq!(
        adverse_projection
            .coverage()
            .is_complete_for(Subject::Snapshots, None, None),
        false
    );
    check_eq!(
        adverse_projection
            .coverage()
            .is_complete_for(Subject::Snapshots, Some(ACCOUNT_B), None),
        false
    );
    let consumer = library::InventoryLibrary::new(adverse_projection.tables().schema())?;
    assert_snapshots_reject_unknown_scope(&pack, &consumer, &adverse_projection).await?;
    assert_snapshot_scope_isolation(&pack, &baseline_projection, &adverse_projection).await?;

    let recovered_projection = baseline.recovered().project(Subject::Snapshots)?;
    check_eq!(
        all_rows(&pack, &recovered_projection).await?,
        all_rows(&pack, &baseline_projection).await?
    );
    Ok(())
}

async fn assert_snapshots_reject_unknown_scope(
    pack: &library::InventoryPack<'_>,
    consumer: &library::InventoryLibrary<'_>,
    projection: &Projection,
) -> TestResult {
    for question in Question::ALL {
        let rejected = pack
            .run(
                question,
                projection.tables(),
                projection.coverage(),
                None,
                None,
                q03::QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await;
        check!(matches!(
            rejected,
            Err(library::LibraryRunError::CoverageIncomplete)
        ));
        let consumer_rejected = consumer
            .run(
                Subject::Snapshots,
                question,
                projection.tables(),
                projection.coverage(),
                None,
                None,
                q03::QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await;
        check!(matches!(
            consumer_rejected,
            Err(library::LibraryRunError::CoverageIncomplete)
        ));
    }
    let scoped_rejected = pack
        .run(
            Question::Identifiers,
            projection.tables(),
            projection.coverage(),
            Some(ACCOUNT_B),
            None,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(matches!(
        scoped_rejected,
        Err(library::LibraryRunError::CoverageIncomplete)
    ));
    Ok(())
}

async fn assert_snapshot_scope_isolation(
    pack: &library::InventoryPack<'_>,
    baseline: &Projection,
    adverse: &Projection,
) -> TestResult {
    let unaffected = pack
        .run(
            Question::Identifiers,
            adverse.tables(),
            adverse.coverage(),
            Some(ACCOUNT_A),
            None,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    check_eq!(
        complete_rows(unaffected, &["account_id", "region", "resource_id"])?,
        vec![
            expected(&[ACCOUNT_A, "us-east-1", "snap-a"]),
            expected(&[ACCOUNT_A, "us-east-1", "snap-b"]),
            expected(&[ACCOUNT_A, "us-west-2", "snap-c"]),
        ]
    );
    let same_region = pack
        .run(
            Question::Identifiers,
            baseline.tables(),
            baseline.coverage(),
            Some(ACCOUNT_A),
            Some("us-east-1"),
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    check_eq!(
        complete_rows(same_region, &["account_id", "region", "resource_id"])?,
        vec![
            expected(&[ACCOUNT_A, "us-east-1", "snap-a"]),
            expected(&[ACCOUNT_A, "us-east-1", "snap-b"]),
        ]
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(308503),
        ..ProptestConfig::default()
    })]

    #[test]
    fn snapshot_row_permutations_and_exact_repeats_keep_every_query_set_stable(seed in any::<u64>()) {
        let fixture_result = fixture(seed);
        let result = match fixture_result {
            Ok(fixture) => {
                let mut runtime_result = native_runtime();
                match runtime_result.as_mut() {
                    Ok(runtime) => runtime.block_on(async {
                        let baseline = fixture.project(Subject::Snapshots)?;
                        let pack = ailib03::new(baseline.tables().schema())?;
                        let expected = all_rows(&pack, &baseline).await?;
                        for repeat in [false, true] {
                            let permuted = fixture.permuted(seed ^ 0xa11b_0003, repeat)?;
                            let projection = permuted.project(Subject::Snapshots)?;
                            if all_rows(&pack, &projection).await? != expected {
                                return Err("snapshot question rows changed after reorder or repeated identity".into());
                            }
                        }
                        Ok::<(), Box<dyn Error>>(())
                    }),
                    Err(error) => Err(Box::<dyn Error>::from(std::io::Error::other(error.to_string()))),
                }
            }
            Err(error) => Err(Box::<dyn Error>::from(std::io::Error::other(error.to_string()))),
        };
        match result {
            Ok(()) => {},
            Err(error) => return Err(TestCaseError::fail(error.to_string())),
        }
    }
}
