mod admission;
mod bounds;
mod lease_budget;
mod page_loop;
mod shutdown;
mod slice_pending;
mod support;

use super::*;

#[test]
fn account_scope_is_scheduled_once_at_home_region() -> Result<(), Box<dyn std::error::Error>> {
    let home = RegionId::parse("us-east-1")?;
    let regions = vec![
        Region::Regional(home.clone()),
        Region::Regional(RegionId::parse("us-west-2")?),
    ];
    let mut planned = plan_regions(PlanScope::Account, &regions, &home);
    let only = planned.next().ok_or("account scope missing")?;
    assert!(planned.next().is_none());
    assert_eq!(only.scope, Region::Global);
    assert_eq!(only.request, Region::Regional(home));
    Ok(())
}

#[test]
fn discovered_region_names_are_deduplicated_in_first_seen_order() {
    let rows = ["us-west-2", "us-east-1", "us-west-2", "us-east-1"]
        .into_iter()
        .map(|name| {
            inventory_core::record::scalar_record(inventory_core::record::ValueRef::Text(name))
        })
        .collect::<Result<Vec<_>, _>>();
    let expected = ["us-west-2", "us-east-1"]
        .into_iter()
        .map(|name| RegionId::parse(name).map(Region::Regional))
        .collect::<Result<Vec<_>, _>>();
    assert!(rows.is_ok() && expected.is_ok());
    assert_eq!(
        rows.ok()
            .and_then(|item_rows| parse_regions(&item_rows, &[]).ok()),
        expected.ok()
    );
}

#[tokio::test]
async fn cancelled_executor_rejects_unstarted_request() -> Result<(), Box<dyn std::error::Error>> {
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    executor.cancel();
    let result = executor
        .execute("test", || async {
            Ok::<(), inventory_engine::limiter::ApiError>(())
        })
        .await;
    assert!(matches!(
        result,
        Err(inventory_engine::limiter::ApiError::Cancelled)
    ));
    Ok(())
}

#[test]
fn only_executor_cancellation_is_reported_as_cancelled() {
    use inventory_engine::limiter::ApiError;
    assert!(SweepError::Api(ApiError::Cancelled).is_cancelled());
    assert!(!SweepError::Operation("no pending sweep to resume").is_cancelled());
}
