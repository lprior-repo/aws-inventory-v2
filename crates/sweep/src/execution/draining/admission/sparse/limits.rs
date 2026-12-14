use super::super::{MAX_PAGES_PER_CLAIM, Owned, SettleRequest};
use crate::execution::{
    Region, RuntimeCatalog, SweepError, page, test_catalog,
    test_transport::{Resources, TestResult, lease},
};
use crate::sdk_test_support::{ReplayResponse, SdkReplay};
use std::{cell::Cell, time::Duration};

const OP: &str = "DescribeReplaceRootVolumeTasks";

fn response(token: Option<&str>) -> ReplayResponse {
    let token = token.map_or_else(String::new, |value| {
        format!("<nextToken>{value}</nextToken>")
    });
    ReplayResponse::new(
        http::StatusCode::OK,
        http::HeaderMap::new(),
        format!(
            "<DescribeReplaceRootVolumeTasksResponse xmlns=\"http://ec2.amazonaws.com/doc/2016-11-15/\"><requestId>fixture</requestId><replaceRootVolumeTaskSet/>{token}</DescribeReplaceRootVolumeTasksResponse>"
        ),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stop {
    Cancel,
    Cycle,
    ClaimBudget,
}

async fn run(stop: Stop) -> TestResult {
    let expected = if stop == Stop::ClaimBudget {
        MAX_PAGES_PER_CLAIM
    } else {
        2
    };
    let responses = (1..=expected).map(|ordinal| {
        let value = if stop == Stop::Cycle { 1 } else { ordinal };
        response(Some(&format!("cursor-{value}")))
    });
    let bytes = test_catalog::compile("ec2", "2016-11-15", &[OP], None, |_, _| Ok(()))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let plan = catalog.lookup("ec2", OP).ok_or("missing EC2 root plan")?;
    let (database, store, initial) = lease(&catalog, plan, Region::parse("us-east-1")?).await?;
    let sweep = initial.sweep().clone();
    let mut replay = SdkReplay::new(responses).await?;
    let mut resources =
        Resources::with_endpoint("us-east-1", replay.endpoint(), replay.ca_pem()).await?;
    // Exercise the per-claim limit without hitting the separate sweep page limit.
    resources.set_max_pages(u32::from(MAX_PAGES_PER_CLAIM).saturating_add(1));
    let progress = crate::control::Progress::new(None);
    let context = &resources.runtime(&catalog, &store, &progress)?;
    let owned = Owned::default();
    let request = SettleRequest {
        id: owned.admit_batch(std::slice::from_ref(&initial))?.start,
        lease: initial,
        heartbeat: Duration::from_secs(20),
        permit: None,
        page_slots: None,
    };
    let staged = &Cell::new(0_u16);
    let commits = &Cell::new(0_u16);
    let cancelled = &Cell::new(false);
    let successor_ready = &tokio::sync::Notify::new();
    let issued = &Cell::new(0_u16);
    owned
        .settle(
            request,
            || !cancelled.get(),
            |lease, keep| {
                issued.set(issued.get().saturating_add(1));
                async move {
                    let stage = page::stage_page(context, lease, keep).await;
                    staged.set(staged.get().saturating_add(1));
                    if staged.get() == 2 {
                        cancelled.set(stop == Stop::Cancel);
                        successor_ready.notify_one();
                    }
                    stage
                }
            },
            |stage, lease| async move {
                commits.set(commits.get().saturating_add(1));
                let keep = match &stage {
                    page::PageStage::Commit { keep, .. } => *keep,
                    _ => false,
                };
                if commits.get() == 1 {
                    tokio::time::timeout(Duration::from_secs(10), successor_ready.notified())
                        .await
                        .map_err(|_| SweepError::Operation("successor read did not settle"))?;
                }
                if keep != (commits.get() < expected) {
                    return Err(SweepError::Operation("unexpected lease retention at stop"));
                }
                page::commit_stage(context, stage, lease).await
            },
            |_| async { Err(SweepError::Operation("unexpected renewal")) },
        )
        .await?;
    let requests = replay.finish().await?;
    if issued.get() != expected
        || staged.get() != expected
        || commits.get() != expected
        || requests.len() != usize::from(expected)
        || !owned.take().is_empty()
    {
        return Err("issued, staged, or committed beyond the expected prefix".into());
    }
    let durable = store.sweep_summary(&sweep).await?;
    if stop == Stop::Cycle {
        if durable.partial_scopes != 1 || durable.work_pending != 0 {
            return Err("cycle did not settle as partial".into());
        }
    } else {
        if durable.work_pending != 1 || durable.partial_scopes != 0 {
            return Err("stopped scope must remain resumable".into());
        }
        let resumed = store
            .claim(&sweep, crate::execution::now_ms()?, 60_000)
            .await?
            .ok_or("durable continuation unavailable")?;
        let cursor = page::cursor::Cursor::decode(resumed.token())?;
        if cursor.partial || cursor.pages != u32::from(expected) || cursor.current.is_none() {
            return Err("wrong durable cursor after stop".into());
        }
        store.release_lease(resumed).await?;
    }
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn cancellation_commits_one_started_successor_without_reading_a_later_page() -> TestResult {
    run(Stop::Cancel).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn repeated_empty_cursor_stops_read_ahead_at_the_cycle() -> TestResult {
    run(Stop::Cycle).await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn page_budget_stages_and_commits_exactly_the_claim_limit() -> TestResult {
    run(Stop::ClaimBudget).await
}
