use super::super::{Owned, SettleRequest};
use crate::{
    execution::{
        Region, RuntimeCatalog, SweepError, page, shared, test_catalog,
        test_transport::{Resources, TestResult, lease},
    },
    sdk_test_support::{ReplayResponse, SdkReplay},
};
use inventory_engine::inventory::ProjectionResource;
use std::{cell::Cell, time::Duration};

const OP: &str = "DescribeReplaceRootVolumeTasks";

fn response(rows: &str, token: &str) -> ReplayResponse {
    let xml = format!(
        r#"<DescribeReplaceRootVolumeTasksResponse xmlns="http://ec2.amazonaws.com/doc/2016-11-15/">
        <requestId>fixture</requestId><replaceRootVolumeTaskSet>{rows}</replaceRootVolumeTaskSet>
        {token}</DescribeReplaceRootVolumeTasksResponse>"#
    );
    ReplayResponse::new(http::StatusCode::OK, http::HeaderMap::new(), xml)
}

async fn collect(
    catalog: &RuntimeCatalog<'_>,
    serial: bool,
) -> TestResult<Vec<ProjectionResource>> {
    let plan = catalog.lookup("ec2", OP).ok_or("missing EC2 root plan")?;
    let (database, store, initial) = lease(catalog, plan, Region::parse("us-east-1")?).await?;
    let sweep = initial.sweep().clone();
    let mut replay = SdkReplay::new([
        response("", "<nextToken>second</nextToken>"),
        response("", "<nextToken>third</nextToken>"),
        response(
            "<item><replaceRootVolumeTaskId>replace-historical</replaceRootVolumeTaskId>
            <instanceId>i-12345678</instanceId><taskState>succeeded</taskState>
            <startTime>2025-01-02T03:04:05Z</startTime><completeTime>2025-01-02T03:05:06Z</completeTime></item>",
            "<nextToken>fourth</nextToken>",
        ),
        response("", ""),
    ]).await?;
    let resources =
        Resources::with_endpoint("us-east-1", replay.endpoint(), replay.ca_pem()).await?;
    let progress = crate::control::Progress::new(None);
    let context = &resources.runtime(catalog, &store, &progress)?;
    let slots = shared::PageSlots::from_plan(shared::CapacityPlan::partition(1, 1));
    let page_slots = serial.then(|| slots.permit_pools());
    let owned = Owned::default();
    let request = SettleRequest {
        id: owned.admit_batch(std::slice::from_ref(&initial))?.start,
        lease: initial,
        heartbeat: Duration::from_secs(20),
        permit: page_slots
            .as_ref()
            .and_then(|pool| pool.try_acquire_primary()),
        page_slots,
    };
    let staged = &Cell::new(0_u8);
    let commits = &Cell::new(0_u8);
    let data_ready = &tokio::sync::Notify::new();
    let summary = owned
        .settle(
            request,
            || true,
            |lease, keep| async move {
                let stage = page::stage_page(context, lease, keep).await;
                staged.set(staged.get().saturating_add(1));
                if staged.get() == 3 {
                    data_ready.notify_one();
                }
                stage
            },
            |stage, lease| async move {
                commits.set(commits.get().saturating_add(1));
                if !serial && commits.get() == 1 {
                    // Hold the first real write until two more SDK calls have finished.
                    tokio::time::timeout(Duration::from_secs(10), data_ready.notified())
                        .await
                        .map_err(|_| {
                            SweepError::Operation("third page blocked behind the first receipt")
                        })?;
                }
                if (serial && staged.get() != commits.get())
                    || (!serial && commits.get() <= 2 && staged.get() != 3)
                {
                    return Err(SweepError::Operation(
                        "unexpected read-ahead across data page or slot",
                    ));
                }
                page::commit_stage(context, stage, lease).await
            },
            |_| async { Err(SweepError::Operation("unexpected renewal")) },
        )
        .await?;
    let durable = store.sweep_summary(&sweep).await?;
    if commits.get() != 4
        || summary.resource_writes != 1
        || !owned.take().is_empty()
        || durable.work_pending != 0
        || durable.complete_scopes != 1
        || slots.available_permits() != 1
    {
        return Err("incomplete or duplicate page settlement".into());
    }
    let requests = replay.finish().await?;
    let mut tokens = Vec::new();
    for request in &requests {
        let body = std::str::from_utf8(&request.body)?;
        if !body.contains("Action=DescribeReplaceRootVolumeTasks") || body.contains("Filter.") {
            return Err("expected exhaustive root task request".into());
        }
        tokens.push(
            body.split('&')
                .find_map(|field| field.strip_prefix("NextToken=")),
        );
    }
    if tokens != [None, Some("second"), Some("third"), Some("fourth")] {
        return Err("incorrect EC2 continuation order".into());
    }
    let resources = crate::test_store::projection_resources(&store, None, 2).await?;
    store.close().await;
    database.finish().await?;
    Ok(resources)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn historical_task_after_two_empty_pages_matches_serial_postgres_contents() -> TestResult {
    let bytes = test_catalog::compile("ec2", "2016-11-15", &[OP], None, |_, _| Ok(()))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let serial = collect(&catalog, true).await?;
    let pipelined = collect(&catalog, false).await?;
    let [task] = serial.as_slice() else {
        return Err("expected one historical task".into());
    };
    if task.key.id.as_str() != "replace-historical" || serial != pipelined {
        return Err("historical task identity or payload changed".into());
    }
    Ok(())
}
