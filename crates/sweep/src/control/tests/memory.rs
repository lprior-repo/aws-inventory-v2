#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

mod postgres;

use super::{TestResult, fixture, peer};
use crate::{SweepConfig, SweepControl, SweepSummary, credentials::TestCredentials};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::inventory::AccountId;
use inventory_engine::inventory::{
    MemorySweep, MemorySweepLimits, MemoryTrace, PageCommit, SchemaRegistry, StageLimits,
    WorkCommit,
};
use std::{collections::BTreeSet, num::NonZeroUsize, sync::Arc, time::Duration};

const ACCOUNT: &str = "123456789012";
const OTHER_ACCOUNT: &str = "210987654321";
const REGION: &str = "us-east-1";

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn standalone_scan_makes_exactly_one_describe_regions_request() -> TestResult {
    let count = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let (_, _, _) = collect_with_page_limit(peer::Mode::CountDescribeRegions(Arc::clone(&count)), false, 1, 10).await?;
    assert_eq!(count.load(std::sync::atomic::Ordering::Relaxed), 1);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn memory_collection_consumes_and_stages_the_exact_continuation() -> TestResult {
    let (summary, trace, _) = collect(peer::Mode::Normal, false, 1).await?;
    assert_success(&summary, &trace, 2, 3, 4);
    let listing: Vec<_> = trace
        .work()
        .iter()
        .filter_map(|commit| match commit {
            WorkCommit::PageWithExpectedChildren { item: page, .. }
                if page.page.lease.scope().operation().as_str() == "ListQueues" =>
            {
                Some(page)
            }
            _ => None,
        })
        .collect();
    assert_eq!(listing.len(), 2);
    let first = listing
        .iter()
        .find(|page| page.page.lease.token().is_none())
        .ok_or("first ListQueues page absent")?;
    let second = listing
        .iter()
        .find(|page| page.page.lease.token().is_some())
        .ok_or("continuation ListQueues page absent")?;
    assert!(!first.page.done);
    assert_eq!(first.page.children.len(), 1);
    let token = first
        .page
        .next_token
        .as_deref()
        .ok_or("first ListQueues page did not stage a continuation")?;
    assert_eq!(second.page.lease.token(), Some(token));
    assert_eq!(second.page.children.len(), 1);
    assert!(second.page.done);
    assert!(second.page.next_token.is_none());
    let mut attributes: Vec<_> = trace
        .work()
        .iter()
        .filter_map(|commit| match commit {
            WorkCommit::PageWithExpectedChildren { item: page, .. }
                if page.page.lease.scope().operation().as_str() == "GetQueueAttributes" =>
            {
                Some(page)
            }
            _ => None,
        })
        .flat_map(|page| ids(&page.page))
        .collect();
    attributes.sort_unstable();
    assert_eq!(
        attributes,
        [
            "arn:aws:sqs:us-east-1:123456789012:queue-one",
            "arn:aws:sqs:us-east-1:123456789012:queue-two",
        ]
    );
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn memory_collection_stages_exactly_one_bound_child_per_parent() -> TestResult {
    let state = Arc::new(peer::Fanout::default());
    state.release.cancel();
    let (summary, trace, _) = collect(peer::Mode::Fanout(Arc::clone(&state)), true, 4).await?;
    tokio::time::timeout(Duration::from_secs(1), state.all_children()).await??;
    assert_success(&summary, &trace, 4, 5, 5);

    let parent = trace
        .work()
        .iter()
        .find_map(|commit| match commit {
            WorkCommit::PageWithExpectedChildren { item: page, .. }
                if page.page.lease.scope().operation().as_str() == "ListQueues" =>
            {
                Some(page)
            }
            _ => None,
        })
        .ok_or("missing staged ListQueues parent")?;
    if parent.page.children.len() != 4 {
        return Err("missing staged fanout parent".into());
    }
    assert!(ids(&parent.page).is_empty());
    let mut observed = BTreeSet::new();
    for child in trace.work() {
        let WorkCommit::PageWithExpectedChildren {
            item: inner_child, ..
        } = child
        else {
            continue;
        };
        if inner_child.page.lease.scope().operation().as_str() != "GetQueueAttributes" {
            continue;
        }
        let page = &inner_child.page;
        let scope = page.lease.scope();
        let spec = parent
            .page
            .children
            .iter()
            .find(|spec| spec.scope() == scope)
            .ok_or("child page scope was not admitted by ListQueues")?;
        assert_eq!(spec.bindings(), page.lease.bindings());
        assert!(page.done);
        let [observation] = page.observations.as_slice() else {
            return Err("child should stage exactly one observation".into());
        };
        observed.insert(observation.key().id.as_str());
    }
    assert_eq!(
        observed,
        BTreeSet::from([
            "arn:aws:sqs:us-east-1:123456789012:p1",
            "arn:aws:sqs:us-east-1:123456789012:p2",
            "arn:aws:sqs:us-east-1:123456789012:p3",
            "arn:aws:sqs:us-east-1:123456789012:p4",
        ])
    );
    Ok(())
}

async fn collect(
    mode: peer::Mode,
    fanout: bool,
    workers: usize,
) -> TestResult<(SweepSummary, MemoryTrace, SchemaRegistry)> {
    collect_with_page_limit(mode, fanout, workers, 10).await
}

async fn collect_with_page_limit(
    mode: peer::Mode,
    fanout: bool,
    workers: usize,
    max_pages: u32,
) -> TestResult<(SweepSummary, MemoryTrace, SchemaRegistry)> {
    let account = if matches!(mode, peer::Mode::AlternateAccount) {
        OTHER_ACCOUNT
    } else {
        ACCOUNT
    };
    let root = tempfile::tempdir()?;
    let bytes = if fanout {
        fixture::fanout_catalog(root.path())?
    } else {
        fixture::catalog(root.path(), false)?
    };
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let digest = *registry.digest();
    let control = SweepControl::default();
    let store = MemorySweep::new(
        AccountId::parse(account)?,
        registry.clone(),
        limits()?,
        control.cancel.clone(),
    );
    let peer = peer::Peer::start(root.path(), mode).await?;
    let run = tokio::time::timeout(
        Duration::from_secs(20),
        crate::run_fresh_collection(
            &catalog,
            &store,
            SweepConfig {
                max_pages,
                account_execution_workers: workers,
                ..config(&peer, workers)
            },
            &TestCredentials::new(REGION),
            control,
        ),
    )
    .await;
    let stopped = peer.stop().await;
    let summary = run??;
    stopped?;
    let trace = store.freeze()?;
    assert_eq!(trace.catalog_digest(), &digest);
    Ok((summary, trace, registry))
}

fn config(peer: &peer::Peer, workers: usize) -> SweepConfig {
    SweepConfig {
        region: Some(REGION.to_owned()),
        max_pages: 10,
        account_execution_workers: workers,
        resume: false,
        endpoint: Some(peer.endpoint.clone()),
        ca_bundle: Some(peer.ca.clone()),
        regional_emulators: None,
        idle_timeout: None,
        pool_idle_per_host: None,
        slice_timeout_secs: None,
        max_page_size: None,
        catalog_loaded_ms: 0,
        phase_origin: None,
    }
}

fn limits() -> TestResult<MemorySweepLimits> {
    let items = NonZeroUsize::new(16).ok_or("invalid fixture item cap")?;
    let bytes = NonZeroUsize::new(1_048_576).ok_or("invalid fixture byte cap")?;
    Ok(MemorySweepLimits {
        queue_scopes: items,
        queue_tokens: items,
        queue_bytes: bytes,
        stage: StageLimits {
            items,
            payload_bytes: bytes,
        },
        seed_items: items,
        seed_bytes: bytes,
    })
}

fn assert_success(
    summary: &SweepSummary,
    trace: &MemoryTrace,
    rows: u64,
    scopes: u64,
    pages: usize,
) {
    assert_eq!(trace.account().as_str(), ACCOUNT);
    assert_eq!(summary.rows, rows);
    assert_eq!(summary.outcomes.complete, scopes);
    assert!(
        summary
            .outcomes
            .is_collection_complete(summary.work_remaining)
    );
    assert_eq!(trace.summary().resources_observed, rows);
    assert_eq!(trace.summary().complete_scopes, scopes);
    assert_eq!(trace.summary().work_pending, 0);
    assert_eq!(trace.work().len(), pages);
    assert!(
        trace
            .seeds()
            .iter()
            .flat_map(|seed| seed.work())
            .any(|spec| {
                spec.sweep() == trace.sweep()
                    && spec.scope().account() == trace.account()
                    && spec.scope().operation().as_str() == "ListQueues"
            })
    );
    assert!(trace.work().iter().all(|commit| {
        let lease = commit.lease();
        lease.sweep() == trace.sweep() && lease.scope().account() == trace.account()
    }));
}

fn ids(page: &PageCommit) -> Vec<&str> {
    let mut ids: Vec<_> = page
        .observations
        .iter()
        .map(|observation| observation.key().id.as_str())
        .collect();
    ids.sort_unstable();
    ids
}
