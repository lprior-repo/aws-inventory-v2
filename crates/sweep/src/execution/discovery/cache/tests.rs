use super::*;
use tokio::time::timeout;
const WAIT: Duration = Duration::from_secs(2);

#[tokio::test]
async fn leases_expire_and_are_service_account_region_isolated()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let now = Instant::now();
    let key = (
        "timestream-write".to_owned(),
        "123456789012".to_owned(),
        "us-east-1".to_owned(),
    );
    let expected = Arc::<str>::from("https://ingest-cell1.timestream.us-east-1.amazonaws.com");
    let CacheClaim::Leader(mut leader) = cache.claim(&key, now) else {
        return Err("missing leader".into());
    };
    let expires = now
        .checked_add(Duration::from_secs(60))
        .ok_or("clock overflow")?;
    leader.finish(DiscoveryOutcome::Ready(Lease {
        endpoint: expected.clone(),
        expires,
    }));
    let CacheClaim::Ready(first) = cache.claim(&key, now) else {
        return Err("live lease absent".into());
    };
    let CacheClaim::Ready(again) = cache.claim(&key, now) else {
        return Err("cached lease absent".into());
    };
    assert!(Arc::ptr_eq(&expected, &first));
    assert!(Arc::ptr_eq(&first, &again));
    assert!(matches!(cache.claim(&key, expires), CacheClaim::Leader(_)));
    let query = ("timestream-query".to_owned(), key.1.clone(), key.2.clone());
    assert!(matches!(cache.claim(&query, now), CacheClaim::Leader(_)));
    let account = (key.0.clone(), "999999999999".to_owned(), key.2.clone());
    assert!(matches!(cache.claim(&account, now), CacheClaim::Leader(_)));
    let region = (key.0.clone(), key.1.clone(), "us-west-2".to_owned());
    assert!(matches!(cache.claim(&region, now), CacheClaim::Leader(_)));
    Ok(())
}

#[tokio::test]
async fn endpoint_discovery_claims_coalesce_and_publish_once()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = (
        "svc".to_owned(),
        "123456789012".to_owned(),
        "us-east-1".to_owned(),
    );
    let now = Instant::now();
    let mut leader = match cache.claim(&key, now) {
        CacheClaim::Leader(leader) => leader,
        _ => return Err("first discovery claim was not leader".into()),
    };
    let mut follower = match cache.claim(&key, now) {
        CacheClaim::Waiter(follower) => follower,
        _ => return Err("concurrent discovery claim was not waiter".into()),
    };
    let endpoint = Arc::<str>::from("https://ingest-cell1.timestream.us-east-1.amazonaws.com");
    leader.finish(DiscoveryOutcome::Ready(Lease {
        endpoint: endpoint.clone(),
        expires: now
            .checked_add(Duration::from_secs(60))
            .ok_or("clock overflow")?,
    }));
    timeout(WAIT, follower.changed()).await??;
    match cache.claim(&key, now) {
        CacheClaim::Ready(cached) if Arc::ptr_eq(&cached, &endpoint) => Ok(()),
        _ => Err("published discovery lease was not shared".into()),
    }
}

#[tokio::test]
async fn cancelled_discovery_leader_releases_waiters() -> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = (
        "svc".to_owned(),
        "123456789012".to_owned(),
        "us-east-1".to_owned(),
    );
    let leader = match cache.claim(&key, Instant::now()) {
        CacheClaim::Leader(leader) => leader,
        _ => return Err("first discovery claim was not leader".into()),
    };
    let mut follower = match cache.claim(&key, Instant::now()) {
        CacheClaim::Waiter(follower) => follower,
        _ => return Err("concurrent discovery claim was not waiter".into()),
    };
    drop(leader);
    timeout(WAIT, follower.changed()).await??;
    match cache.claim(&key, Instant::now()) {
        CacheClaim::Leader(_) => Ok(()),
        _ => Err("cancelled discovery did not release its key".into()),
    }
}

