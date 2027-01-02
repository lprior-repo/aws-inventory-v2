use super::*;
use crate::query::q03::{EvalRow, Scalar, TruncationReason};
use inventory_core::inventory::{
    AccountId, Kind, KindSchema, Region, ResourceId, ResourceKey, ScalarType,
};
use inventory_core::record::{FieldId, KeyRef, RecordBuilder, ValueRef};
use std::sync::Arc;

#[path = "../../../test_support/inventory_questions.rs"]
mod inventory_questions;

fn fixture() -> Result<
    (SnapshotSchema, inventory_questions::CapturedQuestionFixture),
    Box<dyn std::error::Error>,
> {
    let kind = Kind::parse(Subject::Instances.catalog_kind())?;
    let state_path = [FieldId::new(26_130)?, FieldId::new(17_136)?];
    let kind_schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("instance")?,
        vec![inventory_core::inventory::Column::new(
            state_path.to_vec(),
            ScalarType::Text,
        )?],
    )?);
    let rows = [
        ("111111111111", "us-east-1", "i-a", "running", true),
        ("222222222222", "us-west-2", "i-b", "stopped", false),
    ]
    .into_iter()
    .map(|(account, region, id, state, complete)| {
        let key = ResourceKey {
            account: AccountId::parse(account)?,
            region: inventory_core::inventory::Region::parse(region)?,
            kind: kind.clone(),
            id: ResourceId::parse(id)?,
        };
        let mut builder = RecordBuilder::new(1024, 16, 4)?;
        builder.begin_map(None)?;
        builder.begin_map(Some(KeyRef::Field(state_path[0])))?;
        builder.scalar(Some(KeyRef::Field(state_path[1])), ValueRef::Text(state))?;
        builder.end()?;
        builder.end()?;
        let detail = if complete {
            projection::CapturedDetail::Complete
        } else {
            projection::CapturedDetail::Missing(projection::DetailMissingReason::Truncated)
        };
        Ok(projection::CapturedResource::new(
            key,
            builder.finish()?,
            detail,
        ))
    })
    .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    let fixture = inventory_questions::CapturedQuestionFixture::two_account(
        Subject::Instances,
        vec![kind_schema],
        vec![projection::SubjectFieldPath::new(
            Subject::Instances,
            state_path.to_vec(),
        )],
        rows,
        0xA11B_0001,
    )?;
    Ok((inventory_snapshot_schema()?, fixture))
}

fn load_balancer_fixture()
-> Result<inventory_questions::CapturedQuestionFixture, Box<dyn std::error::Error>> {
    let subject = Subject::LoadBalancers;
    let kind = Kind::parse(subject.catalog_kind())?;
    let state_path = [FieldId::new(26_130)?, FieldId::new(17_136)?];
    let kind_schema = Arc::new(inventory_core::inventory::KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("load_balancer")?,
        vec![inventory_core::inventory::Column::new(
            state_path.to_vec(),
            ScalarType::Text,
        )?],
    )?);
    let rows = [
        ("111111111111", "us-east-1", "lb-a", Some("active"), true),
        ("111111111111", "us-east-1", "lb-d", None, true),
        (
            "222222222222",
            "us-west-2",
            "lb-b",
            Some("provisioning"),
            true,
        ),
        ("222222222222", "us-west-2", "lb-c", Some("active"), false),
    ]
    .into_iter()
    .map(|(account, region, id, state, complete)| {
        let key = ResourceKey {
            account: AccountId::parse(account)?,
            region: inventory_core::inventory::Region::parse(region)?,
            kind: kind.clone(),
            id: ResourceId::parse(id)?,
        };
        let mut builder = RecordBuilder::new(1024, 16, 4)?;
        builder.begin_map(None)?;
        if let Some(present_state) = state {
            builder.begin_map(Some(KeyRef::Field(state_path[0])))?;
            builder.scalar(
                Some(KeyRef::Field(state_path[1])),
                ValueRef::Text(present_state),
            )?;
            builder.end()?;
        }
        builder.end()?;
        let detail = if complete {
            projection::CapturedDetail::Complete
        } else {
            projection::CapturedDetail::Missing(projection::DetailMissingReason::Truncated)
        };
        Ok(projection::CapturedResource::new(
            key,
            builder.finish()?,
            detail,
        ))
    })
    .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    inventory_questions::CapturedQuestionFixture::two_account(
        subject,
        vec![kind_schema],
        vec![projection::SubjectFieldPath::new(
            subject,
            state_path.to_vec(),
        )],
        rows,
        0xA11B_0808,
    )
}

