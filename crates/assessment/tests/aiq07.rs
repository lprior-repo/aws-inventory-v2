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

use inventory_assessment::query::{q03, q07};
use proptest::prelude::*;
use std::error::Error;
use tokio_util::sync::CancellationToken;

#[macro_use]
#[path = "support/checks.rs"]
mod checks;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn first<T>(values: &[T]) -> TestResult<&T> {
    values
        .first()
        .ok_or_else(|| std::io::Error::other("expected test fixture value").into())
}

fn schema() -> TestResult<q03::SnapshotSchema> {
    Ok(q03::SnapshotSchema::new(vec![
        q03::RelationSchema::new(
            "resources",
            vec![
                q03::ColumnSchema::new("id", q03::ScalarType::Text, false),
                q03::ColumnSchema::new("region", q03::ScalarType::Text, false),
            ],
        ),
        q03::RelationSchema::new(
            "accounts",
            vec![q03::ColumnSchema::new("id", q03::ScalarType::Text, false)],
        ),
    ])?)
}

fn snapshot() -> TestResult<q03::SnapshotTables> {
    let schema = schema()?;
    Ok(q03::SnapshotTables::new(
        schema,
        vec![q03::SnapshotTable::new(
            "resources",
            vec![
                vec![
                    q03::Scalar::Text("i-1".into()),
                    q03::Scalar::Text("us-east-1".into()),
                ],
                vec![
                    q03::Scalar::Text("i-2".into()),
                    q03::Scalar::Text("us-east-1".into()),
                ],
                vec![
                    q03::Scalar::Text("i-3".into()),
                    q03::Scalar::Text("us-west-2".into()),
                ],
            ],
        )],
        q03::QueryProvenance::new("revision-1", 100, [7; 32]),
    )?)
}

fn resources_by_region(schema: &q03::SnapshotSchema) -> TestResult<q07::NamedQueryDefinition> {
    let input = q07::NamedQueryInput::new(
        q07::QueryId::new(1)?,
        "resources_by_region",
        1,
        q07::QueryAction::ReadOnly,
        "SELECT id FROM resources WHERE region = $1 ORDER BY id",
    )
    .with_parameters(vec![q07::ParameterDefinition::new(
        "region",
        q07::NamedParameterType::Region,
    )])
    .with_required_relations(vec![q07::RelationId::new("resources")])
    .with_examples(vec![q07::NamedQueryExample::new(
        "east",
        "resources in us-east-1",
        region("region", "us-east-1")?,
    )]);
    Ok(q07::NamedQueryDefinition::new(input, schema)?)
}

fn region(name: &str, value: &str) -> TestResult<Vec<q07::NamedValue>> {
    Ok(vec![q07::NamedValue::region(
        name,
        q07::Region::new(value)?,
    )])
}

fn replacement_query(schema: &q03::SnapshotSchema) -> TestResult<q07::NamedQueryDefinition> {
    Ok(q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(1)?,
            "resources_by_region",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1 AND id = 'i-3' ORDER BY id",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        schema,
    )?)
}