#[tokio::test]
async fn a_cancelled_executor_stops_waiting_for_another_workers_discovery()
-> Result<(), Box<dyn std::error::Error>> {
    use inventory_engine::limiter::{ApiExecutor, ExecutorConfig};

    let cache = EndpointCache::default();
    let key = (
        "svc".to_owned(),
        "123456789012".to_owned(),
        "us-east-1".to_owned(),
    );
    let CacheClaim::Leader(_leader) = cache.claim(&key, Instant::now()) else {
        return Err("first discovery claim was not leader".into());
    };
    let owner = CancellationToken::new();
    let executor = ApiExecutor::new(ExecutorConfig::default())?;
    let mut waiter = Box::pin(super::super::until_cancelled(
        &executor,
        cache.resolve_with(&key, &owner, || async {
            Err(SweepError::Operation("the waiter ran its own discovery"))
        }),
    ));
    assert!(futures_util::poll!(&mut waiter).is_pending());
    executor.cancel();
    assert!(matches!(
        timeout(WAIT, waiter).await?,
        Err(SweepError::Api(ApiError::Cancelled))
    ));
    assert!(!owner.is_cancelled());
    Ok(())
}

#[tokio::test]
async fn pending_discovery_entries_are_bounded_without_eviction()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let now = Instant::now();
    let mut leaders = Vec::new();
    for index in 0..MAX_LEASES {
        let key = (
            "svc".to_owned(),
            format!("account-{index}"),
            "us-east-1".to_owned(),
        );
        match cache.claim(&key, now) {
            CacheClaim::Leader(leader) => leaders.push(leader),
            _ => return Err("pending discovery capacity was reached early".into()),
        }
    }
    let key = (
        "svc".to_owned(),
        "overflow".to_owned(),
        "us-east-1".to_owned(),
    );
    let cancel = CancellationToken::new();
    let mut overflow = Box::pin(cache.resolve_with(&key, &cancel, || async {
        Ok(("ok".to_owned(), Duration::from_secs(60)))
    }));
    assert!(futures_util::poll!(&mut overflow).is_pending());
    drop(leaders.pop());
    assert_eq!(&*timeout(WAIT, overflow).await??, "ok");
    assert_eq!(cache.entries.lock().map_err(|_| "cache")?.len(), MAX_LEASES);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cooldown_entries_are_not_evicted_before_their_retry_deadline()
-> Result<(), Box<dyn std::error::Error>> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let cache = EndpointCache::default();
    let now = Instant::now();
    let retry_at = now
        .checked_add(FAILURE_RETRY_DELAY)
        .ok_or("cooldown overflow")?;
    {
        let mut entries = cache.entries.lock().map_err(|_| "cache")?;
        for index in 0..MAX_LEASES {
            entries.insert(fixture_key(index), CacheEntry::CoolingDown { retry_at });
        }
    }

    let cancel = CancellationToken::new();
    let attempts = AtomicUsize::new(0);
    let key = fixture_key(MAX_LEASES);
    let mut pending = Box::pin(cache.resolve_with(&key, &cancel, || async {
        attempts.fetch_add(1, Ordering::Relaxed);
        Ok((
            "available-after-cooldown".to_owned(),
            Duration::from_secs(60),
        ))
    }));
    assert!(futures_util::poll!(&mut pending).is_pending());
    assert_eq!(attempts.load(Ordering::Relaxed), 0);
    assert_eq!(cache.entries.lock().map_err(|_| "cache")?.len(), MAX_LEASES);

    tokio::time::advance(FAILURE_RETRY_DELAY).await;
    let endpoint = timeout(WAIT, pending).await??;
    assert_eq!(&*endpoint, "available-after-cooldown");
    assert_eq!(attempts.load(Ordering::Relaxed), 1);
    assert_eq!(cache.entries.lock().map_err(|_| "cache")?.len(), MAX_LEASES);
    Ok(())
}

fn fixture_key(index: usize) -> EndpointKey {
    (
        "svc".to_owned(),
        format!("account-{index}"),
        "us-east-1".to_owned(),
    )
}

#[tokio::test]
async fn overlapping_misses_call_the_backend_once_per_key_and_period()
-> Result<(), Box<dyn std::error::Error>> {
    for (callers, keys) in [(1_usize, 1_usize), (100, 1), (1000, 1), (1000, 100)] {
        overlapping_misses_for_case(callers, keys).await?;
    }
    Ok(())
}

