use super::*;

const QUEUE_ACCOUNT_A: &str = "111111111111";
const QUEUE_ACCOUNT_B: &str = "222222222222";

fn queue_row(
    account: &str,
    region: &str,
    id: &str,
    state: &str,
    observed: bool,
    complete: bool,
    reason: Option<&str>,
) -> Vec<Scalar> {
    vec![
        Scalar::Text(account.into()),
        Scalar::Text(region.into()),
        Scalar::Text(Subject::Queues.catalog_kind().into()),
        Scalar::Text(id.into()),
        Scalar::Text(state.into()),
        Scalar::Boolean(observed),
        Scalar::Boolean(complete),
        reason.map_or(Scalar::Null, |value| Scalar::Text(value.into())),
    ]
}

fn queue_scope(
    account: &str,
    region: &str,
    status: ScopeStatus,
) -> Result<ScopeCoverage, Box<dyn std::error::Error>> {
    Ok(ScopeCoverage::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        Kind::parse(Subject::Queues.catalog_kind())?,
        status,
    ))
}

fn instances_scope(
    account: &str,
    region: &str,
    status: ScopeStatus,
) -> Result<ScopeCoverage, Box<dyn std::error::Error>> {
    Ok(ScopeCoverage::new(
        AccountId::parse(account)?,
        Region::parse(region)?,
        Kind::parse(Subject::Instances.catalog_kind())?,
        status,
    ))
}

fn queue_tables(
    schema: &SnapshotSchema,
    rows: Vec<Vec<Scalar>>,
) -> Result<SnapshotTables, Box<dyn std::error::Error>> {
    Ok(SnapshotTables::new(
        schema.clone(),
        vec![SnapshotTable::new(INVENTORY_RELATION, rows)],
        QueryProvenance::new("revision-queue", 1, [9; 32]),
    )?)
}

fn base_queue_rows() -> Vec<Vec<Scalar>> {
    vec![
        queue_row(
            QUEUE_ACCOUNT_A,
            "us-east-1",
            "q-order-a",
            "fifo",
            true,
            true,
            None,
        ),
        queue_row(
            QUEUE_ACCOUNT_A,
            "us-east-1",
            "q-order-b",
            "standard",
            true,
            false,
            Some("attributes-unavailable"),
        ),
        queue_row(
            QUEUE_ACCOUNT_B,
            "us-west-2",
            "q-order-c",
            "fifo",
            true,
            false,
            Some("detail-truncated"),
        ),
        queue_row(
            QUEUE_ACCOUNT_B,
            "us-east-1",
            "q-order-d",
            "standard",
            true,
            true,
            None,
        ),
        resource_row(
            QUEUE_ACCOUNT_B,
            "us-east-1",
            "i-cross",
            "running",
            true,
            true,
            None,
        ),
    ]
}

fn complete_queue_coverage()
-> Result<CoverageReport, Box<dyn std::error::Error>> {
    let scopes = vec![
        queue_scope(QUEUE_ACCOUNT_A, "us-east-1", ScopeStatus::Complete)?,
        queue_scope(QUEUE_ACCOUNT_B, "us-west-2", ScopeStatus::Complete)?,
        queue_scope(QUEUE_ACCOUNT_B, "us-east-1", ScopeStatus::Complete)?,
        instances_scope(QUEUE_ACCOUNT_B, "us-east-1", ScopeStatus::Complete)?,
    ];
    Ok(CoverageReport::from_scopes(scopes)?)
}

fn complete_rows(outcome: QueryOutcome) -> Result<Vec<EvalRow>, Box<dyn std::error::Error>> {
    match outcome {
        QueryOutcome::Complete { rows, .. } => Ok(rows),
        outcome => Err(format!("expected complete queue result, got {outcome:?}").into()),
    }
}

