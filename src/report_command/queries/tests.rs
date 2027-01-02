#![allow(
    clippy::panic_in_result_fn,
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "test assertions and fixture arithmetic in fallible tests, as in the other command tests"
)]

use super::*;

const ALL: [QueryReason; 20] = [
    QueryReason::UnknownId,
    QueryReason::UnknownName,
    QueryReason::InvalidId,
    QueryReason::DatabaseRequired,
    QueryReason::InvalidFilter,
    QueryReason::UnsupportedSchema,
    QueryReason::DbUnavailable,
    QueryReason::CatalogMismatch,
    QueryReason::TooManyScopes,
    QueryReason::NotSwept,
    QueryReason::CoverageIncomplete,
    QueryReason::SnapshotExpired,
    QueryReason::TooManyRows,
    QueryReason::TooLarge,
    QueryReason::Timeout,
    QueryReason::ResultTooLarge,
    QueryReason::Rejected,
    QueryReason::Unavailable,
    QueryReason::Cancelled,
    QueryReason::InvalidStoredData,
];

#[test]
fn query_reasons_map_onto_the_report_entry_order() {
    for reason in ALL {
        let expected_gate = match reason {
            QueryReason::NotSwept => Some(Gate::NotSwept),
            QueryReason::CoverageIncomplete => Some(Gate::CoverageIncomplete),
            _ => None,
        };
        assert_eq!(gate(reason), expected_gate, "{reason}");
        let over = matches!(
            reason,
            QueryReason::TooLarge | QueryReason::TooManyScopes | QueryReason::TooManyRows
        );
        assert_eq!(capture_fits(reason), !over, "{reason}");
        let expected_run = match reason {
            QueryReason::CoverageIncomplete => RunOutcome::CoverageIncomplete,
            QueryReason::ResultTooLarge => RunOutcome::ResultTooLarge,
            QueryReason::Timeout | QueryReason::Cancelled => RunOutcome::Timeout,
            _ => RunOutcome::Failed,
        };
        assert_eq!(run_outcome(reason), expected_run, "{reason}");
    }
}

mod answers {
    use super::super::*;
    use crate::report_command::args::query_target;
    use inventory_core::{
        inventory::{
            OperationId, Region, ResourceId, ScopeKey, ScopeOutcome, ServiceId,
            page_charge::encode_scope_key,
        },
        record::{FieldId, KeyRef, RecordBuilder, ValueRef},
    };
    use serde_json::json;

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    const A: &str = "111111111111";
    const B: &str = "222222222222";
    const EAST: &str = "us-east-1";

    fn contract(catalog: &RuntimeCatalog<'_>) -> NativeReadContract {
        NativeReadContract {
            endpoint_host: "fixture".to_owned(),
            endpoint_port: 5432,
            catalog_digest: *catalog.source_digest(),
            database_name: "inventory".to_owned(),
            database_oid: 1,
            collation: "C".to_owned(),
            collation_version: None,
            collation_provider: "libc".to_owned(),
            locale: Some("C".to_owned()),
            actual_collation_version: None,
        }
    }

    fn row(
        account: &str,
        operation: &str,
        outcome: ScopeOutcome,
    ) -> TestResult<StoredScopeOutcome> {
        let key = ScopeKey::new(
            AccountId::parse(account)?,
            Region::parse(EAST)?,
            ServiceId::parse("ec2")?,
            OperationId::parse(operation)?,
            None,
        )?;
        Ok(StoredScopeOutcome {
            scope_key: encode_scope_key(&key)?.into_boxed_slice(),
            account: AccountId::parse(account)?,
            region: Region::parse(EAST)?,
            service: ServiceId::parse("ec2")?,
            operation: OperationId::parse(operation)?,
            has_parent: false,
            outcome,
        })
    }

