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

use super::{Mode, TestResult, backend::Controlled};
use crate::{options::Options, owner::Owner};
use inventory_core::inventory::{AccountId, OperationId, Region, ScopeKey, ServiceId};
use inventory_engine::inventory::{DatabaseUrl, PgStore, PgWriteConfig, SweepId, WorkSpec};
use std::{sync::Arc, time::Duration};

const GRACE: Duration = Duration::from_secs(3);

fn scope(region: &str, service: &str, operation: &str) -> TestResult<ScopeKey> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(region)?,
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        None,
    )?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn blocked_bulk_write_allows_chain_ack_and_scope_flush_while_global_flush_waits() -> TestResult
{
    use inventory_harness::postgres::{TestDatabase, admin_url};

    let database = TestDatabase::create(&admin_url()?).await?;
    let (registry, _) = super::support::catalog::registry(2, None)?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let sweep = SweepId::new("writer-chain-progress".to_owned())?;
    let chain_scope = scope("us-east-1", "example", "ListThings0")?;
    let bulk_scope = scope("us-east-1", "example", "ListThings1")?;
    let chain = WorkSpec::new(sweep.clone(), chain_scope, None, Vec::new())?;
    let bulk = WorkSpec::new(sweep.clone(), bulk_scope, None, Vec::new())?;
    store.seed_works(&[chain, bulk]).await?;
    let leases = store.claim_batch(&sweep, 100, 60_000, 2).await?;
    let next_chain = leases
        .iter()
        .find(|lease| lease.scope().operation().as_str() == "ListThings0")
        .cloned()
        .ok_or("missing chain lease")?;
    let next_bulk = leases
        .into_iter()
        .find(|lease| lease.scope().operation().as_str() == "ListThings1")
        .ok_or("missing bulk lease")?;
    let options = Options::standalone(&[("example", "ListThings0")])?;
    check_eq!(options.lanes, 3);
    let backend = Controlled::new(Mode::BlockSequence(1), 0);
    let owner = Owner::start(Arc::clone(&backend), options)?;
    let chain_lane = owner.producer.lane(next_chain.scope())?;
    let bulk_lane = owner.producer.lane(next_bulk.scope())?;
    check_eq!(chain_lane, 2);
    check!(bulk_lane < 2);

    let handle = crate::WriterHandle {
        producer: owner.producer.clone(),
        store: Arc::new(store),
    };
    let chain_scope_copy = next_chain.scope().clone();
    let bulk_ticket = handle.enqueue(super::support::page(next_bulk, 1)).await?;
    backend.started(1).await?;
    let chain_ticket = handle.enqueue(super::support::page(next_chain, 2)).await?;
    backend.started(2).await?;

    let (ack, _) = tokio::time::timeout(Duration::from_secs(2), chain_ticket.wait()).await??;
    check_eq!(ack.stats.resources_inserted, 2);
    tokio::time::timeout(
        Duration::from_secs(2),
        handle.flush_scope(&chain_scope_copy),
    )
    .await??;
    check_eq!(backend.durable()?, vec![2]);
    check_eq!(backend.active(), 1);

    {
        let global_flush = handle.flush();
        tokio::pin!(global_flush);
        let bulk_ack = bulk_ticket.wait();
        tokio::pin!(bulk_ack);
        check!(futures_util::poll!(global_flush.as_mut()).is_pending());
        check!(futures_util::poll!(bulk_ack.as_mut()).is_pending());

        backend.release(1);
        let (resolved_ack, _) = tokio::time::timeout(Duration::from_secs(2), bulk_ack).await??;
        check_eq!(resolved_ack.stats.resources_inserted, 1);
        tokio::time::timeout(Duration::from_secs(2), global_flush).await??;
    }
    let stats = owner.drain(GRACE).await?;
    check_eq!((stats.accepted_pages, stats.committed_pages), (2, 2));
    check_eq!(
        (
            stats.rejected_pages,
            stats.ambiguous_pages,
            stats.aborted_pages
        ),
        (0, 0, 0)
    );
    check_eq!(stats.barriers_completed, 4);
    check_eq!(stats.payload_bytes_reserved, 0);
    check_eq!(stats.queued_commands, 0);
    check_eq!(backend.active(), 0);
    let mut durable = backend.durable()?;
    durable.sort_unstable();
    check_eq!(durable, vec![1, 2]);
    Arc::try_unwrap(handle.store)
        .map_err(|_| "writer retained store")?
        .close()
        .await;
    database.finish().await?;
    Ok(())
}