#[tokio::test]
async fn load_balancer_questions_reject_removed_scope_and_preserve_repeated_results()
-> Result<(), Box<dyn std::error::Error>> {
    let subject = Subject::LoadBalancers;
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let captured = load_balancer_fixture()?;
    let projection = captured.project(subject)?.into_parts();

    let exact_answers = [
        (
            Question::Identifiers,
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
            ],
        ),
        (
            Question::CountByAccount,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Integer(2),
                ]),
                EvalRow(vec![
                    Scalar::Text("222222222222".into()),
                    Scalar::Integer(2),
                ]),
            ],
        ),
        (
            Question::CountByRegion,
            vec![
                EvalRow(vec![Scalar::Text("us-east-1".into()), Scalar::Integer(2)]),
                EvalRow(vec![Scalar::Text("us-west-2".into()), Scalar::Integer(2)]),
            ],
        ),
        (
            Question::ByState,
            vec![
                EvalRow(vec![
                    Scalar::Text("111111111111".into()),
                    Scalar::Text("us-east-1".into()),
                    Scalar::Null,
                    Scalar::Integer(1),
                ]),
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
            ],
        ),
        (
            Question::MissingDetails,
            vec![EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("lb-c".into()),
                Scalar::Text("truncated".into()),
            ])],
        ),
    ];
    for (question, expected) in &exact_answers {
        let outcome = library
            .run(
                subject,
                *question,
                &projection,
                &InventoryRunOptions::new(
                    None,
                    None,
                    QueryBudget::default(),
                    &CancellationToken::new(),
                ),
            )
            .await?;
        assert!(
            matches!(outcome, QueryOutcome::Complete { ref rows, .. } if rows == expected),
            "unexpected result for {question:?}: {outcome:?}"
        );
    }

    let adverse = captured
        .without_coverage("111111111111")?
        .project(subject)?
        .into_parts();
    for question in Question::ALL {
        for (account, region) in [
            (None, None),
            (Some("111111111111"), None),
            (Some("111111111111"), Some("us-east-1")),
            (Some("999999999999"), None),
        ] {
            let result = library
                .run(
                    subject,
                    question,
                    &adverse,
                    &InventoryRunOptions::new(
                        account,
                        region,
                        QueryBudget::default(),
                        &CancellationToken::new(),
                    ),
                )
                .await;
            assert!(matches!(result, Err(LibraryRunError::CoverageIncomplete)));
        }
    }
    let surviving = library
        .run(
            subject,
            Question::CountByAccount,
            &adverse,
            &InventoryRunOptions::new(
                Some("222222222222"),
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await?;
    assert!(
        matches!(surviving, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(2)])
        ])
    );

    let reordered = captured
        .permuted(0x1234, false)?
        .project(subject)?
        .into_parts();
    for (question, expected) in &exact_answers {
        let outcome = library
            .run(
                subject,
                *question,
                &reordered,
                &InventoryRunOptions::new(
                    None,
                    None,
                    QueryBudget::default(),
                    &CancellationToken::new(),
                ),
            )
            .await?;
        assert!(
            matches!(outcome, QueryOutcome::Complete { ref rows, .. } if rows == expected),
            "unexpected result for {question:?}: {outcome:?}"
        );
    }
    let repeated = captured
        .permuted(0x5678, true)?
        .project(subject)?
        .into_parts();
    let repeated_count = library
        .run(
            subject,
            Question::CountByAccount,
            &repeated,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await?;
    assert!(
        matches!(repeated_count, QueryOutcome::Complete { rows, .. } if rows == exact_answers[1].1)
    );
    Ok(())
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
    let (schema, fixture) = fixture()?;
    let projection = fixture.project(Subject::Instances)?.into_parts();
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
            &projection,
            &InventoryRunOptions::new(
                Some("111111111111"),
                Some("us-east-1"),
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                Some("222222222222"),
                Some("us-west-2"),
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await?;
    match missing {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("i-b".into()),
                Scalar::Text("truncated".into()),
            ])]
        ),
        outcome => {
            return Err(format!("expected complete missing-detail result, got {outcome:?}").into());
        }
    }
    Ok(())
}