#[tokio::test]
async fn queue_questions_return_exact_rows_for_two_accounts()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let tables = queue_tables(&schema, base_queue_rows())?;
    let coverage = complete_queue_coverage()?;
    let pack = crate::query::library::ailib13::register(&schema)?;
    assert_eq!(pack.subject(), Subject::Queues);
    assert_eq!(pack.definitions().len(), Question::ALL.len());
    assert!(pack
        .definitions()
        .iter()
        .all(|definition| definition.name().starts_with("ailib13.")));
    let library = InventoryLibrary::new(&schema)?;
    let cancel = CancellationToken::new();
    let budget = QueryBudget::default();
    let identifiers = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::Identifiers,
                &tables,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        identifiers,
        vec![
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-a".into()),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-b".into()),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_B.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-d".into()),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_B.into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("q-order-c".into()),
            ]),
        ]
    );
    let account_counts = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::CountByAccount,
                &tables,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        account_counts,
        vec![
            EvalRow(vec![Scalar::Text(QUEUE_ACCOUNT_A.into()), Scalar::Integer(2)]),
            EvalRow(vec![Scalar::Text(QUEUE_ACCOUNT_B.into()), Scalar::Integer(2)]),
        ]
    );
    let region_counts = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::CountByRegion,
                &tables,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        region_counts,
        vec![
            EvalRow(vec![Scalar::Text("us-east-1".into()), Scalar::Integer(3)]),
            EvalRow(vec![Scalar::Text("us-west-2".into()), Scalar::Integer(1)]),
        ]
    );
    let states = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::ByState,
                &tables,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        states,
        vec![
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("fifo".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("standard".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_B.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("standard".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_B.into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("fifo".into()),
                Scalar::Integer(1),
            ]),
        ]
    );
    let missing = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::MissingDetails,
                &tables,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        missing,
        vec![
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-b".into()),
                Scalar::Text("attributes-unavailable".into()),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_B.into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("q-order-c".into()),
                Scalar::Text("detail-truncated".into()),
            ]),
        ]
    );
    let account_a_only = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::Identifiers,
                &tables,
                &coverage,
                Some(QUEUE_ACCOUNT_A),
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        account_a_only,
        identifiers
            .iter()
            .filter(|row| row.0[0] == Scalar::Text(QUEUE_ACCOUNT_A.into()))
            .cloned()
            .collect::<Vec<_>>()
    );
    let account_b_only = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::Identifiers,
                &tables,
                &coverage,
                Some(QUEUE_ACCOUNT_B),
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        account_b_only,
        identifiers
            .iter()
            .filter(|row| row.0[0] == Scalar::Text(QUEUE_ACCOUNT_B.into()))
            .cloned()
            .collect::<Vec<_>>()
    );
    let pack_identifiers = complete_rows(
        pack.run(
            Question::Identifiers,
            &tables,
            &coverage,
            None,
            None,
            budget.clone(),
            &cancel,
        )
        .await?,
    )?;
    assert_eq!(pack_identifiers, identifiers);
    Ok(())
}

