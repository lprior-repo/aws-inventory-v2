use futures_util::FutureExt;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll};
use std::time::Duration;

use hashlink::LinkedHashMap;
use hyper_util::client::legacy::connect::dns::Name;
use tower_service::Service;

use super::{Cached, SharedAddrs, cache_success, lookup};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn check<T, U>(actual: T, expected: U) -> TestResult
where
    T: std::fmt::Debug + PartialEq<U>,
    U: std::fmt::Debug,
{
    if actual != expected {
        return Err(format!("expected {expected:?}, got {actual:?}").into());
    }
    Ok(())
}

fn sample_addrs() -> Arc<[SocketAddr]> {
    Arc::new([
        SocketAddr::from((Ipv4Addr::new(192, 0, 2, 9), 0)),
        SocketAddr::from((Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 9), 0)),
    ])
}

fn cached_future() -> Cached {
    Cached {
        addrs: sample_addrs(),
        expires: tokio::time::Instant::now() + Duration::from_secs(60),
    }
}

fn cached_expiring_at(offset: Duration) -> Cached {
    Cached {
        addrs: sample_addrs(),
        expires: tokio::time::Instant::now() + offset,
    }
}

fn seeded_cache(
    entries: impl IntoIterator<Item = (Name, Cached)>,
) -> Mutex<LinkedHashMap<Name, Cached>> {
    let mut map = LinkedHashMap::new();
    for (name, entry) in entries {
        map.insert(name, entry);
    }
    Mutex::new(map)
}

#[test]
fn shared_addrs_iterates_in_order_then_exhausts() -> TestResult {
    let mut iterator = SharedAddrs {
        addrs: sample_addrs(),
        index: 0,
    };
    let collected: Vec<SocketAddr> = iterator.by_ref().take(3).collect();
    check(collected.len(), 2)?;
    check(collected.as_slice(), sample_addrs().as_ref())?;
    check(iterator.next(), None::<SocketAddr>)?;
    check(iterator.next(), None::<SocketAddr>)?;
    Ok(())
}

#[test]
fn shared_addrs_starting_index_skips_prefix_and_empty_yields_none() -> TestResult {
    let mut from_one = SharedAddrs {
        addrs: sample_addrs(),
        index: 1,
    };
    check(from_one.next(), sample_addrs().get(1).copied())?;
    check(from_one.next(), None::<SocketAddr>)?;
    let mut empty = SharedAddrs {
        addrs: Arc::from([]),
        index: 0,
    };
    check(empty.next(), None::<SocketAddr>)?;
    Ok(())
}

#[test]
fn shared_addrs_index_at_len_or_max_yields_none_without_overflow() -> TestResult {
    let mut at_len = SharedAddrs {
        addrs: sample_addrs(),
        index: 2,
    };
    check(at_len.next(), None::<SocketAddr>)?;
    let mut at_max = SharedAddrs {
        addrs: sample_addrs(),
        index: usize::MAX,
    };
    check(at_max.next(), None::<SocketAddr>)?;
    check(at_max.next(), None::<SocketAddr>)?;
    Ok(())
}

fn run_case(case: impl std::future::Future<Output = TestResult>) -> TestResult {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .start_paused(true)
        .build()?
        .block_on(case)
}

#[test]
fn cache_success_inserts_future_entry_and_replaces_existing_key() -> TestResult {
    run_case(async {
        let cache = seeded_cache([]);
        let first: Name = "first.cache.test".parse()?;
        cache_success(&cache, first.clone(), sample_addrs());
        {
            let initial = cache.lock().map_err(|_| "poisoned cache")?;
            check(initial.len(), 1)?;
            let entry = initial.get(&first).ok_or("missing insertion")?;
            check(entry.addrs.as_ref(), sample_addrs().as_ref())?;
            check(
                entry.expires,
                tokio::time::Instant::now() + Duration::from_secs(60),
            )?;
        }
        tokio::time::advance(Duration::from_secs(1)).await;
        let replacement: Arc<[SocketAddr]> =
            Arc::new([SocketAddr::from((Ipv4Addr::LOCALHOST, 443))]);
        cache_success(&cache, first.clone(), replacement.clone());
        let updated = cache.lock().map_err(|_| "poisoned cache")?;
        check(updated.len(), 1)?;
        let refreshed = updated.get(&first).ok_or("missing replacement")?;
        check(&refreshed.addrs, &replacement)?;
        check(
            refreshed.expires,
            tokio::time::Instant::now() + Duration::from_secs(60),
        )?;
        Ok(())
    })
}

#[test]
fn cache_success_evicts_expired_front_but_keeps_fresh_neighbors() -> TestResult {
    run_case(async {
        let older: Name = "older.cache.test".parse()?;
        let fresh: Name = "fresh.cache.test".parse()?;
        let newer: Name = "newer.cache.test".parse()?;
        let cache = seeded_cache([
            (older.clone(), cached_expiring_at(Duration::ZERO)),
            (fresh.clone(), cached_expiring_at(Duration::from_secs(60))),
        ]);
        cache_success(&cache, newer.clone(), sample_addrs());
        let guard = cache.lock().map_err(|_| "poisoned cache")?;
        check(guard.len(), 2)?;
        check(guard.contains_key(&newer), true)?;
        check(guard.contains_key(&fresh), true)?;
        check(guard.contains_key(&older), false)?;
        Ok(())
    })
}

