use hashlink::LinkedHashMap;
use std::future::Future;
use std::io;
use std::net::{Ipv4Addr, Ipv6Addr, SocketAddr};
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

use hyper_util::client::legacy::connect::dns::Name;
use tokio::sync::Semaphore;
use tokio::time::timeout;
use tower_service::Service;

use super::SharedResolver;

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

const DEADLINE: Duration = Duration::from_secs(2);

fn addresses() -> [SocketAddr; 2] {
    [
        SocketAddr::from((Ipv4Addr::new(192, 0, 2, 9), 0)),
        SocketAddr::from((Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 9), 0)),
    ]
}

#[derive(Clone)]
struct ControlledResolver {
    calls: Arc<AtomicUsize>,
    release: Arc<Semaphore>,
    fail_first: bool,
}

impl ControlledResolver {
    fn new(fail_first: bool) -> Self {
        Self {
            calls: Arc::new(AtomicUsize::new(0)),
            release: Arc::new(Semaphore::new(0)),
            fail_first,
        }
    }

    fn calls(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }
}

impl Service<Name> for ControlledResolver {
    type Response = Vec<SocketAddr>;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = io::Result<Self::Response>> + Send>>;

    fn poll_ready(&mut self, _context: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, _name: Name) -> Self::Future {
        let attempt = self.calls.fetch_add(1, Ordering::SeqCst);
        let release = Arc::clone(&self.release);
        let fail_first = self.fail_first;
        Box::pin(async move {
            release.acquire().await.map_err(io::Error::other)?.forget();
            if fail_first && attempt == 0 {
                return Err(io::Error::new(io::ErrorKind::NotFound, "planned failure"));
            }
            Ok(addresses().to_vec())
        })
    }
}

#[tokio::test(start_paused = true)]
async fn successful_answers_are_cached_until_the_sixty_second_expiry() -> TestResult {
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(inner.clone());
    let name: Name = "cached.example.test".parse()?;
    let first = resolver.call(name.clone());
    let mut inner_first = Box::pin(first);
    check(futures_util::poll!(&mut inner_first).is_pending(), true)?;
    inner.release.add_permits(1);
    check(timeout(DEADLINE, inner_first).await??.count(), 2)?;
    let next = resolver.call(name.clone());
    check(timeout(DEADLINE, next).await??.count(), 2)?;
    check(inner.calls(), 1)?;
    tokio::time::advance(Duration::from_secs(60)).await;
    let mut expired = Box::pin(resolver.call(name));
    check(futures_util::poll!(&mut expired).is_pending(), true)?;
    check(inner.calls(), 2)?;
    inner.release.add_permits(1);
    check(timeout(DEADLINE, expired).await??.count(), 2)
}

#[tokio::test]
async fn prefetch_populates_the_same_cache_used_by_later_dials() -> TestResult {
    let inner = ControlledResolver::new(false);
    let resolver = SharedResolver::new(inner.clone());
    inner.release.add_permits(1);
    let name: Name = "prefetched.example.test".parse()?;
    resolver
        .prefetch([name.clone()])
        .await
        .map_err(|error| format!("prefetch task failed: {error}"))?;
    check(inner.calls(), 1)?;
    check(resolver.clone().call(name).await?.count(), 2)?;
    check(inner.calls(), 1)
}

#[tokio::test(start_paused = true)]
async fn stalled_prefetch_leaves_capacity_for_a_live_request() -> TestResult {
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(inner.clone());
    let names = (0..super::LOOKUPS_IN_FLIGHT)
        .map(|index| format!("background-{index}.example.test").parse::<Name>())
        .collect::<Result<Vec<_>, _>>()?;
    let count = names.len();
    let prefetch = resolver.prefetch(names);
    tokio::time::sleep(Duration::from_millis(1)).await;
    let waiting = inner.calls();
    let live = resolver.call("live.example.test".parse()?);
    tokio::pin!(live);
    check(futures_util::poll!(&mut live).is_pending(), true)?;
    let admitted = inner.calls();
    inner.release.add_permits(count + 1);
    check(timeout(DEADLINE, live).await??.count(), 2)?;
    timeout(DEADLINE, prefetch).await??;
    check(waiting > 0, true)?;
    check(admitted, waiting + 1)?;
    check(inner.calls(), count + 1)
}

