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
    // A completed lookup must not serve new callers even while an earlier
    // waiter still owns the original result.
    let mut next = resolver.call(name);
    check(futures_util::poll!(&mut next).is_pending(), true)?;
    check(inner.calls(), 3)?;
    inner.release.add_permits(1);
    for pending in [second, other, next] {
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
