use super::inventory_questions::{CapturedQuestionFixture, FixtureResult};
use inventory_assessment::query::{
    library::{
        self, InventoryLibrary, InventoryPack, LibraryRunError, Question, ailib17,
        projection::{
            CapturedCoverage, CapturedDetail, CapturedInventory, CapturedProjection,
            CapturedResource, CapturedScope, CoverageFailure, DetailMissingReason, Subject,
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
use std::{error::Error, sync::Arc};
use tokio_util::sync::CancellationToken;

pub(super) type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn require(condition: bool, message: &'static str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(std::io::Error::other(message).into())
    }
}

pub(super) const ACCOUNT_A: &str = "111111111111";
pub(super) const ACCOUNT_B: &str = "222222222222";
pub(super) const EAST: &str = "us-east-1";
pub(super) const WEST: &str = "us-west-2";
const KIND: &str = "AWS::Backup::BackupVault";
pub(super) const VAULT_A_STANDARD: &str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-standard";
const VAULT_A_ISOLATED: &str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-isolated";
const VAULT_A_UNCLASSIFIED: &str =
    "arn:aws:backup:us-east-1:111111111111:backup-vault:vault-a-unclassified";
const VAULT_B_STANDARD: &str =
    "arn:aws:backup:us-west-2:222222222222:backup-vault:vault-b-standard";
const VAULT_B_UNKNOWN: &str = "arn:aws:backup:us-west-2:222222222222:backup-vault:vault-b-unknown";

/// Resolves the direct text vault-type field through the compiled AWS catalog
/// and rejects any drift between the pinned field ID and its modeled name.
fn backup_vault_type_field(catalog: &RuntimeCatalog<'_>) -> TestResult<FieldId> {
    let field = FieldId::new(29_687)?;
    if catalog.catalog().field_name(field)? != ailib17::STATE_FIELD_NAME {
        return Err(std::io::Error::other(
            "catalog field ID does not identify the native Backup VaultType field",
        )
        .into());
    }
    Ok(field)
}

pub(super) fn native_schema() -> TestResult<(Arc<KindSchema>, Vec<FieldId>)> {
    let catalog =
        RuntimeCatalog::from_bytes(include_bytes!("../../../../catalog/aws-api.catalog"))?;
    let kind = Kind::parse(KIND)?;
    let type_field = backup_vault_type_field(&catalog)?;
    let schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("backup_vault")?,
        vec![inventory_core::inventory::Column::new(
            vec![type_field],
            ScalarType::Text,
        )?],
    )?);
    if schema.kind().as_str() != Subject::Backups.catalog_kind() {
        return Err(std::io::Error::other(
            "catalog backup-vault kind differs from production subject kind",
        )
        .into());
    }
    let type_path = vec![type_field];
    if !schema
        .columns()
        .iter()
        .any(|column| column.path() == type_path.as_slice() && column.scalar() == ScalarType::Text)
    {
        return Err(std::io::Error::other(
            "native backup-vault schema has no direct text VaultType field",
        )
        .into());
    }
    Ok((schema, type_path))
}

fn vault_record(vault_type: Option<&str>, type_path: &[FieldId]) -> TestResult<Record> {
    let field = type_path
        .first()
        .ok_or_else(|| std::io::Error::other("backup VaultType path is empty"))?;
    let mut builder = RecordBuilder::new(1024, 8, 2)?;
    builder.begin_map(None)?;
    if let Some(vault_type) = vault_type {
        builder.scalar(Some(KeyRef::Field(*field)), ValueRef::Text(vault_type))?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

pub(super) fn resource(
    account: &str,
    region: &str,
    name: &str,
    vault_type: Option<&str>,
    kind: &Kind,
    type_path: &[FieldId],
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
        vault_record(vault_type, type_path)?,
        detail,
    ))
}

