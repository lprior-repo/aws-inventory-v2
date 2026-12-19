use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib17,
        projection::{
            CapturedCoverage, CapturedDetail, CapturedInventory, CapturedProjection,
            CapturedResource, CapturedScope, CoverageFailure, DetailMissingReason, ProjectionError,
            Subject, SubjectFieldPath,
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
const KIND: &str = "AWS::Backup::BackupVault";
const VAULT_A_AVAILABLE: &str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-available";
const VAULT_A_CREATING: &str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-creating";
const VAULT_A_STATE_UNOBSERVED: &str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-state-unobserved";
const VAULT_B_FAILED: &str = "arn:aws:backup:us-west-2:222222222222:backup-vault:vault-b-failed";
const VAULT_B_UNKNOWN: &str = "arn:aws:backup:us-west-2:222222222222:backup-vault:vault-b-unknown";

fn backup_vault_state_field(catalog: &RuntimeCatalog<'_>) -> TestResult<FieldId> {
    let service = catalog
        .service_views()
        .iter()
        .find_map(|(name, service)| (*name == "backup").then_some(*service))
        .ok_or_else(|| std::io::Error::other("compiled catalog has no AWS Backup service"))?;
    let operation = service
        .operations()?
        .find_map(|candidate| match candidate {
            Ok(operation) if operation.name().ok() == Some("DescribeBackupVault") => {
                Some(Ok(operation))
            }
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .transpose()?
        .ok_or_else(|| std::io::Error::other("compiled catalog has no DescribeBackupVault"))?;
    let inventory_core::catalog::Target::Shape(output_index) = operation.output()? else {
        return Err(std::io::Error::other("DescribeBackupVault output is not a structure").into());
    };
    let output = service
        .shape(output_index)?
        .ok_or_else(|| std::io::Error::other("DescribeBackupVault output shape is missing"))?;
    if output.name()?.rsplit('#').next() != Some("DescribeBackupVaultOutput") {
        return Err(std::io::Error::other("DescribeBackupVault output shape changed").into());
    }
    let state = output
        .members()?
        .find_map(|candidate| match candidate {
            Ok(member) if member.name().ok() == Some("VaultState") => Some(Ok(member)),
            Ok(_) => None,
            Err(error) => Some(Err(error)),
        })
        .transpose()?
        .ok_or_else(|| std::io::Error::other("DescribeBackupVault output has no VaultState"))?;
    let inventory_core::catalog::Target::Shape(state_index) = state.target else {
        return Err(std::io::Error::other("VaultState target is not a modeled enum").into());
    };
    let state_shape = service
        .shape(state_index)?
        .ok_or_else(|| std::io::Error::other("VaultState shape is missing"))?;
    if state_shape.kind()? != "enum" {
        return Err(std::io::Error::other("VaultState target is not an enum").into());
    }
    for value in ["CREATING", "AVAILABLE", "FAILED"] {
        if !state_shape.accepts_enum_value(ValueRef::Text(value))? {
            return Err(
                std::io::Error::other("VaultState is missing a modeled lifecycle value").into(),
            );
        }
    }
    if catalog.catalog().field_name(state.id)? != "VaultState" {
        return Err(std::io::Error::other("VaultState member field ID is inconsistent").into());
    }
    Ok(state.id)
}

fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog = RuntimeCatalog::from_bytes(include_bytes!("../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let state_field = backup_vault_state_field(&catalog)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("backup_vault")?,
        vec![inventory_core::inventory::Column::new(
            vec![state_field],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Backups.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog backup-vault kind differs from production subject kind",
        )
        .into());
    }
    let state_path = schema
        .columns()
        .iter()
        .find_map(|column| {
            let direct_vault_state = column.path().len() == 1
                && column
                    .path()
                    .first()
                    .and_then(|field| catalog.catalog().field_name(*field).ok())
                    == Some("VaultState");
            (direct_vault_state && column.scalar() == ScalarType::Text)
                .then(|| column.path().to_vec())
        })
        .ok_or_else(|| {
            std::io::Error::other("native backup-vault schema has no direct text VaultState field")
        })?;
    Ok((schema, state_path))
}

fn vault_record(state: Option<&str>, state_path: &[FieldId]) -> TestResult<Record> {
    let field = state_path
        .first()
        .ok_or_else(|| std::io::Error::other("backup VaultState path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 8, 2)?;
    builder.begin_map(None)?;
    if let Some(state) = state {
        builder.scalar(Some(KeyRef::Field(*field)), ValueRef::Text(state))?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn resource(
    account: &str,
    region: &str,
    name: &str,
    state: Option<&str>,
    kind: &Kind,
    state_path: &[FieldId],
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
        vault_record(state, state_path)?,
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
            VAULT_A_AVAILABLE,
            Some("AVAILABLE"),
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            VAULT_A_CREATING,
            Some("CREATING"),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            VAULT_A_STATE_UNOBSERVED,
            None,
            kind,
            &state_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            VAULT_B_FAILED,
            Some("FAILED"),
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            VAULT_B_UNKNOWN,
            None,
            kind,
            &state_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
    ];
    Ok(CapturedQuestionFixture::two_account(
        Subject::Backups,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Backups, state_path)],
        rows,
        0xA11B_1717,
    )?)
}

fn project_with_coverage_failure(
    fixture: &CapturedQuestionFixture,
    failure: CoverageFailure,
) -> TestResult<(SnapshotTables, library::projection::CoverageReport)> {
    let source = fixture.capture();
    let mut matched_scope = false;
    let scopes = source
        .scopes()
        .iter()
        .map(|scope| {
            let coverage =
                if scope.account().as_str() == ACCOUNT_A && scope.region().as_str() == EAST {
                    matched_scope = true;
                    CapturedCoverage::Unknown(failure)
                } else {
                    scope.coverage()
                };
            CapturedScope::new(
                scope.account().clone(),
                scope.region().clone(),
                scope.kind().clone(),
                coverage,
            )
        })
        .collect();
    if !matched_scope {
        return Err(std::io::Error::other("fixture has no account-A east scope").into());
    }
    let capture = CapturedInventory::new(
        source.contract().clone(),
        source.schemas().to_vec(),
        source.subject_fields().to_vec(),
        scopes,
        source.resources().to_vec(),
    )?;
    Ok(CapturedProjection::project(&capture, Subject::Backups)?.into_parts())
}

fn snapshot_schema() -> TestResult<SnapshotSchema> {
    Ok(library::inventory_snapshot_schema()?)
}

#[test]
fn conflicting_backup_identity_is_rejected_for_different_record_and_detail() -> TestResult {
    let fixture = fixture()?;
    let (schema, state_path) = native_schema()?;
    let duplicate = resource(
        ACCOUNT_A,
        EAST,
        VAULT_A_AVAILABLE,
        Some("FAILED"),
        schema.kind(),
        &state_path,
        CapturedDetail::Missing(DetailMissingReason::Truncated),
    )?;
    let mut resources = fixture.capture().resources().to_vec();
    resources.push(duplicate);
    let capture = CapturedInventory::new(
        fixture.capture().contract().clone(),
        fixture.capture().schemas().to_vec(),
        fixture.capture().subject_fields().to_vec(),
        fixture.capture().scopes().to_vec(),
        resources,
    )?;
    assert!(matches!(
        CapturedProjection::project(&capture, Subject::Backups),
        Err(ProjectionError::ConflictingIdentity)
    ));
    Ok(())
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
                row(vec![text(ACCOUNT_A), text(EAST), text(VAULT_A_AVAILABLE)]),
                row(vec![text(ACCOUNT_A), text(EAST), text(VAULT_A_CREATING)]),
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text(VAULT_A_STATE_UNOBSERVED),
                ]),
                row(vec![text(ACCOUNT_B), text(WEST), text(VAULT_B_FAILED)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(VAULT_B_UNKNOWN)]),
            ],
        ),
        Question::CountByAccount => (
            vec!["account_id", "resource_count"],
            vec![
                row(vec![text(ACCOUNT_A), integer(3)]),
                row(vec![text(ACCOUNT_B), integer(2)]),
            ],
        ),
        Question::CountByRegion => (
            vec!["region", "resource_count"],
            vec![
                row(vec![text(EAST), integer(3)]),
                row(vec![text(WEST), integer(2)]),
            ],
        ),
        Question::ByState => (
            vec!["account_id", "region", "state", "resource_count"],
            vec![
                row(vec![
                    text(ACCOUNT_A),
                    text(EAST),
                    text("AVAILABLE"),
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
                    text(VAULT_A_CREATING),
                    text("truncated"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(VAULT_B_FAILED),
                    text("decode_failed"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(VAULT_B_UNKNOWN),
                    text("not_captured"),
                ]),
            ],
        ),
    }
}

fn expected_account_a_east(question: Question) -> Vec<EvalRow> {
    match question {
        Question::Identifiers => vec![
            row(vec![text(ACCOUNT_A), text(EAST), text(VAULT_A_AVAILABLE)]),
            row(vec![text(ACCOUNT_A), text(EAST), text(VAULT_A_CREATING)]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text(VAULT_A_STATE_UNOBSERVED),
            ]),
        ],
        Question::CountByAccount => vec![row(vec![text(ACCOUNT_A), integer(3)])],
        Question::CountByRegion => vec![row(vec![text(EAST), integer(3)])],
        Question::ByState => vec![
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("AVAILABLE"),
                integer(1),
            ]),
            row(vec![
                text(ACCOUNT_A),
                text(EAST),
                text("CREATING"),
                integer(1),
            ]),
        ],
        Question::MissingDetails => vec![row(vec![
            text(ACCOUNT_A),
            text(EAST),
            text(VAULT_A_CREATING),
            text("truncated"),
        ])],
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
            Subject::Backups,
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
    assert_eq!(pack.subject(), Subject::Backups);
    assert_eq!(pack.definitions().len(), Question::ALL.len());
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>(),
        vec![
            "ailib17.identifiers",
            "ailib17.count_by_account",
            "ailib17.count_by_region",
            "ailib17.by_state",
            "ailib17.missing_details",
        ]
    );
    assert_eq!(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>(),
        [171, 172, 173, 174, 175]
    );
    assert_eq!(ailib17::SUBJECT, Subject::Backups);
    assert_eq!(ailib17::QUESTIONS, Question::ALL);
    for (definition, question) in pack.definitions().iter().zip(Question::ALL) {
        let documentation = pack.documentation(question);
        assert!(
            definition
                .required_relations()
                .iter()
                .any(|relation| relation.as_str() == library::INVENTORY_RELATION)
        );
        assert!(definition.examples().iter().flat_map(|example| example.bindings()).any(|binding|
            matches!(binding, inventory_assessment::query::q07::NamedValue::Text { name, value }
                if name.as_str() == "kind" && value == Subject::Backups.catalog_kind()
            )
        ));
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
        assert!(definition.sql().contains("inventory_resources"));
        assert!(definition.sql().contains("account_id = $1"));
        assert!(definition.sql().contains("region = $2"));
        assert!(definition.sql().contains("kind = $3"));
        match question {
            Question::Identifiers => assert!(
                definition
                    .sql()
                    .contains("ORDER BY account_id, region, resource_id")
            ),
            Question::CountByAccount => assert!(definition.sql().contains("GROUP BY account_id")),
            Question::CountByRegion => assert!(definition.sql().contains("GROUP BY region")),
            Question::ByState => assert!(
                definition.sql().contains("state_observed = TRUE")
                    && definition
                        .sql()
                        .contains("GROUP BY account_id, region, state")
            ),
            Question::MissingDetails => {
                assert!(definition.sql().contains("details_complete = FALSE"))
            }
        }
        assert_eq!(definition.examples().len(), 1);
        let example = definition
            .examples()
            .first()
            .ok_or_else(|| std::io::Error::other("backup query has no catalog example"))?;
        assert!(example.label == "catalog-contract-v1");
        assert!(
            example
                .description
                .contains("Native kind: aws::backup::backup_vault")
        );
        assert!(
            example
                .description
                .contains("Input units: account_id: UTF-8")
        );
        assert!(example.description.contains("Eligibility:"));
        assert!(example.description.contains("SQL result schema:"));
        for (column, (name, scalar_type, nullable)) in documentation
            .result_schema
            .iter()
            .zip(expected_schema(question))
        {
            assert_eq!(column.name, name);
            assert_eq!(
                column.scalar_type,
                match scalar_type {
                    Q03ScalarType::Text => "text",
                    Q03ScalarType::Integer => "integer",
                    Q03ScalarType::Boolean => "boolean",
                    Q03ScalarType::TimestampMillis => "timestamp_millis",
                }
            );
            assert_eq!(column.nullable, nullable);
            let nullability = if nullable { "NULL" } else { "NOT NULL" };
            assert!(example.description.contains(&format!(
                "{name} {} {nullability}",
                match scalar_type {
                    Q03ScalarType::Text => "TEXT",
                    Q03ScalarType::Integer => "INTEGER",
                    Q03ScalarType::Boolean => "BOOLEAN",
                    Q03ScalarType::TimestampMillis => "TIMESTAMP_MILLIS",
                }
            )));
        }
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("VaultState"));
            assert!(example.description.contains("VaultState"));
            assert!(
                documentation
                    .eligibility
                    .contains("CREATING, AVAILABLE, FAILED")
            );
        }
    }
    Ok(())
}

