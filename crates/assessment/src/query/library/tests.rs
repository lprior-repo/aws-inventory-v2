use super::*;
use crate::query::library::projection::{CoverageFailure, ScopeCoverage, ScopeStatus};
use crate::query::q03::{EvalRow, QueryProvenance, Scalar, SnapshotTable, TruncationReason};
use inventory_core::inventory::{AccountId, Kind, Region};

fn fixture() -> Result<(SnapshotSchema, SnapshotTables, CoverageReport), Box<dyn std::error::Error>>
{
    let schema = inventory_snapshot_schema()?;
    let tables = SnapshotTables::new(
        schema.clone(),
        vec![SnapshotTable::new(
            INVENTORY_RELATION,
            vec![
                resource_row(
                    "111111111111",
                    "us-east-1",
                    "i-a",
                    "running",
                    true,
                    true,
                    None,
                ),
                resource_row(
                    "222222222222",
                    "us-west-2",
                    "i-b",
                    "stopped",
                    true,
                    false,
                    Some("detail-unavailable"),
                ),
            ],
        )],
        QueryProvenance::new("revision-1", 1, [7; 32]),
    )?;
    Ok((
        schema,
        tables,
        test_coverage(ScopeStatus::Complete, ScopeStatus::Complete)?,
    ))
}

fn resource_row(
    account: &str,
    region: &str,
    id: &str,
    state: &str,
    state_observed: bool,
    complete: bool,
    reason: Option<&str>,
) -> Vec<Scalar> {
    vec![
        Scalar::Text(account.into()),
        Scalar::Text(region.into()),
        Scalar::Text(Subject::Instances.catalog_kind().into()),
        Scalar::Text(id.into()),
        Scalar::Text(state.into()),
        Scalar::Boolean(state_observed),
        Scalar::Boolean(complete),
        reason.map_or(Scalar::Null, |value| Scalar::Text(value.into())),
    ]
}

fn test_coverage(
    account_a: ScopeStatus,
    account_b: ScopeStatus,
) -> Result<CoverageReport, Box<dyn std::error::Error>> {
    let kind = Kind::parse(Subject::Instances.catalog_kind())?;
    let scopes = vec![
        ScopeCoverage::new(
            AccountId::parse("111111111111")?,
            Region::parse("us-east-1")?,
            kind.clone(),
            account_a,
        ),
        ScopeCoverage::new(
            AccountId::parse("222222222222")?,
            Region::parse("us-west-2")?,
            kind,
            account_b,
        ),
    ];
    Ok(CoverageReport::from_scopes(scopes)?)
}

#[test]
fn registry_definitions_have_stable_ids_names_and_catalog_contracts()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    assert_eq!(library.packs().len(), Subject::ALL.len());
    for (index, subject) in Subject::ALL.iter().copied().enumerate() {
        let pack = library
            .pack(subject)
            .ok_or("subject missing from inventory library")?;
        assert_eq!(pack.subject(), subject);
        assert_eq!(pack.definitions().len(), Question::ALL.len());
        assert_eq!(
            pack.definitions()
                .iter()
                .map(|definition| definition.name())
                .collect::<Vec<_>>(),
            Question::ALL
                .iter()
                .map(|question| format!("ailib{:02}.{}", subject.pack_number(), question.slug()))
                .collect::<Vec<_>>()
                .iter()
                .map(String::as_str)
                .collect::<Vec<_>>()
        );
        for question in Question::ALL {
            let id = pack.query_id(question)?;
            assert_eq!(id.get(), question.id_value(subject));
            assert_eq!(
                id.get(),
                u32::from(subject.pack_number()) * 10 + question.ordinal()
            );
            let expected_name = format!("ailib{:02}.{}", subject.pack_number(), question.slug());
            let definition = pack
                .definitions()
                .iter()
                .find(|definition| definition.id() == id)
                .ok_or("query ID missing from subject catalog")?;
            assert_eq!(definition.name(), expected_name);
            assert_eq!(definition.examples().len(), 1);
            assert!(
                definition.examples()[0]
                    .description
                    .contains("Input units:")
            );
            assert!(
                definition.examples()[0]
                    .description
                    .contains("Eligibility:")
            );
            assert!(
                definition.examples()[0]
                    .description
                    .contains("SQL result schema:")
            );
            assert_eq!(definition.parameters().len(), 3);
            assert!(
                definition
                    .parameters()
                    .iter()
                    .all(|parameter| parameter.value_type == NamedParameterType::Text)
            );
        }
        assert_eq!(usize::from(subject.pack_number()), index + 1);
    }
    Ok(())
}

