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
        test_coverage(
            Subject::Instances.catalog_kind(),
            ScopeStatus::Complete,
            ScopeStatus::Complete,
        )?,
    ))
}

fn resource_row(
    kind: &'static str,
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
    kind_text: &'static str,
    account_a: ScopeStatus,
    account_b: ScopeStatus,
) -> Result<CoverageReport, Box<dyn std::error::Error>> {
    let kind = Kind::parse(kind_text)?;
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
    let incomplete = test_coverage(
        Subject::Instances.catalog_kind(),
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

fn lb_rows() -> Vec<Vec<Scalar>> {
    vec![
        resource_row(
            Subject::LoadBalancers.catalog_kind(),
            "111111111111",
            "us-east-1",
            "lb-a",
            "active",
            true,
            true,
            None,
        ),
        resource_row(
            Subject::LoadBalancers.catalog_kind(),
            "111111111111",
            "us-east-1",
            "lb-d",
            "active",
            false,
            true,
            None,
        ),
        resource_row(
            Subject::LoadBalancers.catalog_kind(),
            "222222222222",
            "us-west-2",
            "lb-b",
            "provisioning",
            true,
            true,
            None,
        ),
        resource_row(
            Subject::LoadBalancers.catalog_kind(),
            "222222222222",
            "us-west-2",
            "lb-c",
            "active",
            true,
            false,
            Some("detail-unavailable"),
        ),
    ]
}

fn lb_tables(
    schema: &SnapshotSchema,
    rows: Vec<Vec<Scalar>>,
    revision: &str,
) -> Result<SnapshotTables, Box<dyn std::error::Error>> {
    Ok(SnapshotTables::new(
        schema.clone(),
        vec![SnapshotTable::new(INVENTORY_RELATION, rows)],
        QueryProvenance::new(revision, 1, [9; 32]),
    )?)
}

fn lb_coverage() -> Result<CoverageReport, Box<dyn std::error::Error>> {
    test_coverage(
        Subject::LoadBalancers.catalog_kind(),
        ScopeStatus::Complete,
        ScopeStatus::Complete,
    )
}

#[tokio::test]
async fn load_balancer_pack_answers_five_questions_with_exact_rows()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let tables = lb_tables(&schema, lb_rows(), "revision-lb")?;
    let coverage = lb_coverage()?;
    let pack = ailib08::register(&schema)?;
    assert_eq!(pack.subject(), Subject::LoadBalancers);
    assert_eq!(pack.definitions().len(), Question::ALL.len());
    for question in Question::ALL {
        assert_eq!(
            pack.query_id(question)?.get(),
            u32::from(Subject::LoadBalancers.pack_number()) * 10 + question.ordinal()
        );
    }
    let library = InventoryLibrary::new(&schema)?;
    let identifiers = library
        .run(
            Subject::LoadBalancers,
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
                        Scalar::Text("lb-a".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("111111111111".into()),
                        Scalar::Text("us-east-1".into()),
                        Scalar::Text("lb-d".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("222222222222".into()),
                        Scalar::Text("us-west-2".into()),
                        Scalar::Text("lb-b".into()),
                    ]),
                    EvalRow(vec![
                        Scalar::Text("222222222222".into()),
                        Scalar::Text("us-west-2".into()),
                        Scalar::Text("lb-c".into()),
                    ]),
                ]
            );
        }
        outcome => {
            return Err(format!("expected complete load-balancer identifiers, got {outcome:?}").into());
        }
    }
    let account_counts = library
        .run(
            Subject::LoadBalancers,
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
        matches!(account_counts, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(2)]),
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)]),
        ])
    );
    let region_counts = library
        .run(
            Subject::LoadBalancers,
            Question::CountByRegion,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(region_counts, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("us-east-1".into()), Scalar::Integer(2)]),
            EvalRow(vec![Scalar::Text("us-west-2".into()), Scalar::Integer(2)]),
        ])
    );
    let states = library
        .run(
            Subject::LoadBalancers,
            Question::ByState,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(states, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![
                Scalar::Text("111111111111".into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("active".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("active".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("provisioning".into()),
                Scalar::Integer(1),
            ]),
        ])
    );
    let missing = library
        .run(
            Subject::LoadBalancers,
            Question::MissingDetails,
            &tables,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(missing, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("lb-c".into()),
                Scalar::Text("detail-unavailable".into()),
            ]),
        ])
    );
    let scoped_identifiers = library
        .run(
            Subject::LoadBalancers,
            Question::Identifiers,
            &tables,
            &coverage,
            Some("111111111111"),
            Some("us-east-1"),
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(scoped_identifiers, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![
                Scalar::Text("111111111111".into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("lb-a".into()),
            ]),
            EvalRow(vec![
                Scalar::Text("111111111111".into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("lb-d".into()),
            ]),
        ])
    );
    Ok(())
}