#[tokio::test]
async fn all_five_backup_vault_questions_match_independent_native_fixture_answers() -> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let (tables, coverage) = fixture.project(Subject::Backups)?.into_parts();
    let direct = ailib17::new(&schema)?;
    let registered = ailib17::register(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    assert!(registry.pack(Subject::Backups).is_some());

    assert_registration(&direct)?;
    assert_eq!(registered.definitions().len(), Question::ALL.len());
    for question in Question::ALL {
        let documentation = direct.documentation(question);
        assert_eq!(documentation.stable_name, expected_name(question));
        assert!(documentation.input_units.contains("account_id"));
        assert!(documentation.input_units.contains("region"));
        assert!(documentation.input_units.contains("UTF-8"));
        assert!(!documentation.eligibility.is_empty());
        if question == Question::ByState {
            assert!(documentation.eligibility.contains("VaultState"));
            assert!(
                documentation
                    .eligibility
                    .contains("CREATING, AVAILABLE, FAILED")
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
        let rows = expected(question).1;
        assert_rows(
            run_pack(&direct, question, &tables, &coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_consumer(&registry, question, &tables, &coverage, None, None).await?,
            question,
            rows,
        )?;
    }
    let projected_rows = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| {
            std::io::Error::other("backup projection has no inventory resource relation")
        })?
        .rows();
    assert_eq!(projected_rows.len(), 5);
    assert!(projected_rows.iter().all(|projected| projected.len() == 8));
    assert!(
        projected_rows
            .iter()
            .filter(|projected| projected.get(4) == Some(&text("AVAILABLE")))
            .count()
            == 1
    );
    assert!(projected_rows.iter().any(|projected| {
        projected.get(3) == Some(&text(VAULT_A_STATE_UNOBSERVED))
            && projected.get(4) == Some(&Scalar::Null)
            && projected.get(5) == Some(&Scalar::Boolean(false))
    }));
    Ok(())
}

#[tokio::test]
async fn missing_backup_scope_is_unknown_without_zero_or_cross_account_results_then_recovers()
-> TestResult {
    let schema = snapshot_schema()?;
    let fixture = fixture()?;
    let direct = ailib17::new(&schema)?;
    let registry = InventoryLibrary::new(&schema)?;
    let baseline = fixture.project(Subject::Backups)?.into_parts();
    let adverse = fixture
        .without_coverage_at(ACCOUNT_A, EAST)?
        .project(Subject::Backups)?
        .into_parts();

    for failure in [
        CoverageFailure::Partial,
        CoverageFailure::Failed,
        CoverageFailure::Truncated,
    ] {
        let incomplete = project_with_coverage_failure(&fixture, failure)?;
        for question in Question::ALL {
            assert!(
                matches!(
                    run_consumer(
                        &registry,
                        question,
                        &incomplete.0,
                        &incomplete.1,
                        None,
                        None
                    )
                    .await,
                    Err(LibraryRunError::CoverageIncomplete)
                ),
                "{failure:?} coverage must reject registry {question:?}"
            );
            assert!(
                matches!(
                    run_pack(&direct, question, &incomplete.0, &incomplete.1, None, None).await,
                    Err(LibraryRunError::CoverageIncomplete)
                ),
                "{failure:?} coverage must reject pack {question:?}"
            );
        }
    }

    for question in Question::ALL {
        let rows = expected(question).1;
        let scoped_rows = expected_account_a_east(question);
        assert_rows(
            run_consumer(&registry, question, &baseline.0, &baseline.1, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(&direct, question, &baseline.0, &baseline.1, None, None).await?,
            question,
            rows,
        )?;
        assert_rows(
            run_consumer(
                &registry,
                question,
                &baseline.0,
                &baseline.1,
                Some(ACCOUNT_A),
                Some(EAST),
            )
            .await?,
            question,
            scoped_rows.clone(),
        )?;
        assert_rows(
            run_pack(
                &direct,
                question,
                &baseline.0,
                &baseline.1,
                Some(ACCOUNT_A),
                Some(EAST),
            )
            .await?,
            question,
            scoped_rows,
        )?;
        assert!(matches!(
            run_consumer(&registry, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(&direct, question, &adverse.0, &adverse.1, None, None).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    for question in Question::ALL {
        for (account, region) in [(Some(ACCOUNT_A), None), (Some(ACCOUNT_A), Some(EAST))] {
            assert!(matches!(
                run_consumer(&registry, question, &adverse.0, &adverse.1, account, region).await,
                Err(LibraryRunError::CoverageIncomplete)
            ));
            assert!(matches!(
                run_pack(&direct, question, &adverse.0, &adverse.1, account, region).await,
                Err(LibraryRunError::CoverageIncomplete)
            ));
        }
        assert!(matches!(
            run_consumer(
                &registry,
                question,
                &baseline.0,
                &baseline.1,
                Some(ACCOUNT_A),
                Some(WEST)
            )
            .await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(
                &direct,
                question,
                &baseline.0,
                &baseline.1,
                Some(ACCOUNT_A),
                Some(WEST)
            )
            .await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    for (question, rows) in [
        (
            Question::Identifiers,
            vec![
                row(vec![text(ACCOUNT_B), text(WEST), text(VAULT_B_FAILED)]),
                row(vec![text(ACCOUNT_B), text(WEST), text(VAULT_B_UNKNOWN)]),
            ],
        ),
        (
            Question::CountByAccount,
            vec![row(vec![text(ACCOUNT_B), integer(2)])],
        ),
        (
            Question::CountByRegion,
            vec![row(vec![text(WEST), integer(2)])],
        ),
        (
            Question::ByState,
            vec![row(vec![
                text(ACCOUNT_B),
                text(WEST),
                text("FAILED"),
                integer(1),
            ])],
        ),
        (
            Question::MissingDetails,
            vec![
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(VAULT_B_FAILED),
                    text("decode_failed"),
                ]),
                row(vec![
                    text(ACCOUNT_B),
                    text(WEST),
                    text(VAULT_B_UNKNOWN),
                    text("not_captured"),
                ]),
            ],
        ),
    ] {
        assert_rows(
            run_consumer(
                &registry,
                question,
                &adverse.0,
                &adverse.1,
                Some(ACCOUNT_B),
                Some(WEST),
            )
            .await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(
                &direct,
                question,
                &adverse.0,
                &adverse.1,
                Some(ACCOUNT_B),
                Some(WEST),
            )
            .await?,
            question,
            rows,
        )?;
    }

    let recovered = fixture.recovered().project(Subject::Backups)?.into_parts();
    for question in Question::ALL {
        let rows = expected(question).1;
        assert_rows(
            run_consumer(&registry, question, &recovered.0, &recovered.1, None, None).await?,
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
        rng_seed: proptest::test_runner::RngSeed::Fixed(0xA11B_1717),
        ..ProptestConfig::default()
    })]

    #[test]
    fn seeded_backup_reorder_and_identity_repeat_preserve_all_five_answers(seed in 0u64..=u64::MAX) {
        let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build()
            .map_err(|error| TestCaseError::fail(error.to_string()))?;
        runtime.block_on(async {
            let schema = snapshot_schema().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let fixture = fixture().map_err(|error| TestCaseError::fail(error.to_string()))?;
            let variant = fixture.permuted(seed, true).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let baseline = fixture.project(Subject::Backups).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let permuted = variant.project(Subject::Backups).map_err(|error| TestCaseError::fail(error.to_string()))?.into_parts();
            let registry = InventoryLibrary::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            let direct = ailib17::new(&schema).map_err(|error| TestCaseError::fail(error.to_string()))?;
            for question in Question::ALL {
                let rows = expected(question).1;
                let before = run_pack(&direct, question, &baseline.0, &baseline.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let after = run_pack(&direct, question, &permuted.0, &permuted.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_before = run_consumer(&registry, question, &baseline.0, &baseline.1, None, None).await
                    .map_err(|error| TestCaseError::fail(error.to_string()))?;
                let consumer_after = run_consumer(&registry, question, &permuted.0, &permuted.1, None, None).await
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
