mod admission;
mod bounds;
mod lease_budget;
mod page_loop;
mod shutdown;
mod slice_pending;
mod support;

use super::*;

#[test]
fn missing_dispatch_reports_the_exact_catalog_operation() -> Result<(), Box<dyn std::error::Error>>
{
    let bytes = std::fs::read(
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../catalog/aws-api.catalog"),
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    validate_sdk_operation(&catalog, "ec2", "DescribeInstances")?;
    assert!(matches!(
        validate_sdk_operation(&catalog, "ec2", "MissingOperation"),
        Err(SweepError::MissingSdkOperation { service, operation })
            if service == "ec2" && operation == "MissingOperation"
    ));
    Ok(())
}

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