#[tokio::test]
async fn refreshed_tables_and_stale_coverage_are_structurally_unpairable()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let library = InventoryLibrary::new(&schema)?;
    let (_, baseline) = fixture()?;
    let admitted = baseline.project(Subject::Instances)?.into_parts();
    assert!(admitted.admitted(Subject::Instances, None, None)?);
    let baseline_revision = admitted.tables().provenance().revision_id.clone();
    assert!(!baseline_revision.is_empty());

    let adverse = baseline.without_coverage("111111111111")?;
    let adverse_projection = adverse.project(Subject::Instances)?.into_parts();
    for (account, region) in [
        (None, None),
        (Some("111111111111"), None),
        (Some("111111111111"), Some("us-east-1")),
    ] {
        let rejected = library
            .run(
                Subject::Instances,
                Question::CountByAccount,
                &adverse_projection,
                &InventoryRunOptions::new(
                    account,
                    region,
                    QueryBudget::default(),
                    &CancellationToken::new(),
                ),
            )
            .await;
        assert!(matches!(rejected, Err(LibraryRunError::CoverageIncomplete)));
    }

    let recovered = baseline
        .recovered()
        .project(Subject::Instances)?
        .into_parts();
    assert!(recovered.admitted(Subject::Instances, None, None)?);
    let outcome = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &recovered,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await?;
    assert!(
        matches!(outcome, QueryOutcome::Complete { rows, .. } if rows == vec![
            EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(1)]),
            EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(1)]),
        ])
    );
    assert_eq!(
        recovered.tables().provenance().revision_id,
        baseline_revision
    );
    assert_ne!(
        adverse_projection.tables().provenance().revision_id,
        baseline_revision
    );
    Ok(())
}

#[tokio::test]
async fn unavailable_coverage_is_rejected_instead_of_reporting_zero()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, fixture) = fixture()?;
    let incomplete = fixture
        .without_coverage("111111111111")?
        .project(Subject::Instances)?
        .into_parts();
    let library = InventoryLibrary::new(&schema)?;
    let unfiltered = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &incomplete,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &incomplete,
            &InventoryRunOptions::new(
                Some("111111111111"),
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await;
    assert!(matches!(
        unknown_scope,
        Err(LibraryRunError::CoverageIncomplete)
    ));
    let no_scope = fixture
        .without_coverage("111111111111")?
        .without_coverage("222222222222")?
        .project(Subject::Instances)?
        .into_parts();
    let no_scope_outcome = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &no_scope,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &incomplete,
            &InventoryRunOptions::new(
                Some("222222222222"),
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await?;
    assert!(
        matches!(covered_account, QueryOutcome::Complete { rows, .. } if rows == vec![EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(1)])])
    );
    let recovered_projection = fixture
        .recovered()
        .project(Subject::Instances)?
        .into_parts();
    let recovered = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &recovered_projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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

fn snapshot_fixture() -> Result<
    (SnapshotSchema, inventory_questions::CapturedQuestionFixture),
    Box<dyn std::error::Error>,
> {
    let subject = Subject::Snapshots;
    let kind = Kind::parse(subject.catalog_kind())?;
    let state_path = [FieldId::new(26_130)?, FieldId::new(17_136)?];
    let kind_schema = Arc::new(KindSchema::new(
        kind.clone(),
        inventory_core::inventory::SqlName::parse("snapshot")?,
        vec![inventory_core::inventory::Column::new(
            state_path.to_vec(),
            ScalarType::Text,
        )?],
    )?);
    let rows = [
        ("111111111111", "us-east-1", "snap-a", "completed", true),
        ("222222222222", "us-west-2", "snap-b", "error", false),
    ]
    .into_iter()
    .map(|(account, region, id, state, complete)| {
        let key = ResourceKey {
            account: AccountId::parse(account)?,
            region: Region::parse(region)?,
            kind: kind.clone(),
            id: ResourceId::parse(id)?,
        };
        let mut builder = RecordBuilder::new(1024, 16, 4)?;
        builder.begin_map(None)?;
        builder.begin_map(Some(KeyRef::Field(state_path[0])))?;
        builder.scalar(Some(KeyRef::Field(state_path[1])), ValueRef::Text(state))?;
        builder.end()?;
        builder.end()?;
        let detail = if complete {
            projection::CapturedDetail::Complete
        } else {
            projection::CapturedDetail::Missing(projection::DetailMissingReason::Truncated)
        };
        Ok(projection::CapturedResource::new(
            key,
            builder.finish()?,
            detail,
        ))
    })
    .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
    let fixture = inventory_questions::CapturedQuestionFixture::two_account(
        subject,
        vec![kind_schema],
        vec![projection::SubjectFieldPath::new(
            subject,
            state_path.to_vec(),
        )],
        rows,
        0xA11B_0003,
    )?;
    Ok((inventory_snapshot_schema()?, fixture))
}