#[tokio::test]
async fn load_balancer_removed_scope_is_rejected_not_zeroed()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let tables = lb_tables(&schema, lb_rows(), "revision-lb")?;
    let full_coverage = lb_coverage()?;
    let library = InventoryLibrary::new(&schema)?;
    let valid = library
        .run(
            Subject::LoadBalancers,
            Question::CountByAccount,
            &tables,
            &full_coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(valid, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(2)]),
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)]),
        ])
    );
    let removed = test_coverage(
        Subject::LoadBalancers.catalog_kind(),
        ScopeStatus::Unknown(CoverageFailure::MissingScope),
        ScopeStatus::Complete,
    )?;
    let rejected_filters: [(Option<&str>, Option<&str>); 4] = [
        (None, None),
        (Some("111111111111"), None),
        (Some("111111111111"), Some("us-east-1")),
        (Some("999999999999"), None),
    ];
    for (account, region) in rejected_filters {
        let outcome = library
            .run(
                Subject::LoadBalancers,
                Question::CountByAccount,
                &tables,
                &removed,
                account,
                region,
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await;
        assert!(
            matches!(outcome, Err(LibraryRunError::CoverageIncomplete)),
            "expected coverage rejection for account {account:?} region {region:?}, got {outcome:?}"
        );
    }
    let surviving = library
        .run(
            Subject::LoadBalancers,
            Question::CountByAccount,
            &tables,
            &removed,
            Some("222222222222"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(surviving, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)]),
        ]),
        "surviving scope must report only its own account rows"
    );
    let surviving_identifiers = library
        .run(
            Subject::LoadBalancers,
            Question::Identifiers,
            &tables,
            &removed,
            Some("222222222222"),
            Some("us-west-2"),
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(surviving_identifiers, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("lb-b".into()),
            ]),
            EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("lb-c".into()),
            ]),
        ]),
        "identifiers must not cross the removed scope"
    );
    Ok(())
}

#[tokio::test]
async fn load_balancer_reordered_and_repeated_identity_is_deterministic()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let ordered = lb_tables(&schema, lb_rows(), "revision-lb")?;
    let mut reversed_rows = lb_rows();
    reversed_rows.reverse();
    let reversed = lb_tables(&schema, reversed_rows, "revision-lb")?;
    let coverage = lb_coverage()?;
    let library = InventoryLibrary::new(&schema)?;
    for question in Question::ALL {
        let forward = library
            .run(
                Subject::LoadBalancers,
                question,
                &ordered,
                &coverage,
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await?;
        let backward = library
            .run(
                Subject::LoadBalancers,
                question,
                &reversed,
                &coverage,
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await?;
        assert_eq!(
            forward, backward,
            "reordered capture must not change {question:?} results"
        );
    }
    let mut repeated_rows = lb_rows();
    repeated_rows.push(repeated_rows[0].clone());
    let repeated = lb_tables(&schema, repeated_rows, "revision-lb-repeated")?;
    let first = library
        .run(
            Subject::LoadBalancers,
            Question::CountByAccount,
            &repeated,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    let second = library
        .run(
            Subject::LoadBalancers,
            Question::CountByAccount,
            &repeated,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert_eq!(first, second, "repeated identity query must be deterministic");
    assert!(
        matches!(first, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(3)]),
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)]),
        ]),
        "repeated identity must aggregate into the existing account count"
    );
    let states = library
        .run(
            Subject::LoadBalancers,
            Question::ByState,
            &repeated,
            &coverage,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(states, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![
                Scalar::Text("111111111111".into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("active".into()),
                Scalar::Integer(2),
            ]),
            EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("active".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("provisioning".into()),
                Scalar::Integer(1),
            ]),
        ]),
        "repeated identity must form exactly one state group"
    );
    Ok(())
}