    fn record(path: &[u32], state: &str) -> TestResult<Record> {
        let mut builder = RecordBuilder::new(4_096 + state.len(), 16, 4)?;
        builder.begin_map(None)?;
        let (last, parents) = path.split_last().ok_or("path")?;
        for parent in parents {
            builder.begin_map(Some(KeyRef::Field(FieldId::new(*parent)?)))?;
        }
        builder.scalar(
            Some(KeyRef::Field(FieldId::new(*last)?)),
            ValueRef::Text(state),
        )?;
        for _ in parents {
            builder.end()?;
        }
        builder.end()?;
        Ok(builder.finish()?)
    }

    fn resource(
        account: &str,
        kind: &str,
        id: &str,
        path: &[u32],
    ) -> TestResult<(ResourceKey, Record)> {
        Ok((
            ResourceKey {
                account: AccountId::parse(account)?,
                region: Region::parse(EAST)?,
                kind: Kind::parse(kind)?,
                id: ResourceId::parse(id)?,
            },
            record(path, "running")?,
        ))
    }

    const INSTANCE: [u32; 2] = [26_130, 17_136];

    fn targets(ids: &[&str]) -> TestResult<Vec<QueryTarget>> {
        ids.iter()
            .map(|id| query_target(id))
            .collect::<Result<_, _>>()
            .map_err(Into::into)
    }

