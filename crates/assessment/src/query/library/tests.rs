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
                    Subject::Instances.catalog_kind(),
                    "111111111111",
                    "us-east-1",
                    "i-a",
                    "running",
                    true,
                    true,
                    None,
                ),
                resource_row(
                    Subject::Instances.catalog_kind(),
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
    kind: &str,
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
        Scalar::Text(kind.into()),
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

fn vpc_row(
    account: &str,
    region: &str,
    id: &str,
    state: &str,
    state_observed: bool,
    complete: bool,
    reason: Option<&str>,
) -> Vec<Scalar> {
    resource_row(
        Subject::Vpcs.catalog_kind(),
        account,
        region,
        id,
        state,
        state_observed,
        complete,
        reason,
    )
}

fn vpc_coverage(
    scopes: &[(&str, &str, ScopeStatus)],
) -> Result<CoverageReport, Box<dyn std::error::Error>> {
    let kind = Kind::parse(Subject::Vpcs.catalog_kind())?;
    let built = scopes
        .iter()
        .map(|(account, region, status)| -> Result<ScopeCoverage, Box<dyn std::error::Error>> {
            Ok(ScopeCoverage::new(
                AccountId::parse(account)?,
                Region::parse(region)?,
                kind.clone(),
                *status,
            ))
        })
        .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    Ok(CoverageReport::from_scopes(built)?)
}

fn vpc_fixture() -> Result<(SnapshotSchema, SnapshotTables, CoverageReport), Box<dyn std::error::Error>>
{
    let schema = inventory_snapshot_schema()?;
    let tables = SnapshotTables::new(
        schema.clone(),
        vec![SnapshotTable::new(
            INVENTORY_RELATION,
            vec![
                vpc_row("111111111111", "us-east-1", "vpc-a", "available", true, true, None),
                vpc_row("111111111111", "us-east-1", "vpc-b", "available", true, true, None),
                vpc_row("111111111111", "eu-west-1", "vpc-e", "available", false, true, None),
                vpc_row("222222222222", "us-west-2", "vpc-c", "pending", true, true, None),
                vpc_row(
                    "222222222222",
                    "us-west-2",
                    "vpc-d",
                    "available",
                    true,
                    false,
                    Some("detail-decode-failed"),
                ),
            ],
        )],
        QueryProvenance::new("revision-ailib04", 1, [9; 32]),
    )?;
    let coverage = vpc_coverage(&[
        ("111111111111", "us-east-1", ScopeStatus::Complete),
        ("111111111111", "eu-west-1", ScopeStatus::Complete),
        ("222222222222", "us-west-2", ScopeStatus::Complete),
    ])?;
    Ok((schema, tables, coverage))
}

#[tokio::test]
async fn vpc_all_five_questions_match_exact_two_account_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, coverage) = vpc_fixture()?;
    let library = InventoryLibrary::new(&schema)?;
    let cancel = CancellationToken::new();
    let run = |question: Question| {
        library.run(
            Subject::Vpcs,
            question,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &cancel,
        )
    };

    let identifiers = run(Question::Identifiers).await?;
    match identifiers {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("eu-west-1".into()),
                    Scalar::Text("vpc-e".into()),
                ]),
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("vpc-a".into()),
                ]),
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("vpc-b".into()),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("vpc-c".into()),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("vpc-d".into()),
                ]),
            ]
        ),
        outcome => return Err(format!("expected complete VPC identifiers, got {outcome:?}").into()),
    }

    let account_counts = run(Question::CountByAccount).await?;
    match account_counts {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(3)]),
                EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)]),
            ]
        ),
        outcome => return Err(format!("expected complete VPC account counts, got {outcome:?}").into()),
    }

    let region_counts = run(Question::CountByRegion).await?;
    match region_counts {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![Scalar::Text("eu-west-1".into()), Scalar::Integer(1)]),
                EvalRow(vec![Scalar::Text("us-east-1".into()), Scalar::Integer(2)]),
                EvalRow(vec![Scalar::Text("us-west-2".into()), Scalar::Integer(2)]),
            ]
        ),
        outcome => return Err(format!("expected complete VPC region counts, got {outcome:?}").into()),
    }

    let states = run(Question::ByState).await?;
    match states {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("available".into()),
                    Scalar::Integer(2),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("available".into()),
                    Scalar::Integer(1),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("pending".into()),
                    Scalar::Integer(1),
                ]),
            ]
        ),
        outcome => return Err(format!("expected complete VPC state groups, got {outcome:?}").into()),
    }

    let missing = run(Question::MissingDetails).await?;
    match missing {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("vpc-d".into()),
                Scalar::Text("detail-decode-failed".into()),
            ])]
        ),
        outcome => {
            return Err(format!("expected complete VPC missing-detail evidence, got {outcome:?}").into())
        }
    }

    let filtered = library
        .run(
            Subject::Vpcs,
            Question::Identifiers,
            &tables,
            &coverage,
            Some("111111111111"),
            Some("us-east-1"),
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match filtered {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("vpc-a".into()),
                ]),
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Text("vpc-b".into()),
                ]),
            ]
        ),
        outcome => return Err(format!("expected filtered VPC identifiers, got {outcome:?}").into()),
    }
    Ok(())
}