#[tokio::test]
async fn cache_insertions_remain_within_the_explicit_entry_cap() -> TestResult {
    let cache = std::sync::Mutex::new(LinkedHashMap::new());
    let entries =
        (0..super::MAX_NAMES)
            .map(|index| {
                let name = format!("entry-{index}.cache.test").parse::<Name>()?;
                Ok((
                    name,
                    super::Cached {
                        addrs: addresses().into(),
                        expires: tokio::time::Instant::now() + Duration::from_secs(60),
                    },
                ))
            })
            .collect::<Result<
                LinkedHashMap<_, _>,
                hyper_util::client::legacy::connect::dns::InvalidNameError,
            >>()?;
    *cache.lock().map_err(|_| "poisoned cache")? = entries;
    let refreshed: Name = "entry-0.cache.test".parse()?;
    let oldest: Name = "entry-1.cache.test".parse()?;
    super::cache_success(&cache, refreshed.clone(), addresses().into());
    let name: Name = "one-more.cache.test".parse()?;
    super::cache_success(&cache, name.clone(), addresses().into());
    let cache_guard = cache.lock().map_err(|_| "poisoned cache")?;
    check(cache_guard.len(), super::MAX_NAMES)?;
    check(cache_guard.contains_key(&name), true)?;
    check(cache_guard.contains_key(&refreshed), true)?;
    check(cache_guard.contains_key(&oldest), false)
}

#[tokio::test(start_paused = true)]
async fn distinct_lookups_never_exceed_the_sixty_four_lookup_limit() -> TestResult {
    let inner = ControlledResolver::new(false);
    let resolver = SharedResolver::new(inner.clone());
    let names = (0..500)
        .map(|index| format!("host-{index}.example.test").parse::<Name>())
        .collect::<Result<Vec<_>, _>>()?;
    let lookups = futures_util::future::join_all(names.into_iter().map(|name| {
        let mut resolver_copy = resolver.clone();
        async move { resolver_copy.call(name).await.map(|addrs| addrs.count()) }
    }));
    tokio::pin!(lookups);
    check(futures_util::poll!(&mut lookups).is_pending(), true)?;
    check(inner.calls(), 64)?;
    inner.release.add_permits(500);
    let results = timeout(DEADLINE, lookups).await?;
    check(results.len(), 500)?;
    check(results.iter().filter(|result| result.is_ok()).count(), 500)?;
    check(inner.calls(), 500)
}

#[tokio::test]
async fn overlapping_names_share_only_identical_lookups_and_preserve_order() -> TestResult {
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(inner.clone());
    let name: Name = "same.example.test".parse()?;
    let mut first = resolver.call(name.clone());
    let mut second = resolver.clone().call(name.clone());
    let mut other = resolver.call("other.example.test".parse()?);
    check(futures_util::poll!(&mut first).is_pending(), true)?;
    check(futures_util::poll!(&mut second).is_pending(), true)?;
    check(inner.calls(), 1)?;
    check(futures_util::poll!(&mut other).is_pending(), true)?;
    check(inner.calls(), 2)?;
    inner.release.add_permits(2);
    check(
        timeout(DEADLINE, first).await??.collect::<Vec<_>>(),
        addresses(),
    )?;
    let next = resolver.call(name);
    check(
        timeout(DEADLINE, next).await??.collect::<Vec<_>>(),
        addresses(),
    )?;
    check(inner.calls(), 2)?;
    for pending in [second, other] {
        check(
            timeout(DEADLINE, pending).await??.collect::<Vec<_>>(),
            addresses(),
        )?;
    }
    Ok(())
}

#[tokio::test]
async fn dropping_initializer_lets_an_existing_waiter_take_over() -> TestResult {
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(inner.clone());
    let name: Name = "example.test".parse()?;
    let mut first = resolver.call(name.clone());
    let mut second = resolver.call(name);
    check(futures_util::poll!(&mut first).is_pending(), true)?;
    check(futures_util::poll!(&mut second).is_pending(), true)?;
    drop(first);
    inner.release.add_permits(1);
    check(timeout(DEADLINE, second).await??.count(), 2)?;
    check(inner.calls(), 2)?;
    Ok(())
}