pub(super) fn fixture() -> FixtureResult<CapturedQuestionFixture> {
    let (schema, type_path) = native_schema()?;
    let kind = schema.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            VAULT_A_STANDARD,
            Some("BACKUP_VAULT"),
            kind,
            &type_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            VAULT_A_ISOLATED,
            Some("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
            kind,
            &type_path,
            CapturedDetail::Missing(DetailMissingReason::Truncated),
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            VAULT_A_UNCLASSIFIED,
            None,
            kind,
            &type_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            VAULT_B_STANDARD,
            Some("BACKUP_VAULT"),
            kind,
            &type_path,
            CapturedDetail::Missing(DetailMissingReason::DecodeFailed),
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            VAULT_B_UNKNOWN,
            None,
            kind,
            &type_path,
            CapturedDetail::Missing(DetailMissingReason::NotCaptured),
        )?,
    ];
    CapturedQuestionFixture::two_account(
        Subject::Backups,
        vec![schema],
        vec![SubjectFieldPath::new(Subject::Backups, type_path)],
        rows,
        0xA11B_1717,
    )
}

fn capture_with_scope_failure(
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

pub(super) fn snapshot_schema() -> TestResult<SnapshotSchema> {
    Ok(library::inventory_snapshot_schema()?)
}

pub(super) fn text(value: &str) -> Scalar {
    Scalar::Text(value.into())
}
pub(super) fn integer(value: i64) -> Scalar {
    Scalar::Integer(value)
}
pub(super) fn row(values: Vec<Scalar>) -> EvalRow {
    EvalRow(values)
}

pub(super) fn expected(question: Question) -> Vec<EvalRow> {
    match question {
        Question::Identifiers => expected_identifiers(),
        Question::CountByAccount => vec![
            row(vec![text(ACCOUNT_A), integer(3)]),
            row(vec![text(ACCOUNT_B), integer(2)]),
        ],
        Question::CountByRegion => vec![
            row(vec![text(EAST), integer(3)]),
            row(vec![text(WEST), integer(2)]),
        ],
        Question::ByState => expected_states(),
        Question::MissingDetails => expected_missing(),
    }
}

fn expected_identifiers() -> Vec<EvalRow> {
    vec![
        row(vec![text(ACCOUNT_A), text(EAST), text(VAULT_A_ISOLATED)]),
        row(vec![text(ACCOUNT_A), text(EAST), text(VAULT_A_STANDARD)]),
        row(vec![
            text(ACCOUNT_A),
            text(EAST),
            text(VAULT_A_UNCLASSIFIED),
        ]),
        row(vec![text(ACCOUNT_B), text(WEST), text(VAULT_B_STANDARD)]),
        row(vec![text(ACCOUNT_B), text(WEST), text(VAULT_B_UNKNOWN)]),
    ]
}

fn expected_states() -> Vec<EvalRow> {
    vec![
        row(vec![
            text(ACCOUNT_A),
            text(EAST),
            text("BACKUP_VAULT"),
            integer(1),
        ]),
        row(vec![
            text(ACCOUNT_A),
            text(EAST),
            text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
            integer(1),
        ]),
        row(vec![
            text(ACCOUNT_B),
            text(WEST),
            text("BACKUP_VAULT"),
            integer(1),
        ]),
    ]
}

fn expected_missing() -> Vec<EvalRow> {
    vec![
        row(vec![
            text(ACCOUNT_A),
            text(EAST),
            text(VAULT_A_ISOLATED),
            text("truncated"),
        ]),
        row(vec![
            text(ACCOUNT_B),
            text(WEST),
            text(VAULT_B_STANDARD),
            text("decode_failed"),
        ]),
        row(vec![
            text(ACCOUNT_B),
            text(WEST),
            text(VAULT_B_UNKNOWN),
            text("not_captured"),
        ]),
    ]
}

pub(super) fn expected_scope(question: Question, account: &str, region: &str) -> Vec<EvalRow> {
    let account_a = account == ACCOUNT_A;
    match question {
        Question::Identifiers if account_a => vec![
            row(vec![text(account), text(region), text(VAULT_A_ISOLATED)]),
            row(vec![text(account), text(region), text(VAULT_A_STANDARD)]),
            row(vec![
                text(account),
                text(region),
                text(VAULT_A_UNCLASSIFIED),
            ]),
        ],
        Question::Identifiers => vec![
            row(vec![text(account), text(region), text(VAULT_B_STANDARD)]),
            row(vec![text(account), text(region), text(VAULT_B_UNKNOWN)]),
        ],
        Question::CountByAccount => vec![row(vec![
            text(account),
            integer(if account_a { 3 } else { 2 }),
        ])],
        Question::CountByRegion => vec![row(vec![
            text(region),
            integer(if account_a { 3 } else { 2 }),
        ])],
        Question::ByState if account_a => vec![
            row(vec![
                text(account),
                text(region),
                text("BACKUP_VAULT"),
                integer(1),
            ]),
            row(vec![
                text(account),
                text(region),
                text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
                integer(1),
            ]),
        ],
        Question::ByState => vec![row(vec![
            text(account),
            text(region),
            text("BACKUP_VAULT"),
            integer(1),
        ])],
        Question::MissingDetails if account_a => vec![row(vec![
            text(account),
            text(region),
            text(VAULT_A_ISOLATED),
            text("truncated"),
        ])],
        Question::MissingDetails => vec![
            row(vec![
                text(account),
                text(region),
                text(VAULT_B_STANDARD),
                text("decode_failed"),
            ]),
            row(vec![
                text(account),
                text(region),
                text(VAULT_B_UNKNOWN),
                text("not_captured"),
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

pub(super) fn assert_rows(
    outcome: QueryOutcome,
    question: Question,
    expected_rows: Vec<EvalRow>,
) -> TestResult {
    match outcome {
        QueryOutcome::Complete { columns, rows, .. } => {
            require(
                columns
                    .iter()
                    .map(|column| (column.name.as_str(), column.scalar_type))
                    .collect::<Vec<_>>()
                    == expected_schema(question)
                        .iter()
                        .map(|(name, scalar, _)| (*name, *scalar))
                        .collect::<Vec<_>>(),
                "unexpected result columns",
            )?;
            require(rows == expected_rows, "unexpected result rows")
        }
        other => Err(std::io::Error::other(format!(
            "expected complete {question:?} result, received {other:?}"
        ))
        .into()),
    }
}

pub(super) async fn run_pack(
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

pub(super) async fn run_consumer(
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

pub(super) fn assert_registration(pack: &InventoryPack<'_>) -> TestResult {
    require(
        pack.subject() == Subject::Backups,
        "unexpected registered subject",
    )?;
    require(
        pack.definitions().len() == Question::ALL.len(),
        "unexpected registered question count",
    )?;
    require(
        pack.definitions()
            .iter()
            .map(|definition| definition.name())
            .collect::<Vec<_>>()
            == vec![
                "ailib17.identifiers",
                "ailib17.count_by_account",
                "ailib17.count_by_region",
                "ailib17.by_state",
                "ailib17.missing_details",
            ],
        "unexpected registered question names",
    )?;
    require(
        pack.definitions()
            .iter()
            .map(|definition| definition.id().get())
            .collect::<Vec<_>>()
            == [171, 172, 173, 174, 175],
        "unexpected registered question ids",
    )?;
    require(
        ailib17::SUBJECT == Subject::Backups,
        "unexpected pack subject",
    )?;
    require(
        ailib17::QUESTIONS == Question::ALL,
        "unexpected pack questions",
    )?;
    require(
        ailib17::STATE_FIELD_NAME == "VaultType",
        "unexpected state field name",
    )?;
    for (definition, question) in pack.definitions().iter().zip(Question::ALL) {
        assert_definition_shape(pack, definition, question)?;
    }
    Ok(())
}

fn assert_definition_shape(
    pack: &InventoryPack<'_>,
    definition: &inventory_assessment::query::q07::NamedQueryDefinition,
    question: Question,
) -> TestResult {
    let documentation = pack.documentation(question);
    assert_binding_contract(definition);
    assert_parameter_contract(definition);
    assert_sql_contract(definition, question);
    assert_example_shape(definition, question, documentation)
}

fn assert_binding_contract(definition: &inventory_assessment::query::q07::NamedQueryDefinition) {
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
}

fn assert_parameter_contract(definition: &inventory_assessment::query::q07::NamedQueryDefinition) {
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
}

fn assert_sql_contract(
    definition: &inventory_assessment::query::q07::NamedQueryDefinition,
    question: Question,
) {
    let sql = definition.sql();
    assert!(sql.contains("inventory_resources"));
    assert!(sql.contains("account_id = $1"));
    assert!(sql.contains("region = $2"));
    assert!(sql.contains("kind = $3"));
    match question {
        Question::Identifiers => assert!(sql.contains("ORDER BY account_id, region, resource_id")),
        Question::CountByAccount => assert!(sql.contains("GROUP BY account_id")),
        Question::CountByRegion => assert!(sql.contains("GROUP BY region")),
        Question::ByState => {
            assert!(sql.contains("state_observed = TRUE"));
            assert!(sql.contains("GROUP BY account_id, region, state"));
        }
        Question::MissingDetails => assert!(sql.contains("details_complete = FALSE")),
    }
}

fn assert_example_shape(
    definition: &inventory_assessment::query::q07::NamedQueryDefinition,
    question: Question,
    documentation: library::QuestionDocumentation,
) -> TestResult {
    require(
        documentation.stable_name == expected_name(question),
        "unexpected stable query name",
    )?;
    require(
        documentation.input_units.contains("account_id"),
        "account_id input units missing",
    )?;
    require(
        documentation.input_units.contains("UTF-8"),
        "UTF-8 input units missing",
    )?;
    require(!documentation.eligibility.is_empty(), "eligibility missing")?;
    let example = definition
        .examples()
        .first()
        .ok_or_else(|| std::io::Error::other("backup query has no catalog example"))?;
    require(
        example.label == "catalog-contract-v1",
        "unexpected example label",
    )?;
    require(
        example
            .description
            .contains("Native kind: aws::backup::backup_vault"),
        "native kind documentation missing",
    )?;
    require(
        example
            .description
            .contains("Input units: account_id: UTF-8"),
        "example input units missing",
    )?;
    require(
        example.description.contains("Eligibility:"),
        "example eligibility missing",
    )?;
    require(
        example.description.contains("SQL result schema:"),
        "example result schema missing",
    )?;
    assert_example_schema(&example.description, documentation.result_schema, question)?;
    assert_vault_type_contract(&example.description, documentation, question);
    Ok(())
}

fn assert_example_schema(
    description: &str,
    columns: &[library::ResultColumn],
    question: Question,
) -> TestResult {
    let expected = expected_schema(question);
    require(
        columns.len() == expected.len(),
        "unexpected result schema length",
    )?;
    for (column, (name, scalar_type, nullable)) in columns.iter().zip(expected) {
        let (lowercase, uppercase) = match scalar_type {
            Q03ScalarType::Text => ("text", "TEXT"),
            Q03ScalarType::Integer => ("integer", "INTEGER"),
            Q03ScalarType::Boolean => ("boolean", "BOOLEAN"),
            Q03ScalarType::TimestampMillis => ("timestamp_millis", "TIMESTAMP_MILLIS"),
        };
        require(column.name == name, "unexpected result column name")?;
        require(
            column.scalar_type == lowercase,
            "unexpected result scalar type",
        )?;
        require(
            column.nullable == nullable,
            "unexpected result column nullability",
        )?;
        let nullability = if nullable { "NULL" } else { "NOT NULL" };
        require(
            description.contains(&format!("{name} {uppercase} {nullability}")),
            "documented result schema differs from output",
        )?;
    }
    Ok(())
}

fn assert_vault_type_contract(
    description: &str,
    documentation: library::QuestionDocumentation,
    question: Question,
) {
    if question != Question::ByState {
        return;
    }
    assert!(documentation.eligibility.contains("vaultType"));
    assert!(description.contains("vaultType"));
    assert!(
        documentation
            .eligibility
            .contains("vault kind, not lifecycle state")
    );
    assert!(
        documentation
            .eligibility
            .contains("absent or unavailable classification evidence is excluded")
    );
}

pub(super) fn assert_state_projection(tables: &SnapshotTables) -> TestResult {
    let relation = tables
        .tables()
        .iter()
        .find(|table| table.name() == library::INVENTORY_RELATION)
        .ok_or_else(|| std::io::Error::other("backup projection has no inventory relation"))?;
    require(relation.rows().len() == 5, "unexpected projected row count")?;
    require(
        relation.rows().iter().all(|projected| projected.len() == 8),
        "unexpected projected row width",
    )?;
    let standard = relation
        .rows()
        .iter()
        .filter(|projected| projected.get(4) == Some(&text("BACKUP_VAULT")))
        .count();
    require(standard == 2, "unexpected standard vault count")?;
    let isolated = relation
        .rows()
        .iter()
        .filter(|projected| projected.get(4) == Some(&text("LOGICALLY_AIR_GAPPED_BACKUP_VAULT")))
        .count();
    require(isolated == 1, "unexpected isolated vault count")?;
    let unclassified = relation
        .rows()
        .iter()
        .find(|projected| projected.get(3) == Some(&text(VAULT_A_UNCLASSIFIED)))
        .ok_or_else(|| std::io::Error::other("unclassified vault absent from projection"))?;
    require(
        unclassified.get(4) == Some(&Scalar::Null),
        "unclassified vault type was not null",
    )?;
    require(
        unclassified.get(5) == Some(&Scalar::Boolean(false)),
        "unclassified vault state was not unobserved",
    )?;
    Ok(())
}

pub(super) async fn assert_rejected(
    direct: &InventoryPack<'_>,
    library: &InventoryLibrary<'_>,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
    account: Option<&str>,
    region: Option<&str>,
) -> TestResult {
    for question in Question::ALL {
        assert!(matches!(
            run_consumer(library, question, tables, coverage, account, region).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
        assert!(matches!(
            run_pack(direct, question, tables, coverage, account, region).await,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }
    Ok(())
}

pub(super) async fn assert_scope_rows(
    direct: &InventoryPack<'_>,
    library: &InventoryLibrary<'_>,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
    account: &str,
    region: &str,
) -> TestResult {
    for question in Question::ALL {
        let rows = expected_scope(question, account, region);
        assert_rows(
            run_consumer(
                library,
                question,
                tables,
                coverage,
                Some(account),
                Some(region),
            )
            .await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(
                direct,
                question,
                tables,
                coverage,
                Some(account),
                Some(region),
            )
            .await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

pub(super) async fn assert_all_fixture_rows(
    direct: &InventoryPack<'_>,
    library: &InventoryLibrary<'_>,
    tables: &SnapshotTables,
    coverage: &library::projection::CoverageReport,
) -> TestResult {
    for question in Question::ALL {
        let rows = expected(question);
        assert_rows(
            run_consumer(library, question, tables, coverage, None, None).await?,
            question,
            rows.clone(),
        )?;
        assert_rows(
            run_pack(direct, question, tables, coverage, None, None).await?,
            question,
            rows,
        )?;
    }
    Ok(())
}

pub(super) async fn assert_degraded_coverage_rejected(
    fixture: &CapturedQuestionFixture,
    direct: &InventoryPack<'_>,
    library: &InventoryLibrary<'_>,
) -> TestResult {
    for failure in [
        CoverageFailure::Partial,
        CoverageFailure::Failed,
        CoverageFailure::Truncated,
    ] {
        let degraded = capture_with_scope_failure(fixture, failure)?;
        assert_rejected(direct, library, &degraded.0, &degraded.1, None, None).await?;
    }
    Ok(())
}

pub(super) fn unclassified_fixture_parts()
-> TestResult<(SnapshotTables, library::projection::CoverageReport)> {
    let (native, type_path) = native_schema()?;
    let kind = native.kind();
    let rows = vec![
        resource(
            ACCOUNT_A,
            EAST,
            VAULT_A_STANDARD,
            Some("BACKUP_VAULT"),
            kind,
            &type_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_A,
            EAST,
            VAULT_A_UNCLASSIFIED,
            None,
            kind,
            &type_path,
            CapturedDetail::Complete,
        )?,
        resource(
            ACCOUNT_B,
            WEST,
            VAULT_B_STANDARD,
            Some("LOGICALLY_AIR_GAPPED_BACKUP_VAULT"),
            kind,
            &type_path,
            CapturedDetail::Complete,
        )?,
    ];
    let fixture = CapturedQuestionFixture::two_account(
        Subject::Backups,
        vec![Arc::clone(&native)],
        vec![SubjectFieldPath::new(Subject::Backups, type_path)],
        rows,
        0xA11B_1718,
    )?;
    Ok(fixture.project(Subject::Backups)?.into_parts())
}