#[tokio::test]
async fn consumer_filters_region_and_preserves_recovery_after_missing_binding() -> TestResult {
    let snapshot = snapshot()?;
    let definition = resources_by_region(snapshot.schema())?;
    let definitions = [definition];
    let registered_example = first(first(&definitions)?.examples())?.bindings();
    let admitted = q07::ValidatedQueryCatalog::new(
        vec![resources_by_region(snapshot.schema())?],
        snapshot.schema(),
    )?;
    let session = admitted.open_session(&snapshot)?;

    let output = session
        .run(
            q07::QueryId::new(1)?,
            registered_example,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match output {
        q03::QueryOutcome::Complete {
            columns,
            rows,
            provenance,
        } => {
            check_eq!(
                columns,
                vec![q03::ColumnSchema::new("id", q03::ScalarType::Text, false)]
            );
            check_eq!(
                rows.iter().map(|row| row.0.clone()).collect::<Vec<_>>(),
                vec![
                    vec![q03::Scalar::Text("i-1".into())],
                    vec![q03::Scalar::Text("i-2".into())],
                ]
            );
            check_eq!(provenance.revision_id, "revision-1");
            check_eq!(provenance.catalog_digest, [7; 32]);
        }
        other => return Err(format!("unexpected named query result: {other:?}").into()),
    }

    let wrong_type = session
        .run(
            q07::QueryId::new(1)?,
            &[q07::NamedValue::text("region", "us-east-1")],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(
        matches!(wrong_type, Err(q07::NamedQueryRunError::Binding(q07::BindError::WrongType(name))) if name == "region")
    );

    let missing = session
        .run(
            q07::QueryId::new(1)?,
            &[],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(
        matches!(missing, Err(q07::NamedQueryRunError::Binding(q07::BindError::MissingParameter(name))) if name == "region")
    );

    let recovered = session
        .run(
            q07::QueryId::new(1)?,
            &region("region", "us-west-2")?,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match recovered {
        q03::QueryOutcome::Complete { rows, .. } => check_eq!(
            rows.iter().map(|row| row.0.clone()).collect::<Vec<_>>(),
            vec![vec![q03::Scalar::Text("i-3".into())]]
        ),
        other => return Err(format!("unexpected recovery result: {other:?}").into()),
    }
    let final_recovery = session
        .run(
            q07::QueryId::new(1)?,
            registered_example,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match final_recovery {
        q03::QueryOutcome::Complete { rows, .. } => check_eq!(
            rows.iter().map(|row| row.0.clone()).collect::<Vec<_>>(),
            vec![
                vec![q03::Scalar::Text("i-1".into())],
                vec![q03::Scalar::Text("i-2".into())],
            ]
        ),
        other => return Err(format!("unexpected final recovery result: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn incompatible_snapshot_rejects_and_registered_example_recovers() -> TestResult {
    let compatible = snapshot()?;
    let definition = resources_by_region(compatible.schema())?;
    let definitions = [definition];
    let catalog = q07::QueryCatalog::new(&definitions, compatible.schema());
    let example = first(first(&definitions)?.examples())?.bindings();
    let mismatched_schema = q03::SnapshotSchema::new(vec![
        q03::RelationSchema::new(
            "resources",
            vec![
                q03::ColumnSchema::new("id", q03::ScalarType::Text, false),
                q03::ColumnSchema::new("region", q03::ScalarType::Integer, false),
            ],
        ),
        q03::RelationSchema::new(
            "accounts",
            vec![q03::ColumnSchema::new("id", q03::ScalarType::Text, false)],
        ),
    ])?;
    let admitted = q07::ValidatedQueryCatalog::new(
        vec![resources_by_region(compatible.schema())?],
        compatible.schema(),
    )?;
    let mismatched = q03::SnapshotTables::new(
        mismatched_schema,
        vec![q03::SnapshotTable::new(
            "resources",
            vec![vec![
                q03::Scalar::Text("i-1".into()),
                q03::Scalar::Integer(1),
            ]],
        )],
        q03::QueryProvenance::new("revision-2", 200, [8; 32]),
    )?;
    check!(matches!(
        admitted.open_session(&mismatched),
        Err(q07::NamedQueryRunError::SnapshotSchemaMismatch)
    ));
    check!(matches!(
        admitted
            .run(&q07::ValidatedQueryRequest {
                id: q07::QueryId::new(1)?,
                supplied: example,
                tables: &mismatched,
                budget: q03::QueryBudget::default(),
                cancel: &CancellationToken::new(),
            })
            .await,
        Err(q07::NamedQueryRunError::SnapshotSchemaMismatch)
    ));
    let rejected = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        example,
        &mismatched,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await?;
    check!(matches!(
        rejected,
        q03::QueryOutcome::Rejected(q03::QueryReject::Evaluation(q03::EvalError::SchemaMismatch))
    ));

    let recovered = admitted
        .open_session(&compatible)?
        .run(
            q07::QueryId::new(1)?,
            example,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match recovered {
        q03::QueryOutcome::Complete {
            rows, provenance, ..
        } => {
            check_eq!(
                rows.iter().map(|row| row.0.clone()).collect::<Vec<_>>(),
                vec![
                    vec![q03::Scalar::Text("i-1".into())],
                    vec![q03::Scalar::Text("i-2".into())],
                ]
            );
            check_eq!(provenance.revision_id, "revision-1");
        }
        other => return Err(format!("unexpected recovered result: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn unregistered_definition_is_rejected_by_public_catalog_boundary() -> TestResult {
    let snapshot = snapshot()?;
    let registered = resources_by_region(snapshot.schema())?;
    let definitions = [registered];
    let catalog = q07::QueryCatalog::new(&definitions, snapshot.schema());
    let unregistered = resources_by_region(snapshot.schema())?;
    check!(matches!(
        q07::validate_named_query(&unregistered, &catalog),
        Err(q07::NamedQueryError::NotRegistered)
    ));
    let run = q07::run_named_query(
        &catalog,
        q07::QueryId::new(2)?,
        &region("region", "us-east-1")?,
        &snapshot,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(
        matches!(run, Err(q07::NamedQueryRunError::UnknownId(id)) if id == q07::QueryId::new(2)?)
    );
    Ok(())
}

#[tokio::test]
async fn rejected_catalog_candidate_preserves_old_query_then_valid_replacement_runs() -> TestResult
{
    let snapshot = snapshot()?;
    let registered = resources_by_region(snapshot.schema())?;
    let mut catalog = q07::ValidatedQueryCatalog::new(vec![registered], snapshot.schema())?;
    let east = region("region", "us-east-1")?;
    let original_rows = match catalog
        .open_session(&snapshot)?
        .run(
            q07::QueryId::new(1)?,
            &east,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?
    {
        q03::QueryOutcome::Complete { rows, .. } => {
            rows.into_iter().map(|row| row.0).collect::<Vec<_>>()
        }
        other => return Err(format!("unexpected original catalog result: {other:?}").into()),
    };
    check_eq!(
        original_rows,
        vec![
            vec![q03::Scalar::Text("i-1".into())],
            vec![q03::Scalar::Text("i-2".into())],
        ]
    );

    let invalid_replacement = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(1)?,
            "replacement",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Integer,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        snapshot.schema(),
    )?;
    check!(matches!(
        catalog.replace(vec![invalid_replacement]),
        Err(q07::NamedQueryError::ParameterSchemaMismatch)
    ));
    let old_after_rejection = match catalog
        .open_session(&snapshot)?
        .run(
            q07::QueryId::new(1)?,
            &east,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?
    {
        q03::QueryOutcome::Complete { rows, .. } => {
            rows.into_iter().map(|row| row.0).collect::<Vec<_>>()
        }
        other => {
            return Err(format!("unexpected catalog after rejected replacement: {other:?}").into());
        }
    };
    check_eq!(old_after_rejection, original_rows);

    catalog.replace(vec![replacement_query(snapshot.schema())?])?;
    let replacement_rows = match catalog
        .open_session(&snapshot)?
        .run(
            q07::QueryId::new(1)?,
            &east,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?
    {
        q03::QueryOutcome::Complete { rows, .. } => {
            rows.into_iter().map(|row| row.0).collect::<Vec<_>>()
        }
        other => return Err(format!("unexpected successful replacement result: {other:?}").into()),
    };
    check_eq!(replacement_rows, Vec::<Vec<q03::Scalar>>::new());
    Ok(())
}

#[tokio::test]
async fn unknown_and_malformed_calls_fail_before_any_success_envelope() -> TestResult {
    let snapshot = snapshot()?;
    let definition = resources_by_region(snapshot.schema())?;
    let definitions = [definition];
    let catalog = q07::QueryCatalog::new(&definitions, snapshot.schema());
    let unknown = q07::run_named_query(
        &catalog,
        q07::QueryId::new(9)?,
        &region("region", "us-east-1")?,
        &snapshot,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(matches!(unknown, Err(q07::NamedQueryRunError::UnknownId(id)) if id.get() == 9));

    let validated = q07::validate_named_query(first(&definitions)?, &catalog)?;
    let region_value = q07::Region::new("us-east-1")?;
    let bound = q07::bind_named_query(
        &validated,
        &[q07::NamedValue::region("region", region_value)],
    )?;
    check_eq!(bound.id(), q07::QueryId::new(1)?);
    check_eq!(bound.version(), 1);
    check_eq!(bound.plan_hash(), first(&definitions)?.plan_hash());
    check!(matches!(
        q07::bind_named_query(&validated, &[q07::NamedValue::text("region", "us-east-1")]),
        Err(q07::BindError::WrongType(name)) if name == "region"
    ));
    let wrong_type_outcome = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        &[q07::NamedValue::text("region", "us-east-1")],
        &snapshot,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(
        matches!(wrong_type_outcome, Err(q07::NamedQueryRunError::Binding(q07::BindError::WrongType(name))) if name == "region")
    );
    check!(matches!(
        q07::bind_named_query(&validated, &[q07::NamedValue::region("region", q07::Region::new("us-east-1")?), q07::NamedValue::region("region", q07::Region::new("us-west-2")?)]),
        Err(q07::BindError::DuplicateParameter(name)) if name == "region"
    ));
    check!(matches!(
        q07::bind_named_query(&validated, &[q07::NamedValue::region("other", q07::Region::new("us-east-1")?)]),
        Err(q07::BindError::UnexpectedParameter(name)) if name == "other"
    ));
    let duplicate_outcome = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        &[
            q07::NamedValue::region("region", q07::Region::new("us-east-1")?),
            q07::NamedValue::region("region", q07::Region::new("us-west-2")?),
        ],
        &snapshot,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(
        matches!(duplicate_outcome, Err(q07::NamedQueryRunError::Binding(q07::BindError::DuplicateParameter(name))) if name == "region")
    );
    let unexpected_outcome = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        &[q07::NamedValue::region(
            "other",
            q07::Region::new("us-east-1")?,
        )],
        &snapshot,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(
        matches!(unexpected_outcome, Err(q07::NamedQueryRunError::Binding(q07::BindError::UnexpectedParameter(name))) if name == "other")
    );
    check!(q07::Region::new("UPPER/INVALID").is_err());
    check_eq!(q07::Region::new("a".repeat(64))?.as_str().len(), 64);
    check!(q07::Region::new("a".repeat(65)).is_err());
    check_eq!(q07::QueryId::new(u32::MAX)?.get(), u32::MAX);
    check!(q07::QueryId::new(0).is_err());
    Ok(())
}

fn simple_definition(
    schema: &q03::SnapshotSchema,
    id: u32,
) -> TestResult<q07::NamedQueryDefinition> {
    Ok(q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(id)?,
            format!("query_{id}"),
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM accounts",
        )
        .with_required_relations(vec![q07::RelationId::new("accounts")]),
        schema,
    )?)
}

fn parameterized_definition(
    schema: &q03::SnapshotSchema,
    id: u32,
    names: &[String],
) -> TestResult<q07::NamedQueryDefinition> {
    let conditions = (1..=names.len())
        .map(|index| format!("id = ${index}"))
        .collect::<Vec<_>>()
        .join(" OR ");
    let parameters = names
        .iter()
        .map(|name| q07::ParameterDefinition::new(name.clone(), q07::NamedParameterType::Text))
        .collect();
    let sql = format!("SELECT id FROM accounts WHERE {conditions}");
    Ok(q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(id)?,
            format!("query_{id}"),
            1,
            q07::QueryAction::ReadOnly,
            sql,
        )
        .with_parameters(parameters)
        .with_required_relations(vec![q07::RelationId::new("accounts")]),
        schema,
    )?)
}

fn accounts_snapshot(schema: q03::SnapshotSchema) -> TestResult<q03::SnapshotTables> {
    Ok(q03::SnapshotTables::new(
        schema,
        vec![q03::SnapshotTable::new(
            "accounts",
            vec![vec![q03::Scalar::Text("account-1".into())]],
        )],
        q03::QueryProvenance::new("revision-caps", 500, [11; 32]),
    )?)
}

#[tokio::test]
async fn catalog_definition_cap_is_enforced_at_and_above_boundary() -> TestResult {
    let schema = schema()?;
    let exact = (1..=q07::MAX_DEFINITIONS)
        .map(|index| simple_definition(&schema, u32::try_from(index)?))
        .collect::<TestResult<Vec<_>>>()?;
    let catalog = q07::ValidatedQueryCatalog::new(exact, &schema)?;
    let snapshot = accounts_snapshot(schema.clone())?;
    let session = catalog.open_session(&snapshot)?;
    let result = session
        .run(
            q07::QueryId::new(u32::try_from(q07::MAX_DEFINITIONS)?)?,
            &[],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    check!(matches!(result, q03::QueryOutcome::Complete { ref rows, .. } if rows.len() == 1));

    let over = (1..=q07::MAX_DEFINITIONS + 1)
        .map(|index| simple_definition(&schema, u32::try_from(index)?))
        .collect::<TestResult<Vec<_>>>()?;
    check!(matches!(
        q07::ValidatedQueryCatalog::new(over, &schema),
        Err(q07::NamedQueryError::CatalogLimit)
    ));
    Ok(())
}

#[tokio::test]
async fn parameter_caps_and_name_byte_bounds_apply_through_snapshot_session() -> TestResult {
    let schema = schema()?;
    let names = (1..=q07::MAX_PARAMETERS)
        .map(|index| {
            if index == 1 {
                "p".repeat(q07::MAX_PARAMETER_NAME_BYTES)
            } else {
                format!("p{index}")
            }
        })
        .collect::<Vec<_>>();
    let definition = parameterized_definition(&schema, 40, &names)?;
    let catalog = q07::ValidatedQueryCatalog::new(vec![definition], &schema)?;
    let snapshot = accounts_snapshot(schema.clone())?;
    let session = catalog.open_session(&snapshot)?;
    let missing = session
        .run(
            q07::QueryId::new(40)?,
            &[],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(
        matches!(missing, Err(q07::NamedQueryRunError::Binding(q07::BindError::MissingParameter(name))) if name.len() == q07::MAX_PARAMETER_NAME_BYTES)
    );

    let values = names
        .iter()
        .enumerate()
        .map(|(index, name)| {
            q07::NamedValue::text(name.clone(), if index == 0 { "account-1" } else { "other" })
        })
        .collect::<Vec<_>>();
    let outcome = session
        .run(
            q07::QueryId::new(40)?,
            &values,
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match outcome {
        q03::QueryOutcome::Complete { rows, .. } => check_eq!(
            rows.iter().map(|row| row.0.clone()).collect::<Vec<_>>(),
            vec![vec![q03::Scalar::Text("account-1".into())]],
        ),
        other => return Err(format!("unexpected cap-boundary result: {other:?}").into()),
    }

    let over_parameters = (1..=q07::MAX_PARAMETERS + 1)
        .map(|index| format!("p{index}"))
        .collect::<Vec<_>>();
    let over = parameterized_definition(&schema, 41, &over_parameters)?;
    check!(matches!(
        q07::ValidatedQueryCatalog::new(vec![over], &schema),
        Err(q07::NamedQueryError::ParameterLimit)
    ));
    let over_name = vec!["p".repeat(q07::MAX_PARAMETER_NAME_BYTES + 1)];
    let invalid_name = parameterized_definition(&schema, 42, &over_name)?;
    check!(matches!(
        q07::ValidatedQueryCatalog::new(vec![invalid_name], &schema),
        Err(q07::NamedQueryError::InvalidParameterName)
    ));
    Ok(())
}

#[test]
fn parameter_schema_rejects_invalid_names_duplicates_and_type_drift() -> TestResult {
    let schema = schema()?;
    let invalid_name = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(10)?,
            "invalid_name",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "bad-name",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        &schema,
    )?;
    let catalog = [invalid_name];
    let inner_catalog = q07::QueryCatalog::new(&catalog, &schema);
    check!(matches!(
        q07::validate_named_query(first(inner_catalog.definitions())?, &inner_catalog),
        Err(q07::NamedQueryError::InvalidParameterName)
    ));

    let control_name = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(14)?,
            "control_name",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "bad\u{0001}name",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        &schema,
    )?;
    let next_catalog = [control_name];
    let query_catalog = q07::QueryCatalog::new(&next_catalog, &schema);
    check!(matches!(
        q07::validate_named_query(first(query_catalog.definitions())?, &query_catalog),
        Err(q07::NamedQueryError::InvalidParameterName)
    ));

    let duplicate_parameters = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(11)?,
            "duplicate_parameters",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![
            q07::ParameterDefinition::new("region", q07::NamedParameterType::Region),
            q07::ParameterDefinition::new("region", q07::NamedParameterType::Region),
        ])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        &schema,
    )?;
    let checked_catalog = [duplicate_parameters];
    let schema_catalog = q07::QueryCatalog::new(&checked_catalog, &schema);
    check!(
        matches!(q07::validate_named_query(first(schema_catalog.definitions())?, &schema_catalog), Err(q07::NamedQueryError::DuplicateParameter(name)) if name == "region")
    );

    let wrong_type = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(12)?,
            "wrong_parameter_type",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Integer,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        &schema,
    )?;
    let queried_catalog = [wrong_type];
    let candidate_catalog = q07::QueryCatalog::new(&queried_catalog, &schema);
    check!(matches!(
        q07::validate_named_query(first(candidate_catalog.definitions())?, &candidate_catalog),
        Err(q07::NamedQueryError::ParameterSchemaMismatch)
    ));

    let boundary = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(15)?,
            "bounded_examples",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")])
        .with_examples(vec![
            q07::NamedQueryExample::new(
                "e",
                "d".repeat(q07::MAX_EXAMPLE_BYTES - 1),
                region("region", "us-east-1")?
            );
            q07::MAX_EXAMPLES
        ]),
        &schema,
    )?;
    let boundary_catalog = [boundary];
    let catalog_schema = q07::QueryCatalog::new(&boundary_catalog, &schema);
    check!(
        q07::validate_named_query(first(catalog_schema.definitions())?, &catalog_schema).is_ok()
    );
    let missing_example = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(17)?,
            "missing_example",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")])
        .with_examples(vec![q07::NamedQueryExample::new(
            "missing",
            "no values",
            Vec::new(),
        )]),
        &schema,
    )?;
    let missing_example_catalog = [missing_example];
    let current_catalog = q07::QueryCatalog::new(&missing_example_catalog, &schema);
    check!(
        matches!(q07::validate_named_query(first(&missing_example_catalog)?, &current_catalog),
        Err(q07::NamedQueryError::InvalidExampleBindings(q07::BindError::MissingParameter(name))) if name == "region")
    );

    let wrong_type_example = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(18)?,
            "wrong_type_example",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")])
        .with_examples(vec![q07::NamedQueryExample::new(
            "wrong",
            "wrong type",
            vec![q07::NamedValue::text("region", "us-east-1")],
        )]),
        &schema,
    )?;
    let wrong_type_example_catalog = [wrong_type_example];
    let wrong_type_catalog = q07::QueryCatalog::new(&wrong_type_example_catalog, &schema);
    check!(
        matches!(q07::validate_named_query(first(&wrong_type_example_catalog)?, &wrong_type_catalog),
        Err(q07::NamedQueryError::InvalidExampleBindings(q07::BindError::WrongType(name))) if name == "region")
    );

    let mut over_examples = vec![
        q07::NamedQueryExample::new(
            "e",
            "d".repeat(q07::MAX_EXAMPLE_BYTES - 1),
            region("region", "us-east-1")?
        );
        q07::MAX_EXAMPLES
    ];
    if let Some(last) = over_examples.last_mut() {
        last.description.push('d');
    }
    let oversized = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(16)?,
            "oversized_example",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")])
        .with_examples(over_examples),
        &schema,
    )?;
    let next_catalog = [oversized];
    let validated_catalog = q07::QueryCatalog::new(&next_catalog, &schema);
    check!(matches!(
        q07::validate_named_query(first(validated_catalog.definitions())?, &validated_catalog),
        Err(q07::NamedQueryError::ExampleLimit)
    ));
    Ok(())
}

#[tokio::test]
async fn catalog_validation_rejects_duplicates_actions_and_dependency_drift() -> TestResult {
    let schema = schema()?;
    let definition = resources_by_region(&schema)?;
    let duplicates = [definition, resources_by_region(&schema)?];
    let catalog = q07::QueryCatalog::new(&duplicates, &schema);
    check!(
        matches!(q07::validate_named_query(first(&duplicates)?, &catalog), Err(q07::NamedQueryError::DuplicateId(id)) if id == q07::QueryId::new(1)?)
    );
    let duplicate_outcome = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        &[],
        &snapshot()?,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(
        matches!(duplicate_outcome, Err(q07::NamedQueryRunError::Validation(q07::NamedQueryError::DuplicateId(id))) if id == q07::QueryId::new(1)?)
    );

    let unsupported = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(2)?,
            "unsupported_action",
            1,
            q07::QueryAction::Unsupported("write".to_owned()),
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        &schema,
    )?;
    let unsupported_catalog = [unsupported];
    let next_catalog = q07::QueryCatalog::new(&unsupported_catalog, &schema);
    check!(matches!(
        q07::validate_named_query(first(&unsupported_catalog)?, &next_catalog),
        Err(q07::NamedQueryError::UnsupportedAction)
    ));
    let unsupported_outcome = q07::run_named_query(
        &next_catalog,
        q07::QueryId::new(2)?,
        &[],
        &snapshot()?,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(matches!(
        unsupported_outcome,
        Err(q07::NamedQueryRunError::Validation(
            q07::NamedQueryError::UnsupportedAction
        ))
    ));

    let wrong_version = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(4)?,
            "wrong_version",
            2,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        &schema,
    )?;
    let wrong_version_catalog = [wrong_version];
    let next_catalog = q07::QueryCatalog::new(&wrong_version_catalog, &schema);
    check!(matches!(
        q07::validate_named_query(first(&wrong_version_catalog)?, &next_catalog),
        Err(q07::NamedQueryError::UnsupportedVersion(2))
    ));
    let unsupported_version_outcome = q07::run_named_query(
        &next_catalog,
        q07::QueryId::new(4)?,
        &[],
        &snapshot()?,
        q03::QueryBudget::default(),
        &CancellationToken::new(),
    )
    .await;
    check!(matches!(
        unsupported_version_outcome,
        Err(q07::NamedQueryRunError::Validation(
            q07::NamedQueryError::UnsupportedVersion(2)
        ))
    ));

    let mismatched = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(3)?,
            "wrong_dependency",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Region,
        )])
        .with_required_relations(vec![q07::RelationId::new("accounts")]),
        &schema,
    )?;

    let mismatched_catalog = [mismatched];
    let next_catalog = q07::QueryCatalog::new(&mismatched_catalog, &schema);
    check!(matches!(
        q07::validate_named_query(first(&mismatched_catalog)?, &next_catalog),
        Err(q07::NamedQueryError::DependencyMismatch)
    ));
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig {
        rng_seed: proptest::test_runner::RngSeed::Fixed(2907),
        ..ProptestConfig::default()
    })]

    #[test]
    fn valid_region_input_is_preserved(suffix in "[a-z0-9-]{0,40}") {
        let value = format!("us-west-{suffix}");
        let region = q07::Region::new(value.clone());
        prop_assert!(region.is_ok());
        if let Ok(resolved_region) = region {
            prop_assert_eq!(resolved_region.as_str(), value.as_str());
        }
        let mutated = format!("{value}/");
        prop_assert!(q07::Region::new(mutated).is_err());
    }
}