#[tokio::test]
async fn dropping_all_waiters_does_not_retain_a_lookup() -> TestResult {
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(inner.clone());
    let name: Name = "example.test".parse()?;
    let mut first = resolver.call(name.clone());
    check(futures_util::poll!(&mut first).is_pending(), true)?;
    drop(first);
    check(
        resolver
            .flights
            .lock()
            .map_err(|_| "poisoned resolver")?
            .len(),
        0,
    )?;
    inner.release.add_permits(1);
    check(timeout(DEADLINE, resolver.call(name)).await??.count(), 2)?;
    check(inner.calls(), 2)?;
    Ok(())
}

#[tokio::test]
async fn overlapping_failures_are_shared_but_later_attempts_retry() -> TestResult {
    let inner = ControlledResolver::new(true);
    let mut resolver = SharedResolver::new(inner.clone());
    let name: Name = "example.test".parse()?;
    let mut first = resolver.call(name.clone());
    let mut second = resolver.call(name.clone());
    check(futures_util::poll!(&mut first).is_pending(), true)?;
    check(futures_util::poll!(&mut second).is_pending(), true)?;
    inner.release.add_permits(1);
    for pending in [first, second] {
        let failure = timeout(DEADLINE, pending)
            .await?
            .err()
            .ok_or("missing failure")?;
        check(failure.kind(), io::ErrorKind::NotFound)?;
        check(failure.to_string(), "planned failure")?;
    }
    inner.release.add_permits(1);
    check(timeout(DEADLINE, resolver.call(name)).await??.count(), 2)?;
    check(inner.calls(), 2)?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancelled_dns_owner_leaves_waiter_in_dns_until_the_shared_lookup_completes() -> TestResult
{
    use crate::transport::deadline::{Phase, connect};
    let inner = ControlledResolver::new(false);
    let mut resolver = SharedResolver::new(inner.clone());
    let name: Name = "blocked.example.test".parse()?;
    let first = connect(Duration::from_millis(10), resolver.call(name.clone()));
    let other = connect(Duration::from_millis(20), resolver.call(name.clone()));
    let (inner_first, inner_other) = tokio::join!(biased; first, other);
    check(inner_first.err(), Some(Phase::Dns))?;
    check(inner_other.err(), Some(Phase::Dns))?;
    check(inner.calls(), 2)?;
    inner.release.add_permits(1);
    let after_lookup = connect(DEADLINE, async {
        resolver.call(name).await?;
        std::future::pending::<io::Result<()>>().await
    })
    .await;
    check(after_lookup.err(), Some(Phase::Tcp))?;
    check(inner.calls(), 3)
}

#[tokio::test(start_paused = true)]
async fn stalled_shared_lookup_reaches_hyper_as_a_dns_deadline() -> TestResult {
    use crate::stats::{SharedStatistics, SocketTelemetry};
    use crate::transport::{MetadataConnector, OriginCircuits, deadline, is_network_timeout};
    use aws_smithy_types::body::SdkBody;
    use hyper_util::client::legacy::{Client, connect::HttpConnector};
    use hyper_util::rt::TokioExecutor;

    let inner = ControlledResolver::new(false);
    let stats = SharedStatistics::default();
    let telemetry = Arc::new(SocketTelemetry::default());
    stats.track_socket_telemetry(&telemetry);
    let connector = MetadataConnector {
        inner: HttpConnector::new_with_resolver(SharedResolver::new(inner.clone())),
        permits: None,
        dials: None,
        idle: Default::default(),
        pool: None,
        admission_timeout: Duration::from_secs(30),
        connect_timeout: DEADLINE,
        telemetry: Arc::clone(&telemetry),
        origins: Arc::new(OriginCircuits::default()),
    };
    let client = Client::builder(TokioExecutor::new()).build::<_, SdkBody>(connector);
    let request = http::Request::get("http://delayed.example.test/").body(SdkBody::empty())?;
    let error = client
        .request(request)
        .await
        .err()
        .ok_or("missing DNS timeout")?;
    check(inner.calls(), 1)?;
    check(is_network_timeout(&error), true)?;
    deadline::record(&telemetry, &error);
    let result = stats.snapshot();
    check(
        (
            result.dns_deadlines,
            result.tcp_deadlines,
            result.tls_deadlines,
        ),
        (1, 0, 0),
    )
}

#[path = "confirmation_tests.rs"]
mod confirmation;
