mod cases;
mod fixture;
mod safety;
mod scenario;
use crate::execution::page::cursor;

use crate::{
    execution::{
        page::{child, consumer_index::ConsumerIndex},
        routing,
    },
    input,
};
use inventory_core::{
    catalog::runtime::{CallablePlan, PlanScope, RuntimeCatalog},
    inventory::{AccountId, DiscoveryContext, OperationId, Region, RegionId, ScopeKey, ServiceId},
    record::{Key, Record, Value, ValueRef},
};
use scenario::Scenario;
use serde_json::{Value as Json, json};
use sqlx::{Connection, PgConnection};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

async fn resume_root(case: &cases::Case) -> TestResult {
    let catalog = fixture::catalog()?;
    let mut scenario = Scenario::new(&catalog, case).await?;
    scenario.seed(&catalog, case).await?;
    let lease = scenario.claim(case, 0).await?;
    scenario
        .apply(&catalog, case, lease, 0, case.page(0)?, 0)
        .await?;
    scenario.assert_empty().await?;
    let abandoned = scenario.claim(case, 1).await?;
    let token = abandoned
        .token()
        .ok_or("empty page lost continuation")?
        .to_vec();
    let bindings = abandoned.bindings().to_vec();
    let generation = abandoned.generation();
    drop(abandoned);
    // Freeze the abandoned lease against PostgreSQL's clock so store reopen
    // time cannot make the first reclaim check expire it by accident.
    let mut connection = PgConnection::connect(scenario.database.url()).await?;
    sqlx::query(
        "UPDATE inventory.work_queue SET lease_until=(EXTRACT(EPOCH FROM clock_timestamp()) * 1000)::bigint + 60000 WHERE sweep_id=$1",
    )
    .bind(scenario.sweep.as_str())
    .execute(&mut connection)
    .await?;
    connection.close().await?;
    scenario = scenario.reopen().await?;
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 2, 10)
            .await?
            .is_none(),
        "unexpired lease must not be stolen"
    );
    let reader = scenario.reader().await?;
    crate::test_store::expire_single_lease(&reader, &scenario.sweep, generation, Some(&token))
        .await?;
    reader.close().await;
    let reclaimed = scenario.claim(case, 12).await?;
    assert_eq!(reclaimed.generation(), generation + 1);
    assert_eq!(reclaimed.token(), Some(token.as_slice()));
    assert_eq!(reclaimed.bindings(), bindings);
    scenario
        .apply(&catalog, case, reclaimed, 1, case.page(1)?, 12)
        .await?;
    scenario = scenario.reopen().await?;
    let lease = scenario.claim(case, 13).await?;
    scenario
        .apply(&catalog, case, lease, 2, case.page(2)?, 13)
        .await?;
    scenario = scenario.reopen().await?;
    assert!(
        scenario
            .store
            .claim(&scenario.sweep, 14, 10)
            .await?
            .is_none()
    );
    scenario.assert_resources(&catalog, case).await?;
    scenario.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_ad_configurations_when_empty_continuation_is_reclaimed_after_store_open_then_both_metadata_nodes_survive()
-> TestResult {
    resume_root(cases::CASES.first().ok_or("ad configuration case absent")?).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_failover_slate_configurations_when_empty_continuation_is_reclaimed_after_store_open_then_both_metadata_nodes_survive()
-> TestResult {
    resume_root(cases::CASES.last().ok_or("failover slate case absent")?).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_valid_owned_row_before_hostile_arn_when_native_page_is_consumed_then_scope_failure_prevents_any_page_commit()
-> TestResult {
    let catalog = fixture::catalog()?;
    for case in cases::CASES {
        for forged in [
            "not-an-arn".to_owned(),
            format!("arn:aws:ivs:us-east-1:999999999999:{}/later", case.resource),
            format!(
                "arn:aws-cn:ivs:us-east-1:123456789012:{}/later",
                case.resource
            ),
            format!("arn:aws:ivs:us-west-2:123456789012:{}/later", case.resource),
        ] {
            let mut scenario = Scenario::new(&catalog, case).await?;
            scenario.seed(&catalog, case).await?;
            let lease = scenario.claim(case, 0).await?;
            let generation = lease.generation();
            let mut foreign = case.row("later");
            foreign
                .as_object_mut()
                .ok_or("IVS row is not an object")?
                .insert("arn".to_owned(), json!(forged));
            let body = json!({case.items:[case.row("first"), foreign]});
            let error = scenario
                .apply(&catalog, case, lease, 0, body, 0)
                .await
                .err()
                .ok_or("hostile IVS ARN admitted")?;
            assert!(
                error.to_string().contains("modeled ARN"),
                "{}: {error}",
                case.operation
            );
            scenario = scenario.reopen().await?;
            scenario.assert_empty().await?;
            let reader = scenario.reader().await?;
            let queued: Vec<(String,)> = sqlx::query_as("SELECT sweep_id FROM work_queue")
                .fetch_all(&reader)
                .await?;
            assert_eq!(queued, [(case.operation.to_owned(),)]);
            crate::test_store::expire_single_lease(&reader, &scenario.sweep, generation, None)
                .await?;
            reader.close().await;
            let retry = scenario.claim(case, 11).await?;
            assert_eq!(retry.generation(), generation + 1);
            assert_eq!(retry.token(), None);
            scenario.finish().await?;
        }
    }
    Ok(())
}

#[test]
fn given_promoted_metadata_roots_when_compiling_then_secret_content_mutations_stay_denied_and_stream_key_guard_survives()
-> TestResult {
    use inventory_core::catalog::runtime::{MissingSelected, RowPredicatePlan, RowValueType};
    let catalog = fixture::catalog()?;
    let allowed = [
        "ListAdConfigurations",
        "ListFailoverSlateConfigurations",
        "ListChannels",
        "ListStreamKeys",
    ];
    for operation in fixture::OPERATIONS {
        assert_eq!(
            catalog.lookup("ivs", operation).is_some(),
            allowed.contains(operation),
            "unexpected callable IVS operation {operation}"
        );
    }
    let stream_keys = catalog
        .lookup("ivs", "ListStreamKeys")
        .ok_or("stream-key metadata plan absent")?;
    let field = fixture::fields()?
        .id("channelArn")
        .ok_or("channel ARN field absent")?;
    assert_eq!(
        stream_keys.row_policy().assertions.as_ref(),
        [RowPredicatePlan::SelectedRequestEquals {
            selected: vec![field].into_boxed_slice(),
            request: vec![field].into_boxed_slice(),
            value_type: RowValueType::String,
            missing: MissingSelected::AllowAbsent,
        }]
    );
    Ok(())
}