#[tokio::test]
async fn text_binding_accepts_exact_byte_limit_and_rejects_adjacent_value() -> TestResult {
    let schema = schema()?;
    let definition = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(20)?,
            "resource_by_id",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE id = $1",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "id",
            q07::NamedParameterType::Text,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        &schema,
    )?;
    let exact_value = "x".repeat(q07::MAX_VALUE_BYTES);
    let exact_snapshot = q03::SnapshotTables::new(
        schema.clone(),
        vec![q03::SnapshotTable::new(
            "resources",
            vec![vec![
                q03::Scalar::Text(exact_value.clone().into()),
                q03::Scalar::Text("us-east-1".into()),
            ]],
        )],
        q03::QueryProvenance::new("revision-exact-limit", 300, [9; 32]),
    )?;
    let admitted = q07::ValidatedQueryCatalog::new(vec![definition], &schema)?;
    let session = admitted.open_session(&exact_snapshot)?;
    let missing = session
        .run(
            q07::QueryId::new(20)?,
            &[],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(
        matches!(missing, Err(q07::NamedQueryRunError::Binding(q07::BindError::MissingParameter(name))) if name == "id")
    );
    let exact = session
        .run(
            q07::QueryId::new(20)?,
            &[q07::NamedValue::text("id", exact_value.clone())],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match exact {
        q03::QueryOutcome::Complete { rows, .. } => check_eq!(
            rows.iter().map(|row| row.0.clone()).collect::<Vec<_>>(),
            vec![vec![q03::Scalar::Text(exact_value.into())]],
        ),
        other => return Err(format!("unexpected exact-limit result: {other:?}").into()),
    }
    let over = session
        .run(
            q07::QueryId::new(20)?,
            &[q07::NamedValue::text(
                "id",
                "x".repeat(q07::MAX_VALUE_BYTES + 1),
            )],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    check!(matches!(
        over,
        Err(q07::NamedQueryRunError::Binding(q07::BindError::ValueLimit))
    ));
    Ok(())
}

#[tokio::test]
async fn sql_looking_text_binding_is_treated_as_literal_data() -> TestResult {
    let schema = schema()?;
    let injection_literal = "us-east-1' OR 1=1 --";
    let injection_snapshot = q03::SnapshotTables::new(
        schema,
        vec![q03::SnapshotTable::new(
            "resources",
            vec![
                vec![
                    q03::Scalar::Text("literal-row".into()),
                    q03::Scalar::Text(injection_literal.into()),
                ],
                vec![
                    q03::Scalar::Text("ordinary-id".into()),
                    q03::Scalar::Text("us-east-1".into()),
                ],
            ],
        )],
        q03::QueryProvenance::new("revision-literal-binding", 400, [10; 32]),
    )?;
    let literal_definition = q07::NamedQueryDefinition::new(
        q07::NamedQueryInput::new(
            q07::QueryId::new(21)?,
            "resource_by_region_text",
            1,
            q07::QueryAction::ReadOnly,
            "SELECT id FROM resources WHERE region = $1 ORDER BY id",
        )
        .with_parameters(vec![q07::ParameterDefinition::new(
            "region",
            q07::NamedParameterType::Text,
        )])
        .with_required_relations(vec![q07::RelationId::new("resources")]),
        injection_snapshot.schema(),
    )?;
    let literal_catalog =
        q07::ValidatedQueryCatalog::new(vec![literal_definition], injection_snapshot.schema())?;
    let literal_session = literal_catalog.open_session(&injection_snapshot)?;
    let literal_result = literal_session
        .run(
            q07::QueryId::new(21)?,
            &[q07::NamedValue::text("region", injection_literal)],
            q03::QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match literal_result {
        q03::QueryOutcome::Complete { rows, .. } => check_eq!(
            rows.iter().map(|row| row.0.clone()).collect::<Vec<_>>(),
            vec![vec![q03::Scalar::Text("literal-row".into())]],
        ),
        other => return Err(format!("unexpected literal binding result: {other:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn exact_row_limit_is_complete_and_one_over_is_truncated() -> TestResult {
    let snapshot = snapshot()?;
    let definition = resources_by_region(snapshot.schema())?;
    let definitions = [definition];
    let catalog = q07::QueryCatalog::new(&definitions, snapshot.schema());
    let exact = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        &region("region", "us-east-1")?,
        &snapshot,
        q03::QueryBudget {
            max_rows: 2,
            ..q03::QueryBudget::default()
        },
        &CancellationToken::new(),
    )
    .await?;
    check!(matches!(exact, q03::QueryOutcome::Complete { ref rows, .. } if rows.len() == 2));

    let under = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        &region("region", "us-east-1")?,
        &snapshot,
        q03::QueryBudget {
            max_rows: 3,
            ..q03::QueryBudget::default()
        },
        &CancellationToken::new(),
    )
    .await?;
    check!(matches!(under, q03::QueryOutcome::Complete { ref rows, .. } if rows.len() == 2));

    let over = q07::run_named_query(
        &catalog,
        q07::QueryId::new(1)?,
        &region("region", "us-east-1")?,
        &snapshot,
        q03::QueryBudget {
            max_rows: 1,
            ..q03::QueryBudget::default()
        },
        &CancellationToken::new(),
    )
    .await?;
    check!(
        matches!(over, q03::QueryOutcome::Truncated { ref rows, reason: q03::TruncationReason::RowLimit, .. } if rows.len() == 1)
    );
    Ok(())
}