async fn overlapping_misses_for_case(
    callers: usize,
    keys: usize,
) -> Result<(), Box<dyn std::error::Error>> {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let cache = EndpointCache::default();
    let cancel = CancellationToken::new();
    let calls = AtomicUsize::new(0);
    let requests: Vec<_> = (0..callers)
        .map(|i| fixture_key(i.checked_rem(keys).map_or(0, |remainder| remainder)))
        .collect();
    for period in 1_usize..=2 {
        let gate = tokio::sync::Semaphore::new(0);
        let mut pending = Vec::new();
        for key in &requests {
            let mut response = Box::pin(cache.resolve_with(key, &cancel, || async {
                calls.fetch_add(1, Ordering::Relaxed);
                let _permit = gate
                    .acquire()
                    .await
                    .map_err(|_| SweepError::Operation("gate"))?;
                Ok((key.1.clone(), Duration::from_secs(60)))
            }));
            assert!(futures_util::poll!(&mut response).is_pending());
            pending.push(response);
        }
        assert_eq!(calls.load(Ordering::Relaxed), period.saturating_mul(keys));
        gate.add_permits(keys);
        for (key, response) in requests.iter().zip(pending) {
            let url = timeout(WAIT, response).await??;
            assert_eq!(&*url, key.1);
            let hit = timeout(
                WAIT,
                cache.resolve_with(key, &cancel, || async { Err(ApiError::Timeout.into()) }),
            )
            .await??;
            assert!(Arc::ptr_eq(&url, &hit));
        }
        for entry in cache.entries.lock().map_err(|_| "cache")?.values_mut() {
            let CacheEntry::Ready(lease) = entry else {
                return Err("unfinished discovery".into());
            };
            lease.expires = Instant::now();
        }
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn failed_backend_is_shared_and_retriable() -> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = fixture_key(1);
    let cancel = CancellationToken::new();
    for period in [false, true, false].into_iter().enumerate() {
        failed_backend_period(&cache, &key, &cancel, period).await?;
    }
    Ok(())
}

async fn failed_backend_period(
    cache: &EndpointCache,
    key: &EndpointKey,
    cancel: &CancellationToken,
    (period, absent): (usize, bool),
) -> Result<(), Box<dyn std::error::Error>> {
    if period > 0 {
        tokio::time::advance(FAILURE_RETRY_DELAY).await;
    }
    let mut first = Box::pin(cache.resolve_with(key, cancel, || async {
        tokio::task::yield_now().await;
        if absent {
            Err(SweepError::Absent("absent".into()))
        } else {
            Err(ApiError::Denied("denied".into()).into())
        }
    }));
    let mut second =
        Box::pin(cache.resolve_with(key, cancel, || async { Err(ApiError::Timeout.into()) }));
    assert!(futures_util::poll!(&mut first).is_pending());
    assert!(futures_util::poll!(&mut second).is_pending());
    for result in [timeout(WAIT, first).await?, timeout(WAIT, second).await?] {
        if absent {
            assert!(matches!(result, Err(SweepError::Absent(reason)) if reason=="absent"));
        } else {
            assert!(matches!(result, Err(SweepError::Api(ApiError::Denied(_)))));
        }
    }
    Ok(())
}

#[tokio::test]
async fn cloneable_discovery_errors_keep_their_variants_for_followers()
-> Result<(), Box<dyn std::error::Error>> {
    for error in [
        SweepError::Inventory(inventory_core::inventory::InventoryError::Region),
        SweepError::Record(inventory_core::record::RecordError::NotMap),
        SweepError::Catalog(inventory_core::catalog::runtime::RuntimeCatalogError::Endpoint),
    ] {
        let cache = EndpointCache::default();
        let key = fixture_key(7);
        let cancel = CancellationToken::new();
        let mut leader = Box::pin(cache.resolve_with(&key, &cancel, || async move {
            tokio::task::yield_now().await;
            Err(error)
        }));
        let mut follower =
            Box::pin(cache.resolve_with(&key, &cancel, || async { Err(ApiError::Timeout.into()) }));
        assert!(futures_util::poll!(&mut leader).is_pending());
        assert!(futures_util::poll!(&mut follower).is_pending());

        let leader_error = timeout(WAIT, leader)
            .await?
            .expect_err("leader should fail");
        let follower_error = timeout(WAIT, follower)
            .await?
            .expect_err("follower should share the failure");
        match leader_error {
            SweepError::Inventory(inventory_core::inventory::InventoryError::Region) => {
                assert!(matches!(
                    follower_error,
                    SweepError::Inventory(inventory_core::inventory::InventoryError::Region)
                ));
            }
            SweepError::Record(inventory_core::record::RecordError::NotMap) => {
                assert!(matches!(
                    follower_error,
                    SweepError::Record(inventory_core::record::RecordError::NotMap)
                ));
            }
            SweepError::Catalog(
                inventory_core::catalog::runtime::RuntimeCatalogError::Endpoint,
            ) => {
                assert!(matches!(
                    follower_error,
                    SweepError::Catalog(
                        inventory_core::catalog::runtime::RuntimeCatalogError::Endpoint
                    )
                ));
            }
            matched_error => return Err(format!("unexpected leader error: {matched_error}").into()),
        }
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn failed_discovery_cooldown_is_cancellable_and_retriable()
-> Result<(), Box<dyn std::error::Error>> {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let cache = EndpointCache::default();
    let key = fixture_key(8);
    let attempts = AtomicUsize::new(0);
    let cancel = CancellationToken::new();
    let failed = cache
        .resolve_with(&key, &cancel, || async {
            attempts.fetch_add(1, Ordering::Relaxed);
            Err(ApiError::Timeout.into())
        })
        .await;
    assert!(matches!(failed, Err(SweepError::Api(ApiError::Timeout))));
    assert_eq!(attempts.load(Ordering::Relaxed), 1);

    let retry_cancel = CancellationToken::new();
    let mut retry = Box::pin(cache.resolve_with(&key, &retry_cancel, || async {
        attempts.fetch_add(1, Ordering::Relaxed);
        Ok(("recovered".to_owned(), Duration::from_secs(60)))
    }));
    assert!(futures_util::poll!(&mut retry).is_pending());
    assert_eq!(attempts.load(Ordering::Relaxed), 1);
    retry_cancel.cancel();
    assert!(matches!(
        retry.await,
        Err(SweepError::Api(ApiError::Cancelled))
    ));
    assert_eq!(attempts.load(Ordering::Relaxed), 1);

    tokio::time::advance(FAILURE_RETRY_DELAY).await;
    let recovered = cache
        .resolve_with(&key, &cancel, || async {
            attempts.fetch_add(1, Ordering::Relaxed);
            Ok(("recovered".to_owned(), Duration::from_secs(60)))
        })
        .await?;
    assert_eq!(&*recovered, "recovered");
    assert_eq!(attempts.load(Ordering::Relaxed), 2);
    Ok(())
}

#[tokio::test]
async fn leader_and_waiter_cancellation_leave_a_new_leader()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = fixture_key(1);
    let first = CancellationToken::new();
    let second = CancellationToken::new();
    let third = CancellationToken::new();
    let mut leader = Box::pin(cache.resolve_with(&key, &first, std::future::pending));
    let mut waiter = Box::pin(cache.resolve_with(&key, &second, std::future::pending));
    let mut next = Box::pin(cache.resolve_with(&key, &third, || async {
        Ok(("next".to_owned(), Duration::from_secs(60)))
    }));
    assert!(futures_util::poll!(&mut leader).is_pending());
    assert!(futures_util::poll!(&mut waiter).is_pending());
    assert!(futures_util::poll!(&mut next).is_pending());
    second.cancel();
    assert!(matches!(
        waiter.await,
        Err(SweepError::Api(ApiError::Cancelled))
    ));
    assert!(futures_util::poll!(&mut next).is_pending());
    first.cancel();
    assert!(matches!(
        leader.await,
        Err(SweepError::Api(ApiError::Cancelled))
    ));
    assert_eq!(&*timeout(WAIT, next).await??, "next");
    Ok(())
}

#[test]
fn stale_generation_cannot_replace_a_new_pending_discovery()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = fixture_key(1);
    let CacheClaim::Leader(mut stale) = cache.claim(&key, Instant::now()) else {
        return Err("missing leader".into());
    };
    cache.entries.lock().map_err(|_| "cache")?.remove(&key);
    let CacheClaim::Leader(_current) = cache.claim(&key, Instant::now()) else {
        return Err("missing replacement".into());
    };
    stale.finish(DiscoveryOutcome::Ready(Lease {
        endpoint: Arc::from("stale"),
        expires: Instant::now()
            .checked_add(Duration::from_secs(60))
            .ok_or("expiry")?,
    }));
    assert!(matches!(
        cache.claim(&key, Instant::now()),
        CacheClaim::Waiter(_)
    ));
    Ok(())
}

#[tokio::test]
async fn waiting_call_rechecks_expiry_before_reusing_a_publication()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = fixture_key(2);
    let cancel = CancellationToken::new();
    let CacheClaim::Leader(mut leader) = cache.claim(&key, Instant::now()) else {
        return Err("missing leader".into());
    };
    let mut pending = Box::pin(cache.resolve_with(&key, &cancel, || async {
        Ok(("renewed".to_owned(), Duration::from_secs(60)))
    }));
    assert!(futures_util::poll!(&mut pending).is_pending());
    leader.finish(DiscoveryOutcome::Ready(Lease {
        endpoint: Arc::from("expired"),
        expires: Instant::now(),
    }));
    assert_eq!(&*timeout(WAIT, pending).await??, "renewed");
    Ok(())
}

