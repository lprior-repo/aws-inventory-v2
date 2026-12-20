use super::*;
use crate::query::q03::{EvalRow, Scalar, TruncationReason};
use inventory_core::{inventory::{AccountId, Kind, Region}, record::FieldId};
use std::sync::Arc;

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
    let schema = inventory_snapshot_schema()?;
    let fixture = capture_fixture()?;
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
            &projection,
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
            &projection,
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
            &projection,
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
            &projection,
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
                Scalar::Text("truncated".into()),
            ])]
        ),
        outcome => {
            return Err(format!("expected complete missing-detail result, got {outcome:?}").into());
        }
    }
    Ok(())
}

/// A scope withdrawal cannot be smuggled past the runner by keeping the
/// previous complete coverage report beside either the old or a refreshed row
/// set: only one projection of one capture constructs a [`Projection`] and its
/// [`projection::BoundProjection`] pair, so the runner admits only pairs whose
/// tables and coverage were rebuilt together. The recovery path is a fresh
/// projection of the restored capture, which re-admits the same public `run`
/// calls that the adverse pair rejected.
#[tokio::test]
async fn refreshed_tables_and_stale_coverage_are_structurally_unpairable()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let pack = InventoryPack::new(Subject::Instances, &schema)?;
    let library = InventoryLibrary::new(&schema)?;
    let baseline = capture_fixture()?;
    let admitted = baseline.project(Subject::Instances)?.into_parts();
    assert!(admitted.admitted(Subject::Instances, None, None)?);
    let baseline_revision = admitted.tables().provenance().revision_id.clone();
    assert!(!baseline_revision.is_empty());

    // Withdrawing one scope's coverage and re-projecting produces an adverse
    // pair whose own `run` and `admitted` both fail closed, including with a
    // scope bind that the stale complete report would have admitted.
    let adverse = baseline.without_coverage("111111111111")?;
    let adverse_projection = adverse.project(Subject::Instances)?.into_parts();
    for bind in [
        (None, None),
        (Some("111111111111"), None),
        (Some("111111111111"), Some("us-east-1")),
    ] {
        let rejected = pack
            .run(
                Question::CountByAccount,
                &adverse_projection,
                bind.0,
                bind.1,
                QueryBudget::default(),
                &CancellationToken::new(),
            )
            .await;
        assert!(matches!(
            rejected,
            Err(LibraryRunError::CoverageIncomplete)
        ));
    }

    // The stale row set from the withdrawn capture cannot ride on the
    // previous complete report: there is no public way to construct such a
    // pair, and the only recovery is re-projecting the restored capture,
    // which rebuilds tables and coverage together.
    let restored = baseline.recovered().project(Subject::Instances)?.into_parts();
    assert!(restored.admitted(Subject::Instances, None, None)?);
    let outcome = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &restored,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(matches!(outcome, QueryOutcome::Complete { rows, .. } if rows == vec![
        EvalRow(vec![Scalar::Text("111111111111".into()), Scalar::Integer(1)]),
        EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(1)]),
    ]));
    assert_eq!(
        restored.tables().provenance().revision_id,
        baseline_revision,
        "recovery re-projects the exact restored capture"
    );
    assert_ne!(
        adverse_projection.tables().provenance().revision_id,
        baseline_revision,
        "the adverse pair is a distinct projection of the withdrawn capture"
    );
    Ok(())
}

/// A minimal public-capture fixture for one Instances projection: two
/// accounts, one Region each, complete coverage, one state-observed row and
/// one detail-missing row. Built only through `CapturedInventory::new` and
/// `CapturedProjection::project`, never a test bypass.
fn capture_fixture()
-> Result<CaptureFixture, Box<dyn std::error::Error>> {
    CaptureFixture::instances()
}