#[tokio::test]
async fn named_inventory_questions_run_against_offline_snapshot()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, coverage) = fixture()?;
    let pack = InventoryPack::new(Subject::Instances, &schema)?;
    assert_eq!(pack.definitions().len(), 5);
    for question in Question::ALL {
        assert_eq!(
            pack.definitions()
                .iter()
                .filter(|definition| definition
                    .name()
                    .ends_with(question.documentation().stable_name))
                .count(),
            1
        );
    }
    let consumer = InventoryLibrary::new(&schema)?;
    let ids = consumer
        .run(
            Subject::Instances,
            Question::Identifiers,
            &tables,
            &coverage,
            Some("111111111111"),
            Some("us-east-1"),
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match ids {
        QueryOutcome::Complete { columns, rows, .. } => {
            assert_eq!(
                columns
                    .iter()
                    .map(|column| column.name.as_str())
                    .collect::<Vec<_>>(),
                ["account_id", "region", "resource_id"]
            );
            assert_eq!(
                rows,
                vec![EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("i-a".into())
                ])]
            );
        }
        outcome => {
            return Err(format!("expected complete identifier result, got {outcome:?}").into());
        }
    }
    let account_counts = consumer
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match account_counts {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Integer(1)
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Integer(1)
                ]),
            ]
        ),
        outcome => {
            return Err(format!("expected complete account-count result, got {outcome:?}").into());
        }
    }
    let region_counts = consumer
        .run(
            Subject::Instances,
            Question::CountByRegion,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match region_counts {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![Scalar::Text("us-east-1".into()), Scalar::Integer(1)]),
                EvalRow(vec![Scalar::Text("us-west-2".into()), Scalar::Integer(1)]),
            ]
        ),
        outcome => {
            return Err(format!("expected complete region-count result, got {outcome:?}").into());
        }
    }
    let states = consumer
        .run(
            Subject::Instances,
            Question::ByState,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match states {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("running".into()),
                    Scalar::Integer(1)
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("stopped".into()),
                    Scalar::Integer(1)
                ]),
            ]
        ),
        outcome => return Err(format!("expected complete state result, got {outcome:?}").into()),
    }
    let missing = consumer
        .run(
            Subject::Instances,
            Question::MissingDetails,
            &tables,
            &coverage,
            Some("222222222222"),
            Some("us-west-2"),
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match missing {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("i-b".into()),
                Scalar::Text("detail-unavailable".into()),
            ])]
        ),
        outcome => {
            return Err(format!("expected complete missing-detail result, got {outcome:?}").into());
        }
    }
    Ok(())
}

#[tokio::test]
async fn unavailable_coverage_is_rejected_instead_of_reporting_zero()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, coverage) = fixture()?;
    let pack = InventoryPack::new(Subject::Instances, &schema)?;
    let incomplete = test_coverage(
        ScopeStatus::Unknown(CoverageFailure::MissingScope),
        ScopeStatus::Complete,
    )?;
    let library = InventoryLibrary::new(&schema)?;
    let unfiltered = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &tables,
            &incomplete,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        unfiltered,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    let unknown_scope = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &tables,
            &incomplete,
            Some("111111111111"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        unknown_scope,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    let no_scope = CoverageReport::from_scopes(Vec::new())?;
    let no_scope_outcome = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &tables,
            &no_scope,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        no_scope_outcome,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    let covered_account = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &tables,
            &incomplete,
            Some("222222222222"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(covered_account, QueryOutcome::Complete { rows, .. } if rows == vec![EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(1)])])
    );
    let recovered = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(recovered, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(1)]),
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(1)]),
        ])
    );
    Ok(())
}

fn snapshot_resource_row(
    account: &str,
    region: &str,
    id: &str,
    state: &str,
    state_observed: bool,
    complete: bool,
    reason: Option<&str>,
) -> Vec<Scalar> {
    vec![
        Scalar::Text(account.into()),
        Scalar::Text(region.into()),
        Scalar::Text(Subject::Snapshots.catalog_kind().into()),
        Scalar::Text(id.into()),
        Scalar::Text(state.into()),
        Scalar::Boolean(state_observed),
        Scalar::Boolean(complete),
        reason.map_or(Scalar::Null, |value| Scalar::Text(value.into())),
    ]
}

fn snapshot_coverage(
    account_a: ScopeStatus,
    account_b: ScopeStatus,
) -> Result<CoverageReport, Box<dyn std::error::Error>> {
    let kind = Kind::parse(Subject::Snapshots.catalog_kind())?;
    let scopes = vec![
        ScopeCoverage::new(
            AccountId::parse("111111111111")?,
            Region::parse("us-east-1")?,
            kind.clone(),
            account_a,
        ),
        ScopeCoverage::new(
            AccountId::parse("222222222222")?,
            Region::parse("us-west-2")?,
            kind,
            account_b,
        ),
    ];
    Ok(CoverageReport::from_scopes(scopes)?)
}

fn snapshot_fixture()
-> Result<(SnapshotSchema, SnapshotTables, CoverageReport), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let tables = SnapshotTables::new(
        schema.clone(),
        vec![SnapshotTable::new(
            INVENTORY_RELATION,
            vec![
                snapshot_resource_row(
                    "111111111111",
                    "us-east-1",
                    "snap-a",
                    "completed",
                    true,
                    true,
                    None,
                ),
                snapshot_resource_row(
                    "222222222222",
                    "us-west-2",
                    "snap-b",
                    "error",
                    true,
                    false,
                    Some("detail-unavailable"),
                ),
            ],
        )],
        QueryProvenance::new("revision-1", 1, [7; 32]),
    )?;
    Ok((
        schema,
        tables,
        snapshot_coverage(ScopeStatus::Complete, ScopeStatus::Complete)?,
    ))
}

