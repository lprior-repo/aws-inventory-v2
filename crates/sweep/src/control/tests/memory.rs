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
async fn memory_collection_consumes_and_stages_the_exact_continuation() -> TestResult {
    let (summary, trace, _) = collect(peer::Mode::Normal, false, 1).await?;
    assert_success(&summary, &trace, 2, 1, 2);
    let [WorkCommit::Page(first), WorkCommit::Page(second)] = trace.work() else {
        return Err("expected exactly two staged pages".into());
    };
    assert_eq!(first.page.lease.scope(), second.page.lease.scope());
    assert!(!first.page.done);
    assert!(first.page.lease.token().is_none());
    let token = first
        .page
        .next_token
        .as_deref()
        .ok_or("first page did not stage a continuation")?;
    assert_eq!(second.page.lease.token(), Some(token));
    assert!(second.page.done);
    assert!(second.page.next_token.is_none());
    assert_eq!(ids(&first.page), ["item/one"]);
    assert_eq!(ids(&second.page), ["item/two"]);
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn memory_collection_stages_exactly_one_bound_child_per_parent() -> TestResult {
    let state = Arc::new(peer::Fanout::default());
    state.release.cancel();
    let (summary, trace, _) = collect(peer::Mode::Fanout(Arc::clone(&state)), true, 4).await?;
    tokio::time::timeout(Duration::from_secs(1), state.all_children()).await??;
    assert_success(&summary, &trace, 8, 5, 5);

    let [WorkCommit::Page(parent), children @ ..] = trace.work() else {
        return Err("missing staged fanout parent".into());
    };
    assert_eq!(parent.page.lease.scope().operation().as_str(), "ListItems");
    assert_eq!(ids(&parent.page), ["p1", "p2", "p3", "p4"]);
    assert_eq!(parent.page.children.len(), 4);
    let mut observed = BTreeSet::new();
    for child in children {
        let WorkCommit::Page(child) = child else {
            return Err("expected staged child page, not a terminal failure".into());
        };
        let page = &child.page;
        let scope = page.lease.scope();
        assert_eq!(scope.operation().as_str(), "ListUnused");
        assert!(
            parent
                .page
                .children
                .iter()
                .any(|spec| spec.scope() == scope)
        );
        assert!(page.done);
        let parent_id = scope
            .parent()
            .ok_or("child lost its binding parent")?
            .id
            .as_str();
        let [observation] = page.observations.as_slice() else {
            return Err("child should stage exactly one observation".into());
        };
        observed.insert((parent_id, observation.key().id.as_str()));
    }
    assert_eq!(
        observed,
        BTreeSet::from([("p1", "c1"), ("p2", "c2"), ("p3", "c3"), ("p4", "c4")])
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
        concurrency: workers,
        account_execution_workers: workers,
        resume: false,
        endpoint: Some(peer.endpoint.clone()),
        ca_bundle: Some(peer.ca.clone()),
        idle_timeout: None,
        pool_idle_per_host: None,
        slice_timeout_secs: None,
        max_rps: None,
        max_rps_milli: None,
        initial_rps: None,
        per_bucket_concurrency: None,
        max_page_size: None,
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
                    && spec.scope().operation().as_str() == "ListItems"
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