#[test]
fn cache_success_at_cap_evicts_front_and_keeps_new_entry() -> TestResult {
    run_case(async {
        check(super::MAX_NAMES, 65_536_usize)?;
        let mut entries = LinkedHashMap::new();
        let template = cached_future();
        for index in 0..65_536 {
            let name = format!("entry-{index}.cache.test").parse::<Name>()?;
            entries.insert(
                name,
                Cached {
                    addrs: template.addrs.clone(),
                    expires: template.expires,
                },
            );
        }
        let cache = Mutex::new(entries);
        let newest: Name = "newest.cache.test".parse()?;
        cache_success(&cache, newest.clone(), sample_addrs());
        let guard = cache.lock().map_err(|_| "poisoned cache")?;
        check(guard.len(), super::MAX_NAMES)?;
        check(guard.contains_key(&newest), true)?;
        let evicted: Name = "entry-0.cache.test".parse()?;
        check(guard.contains_key(&evicted), false)?;
        Ok(())
    })
}

#[test]
fn cache_success_reinsertion_moves_key_back_so_eviction_skips_it() -> TestResult {
    run_case(async {
        let alpha: Name = "alpha.cache.test".parse()?;
        let beta: Name = "beta.cache.test".parse()?;
        let gamma: Name = "gamma.cache.test".parse()?;
        let cache = seeded_cache([
            (alpha.clone(), cached_expiring_at(Duration::ZERO)),
            (beta.clone(), cached_expiring_at(Duration::ZERO)),
            (gamma.clone(), cached_expiring_at(Duration::from_secs(60))),
        ]);
        cache_success(&cache, alpha.clone(), sample_addrs());
        let order = cache
            .lock()
            .map_err(|_| "poisoned cache")?
            .keys()
            .cloned()
            .collect::<Vec<_>>();
        check(order, vec![gamma.clone(), alpha.clone()])?;
        let delta: Name = "delta.cache.test".parse()?;
        cache_success(&cache, delta.clone(), sample_addrs());
        let guard = cache.lock().map_err(|_| "poisoned cache")?;
        check(guard.len(), 3)?;
        check(guard.contains_key(&alpha), true)?;
        check(guard.contains_key(&gamma), true)?;
        check(guard.contains_key(&delta), true)?;
        check(guard.contains_key(&beta), false)?;
        Ok(())
    })
}

#[derive(Clone)]
struct ReadyResolver {
    calls: Arc<AtomicUsize>,
}

impl Service<Name> for ReadyResolver {
    type Response = Vec<SocketAddr>;
    type Error = io::Error;
    type Future = Pin<Box<dyn std::future::Future<Output = io::Result<Self::Response>> + Send>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, _name: Name) -> Self::Future {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(sample_addrs().to_vec()) })
    }
}

#[derive(Clone)]
struct UnreadyResolver {
    calls: Arc<AtomicUsize>,
}

impl Service<Name> for UnreadyResolver {
    type Response = Vec<SocketAddr>;
    type Error = io::Error;
    type Future = Pin<Box<dyn std::future::Future<Output = io::Result<Self::Response>> + Send>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Err(io::Error::new(io::ErrorKind::NotFound, "not ready")))
    }

    fn call(&mut self, _name: Name) -> Self::Future {
        self.calls.fetch_add(1, Ordering::SeqCst);
        Box::pin(async { Ok(sample_addrs().to_vec()) })
    }
}

#[test]
fn lookup_collects_ready_resolver_answers_in_order() -> TestResult {
    let mut resolver = ReadyResolver {
        calls: Arc::new(AtomicUsize::new(0)),
    };
    let name: Name = "lookup.example.test".parse()?;
    let result = lookup(&mut resolver, &name)
        .now_or_never()
        .ok_or("pending lookup")??;
    check(result.len(), 2)?;
    check(result.as_ref(), sample_addrs().as_ref())?;
    check(resolver.calls.load(Ordering::SeqCst), 1)?;
    Ok(())
}

#[test]
fn lookup_poll_ready_failure_short_circuits_without_calling() -> TestResult {
    let mut resolver = UnreadyResolver {
        calls: Arc::new(AtomicUsize::new(0)),
    };
    let name: Name = "lookup.example.test".parse()?;
    let error = lookup(&mut resolver, &name)
        .now_or_never()
        .ok_or("pending lookup")?
        .err()
        .ok_or("missing lookup error")?;
    check(error.kind(), io::ErrorKind::NotFound)?;
    check(error.to_string(), "not ready")?;
    check(resolver.calls.load(Ordering::SeqCst), 0)?;
    Ok(())
}