#[tokio::test]
async fn snapshot_questions_run_against_two_account_fixture()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, coverage) = snapshot_fixture()?;
    let library = InventoryLibrary::new(&schema)?;
    let pack = library
        .pack(Subject::Snapshots)
        .ok_or("snapshot pack missing")?;
    assert_eq!(pack.definitions().len(), 5);

    let identifiers = library
        .run(
            Subject::Snapshots,
            Question::Identifiers,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match identifiers {
        QueryOutcome::Complete { columns, rows, .. } => {
            assert_eq!(
                columns
                    .iter()
                    .map(|column| column.name.as_str())
                    .collect::<Vec<_>>(),
                ["account_id", "region", "resource_id"]
            );
            assert_eq!(
                rows,
                vec![
                    EvalRow(vec![
                        Scalar::Text("111111111111".into()),
                        Scalar::Text("us-east-1".into()),
                        Scalar::Text("snap-a".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("222222222222".into()),
                        Scalar::Text("us-west-2".into()),
                        Scalar::Text("snap-b".into()),
                    ]),
                ]
            );
        }
        outcome => {
            return Err(
                format!("expected complete snapshot identifier result, got {outcome:?}").into(),
            );
        }
    }

    let account_counts = library
        .run(
            Subject::Snapshots,
            Question::CountByAccount,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match account_counts {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Integer(1),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Integer(1),
                ]),
            ]
        ),
        outcome => {
            return Err(format!(
                "expected complete snapshot account-count result, got {outcome:?}"
            )
            .into());
        }
    }

    let region_counts = library
        .run(
            Subject::Snapshots,
            Question::CountByRegion,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match region_counts {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![Scalar::Text("us-east-1".into()), Scalar::Integer(1)]),
                EvalRow(vec![Scalar::Text("us-west-2".into()), Scalar::Integer(1)]),
            ]
        ),
        outcome => {
            return Err(
                format!("expected complete snapshot region-count result, got {outcome:?}").into(),
            );
        }
    }

    let states = library
        .run(
            Subject::Snapshots,
            Question::ByState,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match states {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("completed".into()),
                    Scalar::Integer(1),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("error".into()),
                    Scalar::Integer(1),
                ]),
            ]
        ),
        outcome => {
            return Err(format!("expected complete snapshot state result, got {outcome:?}").into());
        }
    }

    let missing = library
        .run(
            Subject::Snapshots,
            Question::MissingDetails,
            &tables,
            &coverage,
            Some("222222222222"),
            Some("us-west-2"),
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match missing {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("snap-b".into()),
                Scalar::Text("detail-unavailable".into()),
            ])]
        ),
        outcome => {
            return Err(format!(
                "expected complete snapshot missing-detail result, got {outcome:?}"
            )
            .into());
        }
    }
    Ok(())
}

#[tokio::test]
async fn snapshot_coverage_removed_from_one_scope_invents_no_zero_or_cross_account_match()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, _) = snapshot_fixture()?;
    let degraded = snapshot_coverage(
        ScopeStatus::Complete,
        ScopeStatus::Unknown(CoverageFailure::MissingScope),
    )?;
    let library = InventoryLibrary::new(&schema)?;

    let unfiltered = library
        .run(
            Subject::Snapshots,
            Question::CountByAccount,
            &tables,
            &degraded,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        unfiltered,
        Err(LibraryRunError::CoverageIncomplete)
    ));

    let account_b = library
        .run(
            Subject::Snapshots,
            Question::CountByAccount,
            &tables,
            &degraded,
            Some("222222222222"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        account_b,
        Err(LibraryRunError::CoverageIncomplete)
    ));

    let account_a = library
        .run(
            Subject::Snapshots,
            Question::Identifiers,
            &tables,
            &degraded,
            Some("111111111111"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match account_a {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![EvalRow(vec![
                Scalar::Text("111111111111".into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("snap-a".into()),
            ])]
        ),
        outcome => {
            return Err(format!(
                "expected complete account-a snapshot identifiers, got {outcome:?}"
            )
            .into());
        }
    }
    Ok(())
}

#[tokio::test]
async fn cancellation_and_output_budget_remain_query_runner_outcomes()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, coverage) = fixture()?;
    let pack = InventoryPack::new(Subject::Instances, &schema)?;
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let outcome = pack
        .run(
            Question::Identifiers,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &cancelled,
        )
        .await?;
    assert_eq!(outcome, QueryOutcome::Cancelled);
    let mut budget = QueryBudget::default();
    budget.max_rows = 1;
    let limited = pack
        .run(
            Question::Identifiers,
            &tables,
            &coverage,
            None,
            None,
            budget,
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(limited, QueryOutcome::Truncated { reason: TruncationReason::RowLimit, rows, .. } if rows == vec![EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Text("us-east-1".into()), Scalar::Text("i-a".into())])])
    );
    Ok(())
}