#[tokio::test]
async fn snapshot_questions_run_against_two_account_fixture()
-> Result<(), Box<dyn std::error::Error>> {
    let (schema, fixture) = snapshot_fixture()?;
    let projection = fixture.project(Subject::Snapshots)?.into_parts();
    let library = InventoryLibrary::new(&schema)?;
    let pack = library
        .pack(Subject::Snapshots)
        .ok_or("snapshot pack missing")?;
    assert_eq!(pack.definitions().len(), 5);

    let identifiers = library
        .run(
            Subject::Snapshots,
            Question::Identifiers,
            &projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &projection,
            &InventoryRunOptions::new(
                Some("222222222222"),
                Some("us-west-2"),
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
        )
        .await?;
    match missing {
        QueryOutcome::Complete { rows, .. } => assert_eq!(
            rows,
            vec![EvalRow(vec![
                Scalar::Text("222222222222".into()),
                Scalar::Text("us-west-2".into()),
                Scalar::Text("snap-b".into()),
                Scalar::Text("truncated".into()),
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
    let (schema, fixture) = snapshot_fixture()?;
    let adverse = fixture.without_coverage("222222222222")?;
    let degraded = adverse.project(Subject::Snapshots)?.into_parts();
    let library = InventoryLibrary::new(&schema)?;

    let unfiltered = library
        .run(
            Subject::Snapshots,
            Question::CountByAccount,
            &degraded,
            &InventoryRunOptions::new(
                None,
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &degraded,
            &InventoryRunOptions::new(
                Some("222222222222"),
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
            &degraded,
            &InventoryRunOptions::new(
                Some("111111111111"),
                None,
                QueryBudget::default(),
                &CancellationToken::new(),
            ),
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
    let (schema, fixture) = fixture()?;
    let projection = fixture.project(Subject::Instances)?.into_parts();
    let pack = InventoryPack::new(Subject::Instances, &schema)?;
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let outcome = pack
        .run(
            Question::Identifiers,
            &projection,
            &InventoryRunOptions::new(None, None, QueryBudget::default(), &cancelled),
        )
        .await?;
    assert_eq!(outcome, QueryOutcome::Cancelled);
    let mut budget = QueryBudget::default();
    budget.max_rows = 1;
    let limited = pack
        .run(
            Question::Identifiers,
            &projection,
            &InventoryRunOptions::new(None, None, budget, &CancellationToken::new()),
        )
        .await?;
    assert!(
        matches!(limited, QueryOutcome::Truncated { reason: TruncationReason::RowLimit, rows, .. } if rows == vec![EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Text("us-east-1".into()), Scalar::Text("i-a".into())])])
    );
    Ok(())
}

#[test]
fn account_region_and_kind_coverage_select_the_same_unique_scope()
-> Result<(), Box<dyn std::error::Error>> {
    let (_, fixture) = fixture()?;
    let source = fixture.capture();
    let subject = Subject::Instances;
    let rebuilt = inventory_questions::CapturedQuestionFixture::two_account_with_mixed_kinds(
        subject,
        source.schemas().to_vec(),
        source.subject_fields().to_vec(),
        source.resources().to_vec(),
        0xA11B_0002,
    )?;
    let account = "111111111111";
    let adverse = rebuilt.without_coverage(account)?;
    let regional = rebuilt.without_coverage_at(account, "us-east-1")?;
    let specific =
        rebuilt.without_coverage_for_kind_at(account, "us-east-1", subject.catalog_kind())?;
    assert_ne!(adverse.capture(), rebuilt.capture());
    assert_eq!(regional.capture(), adverse.capture());
    assert_eq!(specific.capture(), adverse.capture());
    assert!(rebuilt.without_coverage_at(account, "us-west-2").is_err());
    Ok(())
}