#[tokio::test]
async fn unavailable_coverage_is_rejected_instead_of_reporting_zero()
-> Result<(), Box<dyn std::error::Error>> {
    let schema = inventory_snapshot_schema()?;
    let fixture = capture_fixture()?;
    let pack = InventoryPack::new(Subject::Instances, &schema)?;
    let adverse = fixture.without_coverage("111111111111")?;
    let incomplete_projection = adverse.project(Subject::Instances)?.into_parts();
    let rejected_pack = pack
        .run(
            Question::CountByAccount,
            &incomplete_projection,
            None,
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await;
    assert!(matches!(rejected_pack, Err(LibraryRunError::CoverageIncomplete)));
    let library = InventoryLibrary::new(&schema)?;
    let unfiltered = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &incomplete_projection,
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
            &incomplete_projection,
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
    let covered_account = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &incomplete_projection,
            Some("222222222222"),
            None,
            QueryBudget::default(),
            &CancellationToken::new(),
        )
        .await?;
    assert!(
        matches!(covered_account, QueryOutcome::Complete { rows, .. } if rows == vec![EvalRow(vec![Scalar::Text("222222222222".into()), Scalar::Integer(1)])])
    );
    let recovered_projection = fixture.recovered().project(Subject::Instances)?.into_parts();
    let recovered = library
        .run(
            Subject::Instances,
            Question::CountByAccount,
            &recovered_projection,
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
    let schema = inventory_snapshot_schema()?;
    let fixture = capture_fixture()?;
    let projection = fixture.project(Subject::Instances)?.into_parts();
    let pack = InventoryPack::new(Subject::Instances, &schema)?;
    let cancelled = CancellationToken::new();
    cancelled.cancel();
    let outcome = pack
        .run(
            Question::Identifiers,
            &projection,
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
            &projection,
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

/// A public-capture fixture for the Instances subject, mirroring the pack
/// tests' capture construction: catalog-derived `KindSchema`, one text state
/// path, two complete scopes, and typed captured rows. Both withdrawal
/// (`without_coverage`) and recovery re-build the capture through
/// `CapturedInventory::new`, so every projection here is a real production
/// projection of one capture.
struct CaptureFixture {
    baseline: projection::CapturedInventory,
    capture: projection::CapturedInventory,
}

fn instance_schema(
    kind: Kind,
    state_path: &[FieldId],
) -> Result<Arc<inventory_core::inventory::KindSchema>, Box<dyn std::error::Error>> {
    Ok(Arc::new(inventory_core::inventory::KindSchema::new(
        kind,
        inventory_core::inventory::SqlName::parse("instance")?,
        vec![inventory_core::inventory::Column::new(
            state_path.to_vec(),
            inventory_core::inventory::ScalarType::Text,
        )?],
    )?))
}

fn instance_resources(
    kind: Kind,
    state_path: &[FieldId],
) -> Result<Vec<projection::CapturedResource>, Box<dyn std::error::Error>> {
    let [state_field, name_field] = state_path else {
        return Err(std::io::Error::other("instance state path must have two fields").into());
    };
    [
        ("111111111111", "us-east-1", "i-a", "running", true),
        ("222222222222", "us-west-2", "i-b", "stopped", false),
    ]
    .into_iter()
    .map(|(account, region, id, state, complete)| {
        let key = inventory_core::inventory::ResourceKey {
            account: AccountId::parse(account)?,
            region: Region::parse(region)?,
            kind: kind.clone(),
            id: inventory_core::inventory::ResourceId::parse(id)?,
        };
        let mut builder = inventory_core::record::RecordBuilder::new(1024, 16, 4)?;
        builder.begin_map(None)?;
        builder.begin_map(Some(inventory_core::record::KeyRef::Field(*state_field)))?;
        builder.scalar(
            Some(inventory_core::record::KeyRef::Field(*name_field)),
            inventory_core::record::ValueRef::Text(state),
        )?;
        builder.end()?;
        builder.end()?;
        let record = builder.finish()?;
        let detail = if complete {
            projection::CapturedDetail::Complete
        } else {
            projection::CapturedDetail::Missing(projection::DetailMissingReason::Truncated)
        };
        Ok(projection::CapturedResource::new(key, record, detail))
    })
    .collect()
}

fn instance_scopes(
    kind: Kind,
) -> Result<Vec<projection::CapturedScope>, Box<dyn std::error::Error>> {
    [
        ("111111111111", "us-east-1"),
        ("222222222222", "us-west-2"),
    ]
    .into_iter()
    .map(|(account, region)| {
        Ok(projection::CapturedScope::new(
            AccountId::parse(account)?,
            Region::parse(region)?,
            kind.clone(),
            projection::CapturedCoverage::Complete,
        ))
    })
    .collect()
}

const STATE_PATH: [u32; 2] = [26_130, 17_136];

impl CaptureFixture {
    fn instances() -> Result<Self, Box<dyn std::error::Error>> {
        let kind = Kind::parse(Subject::Instances.catalog_kind())?;
        let state_path = STATE_PATH
            .into_iter()
            .map(FieldId::new)
            .collect::<Result<Vec<_>, _>>()?;
        let schema = instance_schema(kind.clone(), &state_path)?;
        let rows = instance_resources(kind.clone(), &state_path)?;
        let scopes = instance_scopes(kind)?;
        let capture = projection::CapturedInventory::new(
            capture_contract(),
            vec![schema],
            vec![projection::SubjectFieldPath::new(Subject::Instances, state_path)],
            scopes,
            rows,
        )?;
        Ok(Self { baseline: capture.clone(), capture })
    }

    fn project(
        &self,
        subject: Subject,
    ) -> Result<projection::Projection, projection::ProjectionError> {
        projection::CapturedProjection::project(&self.capture, subject)
    }

    /// Withdraw account A's Region scope coverage, keeping its rows, through
    /// the same public capture rebuild the pack fixtures use.
    fn without_coverage(
        &self,
        account_id: &str,
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let mut matched = false;
        let scopes = self
            .capture
            .scopes()
            .iter()
            .map(|scope| {
                let coverage = if scope.account().as_str() == account_id {
                    matched = true;
                    projection::CapturedCoverage::Unknown(
                        projection::CoverageFailure::MissingScope,
                    )
                } else {
                    scope.coverage()
                };
                projection::CapturedScope::new(
                    scope.account().clone(),
                    scope.region().clone(),
                    scope.kind().clone(),
                    coverage,
                )
            })
            .collect::<Vec<_>>();
        if !matched {
            return Err(std::io::Error::other(
                "requested adverse account is not present in fixture coverage",
            )
            .into());
        }
        Ok(Self {
            baseline: self.baseline.clone(),
            capture: projection::CapturedInventory::new(
                self.capture.contract().clone(),
                self.capture.schemas().to_vec(),
                self.capture.subject_fields().to_vec(),
                scopes,
                self.capture.resources().to_vec(),
            )?,
        })
    }

    /// Restore the original complete capture.
    fn recovered(&self) -> Self {
        Self {
            baseline: self.baseline.clone(),
            capture: self.baseline.clone(),
        }
    }
}

fn capture_contract() -> inventory_read::native::NativeReadContract {
    inventory_read::native::NativeReadContract {
        endpoint_host: "fixture".to_owned(),
        endpoint_port: 5432,
        catalog_digest: [1; 32],
        database_name: "inventory".to_owned(),
        database_oid: 1,
        collation: "C".to_owned(),
        collation_version: None,
        collation_provider: "libc".to_owned(),
        locale: Some("C".to_owned()),
        actual_collation_version: None,
    }
}