#[tokio::test]
async fn queue_removed_scope_never_invents_zero_or_cross_matches()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let tables = queue_tables(&schema, base_queue_rows())?;
    let cancel = CancellationToken::new();
    let budget = QueryBudget::default();
    let removed_coverage = CoverageReport::from_scopes(vec![
        queue_scope(QUEUE_ACCOUNT_A, "us-east-1", ScopeStatus::Complete)?,
        queue_scope(QUEUE_ACCOUNT_B, "us-west-2", ScopeStatus::Complete)?,
        instances_scope(QUEUE_ACCOUNT_B, "us-east-1", ScopeStatus::Complete)?,
    ])?;
    let removed_counts = complete_rows(
        InventoryLibrary::new(&schema)?
            .run(
                Subject::Queues,
                Question::CountByAccount,
                &tables,
                &removed_coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        removed_counts,
        vec![
            EvalRow(vec![Scalar::Text(QUEUE_ACCOUNT_A.into()), Scalar::Integer(2)]),
            EvalRow(vec![Scalar::Text(QUEUE_ACCOUNT_B.into()), Scalar::Integer(1)]),
        ]
    );
    let removed_scope_filter = InventoryLibrary::new(&schema)?
        .run(
            Subject::Queues,
            Question::CountByAccount,
            &tables,
            &removed_coverage,
            Some(QUEUE_ACCOUNT_B),
            Some("us-east-1"),
            budget.clone(),
            &cancel,
        )
        .await;
    assert!(matches!(
        removed_scope_filter,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    let surviving_scope_rows = complete_rows(
        InventoryLibrary::new(&schema)?
            .run(
                Subject::Queues,
                Question::Identifiers,
                &tables,
                &removed_coverage,
                Some(QUEUE_ACCOUNT_A),
                Some("us-east-1"),
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        surviving_scope_rows,
        vec![
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-a".into()),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-b".into()),
            ]),
        ]
    );
    assert!(surviving_scope_rows
        .iter()
        .all(|row| row.0[0] == Scalar::Text(QUEUE_ACCOUNT_A.into())));
    let failed_coverage = CoverageReport::from_scopes(vec![
        queue_scope(QUEUE_ACCOUNT_A, "us-east-1", ScopeStatus::Complete)?,
        queue_scope(QUEUE_ACCOUNT_B, "us-west-2", ScopeStatus::Complete)?,
        queue_scope(
            QUEUE_ACCOUNT_B,
            "us-east-1",
            ScopeStatus::Unknown(CoverageFailure::Failed),
        )?,
        instances_scope(QUEUE_ACCOUNT_B, "us-east-1", ScopeStatus::Complete)?,
    ])?;
    let library = InventoryLibrary::new(&schema)?;
    let unfiltered_failed = library
        .run(
            Subject::Queues,
            Question::CountByAccount,
            &tables,
            &failed_coverage,
            None,
            None,
            budget.clone(),
            &cancel,
        )
        .await;
    assert!(matches!(
        unfiltered_failed,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    let failed_scope_filter = library
        .run(
            Subject::Queues,
            Question::Identifiers,
            &tables,
            &failed_coverage,
            Some(QUEUE_ACCOUNT_B),
            Some("us-east-1"),
            budget.clone(),
            &cancel,
        )
        .await;
    assert!(matches!(
        failed_scope_filter,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    let failed_surviving = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::Identifiers,
                &tables,
                &failed_coverage,
                Some(QUEUE_ACCOUNT_A),
                Some("us-east-1"),
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        failed_surviving,
        vec![
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-a".into()),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("q-order-b".into()),
            ]),
        ]
    );
    Ok(())
}

#[tokio::test]
async fn queue_repeat_and_reorder_stay_deterministic()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let coverage = complete_queue_coverage()?;
    let library = InventoryLibrary::new(&schema)?;
    let cancel = CancellationToken::new();
    let budget = QueryBudget::default();
    let rows = base_queue_rows();
    let forward = queue_tables(&schema, rows.clone())?;
    let mut reversed_rows = rows.clone();
    reversed_rows.reverse();
    let reversed = queue_tables(&schema, reversed_rows)?;
    let first_counts = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::CountByAccount,
                &forward,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    let second_counts = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::CountByAccount,
                &forward,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(first_counts, second_counts);
    let reversed_counts = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::CountByAccount,
                &reversed,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(first_counts, reversed_counts);
    let forward_identifiers = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::Identifiers,
                &forward,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    let reversed_identifiers = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::Identifiers,
                &reversed,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(forward_identifiers, reversed_identifiers);
    let mut repeated_rows = rows;
    repeated_rows.insert(1, repeated_rows[0].clone());
    let repeated = queue_tables(&schema, repeated_rows)?;
    let repeated_counts = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::CountByAccount,
                &repeated,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        repeated_counts,
        vec![
            EvalRow(vec![Scalar::Text(QUEUE_ACCOUNT_A.into()), Scalar::Integer(3)]),
            EvalRow(vec![Scalar::Text(QUEUE_ACCOUNT_B.into()), Scalar::Integer(2)]),
        ]
    );
    let repeated_states = complete_rows(
        library
            .run(
                Subject::Queues,
                Question::ByState,
                &repeated,
                &coverage,
                None,
                None,
                budget.clone(),
                &cancel,
            )
            .await?,
    )?;
    assert_eq!(
        repeated_states,
        vec![
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("fifo".into()),
                Scalar::Integer(2),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_A.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("standard".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_B.into()),
                Scalar::Text("us-east-1".into()),
                Scalar::Text("standard".into()),
                Scalar::Integer(1),
            ]),
            EvalRow(vec![
                Scalar::Text(QUEUE_ACCOUNT_B.into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("fifo".into()),
                Scalar::Integer(1),
            ]),
        ]
    );
    Ok(())
}