#[tokio::test]
async fn vpc_scope_removed_rejects_without_zero_or_cross_account_match()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, coverage) = vpc_fixture()?;
    let library = InventoryLibrary::new(&schema)?;
    let valid = library
        .run(
            Subject::Vpcs,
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
        matches!(valid, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(3)]),
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)]),
        ])
    );

    let degraded = vpc_coverage(&[
        ("111111111111", "us-east-1", ScopeStatus::Unknown(CoverageFailure::Partial)),
        ("111111111111", "eu-west-1", ScopeStatus::Complete),
        ("222222222222", "us-west-2", ScopeStatus::Complete),
    ])?;

    for question in Question::ALL {
        let rejected = library
            .run(
                Subject::Vpcs,
                question,
                &tables,
                &degraded,
                Some("111111111111"),
                Some("us-east-1"),
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await;
        assert!(
            matches!(rejected, Err(LibraryRunError::CoverageIncomplete)),
            "question {question:?} against the incomplete a1/us-east-1 scope must reject"
        );
        let unfiltered = library
            .run(
                Subject::Vpcs,
                question,
                &tables,
                &degraded,
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await;
        assert!(
            matches!(unfiltered, Err(LibraryRunError::CoverageIncomplete)),
            "question {question:?} unfiltered must reject while any matching scope is incomplete"
        );
    }

    let intact_scope = library
        .run(
            Subject::Vpcs,
            Question::Identifiers,
            &tables,
            &degraded,
            Some("222222222222"),
            Some("us-west-2"),
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    match intact_scope {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("vpc-c".into()),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Text("us-west-2".into()),
                    Scalar::Text("vpc-d".into()),
                ]),
            ]
        ),
        outcome => return Err(format!("expected intact-scope VPC identifiers, got {outcome:?}").into()),
    }

    let by_state_partial_account = library
        .run(
            Subject::Vpcs,
            Question::ByState,
            &tables,
            &degraded,
            Some("111111111111"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(
        by_state_partial_account,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    Ok(())
}

#[tokio::test]
async fn vpc_reordered_inputs_and_repeated_identity_stay_deterministic()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, tables, coverage) = vpc_fixture()?;
    let library = InventoryLibrary::new(&schema)?;
    let reversed_tables = SnapshotTables::new(
        schema.clone(),
        vec![SnapshotTable::new(
            INVENTORY_RELATION,
            tables
                .tables()
                .iter()
                .find(|table| table.name() == INVENTORY_RELATION)
                .ok_or("inventory relation missing from fixture")?
                .rows()
                .iter()
                .rev()
                .cloned()
                .collect(),
        )],
        QueryProvenance::new("revision-ailib04-reordered", 1, [9; 32]),
    )?;

    for tables_variant in [&tables, &reversed_tables] {
        let identifiers = library
            .run(
                Subject::Vpcs,
                Question::Identifiers,
                &tables_variant,
                &coverage,
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await?;
        match identifiers {
            QueryOutcome::Complete { rows, .. } => assert_eq!(
                rows,
                vec![
                    EvalRow(vec![
                        Scalar::Text("111111111111".into()),
                        Scalar::Text("eu-west-1".into()),
                        Scalar::Text("vpc-e".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("111111111111".into()),
                        Scalar::Text("us-east-1".into()),
                        Scalar::Text("vpc-a".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("111111111111".into()),
                        Scalar::Text("us-east-1".into()),
                        Scalar::Text("vpc-b".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("222222222222".into()),
                        Scalar::Text("us-west-2".into()),
                        Scalar::Text("vpc-c".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("222222222222".into()),
                        Scalar::Text("us-west-2".into()),
                        Scalar::Text("vpc-d".into()),
                    ]),
                ]
            ),
            outcome => return Err(format!("expected deterministic VPC identifiers, got {outcome:?}").into()),
        }
        let counts = library
            .run(
                Subject::Vpcs,
                Question::CountByAccount,
                &tables_variant,
                &coverage,
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await?;
        match counts {
            QueryOutcome::Complete { rows, .. } => assert_eq!(
                rows,
                vec![
                    EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(3)]),
                    EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)]),
                ]
            ),
            outcome => return Err(format!("expected deterministic VPC counts, got {outcome:?}").into()),
        }
    }

    let first = library
        .run(
            Subject::Vpcs,
            Question::CountByAccount,
            &tables,
            &coverage,
            Some("111111111111"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    let second = library
        .run(
            Subject::Vpcs,
            Question::CountByAccount,
            &tables,
            &coverage,
            Some("111111111111"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert_eq!(first, second);
    assert!(
        matches!(first, QueryOutcome::Complete { rows, .. } if rows == vec![EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(3)])])
    );
    Ok(())
}