    fn reasons(entries: &[QueryEntry]) -> Vec<Option<&'static str>> {
        entries
            .iter()
            .map(|entry| match &entry.outcome {
                Outcome::Answered(_) => None,
                Outcome::Withheld(withheld) => Some(withheld.as_str()),
            })
            .collect()
    }

    #[tokio::test]
    async fn entries_follow_the_library_on_the_records_read() -> TestResult {
        let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
        let contract = contract(&catalog);
        let rows = vec![
            row(A, "DescribeInstances", ScopeOutcome::Complete)?,
            row(A, "DescribeInstanceImageMetadata", ScopeOutcome::Complete)?,
            row(A, "DescribeVolumes", ScopeOutcome::Partial)?,
        ];
        let records = vec![
            resource(A, "AWS::EC2::Instance", "i-1", &INSTANCE)?,
            resource(A, "AWS::EC2::Volume", "vol-1", &[26_130])?,
            resource(B, "AWS::EC2::Instance", "i-2", &INSTANCE)?,
        ];
        let account = AccountId::parse(A)?;
        let cancel = CancellationToken::new();
        let in_a = Inputs {
            catalog: &catalog,
            contract: &contract,
            rows: &rows,
            records: &records,
            account: Some(&account),
        };
        let entries = answer_all(
            &in_a,
            &targets(&["Q11", "Q21", "Q31"])?,
            QueryBudget::default(),
            &cancel,
        )
        .await??;
        assert_eq!(
            reasons(&entries),
            [None, Some("coverage_incomplete"), Some("not_swept")]
        );
        assert_eq!(
            entries
                .iter()
                .map(|entry| entry.name.as_str())
                .collect::<Vec<_>>()[0],
            "ailib01.identifiers"
        );
        let Some(Outcome::Answered(answer)) = entries.first().map(|entry| &entry.outcome) else {
            return Err("Q11 was not answered".into());
        };
        let rows_json = answer
            .rows
            .iter()
            .map(|row| {
                row.0
                    .iter()
                    .map(inventory_assessment::query::library::run::scalar_json)
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        assert_eq!(json!(rows_json), json!([[A, EAST, "i-1"]]));

        let everywhere = Inputs {
            account: None,
            ..in_a
        };
        let next_entries = answer_all(
            &everywhere,
            &targets(&["Q11"])?,
            QueryBudget::default(),
            &cancel,
        )
        .await??;
        assert_eq!(reasons(&next_entries), [Some("coverage_incomplete")]);
        Ok(())
    }

    #[tokio::test]
    async fn a_capture_over_its_bound_is_withheld_and_any_other_failure_is_an_error() -> TestResult
    {
        let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
        let contract = contract(&catalog);
        let rows = vec![
            row(A, "DescribeInstances", ScopeOutcome::Complete)?,
            row(A, "DescribeInstanceImageMetadata", ScopeOutcome::Complete)?,
        ];
        let records = (0..16_385)
            .map(|index| resource(A, "AWS::EC2::Instance", &format!("i-{index:05}"), &INSTANCE))
            .collect::<TestResult<Vec<_>>>()?;
        let cancel = CancellationToken::new();
        let inputs = Inputs {
            catalog: &catalog,
            contract: &contract,
            rows: &rows,
            records: &records,
            account: None,
        };
        let entries = answer_all(
            &inputs,
            &targets(&["Q12"])?,
            QueryBudget::default(),
            &cancel,
        )
        .await??;
        assert_eq!(reasons(&entries), [Some("too_large")]);
        let broken = NativeReadContract {
            database_name: String::new(),
            ..contract.clone()
        };
        let few = &records[..1];
        let failing = Inputs {
            contract: &broken,
            records: few,
            ..inputs
        };
        let result = answer_all(
            &failing,
            &targets(&["Q12"])?,
            QueryBudget::default(),
            &cancel,
        )
        .await;
        assert!(
            result.is_err(),
            "an invalid contract is a failure, never an entry"
        );
        Ok(())
    }

    #[tokio::test]
    async fn a_state_over_the_value_bound_is_withheld_not_a_failed_report() -> TestResult {
        let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
        let contract = contract(&catalog);
        let rows = vec![
            row(A, "DescribeInstances", ScopeOutcome::Complete)?,
            row(A, "DescribeInstanceImageMetadata", ScopeOutcome::Complete)?,
        ];
        let (key, _) = resource(A, "AWS::EC2::Instance", "i-1", &INSTANCE)?;
        let bound = inventory_assessment::query::q03::MAX_VALUE_BYTES;

        let longest = bound - 5;
        let cancel = CancellationToken::new();
        for (length, expected) in [(longest, None), (bound + 1, Some("too_large"))] {
            let records = vec![(key.clone(), record(&INSTANCE, &"s".repeat(length))?)];
            let inputs = Inputs {
                catalog: &catalog,
                contract: &contract,
                rows: &rows,
                records: &records,
                account: None,
            };
            let entries = answer_all(
                &inputs,
                &targets(&["Q11"])?,
                QueryBudget::default(),
                &cancel,
            )
            .await??;
            assert_eq!(reasons(&entries), [expected], "{length} bytes");
        }
        Ok(())
    }

    #[test]
    fn every_library_subject_has_a_registry_in_the_embedded_catalog() -> TestResult {
        let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
        let all = (1..=20).map(|pack| format!("Q{pack}1")).collect::<Vec<_>>();
        let ids = all.iter().map(String::as_str).collect::<Vec<_>>();
        check_subjects(&catalog, &targets(&ids)?).map_err(|refusal| refusal.to_string())?;
        Ok(())
    }

    #[tokio::test]
    async fn a_cancelled_query_refuses_the_report_with_query_timeout() -> TestResult {
        let catalog = RuntimeCatalog::from_bytes(aws_inventory::catalog::embedded())?;
        let contract = contract(&catalog);
        let rows = vec![
            row(A, "DescribeInstances", ScopeOutcome::Complete)?,
            row(A, "DescribeInstanceImageMetadata", ScopeOutcome::Complete)?,
        ];
        let records = vec![resource(A, "AWS::EC2::Instance", "i-1", &INSTANCE)?];
        let account = AccountId::parse(A)?;
        let cancel = CancellationToken::new();
        cancel.cancel();
        let inputs = Inputs {
            catalog: &catalog,
            contract: &contract,
            rows: &rows,
            records: &records,
            account: Some(&account),
        };
        let result = answer_all(
            &inputs,
            &targets(&["Q11"])?,
            QueryBudget::default(),
            &cancel,
        )
        .await?;
        let Err(refusal) = result else {
            return Err("a cancelled query must refuse the report, not answer it".into());
        };
        assert_eq!(refusal.reason, decision::Reason::QueryTimeout);
        assert!(
            refusal.detail.contains("Q11"),
            "the refusal must name the cancelled query: {}",
            refusal.detail
        );
        Ok(())
    }
}