#[tokio::test]
async fn follower_can_use_a_live_publication_even_if_the_key_has_been_evicted()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = fixture_key(3);
    let cancel = CancellationToken::new();
    let CacheClaim::Leader(mut leader) = cache.claim(&key, Instant::now()) else {
        return Err("missing leader".into());
    };
    let mut pending =
        Box::pin(cache.resolve_with(&key, &cancel, || async { Err(ApiError::Timeout.into()) }));
    assert!(futures_util::poll!(&mut pending).is_pending());
    let endpoint = Arc::<str>::from("original");
    leader.finish(DiscoveryOutcome::Ready(Lease {
        endpoint: Arc::clone(&endpoint),
        expires: Instant::now()
            .checked_add(Duration::from_secs(60))
            .ok_or("expiry")?,
    }));
    cache.entries.lock().map_err(|_| "cache")?.remove(&key);
    let delivered = timeout(WAIT, pending).await??;
    if !Arc::ptr_eq(&delivered, &endpoint) {
        return Err("follower rediscovered an evicted live endpoint".into());
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn discovery_must_not_return_or_cache_an_endpoint_at_its_expiry()
-> Result<(), Box<dyn std::error::Error>> {
    let cache = EndpointCache::default();
    let key = fixture_key(12);
    let cancel = CancellationToken::new();
    let ttl = Duration::from_secs(60);
    let mut leader = Box::pin(cache.resolve_with(&key, &cancel, || async {
        tokio::time::sleep(ttl).await;
        Ok(("stale".to_owned(), ttl))
    }));
    if !futures_util::poll!(&mut leader).is_pending() {
        return Err("discovery did not wait for the peer".into());
    }
    let mut follower = Box::pin(cache.resolve_with(&key, &cancel, || async {
        Err(SweepError::Operation("unexpected second discovery"))
    }));
    if !futures_util::poll!(&mut follower).is_pending() {
        return Err("follower did not wait for the shared result".into());
    }
    tokio::time::advance(ttl).await;
    for outcome in [timeout(WAIT, leader).await?, timeout(WAIT, follower).await?] {
        if !matches!(
            outcome,
            Err(SweepError::Operation("endpoint expired during discovery"))
        ) {
            return Err("an expired leader result was not rejected consistently".into());
        }
    }
    tokio::time::advance(FAILURE_RETRY_DELAY).await;
    let next = cache.resolve_with(&key, &cancel, || async { Ok(("fresh".to_owned(), ttl)) });
    if timeout(WAIT, next).await??.as_ref() != "fresh" {
        return Err("expired discovery polluted the cache".into());
    }
    Ok(())
}
