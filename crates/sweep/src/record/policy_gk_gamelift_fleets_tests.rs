mod fixture;
mod scenario;
use crate::execution::page::cursor;

use crate::{
    execution::{
        page::{child, consumer_index::ConsumerIndex},
        routing,
    },
    input, record, request,
};
use cursor::Cursor;
use inventory_core::{
    catalog::runtime::{PlanScope, RuntimeCatalog},
    inventory::{AccountId, DiscoveryContext, OperationId, Region, RegionId, ScopeKey, ServiceId},
    record::{KeyRef, Record, ValueRef},
};
use inventory_engine::inventory::{PageCommit, PgStore, SchemaRegistry, SweepId, WorkSpec};
use serde_json::{Value as Json, json};
use std::collections::BTreeSet;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;
const KIND: &str = "AWS::GameLift::ContainerFleet";

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_owned_container_fleets_when_empty_continuation_reopens_then_distinct_native_rows_and_graph_nodes_survive_without_detail_calls()
-> TestResult {
    let catalog = fixture::catalog()?;
    let mut scenario = scenario::Scenario::new(&catalog, "container-fleets-restart").await?;
    scenario.page(&catalog, 0, 0, fixture::response(0)?).await?;
    assert_eq!(
        crate::test_store::projection_resources(&scenario.store, None, 10)
            .await?
            .len(),
        0
    );
    scenario = scenario.reopen().await?;
    scenario.page(&catalog, 1, 1, fixture::response(1)?).await?;
    scenario = scenario.reopen().await?;
    scenario.page(&catalog, 2, 2, fixture::response(2)?).await?;
    scenario = scenario.reopen().await?;
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 3, 10_000)
            .await?
            .is_none(),
    );
    let reader = scenario.reader().await?;
    let saved: Vec<(String, String, Vec<u8>)> =
        sqlx::query_as("SELECT kind,id,record FROM resource_facets ORDER BY id")
            .fetch_all(&reader)
            .await?;
    assert_eq!(saved.len(), 2);
    let expected_ids = [fixture::arn("first"), fixture::arn("later")];
    assert_eq!(
        saved
            .iter()
            .map(|(kind, id, _)| (kind.as_str(), id.as_str()))
            .collect::<Vec<_>>(),
        expected_ids
            .iter()
            .map(|id| (KIND, id.as_str()))
            .collect::<Vec<_>>()
    );
    let fields = fixture::fields()?;
    for ((_, _, bytes), ordinal) in saved.into_iter().zip(["first", "later"]) {
        let persisted = Record::from_bytes(bytes)?;
        assert_eq!(
            fixture::json_value(ValueRef::Map(persisted.root()), &fields)?,
            fixture::row(ordinal)
        );
    }
    let pending: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM unresolved_refs")
        .fetch_one(&reader)
        .await?;
    assert_eq!(pending, 0);
    reader.close().await;
    let nodes = crate::test_store::projection_resources(&scenario.store, None, 10).await?;
    assert_eq!(
        nodes
            .iter()
            .map(|node| (node.key.kind.as_str(), node.key.id.as_str()))
            .collect::<BTreeSet<_>>(),
        expected_ids
            .iter()
            .map(|id| (KIND, id.as_str()))
            .collect::<BTreeSet<_>>()
    );
    assert_eq!(
        crate::test_store::projection_edges(&scenario.store, None, 10)
            .await?
            .edges
            .len(),
        0
    );
    scenario.finish().await
}

#[test]
fn given_reviewed_container_metadata_when_embedded_plan_compiles_then_detail_content_credentials_and_mutations_remain_uncallable()
-> TestResult {
    let catalog = fixture::catalog()?;
    assert_eq!(scenario::plan(&catalog)?.kind().as_str(), KIND);
    for operation in fixture::FORBIDDEN {
        assert!(
            catalog.lookup("gamelift", operation).is_none(),
            "forbidden {operation} became callable"
        );
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_actual_request_scope_when_a_fleet_arn_is_hostile_then_the_whole_page_has_no_postgres_or_graph_observation()
-> TestResult {
    let catalog = fixture::catalog()?;
    for (ordinal, arn, message) in [
        ("malformed", "not-an-arn", "modeled ARN is malformed"),
        (
            "foreign-account",
            "arn:aws:gamelift:us-east-1:999999999999:containerfleet/containerfleet-bad",
            "modeled ARN does not match trusted request scope",
        ),
        (
            "foreign-partition",
            "arn:aws-cn:gamelift:us-east-1:123456789012:containerfleet/containerfleet-bad",
            "modeled ARN does not match trusted request scope",
        ),
        (
            "foreign-request-region",
            "arn:aws:gamelift:us-west-2:123456789012:containerfleet/containerfleet-bad",
            "modeled ARN does not match trusted request scope",
        ),
    ] {
        let scenario = scenario::Scenario::new(&catalog, ordinal).await?;
        scenario.page(&catalog, 0, 0, fixture::response(0)?).await?;
        let mut hostile = fixture::row("bad");
        hostile
            .as_object_mut()
            .ok_or("hostile row is not an object")?
            .insert("FleetArn".to_owned(), json!(arn));
        let error = scenario
            .page(
                &catalog,
                1,
                1,
                json!({"ContainerFleets":[fixture::row("first"),hostile]}),
            )
            .await
            .err()
            .ok_or("hostile fleet ARN was accepted")?;
        assert_eq!(
            error.to_string(),
            format!("sweep operation failed: {message}"),
            "{ordinal}"
        );
        let reader = scenario.reader().await?;
        let rows: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM resource_facets")
            .fetch_one(&reader)
            .await?;
        let references: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM unresolved_refs")
            .fetch_one(&reader)
            .await?;
        assert_eq!((rows, references), (0, 0), "{ordinal}");
        reader.close().await;
        assert_eq!(
            crate::test_store::projection_resources(&scenario.store, None, 10)
                .await?
                .len(),
            0,
            "{ordinal}"
        );
        assert_eq!(
            crate::test_store::projection_edges(&scenario.store, None, 10)
                .await?
                .edges
                .len(),
            0,
            "{ordinal}"
        );
        scenario.finish().await?;
    }
    Ok(())
}
